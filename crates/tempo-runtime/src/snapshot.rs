//! Snapshots: a runtime's whole changing state, saved between runs (or while one is paused) and restored into a runtime
//! built the same way.
//!
//! A snapshot is keyed by actor ID, not by where actors live: IDs depend only on how the network was built (its
//! partitions), so a snapshot taken on 2 shards restores onto 8, or onto the nodes of a cluster. What it holds:
//!
//! - every actor's state (through [`Persist`]) and its framework state (random stream, sequence counter, flags);
//! - every pending event (messages, spikes in flight, timers, broadcasts, field updates, route changes);
//! - every route's edges (connections change while running) and every field's state;
//! - the simulation time and the control plane's sequence counter.
//!
//! It consists of **pieces** of a limited size, each about actors of one partition (or about what every node has): their
//! states, the edges that lead to them, or the events on their way to them. A piece can be read by itself. So a large
//! network's snapshot is never in memory as a whole: each shard writes its own pieces one after another
//! ([`Runtime::save`]), and whoever has a partition then reads only its pieces ([`Runtime::load`]).
//!
//! Restoring needs a runtime with the same actors: build the same network (same description and seed, spawning the
//! same actors in the same order). Actors' `on_start` handlers don't run again: their scheduled events are in the
//! snapshot. (Those of actors added since the last run do, with the next.)

mod earlier;
mod load;
mod save;

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::broadcast::Target;
use crate::field::Field;
use crate::placement::Partition;
use crate::shard::{Arena, World};
use crate::{Actor, ActorId, ActorRng, EdgeIdx, RouteEdge, Runtime, SimDuration, SimTime, TopologyOp};

pub use earlier::EarlierSnapshot;

/// An actor whose state can be saved and restored.
pub trait Persist<M, E>: Actor<M, E> {
    /// What changes about it as it runs.
    type State: Serialize + DeserializeOwned;
    /// Its state now.
    fn save(&self) -> Self::State;
    /// Takes back a saved state (into an actor built the same way).
    fn restore(&mut self, state: Self::State);
}

/// A field whose state can be saved and restored (like [`Persist`] for actors). Its updates are saved as they
/// are, so they must be serializable too.
pub trait PersistField: Field<Update: Serialize + DeserializeOwned> {
    /// What changes about it as it runs.
    type State: Serialize + DeserializeOwned;
    /// Its state now.
    fn save(&self) -> Self::State;
    /// Takes back a saved state (into a field built the same way).
    fn restore(&mut self, state: Self::State);
}

/// Something went wrong taking or restoring a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotError(pub String);

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SnapshotError {}

fn err(message: impl Into<String>) -> SnapshotError {
    SnapshotError(message.into())
}

/// When a snapshot was taken.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    /// Everything before this was processed.
    pub now: SimTime,
    /// The control plane's sequence counter.
    pub(crate) world_seq: u64,
}

impl Moment {
    /// That of the whole snapshot, whose parts the nodes of a cluster took: this is the first node's, `other` another's.
    #[must_use]
    pub fn with(self, other: Self) -> Self {
        Self {
            now: self.now,
            world_seq: self.world_seq.max(other.world_seq),
        }
    }
}

/// Where the pieces of a snapshot go, on several threads at once. Each is about actors of this partition (none: about what
/// every node has). An error ends the save.
pub type Sink<'a> = dyn Fn(Option<Partition>, &[u8]) -> Result<(), SnapshotError> + Send + Sync + 'a;

/// A snapshot in memory.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// When it was taken.
    pub at: Moment,
    /// Its pieces, in no particular order: each with the partition it is about.
    pub pieces: Vec<(Option<Partition>, Vec<u8>)>,
}

impl<M, E> Runtime<M, E>
where
    M: Clone + Send + Serialize + DeserializeOwned + 'static,
    E: Clone + Send + 'static,
{
    /// The runtime's state, in memory (see [`Self::save`]).
    ///
    /// # Errors
    /// If an actor kind or field has no codec.
    pub fn snapshot(&mut self, codec: &SnapshotCodec<M, E>) -> Result<Snapshot, SnapshotError> {
        let pieces = Mutex::default();
        let at = self.save(codec, &|partition, bytes| {
            let mut pieces: std::sync::MutexGuard<'_, Vec<_>> = pieces.lock().unwrap_or_else(PoisonError::into_inner);
            pieces.push((partition, bytes.to_vec()));
            Ok(())
        })?;
        let pieces = pieces.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok(Snapshot { at, pieces })
    }

    /// Takes back a snapshot (see [`Self::load`]).
    ///
    /// # Errors
    /// If the runtime has different actors, or a kind or field has no codec, or the snapshot is damaged.
    pub fn restore(&mut self, codec: &SnapshotCodec<M, E>, snapshot: &Snapshot) -> Result<(), SnapshotError> {
        let (me, node_of) = (self.world.dir.node, self.nodes_of_partitions());
        let mine: Vec<&Vec<u8>> = (snapshot.pieces.iter())
            .filter(|(partition, _)| partition.is_none_or(|p| node_of(p) == me))
            .map(|(_, bytes)| bytes)
            .collect();
        self.load(codec, snapshot.at, mine.len(), &|i| Ok(mine[i].clone()), 1)
    }
}

// ----- what the pieces hold -----

/// What a piece holds: its first byte.
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
enum Holds {
    /// The states of a runtime's fields, in the order they were added: `Vec<Vec<u8>>`.
    Fields,
    /// Actors with consecutive IDs, all of one kind: the first's ID and the kind's name (as registered in the
    /// [`SnapshotCodec`]), then of each a [`SavedActor`] and its state ([`Persist::State`], encoded), with its length first.
    Actors,
    /// [`SavedEdge`]s, one after another.
    Edges,
    /// [`SavedEvent`]s, one after another.
    Events,
}

/// What the framework knows of an actor, as saved.
#[derive(Serialize, Deserialize)]
struct SavedActor {
    seq: u64,
    rng: ActorRng,
    observed: bool,
    failed: bool,
    /// Whether its `on_start` has run.
    started: bool,
}

/// An edge of a route, as saved. The edges of a route come together, those with the shortest delays first.
#[derive(Serialize, Deserialize)]
struct SavedEdge {
    /// How much greater the sender's ID is than that of the edge before (or than 0).
    owner: i64,
    target: u64,
    /// The delay in ns: how much longer it is than that of the edge before, if that has the same sender.
    delay: u32,
    edge: u32,
}

/// An event on its way, as saved.
#[derive(Serialize, Deserialize)]
struct SavedEvent<M> {
    at: u64,
    src: u64,
    seq: u64,
    sub: u32,
    item: SavedItem<M>,
}

#[derive(Serialize, Deserialize)]
enum SavedItem<M> {
    Message { dst: u64, msg: M },
    Routed { dst: u64, edge: u32, msg: M },
    Broadcast { target: WireTarget, msg: M },
    Field { field: u16, update: Vec<u8> },
    Topology { owner: u64, op: WireOp },
}

/// Adds `value` to `bytes`, encoded.
fn put<T: Serialize + ?Sized>(bytes: &mut Vec<u8>, value: &T) {
    struct Onto<'a>(&'a mut Vec<u8>);

    impl postcard::ser_flavors::Flavor for Onto<'_> {
        type Output = ();

        fn try_push(&mut self, byte: u8) -> postcard::Result<()> {
            self.0.push(byte);
            Ok(())
        }

        fn try_extend(&mut self, bytes: &[u8]) -> postcard::Result<()> {
            self.0.extend_from_slice(bytes);
            Ok(())
        }

        fn finalize(self) -> postcard::Result<()> {
            Ok(())
        }
    }

    postcard::serialize_with_flavor(value, Onto(bytes)).expect("a snapshot's values encode");
}

/// Takes the next value from `bytes`.
fn take<'a, T: Deserialize<'a>>(bytes: &mut &'a [u8]) -> Result<T, SnapshotError> {
    let (value, rest) = postcard::take_from_bytes(bytes).map_err(|e| err(format!("the snapshot is damaged: {e}")))?;
    *bytes = rest;
    Ok(value)
}

type SaveFn = fn(&dyn Any, u32, &mut Vec<u8>) -> Option<()>;
type LoadFn = fn(&mut dyn Any, u32, &[u8]) -> Result<(), SnapshotError>;
type FieldSaveFn = fn(&dyn Any) -> Vec<u8>;
type FieldLoadFn = fn(&mut dyn Any, &[u8]) -> Result<(), SnapshotError>;
type UpdateEncodeFn = fn(&dyn Any) -> Vec<u8>;
type UpdateDecodeFn = fn(&[u8]) -> Option<Box<dyn Any + Send>>;

struct KindCodec {
    name: String,
    save: SaveFn,
    load: LoadFn,
}

struct FieldCodec {
    save: FieldSaveFn,
    load: FieldLoadFn,
    encode_update: UpdateEncodeFn,
    decode_update: UpdateDecodeFn,
}

/// How each kind of actor and each field is saved: register every kind the runtime has ([`Self::actor`], or
/// [`Self::stateless`] for actors with nothing to save) and every type of field it may have.
pub struct SnapshotCodec<M, E> {
    kinds: HashMap<TypeId, KindCodec>,
    fields: HashMap<TypeId, FieldCodec>,
    _types: PhantomData<fn(M, E)>,
}

impl<M, E> Default for SnapshotCodec<M, E> {
    fn default() -> Self {
        Self {
            kinds: HashMap::new(),
            fields: HashMap::new(),
            _types: PhantomData,
        }
    }
}

impl<M, E> std::fmt::Debug for SnapshotCodec<M, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapshotCodec")
            .field("kinds", &self.kinds.values().map(|k| &k.name).collect::<Vec<_>>())
            .field("fields", &self.fields.len())
            .finish()
    }
}

impl<M: 'static, E: 'static> SnapshotCodec<M, E> {
    /// An empty codec.
    pub fn new() -> Self {
        Self::default()
    }

    /// Actors of type `A` are saved with [`Persist`], under `name` (stable across versions of the program).
    pub fn actor<A: Persist<M, E>>(mut self, name: &str) -> Self {
        self.kinds.insert(
            TypeId::of::<A>(),
            KindCodec {
                name: name.to_string(),
                save: |store, index, bytes| {
                    let arena = store.downcast_ref::<Arena<A>>()?;
                    let actor = arena.actors.get(index as usize)?;
                    put(bytes, &actor.save());
                    Some(())
                },
                load: |store, index, bytes| {
                    let arena = store
                        .downcast_mut::<Arena<A>>()
                        .ok_or_else(|| err("actor kind mismatch"))?;
                    let actor = arena
                        .actors
                        .get_mut(index as usize)
                        .ok_or_else(|| err("no such actor"))?;
                    let state = postcard::from_bytes(bytes).map_err(|e| err(format!("actor state: {e}")))?;
                    actor.restore(state);
                    Ok(())
                },
            },
        );
        self
    }

    /// Actors of type `A` have no state of their own (only the framework's: random stream, counters).
    pub fn stateless<A: Actor<M, E>>(mut self, name: &str) -> Self {
        self.kinds.insert(
            TypeId::of::<A>(),
            KindCodec {
                name: name.to_string(),
                save: |_, _, _| Some(()),
                load: |_, _, _| Ok(()),
            },
        );
        self
    }

    /// Fields of type `F` are saved with [`PersistField`] (if the runtime has one).
    pub fn field<F: PersistField>(mut self) -> Self {
        self.fields.insert(
            TypeId::of::<F>(),
            FieldCodec {
                save: |f| {
                    postcard::to_stdvec(&f.downcast_ref::<F>().expect("field type").save()).expect("field encodes")
                },
                load: |f, bytes| {
                    let field = f.downcast_mut::<F>().ok_or_else(|| err("field type mismatch"))?;
                    field.restore(postcard::from_bytes(bytes).map_err(|e| err(format!("field state: {e}")))?);
                    Ok(())
                },
                encode_update: |u| {
                    postcard::to_stdvec(u.downcast_ref::<F::Update>().expect("update type")).expect("encodes")
                },
                decode_update: |bytes| {
                    postcard::from_bytes::<F::Update>(bytes)
                        .ok()
                        .map(|u| Box::new(u) as Box<dyn Any + Send>)
                },
            },
        );
        self
    }
}

/// The codec of each of the runtime's fields, in its order.
fn field_codecs<'c, M, E>(world: &World, codec: &'c SnapshotCodec<M, E>) -> Result<Vec<&'c FieldCodec>, SnapshotError> {
    world
        .field_types
        .iter()
        .enumerate()
        .map(|(i, t)| {
            codec
                .fields
                .get(t)
                .ok_or_else(|| err(format!("field #{i} has no snapshot codec")))
        })
        .collect()
}

/// A [`Target`], as saved.
#[derive(Serialize, Deserialize)]
enum WireTarget {
    Group(u32),
    Region {
        center: [f64; 3],
        radius: f64,
        base_delay: u64,
        speed: f64,
    },
}

impl From<&Target> for WireTarget {
    fn from(target: &Target) -> Self {
        match *target {
            Target::Group(g) => Self::Group(g.0),
            Target::Region(r) => Self::Region {
                center: r.center,
                radius: r.radius,
                base_delay: r.base_delay.as_nanos(),
                speed: r.speed,
            },
        }
    }
}

impl From<WireTarget> for Target {
    fn from(target: WireTarget) -> Self {
        match target {
            WireTarget::Group(g) => Self::Group(crate::GroupId(g)),
            WireTarget::Region {
                center,
                radius,
                base_delay,
                speed,
            } => Self::Region(crate::SpatialBroadcast {
                center,
                radius,
                base_delay: SimDuration::from_nanos(base_delay),
                speed,
            }),
        }
    }
}

/// A [`TopologyOp`], as saved.
#[derive(Serialize, Deserialize)]
enum WireOp {
    Connect { target: u64, delay: u64, edge: u32 },
    Prune { target: u64, edge: u32 },
}

impl From<&TopologyOp> for WireOp {
    fn from(op: &TopologyOp) -> Self {
        match *op {
            TopologyOp::Connect(e) => Self::Connect {
                target: e.target.raw(),
                delay: e.delay.as_nanos(),
                edge: e.edge.0,
            },
            TopologyOp::Prune { target, edge } => Self::Prune {
                target: target.raw(),
                edge: edge.0,
            },
        }
    }
}

impl From<WireOp> for TopologyOp {
    fn from(op: WireOp) -> Self {
        match op {
            WireOp::Connect { target, delay, edge } => Self::Connect(RouteEdge {
                target: ActorId::from_raw(target),
                delay: SimDuration::from_nanos(delay),
                edge: EdgeIdx(edge),
            }),
            WireOp::Prune { target, edge } => Self::Prune {
                target: ActorId::from_raw(target),
                edge: EdgeIdx(edge),
            },
        }
    }
}
