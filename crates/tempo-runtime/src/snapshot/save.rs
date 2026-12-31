//! Taking a snapshot: each shard writes the pieces of its partitions.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempo_core::{BlockId, OrderKey};
use tempo_queue::{HeapQueue, TimeQueue};

use super::{
    FieldCodec, Holds, Moment, SavedActor, SavedEdge, SavedEvent, SavedItem, Sink, SnapshotCodec, SnapshotError, err,
    field_codecs, put,
};
use crate::placement::Partition;
use crate::route::Edges;
use crate::shard::{BlockEntry, Core, Item, Queue, Routes, Shard, World};
use crate::{ActorId, EdgeIdx, Runtime, SimDuration, SimTime, parallel};

/// A piece is passed on once it has so many bytes.
pub(super) const ENOUGH: usize = 1 << 20;
/// What a shard collects for all its partitions at the same time takes about so many bytes at most. (So with many
/// partitions, the pieces are smaller.)
const AT_ONCE: usize = 8 << 20;
/// But no smaller than this.
const LEAST: usize = 1 << 14;

impl<M, E> Runtime<M, E>
where
    M: Clone + Send + Serialize + DeserializeOwned + 'static,
    E: Clone + Send + 'static,
{
    /// Saves the runtime's state (between runs; while one is paused, see [`crate::Control::save`]): passes it to `sink`, a
    /// piece of about a megabyte at a time, on as many threads as there are shards. On a node of a cluster, the part it
    /// holds: a whole snapshot has every node's pieces ([`Moment::with`]).
    ///
    /// # Errors
    /// If an actor kind or field has no codec, or one from `sink`.
    pub fn save(&mut self, codec: &SnapshotCodec<M, E>, sink: &Sink<'_>) -> Result<Moment, SnapshotError> {
        let (world, now) = (&self.world, self.now);
        let shards: Vec<_> = self.shards.iter_mut().collect();
        let saved = parallel::map(shards.len(), shards, |(), shard| shard.save(world, now, codec, sink));
        saved.into_iter().collect::<Result<(), _>>()?;
        Ok(Moment {
            now,
            world_seq: self.control.world_seq.load(Ordering::Acquire),
        })
    }
}

impl<M, E> Shard<M, E>
where
    M: Clone + Send + Serialize + DeserializeOwned + 'static,
    E: Clone + Send + 'static,
{
    /// Saves this shard's part: its actors, the edges that lead to them, and the events on their way to them. (What every
    /// node has is saved by the first.) Every other shard must be at the same point (between runs, or waiting at the same
    /// window start). The run goes on as it would have.
    pub(crate) fn save(
        &mut self,
        world: &World,
        now: SimTime,
        codec: &SnapshotCodec<M, E>,
        sink: &Sink<'_>,
    ) -> Result<(), SnapshotError> {
        let saving = Saving {
            world,
            now,
            codec,
            fields: field_codecs(world, codec)?,
            by_actor: self.core.by_actor,
            sink,
        };
        self.between_turns(world, now, |shard| {
            let mut events = Sorting::new(shard, world, Holds::Events, sink);
            // (What actors send themselves now, in place of what they do by themselves, is only for the snapshot.)
            let queue = std::mem::replace(&mut shard.core.queue, Queue::Heap(HeapQueue::new()));
            let saved = shard.save_actors(&saving, &mut events);
            shard.core.queue = queue;
            saved?;
            shard.save_events(&saving, &mut events);
            events.finish()?;
            shard.save_edges(world, sink)?;
            if world.dir.node == 0 && shard.core.shard == 0 {
                let states: Vec<_> = shard.core.fields.iter().zip(&saving.fields).collect();
                let states: Vec<_> = states.iter().map(|(field, c)| (c.save)(field.as_any())).collect();
                let mut piece = Vec::new();
                put(&mut piece, &Holds::Fields);
                put(&mut piece, &states);
                sink(None, &piece)?;
            }
            Ok(())
        })
    }

    /// The actors, block by block. In a run by actor, adds what those that do something by themselves would send themselves
    /// for it to `events`.
    fn save_actors(&mut self, saving: &Saving<'_, M, E>, events: &mut Sorting<'_>) -> Result<(), SnapshotError> {
        let &Saving {
            world,
            now,
            codec,
            ref fields,
            by_actor,
            sink,
        } = saving;
        // (New actors start with the next run, all at once. So in a block, those that haven't yet are the last ones.)
        let mut waiting: HashMap<BlockId, u32> = HashMap::new();
        for id in &self.pending_starts {
            let first = waiting.entry(id.block()).or_insert(u32::MAX);
            *first = (*first).min(u32::from(id.index_in_block()));
        }
        let (mut piece, mut state) = (Vec::new(), Vec::new());
        for (block, entry) in here(world, self.core.shard) {
            let type_id = world.kind_types[usize::from(entry.kind)];
            let kind = codec
                .kinds
                .get(&type_id)
                .ok_or_else(|| err(format!("actor kind #{} has no snapshot codec", entry.kind)))?;
            let store = entry.store as usize;
            let partition = partition(entry);
            let stepped = by_actor && self.is_stepped(entry.store);
            let waiting = waiting.get(&block).copied().unwrap_or(u32::MAX);
            let restless = if by_actor {
                self.stores[store].restless()
            } else {
                Vec::new()
            };
            let mut restless = restless.into_iter().map(|(i, _)| i).peekable();
            for index in 0..entry.count {
                let id = ActorId::from_parts(block, u16::try_from(index).expect("block index"));
                if restless.next_if_eq(&index).is_some() || stepped {
                    self.stores[store].end_turns(index, &mut self.core, &self.routes, world, now, id);
                    while let Some((key, item)) = self.core.queue.pop() {
                        events.item(world, &self.core, &self.routes, fields, key, &item);
                    }
                }
                if piece.is_empty() {
                    put(&mut piece, &Holds::Actors);
                    put(&mut piece, &(id.raw(), &kind.name));
                }
                state.clear();
                (kind.save)(self.stores[store].as_any(), index, &mut state)
                    .ok_or_else(|| err(format!("actor {id} is missing")))?;
                let meta = self.stores[store]
                    .meta_mut(index)
                    .ok_or_else(|| err(format!("actor {id} has no metadata")))?;
                let known = SavedActor {
                    seq: meta.seq.peek(),
                    rng: meta.rng.clone(),
                    observed: meta.observed,
                    failed: meta.failed,
                    started: index < waiting,
                };
                put(&mut piece, &known);
                put(&mut piece, &(state.len() as u32));
                piece.extend_from_slice(&state);
                if piece.len() >= ENOUGH || index + 1 == entry.count {
                    sink(partition, &piece)?;
                    piece.clear();
                }
            }
        }
        Ok(())
    }

    /// All pending events. (Broadcasts and field updates are in every shard's queue, and every node's: the first shard of the
    /// first node saves them.)
    fn save_events(&self, saving: &Saving<'_, M, E>, events: &mut Sorting<'_>) {
        let (world, fields) = (saving.world, &saving.fields);
        self.core.queue.each(|key, item| {
            let first = world.dir.node == 0 && self.core.shard == 0;
            if first || !matches!(item, Item::Broadcast { .. } | Item::Field { .. }) {
                events.item(world, &self.core, &self.routes, fields, key, item);
            }
        });
        self.core.calendar.each(|key, to, edge, msg| {
            let dst = self.core.actor_at(to);
            match edge {
                Some(edge) => events.routed(world, key, dst, edge, msg),
                None => events.message(world, key, dst, msg),
            }
        });
    }

    /// This shard's slices of the routes. (A route's edges are spread over the shards of its targets; restoring puts them back
    /// with their targets, however the network is placed then.)
    fn save_edges(&self, world: &World, sink: &Sink<'_>) -> Result<(), SnapshotError> {
        let mut pieces = Sorting::new(self, world, Holds::Edges, sink);
        let mut partitions = vec![None; self.stores.len()];
        for (_, entry) in here(world, self.core.shard) {
            partitions[entry.store as usize] = Some(partition(entry));
        }
        for (owner, edges) in self.routes.slices.iter() {
            for e in edges.iter() {
                // (Those to actors that every node has are saved by the first.)
                if let Some(partition) = partitions[e.to.store()] {
                    pieces.edge(partition, owner, self.core.actor_at(e.to), e.edge, e.delay());
                }
            }
        }
        pieces.finish()
    }
}

/// What it takes to save a shard's part.
struct Saving<'a, M, E> {
    world: &'a World,
    now: SimTime,
    codec: &'a SnapshotCodec<M, E>,
    fields: Vec<&'a FieldCodec>,
    /// The run goes actor by actor: what actors do by themselves isn't in the queue.
    by_actor: bool,
    sink: &'a Sink<'a>,
}

/// The blocks of actors that a shard saves. (Those with actors that every node has are saved by the first node.)
fn here(world: &World, shard: u16) -> impl Iterator<Item = (BlockId, &BlockEntry)> {
    let node = world.dir.node;
    let blocks = (0..).zip(&world.dir.blocks);
    blocks.filter_map(move |(block, entry)| {
        let entry = entry.as_ref()?;
        let mine = entry.node == node && entry.shard == shard && (node == 0 || !entry.replicated);
        mine.then_some((BlockId::new(block), entry))
    })
}

/// The partition of a block's actors, unless every node has them.
fn partition(entry: &BlockEntry) -> Option<Partition> {
    (!entry.replicated).then_some(Partition(entry.counted))
}

/// Puts what is about the same partition together, and passes it on a piece at a time.
pub(super) struct Sorting<'a> {
    holds: Holds,
    enough: usize,
    /// What isn't passed on yet: about what every node has, then about each partition.
    open: Vec<Begun>,
    sink: &'a Sink<'a>,
    failure: Option<SnapshotError>,
}

/// The beginning of a piece.
#[derive(Clone, Default)]
struct Begun {
    bytes: Vec<u8>,
    /// The last edge's sender and delay.
    owner: u64,
    delay: u32,
}

impl<'a> Sorting<'a> {
    fn new<M, E>(shard: &Shard<M, E>, world: &World, holds: Holds, sink: &'a Sink<'a>) -> Self {
        let mut partitions: Vec<_> = here(world, shard.core.shard).map(|(_, entry)| entry.counted).collect();
        partitions.sort_unstable();
        partitions.dedup();
        Self::of(partitions.len(), holds, sink)
    }

    /// For so many partitions.
    pub(super) fn of(partitions: usize, holds: Holds, sink: &'a Sink<'a>) -> Self {
        Self {
            holds,
            enough: (AT_ONCE / partitions.max(1)).clamp(LEAST, ENOUGH),
            open: Vec::new(),
            sink,
            failure: None,
        }
    }

    /// Has `add` add something about `partition`.
    fn add(&mut self, partition: Option<Partition>, add: impl FnOnce(&mut Begun)) {
        let i = partition.map_or(0, |p| p.0 as usize + 1);
        if i >= self.open.len() {
            self.open.resize(i + 1, Begun::default());
        }
        let begun = &mut self.open[i];
        if begun.bytes.is_empty() {
            put(&mut begun.bytes, &self.holds);
        }
        add(begun);
        if begun.bytes.len() >= self.enough {
            self.pass_on(i);
        }
    }

    fn pass_on(&mut self, i: usize) {
        let begun = &mut self.open[i];
        if self.failure.is_none() {
            let partition = i.checked_sub(1).map(|p| Partition(p as u32));
            self.failure = (self.sink)(partition, &begun.bytes).err();
        }
        begun.bytes.clear();
        (begun.owner, begun.delay) = (0, 0);
    }

    /// Passes on the rest.
    pub(super) fn finish(mut self) -> Result<(), SnapshotError> {
        for i in 0..self.open.len() {
            if !self.open[i].bytes.is_empty() {
                self.pass_on(i);
            }
        }
        self.failure.map_or(Ok(()), Err)
    }

    pub(super) fn edge(
        &mut self,
        partition: Option<Partition>,
        owner: ActorId,
        target: ActorId,
        edge: EdgeIdx,
        delay: SimDuration,
    ) {
        let delay = u32::try_from(delay.as_nanos()).expect("a route's delays fit");
        self.add(partition, |begun| {
            let more = owner.raw().wrapping_sub(begun.owner).cast_signed();
            let before = if more == 0 { begun.delay } else { 0 };
            let saved = SavedEdge {
                owner: more,
                target: target.raw(),
                delay: delay.wrapping_sub(before),
                edge: edge.0,
            };
            put(&mut begun.bytes, &saved);
            (begun.owner, begun.delay) = (owner.raw(), delay);
        });
    }

    pub(super) fn event<M: Serialize>(&mut self, partition: Option<Partition>, key: OrderKey, item: SavedItem<&M>) {
        let event = SavedEvent {
            at: key.at.as_nanos(),
            src: key.src.raw(),
            seq: key.seq,
            sub: key.sub,
            item,
        };
        self.add(partition, |begun| put(&mut begun.bytes, &event));
    }

    /// A message for `dst`, on this node. (Every node has those for an actor that every node has.)
    fn message<M: Serialize>(&mut self, world: &World, key: OrderKey, dst: ActorId, msg: &M) {
        let partition = world.dir.partition(dst);
        if partition.is_some() || world.dir.node == 0 {
            self.event(partition, key, SavedItem::Message { dst: dst.raw(), msg });
        }
    }

    fn routed<M: Serialize>(&mut self, world: &World, key: OrderKey, dst: ActorId, edge: EdgeIdx, msg: &M) {
        let (partition, dst, edge) = (world.dir.partition(dst), dst.raw(), edge.0);
        self.event(partition, key, SavedItem::Routed { dst, edge, msg });
    }

    fn item<M: Serialize, E>(
        &mut self,
        world: &World,
        core: &Core<M, E>,
        routes: &Routes,
        fields: &[&FieldCodec],
        key: OrderKey,
        item: &Item<M>,
    ) {
        match item {
            Item::Message { dst, msg } => self.message(world, key, *dst, msg),
            Item::Routed { dst, edge, msg } => self.routed(world, key, *dst, *edge, msg),
            Item::Broadcast { target, msg } => {
                let target = target.as_ref().into();
                self.event(None, key, SavedItem::Broadcast { target, msg });
            }
            Item::Field { field, update } => {
                let update = (fields[usize::from(*field)].encode_update)(update.as_ref());
                self.event::<M>(None, key, SavedItem::Field { field: *field, update });
            }
            // A change to a slice is saved as the change: restoring sends it from the route owner again.
            Item::Topology { owner, op } | Item::Slice { owner, op } => {
                let op = op.as_ref().into();
                let owner = owner.raw();
                self.event::<M>(
                    world.dir.partition(ActorId::from_raw(owner)),
                    key,
                    SavedItem::Topology { owner, op },
                );
            }
            // A send along a route not yet delivered to this shard's slice: saved as the events it becomes (the slice may be
            // elsewhere after restoring).
            Item::Fanout { base, msg } => {
                for e in routes.slices.get(key.src).iter().flat_map(Edges::iter) {
                    let dst = core.actor_at(e.to);
                    let delay = (world.jitter).apply(e.delay(), world.seed, key.src, key.seq, dst, e.edge.0);
                    let key = OrderKey {
                        at: (*base + delay).max(key.at),
                        sub: e.edge.0,
                        ..key
                    };
                    self.routed(world, key, dst, e.edge, msg);
                }
            }
        }
    }
}
