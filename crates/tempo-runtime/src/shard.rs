//! One shard: a single-threaded event loop owning a subset of the actors.
//!
//! Shards run in parallel using conservative time windows. With lookahead `L` (the minimum delay of any message
//! that crosses shards), once every shard has finished everything before `T`, no shard can still create a
//! cross-shard message earlier than `T + L`. So each window is processed by all shards in parallel, then they meet
//! at the [`WindowBarrier`], exchange the cross-shard messages they produced, and the last to arrive decides the
//! next window for all. Unpaced, idle stretches are skipped entirely. Paced, windows follow the clock through idle
//! stretches, so live input never waits for the next scheduled event.

use std::any::{Any, TypeId};
use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tempo_core::{ActorId, BlockId, OrderKey, SimDuration, SimTime, fetch_ahead};
use tempo_queue::{HeapQueue, Room, TimeQueue, WheelQueue};

use crate::activity::{Activity, EventCounts};
use crate::barrier::{Decision, Proposal, WindowBarrier};
use crate::broadcast::{GroupId, SpatialIndex, Target};
use crate::clock::{ClockHandle, ClockState, ClockView, MAX_SLEEP, wait_for};
use crate::cluster::{ALL_SHARDS, Link, Remote, RemoteItem, WindowDecision, WindowReport};
use crate::control::{ControlShared, TopologyOp};
use crate::ctx::ActorMeta;
use crate::events::EventOut;
use crate::field::AnyField;
use crate::metrics::{PacingStats, Stats};
use crate::placement::Partition;
use crate::route::{Edge, Edges, Jitter};
use crate::slices::Slices;
use crate::steps::{StepClock, Stepping};
use crate::system::{SystemBus, SystemEvent};
use crate::turns::{Calendar, Cursor, Home, Limit, Mail, Place, Restless, Round, SHORTEST_ROUND, Signal, ToSelf, Turn};
use crate::{Actor, Ctx, EdgeIdx};

/// What kind of delivery a [`TraceEntry`] records.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum DeliveryKind {
    /// The actor's `on_start`.
    Start,
    /// A direct message (or one expanded from a broadcast).
    Message,
    /// A routed message, with the receiver's edge index.
    Routed(EdgeIdx),
}

/// One delivery, as recorded when tracing is on.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TraceEntry {
    /// The receiving actor.
    pub dst: ActorId,
    /// The event's order key (its time, sender, sequence and sub-index).
    pub key: OrderKey,
    /// What was delivered.
    pub kind: DeliveryKind,
}

/// What a shard knows of routes. A route is known by the actor that sends along it. Its edges live with their targets, so a
/// send crosses to another shard or node once, not once per edge (see [`crate::Ctx::fanout`]).
#[derive(Debug, Default)]
pub(crate) struct Routes {
    /// Of each route that reaches actors on this shard, the edges to them.
    pub(crate) slices: Slices,
    /// Of this shard's own actors, those whose routes lead to other shards or nodes: where to.
    pub(crate) beyond: HashMap<ActorId, Beyond>,
}

/// Where a route leads beyond its sender's shard. This only ever grows (or, the delays, shrink).
#[derive(Clone, Debug)]
pub(crate) struct Beyond {
    /// This node's other shards with a slice of it, one bit each (so at most 64).
    pub(crate) shards: u64,
    /// The other nodes with one, ascending.
    pub(crate) nodes: Vec<u32>,
    /// The shortest delay to one of those shards: no event of a send reaches them sooner. `MAX` without any.
    pub(crate) to_shards: SimDuration,
    /// Likewise to one of those nodes.
    pub(crate) to_nodes: SimDuration,
}

impl Default for Beyond {
    fn default() -> Self {
        Self {
            shards: 0,
            nodes: Vec::new(),
            to_shards: SimDuration::MAX,
            to_nodes: SimDuration::MAX,
        }
    }
}

impl Beyond {
    pub(crate) fn add_shard(&mut self, shard: u16, delay: SimDuration) {
        self.shards |= 1 << shard;
        self.to_shards = self.to_shards.min(delay);
    }

    pub(crate) fn add_node(&mut self, node: u32, delay: SimDuration) {
        if let Err(i) = self.nodes.binary_search(&node) {
            self.nodes.insert(i, node);
        }
        self.to_nodes = self.to_nodes.min(delay);
    }
}

/// Deliveries in transit between shards.
pub(crate) type Batch<M> = Vec<(OrderKey, Item<M>)>;

/// A queued event.
pub(crate) enum Item<M> {
    /// A message for one actor.
    Message { dst: ActorId, msg: M },
    /// A message for one actor through a route edge.
    Routed { dst: ActorId, edge: EdgeIdx, msg: M },
    /// A broadcast, sent once to every shard and expanded there. (Boxed: rare, and keeps every item small.)
    Broadcast { target: Box<Target>, msg: M },
    /// An update to a shard-local field, sent once to every shard.
    Field { field: u16, update: Box<dyn Any + Send> },
    /// A change to the route of `owner`, applied on its shard. (Boxed, like broadcasts.)
    Topology { owner: ActorId, op: Box<TopologyOp> },
    /// A send along its sender's route, for the slice of it on the receiving shard: each of its edges is delivered at
    /// `base` plus the edge's delay. The key's sender and sequence number are the send's.
    Fanout { base: SimTime, msg: M },
    /// A change to the receiving shard's slice of the route of `owner` (forwarded by its shard).
    Slice { owner: ActorId, op: Box<TopologyOp> },
}

impl<M> Item<M> {
    /// Whether it changes something that all of a shard's actors see, rather than being for some of them.
    fn changes_what_is_shared(&self) -> bool {
        matches!(self, Self::Field { .. } | Self::Topology { .. } | Self::Slice { .. })
    }
}

// Every pending event is one of these, so keep them small: rare variants are boxed.
const _: () = assert!(size_of::<Item<u64>>() <= 24);

/// The configured queue, as an enum so calls are a `match` rather than a virtual call.
pub(crate) enum Queue<T> {
    Heap(HeapQueue<T>),
    Wheel(WheelQueue<T>),
}

impl<T> TimeQueue<T> for Queue<T> {
    fn push(&mut self, key: OrderKey, item: T) {
        match self {
            Self::Heap(q) => q.push(key, item),
            Self::Wheel(q) => q.push(key, item),
        }
    }

    fn peek_key(&mut self) -> Option<OrderKey> {
        match self {
            Self::Heap(q) => q.peek_key(),
            Self::Wheel(q) => q.peek_key(),
        }
    }

    fn pop(&mut self) -> Option<(OrderKey, T)> {
        match self {
            Self::Heap(q) => q.pop(),
            Self::Wheel(q) => q.pop(),
        }
    }

    fn each(&self, see: impl FnMut(OrderKey, &T)) {
        match self {
            Self::Heap(q) => q.each(see),
            Self::Wheel(q) => q.each(see),
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Heap(q) => q.len(),
            Self::Wheel(q) => q.len(),
        }
    }
}

/// Where an ID block lives: its node and shard, its actor kind, and which of the shard's stores holds it (on its
/// own node; other nodes keep no store for it).
#[derive(Copy, Clone, Debug)]
pub(crate) struct BlockEntry {
    pub(crate) node: u32,
    pub(crate) shard: u16,
    pub(crate) kind: u16,
    pub(crate) store: u32,
    pub(crate) count: u32,
    /// Where their events are counted: their partition, or for replicated actors the place after the last.
    pub(crate) counted: u32,
    /// Every node has a copy of these actors (see [`crate::Runtime::spawn_replicated`]), so on each node `node` is
    /// that node itself.
    pub(crate) replicated: bool,
}

/// An actor's physical position.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub(crate) shard: u16,
    pub(crate) kind: u16,
    pub(crate) store: u32,
    pub(crate) index: u32,
    pub(crate) counted: u32,
}

/// Where actors live. Shared (read-only) by shards during a run and by the control plane. Every node of
/// a cluster has the same directory (except that replicated actors live on each of them).
#[derive(Clone, Debug, Default)]
pub(crate) struct Directory {
    /// This node.
    pub(crate) node: u32,
    pub(crate) blocks: Vec<Option<BlockEntry>>,
}

/// Where a runtime's actors live: see [`crate::Runtime::homes`].
#[derive(Clone, Debug)]
pub struct Homes(pub(crate) Arc<Directory>);

impl Homes {
    /// The node and shard (on that node) an actor lives on, if it exists.
    pub fn of(&self, id: ActorId) -> Option<(u32, u16)> {
        self.0.home(id)
    }

    /// The node an actor lives on, if it exists and isn't on every node ([`crate::Runtime::spawn_replicated`]).
    pub fn node_of(&self, id: ActorId) -> Option<u32> {
        let (node, _) = self.0.home(id)?;
        (!self.0.is_replicated(id)).then_some(node)
    }

    /// The partition an actor was added to, if it exists and isn't on every node ([`crate::Runtime::spawn_replicated`]).
    pub fn partition_of(&self, id: ActorId) -> Option<Partition> {
        self.0.partition(id)
    }
}

/// The set bits of `bits`, lowest first.
pub(crate) fn bits(mut bits: u64) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        (bits != 0).then(|| {
            let i = bits.trailing_zeros();
            bits &= bits - 1;
            i
        })
    })
}

/// Where a route change goes after its owner's shard has noted it: the shard holding the slice it changes.
pub(crate) struct Forward {
    pub(crate) node: u32,
    pub(crate) shard: u16,
    pub(crate) op: TopologyOp,
}

impl Directory {
    /// Where an actor lives on this node, or `None` if it doesn't exist or lives on another node.
    #[inline(always)]
    pub(crate) fn locate(&self, id: ActorId) -> Option<Slot> {
        let entry = self.blocks.get(id.block().raw() as usize)?.as_ref()?;
        let index = u32::from(id.index_in_block());
        (index < entry.count && entry.node == self.node).then_some(Slot {
            shard: entry.shard,
            kind: entry.kind,
            store: entry.store,
            index,
            counted: entry.counted,
        })
    }

    /// The node and shard an actor lives on, wherever that is.
    #[inline(always)]
    pub(crate) fn home(&self, id: ActorId) -> Option<(u32, u16)> {
        let entry = self.blocks.get(id.block().raw() as usize)?.as_ref()?;
        (u32::from(id.index_in_block()) < entry.count).then_some((entry.node, entry.shard))
    }

    /// The partition an actor was added to, unless every node has a copy of it.
    pub(crate) fn partition(&self, id: ActorId) -> Option<Partition> {
        let entry = self.blocks.get(id.block().raw() as usize)?.as_ref()?;
        (!entry.replicated && u32::from(id.index_in_block()) < entry.count).then_some(Partition(entry.counted))
    }

    /// Whether every node has its own copy of an actor.
    pub(crate) fn is_replicated(&self, id: ActorId) -> bool {
        matches!(self.blocks.get(id.block().raw() as usize), Some(Some(entry)) if entry.replicated)
    }

    /// The shard an actor lives on, if it's on this node.
    pub(crate) fn shard_here(&self, id: ActorId) -> Option<u16> {
        self.home(id).filter(|home| home.0 == self.node).map(|home| home.1)
    }
}

/// Everything shards share read-only while running.
pub(crate) struct World {
    pub(crate) dir: Arc<Directory>,
    pub(crate) kind_types: Vec<TypeId>,
    pub(crate) field_types: Vec<TypeId>,
    /// Shards on this node.
    pub(crate) shards: usize,
    /// Nodes in the cluster (1 without one).
    pub(crate) nodes: u32,
    /// The shortest delay of anything between two nodes ([`crate::RuntimeConfig::node_delay`]).
    pub(crate) node_delay: SimDuration,
    pub(crate) seed: u64,
    /// Of the delays of all routes.
    pub(crate) jitter: Jitter,
}

impl World {
    #[inline(always)]
    pub(crate) fn locate(&self, id: ActorId) -> Option<Slot> {
        self.dir.locate(id)
    }
}

/// A shard's mutable state that handlers reach through [`Ctx`].
pub(crate) struct Core<M, E> {
    pub(crate) node: u32,
    pub(crate) shard: u16,
    pub(crate) queue: Queue<Item<M>>,
    /// The block of IDs that each store of actors is for.
    pub(crate) blocks: Vec<BlockId>,
    pub(crate) events: EventOut<E>,
    pub(crate) stats: Stats,
    /// This shard's copy of each field, indexed like `World::field_types`.
    pub(crate) fields: Vec<Box<dyn AnyField>>,
    /// Cross-shard messages produced this window, per destination shard.
    pub(crate) outbox: Vec<Batch<M>>,
    /// Messages for other nodes produced this window (or while idle), per destination node.
    pub(crate) remote: Vec<Vec<Remote<M>>>,
    /// Earliest time among this window's cross-shard messages.
    pub(crate) outbound_min: SimTime,
    /// Earliest time among the messages for other nodes since the nodes last checked in.
    pub(crate) away_min: SimTime,
    /// End of the current window: cross-shard messages earlier than this would be late.
    pub(crate) window_end: SimTime,
    /// How far this node goes before the nodes check in again: messages to other nodes earlier than this would be
    /// late.
    pub(crate) epoch_end: SimTime,
    /// The lookahead between shards this shard proposes at the next barrier (lowered when short cross-shard edges are
    /// added).
    pub(crate) lookahead_proposal: SimDuration,
    /// Likewise between nodes.
    pub(crate) node_lookahead_proposal: SimDuration,
    pub(crate) system: Arc<SystemBus>,
    pub(crate) isolate_panics: bool,
    pub(crate) trace: Option<Vec<TraceEntry>>,
    /// Whether this shard runs by actor now (see [`crate::turns`]). Its actors' next events are then in `calendar`.
    pub(crate) by_actor: bool,
    pub(crate) calendar: Calendar<M>,
    /// How long the calendar's days are, and how far ahead routes reach.
    rounds: Option<(SimDuration, SimDuration)>,
    /// Rounds are at most this long.
    pub(crate) round: SimDuration,
    /// During a round, its end: nothing one actor does may reach another before it.
    round_end: SimTime,
    /// The latest time any actor got to in its turn.
    pub(crate) last_event: SimTime,
    /// What the actor whose turn it is sent itself for later in its turn.
    pub(crate) to_self: ToSelf<M>,
    /// The stores of actors here, and how many actors there are in all of them.
    homes: Vec<Home>,
    actors: u32,
    topology_added: u64,
    topology_pruned: u64,
    last_topology_notice: Instant,
}

impl<M, E> Core<M, E> {
    /// Queues an event for wherever its target lives.
    #[inline(always)]
    pub(crate) fn send(&mut self, world: &World, key: OrderKey, item: Item<M>) {
        let home = match &item {
            Item::Message { dst: to, .. } | Item::Routed { dst: to, .. } | Item::Topology { owner: to, .. } => {
                world.dir.home(*to)
            }
            Item::Broadcast { .. } | Item::Field { .. } | Item::Fanout { .. } | Item::Slice { .. } => {
                unreachable!("sent to a chosen shard")
            }
        };
        match home {
            Some((node, shard)) if node == self.node => self.send_to_shard(world, shard, key, item),
            Some((node, shard)) => self.send_to_node(node, shard, key, item),
            None => self.stats.dropped_unknown += 1,
        }
    }

    /// Queues a broadcast or field update for every shard of every node, no sooner than `earliest_away` on other
    /// nodes; `make` builds each copy.
    pub(crate) fn send_everywhere(
        &mut self,
        world: &World,
        key: OrderKey,
        earliest_away: SimTime,
        mut make: impl FnMut() -> Item<M>,
    ) {
        self.send_to_all_shards(world, key, &mut make);
        let me = self.node;
        let away = OrderKey {
            at: key.at.max(earliest_away),
            ..key
        };
        for node in (0..world.nodes).filter(|&n| n != me) {
            self.send_to_node(node, ALL_SHARDS, away, make());
        }
    }

    /// Notes a new route edge between nodes: they must check in at least this often from now on.
    fn propose_between_nodes(&mut self, world: &World, delay: SimDuration) {
        let delay = delay.saturating_sub(world.jitter.max_reduction());
        self.node_lookahead_proposal = self.node_lookahead_proposal.min(delay.max(SimDuration::NANOSECOND));
    }

    /// Queues a broadcast or field update for every shard of this node.
    pub(crate) fn send_to_all_shards(&mut self, world: &World, key: OrderKey, mut make: impl FnMut() -> Item<M>) {
        for shard in 0..world.shards {
            self.send_to_shard(world, shard as u16, key, make());
        }
    }

    /// Queues an event for a shard of another node (or [`ALL_SHARDS`]). It leaves at the end of the window.
    pub(crate) fn send_to_node(&mut self, node: u32, shard: u16, mut key: OrderKey, item: Item<M>) {
        if key.at < self.epoch_end {
            // As for cross-shard messages: the receiver may be past this time already, if it's as far as it may go
            // without checking in.
            if !matches!(item, Item::Topology { .. } | Item::Slice { .. }) && key.src != ActorId::WORLD {
                let error = self.epoch_end - key.at;
                self.stats.lookahead_violations += 1;
                self.stats.max_lookahead_violation = self.stats.max_lookahead_violation.max(error);
            }
            key.at = self.epoch_end;
        }
        let item = match item {
            Item::Message { dst, msg } => RemoteItem::Message { dst, msg },
            Item::Routed { dst, edge, msg } => RemoteItem::Routed { dst, edge, msg },
            Item::Broadcast { target, msg } => RemoteItem::Broadcast { target: *target, msg },
            Item::Field { field, update } => RemoteItem::Field { field, update },
            Item::Topology { owner, op } => RemoteItem::Topology { owner, op: *op },
            Item::Fanout { base, msg } => RemoteItem::Fanout { base, msg },
            Item::Slice { owner, op } => RemoteItem::Slice { owner, op: *op },
        };
        self.away_min = self.away_min.min(key.at);
        self.stats.remote_sends += 1;
        self.stats.node_sends += 1;
        self.remote[node as usize].push(Remote { shard, key, item });
    }

    /// Queues an event on a specific shard.
    #[inline(always)]
    pub(crate) fn send_to_shard(&mut self, world: &World, shard: u16, mut key: OrderKey, item: Item<M>) {
        if shard == self.shard {
            if self.by_actor {
                self.keep(world, key, item);
            } else {
                self.queue.push(key, item);
            }
            return;
        }
        if key.at < self.window_end {
            // Shorter than the lookahead: the receiver may already be past this time. Deliver at the next window
            // start instead (deterministically). Route changes aren't timing-critical, so they aren't counted.
            if !matches!(item, Item::Topology { .. } | Item::Slice { .. }) {
                let error = self.window_end - key.at;
                self.stats.lookahead_violations += 1;
                self.stats.max_lookahead_violation = self.stats.max_lookahead_violation.max(error);
            }
            key.at = self.window_end;
        }
        self.outbound_min = self.outbound_min.min(key.at);
        self.stats.remote_sends += 1;
        self.outbox[usize::from(shard)].push((key, item));
    }

    /// Notes that something would have come `error` too early for its receiver.
    fn note_violation(&mut self, error: SimDuration) {
        self.stats.lookahead_violations += 1;
        self.stats.max_lookahead_violation = self.stats.max_lookahead_violation.max(error);
    }

    /// While running by actor, an event for this shard: into the calendar, if it's for one of its actors.
    fn keep(&mut self, world: &World, mut key: OrderKey, item: Item<M>) {
        let (dst, edge, msg) = match item {
            Item::Message { dst, msg } => (dst, None, msg),
            Item::Routed { dst, edge, msg } => (dst, Some(edge), msg),
            item => {
                if key.at < self.round_end {
                    // In the midst of a round: takes effect after it, for everyone.
                    if !matches!(item, Item::Topology { .. } | Item::Slice { .. }) {
                        self.note_violation(self.round_end - key.at);
                    }
                    key.at = self.round_end;
                }
                self.queue.push(key, item);
                return;
            }
        };
        if key.at < self.round_end && key.src != dst {
            // Shorter than a round: the receiver may have had its turn already. As between shards, it is delivered as
            // soon as it can be.
            self.note_violation(self.round_end - key.at);
            key.at = self.round_end;
        }
        self.add(world, key, dst, edge, msg);
    }

    /// While running by actor, adds an event for one of this shard's actors.
    fn add(&mut self, world: &World, key: OrderKey, dst: ActorId, edge: Option<EdgeIdx>, msg: M) {
        let Some(slot) = world.locate(dst) else {
            self.stats.dropped_unknown += 1;
            return;
        };
        let to = Place::new(slot.store, slot.index);
        if let Err(Mail { msg, .. }) = self.calendar.add_mail(Mail { key, to, edge, msg }) {
            let item = match edge {
                Some(edge) => Item::Routed { dst, edge, msg },
                None => Item::Message { dst, msg },
            };
            self.queue.push(key, item); // (far ahead)
        }
    }

    /// Sends `msg` on along the `edges` of a route to this shard's actors, each at `base` plus the edge's delay (with
    /// jitter), but not before `earliest`. The send is `src`'s with this sequence number, wherever it was made.
    pub(crate) fn spread(
        &mut self,
        world: &World,
        edges: Edges,
        (src, seq): (ActorId, u64),
        base: SimTime,
        earliest: SimTime,
        msg: &M,
    ) where
        M: Clone,
    {
        self.stats.routed_sends += edges.len() as u64;
        let Some((shortest, longest)) = edges.delays() else {
            return;
        };
        let earliest = earliest.max(self.round_end);
        let reach = if self.by_actor {
            self.calendar.reach()
        } else {
            SimTime::ZERO..SimTime::ZERO
        };
        // (By far the most common.)
        if world.jitter == Jitter::None && base + shortest >= earliest.max(reach.start) && base + longest < reach.end {
            self.calendar.add_send((src, seq), base, edges, msg.clone());
            return;
        }
        let mut near = Vec::new();
        for e in edges.iter() {
            let target = self.actor_at(e.to);
            let mut at = base + world.jitter.apply(e.delay(), world.seed, src, seq, target, e.edge.0);
            if at < earliest {
                // Shorter than the window (or round) it was sent in: a connection added during a run, or jitter beyond
                // its allowance. As for any message between shards, delivered as soon as it can be, and counted.
                self.note_violation(earliest - at);
                at = earliest;
            }
            if reach.contains(&at)
                && let Some(e) = e.with_delay(at - base)
            {
                near.push(e);
                continue;
            }
            let key = OrderKey {
                at,
                src,
                seq,
                sub: e.edge.0,
            };
            let item = Item::Routed {
                dst: target,
                edge: e.edge,
                msg: msg.clone(),
            };
            self.queue.push(key, item);
        }
        if !near.is_empty() {
            self.calendar.add_send((src, seq), base, Edges::new(&near), msg.clone());
        }
    }

    /// The actor at `place`.
    #[inline(always)]
    pub(crate) fn actor_at(&self, place: Place) -> ActorId {
        ActorId::from_parts(self.blocks[place.store()], place.index() as u16)
    }

    /// When this shard's next event is.
    pub(crate) fn next_at(&mut self) -> SimTime {
        let next = self.queue.peek_key().map_or(SimTime::MAX, |k| k.at);
        if self.by_actor {
            next.min(self.calendar.next_at())
        } else {
            next
        }
    }

    /// How many events are waiting here.
    pub(crate) fn pending(&self) -> usize {
        self.queue.len() + self.calendar.len()
    }

    /// Moves the events in the calendar to the queue.
    pub(crate) fn empty_calendar(&mut self)
    where
        M: Clone,
    {
        for Mail { key, to, edge, msg } in self.calendar.drain() {
            let dst = self.actor_at(to);
            let item = match edge {
                Some(edge) => Item::Routed { dst, edge, msg },
                None => Item::Message { dst, msg },
            };
            self.queue.push(key, item);
        }
    }
}

/// Type-erased storage for one ID block's actors (all of one Rust type). Dispatch is one virtual call; inside it
/// the actor's handlers are called statically.
pub(crate) trait KindStore<M, E>: Send {
    fn dispatch(
        &mut self,
        index: u32,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        key: OrderKey,
        item: Item<M>,
    );
    fn start(&mut self, index: u32, core: &mut Core<M, E>, routes: &Routes, world: &World, now: SimTime, me: ActorId);
    /// The turn of the actor at `place`, with its events in `round`, which the cursor is at. Returns when it does
    /// something by itself next (see [`Actor::restless`]).
    #[allow(clippy::too_many_arguments)]
    fn turn(
        &mut self,
        place: Place,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        from: SimTime,
        round: &Round<M>,
        cursor: &mut Cursor,
        limit: &Limit,
    ) -> Option<SimTime>;
    /// The actors here that do something by themselves, and when.
    fn restless(&self) -> Vec<(u32, SimTime)>;
    /// Tells an actor that there are no more turns.
    fn end_turns(
        &mut self,
        index: u32,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        now: SimTime,
        me: ActorId,
    );
    fn prefetch(&self, index: u32, edge: EdgeIdx);
    /// Likewise for all the signals an actor gets.
    fn prefetch_all(&self, index: u32, signals: &[Signal]);
    /// Fetches an actor itself ahead.
    fn fetch(&self, index: u32);
    /// Then, a little later, what it keeps elsewhere (see [`Actor::prefetch_turn`]).
    fn prefetch_turn(&self, index: u32);
    fn meta_mut(&mut self, index: u32) -> Option<&mut ActorMeta>;
    fn shrink_to_fit(&mut self);
    fn memory_bytes(&self) -> usize;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

pub(crate) struct Arena<A> {
    pub(crate) actors: Vec<A>,
    pub(crate) meta: Vec<ActorMeta>,
}

impl<A> Arena<A> {
    pub(crate) fn new() -> Self {
        Self {
            actors: Vec::new(),
            meta: Vec::new(),
        }
    }
}

/// Runs a handler; with panic isolation on, a panic disables the actor instead of unwinding.
#[inline(always)]
fn guarded<M, E>(
    core: &mut Core<M, E>,
    meta: &mut ActorMeta,
    me: ActorId,
    now: SimTime,
    handler: impl FnOnce(&mut Core<M, E>, &mut ActorMeta),
) {
    if meta.failed {
        core.stats.dropped_failed += 1;
        return;
    }
    if let Err(panic) = caught(core.isolate_panics, || handler(core, meta)) {
        note_failure(core, meta, me, now, &*panic);
    }
}

/// Runs a handler. If `isolate`, a panic comes back instead of unwinding.
#[inline(always)]
fn caught(isolate: bool, handler: impl FnOnce()) -> std::thread::Result<()> {
    if isolate {
        catch_unwind(AssertUnwindSafe(handler))
    } else {
        handler();
        Ok(())
    }
}

/// Disables an actor whose handler panicked.
#[cold]
fn note_failure<M, E>(
    core: &mut Core<M, E>,
    meta: &mut ActorMeta,
    me: ActorId,
    now: SimTime,
    panic: &(dyn Any + Send),
) {
    meta.failed = true;
    let message = panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".to_string());
    core.system.publish(now, SystemEvent::ActorFailed { id: me, message });
}

impl<M: Clone + 'static, E: 'static, A: Actor<M, E>> KindStore<M, E> for Arena<A> {
    fn dispatch(
        &mut self,
        index: u32,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        key: OrderKey,
        item: Item<M>,
    ) {
        let i = index as usize;
        let me = match &item {
            Item::Message { dst, .. } | Item::Routed { dst, .. } => *dst,
            _ => unreachable!("only messages are dispatched to actors"),
        };
        let actor = &mut self.actors[i];
        guarded(core, &mut self.meta[i], me, key.at, |core, meta| {
            let mut ctx = Ctx {
                now: key.at,
                me,
                meta,
                core,
                routes,
                world,
            };
            match item {
                Item::Message { msg, .. } => actor.on_message(&mut ctx, key.src, msg),
                Item::Routed { edge, msg, .. } => actor.on_route_message(&mut ctx, key.src, edge, msg),
                _ => unreachable!(),
            }
        });
    }

    fn start(&mut self, index: u32, core: &mut Core<M, E>, routes: &Routes, world: &World, now: SimTime, me: ActorId) {
        let i = index as usize;
        let actor = &mut self.actors[i];
        guarded(core, &mut self.meta[i], me, now, |core, meta| {
            let mut ctx = Ctx {
                now,
                me,
                meta,
                core,
                routes,
                world,
            };
            actor.on_start(&mut ctx);
        });
    }

    fn turn(
        &mut self,
        place: Place,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        from: SimTime,
        round: &Round<M>,
        cursor: &mut Cursor,
        limit: &Limit,
    ) -> Option<SimTime> {
        let i = place.index() as usize;
        let actor = &mut self.actors[i];
        let meta = &mut self.meta[i];
        let part = round.part(cursor, place);
        if meta.failed {
            core.stats.dropped_failed += part.len() as u64;
            return None;
        }
        let (me, isolate) = (core.actor_at(place), core.isolate_panics);
        let ctx = Ctx {
            now: from,
            me,
            meta,
            core,
            routes,
            world,
        };
        // (Made where it stays: it is large enough that moving it would take a good part of a short turn.)
        let mut turn = Turn::new(ctx, part, limit);
        let result = caught(isolate, || {
            actor.on_turn(&mut turn);
            turn.deliver_rest(actor);
            turn.finish();
        });
        if let Err(panic) = result {
            note_failure(core, meta, me, from, &*panic);
        }
        core.to_self.clear();
        if meta.failed { None } else { actor.restless() }
    }

    fn restless(&self) -> Vec<(u32, SimTime)> {
        let actors = self.actors.iter().zip(&self.meta).enumerate();
        actors
            .filter(|(_, (_, meta))| !meta.failed)
            .filter_map(|(i, (actor, _))| Some((i as u32, actor.restless()?)))
            .collect()
    }

    fn end_turns(
        &mut self,
        index: u32,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        now: SimTime,
        me: ActorId,
    ) {
        let i = index as usize;
        let actor = &mut self.actors[i];
        guarded(core, &mut self.meta[i], me, now, |core, meta| {
            let mut ctx = Ctx {
                now,
                me,
                meta,
                core,
                routes,
                world,
            };
            actor.on_turns_end(&mut ctx);
        });
    }

    fn prefetch(&self, index: u32, edge: EdgeIdx) {
        if let Some(actor) = self.actors.get(index as usize) {
            actor.prefetch(edge);
        }
    }

    fn fetch(&self, index: u32) {
        if let Some(actor) = self.actors.get(index as usize) {
            fetch_ahead(actor);
            fetch_ahead(&self.meta[index as usize]);
        }
    }

    fn prefetch_turn(&self, index: u32) {
        if let Some(actor) = self.actors.get(index as usize) {
            actor.prefetch_turn();
        }
    }

    fn prefetch_all(&self, index: u32, signals: &[Signal]) {
        if let Some(actor) = self.actors.get(index as usize) {
            for s in signals {
                actor.prefetch(EdgeIdx(s.edge));
            }
        }
    }

    fn meta_mut(&mut self, index: u32) -> Option<&mut ActorMeta> {
        self.meta.get_mut(index as usize)
    }

    fn shrink_to_fit(&mut self) {
        self.actors.shrink_to_fit();
        self.meta.shrink_to_fit();
    }

    fn memory_bytes(&self) -> usize {
        self.actors.capacity() * size_of::<A>() + self.meta.capacity() * size_of::<ActorMeta>()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Settings each shard needs.
#[derive(Copy, Clone, Debug)]
pub(crate) struct ShardSettings {
    pub(crate) shards: usize,
    pub(crate) node: u32,
    pub(crate) nodes: u32,
    pub(crate) trace: bool,
    pub(crate) isolate_panics: bool,
    pub(crate) spatial_cell: f64,
}

/// One shard.
pub(crate) struct Shard<M, E> {
    pub(crate) core: Core<M, E>,
    pub(crate) stores: Vec<Box<dyn KindStore<M, E>>>,
    pub(crate) pending_starts: Vec<ActorId>,
    pub(crate) routes: Routes,
    /// While running by actor, the actors that do things by themselves.
    restless: Restless,
    /// Who computes some of the actors together, in steps (see [`crate::steps`]).
    pub(crate) stepping: Option<Stepping<M, E>>,
    /// What the queue had for the current round, in order.
    queued: VecDeque<(OrderKey, Item<M>)>,
    queued_room: Room,
    /// The events of the current round.
    round: Round<M>,
    pub(crate) pacing: PacingStats,
    /// Members of each group that live on this shard, indexed by group.
    pub(crate) groups: Vec<Vec<ActorId>>,
    pub(crate) spatial: SpatialIndex,
    /// Time of the latest delivered event.
    pub(crate) last_event: SimTime,
    /// Wall time spent waiting for the other shards (and nodes) at window ends.
    pub(crate) sync_wait: std::time::Duration,
    /// The run's state is to be saved once all nodes have come here (one already has), and whether the last epoch went that
    /// far.
    save_at: Option<(SimTime, bool)>,
    /// How many events the actors here handled in the current run, by partition.
    handled: EventCounts,
    /// Reused buffer for draining mailboxes.
    spare: Batch<M>,
    spare_room: Room,
}

/// The shared state of one multi-shard run.
pub(crate) struct RunShared<'a, M, E> {
    pub(crate) world: &'a World,
    /// `mailboxes[from * n + to]`: cross-shard messages from one shard to another, handed over once per window.
    pub(crate) mailboxes: Vec<Mutex<Batch<M>>>,
    pub(crate) barrier: WindowBarrier,
    pub(crate) clock: &'a ClockHandle,
    pub(crate) control: &'a ControlShared<M, E>,
    pub(crate) stop_epoch: u64,
    /// The cluster, if this runtime is one node of several.
    pub(crate) link: Option<&'a dyn Link<M>>,
    pub(crate) activity: &'a Activity,
    /// See [`Self::agree`].
    pub(crate) agreed: AtomicU64,
}

impl<M, E> RunShared<'_, M, E> {
    fn stop_requested(&self) -> bool {
        self.clock.stop_epoch() != self.stop_epoch
    }

    fn should_abort(&self) -> bool {
        self.stop_requested() || self.barrier.is_poisoned()
    }

    /// Whether the run's state is to be saved: someone here wants it, or another node waits for this one to join in.
    fn wants_save(&self) -> bool {
        self.control.wants_save() || self.link.is_some_and(|link| !link.is_lockstep() && link.is_called())
    }

    /// Whether the shards go through this window (they are counted from 1), as the first of them to ask finds. A stop can
    /// come when one shard has gone ahead and another hasn't: if that one stayed behind, its events would be in the past
    /// when the run goes on.
    fn agree(&self, window: u64, goes: bool) -> bool {
        let first = |agreed: u64| (agreed >> 1 < window).then_some(window << 1 | u64::from(goes));
        match self.agreed.fetch_update(Ordering::AcqRel, Ordering::Acquire, first) {
            Ok(_) => goes,
            Err(agreed) => agreed & 1 == 1,
        }
    }
}

/// What a run asks of each shard.
#[derive(Copy, Clone, Debug)]
pub(crate) struct RunPlan {
    pub(crate) start: SimTime,
    /// Process events before this time.
    pub(crate) end: SimTime,
    /// The shortest delay between this node's shards.
    pub(crate) lookahead: SimDuration,
    /// The shortest delay between nodes (on this node's side).
    pub(crate) node_lookahead: SimDuration,
    /// How long rounds are, if the shards run by actor (see [`crate::turns`]), and how far ahead its routes reach.
    pub(crate) rounds: Option<(SimDuration, SimDuration)>,
    /// If some actors are computed in steps: `start` and `end`, and all windows, are between two steps then.
    pub(crate) steps: Option<StepClock>,
    /// Longest window while paced, so shards never run more than this far ahead of the clock.
    pub(crate) max_paced_window: SimDuration,
    /// Longest window in any case, so events are handed to subscribers at least this often.
    pub(crate) max_window: SimDuration,
    pub(crate) spin_threshold: Duration,
    /// Warn (once) when the simulation falls this far behind the clock.
    pub(crate) keep_up_warning: Duration,
}

/// How a shard's part of a run ended.
#[derive(Copy, Clone, Debug)]
pub(crate) struct ShardOutcome {
    /// Everything before this time has been processed by this shard.
    pub(crate) processed: SimTime,
    pub(crate) stopped: bool,
}

/// The next window (or epoch: how far the nodes go before they check in again), at most `span` long: from the next
/// event, or following the clock. Called by whichever shard reaches the barrier last.
fn next_window(plan: &RunPlan, clock: &ClockHandle, last_end: SimTime, next: SimTime, span: SimDuration) -> Window {
    let (_, state) = clock.snapshot();
    let mut start = next;
    if !matches!(state, ClockState::Unpaced) {
        // Follow the clock through idle stretches instead of jumping to the next event, so live input injected
        // meanwhile is processed promptly.
        if let Some(horizon) = state.horizon(Instant::now()) {
            start = start.min(horizon.max(last_end));
        }
    }
    let start = start.min(plan.end);
    let end = start.saturating_add(span.max(SimDuration::NANOSECOND)).min(plan.end);
    Window { start, end }
}

struct Window {
    start: SimTime,
    end: SimTime,
}

impl Window {
    /// Running by actor, has it end where a day of the shards' calendars does, so it isn't cut into more rounds than
    /// necessary. (Only for windows this node has to itself: others may have days of another length.)
    fn aligned(mut self, plan: &RunPlan) -> Self {
        if let Some((day, _)) = plan.rounds
            && self.end < plan.end
        {
            let past = self.end.as_nanos() % day.as_nanos();
            if past < (self.end - self.start).as_nanos() {
                self.end = SimTime::from_nanos(self.end.as_nanos() - past);
            }
        }
        self
    }

    /// With actors that are computed in steps, has it end between two steps (it starts there).
    fn in_steps(mut self, plan: &RunPlan) -> Self {
        if let Some(clock) = plan.steps
            && self.end < plan.end
        {
            let next = clock.floor(self.start) + clock.step();
            self.end = clock.floor(self.end).max(next).min(plan.end);
        }
        self
    }
}

/// The longest window with this lookahead between shards.
fn window_span(plan: &RunPlan, clock: &ClockHandle, lookahead: SimDuration) -> SimDuration {
    let paced = !matches!(clock.snapshot().1, ClockState::Unpaced);
    if paced {
        lookahead.min(plan.max_paced_window)
    } else {
        lookahead
    }
    .min(plan.max_window)
}

impl<M: Clone + 'static, E: Clone + 'static> Shard<M, E> {
    pub(crate) fn new(
        index: u16,
        queue: Queue<Item<M>>,
        events: EventOut<E>,
        system: Arc<SystemBus>,
        handled: EventCounts,
        settings: ShardSettings,
    ) -> Self {
        Self {
            core: Core {
                node: settings.node,
                shard: index,
                queue,
                blocks: Vec::new(),
                events,
                stats: Stats::default(),
                fields: Vec::new(),
                outbox: (0..settings.shards).map(|_| Vec::new()).collect(),
                remote: (0..settings.nodes).map(|_| Vec::new()).collect(),
                outbound_min: SimTime::MAX,
                window_end: SimTime::ZERO,
                epoch_end: SimTime::ZERO,
                away_min: SimTime::MAX,
                lookahead_proposal: SimDuration::MAX,
                node_lookahead_proposal: SimDuration::MAX,
                system,
                isolate_panics: settings.isolate_panics,
                trace: settings.trace.then(Vec::new),
                by_actor: false,
                calendar: Calendar::new(SimDuration::NANOSECOND, SimDuration::ZERO),
                rounds: None,
                round: SimDuration::MAX,
                round_end: SimTime::ZERO,
                last_event: SimTime::ZERO,
                to_self: ToSelf::default(),
                homes: Vec::new(),
                actors: 0,
                topology_added: 0,
                topology_pruned: 0,
                last_topology_notice: Instant::now(),
            },
            stores: Vec::new(),
            pending_starts: Vec::new(),
            routes: Routes::default(),
            restless: Restless::default(),
            stepping: None,
            queued: VecDeque::new(),
            queued_room: Room::default(),
            round: Round::default(),
            pacing: PacingStats::default(),
            groups: Vec::new(),
            spatial: SpatialIndex::new(settings.spatial_cell),
            save_at: None,
            last_event: SimTime::ZERO,
            sync_wait: std::time::Duration::ZERO,
            handled,
            spare: Vec::new(),
            spare_room: Room::default(),
        }
    }

    /// The actor with this ID, if it lives on this shard and is of type `A`.
    pub(crate) fn actor_mut<A: Actor<M, E>>(&mut self, world: &World, id: ActorId) -> Option<&mut A> {
        let slot = self.slot_of::<A>(world, id)?;
        // (After a change, the stepper takes them over afresh.)
        self.release();
        self.actor_in(slot)
    }

    /// Likewise, to look at it.
    pub(crate) fn actor<A: Actor<M, E>>(&mut self, world: &World, id: ActorId) -> Option<&A> {
        let slot = self.slot_of::<A>(world, id)?;
        if let Some(stepping) = &mut self.stepping {
            stepping.show(&mut self.stores, slot.store as usize, slot.index);
        }
        self.actor_in(slot).map(|actor| &*actor)
    }

    /// Where the actor with this ID is, if it lives on this shard and is of type `A`.
    fn slot_of<A: Actor<M, E>>(&self, world: &World, id: ActorId) -> Option<Slot> {
        let theirs = |slot: &Slot| {
            slot.shard == self.core.shard && world.kind_types[usize::from(slot.kind)] == TypeId::of::<A>()
        };
        world.locate(id).filter(theirs)
    }

    fn actor_in<A: Actor<M, E>>(&mut self, slot: Slot) -> Option<&mut A> {
        let store = self.stores[slot.store as usize].as_any_mut();
        store.downcast_mut::<Arena<A>>()?.actors.get_mut(slot.index as usize)
    }

    pub(crate) fn set_observed(&mut self, world: &World, id: ActorId, observed: bool) -> bool {
        let Some(slot) = world.locate(id).filter(|s| s.shard == self.core.shard) else {
            return false;
        };
        // (The stepper asks who is observed when it takes over.)
        self.release();
        match self.stores[slot.store as usize].meta_mut(slot.index) {
            Some(meta) => {
                meta.observed = observed;
                true
            }
            None => false,
        }
    }

    /// Notes a route change on the route owner's shard: where the route now reaches. Returns whether the route is
    /// owned here (and its target exists), and where the change itself goes: the slice of the target's shard.
    pub(crate) fn note_topology(
        &mut self,
        world: &World,
        owner: ActorId,
        mut op: TopologyOp,
    ) -> (bool, Option<Forward>) {
        let owned = world.dir.home(owner) == Some((world.dir.node, self.core.shard));
        let target = match &op {
            TopologyOp::Connect(edge) => edge.target,
            TopologyOp::Prune { target, .. } => *target,
        };
        let (Some((node, shard)), true) = (world.dir.home(target), owned) else {
            return (false, None);
        };
        if let TopologyOp::Connect(edge) = &mut op {
            if node != world.dir.node {
                edge.delay = edge.delay.max(world.node_delay);
                let beyond = self.routes.beyond.entry(owner).or_default();
                beyond.add_node(node, edge.delay);
                // The nodes' next epoch must be no longer than this already (the target's node proposes it too, but
                // only once the change gets there).
                self.core.propose_between_nodes(world, edge.delay);
            } else if shard != self.core.shard {
                let beyond = self.routes.beyond.entry(owner).or_default();
                beyond.add_shard(shard, edge.delay);
            }
        }
        (true, Some(Forward { node, shard, op }))
    }

    /// Applies a route change to this shard's slice of the route. Returns `true` if it was applied (for a prune:
    /// the edge was found).
    pub(crate) fn apply_slice(&mut self, world: &World, owner: ActorId, op: TopologyOp) -> bool {
        let Some((node, shard)) = world.dir.home(owner) else {
            return false;
        };
        match op {
            TopologyOp::Connect(edge) => {
                // From another shard or node: the edge may shorten the lookahead between them.
                if node != world.dir.node {
                    self.core.propose_between_nodes(world, edge.delay);
                } else if shard != self.core.shard {
                    let delay = edge.delay.saturating_sub(world.jitter.max_reduction());
                    self.core.lookahead_proposal = self.core.lookahead_proposal.min(delay.max(SimDuration::NANOSECOND));
                } else {
                    let delay = edge.delay.saturating_sub(world.jitter.max_reduction());
                    // (Rounds are whole steps. What would arrive sooner arrives at the end of a round.)
                    let delay = (self.stepping.as_ref()).map_or(delay, |s| s.clock.whole(delay));
                    self.core.round = self.core.round.min(delay.max(SimDuration::NANOSECOND));
                }
                let Some(slot) = world.locate(edge.target) else {
                    return false;
                };
                let edge = Edge::new(edge, Place::new(slot.store, slot.index));
                self.routes.slices.add(owner, [edge]);
                self.core.topology_added += 1;
                true
            }
            TopologyOp::Prune { target, edge } => {
                let Some(slot) = world.locate(target) else {
                    return false;
                };
                let found = self
                    .routes
                    .slices
                    .remove(owner, Place::new(slot.store, slot.index), edge);
                self.core.topology_pruned += u64::from(found);
                found
            }
        }
    }

    /// A route change on the owner's shard, during a run: noted here, then applied to the target's slice (here, or
    /// sent on to its shard). Returns whether the route is owned here (and, if the slice is here too, whether the
    /// change applied).
    pub(crate) fn change_route_now(&mut self, world: &World, key: OrderKey, owner: ActorId, op: TopologyOp) -> bool {
        let (owned, forward) = self.note_topology(world, owner, op);
        match forward {
            Some(f) if f.node == world.dir.node && f.shard == self.core.shard => self.apply_slice(world, owner, f.op),
            Some(f) => {
                let item = Item::Slice {
                    owner,
                    op: Box::new(f.op),
                };
                if f.node == world.dir.node {
                    self.core.send_to_shard(world, f.shard, key, item);
                } else {
                    self.core.send_to_node(f.node, f.shard, key, item);
                }
                owned
            }
            None => owned,
        }
    }

    /// Delivers a send along a route to this shard's slice of it: each edge's event, at `base` plus the edge's
    /// delay (with jitter), keyed by the send's sender and sequence number and the receiver's edge index, exactly as
    /// if the sender had queued them itself.
    fn expand(&mut self, world: &World, key: OrderKey, base: SimTime, msg: &M) {
        // (Sent to every shard of this node: not all have a slice.)
        if let Some(edges) = self.routes.slices.get(key.src) {
            self.core.spread(world, edges, (key.src, key.seq), base, key.at, msg);
        }
    }

    pub(crate) fn run_starts(&mut self, world: &World, now: SimTime) {
        for id in std::mem::take(&mut self.pending_starts) {
            let slot = world.locate(id).expect("spawned actor is in the directory");
            if let Some(trace) = &mut self.core.trace {
                trace.push(TraceEntry {
                    dst: id,
                    key: OrderKey {
                        at: now,
                        src: ActorId::COORDINATOR,
                        seq: 0,
                        sub: 0,
                    },
                    kind: DeliveryKind::Start,
                });
            }
            self.stores[slot.store as usize].start(slot.index, &mut self.core, &self.routes, world, now, id);
            self.core.stats.started += 1;
        }
    }

    /// Runs the control commands queued for this shard.
    pub(crate) fn apply_commands(&mut self, control: &ControlShared<M, E>, world: &World, window_start: SimTime) {
        for command in control.take(self.core.shard) {
            command(self, world, window_start);
        }
    }

    pub(crate) fn deliver(&mut self, world: &World, key: OrderKey, item: Item<M>) {
        self.last_event = key.at;
        match item {
            Item::Message { .. } | Item::Routed { .. } => self.deliver_to_actor(world, key, item),
            Item::Broadcast { target, msg } => match *target {
                Target::Group(group) => {
                    let members = self.groups.get(group.0 as usize).cloned().unwrap_or_default();
                    for dst in members {
                        self.deliver_to_actor(world, key, Item::Message { dst, msg: msg.clone() });
                    }
                }
                Target::Region(region) => {
                    let Self { spatial, core, .. } = self;
                    spatial.for_each_within(region.center, region.radius, |dst, distance| {
                        let travel = region.delay_at(distance) - region.base_delay;
                        let at_target = OrderKey {
                            at: key.at + travel,
                            ..key
                        };
                        core.queue.push(at_target, Item::Message { dst, msg: msg.clone() });
                    });
                }
            },
            Item::Field { field, update } => self.core.fields[usize::from(field)].apply_any(key.at, update),
            Item::Topology { owner, op } => {
                self.change_route_now(world, key, owner, *op);
            }
            Item::Fanout { base, msg } => self.expand(world, key, base, &msg),
            Item::Slice { owner, op } => {
                self.apply_slice(world, owner, *op);
            }
        }
    }

    /// When the queue moves on to its next few events, has their receivers fetch what they need for them.
    #[inline(always)]
    fn prefetch(&mut self, world: &World) {
        let Queue::Wheel(queue) = &mut self.core.queue else {
            return;
        };
        let Some(items) = queue.next_batch() else { return };
        for item in items {
            if let Item::Routed { dst, edge, .. } = item
                && let Some(slot) = world.locate(*dst)
            {
                self.stores[slot.store as usize].prefetch(slot.index, *edge);
            }
        }
    }

    fn deliver_to_actor(&mut self, world: &World, key: OrderKey, item: Item<M>) {
        let (dst, kind) = match &item {
            Item::Message { dst, .. } => (*dst, DeliveryKind::Message),
            Item::Routed { dst, edge, .. } => (*dst, DeliveryKind::Routed(*edge)),
            _ => unreachable!(),
        };
        let Some(slot) = world.locate(dst) else {
            self.core.stats.dropped_unknown += 1;
            return;
        };
        debug_assert_eq!(slot.shard, self.core.shard, "delivered to the wrong shard");
        if let Some(trace) = &mut self.core.trace {
            trace.push(TraceEntry { dst, key, kind });
        }
        self.stores[slot.store as usize].dispatch(slot.index, &mut self.core, &self.routes, world, key, item);
        self.core.stats.delivered += 1;
        // (Only this shard writes it: no need for an atomic addition.)
        let handled = &self.handled[slot.counted as usize];
        handled.store(handled.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
        self.core.stats.routed_delivered += u64::from(matches!(kind, DeliveryKind::Routed(_)));
    }

    /// Prepares for running by actor from `now` on, or event by event.
    fn begin_rounds(&mut self, world: &World, rounds: Option<(SimDuration, SimDuration)>, now: SimTime) {
        self.core.rounds = rounds;
        self.core.round = SimDuration::MAX;
        let Some((day, ahead)) = rounds else {
            self.end_rounds(world, now);
            return;
        };
        let core = &mut self.core;
        core.round = day;
        core.homes = vec![Home { counted: 0, before: 0 }; self.stores.len()];
        core.actors = 0;
        let here = |e: &&BlockEntry| e.node == world.dir.node && e.shard == core.shard;
        for entry in &world.dir.blocks {
            if let Some(entry) = entry.as_ref().filter(here) {
                core.homes[entry.store as usize] = Home {
                    counted: entry.counted,
                    before: entry.count,
                };
            }
        }
        for home in &mut core.homes {
            core.actors += std::mem::replace(&mut home.before, core.actors);
        }
        if !core.calendar.fits(day, ahead) {
            core.empty_calendar();
            core.calendar = Calendar::new(day, ahead);
        }
        core.calendar.go_to(now);
        core.events.flush(core.by_actor);
        core.by_actor = true;
        self.restless.take();
        if let Some(stepping) = &mut self.stepping {
            stepping.look(&self.stores);
        }
        for (store, actors) in self.stores.iter().enumerate() {
            if self.stepping.as_ref().is_some_and(|s| s.is_theirs(store)) {
                continue;
            }
            for (i, due) in actors.restless() {
                self.restless.push(Place::new(store as u32, i), due);
            }
        }
    }

    /// Goes on event by event from `now` on.
    fn end_rounds(&mut self, world: &World, now: SimTime) {
        if !self.core.by_actor {
            return;
        }
        self.stop_turns();
        self.core.empty_calendar();
        let mut places = self.restless.take();
        if let Some(stepping) = &self.stepping {
            let theirs = |entry: &&BlockEntry| {
                entry.node == world.dir.node
                    && entry.shard == self.core.shard
                    && stepping.is_theirs(entry.store as usize)
            };
            let entries = world.dir.blocks.iter().flatten().filter(theirs);
            places.extend(entries.flat_map(|e| (0..e.count).map(|i| Place::new(e.store, i))));
            places.sort_unstable();
        }
        for place in places {
            let me = self.core.actor_at(place);
            self.stores[place.store()].end_turns(place.index(), &mut self.core, &self.routes, world, now, me);
        }
    }

    /// Has the actors' states with them, and new events go to the queue.
    fn stop_turns(&mut self) {
        self.release();
        self.core.events.flush(true);
        self.core.by_actor = false;
    }

    /// Does something between rounds, with the actors' states with them and new events going to the queue, as when running
    /// event by event. A run by actor then goes on as before. (Its events are in the calendar, too, not only in the queue.)
    #[cfg(feature = "serde")]
    pub(crate) fn between_turns<R>(&mut self, world: &World, now: SimTime, what: impl FnOnce(&mut Self) -> R) -> R {
        if !self.core.by_actor {
            return what(self);
        }
        let (rounds, round) = (self.core.rounds, self.core.round);
        self.stop_turns();
        let done = what(self);
        self.begin_rounds(world, rounds, now);
        self.core.round = round;
        done
    }

    /// Forgets all that is to come. (The stepper, if there is one, gives the actors' states back first.)
    #[cfg(feature = "serde")]
    pub(crate) fn forget_events(&mut self) {
        self.release();
        self.pending_starts = Vec::new();
        self.core.empty_calendar();
        while self.core.queue.pop().is_some() {}
        self.core.outbox.iter_mut().for_each(Vec::clear);
        self.core.remote.iter_mut().for_each(Vec::clear);
    }

    /// Whether all actors in this store are the stepper's.
    #[cfg(feature = "serde")]
    pub(crate) fn is_stepped(&self, store: u32) -> bool {
        self.stepping.as_ref().is_some_and(|s| s.is_theirs(store as usize))
    }

    /// Has the stepper, if there is one, give the actors' states back to them. (It takes them over again before the next
    /// round.)
    fn release(&mut self) {
        if let Some(stepping) = &mut self.stepping {
            stepping.release(&mut self.stores, &self.core.blocks);
        }
    }

    /// Whether actors do things by themselves: then no time is skipped.
    fn is_restless(&self) -> bool {
        self.stepping.is_some() || !self.restless.is_empty()
    }

    /// Handles all events before `end`, by actor, in rounds.
    fn run_rounds(&mut self, world: &World, start: SimTime, end: SimTime) {
        if let Some(stepping) = &mut self.stepping {
            stepping.hold(&mut self.stores, &self.core.blocks, start);
        }
        let mut from = start;
        loop {
            if !self.is_restless() {
                from = from.max(self.core.next_at());
            }
            if from >= end {
                return;
            }
            let day_end = self.core.calendar.day_end(from);
            // (Rounds of whole steps begin with one, but for the first.)
            let begin = self.stepping.as_ref().map_or(from, |s| s.clock.floor(from));
            from = self.run_round(world, from, end.min(day_end).min(begin.saturating_add(self.core.round)));
        }
    }

    /// One round: each actor's events from `from` on, before `to`. Returns how far it got.
    fn run_round(&mut self, world: &World, mut from: SimTime, mut to: SimTime) -> SimTime {
        while let Some(event) = self.core.queue.pop_before(to) {
            self.queued.push_back(event);
        }
        let mut queued = self.queued.len();
        if self.stepping.is_some() {
            // Whole steps: what changes for all of them is changed at the beginning.
            self.core.round_end = to;
            self.core.calendar.go_to(from);
            while let Some((key, item)) = self.collect(world, to) {
                self.deliver(world, key, item);
            }
            self.release_queued(queued);
            self.take_turns(world, from, Limit::Time(to));
            self.core.round_end = SimTime::ZERO;
            return to;
        }
        let changes = self.queued.iter().filter(|(_, item)| item.changes_what_is_shared());
        let changes: Vec<OrderKey> = changes.map(|(key, _)| *key).collect();
        self.round.split(&mut self.core.calendar, from, to, &changes);
        loop {
            self.core.round_end = to;
            self.core.calendar.go_to(from);
            let change = self.collect(world, to);
            if self.queued.is_empty() {
                self.release_queued(std::mem::take(&mut queued));
            }
            let limit = change.as_ref().map_or(Limit::Time(to), |(key, _)| Limit::Event(*key));
            self.take_turns(world, from, limit);
            let Some((key, item)) = change else {
                break;
            };
            from = key.at;
            self.deliver(world, key, item);
            // (A new connection can be shorter than the round. Then the round ends sooner.)
            let sooner = from.saturating_add(self.core.round);
            if sooner < to {
                to = sooner;
                self.round.unsplit(&mut self.core.calendar);
            }
        }
        self.core.round_end = SimTime::ZERO;
        // (There are some only if it ended sooner.)
        for (key, item) in self.queued.drain(..) {
            self.core.queue.push(key, item);
        }
        to
    }

    /// Gives back the space of a burst, once nothing is left of the `held` events that the queue had for a round.
    fn release_queued(&mut self, held: usize) {
        if let Some(enough) = self.queued_room.after(held, self.queued.capacity()) {
            self.queued.shrink_to(enough);
        }
    }

    /// Adds what the queue had before `to` to the round, up to the first event that changes what actors share, which it
    /// returns.
    fn collect(&mut self, world: &World, to: SimTime) -> Option<(OrderKey, Item<M>)> {
        while self.queued.front().is_some_and(|(key, _)| key.at < to) {
            let (key, item) = self.queued.pop_front()?;
            match item {
                Item::Message { dst, msg } => self.add_to_round(world, key, dst, None, msg),
                Item::Routed { dst, edge, msg } => self.add_to_round(world, key, dst, Some(edge), msg),
                Item::Fanout { base, msg } => {
                    let round_end = std::mem::replace(&mut self.core.round_end, SimTime::ZERO);
                    self.expand(world, key, base, &msg);
                    self.core.round_end = round_end;
                }
                Item::Broadcast { target, msg } => match *target {
                    Target::Group(group) => {
                        for dst in self.groups.get(group.0 as usize).cloned().unwrap_or_default() {
                            self.add_to_round(world, key, dst, None, msg.clone());
                        }
                    }
                    Target::Region(region) => {
                        let mut reached = Vec::new();
                        self.spatial
                            .for_each_within(region.center, region.radius, |dst, distance| {
                                reached.push((dst, region.delay_at(distance) - region.base_delay));
                            });
                        for (dst, travel) in reached {
                            let at = key.at + travel;
                            self.core.add(world, OrderKey { at, ..key }, dst, None, msg.clone());
                        }
                    }
                },
                Item::Field { .. } | Item::Topology { .. } | Item::Slice { .. } => return Some((key, item)),
            }
        }
        None
    }

    fn add_to_round(&mut self, world: &World, key: OrderKey, dst: ActorId, edge: Option<EdgeIdx>, msg: M) {
        match world.locate(dst) {
            Some(slot) => self.round.add(Mail {
                key,
                to: Place::new(slot.store, slot.index),
                edge,
                msg,
            }),
            None => self.core.stats.dropped_unknown += 1,
        }
    }

    /// Gives every actor that has something to do before `limit` its turn.
    fn take_turns(&mut self, world: &World, from: SimTime, limit: Limit) {
        let Self {
            core,
            stores,
            routes,
            round,
            restless,
            stepping,
            handled,
            ..
        } = self;
        // (Only this shard writes these: no need for an atomic addition.)
        let count = |home: Home, events: u64| {
            let handled = &handled[home.counted as usize];
            handled.store(handled.load(Ordering::Relaxed) + events, Ordering::Relaxed);
        };
        if let Some(stepping) = stepping {
            stepping.gather(round, &mut core.calendar, from, limit.key(), &core.homes, core.actors);
            for (store, events) in stepping.take_counts() {
                count(core.homes[store], events);
                core.stats.delivered += events;
            }
        } else {
            round.gather(&mut core.calendar, from, limit.key(), &core.homes, core.actors, &mut ());
        }
        let mut cursor = Cursor::default();
        restless.begin(limit);
        core.to_self.limit = Some(limit.key());
        loop {
            loop {
                while let Some((place, signals)) = round.ahead(&mut cursor) {
                    stores[place.store()].prefetch_all(place.index(), signals);
                    while let Some(later) = round.beyond(&mut cursor) {
                        stores[later.store()].fetch(later.index());
                    }
                }
                if !round.sort_more(&mut cursor, &core.calendar, &core.homes, core.actors) {
                    break;
                }
            }
            let own = restless.next(0);
            let place = match (round.next_place(&cursor), own) {
                (Some(a), Some(b)) => a.min(b),
                (Some(place), None) | (None, Some(place)) => place,
                (None, None) => break,
            };
            if own == Some(place) {
                if let Some(later) = restless.next(8) {
                    stores[later.store()].fetch(later.index());
                }
                if let Some(soon) = restless.next(4) {
                    stores[soon.store()].prefetch_turn(soon.index());
                }
            }
            let home = core.homes[place.store()];
            let before = core.stats.delivered;
            let next = stores[place.store()].turn(place, core, routes, world, from, round, &mut cursor, &limit);
            // (What it did by itself counts as an event.)
            count(home, core.stats.delivered - before + u64::from(own == Some(place)));
            restless.went(place, next);
        }
        restless.end();
        core.to_self.limit = None;
        round.clear();
        if let Some(stepping) = stepping
            && let Limit::Time(to) = limit
        {
            stepping.run(core, routes, world, stores, from..to);
        }
        self.last_event = self.last_event.max(core.last_event);
    }

    /// The earliest time this shard knows of: its own next event, or a message it just sent elsewhere.
    fn local_next(&mut self, done: SimTime) -> SimTime {
        let next = if self.is_restless() { done } else { self.core.next_at() };
        next.min(self.core.outbound_min).min(self.core.away_min)
    }

    /// Hands this window's cross-shard messages to their destinations' mailboxes, and other nodes' to the link.
    fn flush_outbox(&mut self, shared: &RunShared<'_, M, E>, n: usize) {
        if let Some(link) = shared.link {
            for (node, events) in self.core.remote.iter_mut().enumerate() {
                if !events.is_empty() {
                    link.send(node as u32, std::mem::take(events));
                }
            }
        }
        let me = usize::from(self.core.shard);
        for (to, outbox) in self.core.outbox.iter_mut().enumerate() {
            if outbox.is_empty() {
                continue;
            }
            let mut mailbox = shared.mailboxes[me * n + to].lock().unwrap_or_else(|p| p.into_inner());
            if mailbox.is_empty() {
                std::mem::swap(&mut *mailbox, outbox);
            } else {
                mailbox.append(outbox);
            }
        }
    }

    /// Moves events other nodes sent here into the local queue (see [`Self::drain`]).
    fn drain_link(&mut self, shared: &RunShared<'_, M, E>, start: SimTime) {
        // Never before an event already delivered here (after a best-effort run, nodes may have stopped at
        // slightly different times).
        let start = start.max(self.last_event);
        if let Some(link) = shared.link {
            let core = &mut self.core;
            link.receive(core.shard, &mut |mut key, item| {
                let mut late = SimDuration::ZERO;
                if key.at < start {
                    late = start - key.at;
                    core.stats.late_remote += 1;
                    core.stats.max_remote_lateness = core.stats.max_remote_lateness.max(late);
                    key.at = start;
                }
                let item = match item {
                    RemoteItem::Message { dst, msg } => Item::Message { dst, msg },
                    RemoteItem::Routed { dst, edge, msg } => Item::Routed { dst, edge, msg },
                    RemoteItem::Broadcast { target, msg } => Item::Broadcast {
                        target: Box::new(target),
                        msg,
                    },
                    RemoteItem::Field { field, update } => Item::Field { field, update },
                    RemoteItem::Topology { owner, op } => Item::Topology {
                        owner,
                        op: Box::new(op),
                    },
                    RemoteItem::Fanout { base, msg } => Item::Fanout { base, msg },
                    RemoteItem::Slice { owner, op } => Item::Slice {
                        owner,
                        op: Box::new(op),
                    },
                };
                core.stats.node_receives += 1;
                core.queue.push(key, item);
                late
            });
        }
    }

    /// Moves messages other shards (and nodes) sent here into the local queue. Nothing goes in earlier than
    /// `start`, the window about to be processed: a message from another node that arrives too late for its time
    /// is delivered at `start` instead, and counted.
    fn drain(&mut self, shared: &RunShared<'_, M, E>, n: usize, start: SimTime) {
        self.drain_link(shared, start);
        let me = usize::from(self.core.shard);
        for from in (0..n).filter(|&from| from != me) {
            {
                let mut mailbox = shared.mailboxes[from * n + me]
                    .lock()
                    .unwrap_or_else(|p| p.into_inner());
                if mailbox.is_empty() {
                    continue;
                }
                std::mem::swap(&mut *mailbox, &mut self.spare);
            }
            let held = self.spare.len();
            for (key, item) in self.spare.drain(..) {
                self.core.queue.push(key, item);
            }
            self.spare_room.emptied(&mut self.spare, held);
        }
    }

    /// End-of-window housekeeping: report route changes (at most every 100 ms). With `force`, also hand events to
    /// subscribers, however few they are.
    pub(crate) fn publish_outputs(&mut self, sim_time: SimTime, force: bool) {
        let core = &mut self.core;
        if force {
            core.events.flush(core.by_actor);
        }
        let changed = core.topology_added + core.topology_pruned > 0;
        if changed && (force || core.last_topology_notice.elapsed() >= Duration::from_millis(100)) {
            core.system.publish(
                sim_time,
                SystemEvent::TopologyChanged {
                    shard: core.shard,
                    added: core.topology_added,
                    pruned: core.topology_pruned,
                },
            );
            core.topology_added = 0;
            core.topology_pruned = 0;
            core.last_topology_notice = Instant::now();
        }
    }

    /// Meets the other shards at the end of a window, and gets the next one.
    ///
    /// On a cluster kept in lockstep there are two levels. The nodes agree on an **epoch**, as long as the shortest
    /// delay between nodes: nothing sent in it can reach another node before it ends. Each node goes through it by
    /// itself, in windows as long as the shortest delay between its own shards, and checks in with the others (a round
    /// trip over the network) only at the end. Without lockstep, every window is an epoch.
    fn arrive(&mut self, shared: &RunShared<'_, M, E>, plan: &RunPlan, last_end: SimTime) -> Decision {
        let proposal = Proposal {
            next: self.local_next(last_end).as_nanos(),
            lookahead: self.core.lookahead_proposal.as_nanos(),
            node_lookahead: self.core.node_lookahead_proposal.as_nanos(),
        };
        // What's sent or proposed from here on (by commands applied while waiting) counts next time.
        let away_min = std::mem::replace(&mut self.core.away_min, SimTime::MAX);
        self.core.lookahead_proposal = SimDuration::MAX;
        self.core.node_lookahead_proposal = SimDuration::MAX;
        let epoch_end = self.core.epoch_end;
        let me = self.core.shard;
        // On the way to where all nodes save the run's state: none goes any further.
        let save_at = self.save_at;
        let plan = &RunPlan {
            end: save_at.map_or(plan.end, |(at, _)| at.min(plan.end)),
            ..*plan
        };
        let saves = || save_at.map_or_else(|| shared.wants_save(), |(_, there)| there);
        // In a cluster, waiting at the barrier can take a while (a paused cluster waits here): keep applying control
        // commands, at the end of the epoch (the other nodes may be done with it). (A single node applies them at the
        // next window start.)
        let _measured = shared.activity.wait(self.core.shard);
        let mut idle = || {
            if shared.link.is_some() && shared.control.has_pending(me) {
                self.apply_commands(shared.control, shared.world, epoch_end);
            }
        };
        let waiting = std::time::Instant::now();
        let decision = shared.barrier.arrive(proposal, &mut idle, |all, idle| {
            let next = SimTime::from_nanos(all.next);
            let lookahead = SimDuration::from_nanos(all.lookahead);
            let span = window_span(plan, shared.clock, lookahead);
            let decision = |w: Window, node_lookahead: SimDuration, epoch_end: SimTime, checked_in, stop| Decision {
                start: w.start.as_nanos(),
                end: w.end.as_nanos(),
                lookahead: all.lookahead,
                node_lookahead: node_lookahead.as_nanos(),
                epoch_end: epoch_end.as_nanos(),
                checked_in,
                stop,
                save: false,
            };
            // (No window, but a stop between two.)
            let save = |done: SimTime, node_lookahead: SimDuration| Decision {
                save: true,
                ..decision(Window { start: done, end: done }, node_lookahead, done, true, false)
            };
            let node_lookahead = SimDuration::from_nanos(all.node_lookahead);
            let Some(link) = shared.link else {
                let stop = shared.stop_requested();
                if !stop && saves() {
                    return save(last_end, node_lookahead);
                }
                let w = next_window(plan, shared.clock, last_end, next, span);
                let w = w.aligned(plan).in_steps(plan);
                let end = w.end;
                return decision(w, node_lookahead, end, true, stop);
            };
            if last_end < epoch_end && next < epoch_end {
                // More to do before the nodes check in. (A stop waits until then, so every node stops at one time.)
                let mut w = next_window(plan, shared.clock, last_end, next.max(last_end), span);
                if w.end < epoch_end {
                    w = w.aligned(plan).in_steps(plan);
                }
                w.end = w.end.min(epoch_end);
                return decision(w, node_lookahead, epoch_end, false, false);
            }
            // Everything before the epoch's end is done.
            let done = last_end.max(epoch_end);
            let lockstep = link.is_lockstep();
            let report = WindowReport {
                next,
                lookahead: if lockstep {
                    node_lookahead
                } else {
                    node_lookahead.min(lookahead)
                },
                stop: shared.stop_requested(),
            };
            let decide = |cluster: WindowReport, idle: &mut dyn FnMut()| {
                let span = if lockstep {
                    cluster.lookahead.min(plan.max_window)
                } else {
                    window_span(plan, shared.clock, cluster.lookahead)
                };
                // (Every node computes in the same steps, if any does.)
                let mut w = next_window(plan, shared.clock, done, cluster.next, span).in_steps(plan);
                let mut stop = cluster.stop;
                // While paused, no node is let go any further, so its state can be saved without that.
                while save_at.is_none() && shared.clock.is_paused_before(w.start) && !stop && !saves() {
                    idle();
                    std::thread::sleep(MAX_SLEEP);
                    stop = shared.should_abort();
                    // (There may be new events now, of any time from here on.)
                    w = next_window(plan, shared.clock, done, done, span).in_steps(plan);
                }
                WindowDecision {
                    start: w.start,
                    end: w.end,
                    lookahead: cluster.lookahead,
                    stop,
                    save: !stop && saves(),
                }
            };
            let d = link.decide(report, &decide, idle);
            if d.save {
                return save(done, d.lookahead);
            }
            // The epoch's first window starts with it: only then are the other nodes' messages in the queues, so only
            // the next one can skip to this node's own next event.
            let end = d.start.saturating_add(span.max(SimDuration::NANOSECOND));
            let mut first = Window { start: d.start, end };
            if end < d.end {
                first = first.aligned(plan).in_steps(plan);
            }
            first.end = first.end.min(d.end);
            decision(first, d.lookahead, d.end, true, d.stop)
        });
        self.core.outbound_min = SimTime::MAX;
        if !decision.checked_in {
            self.core.away_min = self.core.away_min.min(away_min);
        }
        self.sync_wait += waiting.elapsed();
        decision
    }

    /// Between two windows, with everything before `now` done: saves this shard's part of the run's state, as every shard of
    /// every node does at the same simulated time. If some nodes have come further than others, does nothing yet, but has
    /// them all go there first ([`Self::save_at`]).
    fn save_here(&mut self, shared: &RunShared<'_, M, E>, n: usize, now: SimTime) {
        // (What commands sent while it waited belongs to it, too.)
        self.flush_outbox(shared, n);
        let _waiting = shared.activity.wait(self.core.shard);
        if self.core.shard == 0 && shared.link.is_some_and(|link| !link.is_lockstep()) {
            shared.clock.waits_for(now);
        }
        // Every shard has sent what it had to. Has every node come here?
        let met = self.meet(shared, now, |met| {
            if met.is_none() {
                shared.control.forget_save();
            }
        });
        self.save_at = match met {
            Some((first, last)) if first < last => Some((last, false)),
            _ => None,
        };
        if met != Some((now, now)) {
            return;
        }
        self.drain(shared, n, now);
        shared.control.save_part(self, shared.world, now);
        self.core.events.flush(self.core.by_actor);
        // Nobody goes on before everyone is done.
        self.meet(shared, now, |met| {
            shared.clock.release();
            match met {
                Some(_) => shared.control.saved(now),
                None => shared.control.forget_save(),
            }
        });
    }

    /// Waits for all shards of all nodes, with the clock held. Returns the earliest and the latest time any of them has come
    /// to (this one to `now`), or `None` if they can't meet. The last shard here to come calls `then` with that, before any
    /// goes on.
    fn meet(
        &mut self,
        shared: &RunShared<'_, M, E>,
        now: SimTime,
        then: impl FnOnce(Option<(SimTime, SimTime)>),
    ) -> Option<(SimTime, SimTime)> {
        let nothing = Proposal {
            next: u64::MAX,
            lookahead: u64::MAX,
            node_lookahead: u64::MAX,
        };
        let met = shared.barrier.arrive(nothing, &mut || {}, |_, _| {
            shared.clock.hold();
            let met = shared.link.map_or(Some((now, now)), |link| link.meet(now));
            if met.is_none() {
                shared.clock.release();
            }
            then(met);
            let (first, last) = met.unwrap_or((now, now));
            Decision {
                start: first.as_nanos(),
                end: last.as_nanos(),
                stop: met.is_none(),
                ..Decision::STOP
            }
        });
        (!met.stop).then_some((SimTime::from_nanos(met.start), SimTime::from_nanos(met.end)))
    }

    /// Waits until the clock allows simulation time `t`, applying control commands meanwhile. Returns `false` if
    /// the run is stopped first, or its state is to be saved.
    fn wait_until(
        &mut self,
        clock: &mut ClockView<'_>,
        t: SimTime,
        shared: &RunShared<'_, M, E>,
        plan: &RunPlan,
    ) -> bool {
        let me = self.core.shard;
        let _waiting = shared.activity.wait(me);
        if self.core.events.has_pending() && !clock.allows(t) {
            self.core.events.flush(self.core.by_actor); // (nothing more for a while)
        }
        loop {
            if wait_for(clock, t, plan.spin_threshold, || {
                shared.should_abort() || shared.wants_save() || shared.control.has_pending(me)
            }) {
                return true;
            }
            if shared.should_abort() || shared.wants_save() {
                return false;
            }
            self.apply_commands(shared.control, shared.world, t);
        }
    }

    /// This shard's part of a run. Every shard does its own, in parallel.
    pub(crate) fn work(&mut self, shared: &RunShared<'_, M, E>, plan: &RunPlan, n: usize) -> ShardOutcome {
        let outcome = self.work_in_windows(shared, plan, n);
        self.release();
        outcome
    }

    /// The window loop.
    fn work_in_windows(&mut self, shared: &RunShared<'_, M, E>, plan: &RunPlan, n: usize) -> ShardOutcome {
        let world = shared.world;
        let leader = self.core.shard == 0;
        // A node that follows the clock on its own can fall behind the others: it notes how it is doing.
        let on_its_own = leader && shared.link.is_some_and(|link| !link.is_lockstep());
        let mut clock = ClockView::new(shared.clock);
        // (Between shards, or nodes: whichever is shorter.)
        let mut lookahead = plan.lookahead.min(plan.node_lookahead);
        // On a cluster each node starts from its own lookahead; the first window's agreement (every node's edges
        // count) sets where the run starts, and changes are reported from then on. (A change that comes with the
        // run's first commands is then not reported on a cluster.)
        let mut agreed_once = shared.link.is_none();
        let mut behind = false;
        let mut last_end = plan.start;
        let mut window = 0;

        self.save_at = None;
        self.core.lookahead_proposal = plan.lookahead;
        self.core.node_lookahead_proposal = plan.node_lookahead;
        self.core.window_end = plan.start;
        self.core.epoch_end = plan.start;
        self.begin_rounds(world, plan.rounds, plan.start);
        self.apply_commands(shared.control, world, plan.start);
        self.run_starts(world, plan.start);
        self.flush_outbox(shared, n);
        self.publish_outputs(plan.start, false);
        let mut decision = self.arrive(shared, plan, last_end);

        loop {
            if shared.link.is_some() && decision.checked_in {
                // Every node is done with the epoch, whether or not its last events were near its end.
                last_end = last_end.max(self.core.epoch_end);
            }
            if decision.stop {
                self.publish_outputs(last_end, true);
                return ShardOutcome {
                    processed: last_end,
                    stopped: true,
                };
            }
            let between_shards = SimDuration::from_nanos(decision.lookahead);
            let between_nodes = SimDuration::from_nanos(decision.node_lookahead);
            // (Lower already if a command connected something while waiting.)
            self.core.lookahead_proposal = self.core.lookahead_proposal.min(between_shards);
            self.core.node_lookahead_proposal = self.core.node_lookahead_proposal.min(between_nodes);
            self.core.epoch_end = SimTime::from_nanos(decision.epoch_end);
            let agreed = between_shards.min(between_nodes);
            // The lookahead between nodes is agreed by the whole cluster: report its change once (from the first node).
            if leader && self.core.node == 0 && agreed_once && agreed < lookahead {
                self.core.system.publish(
                    SimTime::from_nanos(decision.start),
                    SystemEvent::LookaheadChanged {
                        old: lookahead,
                        new: agreed,
                    },
                );
            }
            lookahead = agreed;
            agreed_once = true;
            if decision.save {
                self.save_here(shared, n, last_end);
                decision = self.arrive(shared, plan, last_end);
                continue;
            }
            if let Some((at, there)) = &mut self.save_at {
                *there = self.core.epoch_end >= *at;
            }
            let start = SimTime::from_nanos(decision.start);
            self.drain(shared, n, start.min(plan.end));
            self.apply_commands(shared.control, world, start);

            if on_its_own {
                shared.clock.waits_for(start.min(plan.end));
            }
            if start >= plan.end {
                // Nothing left before the end. A paced run still waits for the clock to reach the end.
                // (A cluster node treats the end as reached either way: the others may not have waited.)
                let reached = plan.end == SimTime::MAX
                    || self.wait_until(&mut clock, plan.end, shared, plan)
                    || shared.link.is_some();
                window += 1;
                if !shared.agree(window, reached) {
                    // It's stopped here, or its state saved.
                    self.flush_outbox(shared, n);
                    decision = self.arrive(shared, plan, last_end);
                    continue;
                }
                self.publish_outputs(plan.end.min(last_end.max(start)), true);
                return ShardOutcome {
                    processed: if plan.end == SimTime::MAX { last_end } else { plan.end },
                    stopped: false,
                };
            }

            // If the run is stopped while waiting, all shards skip this window, or none does. A cluster node goes
            // through it anyway, so every node stops at the same time (the stop takes effect at the next barrier).
            window += 1;
            // (On its way to where the run's state is saved, it doesn't wait.)
            let in_time = self.save_at.is_some() || self.wait_until(&mut clock, start, shared, plan);
            if shared.link.is_some() || shared.agree(window, in_time) {
                if on_its_own {
                    shared.clock.works_on(start, SimTime::from_nanos(decision.end));
                }
                if leader {
                    shared.clock.publish_progress(start);
                    // With auto slowdown, a run too far behind has its clock moved back to it.
                    if shared.clock.give_way(start) {
                        clock.refresh();
                    }
                    if let Some(due) = clock.state.wall_for(start) {
                        let lag = Instant::now().saturating_duration_since(due);
                        self.pacing.windows += 1;
                        self.pacing.lateness.record(lag);
                        // (With auto slowdown the clock gives way: no news.)
                        if !behind && lag > plan.keep_up_warning && !shared.clock.auto_slowdown() {
                            behind = true;
                            let time_factor = match clock.state {
                                ClockState::Running { time_factor, .. } => time_factor,
                                _ => 1.0,
                            };
                            self.core
                                .system
                                .publish(start, SystemEvent::CannotKeepUp { lag, time_factor });
                        } else if behind && lag < plan.keep_up_warning / 10 {
                            behind = false;
                            self.core.system.publish(start, SystemEvent::CaughtUp { lag });
                        }
                    }
                }
                let end = SimTime::from_nanos(decision.end);
                // Events from other nodes that arrived while waiting for the clock (best effort: that wait is
                // their slack) go in before the window is processed.
                if shared.link.is_some() {
                    self.drain_link(shared, start);
                }
                self.core.window_end = end;
                self.core.events.flush_if_due(self.core.by_actor, end, plan.max_window);
                if self.core.by_actor && self.core.round < SHORTEST_ROUND {
                    self.end_rounds(world, start); // (a new connection is too short)
                }
                if self.core.by_actor {
                    self.run_rounds(world, start, end);
                }
                loop {
                    self.prefetch(world);
                    let Some((key, item)) = self.core.queue.pop_before(end) else {
                        break;
                    };
                    self.deliver(world, key, item);
                }
                self.core.stats.windows += 1;
                last_end = end;
            }

            self.flush_outbox(shared, n);
            if shared.link.is_some() {
                // (Waiting for the other nodes can take a while.)
                self.core.events.flush(self.core.by_actor);
            }
            self.publish_outputs(last_end, false);
            decision = self.arrive(shared, plan, last_end);
        }
    }

    /// Moves this shard's outboxes out (for single-threaded stepping, where the runtime delivers them directly).
    pub(crate) fn take_outbox(&mut self) -> Vec<Batch<M>> {
        self.core.outbound_min = SimTime::MAX;
        let n = self.core.outbox.len();
        std::mem::replace(&mut self.core.outbox, (0..n).map(|_| Vec::new()).collect())
    }

    /// The groups vector grown to hold `group`.
    pub(crate) fn group_mut(&mut self, group: GroupId) -> &mut Vec<ActorId> {
        let i = group.0 as usize;
        if self.groups.len() <= i {
            self.groups.resize_with(i + 1, Vec::new);
        }
        &mut self.groups[i]
    }
}
