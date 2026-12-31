//! A session over several nodes behaves exactly like one in a single process.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use arrow::array::AsArray;
use spikes_api::frame::decode;
use spikes_record::EventTable;
use spikes_session::cluster::NodeSplit;
use spikes_session::{
    BuildSettings, Engine, InputSource, InputSpec, OverviewQuery, RunSettings, Selection, Session, SessionNotice,
    Speed, State, ViewSettings, Viewer,
};
use tempo_runtime::{SimDuration, SimTime};

fn data(dir: &str, name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data")
            .join(dir)
            .join(name),
    )
    .unwrap()
}

/// Where node agents put their parts of recordings.
fn parts() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("parts")
}

/// Starts `n` node agents in this process; returns their addresses.
fn agents(n: usize) -> Vec<String> {
    (0..n)
        .map(|_| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            std::thread::spawn(move || spikes_session::cluster::serve_node(listener, parts()));
            addr
        })
        .collect()
}

#[derive(Debug, Default, PartialEq)]
struct Seen {
    spikes: Vec<(u64, u32)>,
    membrane: Vec<(u64, u32, u32)>,
    weights: BTreeMap<(u32, u32), u32>,
}

/// Reads a viewer's frames as they come (a viewer keeps only a few waiting), until `done` and quiet.
fn collect(viewer: &Viewer, done: &std::sync::atomic::AtomicBool) -> Seen {
    let mut seen = Seen::default();
    loop {
        let Some(bytes) = viewer.recv_timeout(Duration::from_millis(200)) else {
            if done.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            continue;
        };
        let f = decode(&bytes).unwrap();
        seen.spikes.extend(f.spikes.iter().map(|&(n, o)| (f.time_ns(o), n)));
        seen.membrane
            .extend(f.membrane.iter().map(|&(n, o, mv)| (f.time_ns(o), n, mv.to_bits())));
        for &(post, synapse, w) in &f.weights {
            seen.weights.insert((post, synapse), w.to_bits());
        }
    }
    seen.spikes.sort_unstable();
    seen.membrane.sort_unstable();
    seen
}

/// Leaves out weights that are as they were at first: whether a viewer hears of one that has changed and come back, or
/// of a new connection's, depends on when the weights were looked at.
fn only_changed(seen: &mut Seen, network: &spikes_session::NetworkInfo) {
    let first: BTreeMap<_, _> = network
        .synapses
        .iter()
        .map(|s| ((s.post, s.synapse), s.weight.to_bits()))
        .collect();
    seen.weights.retain(|key, weight| first.get(key) != Some(weight));
}

fn run(session: &Session, ms: u64, record: Option<PathBuf>) -> Option<spikes_record::Summary> {
    let notices = session.notices();
    session
        .start(RunSettings {
            speed: Speed::AsFastAsPossible,
            duration: Some(SimDuration::from_millis(ms)),
            record,
        })
        .unwrap();
    let ended = session.wait_for_run(Duration::from_secs(30));
    assert!(
        ended,
        "the run should end: {:?} at {} {:?}",
        session.state(),
        session.sim_time(),
        session.cluster_status()
    );
    assert_eq!(session.failure(), None);
    notices.try_iter().find_map(|n| match n {
        SessionNotice::RunEnded { recording, .. } => recording,
        _ => None,
    })
}

/// The line-sensor network, or (for steps) one like it with nothing that can't be computed in steps.
fn line_sensor_text(for_steps: bool) -> String {
    let mut text = data("networks", "line-sensor-layers-wta.boo");
    if for_steps {
        for (with, without) in [
            ("membrane_noise=0.1 mV", "membrane_noise=0 mV"),
            ("membrane_noise=1 mV", "membrane_noise=0 mV"),
            ("refractory_period=0.1 ms", "refractory_period=3 ms"),
            ("decay=(time=2 h), ", ""),
        ] {
            text = text.replace(with, without);
        }
    }
    text
}

/// Builds the line-sensor network (on `nodes`, if any, divided as `split` says), drives its inputs, observes some neurons, and runs it twice
/// (the second time recorded); returns what a viewer saw, a neuron's final state, and the recording's row counts.
fn line_sensor(
    engine: &Engine,
    nodes: Vec<String>,
    split: NodeSplit,
    time_step: Option<SimDuration>,
    record: PathBuf,
) -> (Seen, String, String, String) {
    let text = line_sensor_text(time_step.is_some());
    let session = engine.create("line", text).unwrap();
    session.set_nodes(nodes).unwrap();
    session.set_split(split).unwrap();
    let network = session
        .build(BuildSettings {
            shards: 2,
            time_step,
            ..BuildSettings::default()
        })
        .unwrap();
    assert_eq!((network.time_step, &network.not_in_steps), (time_step, &None));
    assert_eq!(network.neurons.len(), 69);
    assert_eq!(network.synapses.len(), 871, "every node's synapses are listed");
    let inputs: Vec<u32> = (0..network.neurons.len() as u32)
        .filter(|&i| network.neurons.get(i).unwrap().name.starts_with("input-"))
        .collect();
    let last = network.neurons.len() as u32 - 1;
    let viewer = session.attach(ViewSettings {
        membrane: vec![0, last],
        weights: Selection::All,
        // (In steps, there are many potentials: with less, spikes would only be counted.)
        budget_bytes_per_s: 1 << 30,
        ..ViewSettings::default()
    });
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let collector = {
        let done = std::sync::Arc::clone(&done);
        std::thread::spawn(move || collect(&viewer, &done))
    };
    session
        .add_input(InputSpec::Poisson {
            targets: inputs.clone().into(),
            rate_hz: 2_000.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    session.stimulate(&inputs[..3], 20.0).unwrap();
    run(&session, 300, None);
    // A connection added (and one pruned) between runs, across whatever nodes the neurons are on.
    session.connect(inputs[0], last, 2.0, None, None).unwrap();
    session.connect(inputs[1], last, 3.0, None, None).unwrap();
    session.connect(last, inputs[2], 1.0, Some(true), None).unwrap();
    session.prune(inputs[0], last).unwrap();
    let summary = run(&session, 300, Some(record)).expect("recorded");
    let state = format!("{:?}", session.query_neuron(last).unwrap());
    let synapses = format!("{:?}", session.network().synapses);
    done.store(true, std::sync::atomic::Ordering::Release);
    let mut seen = collector.join().unwrap();
    only_changed(&mut seen, &session.network());
    engine.close(session.id()).unwrap();
    (
        seen,
        state,
        format!("{:?} {}", summary.rows, summary.synapses),
        synapses,
    )
}

/// A recorded table's rows as text, sorted.
fn table_rows(file: &Path) -> Vec<String> {
    let table = spikes_record::read_table(file).unwrap();
    let mut rows: Vec<String> = (0..table.num_rows())
        .map(|i| {
            let row = table.slice(i, 1);
            row.columns().iter().map(|c| format!("{c:?}")).collect()
        })
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn a_cluster_session_sees_exactly_what_one_process_sees() {
    sees_what_one_process_sees("a_cluster_session_sees_exactly_what_one_process_sees", None);
}

#[test]
fn a_cluster_session_in_steps_sees_exactly_what_one_process_sees() {
    let step = Some(SimDuration::from_micros(100));
    sees_what_one_process_sees("a_cluster_session_in_steps_sees_exactly_what_one_process_sees", step);
}

fn sees_what_one_process_sees(test: &'static str, time_step: Option<SimDuration>) {
    tempo_testkit::with_timeout(std::time::Duration::from_secs(120), test, move || {
        let engine = Engine::new();
        let tmp = &Path::new(env!("CARGO_TARGET_TMPDIR")).join(if time_step.is_some() { "steps" } else { "exact" });
        let alone_there = tmp.join("cluster-alone");
        let (alone, alone_state, alone_rows, alone_synapses) =
            line_sensor(&engine, Vec::new(), NodeSplit::default(), time_step, alone_there);
        assert!(
            alone.spikes.len() > 200 && !alone.membrane.is_empty() && alone.weights.len() > 100,
            "{} spikes",
            alone.spikes.len()
        );
        // Equal shares, and uneven ones with other numbers of shards, down to a node with almost everything.
        let splits = [
            NodeSplit::default(),
            NodeSplit {
                shards: vec![1, 3],
                shares: vec![70.0, 10.0, 20.0],
            },
            NodeSplit {
                shards: vec![5, 1],
                shares: vec![1.0, 30.0, 0.5],
            },
        ];
        for (k, split) in splits.into_iter().enumerate() {
            let there = tmp.join(format!("cluster-3-{k}"));
            let (cluster, cluster_state, cluster_rows, cluster_synapses) =
                line_sensor(&engine, agents(2), split, time_step, there);
            assert_eq!(cluster.spikes.len(), alone.spikes.len());
            assert_eq!(cluster.spikes, alone.spikes, "the same spikes at the same times");
            assert_eq!(cluster.membrane, alone.membrane, "the same membrane traces");
            assert_eq!(cluster.weights, alone.weights, "the same weights");
            assert_eq!(cluster_state, alone_state, "a neuron on another node answers queries");
            // (How many system notices there are depends on which neurons share a shard: a new connection between
            // two shards can shorten the delay between them, which is one.)
            let recorded = |rows: &str| rows.split_once(", system: ").unwrap().0.to_string();
            assert_eq!(
                recorded(&cluster_rows),
                recorded(&alone_rows),
                "the recording has everything"
            );
            if k == 0 {
                assert_eq!(cluster_rows, alone_rows);
            }
            for table in EventTable::ALL {
                let rows = |dir: &str| table_rows(&tmp.join(dir).join(table.file()));
                assert_eq!(rows(&format!("cluster-3-{k}")), rows("cluster-alone"), "{table:?}");
            }
            assert_eq!(
                cluster_synapses, alone_synapses,
                "the same synapses after connecting and pruning"
            );
        }
    })
}

/// How many partitions and shards each node of the session's cluster runs.
fn division(session: &Session) -> (Vec<u32>, Vec<usize>) {
    let nodes = session.deployment().unwrap().nodes;
    let shards = nodes.iter().map(|n| n.shard_neurons.len()).collect();
    (session.cluster_status().unwrap().partitions, shards)
}

#[test]
fn a_faster_node_gets_a_larger_share() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_faster_node_gets_a_larger_share",
        || {
            let engine = Engine::new();
            let session = engine.create("shares", PINNED.replace(", node=edge", "")).unwrap();
            let build = |shards: usize| {
                session.build(BuildSettings {
                    shards,
                    ..BuildSettings::default()
                })
            };
            // By default every node gets the same.
            session.set_nodes(agents(1)).unwrap();
            build(3).unwrap();
            assert_eq!(division(&session), (vec![32, 32], vec![3, 3]));
            session
                .set_split(NodeSplit {
                    shards: vec![2],
                    shares: vec![75.0, 25.0],
                })
                .unwrap();
            build(3).unwrap();
            assert_eq!(division(&session), (vec![48, 16], vec![3, 2]));
            assert_eq!(session.cluster_status().unwrap().pinned, [0.0, 0.0]);
            // Synapses are most of the work: about a quarter of them are on the helper.
            let synapses: Vec<u64> = session.deployment().unwrap().nodes.iter().map(|n| n.synapses).collect();
            let helper = synapses[1] as f64 / synapses.iter().sum::<u64>() as f64;
            assert!((0.2..0.3).contains(&helper), "{synapses:?}");

            // Splits that don't fit are refused, and say why; the session can be built again afterwards.
            for (shards, shares, why) in [
                (vec![4], vec![97.0, 3.0], "gets 2 of the network's 64 partitions"),
                (vec![1], vec![99.9, 0.1], "gets 0 of the network's 64 partitions"),
                (vec![1], vec![1.0, 0.0], "above 0"),
                (vec![1], vec![1.0, f64::NAN], "above 0"),
                (vec![1], vec![1.0], "1 shares for 2 nodes"),
                (vec![1, 1], vec![], "2 shard counts for 1 node agents"),
                (vec![0], vec![], "at least one shard"),
                (vec![65], vec![], "at most 64 shards"),
                (vec![40], vec![], "gets 32 of the network's 64 partitions"),
            ] {
                session.set_split(NodeSplit { shards, shares }).unwrap();
                let err = build(3).unwrap_err().to_string();
                assert!(err.contains(why), "{err}");
            }
            // Other nodes start from equal shares again.
            session.set_nodes(agents(2)).unwrap();
            build(1).unwrap();
            assert_eq!(division(&session), (vec![22, 21, 21], vec![1, 1, 1]));
            engine.close(session.id()).unwrap();

            // Pinned neurons stay where they're pinned; the rest follow the shares.
            let pinned = engine.create("pinned", PINNED).unwrap();
            pinned.set_nodes(vec![format!("edge={}", agents(1)[0])]).unwrap();
            pinned
                .set_split(NodeSplit {
                    shards: Vec::new(),
                    shares: vec![3.0, 1.0],
                })
                .unwrap();
            pinned.build(BuildSettings::default()).unwrap();
            let d = pinned.deployment().unwrap();
            let on = |name: &str| d.groups.iter().find(|g| g.name == name).unwrap().per_node.clone();
            assert_eq!(on("sensors"), [0, 20]);
            let cortex = on("cortex");
            assert!((35..65).contains(&cortex[1]), "{cortex:?}");
            let work = pinned.cluster_status().unwrap().pinned;
            assert!(work[0] == 0.0 && work[1] > 0.0 && work[1] < 0.02, "{work:?}");
            engine.close(pinned.id()).unwrap();
        },
    )
}

/// A split or nodes that are refused leave the network built before as it was: it can be saved, run and reset.
#[test]
fn a_refused_build_leaves_the_network_there_was() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_refused_build_leaves_the_network_there_was",
        || {
            let engine = Engine::new();
            let session = engine.create("refused", SAVED_NET).unwrap();
            let settings = BuildSettings {
                shards: 2,
                ..BuildSettings::default()
            };
            let nodes = agents(1);
            session.set_nodes(nodes.clone()).unwrap();
            let split = NodeSplit {
                shards: vec![1],
                shares: vec![3.0, 1.0],
            };
            session.set_split(split).unwrap();
            session.build(settings).unwrap();
            session
                .add_input(InputSpec::Poisson {
                    targets: (0..120).collect(),
                    rate_hz: 3_000.0,
                    mv: 12.0,
                    duration: None,
                })
                .unwrap();
            run(&session, 100, None);
            let (before, saved) = (neuron_states(&session), session.save().unwrap());
            run(&session, 100, None);
            let later = neuron_states(&session);
            assert_ne!(before, later);
            session.reset().unwrap();
            run(&session, 100, None);

            let refuse = |nodes: Vec<String>, shares: Vec<f64>| {
                session.set_nodes(nodes).unwrap();
                let shards = Vec::new();
                session.set_split(NodeSplit { shards, shares }).unwrap();
                session.build(settings).unwrap_err().to_string()
            };
            let err = refuse(nodes.clone(), vec![99.5, 0.5]);
            assert!(err.contains("gets 0 of the network's 64 partitions"), "{err}");
            let err = refuse(vec!["a=h:1".into(), "a=h:2".into()], Vec::new());
            assert!(err.contains("named twice"), "{err}");
            assert_eq!(session.state(), spikes_session::State::Ready);
            assert_eq!(neuron_states(&session), before);
            for saved in [saved, session.save().unwrap()] {
                let again = engine.create("again", SAVED_NET).unwrap();
                again.load_saved(&saved, 1).unwrap();
                assert_eq!(neuron_states(&again), before);
                run(&again, 100, None);
                assert_eq!(neuron_states(&again), later);
                engine.close(again.id()).unwrap();
            }
            run(&session, 100, None);
            assert_eq!(neuron_states(&session), later);
            // A reset goes by the last build, not by what was refused.
            session.reset().unwrap();
            assert_eq!(division(&session), (vec![48, 16], vec![2, 1]));
            run(&session, 100, None);
            assert_eq!(neuron_states(&session), before);

            // An agent that can't be reached is found out only once the old cluster has made way: there's no network
            // then, and the session says so.
            let notices = session.notices();
            let gone = TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .to_string();
            let err = refuse(vec![gone.clone()], Vec::new());
            assert!(err.contains(&gone), "{err}");
            assert_eq!(session.state(), spikes_session::State::Loaded);
            assert!(
                notices
                    .try_iter()
                    .any(|n| matches!(n, SessionNotice::StateChanged(spikes_session::State::Loaded)))
            );
            assert!(session.save().is_err() && session.query_neuron(0).is_err());
            session.set_nodes(nodes).unwrap();
            session.build(settings).unwrap();
            assert_eq!(division(&session), (vec![32, 32], vec![2, 2]));
            engine.close(session.id()).unwrap();
        },
    )
}

/// The reward network: dopamine released from the coordinator reaches synapses on every node.
fn reward(engine: &Engine, nodes: Vec<String>, node_delay: SimDuration) -> Vec<String> {
    let session = engine.create("reward", data("examples", "reward.boo")).unwrap();
    session.set_nodes(nodes).unwrap();
    session.set_node_delay(node_delay).unwrap();
    let network = session.build(BuildSettings::default()).unwrap();
    session
        .add_input(InputSpec::Poisson {
            targets: vec![0, 1].into(),
            rate_hz: 60.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    run(&session, 500, None);
    session.release_modulator(0, 1.0).unwrap();
    run(&session, 500, None);
    let states = (0..network.neurons.len() as u32)
        .map(|i| format!("{:?}", session.query_neuron(i).unwrap()))
        .collect();
    engine.close(session.id()).unwrap();
    states
}

#[test]
fn dopamine_reaches_every_node() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "dopamine_reaches_every_node",
        || {
            let engine = Engine::new();
            let alone = reward(&engine, Vec::new(), SimDuration::ZERO);
            let cluster = reward(&engine, agents(2), SimDuration::ZERO);
            assert_eq!(cluster, alone);
            // Later on other nodes, but it gets there (every synapse of this network is on one).
            let later = reward(&engine, agents(2), SimDuration::from_millis(5));
            assert_ne!(later, alone);
            assert_eq!(later, reward(&engine, agents(2), SimDuration::from_millis(5)));
        },
    )
}

/// A 300 ms run of the line-sensor network on two nodes at least `node_delay` apart, saved and continued for another
/// 100 ms: what every neuron did, and how often the nodes checked in during the first run.
fn with_node_delay(engine: &Engine, node_delay: SimDuration) -> (Vec<String>, u64) {
    let session = engine
        .create("line", data("networks", "line-sensor-layers-wta.boo"))
        .unwrap();
    session.set_nodes(agents(1)).unwrap();
    session.set_node_delay(node_delay).unwrap();
    let network = session
        .build(BuildSettings {
            shards: 2,
            ..BuildSettings::default()
        })
        .unwrap();
    let inputs = (0..network.neurons.len() as u32)
        .filter(|&i| network.neurons.get(i).unwrap().name.starts_with("input-"))
        .collect();
    session
        .add_input(InputSpec::Poisson {
            targets: inputs,
            rate_hz: 2_000.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    run(&session, 300, None);
    let status = session.cluster_status().unwrap();
    assert_eq!(status.node_delay, node_delay);
    assert_eq!(status.links.iter().map(|(_, _, a)| a.late).sum::<u64>(), 0);
    let saved = session.save().unwrap();
    let states = |s: &Session| -> Vec<String> {
        (0..network.neurons.len() as u32)
            .map(|i| format!("{:?}", s.query_neuron(i).unwrap()))
            .collect()
    };
    run(&session, 100, None);
    let after = states(&session);
    engine.close(session.id()).unwrap();
    let continued = engine
        .open_saved(
            "saved",
            std::io::Cursor::new(&saved),
            2,
            agents(1),
            NodeSplit::default(),
            node_delay,
        )
        .unwrap();
    run(&continued, 100, None);
    assert_eq!(states(&continued), after, "a saved run continues with the same delays");
    engine.close(continued.id()).unwrap();
    (after, status.link.rounds)
}

#[test]
fn a_longer_delay_between_nodes_needs_fewer_check_ins_and_repeats_exactly() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_longer_delay_between_nodes_needs_fewer_check_ins_and_repeats_exactly",
        || {
            let engine = Engine::new();
            let (exact, often) = with_node_delay(&engine, SimDuration::ZERO);
            let (longer, seldom) = with_node_delay(&engine, SimDuration::from_millis(5));
            assert!(often > 200, "{often} check-ins");
            assert!(seldom <= 62, "{seldom} check-ins in 300 ms, 5 ms between nodes");
            assert_ne!(longer, exact, "spikes between the nodes take longer");
            let again = with_node_delay(&engine, SimDuration::from_millis(5));
            assert_eq!(again, (longer, seldom));
        },
    )
}

#[test]
fn best_effort_runs_follow_the_coordinators_clock_and_count_late_spikes() {
    best_effort(
        "best_effort_runs_follow_the_coordinators_clock_and_count_late_spikes",
        None,
    );
}

#[test]
fn best_effort_runs_in_steps_do_too() {
    let step = Some(SimDuration::from_micros(100));
    best_effort("best_effort_runs_in_steps_do_too", step);
}

fn best_effort(test: &'static str, time_step: Option<SimDuration>) {
    tempo_testkit::with_timeout(std::time::Duration::from_secs(120), test, move || {
        let engine = Engine::new();
        let session = engine.create("line", line_sensor_text(time_step.is_some())).unwrap();
        session.set_nodes(agents(2)).unwrap();
        let settings = BuildSettings {
            time_step,
            ..BuildSettings::default()
        };
        let network = session.build(settings).unwrap();
        assert_eq!(network.time_step, time_step);
        let inputs: Vec<u32> = (0..network.neurons.len() as u32)
            .filter(|&i| network.neurons.get(i).unwrap().name.starts_with("input-"))
            .collect();
        session
            .add_input(InputSpec::Poisson {
                targets: inputs.into(),
                rate_hz: 2_000.0,
                mv: 6.0,
                duration: None,
            })
            .unwrap();
        session.set_lockstep(false);
        session
            .start(RunSettings {
                speed: Speed::Factor(1.0),
                duration: None,
                record: None,
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(400));
        // Pause, step and resume reach every node.
        session.pause().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let paused = session.sim_time();
        session.step(SimDuration::from_millis(20)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        session.resume().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        session.stop().unwrap();
        assert_eq!(session.failure(), None);
        assert!(
            session.sim_time() > paused + SimDuration::from_millis(100),
            "it resumed"
        );
        let status = session.cluster_status().unwrap();
        assert!(!status.lockstep);
        let crossing: u64 = status.links.iter().map(|(_, _, a)| a.events).sum();
        assert!(crossing > 100, "spikes crossed between nodes: {:?}", status.links);
        assert!(
            status
                .links
                .iter()
                .any(|(from, to, _)| *from != 0 && *to == 0 || *to != 0),
            "every link reported"
        );

        // An exact run afterwards still works (as fast as possible is always in lockstep).
        run(&session, 200, None);
        assert!(session.cluster_status().unwrap().lockstep);
        engine.close(session.id()).unwrap();
    })
}

/// Runs the line-sensor network on two nodes in best effort at a speed far beyond any machine for half a second of wall
/// time, with or without auto slowdown; returns how far behind the clock the nodes got at most in the second half, and
/// how far the run got.
fn at_an_impossible_speed(session: &Session, slowdown: bool) -> (Duration, SimDuration) {
    session.set_auto_slowdown(slowdown);
    let from = session.sim_time();
    session
        .start(RunSettings {
            speed: Speed::Factor(5_000.0),
            duration: None,
            record: None,
        })
        .unwrap();
    let mut most = Duration::ZERO;
    for k in 0..50 {
        std::thread::sleep(Duration::from_millis(12));
        let behind = session.cluster_status().unwrap().behind;
        assert_eq!(behind.len(), 2);
        if k >= 25 {
            let behind: Vec<Duration> = behind.into_iter().map(|b| b.expect("running")).collect();
            most = most.max(behind.into_iter().max().unwrap());
        }
    }
    if slowdown {
        // Pausing, and changing the speed, work as ever.
        session.pause().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let paused = session.sim_time();
        session.set_speed(Speed::Factor(1.0)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(session.sim_time(), paused);
        session.resume().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let since = session.sim_time() - paused;
        assert!(
            since > SimDuration::from_millis(100) && since < SimDuration::from_millis(400),
            "at real time for 200 ms: {since:?}"
        );
    }
    session.stop().unwrap();
    assert_eq!(session.failure(), None);
    let status = session.cluster_status().unwrap();
    assert_eq!(status.behind, [None, None], "not running");
    (most, session.sim_time() - from)
}

#[test]
fn with_auto_slowdown_best_effort_nodes_stay_together_at_a_speed_they_cant_keep() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "with_auto_slowdown_best_effort_nodes_stay_together_at_a_speed_they_cant_keep",
        || {
            let engine = Engine::new();
            let session = engine
                .create("line", data("networks", "line-sensor-layers-wta.boo"))
                .unwrap();
            session.set_nodes(agents(1)).unwrap();
            let network = session.build(BuildSettings::default()).unwrap();
            let inputs: Vec<u32> = (0..network.neurons.len() as u32)
                .filter(|&i| network.neurons.get(i).unwrap().name.starts_with("input-"))
                .collect();
            session
                .add_input(InputSpec::Poisson {
                    targets: inputs.into(),
                    rate_hz: 2_000.0,
                    mv: 6.0,
                    duration: None,
                })
                .unwrap();
            session.set_lockstep(false);
            let (without, _) = at_an_impossible_speed(&session, false);
            assert!(without > Duration::from_millis(300), "they fall behind: {without:?}");
            let (with, got) = at_an_impossible_speed(&session, true);
            assert!(
                with < without / 3,
                "they stay close to the clock: {with:?}, not {without:?}"
            );
            assert!(got > SimDuration::from_millis(500), "and get on: {got:?}");

            // In lockstep, the nodes don't follow the clock on their own.
            session.set_lockstep(true);
            session
                .start(RunSettings {
                    speed: Speed::Factor(1.0),
                    duration: None,
                    record: None,
                })
                .unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(session.cluster_status().unwrap().behind, [None, None]);
            let from = session.sim_time();
            std::thread::sleep(Duration::from_millis(200));
            let since = session.sim_time() - from;
            assert!(
                since > SimDuration::from_millis(100),
                "at the set speed again: {since:?}"
            );
            session.stop().unwrap();
            engine.close(session.id()).unwrap();
        },
    )
}

#[test]
fn a_network_generated_in_code_builds_on_nodes() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_network_generated_in_code_builds_on_nodes",
        || {
            // Its "source" is a placeholder: the nodes get the description itself.
            let engine = Engine::new();
            let mut description = spikes_dna::parse(&data("networks", "stdp-test.boo")).unwrap();
            description.neurons = description
                .neurons
                .iter()
                .map(|n| spikes_dna::NeuronDescription {
                    id: format!("gen-{}", n.id()),
                    ..n.to_description()
                })
                .collect();
            // (Connections refer to neurons by index: renaming them changes nothing there.)
            let session = engine.create_described("generated", "// generated in code", description);
            session.set_nodes(agents(2)).unwrap();
            let network = session.build(BuildSettings::default()).unwrap();
            assert_eq!(network.neurons.get(0).unwrap().name, "gen-input-1");
            session.stimulate(&[0, 1], 20.0).unwrap();
            run(&session, 100, None);
            assert!(session.query_neuron(2).unwrap().last_event > tempo_runtime::SimTime::ZERO);
            engine.close(session.id()).unwrap();
        },
    )
}

const SAVED_NET: &str = "(
synapse_types=[
    (name=stdp_hard, decay=(time=1500 ms), release=(), learning=stdp_hard),
    (name=fixed, decay=(time=1500 ms), release=()),
],
populations=[
    (name=exc, conduction_speed=1 m/s, count=120, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=inh, inhibitory=true, count=30, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
],
connections=[
    (from=exc, to=exc, pattern=fan_in, count=15, type=stdp_hard, weight=uniform(0.5, 1.5)),
    (from=inh, to=exc, pattern=random, probability=0.2, type=fixed, weight=1),
    (from=exc, to=inh, pattern=fan_in, count=8, type=fixed, weight=1),
],
learning_rules=[
    (name=stdp_hard, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms),
],
)";

/// Builds a saved-run test network on `nodes` (none: this process), runs it with input and a connection made
/// while running, and returns (the saved run at 200 ms, every neuron's state at 500 ms).
fn saved_run(engine: &Engine, text: &str, nodes: Vec<String>) -> (Vec<u8>, Vec<spikes_session::NeuronSnapshot>) {
    let session = engine.create("saved", text).unwrap();
    session.set_nodes(nodes).unwrap();
    session
        .build(BuildSettings {
            seed: 9,
            shards: 2,
            ..BuildSettings::default()
        })
        .unwrap();
    session
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: Some(SimDuration::from_millis(450)),
        })
        .unwrap();
    run(&session, 150, None);
    session.connect(3, 140, 2.0, None, Some("stdp_hard")).unwrap();
    run(&session, 50, None);
    let saved = session.save().unwrap();
    run(&session, 300, None);
    let neurons = neuron_states(&session);
    (saved, neurons)
}

fn neuron_states(session: &Session) -> Vec<spikes_session::NeuronSnapshot> {
    (0..session.network().neurons.len() as u32)
        .map(|i| session.query_neuron(i).unwrap())
        .collect()
}

#[test]
fn a_run_saved_on_a_cluster_continues_anywhere() {
    let (saved, continued) = (&[1, 7], &[0, 1, 3, 7]);
    let name = "a_run_saved_on_a_cluster_continues_anywhere";
    continues_anywhere(name, SAVED_NET.into(), saved, continued);
}

#[test]
fn a_run_in_steps_saved_on_a_cluster_continues_anywhere() {
    // (Nothing with noise or decay can be computed in steps.)
    let text = SAVED_NET
        .replacen("(\n", "(\ntime_step=0.1 ms,\n", 1)
        .replace("decay=(time=1500 ms), ", "")
        .replace(
            "random=(box",
            "membrane_noise=0 mV, refractory_period=3 ms, random=(box",
        );
    let name = "a_run_in_steps_saved_on_a_cluster_continues_anywhere";
    continues_anywhere(name, text, &[2], &[0, 2, 3]);
}

#[test]
fn a_run_by_area_saved_on_a_cluster_continues_anywhere() {
    let text = SAVED_NET.replacen("(\n", "(\nplacement=by_area,\n", 1);
    let name = "a_run_by_area_saved_on_a_cluster_continues_anywhere";
    continues_anywhere(name, text, &[2], &[0, 2, 3]);
}

/// Saves a run in one process, and on clusters with so many agents (`saved_on`), and continues each `on` others. (On three
/// with uneven shares.)
fn continues_anywhere(test: &'static str, text: String, saved_on: &'static [usize], on: &'static [usize]) {
    tempo_testkit::with_timeout(std::time::Duration::from_secs(120), test, move || {
        let engine = Engine::new();
        let time_step = text.contains("time_step").then_some(SimDuration::from_micros(100));
        let (local_save, expected) = saved_run(&engine, &text, Vec::new());
        assert!(
            expected.iter().map(|n| n.spikes).sum::<u64>() > 1_000,
            "the network is active"
        );
        let mut saves = vec![(0, local_save)];
        for &agents_then in saved_on {
            let (saved, there) = saved_run(&engine, &text, agents(agents_then));
            assert_eq!(there, expected, "{agents_then} agents run it exactly like one process");
            saves.push((agents_then, saved));
        }
        for (then, saved) in &saves {
            for &nodes in on {
                let session = engine
                    .create("continued", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
                    .unwrap();
                session.set_nodes(agents(nodes)).unwrap();
                if nodes == 3 {
                    let shares = vec![1.0, 5.0, 2.0, 2.0];
                    let shards = vec![3, 1, 2];
                    session.set_split(NodeSplit { shards, shares }).unwrap();
                }
                let network = session.load_saved(saved, 1).unwrap();
                assert_eq!((network.time_step, &network.not_in_steps), (time_step, &None));
                assert_eq!(
                    network.synapse_count,
                    expected_synapses(&network),
                    "saved on {then} agents, {nodes} now"
                );
                run(&session, 300, None);
                assert_eq!(
                    neuron_states(&session),
                    expected,
                    "saved on {then} agents, continued on {nodes}"
                );
                session.leave_cluster();
            }
        }
    })
}

/// A save that can't be written to its end is an error; the run goes on as if nothing had happened, can be saved again, and
/// no node keeps its part of it.
#[test]
fn a_save_that_fails_leaves_the_cluster_as_it_was() {
    /// Takes only so many bytes.
    struct Full(usize);

    impl std::io::Write for Full {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 = (self.0.checked_sub(bytes.len())).ok_or(std::io::ErrorKind::StorageFull)?;
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_save_that_fails_leaves_the_cluster_as_it_was",
        || {
            let parts = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("failing-{}", std::process::id()));
            let nodes: Vec<String> = (0..2)
                .map(|_| {
                    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                    let address = listener.local_addr().unwrap().to_string();
                    let parts = parts.clone();
                    std::thread::spawn(move || spikes_session::cluster::serve_node(listener, parts));
                    address
                })
                .collect();
            let left = || std::fs::read_dir(&parts).map_or(0, Iterator::count);
            let engine = Engine::new();
            let session = engine.create("saved", SAVED_NET).unwrap();
            session.set_nodes(nodes.clone()).unwrap();
            session.build(BuildSettings::default()).unwrap();
            session
                .add_input(InputSpec::Poisson {
                    targets: (0..120).collect(),
                    rate_hz: 3_000.0,
                    mv: 12.0,
                    duration: None,
                })
                .unwrap();
            run(&session, 100, None);
            let saved = session.save().unwrap();
            assert_eq!(left(), 0);
            // Full from the start; in this machine's part; in another's; and at the very end.
            for room in [0, saved.len() / 6, saved.len() / 2, saved.len() - 1] {
                let failed = session.save_to(Full(room)).err().expect("it can't be written");
                assert!(failed.to_string().contains("couldn't save"), "{room}: {failed}");
                assert_eq!(left(), 0, "{room}");
            }
            let again = session.save().unwrap();
            run(&session, 100, None);
            let expected = neuron_states(&session);
            engine.close(session.id()).unwrap();
            for saved in [saved, again] {
                let session = engine.create("again", SAVED_NET).unwrap();
                session.set_nodes(nodes.clone()).unwrap();
                session.load_saved(&saved, 1).unwrap();
                assert_eq!(left(), 0);
                run(&session, 100, None);
                assert_eq!(neuron_states(&session), expected);
                engine.close(session.id()).unwrap();
            }
            std::fs::remove_dir_all(&parts).unwrap();
        },
    )
}

/// Pinned neurons get other ids with another division, and a saved state goes by ids: it mustn't end up in other neurons.
#[test]
fn a_saved_run_with_pinned_neurons_continues_only_as_it_was_divided() {
    // 128 neurons of equal work, two in every partition: the same ids, however they are divided, but in other neurons.
    const EVEN: &str = "(
nodes=[(name=edge)],
neuron_types=[(name=cell, threshold=5 mV, membrane_noise=0 mV, conduction_speed=1 m/s)],
populations=[
    (name=a, type=cell, count=32, line=(from=[0, 0, 0], to=[310, 0, 0]), node=edge),
    (name=b, type=cell, count=96, line=(from=[320, 0, 0], to=[1270, 0, 0])),
],
connections=[],
)";
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_saved_run_with_pinned_neurons_continues_only_as_it_was_divided",
        || {
            let engine = Engine::new();
            let edge = vec![format!("edge={}", agents(1)[0])];
            let split = |shares: [f64; 2]| NodeSplit {
                shards: Vec::new(),
                shares: shares.to_vec(),
            };
            let saved = |nodes: Vec<String>, split: NodeSplit| {
                let session = engine.create("even", EVEN).unwrap();
                session.set_nodes(nodes).unwrap();
                session.set_split(split).unwrap();
                session.build(BuildSettings::default()).unwrap();
                let targets = (0..32).collect();
                session
                    .add_input(InputSpec::Poisson {
                        targets,
                        rate_hz: 50_000.0,
                        mv: 6.0,
                        duration: None,
                    })
                    .unwrap();
                run(&session, 100, None);
                let result = (session.save().unwrap(), neuron_states(&session));
                engine.close(session.id()).unwrap();
                result
            };
            let open = |bytes: &[u8], nodes: &[String], split: NodeSplit| {
                let bytes = std::io::Cursor::new(bytes);
                let session = engine.open_saved("again", bytes, 1, nodes.to_vec(), split, SimDuration::ZERO)?;
                let states = neuron_states(&session);
                engine.close(session.id()).unwrap();
                Ok::<_, spikes_session::SessionError>(states)
            };
            let (bytes, states) = saved(edge.clone(), split([3.0, 1.0]));
            assert_eq!(open(&bytes, &edge, split([75.0, 25.0])).unwrap(), states);
            for other in [split([1.0, 1.0]), NodeSplit::default()] {
                let opened = open(&bytes, &edge, other).map(|states| states.len());
                let err = opened.unwrap_err().to_string();
                assert!(
                    err.contains("on 2 nodes, with the network divided main 75%, edge 25%"),
                    "{err}"
                );
            }
            // The agent is free again: that build made way.
            assert_eq!(open(&bytes, &edge, split([75.0, 25.0])).unwrap(), states);

            // With that division, these neurons get the same ids as on one machine: then it can continue there.
            assert_eq!(open(&bytes, &[], NodeSplit::default()).unwrap(), states);

            // Saved on one machine, where pins don't count.
            let (bytes, states) = saved(Vec::new(), NodeSplit::default());
            assert_eq!(open(&bytes, &[], NodeSplit::default()).unwrap(), states);
            let opened = open(&bytes, &edge, split([1.0, 1.0])).map(|states| states.len());
            let err = opened.unwrap_err().to_string();
            assert!(err.contains("saved on one machine"), "{err}");

            // An earlier version's save doesn't say how it was divided: nodes had equal shares. (This one was made then,
            // of this run.)
            let (_, states) = saved(edge.clone(), NodeSplit::default());
            let earlier = include_bytes!("golden/pinned-SPKSAVE3.save");
            assert_eq!(open(earlier, &edge, NodeSplit::default()).unwrap(), states);
            let opened = open(earlier, &edge, split([3.0, 1.0])).map(|states| states.len());
            let err = opened.unwrap_err().to_string();
            assert!(err.contains("only with equal shares"), "{err}");
        },
    )
}

fn expected_synapses(network: &spikes_session::NetworkInfo) -> u64 {
    network.synapses.len() as u64
}

const PINNED: &str = "(
nodes=[(name=edge)],
neuron_types=[(name=cell, threshold=5 mV, membrane_noise=0 mV, conduction_speed=1 m/s)],
populations=[
    (name=sensors, type=cell, count=20, line=(from=[0, 0, 0], to=[190, 0, 0]), node=edge),
    (name=cortex, type=cell, count=200, random=(box=(corner=[0, 50, 0], size=[400, 400, 100]))),
],
connections=[
    (from=sensors, to=cortex, pattern=fan_in, count=5, weight=2),
    (from=cortex, to=cortex, pattern=fan_in, count=10, weight=0.5),
],
)";

#[test]
fn a_population_pinned_to_a_named_node_runs_there() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_population_pinned_to_a_named_node_runs_there",
        || {
            let engine = Engine::new();
            let session = engine.create("pinned", PINNED).unwrap();
            let two = agents(2);
            session
                .set_nodes(vec![two[0].clone(), format!("edge={}", two[1])])
                .unwrap();
            let network = session.build(BuildSettings::default()).unwrap();
            let nodes = session.neuron_nodes().unwrap();
            let edge: Vec<u32> = (0..20)
                .map(|i| nodes[network.by_name(&format!("sensors-{i}")).unwrap() as usize])
                .collect();
            assert!(
                edge.iter().all(|&n| n == 2),
                "the sensors run on 'edge', the second agent: {edge:?}"
            );
            let cortex: Vec<u32> = (0..200)
                .map(|i| nodes[network.by_name(&format!("cortex-{i}")).unwrap() as usize])
                .collect();
            for node in 0..3 {
                let count = cortex.iter().filter(|&&n| n == node).count();
                assert!(count > 20, "the rest is spread over every node: {count} on node {node}");
            }

            // The deployment: the hosts, each neuron's node, and each population's spread and pin.
            let d = session.deployment().unwrap();
            let names: Vec<&str> = d.nodes.iter().map(|n| n.name.as_str()).collect();
            assert_eq!(names, ["main", "", "edge"]);
            assert_eq!(d.nodes[2].address, two[1]);
            let every: Vec<u32> = (0..220).collect();
            let homes = session.neuron_homes(&every).unwrap();
            assert!(homes.iter().map(|h| h.node).eq(nodes));
            let pin = |name| homes[network.by_name(name).unwrap() as usize].pin.as_deref();
            assert_eq!(pin("sensors-0"), Some("edge"));
            assert_eq!(pin("cortex-0"), None);
            let neurons: u64 = d.nodes.iter().flat_map(|n| &n.shard_neurons).sum();
            assert_eq!(neurons, 220);
            let synapses: u64 = d.nodes.iter().map(|n| n.synapses).sum();
            assert_eq!(synapses, network.synapse_count);
            let sensors = d.groups.iter().find(|g| g.name == "sensors").unwrap();
            assert_eq!(sensors.pinned.as_deref(), Some("edge"));
            assert_eq!(sensors.per_node, [0, 0, 20]);
            let cortex = d.groups.iter().find(|g| g.name == "cortex").unwrap();
            assert_eq!(cortex.pinned, None);
            assert_eq!(cortex.per_node.iter().sum::<u64>(), 200);
            assert!(d.warnings.is_empty(), "{:?}", d.warnings);

            session.stimulate(&(0..20).collect::<Vec<_>>(), 10.0).unwrap();
            run(&session, 50, None);
            let spikes: u64 = (0..220).map(|i| session.query_neuron(i).unwrap().spikes).sum();
            assert!(spikes >= 20, "{spikes} spikes");
            session.leave_cluster();

            // A cluster that doesn't name the node the network pins to: refused, with what to do.
            let unnamed = engine.create("unnamed", PINNED).unwrap();
            unnamed.set_nodes(agents(1)).unwrap();
            let err = unnamed.build(BuildSettings::default()).unwrap_err();
            assert!(err.to_string().contains("edge=host:port"), "{err}");

            // In one process, pins don't matter: everything runs here.
            let alone = engine.create("alone", PINNED).unwrap();
            alone
                .build(BuildSettings {
                    shards: 4,
                    ..BuildSettings::default()
                })
                .unwrap();
            assert!(alone.neuron_nodes().unwrap().iter().all(|&n| n == 0));
            let d = alone.deployment().unwrap();
            assert_eq!(d.nodes.len(), 1);
            assert_eq!(d.nodes[0].shard_neurons.len(), 4);
            assert_eq!(d.nodes[0].shard_neurons.iter().sum::<u64>(), 220);
            assert!(
                d.nodes[0].shard_neurons.iter().all(|&n| n > 0),
                "{:?}",
                d.nodes[0].shard_neurons
            );
            assert!(
                d.warnings[0].contains("pins to other nodes are ignored"),
                "{:?}",
                d.warnings
            );
        },
    )
}

/// Every node computes its neurons in steps, or none does, and it is told why.
#[test]
fn nodes_compute_in_steps_only_if_all_can() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "nodes_compute_in_steps_only_if_all_can",
        || {
            let engine = Engine::new();
            let there = agents(2);
            // (The connections onto a node's neurons are known there only.)
            for (apart, in_steps) in [("200 µm", true), ("50 µm", false)] {
                let text = format!(
                    "(
nodes=[(name=edge)],
time_step=0.1 ms,
neuron_types=[(name=cell, threshold=5 mV, membrane_noise=0 mV, refractory_period=3 ms, conduction_speed=1 m/s)],
neurons=[
    (name=here, type=cell, position=[0, 0, 0]),
    (name=there, type=cell, position=[{apart}, 0, 0], node=edge),
],
connections=[(from=here, to=there, weight=6, delay=0)],
)"
                );
                let session = engine.create("two", text).unwrap();
                session
                    .set_nodes(vec![there[0].clone(), format!("edge={}", there[1])])
                    .unwrap();
                let settings = BuildSettings {
                    min_delay: SimDuration::ZERO,
                    ..BuildSettings::default()
                };
                let network = session.build(settings).unwrap();
                let why = (!in_steps).then(|| "a connection takes only 50 µs".to_string());
                assert_eq!(network.time_step.is_some(), in_steps);
                assert_eq!(network.not_in_steps, why);
                let neurons = [network.by_name("here").unwrap(), network.by_name("there").unwrap()];
                assert_eq!(session.neuron_nodes().unwrap()[neurons[1] as usize], 2);
                session.stimulate(&neurons[..1], 10.0).unwrap();
                run(&session, 20, None);
                assert_eq!(neurons.map(|n| session.query_neuron(n).unwrap().spikes), [1, 1]);
                session.leave_cluster();
            }
        },
    )
}

/// Runs nemotode (on `nodes`, if any) with an input set: a noisy signal into its nociceptive neurons and pulses into
/// its touch neurons; returns every neuron's final state.
fn nemotode_with_inputs(engine: &Engine, nodes: Vec<String>) -> Vec<String> {
    let session = engine.create("nemotode", data("examples", "nemotode.boo")).unwrap();
    session.set_nodes(nodes).unwrap();
    let network = session
        .build(BuildSettings {
            seed: 4,
            ..BuildSettings::default()
        })
        .unwrap();
    let set = |name: &str| -> Vec<u32> {
        let (_, members) = network.sets.iter().find(|(n, _)| n == name).unwrap();
        members.iter().collect()
    };
    session
        .set_inputs(
            vec![
                spikes_session::InputSource {
                    name: "noxious".into(),
                    start: SimDuration::from_millis(20),
                    input: InputSpec::Signal {
                        channels: set("nociceptive").into_iter().map(|i| (i..i + 1).into()).collect(),
                        formula: "clamp(0.4 + 0.3 * gauss(), 0, 1)".into(),
                        sample: SimDuration::from_millis(1),
                        encoding: spikes_signal::SampleEncoding::Rate { max_hz: 60.0, mv: 12.0 },
                        key: 0,
                        duration: None,
                        data: Vec::new(),
                    },
                },
                spikes_session::InputSource {
                    name: "touch".into(),
                    start: SimDuration::ZERO,
                    input: InputSpec::Pulses {
                        targets: set("touch_posterior").into(),
                        times: (0..20).map(|k| SimDuration::from_millis(10 + 20 * k)).collect(),
                        mv: 12.0,
                    },
                },
            ],
            Vec::new(),
        )
        .unwrap();
    run(&session, 500, None);
    let states = (0..network.neurons.len() as u32)
        .map(|i| format!("{:?}", session.query_neuron(i).unwrap()))
        .collect();
    engine.close(session.id()).unwrap();
    states
}

#[test]
fn an_input_set_runs_the_same_on_a_cluster() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "an_input_set_runs_the_same_on_a_cluster",
        || {
            let engine = Engine::new();
            let alone = nemotode_with_inputs(&engine, Vec::new());
            let cluster = nemotode_with_inputs(&engine, agents(2));
            assert_eq!(cluster, alone);
        },
    )
}

/// Runs the network in a bent tube (on `nodes`, if any), and connects its ends meanwhile; returns every neuron's final state.
fn bent_tube(engine: &Engine, nodes: Vec<String>, shards: usize) -> Vec<String> {
    let session = engine.create("bent-tube", data("examples", "bent-tube.boo")).unwrap();
    session.set_nodes(nodes).unwrap();
    let network = session
        .build(BuildSettings {
            shards,
            ..BuildSettings::default()
        })
        .unwrap();
    let start: Vec<u32> = (0..12)
        .map(|i| network.neurons.index(&format!("start-{i}")).unwrap())
        .collect();
    let end = network.neurons.index("end-3").unwrap();
    session
        .add_input(InputSpec::Poisson {
            targets: start.clone().into(),
            rate_hz: 200.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    run(&session, 200, None);
    session.connect(start[0], end, 4.0, None, None).unwrap();
    run(&session, 200, None);
    let states = (0..network.neurons.len() as u32)
        .map(|i| format!("{:?}", session.query_neuron(i).unwrap()))
        .collect();
    engine.close(session.id()).unwrap();
    states
}

/// How long the connections are, inside the shape, is worked out by each node for its own neurons.
#[test]
fn a_network_in_a_shape_runs_the_same_on_a_cluster() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_network_in_a_shape_runs_the_same_on_a_cluster",
        || {
            let engine = Engine::new();
            let alone = bent_tube(&engine, Vec::new(), 1);
            assert!(
                alone.iter().filter(|state| !state.contains("spikes: 0,")).count() > 100,
                "{:?}",
                alone.last()
            );
            assert_eq!(bent_tube(&engine, Vec::new(), 8), alone);
            assert_eq!(bent_tube(&engine, agents(2), 2), alone);
        },
    )
}

/// Background input to every neuron: each node drives its own, so no input crosses between nodes.
#[test]
fn input_doesnt_cross_between_nodes() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "input_doesnt_cross_between_nodes",
        || {
            let engine = Engine::new();
            // The saved-run network without its connections: only input could cross.
            let unconnected = format!("{})", SAVED_NET.split("connections=[").next().unwrap());
            let run_on = |nodes: Vec<String>| {
                let session = engine.create("input", unconnected.as_str()).unwrap();
                session.set_nodes(nodes).unwrap();
                session.build(BuildSettings::default()).unwrap();
                session
                    .add_input(InputSpec::Poisson {
                        targets: (0..150).collect(),
                        rate_hz: 30_000.0,
                        mv: 12.0,
                        duration: None,
                    })
                    .unwrap();
                run(&session, 200, None);
                let sent = session.cluster_status().map(|c| c.link.sent.iter().sum::<u64>());
                let states = neuron_states(&session);
                engine.close(session.id()).unwrap();
                (states, sent)
            };
            let (alone, _) = run_on(Vec::new());
            assert!(alone.iter().map(|n| n.spikes).sum::<u64>() > 100, "input makes spikes");
            let (cluster, sent) = run_on(agents(2));
            assert_eq!(cluster, alone);
            assert_eq!(sent, Some(0));
        },
    );
}

/// Every node says how busy each of its shards is, while it runs and after.
#[test]
fn every_node_reports_how_busy_it_is() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "every_node_reports_how_busy_it_is",
        || {
            let engine = Engine::new();
            let session = engine.create("busy", SAVED_NET).unwrap();
            session.set_nodes(agents(2)).unwrap();
            session
                .build(BuildSettings {
                    shards: 2,
                    ..BuildSettings::default()
                })
                .unwrap();
            let activity = || session.cluster_status().unwrap().activity;
            // Hardly anything to do, at real time: every shard waits nearly all the time (the wait it's in counts).
            session
                .start(RunSettings {
                    speed: Speed::Factor(1.0),
                    duration: None,
                    record: None,
                })
                .unwrap();
            std::thread::sleep(Duration::from_millis(1_300));
            let during = activity();
            session.stop().unwrap();
            assert!(session.wait_for_run(Duration::from_secs(10)));
            let after = activity();
            for reading in [&during, &after] {
                assert_eq!(reading.len(), 3);
                for node in reading {
                    assert!(node.run > Duration::from_millis(400), "{reading:?}");
                    assert_eq!(node.waited.len(), 2, "{reading:?}");
                    assert!(
                        node.waited.iter().all(|&w| w <= node.run && w > node.run / 2),
                        "{reading:?}"
                    );
                }
            }
            assert!(after[1].run > during[1].run, "the whole run is reported at its end");
            engine.close(session.id()).unwrap();
        },
    );
}

/// The nodes count the same events in each partition however the network is divided, and count anew for each run.
#[test]
fn each_partitions_events_are_counted() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "each_partitions_events_are_counted",
        || {
            let engine = Engine::new();
            let counted = |shares: Vec<f64>| {
                let session = engine.create("counted", SAVED_NET).unwrap();
                session.set_nodes(agents(1)).unwrap();
                session
                    .set_split(NodeSplit {
                        shards: vec![2],
                        shares,
                    })
                    .unwrap();
                session.build(BuildSettings::default()).unwrap();
                session
                    .add_input(InputSpec::Poisson {
                        targets: (0..30).collect(),
                        rate_hz: 3_000.0,
                        mv: 12.0,
                        duration: None,
                    })
                    .unwrap();
                let mut runs = Vec::new();
                for ms in [100, 20] {
                    run(&session, ms, None);
                    let status = session.cluster_status().unwrap();
                    for (node, partitions) in status.activity.iter().zip(&status.partitions) {
                        assert_eq!(node.events.len(), *partitions as usize);
                        assert!(node.cores > 0);
                    }
                    runs.push(status.activity.into_iter().flat_map(|a| a.events).collect::<Vec<u64>>());
                }
                engine.close(session.id()).unwrap();
                runs
            };
            let even = counted(vec![1.0, 1.0]);
            assert_eq!(even, counted(vec![5.0, 1.0]));
            let total: Vec<u64> = even.iter().map(|run| run.iter().sum()).collect();
            assert!(total[1] > 0 && 3 * total[1] < total[0], "{total:?}");
        },
    );
}

/// How long the nodes waited for the network counts per run, and whether the run went as fast as possible throughout.
#[test]
fn a_run_says_how_it_went() {
    tempo_testkit::with_timeout(std::time::Duration::from_secs(60), "a_run_says_how_it_went", || {
        let engine = Engine::new();
        let session = engine.create("how", SAVED_NET).unwrap();
        session.set_nodes(agents(1)).unwrap();
        session.build(BuildSettings::default()).unwrap();
        let status = || session.cluster_status().unwrap();
        assert!(!status().flat_out && status().link.network.is_zero());
        session
            .add_input(InputSpec::Poisson {
                targets: (0..120).collect(),
                rate_hz: 3_000.0,
                mv: 12.0,
                duration: None,
            })
            .unwrap();
        run(&session, 200, None);
        let first = status();
        assert!(first.flat_out);
        // Check-ins take time, but no node can have waited for all of the run.
        assert!(!first.link.network.is_zero(), "{first:?}");
        for node in &first.activity {
            let least = node.waited.iter().min().unwrap();
            assert!(first.link.network <= *least + Duration::from_millis(5), "{first:?}");
        }
        session.step(SimDuration::from_millis(1)).unwrap();
        assert!(
            status().flat_out && status().link.network < first.link.network,
            "{:?}",
            status()
        );
        // So do the check-ins and the traffic, and waiting for the network is part of all waiting.
        let (step, first) = (status().link, first.link);
        assert!(step.rounds > 0 && 10 * step.rounds < first.rounds, "{step:?} {first:?}");
        assert!(step.sent[1] < first.sent[1] && step.received < first.received && step.waited < first.waited);
        assert!(first.network <= first.waited + Duration::from_millis(5), "{first:?}");

        let start = |speed: Speed| {
            session
                .start(RunSettings {
                    speed,
                    duration: None,
                    record: None,
                })
                .unwrap();
        };
        let stop = || {
            session.stop().unwrap();
            assert!(session.wait_for_run(Duration::from_secs(10)));
        };
        start(Speed::Factor(1.0));
        assert!(!status().flat_out);
        session.set_speed(Speed::AsFastAsPossible).unwrap();
        stop();
        assert!(!status().flat_out, "not from the start");
        start(Speed::AsFastAsPossible);
        assert!(status().flat_out);
        session.set_speed(Speed::Factor(1.0)).unwrap();
        stop();
        assert!(!status().flat_out, "not to the end");
        start(Speed::AsFastAsPossible);
        session.pause().unwrap();
        session.resume().unwrap();
        stop();
        assert!(!status().flat_out, "paused");
        engine.close(session.id()).unwrap();
    });
}

/// Runs for `ms` (recorded, if there's a place for it) and collects what the viewer sees meanwhile.
fn watched_run(
    session: &Session,
    viewer: &Viewer,
    ms: u64,
    record: Option<PathBuf>,
) -> (Seen, Option<spikes_record::Summary>) {
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        let running = s.spawn(|| {
            let summary = run(session, ms, record);
            done.store(true, std::sync::atomic::Ordering::Release);
            summary
        });
        let seen = collect(viewer, &done);
        (seen, running.join().unwrap())
    })
}

/// Nodes report weight changes only while something uses them, and then every synapse's latest.
#[test]
fn nodes_report_weight_changes_only_when_used() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "nodes_report_weight_changes_only_when_used",
        || {
            let engine = Engine::new();
            let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
            let run_on = |nodes: Vec<String>, show: bool, name: &str| {
                let session = engine.create("weights", SAVED_NET).unwrap();
                session.set_nodes(nodes).unwrap();
                session.build(BuildSettings::default()).unwrap();
                session
                    .add_input(InputSpec::Poisson {
                        targets: (0..120).collect(),
                        rate_hz: 3_000.0,
                        mv: 12.0,
                        duration: None,
                    })
                    .unwrap();
                // A viewer without weights: it sees spikes only, and only those are reported.
                let viewer = session.attach(ViewSettings {
                    weights: Selection::Nothing,
                    ..ViewSettings::default()
                });
                let events = |ms: u64| {
                    let before = session.frame_stats().events;
                    let (mut seen, _) = watched_run(&session, &viewer, ms, None);
                    only_changed(&mut seen, &session.network());
                    (seen, session.frame_stats().events - before)
                };
                let unused = events(100);
                // Recorded: every change, from the first event on.
                let (recorded, summary) = watched_run(&session, &viewer, 100, Some(tmp.join(name)));
                let summary = summary.expect("recorded");
                let after_recording = events(100);
                // Shown (or not): again.
                if show {
                    session.update_view(
                        &viewer,
                        ViewSettings {
                            weights: Selection::All,
                            ..ViewSettings::default()
                        },
                    );
                }
                let shown = events(100);
                let states = neuron_states(&session);
                engine.close(session.id()).unwrap();
                let (seen, counts): (Vec<Seen>, Vec<u64>) = [unused, after_recording, shown].into_iter().unzip();
                let rows = format!("{:?} {}", summary.rows, summary.synapses);
                ((seen, recorded, rows, states), counts)
            };
            let (hidden, hidden_counts) = run_on(Vec::new(), false, "weights-hidden");
            let (shown, shown_counts) = run_on(Vec::new(), true, "weights-shown");
            assert_eq!(shown_counts[..2], hidden_counts[..2]);
            assert!(
                shown_counts[2] > hidden_counts[2] + 100,
                "{shown_counts:?} {hidden_counts:?}"
            );
            assert!(
                hidden
                    .0
                    .iter()
                    .all(|seen| seen.weights.is_empty() && !seen.spikes.is_empty())
            );
            assert!(shown.0[2].weights.len() > 100);
            assert_eq!(run_on(agents(2), false, "weights-cluster-hidden").0, hidden);
            assert_eq!(run_on(agents(2), true, "weights-cluster-shown").0, shown);
        },
    );
}

/// The whole run at a glance is the same on a cluster, though each node counts only its own neurons' spikes: while it runs,
/// afterwards, and when a saved run goes on.
#[test]
fn a_cluster_counts_every_nodes_spikes() {
    let counted = |engine: &Engine, nodes: Vec<String>| {
        let session = engine
            .create("line", data("networks", "line-sensor-layers-wta.boo"))
            .unwrap();
        session.set_nodes(nodes.clone()).unwrap();
        let network = session.build(BuildSettings::default()).unwrap();
        session
            .add_input(InputSpec::Poisson {
                targets: (0..network.neurons.len() as u32).collect(),
                rate_hz: 2_000.0,
                mv: 6.0,
                duration: None,
            })
            .unwrap();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("counted");
        let _ = std::fs::remove_dir_all(&dir);
        run(&session, 1_500, Some(dir.clone()));
        // (A few that neurons were about to make when the run ended are recorded too.)
        let recorded = spikes_record::read_table(&dir.join("spikes.arrows")).unwrap();
        let times = recorded["t_ns"].as_primitive::<arrow::datatypes::UInt64Type>().values();
        let spikes = times.iter().filter(|&&t| t < 1_500_000_000).count() as u64;
        let all = OverviewQuery {
            from: SimTime::ZERO,
            to: None,
            bin: SimDuration::from_millis(10),
            rows: 50,
        };
        let first = session.overview(all).unwrap();
        assert_eq!(first.until, SimTime::from_start(SimDuration::from_millis(1_500)));
        assert_eq!(first.counts.len(), 150 * first.rows.len());
        assert_eq!(first.counts.iter().map(|&c| u64::from(c)).sum::<u64>(), spikes);
        assert!(spikes > 1_000, "{spikes} spikes");

        let bytes = session.save().unwrap();
        engine.close(session.id()).unwrap();
        let session = engine
            .open_saved(
                "again",
                std::io::Cursor::new(&bytes),
                1,
                nodes,
                NodeSplit::default(),
                SimDuration::ZERO,
            )
            .unwrap();
        session
            .start(RunSettings {
                speed: Speed::Factor(1.0),
                duration: Some(SimDuration::from_millis(400)),
                record: None,
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let during = session.overview(all).unwrap();
        assert!(session.wait_for_run(Duration::from_secs(10)));
        let then = session.overview(all).unwrap();
        // It has the counts from before it was saved, too.
        assert_eq!((then.began, then.from), (SimTime::ZERO, SimTime::ZERO));
        assert_eq!(
            (&then.rows, &then.counts[..first.counts.len()]),
            (&first.rows, &first.counts[..])
        );
        assert!(
            during.until > first.until && during.until < then.until,
            "{:?}",
            during.until
        );
        // (What was still going on is in the last column.)
        let whole = during.counts.len().saturating_sub(2 * during.rows.len());
        assert_eq!(during.counts[..whole], then.counts[..whole]);
        engine.close(session.id()).unwrap();
        (first, then)
    };
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "a_cluster_counts_every_nodes_spikes",
        move || {
            let engine = Engine::new();
            let alone = counted(&engine, Vec::new());
            assert_eq!(counted(&engine, agents(2)), alone);
        },
    );
}

/// A saved run opened on a cluster shows all nodes' spikes to viewers that come later.
#[test]
fn a_saved_run_on_a_cluster_shows_every_nodes_spikes() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "a_saved_run_on_a_cluster_shows_every_nodes_spikes",
        || {
            let engine = Engine::new();
            let session = engine
                .create("line", data("networks", "line-sensor-layers-wta.boo"))
                .unwrap();
            session.set_nodes(agents(2)).unwrap();
            let network = session.build(BuildSettings::default()).unwrap();
            session
                .add_input(InputSpec::Poisson {
                    targets: (0..network.neurons.len() as u32).collect(),
                    rate_hz: 2_000.0,
                    mv: 6.0,
                    duration: None,
                })
                .unwrap();
            run(&session, 50, None);
            let bytes = session.save().unwrap();
            engine.close(session.id()).unwrap();

            let opened = engine
                .open_saved(
                    "again",
                    std::io::Cursor::new(&bytes),
                    1,
                    agents(2),
                    NodeSplit::default(),
                    SimDuration::ZERO,
                )
                .unwrap();
            let nodes = opened.neuron_nodes().unwrap();
            let viewer = opened.attach(ViewSettings::default());
            run(&opened, 200, None);
            let mut seen = [0; 3];
            while let Some(frame) = viewer.recv_timeout(Duration::from_millis(300)) {
                for (neuron, _) in decode(&frame).unwrap().spikes {
                    seen[nodes[neuron as usize] as usize] += 1;
                }
            }
            assert!(seen.iter().all(|&n| n > 0), "spikes by node: {seen:?}");
            engine.close(opened.id()).unwrap();
        },
    );
}

/// Paused, the nodes' neurons don't move, but their weights are still looked at: the viewer has them as they are.
#[test]
fn a_paused_cluster_shows_the_weights_as_they_are() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "a_paused_cluster_shows_the_weights_as_they_are",
        || {
            let engine = Engine::new();
            let session = engine
                .create("line", data("networks", "line-sensor-layers-wta.boo"))
                .unwrap();
            session.set_nodes(agents(2)).unwrap();
            let network = session.build(BuildSettings::default()).unwrap();
            let count = network.neurons.len() as u32;
            session
                .add_input(InputSpec::Poisson {
                    targets: (0..count).collect(),
                    rate_hz: 2_000.0,
                    mv: 6.0,
                    duration: None,
                })
                .unwrap();
            let viewer = session.attach(ViewSettings::default());
            session
                .start(RunSettings {
                    speed: Speed::Factor(1.0),
                    duration: None,
                    record: None,
                })
                .unwrap();
            let mut weights: BTreeMap<_, _> = network
                .synapses
                .iter()
                .map(|s| ((s.post, s.synapse), s.weight))
                .collect();
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(200));
                session.pause().unwrap();
                let mut changed = 0;
                while let Some(frame) = viewer.recv_timeout(Duration::from_millis(300)) {
                    for (post, synapse, w) in decode(&frame).unwrap().weights {
                        weights.insert((post, synapse), w);
                        changed += 1;
                    }
                }
                assert!(changed > 100, "{changed} weights in the frames");
                for i in 0..count {
                    let now = session.query_neuron(i).unwrap();
                    for (synapse, &(_, w, _)) in (0..).zip(&now.synapses) {
                        assert_eq!(weights[&(i, synapse)], w, "synapse {synapse} of neuron {i}");
                    }
                }
                session.resume().unwrap();
            }
            session.stop().unwrap();
            assert!(session.wait_for_run(Duration::from_secs(10)));
            engine.close(session.id()).unwrap();
        },
    );
}

/// Passes everything on to `address` and back, `delay` later each way.
fn slow_way_to(address: String, delay: Duration) -> String {
    use std::io::{Read, Write};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let here = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for near in listener.incoming() {
            let (near, far) = (near.unwrap(), std::net::TcpStream::connect(&address).unwrap());
            for (mut from, mut to) in [(near.try_clone().unwrap(), far.try_clone().unwrap()), (far, near)] {
                to.set_nodelay(true).unwrap();
                std::thread::spawn(move || {
                    let mut buffer = [0u8; 4096];
                    while let Ok(n @ 1..) = from.read(&mut buffer) {
                        std::thread::sleep(delay);
                        if to.write_all(&buffer[..n]).is_err() {
                            break;
                        }
                    }
                    let _ = to.shutdown(std::net::Shutdown::Both);
                });
            }
        }
    });
    here
}

/// Before building on a node agent, one can ask how long the network to it takes, and whether it's there at all.
#[test]
fn checking_a_node_measures_the_way_there_and_back() {
    use spikes_session::cluster::check_node;
    tempo_testkit::with_timeout(
        Duration::from_secs(60),
        "checking_a_node_measures_the_way_there_and_back",
        || {
            let agent = agents(1).remove(0);
            let near = check_node(&format!("name={agent}")).unwrap();
            assert!(
                Duration::ZERO < near.average && near.average <= near.slowest,
                "{near:?}"
            );
            let far = check_node(&slow_way_to(agent.clone(), Duration::from_millis(10))).unwrap();
            assert!(far.average >= Duration::from_millis(20), "{far:?}");
            assert!(
                far.average > near.average && far.average <= far.slowest,
                "{far:?} {near:?}"
            );

            // Nobody there: it says so.
            let nobody = {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                listener.local_addr().unwrap().to_string()
            };
            let error = check_node(&nobody).unwrap_err().to_string();
            assert!(error.contains(&nobody), "{error}");
            // Something there that never answers: it gives up.
            let silent = TcpListener::bind("127.0.0.1:0").unwrap();
            let started = Instant::now();
            let error = check_node(&silent.local_addr().unwrap().to_string()).unwrap_err();
            assert!(error.to_string().contains("didn't answer"), "{error}");
            assert!(started.elapsed() < Duration::from_secs(10));

            // The agent still takes a network.
            let session = Engine::new().create("checked", SAVED_NET).unwrap();
            session.set_nodes(vec![agent]).unwrap();
            session.build(BuildSettings::default()).unwrap();
        },
    );
}

#[test]
fn a_node_of_another_version_is_refused() {
    use std::io::{Read, Write};
    // The first version's reply to the first request: an address, without a version.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 5];
        stream.read_exact(&mut request).unwrap();
        // Response::Prepared (variant 1), an IPv4 address (variant 0): 127.0.0.1, port 80.
        let reply = [1u8, 0, 127, 0, 0, 1, 80];
        stream.write_all(&(reply.len() as u32).to_le_bytes()).unwrap();
        stream.write_all(&reply).unwrap();
        let _ = stream.read(&mut request);
    });
    let session = Engine::new().create("old", SAVED_NET).unwrap();
    session.set_nodes(vec![address]).unwrap();
    let error = session.build(BuildSettings::default()).unwrap_err().to_string();
    assert!(error.contains("another version of spikes"), "{error}");
}

/// Runs `n` neurons at about 20 Hz on this process and `nodes` in real time for 400 ms, watched on a budget (or not
/// at all). Returns how many spikes the viewer was told of, whether it got each of them by itself, and the bytes per
/// second that the nodes sent the coordinator.
fn watched_on_a_budget(engine: &Engine, nodes: Vec<String>, n: u32, budget: Option<usize>) -> (u64, bool, f64) {
    let text = format!(
        "(synapse_types=[(name=fixed, decay=(time=1500 ms), release=())],
        populations=[(name=cells, count={n}, random=(box=(corner=[0, 0, 0], size=[2 mm, 2 mm, 1 µm])))],
        connections=[(from=cells, to=cells, pattern=fan_in, count=1, type=fixed, weight=0.1)])"
    );
    let session = engine.create("driven", text).unwrap();
    session.set_nodes(nodes).unwrap();
    session.build(BuildSettings::default()).unwrap();
    session
        .add_input(InputSpec::Poisson {
            targets: (0..n).collect(),
            rate_hz: 20.0 * f64::from(n),
            mv: 100.0,
            duration: None,
        })
        .unwrap();
    let viewer = budget.map(|budget_bytes_per_s| {
        session.attach(ViewSettings {
            budget_bytes_per_s,
            ..ViewSettings::default()
        })
    });
    let done = std::sync::atomic::AtomicBool::new(false);
    let began = Instant::now();
    let (mut spikes, mut exact, mut took) = (0, true, Duration::ZERO);
    std::thread::scope(|s| {
        let running = s.spawn(|| {
            session
                .start(RunSettings {
                    speed: Speed::Factor(1.0),
                    duration: Some(SimDuration::from_millis(400)),
                    record: None,
                })
                .unwrap();
            assert!(session.wait_for_run(Duration::from_secs(60)));
            assert_eq!(session.failure(), None);
            done.store(true, std::sync::atomic::Ordering::Release);
            began.elapsed()
        });
        while let Some(viewer) = &viewer {
            let Some(bytes) = viewer.recv_timeout(Duration::from_millis(200)) else {
                if done.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                continue;
            };
            let f = decode(&bytes).unwrap();
            exact &= f.header.lod == spikes_api::frame::Lod::Exact;
            spikes += f.spikes.len() as u64
                + f.spike_counts.iter().map(|&(_, c)| u64::from(c)).sum::<u64>()
                + f.spike_bins.iter().map(|&(_, c)| u64::from(c)).sum::<u64>();
        }
        took = running.join().unwrap();
    });
    let received = session.cluster_status().map_or(0, |c| c.link.app_received);
    engine.close(session.id()).unwrap();
    (spikes, exact, received as f64 / took.as_secs_f64())
}

/// What reaches the coordinator depends on what is looked at, not on how much happens. With ten times the spikes, the
/// nodes still send no more than the viewer's budget allows, in less detail, and leave no spike uncounted. Without a
/// viewer they send next to nothing.
#[test]
fn a_larger_network_doesnt_send_the_coordinator_more() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_larger_network_doesnt_send_the_coordinator_more",
        || {
            let engine = Engine::new();
            let budget = 64 << 10;
            let mut rates = Vec::new();
            for n in [2_000, 20_000] {
                let (all, exact, _) = watched_on_a_budget(&engine, Vec::new(), n, Some(1 << 30));
                assert!(exact && all > u64::from(n) * 4, "{n} neurons: {all} spikes");
                let (seen, exact, rate) = watched_on_a_budget(&engine, agents(2), n, Some(budget));
                assert_eq!(seen, all, "{n} neurons");
                assert!(!exact, "too many for the budget");
                rates.push(rate);
            }
            let most = 2.0 * budget as f64;
            assert!(rates.iter().all(|&r| r < most), "{rates:?} bytes per s");
            let (_, _, unwatched) = watched_on_a_budget(&engine, agents(2), 20_000, None);
            assert!(unwatched < 8_000.0, "{unwatched} bytes per s");
            println!("{rates:?} bytes per s, unwatched {unwatched}");
        },
    );
}

/// Each node keeps its part of a recording only until the coordinator has it. If that fails, the run's result stands,
/// the recording has the other parts, and the session says what is missing and where it is. If a node can't record at
/// all, the run doesn't start.
#[test]
fn a_part_of_a_recording_is_never_lost_silently() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_part_of_a_recording_is_never_lost_silently",
        || {
            let engine = Engine::new();
            let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lost-parts");
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).unwrap();
            let parts = tmp.join("parts");
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap().to_string();
            let place = parts.clone();
            std::thread::spawn(move || spikes_session::cluster::serve_node(listener, place));
            let session = engine.create("parts", SAVED_NET).unwrap();
            session.set_nodes(vec![address.clone()]).unwrap();
            session.build(BuildSettings::default()).unwrap();
            let input = InputSpec::Poisson {
                targets: (0..120).collect(),
                rate_hz: 3_000.0,
                mv: 12.0,
                duration: None,
            };
            session.add_input(input).unwrap();

            let whole = run(&session, 100, Some(tmp.join("whole"))).expect("recorded");
            assert_eq!(std::fs::read_dir(&parts).unwrap().count(), 0, "collected and deleted");

            // One goes missing during the run.
            let notices = session.notices();
            session
                .start(RunSettings {
                    speed: Speed::Factor(1.0),
                    duration: Some(SimDuration::from_millis(300)),
                    record: Some(tmp.join("damaged")),
                })
                .unwrap();
            let part = std::fs::read_dir(&parts).unwrap().next().unwrap().unwrap().path();
            std::fs::remove_file(part.join(EventTable::Weights.file())).unwrap();
            assert!(session.wait_for_run(Duration::from_secs(30)));
            assert_eq!(session.failure(), None);
            let notices: Vec<_> = notices.try_iter().collect();
            let said = notices.iter().find_map(|n| match n {
                SessionNotice::RecordingFailed(message) => Some(message.clone()),
                _ => None,
            });
            let said = said.expect("says that a part is missing");
            assert!(
                said.contains(&address) && said.contains(&part.display().to_string()),
                "{said}"
            );
            let damaged = notices.iter().find_map(|n| match n {
                SessionNotice::RunEnded { recording, .. } => recording.clone(),
                _ => None,
            });
            let damaged = damaged.expect("what this process recorded");
            assert!(damaged.rows.spikes > 0 && whole.rows.spikes > 0);
            let theirs = table_rows(&part.join(EventTable::Spikes.file()));
            let ours = table_rows(&damaged.dir.join(EventTable::Spikes.file()));
            assert!(!theirs.is_empty() && theirs.iter().all(|row| ours.binary_search(row).is_err()));
            let note = |dir: &Path| std::fs::read_to_string(dir.join("incomplete.txt")).ok();
            assert!(note(&damaged.dir).unwrap().contains(&part.display().to_string()));
            assert_eq!(note(&whole.dir), None);

            // No place to record.
            std::fs::remove_dir_all(&parts).unwrap();
            std::fs::write(&parts, "a file").unwrap();
            let refused = session.start(RunSettings {
                speed: Speed::AsFastAsPossible,
                duration: Some(SimDuration::from_millis(100)),
                record: Some(tmp.join("refused")),
            });
            assert!(refused.unwrap_err().to_string().contains(&address));
        },
    );
}

/// A run ends when it's stopped, however long its recording then takes to come from the other nodes; stopping again
/// leaves there what hasn't come.
#[test]
fn collecting_a_recording_can_be_stopped() {
    tempo_testkit::with_timeout(
        Duration::from_secs(120),
        "collecting_a_recording_can_be_stopped",
        || {
            let session = Engine::new().create("slow", SAVED_NET).unwrap();
            let far = slow_way_to(agents(1).remove(0), Duration::from_millis(50));
            session.set_nodes(vec![far.clone()]).unwrap();
            session.build(BuildSettings::default()).unwrap();
            let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("collecting");
            let record = |name: &str| {
                session
                    .start(RunSettings {
                        speed: Speed::Factor(1.0),
                        duration: None,
                        record: Some(dir.join(name)),
                    })
                    .unwrap();
                session.stop_or_leave().unwrap();
                assert_eq!(session.state(), State::Running, "still collecting");
            };
            let failed = |notices: std::sync::mpsc::Receiver<SessionNotice>| {
                notices.try_iter().find_map(|n| match n {
                    SessionNotice::RecordingFailed(message) => Some(message),
                    _ => None,
                })
            };

            let notices = session.notices();
            record("left");
            // (The run is over: a save waits until the rest is, too.)
            let saving = session.clone();
            let saved = std::thread::spawn(move || saving.save_to(Vec::new()));
            std::thread::sleep(Duration::from_millis(50));
            session.stop_or_leave().unwrap();
            assert_eq!(session.state(), State::Ready);
            assert_eq!(saved.join().unwrap().unwrap().1, session.sim_time());
            let said = failed(notices).expect("says what is missing");
            assert!(said.contains(&far) && said.contains("stopped"), "{said}");
            assert!(dir.join("left/incomplete.txt").exists());

            // Without that, all of it comes, and it says how far it is.
            let notices = session.notices();
            record("whole");
            assert!(session.wait_for_run(Duration::from_secs(60)));
            let all: Vec<_> = notices.try_iter().collect();
            assert!(
                all.iter()
                    .any(|n| matches!(n, SessionNotice::Collecting { done, total } if done <= total)),
                "{all:?}"
            );
            assert!(
                !all.iter().any(|n| matches!(n, SessionNotice::RecordingFailed(_))),
                "{all:?}"
            );
            assert!(!dir.join("whole/incomplete.txt").exists());
        },
    );
}

/// Muscles and the neurons that feel the body bend, spread over the nodes: every spike, by neuron.
fn crawler(
    engine: &Engine,
    nodes: Vec<String>,
    shards: usize,
    node_delay: SimDuration,
    time_step: Option<SimDuration>,
) -> Vec<String> {
    let mut populations = String::new();
    let mut connections = String::new();
    for (side, y) in [("back", 20), ("belly", -20)] {
        populations += &format!(
            "(name={side}, muscle=(side={side}), count=20, line=(from=[0, {y}, 0], to=[1000, {y}, 0])),
             (name={side}_motor, stretch=[(side={side}, strength=2 mV/ms, ahead=200 µm, fade_time=2 s)], count=20,
                line=(from=[0, {y}, 9], to=[1000, {y}, 9])),"
        );
        connections += &format!("(from={side}_motor, to={side}, pattern=one_to_one, weight=12, delay=6 ms),");
    }
    let mut kinds = "";
    if time_step.is_some() {
        // (Neurons as they are by default can't be computed in steps.)
        kinds = "(name=steady, membrane_noise=0 mV, refractory_period=3 ms)";
        populations = populations.replace("count=20", "type=steady, count=20");
    }
    let text = format!("(body=(), neuron_types=[{kinds}], populations=[{populations}], connections=[{connections}])");
    let session = engine.create("crawler", text).unwrap();
    session.set_nodes(nodes).unwrap();
    session.set_node_delay(node_delay).unwrap();
    let network = session
        .build(BuildSettings {
            shards,
            time_step,
            ..BuildSettings::default()
        })
        .unwrap();
    assert_eq!(network.not_in_steps, None);
    let front = (0..5)
        .map(|i| network.neurons.index(&format!("back_motor-{i}")).unwrap())
        .collect();
    session
        .add_input(InputSpec::Poisson {
            targets: front,
            rate_hz: 200.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    run(&session, 1500, None);
    let states = (0..network.neurons.len() as u32)
        .map(|i| format!("{:?}", session.query_neuron(i).unwrap()))
        .collect();
    engine.close(session.id()).unwrap();
    states
}

/// Each node has its own copy of the body, which hears the muscles on all of them.
#[test]
fn a_body_that_neurons_feel_bends_the_same_on_a_cluster() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_body_that_neurons_feel_bends_the_same_on_a_cluster",
        || {
            let engine = Engine::new();
            let none = SimDuration::ZERO;
            for step in [None, Some(SimDuration::from_micros(100))] {
                let alone = crawler(&engine, Vec::new(), 1, none, step);
                let fired = |all: &[String]| all.iter().filter(|state| !state.contains("spikes: 0,")).count();
                assert!(fired(&alone) > 20, "the bend spreads: {} neurons fired", fired(&alone));
                assert_eq!(crawler(&engine, Vec::new(), 4, none, step), alone);
                assert_eq!(crawler(&engine, agents(2), 2, none, step), alone);
                // (A longer delay between nodes than the muscles' makes it another network, but one that works.)
                let longer = crawler(&engine, agents(2), 2, SimDuration::from_millis(6), step);
                assert!(longer != alone && fired(&longer) > 20);
            }
        },
    )
}

/// A network divided by area. The ball's neurons have places of their own, which nodes keep only of their own neurons.
const BY_AREA: &str = "(placement=by_area,
    neuron_types=[(name=cell, threshold=8 mV, membrane_noise=0 mV, refractory_period=3 ms, conduction_speed=0.3 m/s)],
    neurons=[(name=one, type=cell, position=[100, 200, 3])],
    populations=[
        (name=exc, type=cell, count=2000, random=(box=(corner=[0, 0, 0], size=[1000, 900, 20]))),
        (name=ball, type=cell, count=300, random=(ball=(center=[500, 500, 0], radius=200))),
        (name=grid, type=cell, inhibitory=true, grid=(origin=[5, 5, 30], spacing=[50, 45, 10], shape=[20, 20, 1]))],
    learning_rules=[(name=hebb, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms)],
    synapse_types=[(name=learns, learning=hebb)],
    modulators=[(name=dopamine, clearance_time=100 ms, latency=1 ms)],
    connections=[
        (from=[exc, one], to=[exc, ball, grid], pattern=fan_in, count=30, within=200, type=learns, weight=uniform(0, 1)),
        (from=ball, to=exc, pattern=random, probability=0.05, weight=0.5),
        (from=grid, to=[exc, ball], pattern=fan_in, count=5, within=150, weight=1)])";

/// Runs it on `nodes` (if any), divided as `split` says: every neuron's state after a while with new connections, and the
/// spikes by the overview's rows.
fn by_area(engine: &Engine, nodes: Vec<String>, split: NodeSplit, time_step: Option<SimDuration>) -> Vec<String> {
    let text = match time_step {
        // (Modulators can't be computed in steps.)
        Some(_) => BY_AREA.lines().filter(|line| !line.contains("dopamine")).collect(),
        None => BY_AREA.to_string(),
    };
    let session = engine.create("areas", text).unwrap();
    session.set_nodes(nodes).unwrap();
    session.set_split(split).unwrap();
    let network = session
        .build(BuildSettings {
            shards: 2,
            time_step,
            ..BuildSettings::default()
        })
        .unwrap();
    assert_eq!((network.time_step, &network.not_in_steps), (time_step, &None));
    session
        .add_input(InputSpec::Poisson {
            targets: (0..network.neurons.len() as u32).step_by(2).collect(),
            rate_hz: 60_000.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    run(&session, 60, None);
    // From and onto the ball, wherever its neurons are.
    for (pre, post) in [(2_001, 2_250), (5, 2_100), (2_222, 1_500), (2_300, 0)] {
        session.connect(pre, post, 2.0, None, Some("hebb")).unwrap();
    }
    run(&session, 60, None);
    let query = OverviewQuery {
        from: SimTime::ZERO,
        to: None,
        bin: SimDuration::from_millis(10),
        rows: 40,
    };
    let overview = session.overview(query).unwrap();
    let mut seen: Vec<String> = neuron_states(&session)
        .iter()
        .map(|state| format!("{state:?}"))
        .collect();
    seen.push(format!("{:?} {:?}", overview.rows, overview.counts));
    engine.close(session.id()).unwrap();
    seen
}

#[test]
fn a_network_by_area_runs_the_same_on_a_cluster() {
    network_by_area("a_network_by_area_runs_the_same_on_a_cluster", None);
}

#[test]
fn a_network_by_area_in_steps_runs_the_same_on_a_cluster() {
    let step = Some(SimDuration::from_micros(100));
    network_by_area("a_network_by_area_in_steps_runs_the_same_on_a_cluster", step);
}

fn network_by_area(test: &'static str, time_step: Option<SimDuration>) {
    tempo_testkit::with_timeout(std::time::Duration::from_secs(120), test, move || {
        let engine = Engine::new();
        let alone = by_area(&engine, Vec::new(), NodeSplit::default(), time_step);
        let active = alone.iter().filter(|state| !state.contains("spikes: 0,")).count();
        assert!(active > 1_500, "{active}: {:?}", alone.last());
        let uneven = NodeSplit {
            shards: vec![1, 3],
            shares: vec![20.0, 1.5, 78.5],
        };
        for split in [NodeSplit::default(), uneven] {
            let cluster = by_area(&engine, agents(2), split, time_step);
            assert!(cluster == alone, "the same states and spikes");
        }
    })
}

/// Every kind of input to a network divided by area, whose nodes have only their own neurons' part of each.
fn every_input() -> Vec<InputSource> {
    let ms = SimDuration::from_millis;
    let source = |name: &str, start: u64, input: InputSpec| InputSource {
        name: name.into(),
        start: ms(start),
        input,
    };
    let encoding = spikes_signal::SampleEncoding::Rate { max_hz: 200.0, mv: 9.0 };
    vec![
        source(
            "sent to one at a time",
            0,
            InputSpec::Poisson {
                targets: (0..2_000).step_by(3).collect(),
                rate_hz: 30_000.0,
                mv: 6.0,
                duration: None,
            },
        ),
        source(
            "drawn by the neurons",
            5,
            InputSpec::Background {
                targets: (900..2_100).into(),
                rate_hz: 1_200.0 * 400.0,
                mv: 1.0,
                duration: Some(ms(90)),
            },
        ),
        source(
            "too slow for that",
            0,
            InputSpec::Background {
                targets: (1_990..2_050).into(),
                rate_hz: 60.0 * 50.0,
                mv: 9.0,
                duration: None,
            },
        ),
        source(
            "now and then",
            3,
            InputSpec::Periodic {
                targets: (2_301..2_701).into(),
                period: ms(17),
                mv: 9.0,
                duration: Some(ms(80)),
            },
        ),
        source(
            "at these times",
            0,
            InputSpec::Pulses {
                targets: (0..300).chain(2_200..2_300).collect(),
                times: [10, 42, 43, 95].map(ms).to_vec(),
                mv: 9.0,
            },
        ),
        source(
            "a wave",
            2,
            InputSpec::Signal {
                channels: (0..20).map(|c| (c * 100..c * 100 + 40).into()).collect(),
                formula: "0.5 + 0.5 * sin(t / 10 + c)".into(),
                sample: ms(1),
                encoding,
                key: 0,
                duration: None,
                data: Vec::new(),
            },
        ),
    ]
}

#[test]
fn every_input_to_a_network_by_area_is_the_same_on_a_cluster() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "every_input_to_a_network_by_area_is_the_same_on_a_cluster",
        || {
            let engine = Engine::new();
            let tmp = &Path::new(env!("CARGO_TARGET_TMPDIR")).join("every-input");
            // Recorded for 60 ms, saved, and recorded for 60 ms more: the saved run, and every neuron's state in the end.
            let run_on = |nodes: usize| {
                let session = engine.create("inputs", BY_AREA).unwrap();
                session.set_nodes(agents(nodes)).unwrap();
                if nodes == 2 {
                    let shares = vec![20.0, 1.5, 78.5];
                    let shards = vec![1, 3];
                    session.set_split(NodeSplit { shards, shares }).unwrap();
                }
                session.build(BuildSettings::default()).unwrap();
                session.set_inputs(every_input(), Vec::new()).unwrap();
                run(&session, 60, Some(tmp.join(format!("{nodes}-before"))));
                let saved = session.save().unwrap();
                run(&session, 60, Some(tmp.join(format!("{nodes}-after"))));
                let states = neuron_states(&session);
                engine.close(session.id()).unwrap();
                (saved, states)
            };
            let (alone_saved, alone) = run_on(0);
            let recorded = |dir: &str| {
                let rows = |file: &str| table_rows(&tmp.join(dir).join(file));
                ["neurons.arrow", "synapses.arrow", "spikes.arrows"].map(rows)
            };
            let (before, after) = (recorded("0-before"), recorded("0-after"));
            assert_eq!(before[0].len(), 2_701);
            assert!(before[1].len() > 60_000 && before[1] != after[1], "learned");
            assert!(before[2].len() > 5_000 && after[2].len() > 5_000, "{}", before[2].len());
            for nodes in [1, 2] {
                let (saved, states) = run_on(nodes);
                assert!(states == alone, "the same on {nodes} more");
                assert!(recorded(&format!("{nodes}-before")) == before);
                assert!(recorded(&format!("{nodes}-after")) == after);
                // Saved here, it continues there.
                for (saved, on) in [(&saved, 0), (&saved, 2), (&alone_saved, nodes)] {
                    let session = engine.create("continued", BY_AREA).unwrap();
                    session.set_nodes(agents(on)).unwrap();
                    session.load_saved(saved, 2).unwrap();
                    let there = format!("{nodes}-continued-on-{on}");
                    run(&session, 60, Some(tmp.join(&there)));
                    assert!(neuron_states(&session) == alone, "{there}");
                    assert!(recorded(&there) == after, "{there}");
                    engine.close(session.id()).unwrap();
                }
            }
        },
    )
}

/// A network of more than a million neurons has several partitions in each of the 64 shares that machines get.
#[test]
fn a_large_network_is_divided_into_the_same_shares() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_large_network_is_divided_into_the_same_shares",
        || {
            let engine = Engine::new();
            let text = "(placement=by_area,
                neuron_types=[(name=cell, threshold=8 mV, membrane_noise=0 mV)],
                populations=[
                    (name=many, type=cell, count=1050000, random=(box=(corner=[0, 0, 0], size=[4000, 4000, 100]))),
                    (name=few, type=cell, count=500, random=(box=(corner=[0, 0, 0], size=[4000, 4000, 100])), seed=3)],
                connections=[(from=many, to=few, pattern=fan_in, count=50, within=100, weight=1)])";
            let run_on = |nodes: Vec<String>| {
                let on = nodes.len();
                let session = engine.create("large", text).unwrap();
                session.set_nodes(nodes).unwrap();
                if on > 0 {
                    session
                        .set_split(NodeSplit {
                            shards: vec![1],
                            shares: vec![75.0, 25.0],
                        })
                        .unwrap();
                }
                let network = session
                    .build(BuildSettings {
                        shards: 2,
                        ..BuildSettings::default()
                    })
                    .unwrap();
                assert_eq!(network.synapse_count, 25_000);
                let few: Vec<u32> = (1_050_000..1_050_500).collect();
                session.stimulate(&few[..300], 20.0).unwrap();
                run(&session, 20, None);
                if on > 0 {
                    assert_eq!(division(&session), (vec![48, 16], vec![2, 1]));
                    let events: Vec<usize> = (session.cluster_status().unwrap().activity.iter())
                        .map(|node| node.events.len())
                        .collect();
                    assert_eq!(events, [48, 16]);
                }
                let states: Vec<_> = few.iter().map(|&i| session.query_neuron(i).unwrap()).collect();
                engine.close(session.id()).unwrap();
                states
            };
            let alone = run_on(Vec::new());
            assert_eq!(alone.iter().filter(|state| state.spikes == 1).count(), 300);
            assert!(run_on(agents(1)) == alone);
        },
    )
}

/// A node that has built its part waits for the later ones to connect to it, for as long as they build.
#[test]
fn a_cluster_builds_although_its_last_node_is_much_slower() {
    tempo_testkit::with_timeout(
        Duration::from_secs(60),
        "a_cluster_builds_although_its_last_node_is_much_slower",
        || {
            let engine = Engine::new();
            let mut nodes = agents(3);
            // (Longer than nodes wait before they first report how they are doing.)
            nodes[2] = slow_way_to(nodes[2].clone(), Duration::from_millis(800));
            let session = engine.create("t", data("networks", "stdp-test.boo")).unwrap();
            session.set_nodes(nodes).unwrap();
            let built = session.build(BuildSettings::default()).unwrap();
            assert!(built.synapse_count > 0);
        },
    );
}
