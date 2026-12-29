//! Random outside input drawn inside the neurons (`InputSpec::Background`): as much of it as the same input sent as
//! events, and the same run on any shards and nodes and after being saved.

use std::net::TcpListener;
use std::time::Duration;

use spikes_session::{BuildSettings, Engine, InputSpec, NeuronSnapshot, RunSettings, Session, Speed, input_file};
use tempo_runtime::SimDuration;

/// Integrators that leak toward −70 mV, with fast and slow (gated) connections, learning and adaptation; and a few
/// neurons that can't draw their own input (`tonic` is bistable, `noisy` has membrane noise).
const NET: &str = "(
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV, decay_time=20 ms,
        membrane_noise=0 mV, refractory_period=2 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV,
        adaptation=(amount=40 mV, time=290 ms)),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV,
        membrane_noise=0 mV, decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV),
    (name=tonic, dynamics=bistable_integrator, tonic_on_threshold=15 mV, tonic_off_threshold=10 mV, tonic_rate=50 Hz,
        decay_time=20 ms, membrane_noise=0 mV),
    (name=noisy, membrane_noise=0.2 mV, threshold=15 mV, decay_time=20 ms),
],
synapse_types=[
    (name=ee, current=(time=100 ms, magnesium=1, ratio=10), learning=stdp_hard),
    (name=ei),
    (name=ie, current=(time=6 ms)),
],
populations=[
    (name=exc, type=exc, count=160, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=inh, type=inh, count=40, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=tonic, type=tonic, count=5, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=noisy, type=noisy, count=5, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
],
connections=[
    (from=exc, to=exc, pattern=fan_in, count=20, type=ee, weight=uniform(0.2, 0.8)),
    (from=exc, to=inh, pattern=fan_in, count=20, type=ei, weight=0.8),
    (from=inh, to=exc, pattern=fan_in, count=10, type=ie, weight=1),
],
learning_rules=[
    (name=stdp_hard, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms),
],
)";
const EXC: std::ops::Range<u32> = 0..160;
const INH: std::ops::Range<u32> = 160..200;
const OTHERS: std::ops::Range<u32> = 200..210;

fn ms(v: u64) -> SimDuration {
    SimDuration::from_millis(v)
}

/// Random input of `hz` for each neuron in `targets`: drawn inside the neurons (`own`), or sent to them.
fn input(own: bool, targets: std::ops::Range<u32>, hz: f64, mv: f32, duration: Option<SimDuration>) -> InputSpec {
    let rate_hz = hz * targets.len() as f64;
    let targets = targets.collect();
    if own {
        InputSpec::Background {
            targets,
            rate_hz,
            mv,
            duration,
        }
    } else {
        InputSpec::Poisson {
            targets,
            rate_hz,
            mv,
            duration,
        }
    }
}

/// The network, built and with its input: two sources for the excitatory neurons, one of which ends.
fn network(engine: &Engine, own: bool, shards: usize, nodes: Vec<String>) -> Session {
    let session = engine.create("net", NET).unwrap();
    session.set_nodes(nodes).unwrap();
    session
        .build(BuildSettings {
            seed: 5,
            shards,
            ..BuildSettings::default()
        })
        .unwrap();
    for (targets, hz, mv, duration) in [
        (EXC, 2_300.0, 0.6, None),
        (EXC, 300.0, 0.5, Some(ms(700))),
        (INH, 4_400.0, 0.4, None),
        (OTHERS, 2_300.0, 0.4, None),
    ] {
        session.add_input(input(own, targets, hz, mv, duration)).unwrap();
    }
    session
}

fn run_for(session: &Session, duration: SimDuration) {
    session
        .start(RunSettings {
            speed: Speed::AsFastAsPossible,
            duration: Some(duration),
            record: None,
        })
        .unwrap();
    assert!(session.wait_for_run(Duration::from_secs(60)));
    assert_eq!(session.failure(), None);
}

fn neurons(session: &Session) -> Vec<NeuronSnapshot> {
    (0..session.network().neurons.len() as u32)
        .map(|i| session.query_neuron(i).unwrap())
        .collect()
}

fn spikes(session: &Session, of: std::ops::Range<u32>) -> u64 {
    of.map(|i| session.query_neuron(i).unwrap().spikes).sum()
}

#[test]
fn neurons_fire_as_much_as_with_input_sent_to_them() {
    let engine = Engine::new();
    let counts = [false, true].map(|own| {
        let session = network(&engine, own, 2, Vec::new());
        run_for(&session, ms(3_000));
        [EXC, INH, OTHERS].map(|of| spikes(&session, of) as f64)
    });
    assert_ne!(counts[0][0], counts[1][0], "other random numbers");
    let [sent, own] = counts;
    for (i, (sent, own)) in sent.into_iter().zip(own).enumerate() {
        assert!(sent > 300.0, "group {i}: only {sent} spikes");
        assert!(
            (own / sent - 1.0).abs() < 0.1,
            "group {i}: {sent} spikes, {own} with its own input"
        );
    }
}

#[test]
fn a_slow_input_is_sent_to_the_neurons_all_the_same() {
    let engine = Engine::new();
    let [sent, own] = [false, true].map(|own| {
        let session = engine.create("net", NET).unwrap();
        session.build(BuildSettings::default()).unwrap();
        session.add_input(input(own, EXC, 50.0, 12.0, None)).unwrap();
        run_for(&session, ms(500));
        neurons(&session)
    });
    assert!(sent.iter().map(|n| n.spikes).sum::<u64>() > 100);
    assert_eq!(sent, own);
}

#[test]
fn an_input_file_can_ask_for_it() {
    let engine = Engine::new();
    let session = engine.create("net", NET).unwrap();
    let network = session.build(BuildSettings::default()).unwrap();
    let own = |setting: &str| {
        let text = format!(
            "[[source]]\nname = \"outside\"\nkind = \"poisson\"\nneurons = {{ prefix = \"exc\" }}\nhz = 2300\nmv = 0.3\n{setting}"
        );
        let file = input_file::parse(&text, "outside.inputs.toml").unwrap();
        let (sources, _) = file
            .resolve(&network, 1, &|_| unreachable!())
            .unwrap()
            .into_engine()
            .unwrap();
        match &sources[0].input {
            InputSpec::Background { targets, rate_hz, .. } => {
                assert_eq!((targets.len(), *rate_hz), (160, 2_300.0 * 160.0));
                true
            }
            InputSpec::Poisson { .. } => false,
            other => panic!("{other:?}"),
        }
    };
    assert!(own("in_neurons = true"));
    assert!(!own("in_neurons = false"));
    assert!(!own(""));
}

#[test]
fn the_input_ends() {
    let engine = Engine::new();
    let session = engine.create("net", NET).unwrap();
    session.build(BuildSettings::default()).unwrap();
    let source = input(true, EXC, 2_300.0, 0.5, Some(ms(300)));
    session.add_input(source).unwrap();
    run_for(&session, ms(600));
    let fired = spikes(&session, EXC);
    assert!(fired > 100, "{fired} spikes");
    run_for(&session, ms(400));
    assert_eq!(spikes(&session, EXC), fired, "quiet without its input");
}

#[test]
fn the_run_is_the_same_on_other_shards_and_nodes_and_after_being_saved() {
    let nodes = || {
        (0..2)
            .map(|_| {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap().to_string();
                std::thread::spawn(move || spikes_session::cluster::serve_node(listener, std::env::temp_dir()));
                address
            })
            .collect()
    };
    tempo_testkit::with_timeout(
        Duration::from_secs(120),
        "the_run_is_the_same_on_other_shards_and_nodes_and_after_being_saved",
        move || {
            let engine = Engine::new();
            let session = network(&engine, true, 1, Vec::new());
            // Saved while both of a neuron's sources are on: one ends later.
            run_for(&session, ms(400));
            let saved = session.save().unwrap();
            run_for(&session, ms(600));
            let expected = neurons(&session);
            assert!(expected.iter().map(|n| n.spikes).sum::<u64>() > 1_000);

            for (shards, nodes) in [(3, Vec::new()), (2, nodes())] {
                let label = format!("{shards} shards, {} other nodes", nodes.len());
                let session = network(&engine, true, shards, nodes);
                run_for(&session, ms(1_000));
                assert_eq!(neurons(&session), expected, "{label}");
            }

            let restored = engine
                .create("restored", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
                .unwrap();
            restored.load_saved(&saved, 2).unwrap();
            run_for(&restored, ms(600));
            assert_eq!(neurons(&restored), expected, "saved and continued");
        },
    );
}
