//! The runtime: owns the shards, builds the network, and runs it.

use crate::StopToken;
use std::any::TypeId;
use std::collections::HashMap;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rand_core::SeedableRng;
use tempo_core::{ActorId, BlockId, OrderKey, SimDuration, SimTime};
use tempo_queue::{HeapQueue, TimeQueue, WheelQueue};

use crate::activity::Activity;
use crate::barrier::WindowBarrier;
use crate::broadcast::GroupId;
use crate::clock::{ClockHandle, Pacing};
use crate::cluster::{Link, NodePlacement};
use crate::control::{Control, ControlShared, Injected, TopologyOp};
use crate::ctx::ActorMeta;
use crate::events::{Emitted, EventOut};
use crate::field::Field;
use crate::metrics::{PacingStats, Stats};
use crate::placement::Partition;
use crate::route::Edge;
use crate::route::splitmix;
use crate::shard::{
    Arena, Beyond, BlockEntry, Directory, Homes, Item, KindStore, Queue, RunPlan, RunShared, Shard, ShardOutcome,
    ShardSettings, TraceEntry, World,
};
use crate::steps::{StepClock, Stepper, Stepping};
use crate::subscribe::{EventFilter, EventStream, Subscribers};
use crate::system::{SystemBus, SystemEvents, SystemNotice};
use crate::turns::{Place, SHORTEST_ROUND};
use crate::{Actor, ActorRng, Jitter, RouteEdge, Visit};

/// Which [`TimeQueue`] implementation holds each shard's pending events.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QueueKind {
    /// Binary heap: O(log n). Fine for small simulations.
    Heap,
    /// Hierarchical timing wheel with the given bucket width: about O(1). The default, with 1 µs buckets.
    Wheel {
        /// Bucket width. Ordering is exact for any width; it only affects speed.
        bucket: SimDuration,
    },
}

/// Consecutive places in a block, for actors that are about to be added.
struct Room {
    first: ActorId,
    count: u32,
    /// The shard and its store, if the block is on this node.
    store: Option<(u16, u32)>,
}

/// Runtime settings.
#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    /// Seed for every actor's random-number stream and for route jitter.
    pub seed: u64,
    /// Event queue implementation.
    pub queue: QueueKind,
    /// Handle events actor by actor instead of one by one (see [`Actor::on_turn`]): each actor goes through all its events
    /// of a stretch of time, no longer than the shortest delay of anything between two actors, before the next one has
    /// its turn. The results are the same, and large networks run up to three times as fast, because an actor's memory
    /// is fetched once per turn instead of once per event.
    ///
    /// [`Self::min_remote_delay`] is then the shortest delay of a direct message between any two actors, not only on
    /// different shards (without it, only routes count). Where the shortest delay is under 20 µs, the runtime goes event by event all the same.
    ///
    /// Emitted events reach subscribers sorted by time and actor; a callback ([`Runtime::on_event`]) gets them actor by
    /// actor.
    pub by_actor: bool,
    /// Record every delivery in a trace (for determinism tests; costs memory).
    pub trace: bool,
    /// Number of shards (threads). Each runs a share of the partitions.
    pub shards: usize,
    /// Number of partitions (placement groups). Must be at least `shards`. Keep it fixed for a network so its
    /// results don't depend on the number of shards.
    pub partitions: u32,
    /// Initial pacing; change it while running through [`Runtime::clock`].
    pub pacing: Pacing,
    /// The shortest delay of a *direct* message (`send`, `send_after`, `send_at`, broadcasts, field updates)
    /// between actors on different shards, if any are sent. Route delays are known in advance; direct sends are
    /// not, so declare their minimum here. It bounds the lookahead, and therefore the window length.
    pub min_remote_delay: Option<SimDuration>,
    /// Likewise the shortest delay of a direct message between actors on different nodes of a cluster, which bounds
    /// how long nodes go without checking in with each other ([`Runtime::node_lookahead`]); `None` for the same as
    /// `min_remote_delay`, `SimDuration::MAX` if none are sent.
    pub min_node_delay: Option<SimDuration>,
    /// The shortest delay of anything between two nodes of a cluster (route edges, direct messages, broadcasts, field
    /// updates): shorter ones are made this long. The nodes check in with each other once per shortest delay between
    /// them, so a longer one means fewer check-ins over the network; but results then depend on which actors share a
    /// node. Zero (the default) leaves every delay as it is, and results exactly those of a single process. Once it's
    /// longer than [`Self::max_window`] it saves no more check-ins.
    pub node_delay: SimDuration,
    /// While paced, windows are at most this long, so no shard gets further than this ahead of the clock.
    pub max_paced_window: SimDuration,
    /// Windows are at most this long even when not paced. Emitted events reach subscribers (and progress reaches
    /// the clock) at the end of each window, so this bounds how many events wait in memory: without it, a single
    /// shard (whose lookahead is unlimited) would hold every event of a run until the run ends.
    pub max_window: SimDuration,
    /// While waiting for the clock, spin (rather than sleep) for the last this-much wall time.
    pub spin_threshold: Duration,
    /// Post a [`crate::SystemEvent::CannotKeepUp`] warning when a paced run falls this far behind the clock.
    pub keep_up_warning: Duration,
    /// Live input ([`Control::inject_live`]) is delivered this long after the clock's current simulation time.
    pub ingress_delay: SimDuration,
    /// Record messages injected through [`Control`] for replay ([`Runtime::take_journal`]).
    pub journal: bool,
    /// If an actor's handler panics, disable that actor and report it (a [`crate::SystemEvent::ActorFailed`])
    /// instead of ending the run.
    pub isolate_panics: bool,
    /// Grid cell size of the spatial index used by spatial broadcasts, in position units.
    pub spatial_cell: f64,
    /// This runtime is one node of a cluster (see [`crate::cluster`]); its `shards` must match its entry. Install
    /// the connection to the other nodes with [`Runtime::set_link`] before running.
    pub cluster: Option<NodePlacement>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            queue: QueueKind::Wheel {
                bucket: SimDuration::MICROSECOND,
            },
            by_actor: false,
            trace: false,
            shards: 1,
            partitions: 64,
            pacing: Pacing::AsFastAsPossible,
            min_remote_delay: None,
            min_node_delay: None,
            node_delay: SimDuration::ZERO,
            max_paced_window: SimDuration::from_millis(1),
            max_window: SimDuration::from_millis(10),
            spin_threshold: Duration::from_micros(200),
            keep_up_warning: Duration::from_millis(20),
            ingress_delay: SimDuration::from_millis(1),
            journal: false,
            isolate_panics: false,
            spatial_cell: 50.0,
            cluster: None,
        }
    }
}

/// A runtime of timed actors, spread over one or more shards (threads).
///
/// Events are processed in `(time, sender, sequence, sub)` order for each actor. As long as cross-shard messages
/// respect the lookahead (see [`Stats::lookahead_violations`]), results are identical for any number of shards.
pub struct Runtime<M, E> {
    config: RuntimeConfig,
    pub(crate) world: World,
    pub(crate) shards: Vec<Shard<M, E>>,
    kind_ids: HashMap<TypeId, u16>,
    /// The block currently being filled for each (partition, kind), and the next index in it.
    /// (By partition, actor kind, and whether the actors are replicated.)
    open_blocks: HashMap<(u32, u16, bool), (BlockId, u32)>,
    next_partition: u32,
    next_group: u32,
    /// Everything before this time has been processed.
    pub(crate) now: SimTime,
    clock: ClockHandle,
    pub(crate) control: Arc<ControlShared<M, E>>,
    subscribers: Arc<Subscribers<E>>,
    system: Arc<SystemBus>,
    dropped_unknown: u64,
    pub(crate) needs_shrink: bool,
    placement: NodePlacement,
    link: Option<Arc<dyn Link<M>>>,
    activity: Activity,
    /// See [`Self::run_in_steps`].
    steps: Option<StepClock>,
}

impl<M: Clone + Send + 'static, E: Clone + Send + 'static> Runtime<M, E> {
    /// A runtime with the given settings. Emitted events are discarded until you choose an output with
    /// [`Self::buffer_events`], [`Self::on_event`] or [`Self::subscribe`].
    ///
    /// # Panics
    /// If `shards` is zero or more than `partitions`.
    pub fn new(config: RuntimeConfig) -> Self {
        assert!(config.shards >= 1, "need at least one shard");
        // (Which shards and nodes a route reaches are bit sets.)
        assert!(config.shards <= 64, "at most 64 shards per node");
        assert!(
            config.partitions as usize >= config.shards,
            "need at least as many partitions ({}) as shards ({})",
            config.partitions,
            config.shards
        );
        let placement = config
            .cluster
            .clone()
            .unwrap_or_else(|| NodePlacement::single(config.shards));
        assert!(
            placement.node < placement.nodes() && placement.shards_per_node[placement.node as usize] == config.shards,
            "node {} of {:?} doesn't have {} shards",
            placement.node,
            placement.shards_per_node,
            config.shards
        );
        assert!(
            placement.partitions_per_node.is_empty()
                || placement.partitions_per_node.len() == placement.nodes() as usize
                    && placement.partitions_per_node.iter().sum::<u32>() == config.partitions,
            "{:?} doesn't divide {} partitions over {} nodes",
            placement.partitions_per_node,
            config.partitions,
            placement.nodes()
        );
        for node in 0..placement.nodes() {
            let (first, end) = placement.partitions_of(node, config.partitions);
            assert!(
                (end - first) as usize >= placement.shards_per_node[node as usize].max(1),
                "node {node} has {} partitions for {} shards: use more partitions",
                end - first,
                placement.shards_per_node[node as usize]
            );
        }
        let subscribers = Arc::new(Subscribers::default());
        let system = Arc::new(SystemBus::default());
        let settings = ShardSettings {
            shards: config.shards,
            node: placement.node,
            nodes: placement.nodes(),
            trace: config.trace,
            isolate_panics: config.isolate_panics,
            spatial_cell: config.spatial_cell,
        };
        let (first, end) = placement.partitions_of(placement.node, config.partitions);
        let activity = Activity::new(config.shards, first..end, config.partitions);
        let shards = (0..config.shards)
            .map(|i| {
                let queue = match config.queue {
                    QueueKind::Heap => Queue::Heap(HeapQueue::new()),
                    QueueKind::Wheel { bucket } => Queue::Wheel(WheelQueue::with_bucket(bucket)),
                };
                let events = EventOut::new(Arc::clone(&subscribers));
                Shard::new(
                    i as u16,
                    queue,
                    events,
                    Arc::clone(&system),
                    activity.events(i),
                    settings,
                )
            })
            .collect();
        let world = World {
            dir: Arc::new(Directory {
                node: placement.node,
                ..Directory::default()
            }),
            kind_types: Vec::new(),
            field_types: Vec::new(),
            shards: config.shards,
            nodes: placement.nodes(),
            node_delay: config.node_delay,
            seed: config.seed,
            jitter: Jitter::None,
        };
        let clock = ClockHandle::new(config.pacing);
        let control = Arc::new(ControlShared::new(
            config.shards,
            Arc::clone(&world.dir),
            clock.clone(),
            config.ingress_delay,
            config.journal,
        ));
        Self {
            world,
            shards,
            kind_ids: HashMap::new(),
            open_blocks: HashMap::new(),
            next_partition: 0,
            next_group: 0,
            now: SimTime::ZERO,
            clock,
            control,
            subscribers,
            system,
            dropped_unknown: 0,
            needs_shrink: false,
            placement,
            link: None,
            activity,
            steps: None,
            config,
        }
    }

    // ----- outputs -----

    /// Collects emitted events in memory; read them with [`Self::take_events`].
    pub fn buffer_events(&mut self) {
        for shard in &mut self.shards {
            shard.core.events.buffer = Some(Vec::new());
        }
    }

    /// Passes each emitted event to `callback`. With several shards, it is called from several threads.
    pub fn on_event(&mut self, callback: impl Fn(Emitted<E>) + Send + Sync + 'static) {
        let callback: Arc<dyn Fn(Emitted<E>) + Send + Sync> = Arc::new(callback);
        for shard in &mut self.shards {
            shard.core.events.callback = Some(Arc::clone(&callback));
        }
    }

    /// Stops buffering events and calling the callback (subscriptions are unaffected).
    pub fn discard_events(&mut self) {
        for shard in &mut self.shards {
            shard.core.events.buffer = None;
            shard.core.events.callback = None;
        }
    }

    /// Returns and clears the buffered events, ordered by time and then emitting actor (each actor's own events
    /// stay in the order it emitted them). Empty unless [`Self::buffer_events`] is on.
    pub fn take_events(&mut self) -> Vec<Emitted<E>> {
        let mut all = Vec::new();
        for shard in &mut self.shards {
            if let Some(buffer) = &mut shard.core.events.buffer {
                all.append(buffer);
            }
        }
        all.sort_by_key(|e| (e.at, e.src));
        all
    }

    /// Subscribes to emitted events as a live, lossy stream. `capacity` is how many batches (one per shard per
    /// window) may wait unread before newer ones are dropped for this subscriber. Can be called while running.
    pub fn subscribe(&self, capacity: usize) -> EventStream<E> {
        self.subscribers.subscribe(Some(capacity), None)
    }

    /// Subscribes to every emitted event, losing none: for recording. The buffer is unbounded, so if the
    /// consumer falls behind, memory grows rather than events being dropped; the simulation never waits.
    pub fn subscribe_lossless(&self) -> EventStream<E> {
        self.subscribers.subscribe(None, None)
    }

    /// Like [`Self::subscribe`], receiving only the events `filter` accepts.
    pub fn subscribe_filtered(
        &self,
        capacity: usize,
        filter: impl Fn(&Emitted<E>) -> bool + Send + Sync + 'static,
    ) -> EventStream<E> {
        let filter: EventFilter<E> = Arc::new(filter);
        self.subscribers.subscribe(Some(capacity), Some(filter))
    }

    /// Subscribes to system events (warnings and notices about the runtime itself).
    pub fn system_events(&self) -> SystemEvents {
        self.system.subscribe()
    }

    /// The most recent system events (up to 256).
    pub fn recent_system_events(&self) -> Vec<SystemNotice> {
        self.system.recent()
    }

    /// A handle for publishing system events from elsewhere (another node of a cluster) as this runtime's own.
    pub fn system_publisher(&self) -> SystemPublisher {
        SystemPublisher {
            bus: Arc::clone(&self.system),
        }
    }

    // ----- cluster -----

    /// Connects this node to the rest of its cluster (see [`crate::cluster`]). Needed before running whenever
    /// [`RuntimeConfig::cluster`] has more than one node.
    pub fn set_link(&mut self, link: Arc<dyn Link<M>>) {
        self.link = Some(link);
    }

    /// What its random numbers are drawn from.
    pub fn seed(&self) -> u64 {
        self.config.seed
    }

    /// Where this runtime sits in its cluster (a single node without one).
    pub fn placement(&self) -> &NodePlacement {
        &self.placement
    }

    /// `true` if the actor exists and lives on this node.
    pub fn is_local(&self, id: ActorId) -> bool {
        self.world.locate(id).is_some()
    }

    /// The node an actor lives on, if it exists.
    pub fn node_of(&self, id: ActorId) -> Option<u32> {
        self.world.dir.home(id).map(|(node, _)| node)
    }

    /// The node and shard (on that node) an actor lives on, if it exists.
    pub fn home_of(&self, id: ActorId) -> Option<(u32, u16)> {
        self.world.dir.home(id)
    }

    /// The partition an actor was added to, if it exists and isn't replicated ([`Self::spawn_replicated`]).
    pub fn partition_of(&self, id: ActorId) -> Option<Partition> {
        self.world.dir.partition(id)
    }

    /// Where every actor added so far lives, to look up without the runtime. (It takes little memory: actors that live
    /// together are known together.)
    pub fn homes(&self) -> Homes {
        Homes(Arc::clone(&self.world.dir))
    }

    /// Which node runs each partition, to look up without the runtime.
    pub fn nodes_of_partitions(&self) -> impl Fn(Partition) -> u32 + Send + Sync + use<M, E> {
        let (placement, partitions) = (self.placement.clone(), self.config.partitions);
        move |partition| placement.home_of(partition.0, partitions).0
    }

    // ----- control -----

    /// A handle for controlling the simulation from other threads while it runs.
    pub fn control(&self) -> Control<M, E> {
        self.control.set_directory(Arc::clone(&self.world.dir));
        Control {
            shared: Arc::clone(&self.control),
        }
    }

    /// A handle to the clock, for changing speed, pausing, stepping or stopping, from any thread, while running.
    pub fn clock(&self) -> ClockHandle {
        self.clock.clone()
    }

    /// The messages injected through [`Control`], if [`RuntimeConfig::journal`] is on, in delivery order. Inject
    /// them into a fresh runtime to replay a live session.
    pub fn take_journal(&mut self) -> Vec<Injected<M>> {
        let mut journal = self
            .control
            .journal
            .as_ref()
            .map(|j| std::mem::take(&mut *j.lock().unwrap_or_else(|p| p.into_inner())))
            .unwrap_or_default();
        journal.sort_by_key(|i| i.at);
        journal
    }

    // ----- building -----

    /// Adds an actor, placed round-robin over the partitions, and returns its ID. Its `on_start` runs at the
    /// current time, before the next delivery.
    pub fn spawn<A: Actor<M, E>>(&mut self, actor: A) -> ActorId {
        let partition = Partition(self.next_partition);
        self.next_partition = (self.next_partition + 1) % self.config.partitions;
        self.spawn_in(partition, actor)
    }

    /// Adds an actor in a specific partition (see [`crate::placement`]) and returns its ID.
    ///
    /// # Panics
    /// If the partition doesn't exist.
    pub fn spawn_in<A: Actor<M, E>>(&mut self, partition: Partition, actor: A) -> ActorId {
        self.place(partition, || actor, false)
    }

    /// Like [`Self::spawn_in`], for an actor that is only made if it lives on this node: elsewhere it's just counted.
    ///
    /// # Panics
    /// If the partition doesn't exist.
    pub fn spawn_in_with<A: Actor<M, E>>(&mut self, partition: Partition, make: impl FnOnce() -> A) -> ActorId {
        self.place(partition, make, false)
    }

    /// Adds an actor like [`Self::spawn`], but on a cluster every node runs its own copy of it, which reaches only
    /// the actors on its own node. For a source that sends to actors everywhere (background input): nothing it sends
    /// crosses between nodes. In a single process it's an ordinary actor.
    ///
    /// The copies have the same ID, random stream and sequence numbers, so they do the same thing, and each actor gets
    /// exactly the messages (with the same keys) that a single source would send it. That holds only if what the actor
    /// does depends on nothing but its own state, its random stream, the messages it sends itself, and those sent to a
    /// group it's in ([`Self::join_group`]): any other message to it from another actor, or injected, reaches only the
    /// copy on the sender's node. It can't own routes, and only the first node's copy emits events.
    pub fn spawn_replicated<A: Actor<M, E>>(&mut self, actor: A) -> ActorId {
        let partition = Partition(self.next_partition);
        self.next_partition = (self.next_partition + 1) % self.config.partitions;
        self.place(partition, || actor, true)
    }

    /// Adds `count` actors in a partition, as so many calls of [`Self::spawn_in_with`] do; `make` is given each one's number
    /// among them. If the partition is another node's, they are counted all at once, however many they are. Returns their IDs:
    /// the first of consecutive ones and how many, in order.
    ///
    /// # Panics
    /// If the partition doesn't exist.
    pub fn spawn_many_in<A: Actor<M, E>>(
        &mut self,
        partition: Partition,
        count: u32,
        mut make: impl FnMut(u32) -> A,
    ) -> Vec<(ActorId, u32)> {
        let kind = self.kind_of::<A>();
        let mut ids = Vec::new();
        let mut done = 0;
        while done < count {
            let room = self.room(partition, kind, false, count - done, || Box::new(Arena::<A>::new()));
            ids.push((room.first, room.count));
            for i in 0..room.count {
                self.move_in(&room, i, false, || make(done + i));
            }
            done += room.count;
        }
        ids
    }

    fn place<A: Actor<M, E>>(&mut self, partition: Partition, make: impl FnOnce() -> A, replicated: bool) -> ActorId {
        let kind = self.kind_of::<A>();
        let room = self.room(partition, kind, replicated, 1, || Box::new(Arena::<A>::new()));
        self.move_in(&room, 0, replicated, make);
        room.first
    }

    /// Finds room for up to `count` more actors of a kind in a partition: in its open block, or a new one.
    fn room(
        &mut self,
        partition: Partition,
        kind: u16,
        replicated: bool,
        count: u32,
        arena: impl FnOnce() -> Box<dyn KindStore<M, E>>,
    ) -> Room {
        assert!(partition.0 < self.config.partitions, "no {partition:?}");
        let dir = Arc::make_mut(&mut self.world.dir);
        let (block, index) = match self.open_blocks.get(&(partition.0, kind, replicated)) {
            Some(&(block, next)) if u64::from(next) < ActorId::BLOCK_SIZE => (block, next),
            _ => {
                let (mut node, mut shard) = self.placement.home_of(partition.0, self.config.partitions);
                if replicated && node != self.placement.node {
                    node = self.placement.node;
                    shard %= self.config.shards as u16;
                }
                let block = BlockId::new(dir.blocks.len() as u64);
                assert!(!block.is_reserved(), "actor IDs exhausted");
                let store = if node == self.placement.node {
                    let Shard { stores, core, .. } = &mut self.shards[usize::from(shard)];
                    core.blocks.push(block);
                    stores.push(arena());
                    u32::try_from(stores.len() - 1).expect("too many blocks on one shard")
                } else {
                    u32::MAX // lives on another node: only its place in the directory is kept here
                };
                dir.blocks.push(Some(BlockEntry {
                    node,
                    shard,
                    kind,
                    store,
                    count: 0,
                    counted: if replicated {
                        self.config.partitions
                    } else {
                        partition.0
                    },
                    replicated,
                }));
                (block, 0)
            }
        };
        let count = u64::from(count).min(ActorId::BLOCK_SIZE - u64::from(index)) as u32;
        self.open_blocks
            .insert((partition.0, kind, replicated), (block, index + count));
        let entry = dir.blocks[block.raw() as usize]
            .as_mut()
            .expect("open block is in the directory");
        entry.count += count;
        Room {
            first: ActorId::from_parts(block, index as u16),
            count,
            store: (entry.node == self.placement.node).then_some((entry.shard, entry.store)),
        }
    }

    /// Puts an actor in its room, as the `i`-th there, if that is on this node.
    fn move_in<A: Actor<M, E>>(&mut self, room: &Room, i: u32, replicated: bool, make: impl FnOnce() -> A) {
        let Some((shard, store)) = room.store else {
            return;
        };
        let id = ActorId::from_parts(room.first.block(), room.first.index_in_block() + i as u16);
        let rng = ActorRng::seed_from_u64(splitmix(self.config.seed) ^ id.raw());
        let shard = &mut self.shards[usize::from(shard)];
        let arena = shard.stores[store as usize]
            .as_any_mut()
            .downcast_mut::<Arena<A>>()
            .expect("block store matches its kind");
        arena.actors.push(make());
        arena.meta.push(ActorMeta::new(rng, replicated));
        shard.pending_starts.push(id);
        self.needs_shrink = true;
    }

    /// Gives an actor a position, so spatial broadcasts can reach it. Returns `false` if the actor doesn't exist.
    pub fn set_position(&mut self, id: ActorId, position: [f64; 3]) -> bool {
        match self.world.locate(id) {
            Some(slot) => {
                self.shards[usize::from(slot.shard)].spatial.insert(id, position);
                true
            }
            None => false,
        }
    }

    /// Creates a group of actors for [`crate::Ctx::multicast`]. Unknown IDs are ignored.
    pub fn add_group(&mut self, members: &[ActorId]) -> GroupId {
        let group = GroupId(self.next_group);
        self.next_group += 1;
        for shard in &mut self.shards {
            shard.group_mut(group);
        }
        for &member in members {
            self.join_group(group, member);
        }
        group
    }

    /// Adds an actor to a group: for one that is made after those that send to the group. An unknown ID is ignored.
    ///
    /// Every node's copy of a replicated actor ([`Self::spawn_replicated`]) gets what is sent to its groups, from any
    /// node.
    pub fn join_group(&mut self, group: GroupId, member: ActorId) {
        if let Some(slot) = self.world.locate(member) {
            self.shards[usize::from(slot.shard)].group_mut(group).push(member);
        }
    }

    /// Adds a shard-local field (see [`Field`]): every shard gets a copy of `field`.
    ///
    /// # Panics
    /// If a field of this type was already added.
    pub fn add_field<F: Field>(&mut self, field: F) {
        let type_id = TypeId::of::<F>();
        assert!(
            !self.world.field_types.contains(&type_id),
            "field {} already added",
            std::any::type_name::<F>()
        );
        self.world.field_types.push(type_id);
        for shard in &mut self.shards {
            shard.core.fields.push(Box::new(field.clone()));
        }
    }

    /// Field `F` as seen by the first shard (every shard's copy receives the same updates).
    pub fn field<F: Field>(&self) -> Option<&F> {
        let index = self.world.field_types.iter().position(|t| *t == TypeId::of::<F>())?;
        self.shards[0].core.fields[index].as_any().downcast_ref()
    }

    /// The random variation of every route's delays, from now on (none, unless this is called).
    pub fn set_jitter(&mut self, jitter: Jitter) {
        self.world.jitter = jitter;
    }

    /// Adds these edges to the route of `owner`: where its sends with [`crate::Ctx::fanout`] go.
    ///
    /// On a node of a cluster, the edges to actors on other nodes are kept by those nodes: give each node the edges
    /// to its own actors (or all of them). If a node isn't given the edges that other nodes keep, the owner's node learns
    /// which nodes those are with [`Self::reached_from_elsewhere`] and [`Self::add_route_nodes`].
    ///
    /// # Panics
    /// If `owner` doesn't exist, or is replicated ([`Self::spawn_replicated`]).
    pub fn add_route(&mut self, owner: ActorId, edges: Vec<RouteEdge>) {
        let me = self.placement.node;
        let (owner_node, owner_shard) = self.world.dir.home(owner).expect("route owner exists");
        assert!(
            !self.world.dir.is_replicated(owner),
            "a replicated actor can't own a route"
        );
        let mut beyond = Beyond::default();
        let mut placed: Vec<(u16, Edge)> = Vec::with_capacity(edges.len());
        for mut e in edges {
            let home = self.world.dir.home(e.target);
            if home.is_some_and(|(node, _)| node != owner_node) {
                e.delay = e.delay.max(self.world.node_delay);
            }
            match home {
                Some((node, shard)) if node == me => {
                    if owner_node == me && shard != owner_shard {
                        beyond.add_shard(shard, e.delay);
                    }
                    if let Some(slot) = self.world.dir.locate(e.target) {
                        placed.push((shard, Edge::new(e, Place::new(slot.store, slot.index))));
                    }
                }
                Some((node, _)) if owner_node == me => beyond.add_node(node, e.delay),
                _ => {}
            }
        }
        placed.sort_by_key(|&(shard, _)| shard); // stable: each slice keeps the edges' order, but for their delays
        for chunk in placed.chunk_by(|a, b| a.0 == b.0) {
            let shard = chunk[0].0;
            let slices = &mut self.shards[usize::from(shard)].routes.slices;
            slices.add(owner, chunk.iter().map(|&(_, e)| e));
        }
        if beyond.shards != 0 || !beyond.nodes.is_empty() {
            self.note_beyond(owner, owner_shard, &beyond);
        }
    }

    /// Notes where the route of `owner`, on this shard here, leads as well.
    pub(crate) fn note_beyond(&mut self, owner: ActorId, shard: u16, more: &Beyond) {
        let beyond = self.shards[usize::from(shard)].routes.beyond.entry(owner).or_default();
        beyond.shards |= more.shards;
        beyond.to_shards = beyond.to_shards.min(more.to_shards);
        for &node in &more.nodes {
            beyond.add_node(node, more.to_nodes);
        }
    }

    /// For each node, the actors there whose routes reach actors here, in order, each with its shortest edge here (none for
    /// this one): for a build where each node only knows the edges to its own actors, tell each of the others (with
    /// [`Self::add_route_nodes`]).
    pub fn reached_from_elsewhere(&self) -> Vec<Vec<(ActorId, SimDuration)>> {
        let mut by_node = vec![Vec::new(); self.placement.nodes() as usize];
        for (owner, edges) in self.shards.iter().flat_map(|s| s.routes.slices.iter()) {
            if let Some((node, _)) = self.world.dir.home(owner)
                && node != self.placement.node
                && let Some((shortest, _)) = edges.delays()
            {
                by_node[node as usize].push((owner, shortest));
            }
        }
        for routes in &mut by_node {
            // (An actor with edges to several shards here is in it several times.)
            routes.sort_unstable();
            routes.dedup_by_key(|&mut (owner, _)| owner);
        }
        by_node
    }

    /// Every edge of a route that leads to an actor on this node, in no particular order: whose route it is, where it leads
    /// and its delay (but for the [`Jitter`]).
    pub fn edges_here(&self) -> impl Iterator<Item = (ActorId, RouteEdge)> + '_ {
        self.shards.iter().flat_map(|shard| {
            shard.routes.slices.iter().flat_map(move |(owner, edges)| {
                let edges: Vec<Edge> = edges.iter().collect();
                edges.into_iter().map(move |e| {
                    let edge = RouteEdge {
                        target: shard.core.actor_at(e.to),
                        delay: e.delay(),
                        edge: e.edge,
                    };
                    (owner, edge)
                })
            })
        })
    }

    /// Notes that `node` holds edges of the routes of these actors here, the shortest of them with this delay: sends along
    /// them reach it. (Any that aren't here are ignored.)
    pub fn add_route_nodes(&mut self, node: u32, routes: &[(ActorId, SimDuration)]) {
        for &(owner, delay) in routes {
            if let Some(shard) = self.world.dir.shard_here(owner) {
                let beyond = &mut self.shards[usize::from(shard)].routes.beyond;
                beyond.entry(owner).or_default().add_node(node, delay);
            }
        }
    }

    /// Adds or prunes an edge of the route of `owner` now (between runs; while running use [`Control::change_route`] or
    /// [`crate::Ctx::change_route`]). On a cluster, call it on the owner's node: a change to an edge to an actor on
    /// another node is sent there, and made at the start of the next run. Returns `true` if the owner is here and the
    /// target exists (and, for a change made here: it was made; for a prune, the edge was found).
    pub fn change_route(&mut self, owner: ActorId, op: TopologyOp) -> bool {
        let Some(shard) = self.world.dir.shard_here(owner) else {
            return false;
        };
        let (owned, forward) = self.shards[usize::from(shard)].note_topology(&self.world, owner, op);
        match forward {
            Some(f) if f.node == self.placement.node => {
                self.shards[usize::from(f.shard)].apply_slice(&self.world, owner, f.op)
            }
            Some(f) => {
                let key = OrderKey {
                    at: self.now,
                    src: ActorId::WORLD,
                    seq: 0,
                    sub: 0,
                };
                let item = Item::Slice {
                    owner,
                    op: Box::new(f.op),
                };
                self.shards[usize::from(shard)]
                    .core
                    .send_to_node(f.node, f.shard, key, item);
                owned
            }
            None => owned,
        }
    }

    /// Marks an actor as observed or not (between runs; while running use [`Control::observe`]).
    pub fn observe(&mut self, id: ActorId, observed: bool) -> bool {
        match self.world.locate(id) {
            Some(slot) => self.shards[usize::from(slot.shard)].set_observed(&self.world, id, observed),
            None => false,
        }
    }

    /// Sends `msg` from the outside world ([`ActorId::WORLD`]) to `to`, delivered at `at`.
    ///
    /// # Panics
    /// If `at` is earlier than [`Self::now`] (that time has already been processed).
    pub fn inject(&mut self, to: ActorId, at: SimTime, msg: M) {
        assert!(at >= self.now, "cannot inject into the past: {at} < {}", self.now);
        let key = OrderKey {
            at,
            src: ActorId::WORLD,
            seq: self.control.world_seq.fetch_add(1, Ordering::AcqRel),
            sub: 0,
        };
        match self.world.dir.home(to) {
            Some((node, shard)) if node == self.placement.node => self.shards[usize::from(shard)]
                .core
                .queue
                .push(key, Item::Message { dst: to, msg }),
            // Leaves for its node at the start of the next run.
            Some((node, shard)) => self.shards[0]
                .core
                .send_to_node(node, shard, key, Item::Message { dst: to, msg }),
            None => self.dropped_unknown += 1,
        }
    }

    // ----- inspection -----

    /// The simulation time processed so far: everything before it has been delivered.
    pub fn now(&self) -> SimTime {
        self.now
    }

    /// Number of shards.
    pub fn shards(&self) -> usize {
        self.shards.len()
    }

    /// Number of partitions.
    pub fn partitions(&self) -> u32 {
        self.config.partitions
    }

    /// The time of the next pending event on any shard, if any. Runs pending `on_start` handlers and control
    /// commands first, since they may schedule events.
    pub fn next_event_time(&mut self) -> Option<SimTime> {
        self.start_pending();
        self.shards
            .iter_mut()
            .map(|s| s.core.next_at())
            .min()
            .filter(|&t| t < SimTime::MAX)
    }

    /// Number of pending events.
    pub fn pending(&self) -> usize {
        self.shards.iter().map(|s| s.core.pending()).sum()
    }

    /// The lookahead: how far all shards can run in parallel without exchanging messages. It's the shortest delay
    /// of any route edge between shards (less the jitter allowance), or [`RuntimeConfig::min_remote_delay`] if that
    /// is shorter; on a cluster, the shorter of that and [`Self::node_lookahead`]. `SimDuration::MAX` means nothing
    /// crosses shards.
    pub fn lookahead(&self) -> SimDuration {
        self.shard_lookahead().min(self.node_lookahead())
    }

    /// While running by actor (if it does): how long a round can be, and how far ahead routes reach.
    fn rounds(&self) -> Option<(SimDuration, SimDuration)> {
        if !self.config.by_actor {
            return None;
        }
        let mut shortest = self
            .config
            .min_remote_delay
            .unwrap_or(SimDuration::MAX)
            .min(self.config.max_paced_window)
            .min(self.config.max_window);
        let mut longest = shortest;
        let reduction = self.world.jitter.max_reduction();
        for (owner, edges) in self.shards.iter().flat_map(|s| s.routes.slices.iter()) {
            let Some((min, max)) = edges.delays() else { continue };
            longest = longest.max(max.saturating_add(reduction));
            // (What comes from another node arrives in a window of its own.)
            if self.world.dir.shard_here(owner).is_some() {
                shortest = shortest.min(min.saturating_sub(reduction));
            }
        }
        if let Some(clock) = self.steps {
            // (A send may count from up to a step later than its time.)
            return Some((clock.whole(shortest), longest.saturating_add(clock.step())));
        }
        (shortest >= SHORTEST_ROUND).then_some((shortest, longest))
    }

    /// The lookahead between this node's own shards.
    fn shard_lookahead(&self) -> SimDuration {
        if self.shards.len() == 1 {
            return SimDuration::MAX;
        }
        self.shortest_edge(true)
            .min(self.config.min_remote_delay.unwrap_or(SimDuration::MAX))
            .max(SimDuration::NANOSECOND)
    }

    /// The shortest delay of anything between nodes ([`RuntimeConfig::node_delay`]); zero without a cluster.
    pub fn node_delay(&self) -> SimDuration {
        if self.placement.nodes() == 1 {
            return SimDuration::ZERO;
        }
        self.config.node_delay
    }

    /// The lookahead between nodes: how far the nodes of a cluster can go without exchanging messages. It's the
    /// shortest delay of any route edge from another node to this one (the cluster goes by the shortest of every
    /// node's), or [`RuntimeConfig::min_node_delay`] if that is shorter. `SimDuration::MAX` without a cluster.
    pub fn node_lookahead(&self) -> SimDuration {
        if self.placement.nodes() == 1 {
            return SimDuration::MAX;
        }
        let direct = self.config.min_node_delay.or(self.config.min_remote_delay);
        self.shortest_edge(false)
            .min(direct.unwrap_or(SimDuration::MAX).max(self.config.node_delay))
            .max(SimDuration::NANOSECOND)
    }

    /// The shortest delay (less the jitter allowance) of the route edges onto actors here from another shard of this
    /// node (`here`), or from another node.
    fn shortest_edge(&self, here: bool) -> SimDuration {
        let node = self.placement.node;
        let mut shortest = SimDuration::MAX;
        for (index, shard) in self.shards.iter().enumerate() {
            for (owner, edges) in shard.routes.slices.iter() {
                let Some(home) = self.world.dir.home(owner) else {
                    continue;
                };
                if (home.0 == node) != here || (here && home.1 == index as u16) {
                    continue;
                }
                if let Some((min, _)) = edges.delays() {
                    shortest = shortest.min(min);
                }
            }
        }
        if shortest == SimDuration::MAX {
            return shortest;
        }
        shortest.saturating_sub(self.world.jitter.max_reduction())
    }

    /// Counters, summed over shards.
    pub fn stats(&self) -> Stats {
        let mut total = Stats {
            dropped_unknown: self.dropped_unknown,
            ..Stats::default()
        };
        for shard in &self.shards {
            total.merge(&shard.core.stats);
        }
        total
    }

    /// How busy the shards are, and how many events each partition had, readable from anywhere while a run goes.
    pub fn activity(&self) -> Activity {
        self.activity.clone()
    }

    /// Wall time the shards have spent waiting for each other (and for other nodes) at window ends, summed over
    /// shards: with the run's wall time × shards, how much of the shards' time synchronization takes.
    pub fn sync_wait(&self) -> std::time::Duration {
        self.shards.iter().map(|s| s.sync_wait).sum()
    }

    /// How well paced runs kept to the clock.
    pub fn pacing_stats(&self) -> &PacingStats {
        &self.shards[0].pacing
    }

    /// Returns and clears the delivery trace (empty unless [`RuntimeConfig::trace`] is on).
    pub fn take_trace(&mut self) -> Vec<TraceEntry> {
        let mut all = Vec::new();
        for shard in &mut self.shards {
            if let Some(trace) = &mut shard.core.trace {
                all.append(trace);
            }
        }
        all
    }

    /// The actor with this ID, if it exists and is of type `A`.
    pub fn actor<A: Actor<M, E>>(&self, id: ActorId) -> Option<&A> {
        let slot = self.world.locate(id)?;
        if self.world.kind_types[usize::from(slot.kind)] != TypeId::of::<A>() {
            return None;
        }
        let store = &self.shards[usize::from(slot.shard)].stores[slot.store as usize];
        store
            .as_any()
            .downcast_ref::<Arena<A>>()?
            .actors
            .get(slot.index as usize)
    }

    /// Mutable access to the actor with this ID, if it exists and is of type `A`. For setup and inspection between
    /// runs, e.g. giving an actor the route it should fan out on.
    pub fn actor_mut<A: Actor<M, E>>(&mut self, id: ActorId) -> Option<&mut A> {
        let slot = self.world.locate(id)?;
        self.shards[usize::from(slot.shard)].actor_mut(&self.world, id)
    }

    /// Has `f` go through all actors of type `A` on this node, each shard's on a thread of its own: like
    /// [`Control::visit`], between runs.
    pub fn visit<A, R>(&mut self, f: impl Fn(&mut Visit<'_, A, M, E>) -> R + Sync) -> Vec<R>
    where
        A: Actor<M, E>,
        R: Send,
    {
        if let [shard] = &mut self.shards[..] {
            return vec![shard.visit(f)];
        }
        let f = &f;
        std::thread::scope(|scope| {
            let visits: Vec<_> = self
                .shards
                .iter_mut()
                .map(|shard| scope.spawn(move || shard.visit(f)))
                .collect();
            visits
                .into_iter()
                .map(|v| v.join().unwrap_or_else(|panic| resume_unwind(panic)))
                .collect()
        })
    }

    /// Releases unused capacity in actor storage, and returns to the system all memory that isn't used any more. Runs
    /// automatically before the first run after spawning.
    pub fn shrink_to_fit(&mut self) {
        for shard in &mut self.shards {
            for store in &mut shard.stores {
                store.shrink_to_fit();
            }
        }
        Arc::make_mut(&mut self.world.dir).blocks.shrink_to_fit();
        tempo_core::return_unused_memory();
        self.needs_shrink = false;
    }

    /// Approximate memory held by actors, their framework state, the directory and routes, in bytes.
    /// Excludes pending events.
    pub fn memory_bytes(&self) -> usize {
        let actors: usize = self
            .shards
            .iter()
            .flat_map(|s| &s.stores)
            .map(|store| store.memory_bytes())
            .sum();
        let directory = self.world.dir.blocks.capacity() * size_of::<Option<BlockEntry>>();
        let routes: usize = self
            .shards
            .iter()
            .map(|s| {
                let beyond: usize = s
                    .routes
                    .beyond
                    .values()
                    .map(|b| b.nodes.capacity() * size_of::<u32>())
                    .sum();
                s.routes.slices.memory_bytes() + beyond + s.routes.beyond.len() * size_of::<(ActorId, Beyond)>()
            })
            .sum();
        let steppers: usize = (self.shards.iter())
            .filter_map(|s| s.stepping.as_ref())
            .map(Stepping::memory_bytes)
            .sum();
        actors + directory + routes + steppers
    }

    // ----- running -----

    /// From the next run on, has all actors of one type computed together, in steps of this length, instead of giving
    /// each its turn: by the [`Stepper`] that `make` gives for each shard. An event counts from the step it comes in, and
    /// runs end between two steps (up to one later than asked).
    ///
    /// Rounds are whole steps then, and so are the windows between the nodes of a cluster: all of them must have steps of
    /// this length. What takes less than one arrives in the next round.
    ///
    /// # Panics
    /// If a step is shorter than 20 µs or longer than 1 ms, or if this runtime doesn't run
    /// [by actor](RuntimeConfig::by_actor) or records a trace.
    pub fn run_in_steps<S: Stepper<M, E>>(&mut self, step: SimDuration, mut make: impl FnMut(usize) -> S) {
        assert!(
            self.config.by_actor,
            "only running by actor can actors be computed in steps"
        );
        assert!(!self.config.trace, "there is no trace of actors computed in steps");
        let clock = StepClock::new(step);
        self.steps = Some(clock);
        for (i, shard) in self.shards.iter_mut().enumerate() {
            shard.stepping = Some(Stepping::new(clock, make(i)));
        }
    }

    /// The length of the steps that actors are computed in ([`Self::run_in_steps`]).
    pub fn steps(&self) -> Option<SimDuration> {
        self.steps.map(StepClock::step)
    }

    /// Delivers the single next event (the earliest on any shard) and returns its time, or `None` if nothing is
    /// pending. Runs on the calling thread.
    ///
    /// # Panics
    /// On a node of a cluster: nodes only run in step with each other.
    pub fn step(&mut self) -> Option<SimTime> {
        assert!(self.placement.nodes() == 1, "a node of a cluster can't step on its own");
        assert!(!self.config.by_actor, "there are no single steps when running by actor");
        self.start_pending();
        let (i, key) = self
            .shards
            .iter_mut()
            .enumerate()
            .filter_map(|(i, s)| s.core.queue.peek_key().map(|k| (i, k)))
            .min_by_key(|&(_, k)| k)?;
        let shard = &mut self.shards[i];
        let (key, item) = shard.core.queue.pop().filter(|(k, _)| *k == key).expect("peeked event");
        shard.core.window_end = key.at;
        shard.core.epoch_end = key.at;
        shard.deliver(&self.world, key, item);
        shard.core.events.flush(false);
        shard.publish_outputs(key.at, false);
        self.route_outbox(i);
        self.now = self.now.max(key.at);
        Some(key.at)
    }

    /// Delivers every event before `end`, then sets [`Self::now`] to `end`, pacing against the clock if it's in
    /// real-time mode. Returns early if the clock is stopped. Returns the number of events delivered.
    pub fn run_until(&mut self, end: SimTime) -> u64 {
        let token = self.clock.stop_token();
        self.run_to(end, token)
    }

    /// Like [`Self::run_until`], but any [`ClockHandle::stop`] issued after `token` was taken ends the run, even
    /// one issued before this call starts. Use it when the run starts on another thread: take the token before
    /// handing the runtime over, so a stop that races the thread's start isn't lost.
    pub fn run_until_unless_stopped(&mut self, end: SimTime, token: StopToken) -> u64 {
        self.run_to(end, token)
    }

    /// Applies the control commands waiting for a run (queries, updates, injections, route changes sent through a
    /// [`Control`] while no run was going, or as one ended), now, at the current time. Returns how many shards had
    /// any. Without this they wait for the next run.
    pub fn apply_control(&mut self) -> usize {
        let now = self.now;
        let mut applied = 0;
        for shard in &mut self.shards {
            if self.control.has_pending(shard.core.shard) {
                shard.apply_commands(&self.control, &self.world, now);
                applied += 1;
            }
        }
        applied
    }

    /// Runs until no events are pending, or the clock is stopped. In real-time mode the simulation keeps following
    /// the clock even when idle (live input may arrive), so it runs until stopped. Returns the number of events
    /// delivered.
    pub fn run(&mut self) -> u64 {
        let token = self.clock.stop_token();
        self.run_to(SimTime::MAX, token)
    }

    fn kind_of<A: Actor<M, E>>(&mut self) -> u16 {
        let type_id = TypeId::of::<A>();
        if let Some(&kind) = self.kind_ids.get(&type_id) {
            return kind;
        }
        let kind = u16::try_from(self.world.kind_types.len()).expect("too many actor kinds");
        self.world.kind_types.push(type_id);
        self.kind_ids.insert(type_id, kind);
        kind
    }

    /// Runs pending control commands and `on_start` handlers on the calling thread.
    fn start_pending(&mut self) {
        if self.needs_shrink {
            self.shrink_to_fit();
        }
        self.control.set_directory(Arc::clone(&self.world.dir));
        let now = self.now;
        for i in 0..self.shards.len() {
            self.shards[i].core.window_end = now;
            self.shards[i].core.epoch_end = now;
            self.shards[i].apply_commands(&self.control, &self.world, now);
            self.shards[i].run_starts(&self.world, now);
            self.route_outbox(i);
        }
    }

    /// Moves shard `i`'s cross-shard messages straight into their destination queues (single-threaded stepping).
    fn route_outbox(&mut self, i: usize) {
        for (to, items) in self.shards[i].take_outbox().into_iter().enumerate() {
            for (key, item) in items {
                self.shards[to].core.queue.push(key, item);
            }
        }
    }

    fn run_to(&mut self, end: SimTime, token: StopToken) -> u64 {
        if self.needs_shrink {
            self.shrink_to_fit();
        }
        self.control.set_directory(Arc::clone(&self.world.dir));
        let delivered_before = self.stats().delivered;
        let n = self.shards.len();
        // (Only whole steps can be computed.)
        let end = self.steps.map_or(end, |clock| clock.ceil(end));
        let plan = RunPlan {
            start: self.now,
            end,
            lookahead: self.shard_lookahead(),
            node_lookahead: self.node_lookahead(),
            rounds: self.rounds(),
            steps: self.steps,
            max_paced_window: self.config.max_paced_window,
            max_window: self.config.max_window,
            spin_threshold: self.config.spin_threshold,
            keep_up_warning: self.config.keep_up_warning,
        };
        self.clock.start_run(self.now);
        if let Some(link) = &self.link {
            link.begins();
        }
        let shared = RunShared {
            world: &self.world,
            mailboxes: (0..n * n).map(|_| Mutex::new(Vec::new())).collect(),
            barrier: WindowBarrier::new(n),
            clock: &self.clock,
            control: &self.control,
            stop_epoch: token.0,
            link: self.link.as_deref(),
            activity: &self.activity,
            agreed: AtomicU64::new(0),
        };
        let measured = self.activity.run();
        assert!(
            shared.link.is_some() || self.placement.nodes() == 1,
            "a node of a cluster needs a link (Runtime::set_link) to run"
        );

        let outcomes: Vec<ShardOutcome> = if n == 1 {
            vec![self.shards[0].work(&shared, &plan, 1)]
        } else {
            let results: Vec<_> = std::thread::scope(|scope| {
                let handles: Vec<_> = self
                    .shards
                    .iter_mut()
                    .map(|shard| {
                        let shared = &shared;
                        let plan = &plan;
                        scope.spawn(move || {
                            let result = catch_unwind(AssertUnwindSafe(|| shard.work(shared, plan, n)));
                            if result.is_err() {
                                // Release the other shards from the barrier instead of leaving them waiting.
                                shared.barrier.poison();
                            }
                            result
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().expect("shard thread returned"))
                    .collect()
            });
            let mut outcomes = Vec::with_capacity(n);
            for result in results {
                match result {
                    Ok(outcome) => outcomes.push(outcome),
                    Err(panic) => resume_unwind(panic),
                }
            }
            outcomes
        };

        drop(measured);
        self.clock.arrived();
        self.clock.release();
        self.control.forget_save();
        if let Some(link) = &self.link {
            link.ends();
        }

        // Messages still in mailboxes (a stopped run can leave some) go back into their destination queues.
        for (index, mailbox) in shared.mailboxes.into_iter().enumerate() {
            let to = index % n;
            for (key, item) in mailbox.into_inner().unwrap_or_else(|p| p.into_inner()) {
                self.shards[to].core.queue.push(key, item);
            }
        }

        let stopped = outcomes.iter().any(|o| o.stopped);
        let processed = outcomes.iter().map(|o| o.processed).max().unwrap_or(self.now);
        let last_event = self.shards.iter().map(|s| s.last_event).max().unwrap_or(self.now);
        self.now = if !stopped && end != SimTime::MAX {
            self.now.max(end)
        } else if stopped {
            self.now.max(processed)
        } else {
            self.now.max(last_event)
        };
        self.clock.publish_progress(self.now);
        self.stats().delivered - delivered_before
    }
}

/// Publishes system events on a runtime's bus from outside it (see [`Runtime::system_publisher`]).
#[derive(Clone, Debug)]
pub struct SystemPublisher {
    bus: Arc<SystemBus>,
}

impl SystemPublisher {
    /// Publishes `event`, at simulation time `at`.
    pub fn publish(&self, at: SimTime, event: crate::SystemEvent) {
        self.bus.publish(at, event);
    }
}

impl<M, E> fmt::Debug for Runtime<M, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime")
            .field("now", &self.now)
            .field("shards", &self.shards.len())
            .field("partitions", &self.config.partitions)
            .finish_non_exhaustive()
    }
}
