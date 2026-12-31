//! Snapshots: a restored runtime continues exactly as the original would have, on any number of shards.
#![cfg(feature = "serde")]

use std::sync::{Arc, Mutex};

use rand::RngExt;
use serde::{Deserialize, Serialize};
use tempo_runtime::{
    Actor, ActorId, Ctx, EdgeIdx, Field, Persist, PersistField, QueueKind, RouteEdge, Runtime, RuntimeConfig,
    SimDuration, SimTime, Snapshot, SnapshotCodec, Timer, TimerToken, TopologyOp,
};

#[derive(Clone, Serialize, Deserialize)]
enum Msg {
    Pulse(u64),
    Tick(TimerToken),
}

/// A running total every actor adds to (a field).
#[derive(Clone, Default, Serialize, Deserialize)]
struct Total(u64);

impl Field for Total {
    type Update = u64;
    fn apply(&mut self, _at: SimTime, update: u64) {
        self.0 = self.0.wrapping_add(update);
    }
}

impl PersistField for Total {
    type State = u64;
    fn save(&self) -> u64 {
        self.0
    }
    fn restore(&mut self, state: u64) {
        self.0 = state;
    }
}

/// Accumulates what it receives, fans out at random, re-arms a timer, adds edges now and then, and reads the field.
struct Node {
    peers: Arc<Vec<ActorId>>,
    value: u64,
    timer: Timer,
}

#[derive(Serialize, Deserialize)]
struct NodeState {
    value: u64,
    timer: Timer,
}

const MS: SimDuration = SimDuration::MILLISECOND;

impl Actor<Msg, (u64, u64)> for Node {
    fn on_start(&mut self, ctx: &mut Ctx<'_, Msg, (u64, u64)>) {
        let token = self.timer.arm();
        let delay = MS * ctx.rng().random_range(1..5);
        ctx.schedule_self(delay, Msg::Tick(token));
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, (u64, u64)>, _from: ActorId, msg: Msg) {
        let total = ctx.field::<Total>().map_or(0, |t| t.0);
        match msg {
            Msg::Pulse(v) => self.value = self.value.wrapping_mul(31).wrapping_add(v ^ total),
            Msg::Tick(token) => {
                if !self.timer.fire(token) {
                    return;
                }
                let token = self.timer.arm();
                let delay = MS * ctx.rng().random_range(1..5);
                ctx.schedule_self(delay, Msg::Tick(token));
            }
        }
        let roll: u32 = ctx.rng().random_range(0..100);
        if roll < 30 {
            ctx.fanout(Msg::Pulse(self.value));
        }
        if roll < 2 {
            let raw = ctx.rng().random_range(0..N);
            let edge = RouteEdge {
                target: self.peers[raw as usize],
                delay: MS * 3,
                edge: EdgeIdx(raw),
            };
            ctx.change_route(ctx.me(), TopologyOp::Connect(edge));
        }
        if roll == 99 {
            ctx.update_field::<Total>(MS * 2, self.value & 0xff);
        }
        ctx.emit((ctx.now().as_nanos(), self.value));
    }
}

impl Persist<Msg, (u64, u64)> for Node {
    type State = NodeState;
    fn save(&self) -> NodeState {
        NodeState {
            value: self.value,
            timer: self.timer.clone(),
        }
    }
    fn restore(&mut self, state: NodeState) {
        self.value = state.value;
        self.timer = state.timer;
    }
}

const N: u32 = 60;

fn codec() -> SnapshotCodec<Msg, (u64, u64)> {
    SnapshotCodec::new().actor::<Node>("node").field::<Total>()
}

/// The same network, on `shards` shards.
fn build(shards: usize) -> Runtime<Msg, (u64, u64)> {
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 11,
        shards,
        partitions: 6,
        queue: QueueKind::Wheel {
            bucket: SimDuration::MICROSECOND,
        },
        ..RuntimeConfig::default()
    });
    rt.add_field(Total::default());
    let ids: Vec<ActorId> = (0..N)
        .map(|_| {
            rt.spawn(Node {
                peers: Arc::default(),
                value: 0,
                timer: Timer::default(),
            })
        })
        .collect();
    let peers = Arc::new(ids.clone());
    for (i, &id) in ids.iter().enumerate() {
        let edges = (1..4)
            .map(|k| {
                let j = (i * 7 + k * 13) % N as usize;
                RouteEdge {
                    target: ids[j],
                    delay: MS * (1 + k as u64),
                    edge: EdgeIdx(i as u32),
                }
            })
            .collect();
        rt.add_route(id, edges);
        let node = rt.actor_mut::<Node>(id).unwrap();
        node.peers = Arc::clone(&peers);
    }
    rt.buffer_events();
    rt
}

fn at(ms: u64) -> SimTime {
    SimTime::from_start(MS * ms)
}

/// Everything emitted, in a canonical order.
fn events(rt: &mut Runtime<Msg, (u64, u64)>) -> Vec<(u64, u64, u64)> {
    let mut e: Vec<_> = rt
        .take_events()
        .into_iter()
        .map(|e| (e.event.0, e.src.raw(), e.event.1))
        .collect();
    e.sort_unstable();
    e
}

fn values(rt: &Runtime<Msg, (u64, u64)>) -> Vec<u64> {
    let first = rt.actor::<Node>(ActorId::from_raw(0)).map(|n| Arc::clone(&n.peers));
    let peers = first.expect("the first actor");
    peers.iter().map(|&id| rt.actor::<Node>(id).unwrap().value).collect()
}

#[test]
fn a_restored_runtime_continues_exactly_on_any_number_of_shards() {
    // The reference: one uninterrupted run.
    let mut reference = build(1);
    reference.run_until(at(200));
    let snapshot: Snapshot = reference.snapshot(&codec()).expect("snapshot");
    let _ = events(&mut reference);
    reference.run_until(at(500));
    let expected = events(&mut reference);
    let expected_values = values(&reference);
    let expected_total = reference.field::<Total>().unwrap().0;
    assert!(
        expected.len() > 1000,
        "the test network is busy ({} events)",
        expected.len()
    );
    // A snapshot survives encoding.
    let bytes = postcard_roundtrip(&snapshot);
    for shards in [1, 2, 3] {
        let mut rt = build(shards);
        rt.restore(&codec(), &bytes).expect("restore");
        assert_eq!(rt.now(), at(200));
        rt.run_until(at(500));
        assert_eq!(events(&mut rt), expected, "{shards} shard(s)");
        assert_eq!(values(&rt), expected_values);
        assert_eq!(rt.field::<Total>().unwrap().0, expected_total);
    }
}

#[test]
fn snapshots_taken_on_several_shards_restore_on_one() {
    let mut two = build(3);
    two.run_until(at(150));
    let snapshot = two.snapshot(&codec()).expect("snapshot");
    two.run_until(at(300));
    let expected = values(&two);

    let mut one = build(1);
    one.restore(&codec(), &snapshot).expect("restore");
    one.run_until(at(300));
    assert_eq!(values(&one), expected);
}

#[test]
fn a_snapshot_doesnt_disturb_the_run() {
    let mut a = build(2);
    let mut b = build(2);
    a.run_until(at(100));
    b.run_until(at(100));
    let _ = a.snapshot(&codec()).expect("snapshot");
    a.run_until(at(250));
    b.run_until(at(250));
    assert_eq!(values(&a), values(&b));
    assert_eq!(events(&mut a), events(&mut b));
}

#[test]
fn restoring_into_a_different_network_fails() {
    let mut rt = build(1);
    rt.run_until(at(10));
    let snapshot = rt.snapshot(&codec()).expect("snapshot");
    let other = SnapshotCodec::new().actor::<Node>("other").field::<Total>();
    let err = build(1).restore(&other, &snapshot).unwrap_err();
    assert!(err.0.contains("is a other, the snapshot has a node"), "{err}");
    let mut empty = Runtime::<Msg, (u64, u64)>::new(RuntimeConfig::default());
    empty.add_field(Total::default());
    let err = empty.restore(&codec(), &snapshot).unwrap_err();
    assert!(err.0.contains("doesn't exist here"), "{err}");
    // A codec that doesn't describe every field is refused.
    let bare = SnapshotCodec::<Msg, (u64, u64)>::new().actor::<Node>("node");
    assert!(rt.snapshot(&bare).is_err());
}

/// What is missing or cut off is noticed.
#[test]
fn a_damaged_snapshot_is_refused() {
    let mut rt = build(2);
    rt.run_until(at(50));
    let snapshot = rt.snapshot(&codec()).expect("snapshot");
    // (What every node has: the total.)
    let shared = snapshot.pieces.iter().position(|(partition, _)| partition.is_none());
    let mut without = snapshot.clone();
    without.pieces.remove(shared.expect("the fields are in a piece"));
    let err = build(1).restore(&codec(), &without).unwrap_err();
    assert!(err.0.contains("isn't complete"), "{err}");
    for i in 0..snapshot.pieces.len() {
        let mut cut = snapshot.clone();
        cut.pieces[i].1.pop();
        let err = build(2).restore(&codec(), &cut).unwrap_err();
        assert!(err.0.contains("damaged"), "{err}");
    }
}

/// What doesn't fit where the pieces go ends the save, and the run can go on.
#[test]
fn an_error_from_the_sink_ends_the_save() {
    let (mut rt, mut other) = (build(2), build(2));
    rt.run_until(at(50));
    other.run_until(at(50));
    let count = std::sync::atomic::AtomicUsize::new(0);
    let saved = rt.save(&codec(), &|_, _| {
        if count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 5 {
            return Err(tempo_runtime::SnapshotError("the disk is full".into()));
        }
        Ok(())
    });
    assert_eq!(saved.unwrap_err().0, "the disk is full");
    rt.run_until(at(100));
    other.run_until(at(100));
    assert_eq!(events(&mut rt), events(&mut other));
}

/// An actor added between runs starts with the next run, also when the runtime is saved before that.
#[test]
fn an_actor_added_before_a_save_starts_when_the_run_goes_on() {
    let newcomer = |rt: &mut Runtime<Msg, (u64, u64)>| {
        rt.spawn(Node {
            peers: Arc::new((0..N.into()).map(ActorId::from_raw).collect()),
            value: 7,
            timer: Timer::default(),
        })
    };
    let mut reference = build(1);
    reference.run_until(at(100));
    let _ = events(&mut reference);
    let id = newcomer(&mut reference);
    let snapshot = reference.snapshot(&codec()).expect("snapshot");
    reference.run_until(at(200));
    let expected = events(&mut reference);
    assert!(expected.iter().any(|&(_, src, _)| src == id.raw()), "it runs");
    for shards in [1, 3] {
        let mut rt = build(shards);
        assert_eq!(newcomer(&mut rt), id);
        rt.restore(&codec(), &snapshot).expect("restore");
        rt.run_until(at(200));
        assert_eq!(events(&mut rt), expected, "{shards} shard(s)");
    }
}

/// Encodes and decodes a snapshot (as saving it to a file would).
fn postcard_roundtrip(s: &Snapshot) -> Snapshot {
    let bytes = postcard::to_stdvec(s).expect("encodes");
    postcard::from_bytes(&bytes).expect("decodes")
}

#[test]
fn a_paused_run_can_be_saved_through_the_control_plane() {
    // The reference.
    let mut reference = build(1);
    reference.run_until(at(500));
    let expected = values(&reference);

    // Run to 100 ms, then a paced run that starts paused: save it through the control plane, then stop it.
    let mut rt = build(3);
    rt.run_until(at(100));
    let clock = rt.clock();
    clock.set_time_factor(1.0);
    clock.pause();
    let control = rt.control();
    let run = std::thread::spawn(move || {
        rt.run_until(at(500));
        rt
    });
    let pieces = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&pieces);
    let saved = control
        .save(
            Arc::new(codec()),
            Arc::new(move |partition, bytes: &[u8]| {
                sink.lock().unwrap().push((partition, bytes.to_vec()));
                Ok(())
            }),
        )
        .wait_timeout(std::time::Duration::from_secs(10))
        .expect("an answer")
        .expect("not cancelled")
        .expect("saved");
    assert_eq!(saved.now, at(100));
    let snapshot = Snapshot {
        at: saved,
        pieces: std::mem::take(&mut *pieces.lock().unwrap()),
    };
    clock.stop();
    let rt = run.join().unwrap();
    assert!(rt.now() <= at(500));

    // Continued elsewhere: exactly the reference.
    for shards in [1, 2] {
        let mut restored = build(shards);
        restored.restore(&codec(), &snapshot).expect("restore");
        restored.run_until(at(500));
        assert_eq!(values(&restored), expected, "{shards} shard(s)");
    }
}
