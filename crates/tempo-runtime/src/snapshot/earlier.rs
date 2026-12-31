//! Snapshots as earlier versions saved them.

use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tempo_core::OrderKey;

use super::save::{ENOUGH, Sorting};
use super::{Holds, Moment, SavedActor, SavedItem, Snapshot, SnapshotError, WireOp, WireTarget, err, put, take};
use crate::placement::Partition;
use crate::{ActorId, ActorRng, EdgeIdx, SimDuration, SimTime};

/// A snapshot as earlier versions saved it: all in one.
#[derive(Debug, Deserialize)]
pub struct EarlierSnapshot {
    now: u64,
    world_seq: u64,
    /// By ID.
    actors: Vec<Actor>,
    events: Vec<Event>,
    /// Every route's edges, by the actor that sends along it. (A route may be here in several parts.)
    routes: Vec<(u64, Vec<Edge>)>,
    fields: Vec<Vec<u8>>,
}

#[derive(Debug, Deserialize)]
struct Actor {
    id: u64,
    kind: String,
    state: Vec<u8>,
    seq: u64,
    rng: ActorRng,
    observed: bool,
    failed: bool,
}

/// The target, the delay in ns, and the receiver's edge index.
type Edge = (u64, u64, u32);

#[derive(Debug, Deserialize)]
struct Event {
    at: u64,
    src: u64,
    seq: u64,
    sub: u32,
    item: Item,
}

/// (What was in one of these is encoded by itself.)
#[derive(Debug, Deserialize)]
enum Item {
    Message { dst: u64, msg: Vec<u8> },
    Routed { dst: u64, edge: u32, msg: Vec<u8> },
    Broadcast { target: Vec<u8>, msg: Vec<u8> },
    Field { field: u16, update: Vec<u8> },
    Topology { owner: u64, op: Vec<u8> },
}

impl EarlierSnapshot {
    /// For a snapshot that knows routes by numbers, as those of the first versions do (the first added is 0): `owner` says
    /// which actor sends along each. Any that nobody sends along are left out.
    pub fn name_routes(&mut self, owner: impl Fn(u32) -> Option<ActorId>) {
        let owner = |number: u64| u32::try_from(number).ok().and_then(&owner).map(ActorId::raw);
        self.routes.retain_mut(|(route, _)| {
            let id = owner(*route);
            *route = id.unwrap_or(*route);
            id.is_some()
        });
        self.events.retain_mut(|e| match &mut e.item {
            Item::Topology { owner: route, .. } => {
                let id = owner(*route);
                *route = id.unwrap_or(*route);
                id.is_some()
            }
            _ => true,
        });
    }

    /// The same as this version takes it. `partition` says where an actor was added, unless every node has a copy of it
    /// (see [`crate::Homes::partition_of`]), and `M` is what messages are.
    ///
    /// # Errors
    /// If it is damaged.
    pub fn in_pieces<M: Serialize + DeserializeOwned>(
        mut self,
        partition: impl Fn(ActorId) -> Option<Partition>,
    ) -> Result<Snapshot, SnapshotError> {
        let pieces = Mutex::new(Vec::new());
        let sink = |partition: Option<Partition>, bytes: &[u8]| {
            let mut pieces = pieces.lock().unwrap_or_else(PoisonError::into_inner);
            pieces.push((partition, bytes.to_vec()));
            Ok(())
        };
        let partition = |id: u64| partition(ActorId::from_raw(id));
        let mut fields = Vec::new();
        put(&mut fields, &Holds::Fields);
        put(&mut fields, &self.fields);
        sink(None, &fields)?;

        let in_a_row =
            |a: &Actor, b: &Actor| b.id == a.id + 1 && partition(a.id) == partition(b.id) && a.kind == b.kind;
        for actors in self.actors.chunk_by(in_a_row) {
            let mut piece = Vec::new();
            for (i, a) in (1..).zip(actors) {
                if piece.is_empty() {
                    put(&mut piece, &Holds::Actors);
                    put(&mut piece, &(a.id, &a.kind));
                }
                let known = SavedActor {
                    seq: a.seq,
                    rng: a.rng.clone(),
                    observed: a.observed,
                    failed: a.failed,
                    started: true,
                };
                put(&mut piece, &known);
                put(&mut piece, &a.state);
                if piece.len() >= ENOUGH || i == actors.len() {
                    sink(partition(a.id), &piece)?;
                    piece.clear();
                }
            }
        }

        let mut edges = Sorting::of(64, Holds::Edges, &sink);
        for (owner, route) in &mut self.routes {
            route.sort_by_key(|&(_, delay, _)| delay);
            for &(target, delay, edge) in &*route {
                if u32::try_from(delay).is_err() {
                    return Err(err(format!("the snapshot is damaged: a delay of {delay} ns")));
                }
                let (owner, to) = (ActorId::from_raw(*owner), ActorId::from_raw(target));
                edges.edge(
                    partition(target),
                    owner,
                    to,
                    EdgeIdx(edge),
                    SimDuration::from_nanos(delay),
                );
            }
        }
        edges.finish()?;

        let mut events = Sorting::of(64, Holds::Events, &sink);
        for Event {
            at,
            src,
            seq,
            sub,
            item,
        } in &self.events
        {
            let key = OrderKey {
                at: SimTime::from_nanos(*at),
                src: ActorId::from_raw(*src),
                seq: *seq,
                sub: *sub,
            };
            match item {
                Item::Message { dst, msg } => {
                    let msg = &decoded::<M>(msg)?;
                    events.event(partition(*dst), key, SavedItem::Message { dst: *dst, msg });
                }
                Item::Routed { dst, edge, msg } => {
                    let (dst, edge, msg) = (*dst, *edge, &decoded::<M>(msg)?);
                    events.event(partition(dst), key, SavedItem::Routed { dst, edge, msg });
                }
                Item::Broadcast { target, msg } => {
                    let (target, msg): (WireTarget, _) = (decoded(target)?, &decoded::<M>(msg)?);
                    events.event(None, key, SavedItem::Broadcast { target, msg });
                }
                Item::Field { field, update } => {
                    let (field, update) = (*field, update.clone());
                    events.event::<M>(None, key, SavedItem::Field { field, update });
                }
                Item::Topology { owner, op } => {
                    let (owner, op): (_, WireOp) = (*owner, decoded(op)?);
                    events.event::<M>(partition(owner), key, SavedItem::Topology { owner, op });
                }
            }
        }
        events.finish()?;
        let at = Moment {
            now: SimTime::from_nanos(self.now),
            world_seq: self.world_seq,
        };
        let pieces = pieces.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok(Snapshot { at, pieces })
    }
}

fn decoded<T: DeserializeOwned>(mut bytes: &[u8]) -> Result<T, SnapshotError> {
    take(&mut bytes)
}
