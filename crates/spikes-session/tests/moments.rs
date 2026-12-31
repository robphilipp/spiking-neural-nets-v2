//! A run's latest spikes one by one, and moments of a run saved after they happened.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use arrow::array::AsArray;
use arrow::datatypes::{Float32Type, UInt64Type};
use spikes_session::{
    BuildSettings, Engine, InputSpec, OverviewQuery, RunSettings, SavedMoment, Session, SessionNotice, Speed, State,
    Trigger, TriggerOf,
};
use tempo_runtime::{SimDuration, SimTime};

fn at(ms: u64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis(ms))
}

/// An empty directory for a test's recordings.
fn directory(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Starts `n` node agents in this process; returns their addresses.
fn agents(n: usize) -> Vec<String> {
    (0..n)
        .map(|_| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let parts = Path::new(env!("CARGO_TARGET_TMPDIR")).join("moment-parts");
            std::thread::spawn(move || spikes_session::cluster::serve_node(listener, parts));
            addr
        })
        .collect()
}

/// A network that learns, with noise as its input.
fn session(engine: &Engine, nodes: Vec<String>, shards: usize) -> Session {
    let boo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/networks/line-sensor-layers-wta.boo");
    let session = engine.create("line", std::fs::read_to_string(boo).unwrap()).unwrap();
    session.set_nodes(nodes).unwrap();
    let settings = BuildSettings {
        shards,
        ..BuildSettings::default()
    };
    let network = session.build(settings).unwrap();
    session
        .add_input(InputSpec::Poisson {
            targets: (0..network.neurons.len() as u32).collect(),
            rate_hz: 2_000.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    session
}

fn start(session: &Session, speed: Speed, ms: Option<u64>, record: Option<PathBuf>) {
    session
        .start(RunSettings {
            speed,
            duration: ms.map(SimDuration::from_millis),
            record,
        })
        .unwrap();
}

fn run(session: &Session, ms: u64, record: Option<PathBuf>) {
    start(session, Speed::AsFastAsPossible, Some(ms), record);
    assert!(session.wait_for_run(Duration::from_secs(30)));
    assert_eq!(session.failure(), None);
}

/// A recording's spikes from `from` until `until`, by time and then neuron: the time in ns, and which neuron (index).
fn recorded(session: &Session, dir: &Path, from: SimTime, until: SimTime) -> Vec<(u32, SimTime)> {
    let table = spikes_record::read_table(&dir.join("spikes.arrows")).unwrap();
    let column = |name: &str| table[name].as_primitive::<UInt64Type>().values().to_vec();
    let network = session.network();
    let mut spikes: Vec<_> = column("neuron")
        .into_iter()
        .map(|id| network.index(tempo_runtime::ActorId::from_raw(id)).unwrap())
        .zip(column("t_ns").into_iter().map(SimTime::from_nanos))
        .filter(|&(_, t)| t >= from && t < until)
        .collect();
    spikes.sort_unstable_by_key(|&(neuron, t)| (t, neuron));
    spikes
}

/// The weights in a recording's list of synapses, by receiving neuron and synapse.
fn weights(dir: &Path) -> Vec<(u64, u32, f32)> {
    let table = spikes_record::read_table(&dir.join("synapses.arrow")).unwrap();
    let post = table["post"].as_primitive::<UInt64Type>().values();
    let synapse = table["synapse"].as_primitive::<arrow::datatypes::UInt32Type>().values();
    let weight = table["weight"].as_primitive::<Float32Type>().values();
    let mut all: Vec<_> = (0..table.num_rows())
        .map(|i| (post[i], synapse[i], weight[i]))
        .collect();
    all.sort_by_key(|&(post, synapse, _)| (post, synapse));
    all
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// The latest spikes, and a moment made of them, are those of a recording of the run; and the moment is a recording that
/// begins and ends with it.
#[test]
fn a_moment_is_what_a_recording_of_the_run_has() {
    let engine = Engine::new();
    let dir = directory("moment-whole");
    let live = session(&engine, Vec::new(), 2);
    assert!(live.spikes(SimTime::ZERO, at(100), 9).unwrap().spikes.is_empty());
    run(&live, 1_500, Some(dir.join("run")));

    let expected = recorded(&live, &dir.join("run"), at(400), at(1_100));
    let list = live.spikes(at(400), at(1_100), 1_000_000).unwrap();
    assert!(expected.len() > 500, "{} spikes", expected.len());
    assert_eq!((list.from, list.until), (at(400), at(1_100)));
    assert_eq!(list.spikes, expected);
    let many = live.spikes(at(400), at(1_100), 500).unwrap();
    assert_eq!((many.count, many.spikes.len()), (expected.len() as u64, 0));
    let to_the_end = live.spikes(at(1_400), at(9_000), 1_000_000).unwrap();
    assert_eq!(to_the_end.until, at(1_500));

    let moment = live.save_moment(&dir.join("moments"), at(400), at(1_100)).unwrap();
    assert_eq!((moment.from, moment.until), (at(400), at(1_100)));
    assert_eq!(moment.recording.rows.spikes, expected.len() as u64);
    assert_eq!(
        recorded(&live, &moment.recording.dir, SimTime::ZERO, SimTime::MAX),
        expected
    );
    let name = names(&dir.join("moments")).pop().unwrap();
    assert!(name.contains("-line-at-0.4s-s"), "{name}");
    assert_eq!(moment.recording.dir, dir.join("moments").join(name));
    // The weights are those that it has learned until now.
    let network = live.network();
    let learned: usize = (0..network.neurons.len() as u32)
        .map(|n| live.query_neuron(n).unwrap().synapses.len())
        .sum();
    let (first, now) = (weights(&dir.join("run")), weights(&moment.recording.dir));
    assert_eq!((now.len(), first.len()), (learned, learned));
    assert_ne!(now, first);

    let replay = engine.open_recording(&moment.recording.dir).unwrap();
    assert_eq!(
        (replay.replay_start(), replay.replay_end()),
        (Some(at(400)), Some(at(1_100)))
    );
    replay.build(BuildSettings::default()).unwrap();
    assert_eq!(replay.sim_time(), at(400), "there's nothing to see before");
    let whole = OverviewQuery {
        from: SimTime::ZERO,
        to: None,
        bin: SimDuration::from_millis(10),
        rows: 50,
    };
    let seen = replay.overview(whole).unwrap();
    assert_eq!((seen.began, seen.from, seen.until), (at(400), at(400), at(1_100)));
    assert_eq!(seen.counts.iter().sum::<u32>() as usize, expected.len());
    assert_eq!(
        replay.spikes(SimTime::ZERO, at(5_000), 1_000_000).unwrap().spikes,
        expected
    );
    assert!(replay.save_moment(&dir, at(400), at(500)).is_err());

    // Nothing is left of one that couldn't be saved.
    assert!(live.save_moment(&dir.join("none"), at(2_000), at(3_000)).is_err());
    assert_eq!(names(&dir.join("none")), Vec::<String>::new());
}

/// A recording that begins later in a run is replayed from there on.
#[test]
fn a_recording_begins_where_its_run_did() {
    let engine = Engine::new();
    let dir = directory("moment-later");
    let live = session(&engine, Vec::new(), 1);
    run(&live, 300, None);
    run(&live, 200, Some(dir.clone()));
    let replay = engine.open_recording(&dir).unwrap();
    replay.build(BuildSettings::default()).unwrap();
    assert_eq!((replay.replay_start(), replay.sim_time()), (Some(at(300)), at(300)));
    replay.seek(at(400)).unwrap();
    replay.reset().unwrap();
    assert_eq!(replay.sim_time(), at(300));
}

/// Moments are saved from a run that goes on, on one node or several, and so are the same spikes.
#[test]
fn moments_are_saved_while_a_run_goes_on() {
    tempo_testkit::with_timeout(Duration::from_secs(60), "moments_are_saved_while_a_run_goes_on", || {
        let engine = Engine::new();
        let whole = directory("moment-running-whole");
        let alone = session(&engine, Vec::new(), 1);
        run(&alone, 500, Some(whole.clone()));
        let expected = recorded(&alone, &whole, at(100), at(300));
        assert!(!expected.is_empty());
        for (nodes, shards) in [(0, 1), (0, 3), (2, 2)] {
            let dir = directory(&format!("moment-running-{nodes}-{shards}"));
            let live = session(&engine, agents(nodes), shards);
            start(&live, Speed::Factor(1.0), None, None);
            let deadline = Instant::now() + Duration::from_secs(20);
            while live.sim_time() < at(320) {
                assert!(Instant::now() < deadline, "at {}", live.sim_time());
                std::thread::sleep(Duration::from_millis(5));
            }
            let running = live.save_moment(&dir, at(100), at(300)).unwrap();
            live.pause().unwrap();
            let paused = live.save_moment(&dir, at(100), at(300)).unwrap();
            assert_eq!(live.state(), State::Paused);
            live.stop().unwrap();
            let stopped = live.save_moment(&dir, at(100), at(300)).unwrap();
            for moment in [&running, &paused, &stopped] {
                assert_eq!((moment.from, moment.until), (at(100), at(300)));
                let spikes = recorded(&live, &moment.recording.dir, SimTime::ZERO, SimTime::MAX);
                assert_eq!(spikes, expected, "{nodes} nodes, {shards} shards");
                assert_eq!(moment.recording.synapses, stopped.recording.synapses);
            }
            assert_eq!(stopped.recording.synapses, weights(&whole).len() as u64);
            engine.close(live.id()).unwrap();
        }
    });
}

/// Two groups of neurons that do nothing but fire when they are told to.
fn groups(engine: &Engine, nodes: Vec<String>, bursts: &[(u64, u32)]) -> Session {
    let group = |name: &str, y: u32| {
        format!(
            "(name={name}, count=10, line=(from=[0, {y}, 0], to=[90, {y}, 0]), \
             threshold=10 mV, refractory_period=2 ms, membrane_noise=0 mV)"
        )
    };
    let boo = format!("(populations=[{}, {}])", group("a", 0), group("b", 50));
    let session = engine.create("groups", boo).unwrap();
    session.set_nodes(nodes).unwrap();
    session.build(BuildSettings::default()).unwrap();
    for &(ms, first) in bursts {
        // (Ten spikes in 100 ms are 100 Hz.)
        let input = InputSpec::Pulses {
            targets: (first..first + 10).collect(),
            times: (0..10).map(|i| SimDuration::from_millis(ms + 10 * i)).collect(),
            mv: 20.0,
        };
        session.add_input(input).unwrap();
    }
    session
}

/// What was told of moments, up to the end of the run.
fn told(notices: &std::sync::mpsc::Receiver<SessionNotice>) -> (Vec<(SimTime, SimTime)>, Vec<SavedMoment>) {
    let (mut due, mut saved) = (Vec::new(), Vec::new());
    loop {
        match notices.recv_timeout(Duration::from_secs(10)).unwrap() {
            SessionNotice::MomentDue { at, until } => due.push((at, until)),
            SessionNotice::MomentSaved { at, moment, last } => {
                assert!(!last);
                assert_eq!(at, due[saved.len()].0);
                saved.push(moment);
            }
            SessionNotice::RunEnded { .. } => return (due, saved),
            SessionNotice::RecordingFailed(why) | SessionNotice::Failed { why, .. } => panic!("{why}"),
            SessionNotice::MomentFailed { at, why } => panic!("at {at}: {why}"),
            _ => {}
        }
    }
}

/// A run saves a moment by itself whenever neurons begin to fire fast, and has done so when it's over.
#[test]
fn bursts_are_saved_by_themselves() {
    let bursts = [(1_000, 0), (1_400, 0), (3_000, 10), (6_000, 0), (6_000, 10), (9_800, 0)];
    let saved = move |engine: &Engine, nodes: usize, of: TriggerOf, above_hz: f64| {
        let dir = directory(&format!("moment-bursts-{nodes}-{of:?}"));
        let session = groups(engine, agents(nodes), &bursts);
        let trigger = Trigger {
            above_hz,
            of,
            before: SimDuration::from_millis(300),
            after: SimDuration::from_millis(500),
            into: dir.clone(),
        };
        session.set_trigger(Some(trigger.clone())).unwrap();
        assert_eq!(session.trigger(), Some(trigger));
        let notices = session.notices();
        run(&session, 10_000, None);
        let (due, saved) = told(&notices);
        assert_eq!(names(&dir).len(), saved.len());
        assert_eq!(due.len(), saved.len());
        for ((at, until), moment) in due.into_iter().zip(&saved) {
            assert_eq!(
                (moment.from, moment.until),
                (at_before(at, 300), until.min(self::at(10_000)))
            );
        }
        // Nothing more of a run without a trigger.
        session.set_trigger(None).unwrap();
        run(&session, 100, None);
        assert_eq!(told(&notices).1.len(), 0);
        engine.close(session.id()).unwrap();
        saved
            .iter()
            .map(|m| (m.from.since_start().as_nanos() / 1_000_000, m.recording.rows.spikes))
            .collect::<Vec<_>>()
    };
    tempo_testkit::with_timeout(Duration::from_secs(60), "bursts_are_saved_by_themselves", move || {
        let engine = Engine::new();
        let a = TriggerOf::Population("a".into());
        // (The one at 1.4 s follows the first too soon, and is in its moment.)
        let of_a = vec![(700, 200), (5_700, 200), (9_500, 100)];
        assert_eq!(saved(&engine, 0, a.clone(), 60.0), of_a);
        assert_eq!(saved(&engine, 2, a, 60.0), of_a);
        let any = vec![(700, 200), (2_700, 100), (5_700, 200), (9_500, 100)];
        assert_eq!(saved(&engine, 0, TriggerOf::AnyPopulation, 60.0), any);
        // Only once do more than half of all neurons fire so fast.
        assert_eq!(saved(&engine, 0, TriggerOf::Network, 60.0), [(5_700, 200)]);
    });
}

fn at_before(at: SimTime, ms: u64) -> SimTime {
    SimTime::from_nanos(at.as_nanos() - ms * 1_000_000)
}

#[test]
fn a_trigger_can_come_and_go_during_a_run() {
    tempo_testkit::with_timeout(Duration::from_secs(60), "a_trigger_can_come_and_go", || {
        let engine = Engine::new();
        let dir = directory("moment-comes");
        let session = groups(&engine, Vec::new(), &[(100, 0), (1_500, 0), (3_300, 0)]);
        let trigger = |hz: f64, of: TriggerOf| {
            Some(Trigger {
                above_hz: hz,
                of,
                before: SimDuration::from_millis(100),
                after: SimDuration::from_millis(800),
                into: dir.clone(),
            })
        };
        assert!(session.set_trigger(trigger(0.0, TriggerOf::Network)).is_err());
        assert!(session.set_trigger(trigger(f64::NAN, TriggerOf::Network)).is_err());
        assert!(
            session
                .set_trigger(trigger(1.0, TriggerOf::Population("c".into())))
                .is_err()
        );
        let notices = session.notices();
        start(&session, Speed::Factor(2.0), Some(4_000), None);
        while session.sim_time() < at(600) {
            std::thread::sleep(Duration::from_millis(5));
        }
        session.set_trigger(trigger(30.0, TriggerOf::Network)).unwrap();
        // It's saved as soon as the run has got to its end.
        loop {
            match notices.recv_timeout(Duration::from_secs(10)).unwrap() {
                SessionNotice::MomentDue { at: when, until } => {
                    assert_eq!((when, until), (at(1_500), at(2_300)));
                    // (That is one that is still saved.)
                    session.set_trigger(None).unwrap();
                }
                SessionNotice::MomentSaved { moment, .. } => {
                    assert_eq!((moment.from, moment.until), (at(1_400), at(2_300)));
                    break;
                }
                SessionNotice::StateChanged(_) => {}
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(session.state(), State::Running);
        assert!(session.wait_for_run(Duration::from_secs(10)));
        assert_eq!(told(&notices), (vec![], vec![]));
        assert_eq!(names(&dir).len(), 1);
    });
}

/// A replay knows the network's body, with the same muscles.
#[test]
fn a_replay_has_the_body() {
    let engine = Engine::new();
    let dir = directory("body-replayed");
    let live = engine
        .create(
            "body",
            "(body=(), neuron_types=[(name=up, muscle=(side=back)), (name=down, muscle=(side=belly))],
              populations=[(name=a, type=up, count=20, line=(from=[0, 0, 0], to=[90, 0, 0])),
                  (name=x, count=5, touch=(ahead=30 µm), line=(from=[0, 0, 0], to=[90, 0, 0])),
                  (name=b, type=down, count=20, line=(from=[0, 0, 0], to=[90, 0, 0]))])"
                .to_string(),
        )
        .unwrap();
    live.build(BuildSettings {
        shards: 3,
        ..BuildSettings::default()
    })
    .unwrap();
    run(&live, 20, Some(dir.join("run")));
    let replay = engine.open_recording(&dir.join("run")).unwrap();
    replay.build(BuildSettings::default()).unwrap();
    let muscles = |s: &Session| -> Vec<Vec<String>> {
        let network = s.network();
        let body = network.body.as_ref().expect("a body");
        let name = |i| network.neurons.get(i).unwrap().name.to_string();
        (body.muscles.iter())
            .map(|m| {
                let mut names: Vec<String> = m.neurons.iter().map(name).collect();
                names.sort();
                names
            })
            .collect()
    };
    assert_eq!(muscles(&live)[1].len(), 20);
    assert_eq!(muscles(&replay), muscles(&live));
    let feels = |s: &Session| -> Vec<String> {
        let network = s.network();
        let touch = &network.body.as_ref().unwrap().touch;
        assert_eq!((touch.len(), touch[0].ahead_um), (1, 30.0));
        let mut names: Vec<_> = (touch[0].neurons.iter())
            .map(|i| network.neurons.get(i).unwrap().name.to_string())
            .collect();
        names.sort();
        names
    };
    assert_eq!(feels(&live).len(), 5);
    assert_eq!(feels(&replay), feels(&live));
}
