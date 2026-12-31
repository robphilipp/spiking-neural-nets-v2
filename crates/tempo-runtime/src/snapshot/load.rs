//! Taking back a snapshot, piece by piece.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempo_core::{BlockId, OrderKey, SeqCounter};
use tempo_queue::TimeQueue;

use super::{
    FieldCodec, Holds, Moment, SavedActor, SavedEdge, SavedEvent, SavedItem, SnapshotCodec, SnapshotError, err,
    field_codecs, take,
};
use crate::bulk::Onto;
use crate::route::NumberedEdge;
use crate::shard::{Directory, Item, Routes, Shard, World};
use crate::turns::Place;
use crate::{ActorId, EdgeIdx, Runtime, SimTime, parallel};

impl<M, E> Runtime<M, E>
where
    M: Clone + Send + Serialize + DeserializeOwned + 'static,
    E: Clone + Send + 'static,
{
    /// Takes back a snapshot (between runs), into a runtime built the same way it was: the same actors spawned in the same
    /// order, on any number of shards or nodes. `read` gives each of its pieces, in any order, on up to `threads` threads at
    /// once: those about partitions that run here ([`Self::nodes_of_partitions`]), and those about what every node has.
    ///
    /// On a cluster, each node then only knows the edges to its own actors: tell the others, as after a build (see
    /// [`Self::reached_from_elsewhere`]).
    ///
    /// # Errors
    /// If the runtime has different actors, or a kind or field has no codec, or the snapshot is damaged, or one from `read`.
    /// The runtime then has only a part of it.
    pub fn load(
        &mut self,
        codec: &SnapshotCodec<M, E>,
        at: Moment,
        pieces: usize,
        read: &(dyn Fn(usize) -> Result<Vec<u8>, SnapshotError> + Sync),
        threads: usize,
    ) -> Result<(), SnapshotError> {
        // What was built is replaced by what was saved; nothing starts again.
        for shard in &mut self.shards {
            shard.forget_events();
            shard.routes = Routes::default();
        }
        let numbers = Numbers::new(&self.world.dir)?;
        let loading = Loading {
            world: &self.world,
            codec,
            fields: field_codecs(&self.world, codec)?,
            numbers: &numbers,
            shards: self.shards.iter_mut().map(Mutex::new).collect(),
        };
        let gave_up = AtomicBool::new(false);
        let loaded = parallel::map(threads, (0..pieces).collect(), |(), i| {
            if gave_up.load(Ordering::Relaxed) {
                return Ok(Loaded::Rest);
            }
            let loaded = read(i).and_then(|bytes| loading.piece(&bytes));
            gave_up.fetch_or(loaded.is_err(), Ordering::Relaxed);
            loaded
        });
        drop(loading);
        let (mut has_fields, mut edges) = (false, Vec::new());
        for loaded in loaded {
            match loaded? {
                Loaded::Fields => has_fields = true,
                Loaded::Edges(shard, more) => edges.push((Onto::Places(shard), more)),
                Loaded::Rest => {}
            }
        }
        if !has_fields {
            return Err(err("the snapshot isn't complete"));
        }
        self.add_edges_onto(numbers.count(), |number| numbers.actor(number), edges, threads);
        self.now = at.now;
        for shard in &mut self.shards {
            shard.core.window_end = self.now;
            shard.core.epoch_end = self.now;
            shard.last_event = self.now;
            // (Pieces come in any order.)
            shard.pending_starts.sort_unstable();
        }
        self.control.world_seq.fetch_max(at.world_seq, Ordering::AcqRel);
        self.needs_shrink = true;
        Ok(())
    }
}

/// All actors, numbered in the order of their IDs.
struct Numbers {
    /// The number of each block's first actor, and how many there are.
    firsts: Vec<u32>,
}

impl Numbers {
    fn new(dir: &Directory) -> Result<Self, SnapshotError> {
        let mut firsts = Vec::with_capacity(dir.blocks.len() + 1);
        let mut count = 0u32;
        for entry in &dir.blocks {
            firsts.push(count);
            let more = entry.as_ref().map_or(0, |e| e.count);
            count = (count.checked_add(more)).ok_or_else(|| err("there are too many actors to restore"))?;
        }
        firsts.push(count);
        Ok(Self { firsts })
    }

    fn count(&self) -> u32 {
        self.firsts.last().copied().unwrap_or(0)
    }

    fn of(&self, id: ActorId) -> Option<u32> {
        let block = usize::try_from(id.block().raw()).ok()?;
        let (first, end) = (*self.firsts.get(block)?, *self.firsts.get(block + 1)?);
        let number = first + u32::from(id.index_in_block());
        (number < end).then_some(number)
    }

    fn actor(&self, number: u32) -> ActorId {
        let block = self.firsts.partition_point(|&first| first <= number) - 1;
        ActorId::from_parts(BlockId::new(block as u64), (number - self.firsts[block]) as u16)
    }
}

/// What is left to do of a piece.
enum Loaded {
    Fields,
    /// Edges to actors on this shard.
    Edges(u16, Vec<NumberedEdge>),
    /// Nothing.
    Rest,
}

/// What it takes to load a piece.
struct Loading<'a, M, E> {
    world: &'a World,
    codec: &'a SnapshotCodec<M, E>,
    fields: Vec<&'a FieldCodec>,
    numbers: &'a Numbers,
    shards: Vec<Mutex<&'a mut Shard<M, E>>>,
}

impl<'a, M, E> Loading<'a, M, E>
where
    M: Clone + Send + Serialize + DeserializeOwned + 'static,
    E: Clone + Send + 'static,
{
    fn piece(&self, mut bytes: &[u8]) -> Result<Loaded, SnapshotError> {
        match take(&mut bytes)? {
            Holds::Fields => self.load_fields(&take::<Vec<Vec<u8>>>(&mut bytes)?),
            Holds::Actors => self.load_actors(bytes),
            Holds::Edges => self.load_edges(bytes),
            Holds::Events => self.load_events(bytes),
        }
    }

    fn shard(&self, shard: u16) -> MutexGuard<'_, &'a mut Shard<M, E>> {
        let shard = self.shards[usize::from(shard)].lock();
        shard.unwrap_or_else(PoisonError::into_inner)
    }

    fn load_fields(&self, states: &[Vec<u8>]) -> Result<Loaded, SnapshotError> {
        if states.len() != self.fields.len() {
            return Err(err("the snapshot's fields don't match the runtime's"));
        }
        for shard in 0..self.shards.len() {
            let mut shard = self.shard(shard as u16);
            for ((field, c), state) in shard.core.fields.iter_mut().zip(&self.fields).zip(states) {
                (c.load)(field.as_any_mut(), state)?;
            }
        }
        Ok(Loaded::Fields)
    }

    fn load_actors(&self, mut bytes: &[u8]) -> Result<Loaded, SnapshotError> {
        let (first, saved): (u64, &str) = take(&mut bytes)?;
        let first = ActorId::from_raw(first);
        let slot = self.world.locate(first).ok_or_else(|| missing(first))?;
        let type_id = self.world.kind_types[usize::from(slot.kind)];
        let kind = (self.codec.kinds.get(&type_id))
            .ok_or_else(|| err(format!("actor kind #{} has no snapshot codec", slot.kind)))?;
        if kind.name != saved {
            let kind = &kind.name;
            return Err(err(format!("actor {first} is a {kind}, the snapshot has a {saved}")));
        }
        let mut shard = self.shard(slot.shard);
        let shard = &mut **shard;
        let store = &mut shard.stores[slot.store as usize];
        for i in 0.. {
            if bytes.is_empty() {
                break;
            }
            let id = ActorId::from_raw(first.raw() + i);
            let known: SavedActor = take(&mut bytes)?;
            let length: u32 = take(&mut bytes)?;
            let (state, rest) = (bytes.split_at_checked(length as usize))
                .ok_or_else(|| err("the snapshot is damaged: an actor's state is cut off"))?;
            bytes = rest;
            let index = slot.index + i as u32;
            let meta = store.meta_mut(index).ok_or_else(|| missing(id))?;
            meta.seq = SeqCounter::starting_at(known.seq);
            meta.rng = known.rng;
            meta.observed = known.observed;
            meta.failed = known.failed;
            (kind.load)(store.as_any_mut(), index, state)?;
            if !known.started {
                shard.pending_starts.push(id);
            }
        }
        Ok(Loaded::Rest)
    }

    fn load_edges(&self, mut bytes: &[u8]) -> Result<Loaded, SnapshotError> {
        let (mut owner, mut number, mut delay) = (ActorId::from_raw(0), 0, 0u32);
        let mut shard = None;
        // (Most edges take 8 bytes or more.)
        let mut edges = Vec::with_capacity(bytes.len() / 8);
        while !bytes.is_empty() {
            let saved: SavedEdge = take(&mut bytes)?;
            if saved.owner != 0 || edges.is_empty() {
                owner = ActorId::from_raw(owner.raw().wrapping_add_signed(saved.owner));
                number = self.numbers.of(owner).ok_or_else(|| missing(owner))?;
                delay = 0;
                if self.world.dir.is_replicated(owner) {
                    return Err(err(format!("actor {owner} can't have a route")));
                }
            }
            delay = delay.wrapping_add(saved.delay);
            let target = ActorId::from_raw(saved.target);
            let slot = self.world.locate(target).ok_or_else(|| missing(target))?;
            if *shard.get_or_insert(slot.shard) != slot.shard {
                return Err(err("the snapshot's actors are in other partitions than the runtime's"));
            }
            edges.push(NumberedEdge {
                from: number,
                target: Place::new(slot.store, slot.index).raw(),
                edge: EdgeIdx(saved.edge),
                delay_ns: delay,
            });
        }
        edges.shrink_to_fit();
        Ok(shard.map_or(Loaded::Rest, |shard| Loaded::Edges(shard, edges)))
    }

    fn load_events(&self, mut bytes: &[u8]) -> Result<Loaded, SnapshotError> {
        // All but a few are for the same shard.
        let mut open: Option<(u16, MutexGuard<'_, &'a mut Shard<M, E>>)> = None;
        while !bytes.is_empty() {
            let SavedEvent::<M> {
                at,
                src,
                seq,
                sub,
                item,
            } = take(&mut bytes)?;
            let key = OrderKey {
                at: SimTime::from_nanos(at),
                src: ActorId::from_raw(src),
                seq,
                sub,
            };
            let (to, item) = match item {
                SavedItem::Message { dst, msg } => {
                    let dst = ActorId::from_raw(dst);
                    (dst, Item::Message { dst, msg })
                }
                SavedItem::Routed { dst, edge, msg } => {
                    let (dst, edge) = (ActorId::from_raw(dst), EdgeIdx(edge));
                    (dst, Item::Routed { dst, edge, msg })
                }
                SavedItem::Topology { owner, op } => {
                    let (owner, op) = (ActorId::from_raw(owner), Box::new(op.into()));
                    (owner, Item::Topology { owner, op })
                }
                SavedItem::Broadcast { target, msg } => {
                    open = None;
                    let target: crate::broadcast::Target = target.into();
                    self.on_every_shard(key, || {
                        let (target, msg): (_, M) = (Box::new(target), msg.clone());
                        Ok(Item::Broadcast { target, msg })
                    })?;
                    continue;
                }
                SavedItem::Field { field, update } => {
                    open = None;
                    let c = (self.fields.get(usize::from(field)))
                        .ok_or_else(|| err(format!("field {field} has no codec")))?;
                    self.on_every_shard(key, || {
                        let update = (c.decode_update)(&update).ok_or_else(|| err("bad field update"))?;
                        Ok(Item::Field { field, update })
                    })?;
                    continue;
                }
            };
            let shard = self.world.dir.shard_here(to).ok_or_else(|| missing(to))?;
            if open.as_ref().is_none_or(|(of, _)| *of != shard) {
                // (One at a time.)
                drop(open.take());
                open = Some((shard, self.shard(shard)));
            }
            if let Some((_, shard)) = &mut open {
                shard.core.queue.push(key, item);
            }
        }
        Ok(Loaded::Rest)
    }

    fn on_every_shard(
        &self,
        key: OrderKey,
        item: impl Fn() -> Result<Item<M>, SnapshotError>,
    ) -> Result<(), SnapshotError> {
        for shard in 0..self.shards.len() {
            self.shard(shard as u16).core.queue.push(key, item()?);
        }
        Ok(())
    }
}

fn missing(id: ActorId) -> SnapshotError {
    err(format!(
        "actor {id} doesn't exist here: was the network built the same way?"
    ))
}
