//! Snapshots: a restored runtime continues exactly as the original would have, on any number of shards.
#![cfg(feature = "serde")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rand::RngExt;
use serde::{Deserialize, Serialize};
use tempo_runtime::{
    Actor, ActorId, Cancelled, ClockHandle, Control, Ctx, EdgeIdx, Field, Pacing, Persist, PersistField, QueueKind,
    RouteEdge, Runtime, RuntimeConfig, SimDuration, SimTime, Snapshot, SnapshotCodec, SnapshotError, Timer, TimerToken,
    TopologyOp,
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

/// Saves the run through its control plane as it goes on.
fn save_during(control: &Control<Msg, (u64, u64)>) -> Result<Snapshot, Cancelled> {
    let pieces = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&pieces);
    let saved = control.save(
        Arc::new(codec()),
        Arc::new(move |partition, bytes: &[u8]| {
            sink.lock().unwrap().push((partition, bytes.to_vec()));
            Ok(())
        }),
        || {},
    );
    let begun = Instant::now();
    let at = loop {
        if let Some(at) = saved.wait_timeout(Duration::from_millis(5)) {
            break at?;
        }
        // (Asked for after the run's end, it would wait for the next one.)
        if control.clock().sim_time() >= at(500) {
            control.cancel_save();
        }
        assert!(begun.elapsed() < Duration::from_secs(10), "no answer");
    };
    let pieces = std::mem::take(&mut *pieces.lock().unwrap());
    let at = at.expect("saved");
    Ok(Snapshot { at, pieces })
}

/// Runs to 500 ms on `shards` shards, as `drive` controls it. Returns what the run came to, and what that returned.
fn drive<T>(
    shards: usize,
    pacing: Pacing,
    drive: impl FnOnce(&Control<Msg, (u64, u64)>, &ClockHandle) -> T,
) -> (Runtime<Msg, (u64, u64)>, T) {
    let mut rt = build(shards);
    let (control, clock) = (rt.control(), rt.clock());
    match pacing {
        Pacing::AsFastAsPossible => clock.set_as_fast_as_possible(),
        Pacing::RealTime { time_factor } => clock.set_time_factor(time_factor),
    }
    std::thread::scope(|s| {
        let run = s.spawn(move || {
            rt.run_until(at(500));
            rt
        });
        let driven = drive(&control, &clock);
        (run.join().unwrap(), driven)
    })
}

fn reference() -> (Vec<u64>, Vec<(u64, u64, u64)>) {
    let mut reference = build(1);
    reference.run_until(at(500));
    (values(&reference), events(&mut reference))
}

#[test]
fn a_run_can_be_saved_as_it_goes_on() {
    let expected = reference();
    for (shards, pacing) in [
        (1, Pacing::AsFastAsPossible),
        (3, Pacing::AsFastAsPossible),
        (1, Pacing::RealTime { time_factor: 0.4 }),
        (3, Pacing::RealTime { time_factor: 0.4 }),
    ] {
        // Again and again, until the run is over.
        let (mut rt, snapshots) = drive(shards, pacing, |control, _| {
            let mut all = Vec::new();
            while let Ok(snapshot) = save_during(control) {
                all.push(snapshot);
                std::thread::sleep(Duration::from_millis(5));
                if all.last().unwrap().at.now >= at(480) {
                    break;
                }
            }
            all
        });
        assert_eq!(rt.now(), at(500));
        assert_eq!(
            (values(&rt), events(&mut rt)),
            expected,
            "{shards} shard(s), {pacing:?}"
        );
        if pacing != Pacing::AsFastAsPossible {
            assert!(snapshots.len() > 5, "{} saved on {shards} shard(s)", snapshots.len());
        }
        // Each is the run as it was then: continued elsewhere, it goes the same way.
        for snapshot in snapshots {
            let mut restored = build(2);
            restored.restore(&codec(), &snapshot).expect("restore");
            assert_eq!(restored.now(), snapshot.at.now);
            restored.run_until(at(500));
            let events = events(&mut restored);
            let from = snapshot.at.now.as_nanos();
            assert!(events.iter().all(|e| e.0 >= from));
            assert_eq!(events[..], expected.1[expected.1.partition_point(|e| e.0 < from)..]);
            assert_eq!(
                values(&restored),
                expected.0,
                "{shards} shard(s), saved at {:?}",
                snapshot.at
            );
        }
    }
}

#[test]
fn the_time_a_save_takes_doesnt_put_a_run_behind() {
    let (rt, waited) = drive(2, Pacing::RealTime { time_factor: 1.0 }, |control, clock| {
        let begun = Instant::now();
        let saved = control.save(
            Arc::new(codec()),
            Arc::new(|_, _: &[u8]| {
                std::thread::sleep(Duration::from_millis(20));
                Ok(())
            }),
            || {},
        );
        let saved = saved.wait().unwrap().unwrap();
        let took = begun.elapsed();
        assert!(took >= Duration::from_millis(40), "{took:?}");
        // The clock goes on from where it was.
        let ahead = clock.horizon().unwrap().saturating_duration_since(saved.now);
        assert!(ahead < MS * 15, "{ahead}");
        assert!(clock.time_factor() == Some(1.0) && !clock.is_paused());
        clock.set_as_fast_as_possible();
        took
    });
    assert_eq!(rt.now(), at(500));
    assert!(waited < Duration::from_secs(5));
}

#[test]
fn what_came_before_a_save_can_be_told_from_what_came_after_it() {
    for shards in [1, 3] {
        let mut rt = build(shards);
        let stream = Arc::new(Mutex::new(rt.subscribe_lossless()));
        let (control, clock) = (rt.control(), rt.clock());
        clock.set_time_factor(0.2);
        let run = std::thread::spawn(move || rt.run_until(at(500)));
        for _ in 0..5 {
            let (events, before) = (Arc::clone(&stream), Arc::new(Mutex::new(Vec::new())));
            let noted = Arc::clone(&before);
            let then = move || *noted.lock().unwrap() = events.lock().unwrap().drain();
            let nothing = |_, _: &[u8]| Ok(());
            let saved = control.save(Arc::new(codec()), Arc::new(nothing), then).wait();
            let now = saved.unwrap().unwrap().now;
            assert!(before.lock().unwrap().iter().all(|e| e.at < now), "{shards} shard(s)");
            std::thread::sleep(Duration::from_millis(5));
            let after = stream.lock().unwrap().drain();
            assert!(!after.is_empty() && after.iter().all(|e| e.at >= now));
        }
        clock.set_as_fast_as_possible();
        run.join().unwrap();
    }
}

#[test]
fn a_save_that_fails_leaves_the_run_as_it_was() {
    let (rt, _) = drive(3, Pacing::RealTime { time_factor: 0.2 }, |control, _| {
        let failing = |_, _: &[u8]| Err(SnapshotError("the disk is full".into()));
        let then = || panic!("it isn't saved");
        let saved = control.save(Arc::new(codec()), Arc::new(failing), then).wait().unwrap();
        assert!(saved.unwrap_err().to_string().contains("the disk is full"));
        save_during(control).expect("the next one goes well");
    });
    assert_eq!(values(&rt), reference().0);
}

#[test]
fn a_run_that_ends_first_isnt_saved() {
    let (rt, answer) = drive(2, Pacing::RealTime { time_factor: 1.0 }, |control, clock| {
        // Whichever comes first: it's saved, or cancelled, but there is an answer, and the run ends.
        clock.pause();
        std::thread::sleep(Duration::from_millis(20));
        clock.stop();
        save_during(control).err()
    });
    assert!(rt.now() < at(500));
    let _ = answer;
    // One that was never met is taken back.
    let control = rt.control();
    let saved = control.save(Arc::new(codec()), Arc::new(|_, _: &[u8]| Ok(())), || {});
    control.cancel_save();
    assert!(saved.wait().is_err());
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
    let snapshot = save_during(&control).expect("saved");
    assert_eq!(snapshot.at.now, at(100));
    // It hasn't gone any further by that.
    assert_eq!(save_during(&control).expect("saved again").at, snapshot.at);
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
