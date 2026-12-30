//! Networks computed in steps of time (`time_step`): who decides, what is told, and that a session's other work goes on.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use spikes_api::frame::decode;
use spikes_session::{
    BuildSettings, Engine, InputSpec, NeuronSnapshot, RunSettings, Selection, Session, SessionNotice, Speed,
    ViewSettings,
};
use tempo_runtime::SimDuration;

/// Excitatory and inhibitory cells with slow currents, learning and adaptation.
const NET: &str = "(
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV, decay_time=20 ms,
        membrane_noise=0 mV, refractory_period=2 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV,
        adaptation=(amount=40 mV, time=290 ms)),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV,
        membrane_noise=0 mV, decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV),
],
synapse_types=[
    (name=ee, current=(time=100 ms, magnesium=1, ratio=10), learning=stdp_hard),
    (name=ei),
    (name=ie, current=(time=6 ms)),
],
populations=[
    (name=exc, type=exc, count=160, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=inh, type=inh, count=40, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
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

const STEP: SimDuration = SimDuration::from_micros(100);

fn in_file() -> String {
    NET.replacen("(\n", "(\ntime_step=0.1 ms,\n", 1)
}

fn ms(v: u64) -> SimDuration {
    SimDuration::from_millis(v)
}

fn settings(time_step: Option<SimDuration>, shards: usize) -> BuildSettings {
    BuildSettings {
        seed: 5,
        shards,
        time_step,
        ..BuildSettings::default()
    }
}

/// The network with its input: each neuron draws it itself.
fn network(engine: &Engine, text: &str, settings: BuildSettings) -> Session {
    let session = engine.create("net", text).unwrap();
    session.build(settings).unwrap();
    for (targets, hz, mv) in [(0..160u32, 2_300.0, 0.6), (160..200, 4_400.0, 0.4)] {
        let input = InputSpec::Background {
            rate_hz: hz * targets.len() as f64,
            targets: targets.collect(),
            mv,
            duration: None,
        };
        session.add_input(input).unwrap();
    }
    session
}

fn start(session: &Session, duration: SimDuration) {
    let settings = RunSettings {
        speed: Speed::AsFastAsPossible,
        duration: Some(duration),
        record: None,
    };
    session.start(settings).unwrap();
}

fn run_for(session: &Session, duration: SimDuration) {
    start(session, duration);
    assert!(session.wait_for_run(Duration::from_secs(60)));
    assert_eq!(session.failure(), None);
}

fn neurons(session: &Session) -> Vec<NeuronSnapshot> {
    let n = session.network().neurons.len() as u32;
    (0..n).map(|i| session.query_neuron(i).unwrap()).collect()
}

fn spikes(session: &Session) -> u64 {
    neurons(session).iter().map(|n| n.spikes).sum()
}

#[test]
fn the_file_or_the_settings_ask_for_it() {
    let engine = Engine::new();
    let built = |text: &str, time_step| {
        let session = engine.create("net", text).unwrap();
        let info = session.build(settings(time_step, 2)).unwrap();
        (info.time_step, info.not_in_steps.clone())
    };
    assert_eq!(built(NET, None), (None, None));
    assert_eq!(built(&in_file(), None), (Some(STEP), None));
    // The settings win over the file, both ways.
    assert_eq!(built(NET, Some(STEP * 2)), (Some(STEP * 2), None));
    assert_eq!(built(&in_file(), Some(STEP * 2)), (Some(STEP * 2), None));
    assert_eq!(built(&in_file(), Some(SimDuration::ZERO)), (None, None));
    // What can't be computed so isn't, and it is told why.
    let noisy = in_file().replacen("membrane_noise=0 mV", "membrane_noise=0.1 mV", 1);
    let why = Some("'exc' has membrane noise".to_string());
    assert_eq!(built(&noisy, None), (None, why));
}

#[test]
fn a_step_that_is_too_long_or_too_short_is_an_error() {
    let engine = Engine::new();
    let session = engine.create("net", NET).unwrap();
    for step in [SimDuration::from_micros(10), ms(2)] {
        let error = session.build(settings(Some(step), 1)).unwrap_err().to_string();
        assert!(error.contains("a time step must be from 0.02 ms to 1 ms"), "{error}");
    }
    session.build(settings(Some(STEP), 1)).unwrap();
}

#[test]
fn neurons_fire_as_much_as_event_by_event() {
    let engine = Engine::new();
    let [exact, steps] = [NET, &in_file()].map(|text| {
        let session = network(&engine, text, settings(None, 2));
        run_for(&session, ms(3_000));
        spikes(&session) as f64
    });
    assert!(exact > 2_000.0 && exact != steps, "{exact} {steps}");
    assert!((steps / exact - 1.0).abs() < 0.05, "{exact} spikes, {steps} in steps");
}

/// Looking at neurons while they run gives a neuron's state then, and changes nothing.
#[test]
fn neurons_can_be_looked_at_during_a_run() {
    let engine = Engine::new();
    let text = in_file();
    let plain = network(&engine, &text, settings(None, 1));
    run_for(&plain, ms(4_000));
    let session = network(&engine, &text, settings(None, 3));
    start(&session, ms(4_000));
    let mut looks = 0;
    let mut last = 0;
    while !session.wait_for_run(Duration::from_millis(1)) {
        let neuron = session.query_neuron(3).unwrap();
        assert!(neuron.spikes >= last);
        last = neuron.spikes;
        looks += 1;
    }
    assert!(looks > 3, "{looks} looks");
    assert_eq!(neurons(&session), neurons(&plain));
}

/// A saved network goes on as it would have, if its file asks for steps. If only the settings did, it goes on event by event.
#[test]
fn a_network_can_be_saved_after_a_run_in_steps() {
    let engine = Engine::new();
    for (text, time_step) in [(&in_file(), None), (&NET.to_string(), Some(STEP))] {
        let session = network(&engine, text, settings(time_step, 2));
        run_for(&session, ms(1_000));
        let saved = session.save().unwrap();
        let then = neurons(&session);
        run_for(&session, ms(1_000));
        let placeholder = "(neurons=[(name=placeholder, position=[0, 0, 0])])";
        let restored = engine.create("restored", placeholder).unwrap();
        let info = restored.load_saved(&saved, 3).unwrap();
        assert_eq!(info.time_step.is_some(), time_step.is_none());
        assert_eq!(neurons(&restored), then);
        run_for(&restored, ms(1_000));
        if time_step.is_none() {
            assert_eq!(neurons(&restored), neurons(&session));
        } else {
            let (steps, exact) = (spikes(&session) as f64, spikes(&restored) as f64);
            assert!((steps / exact - 1.0).abs() < 0.07, "{exact} spikes, {steps} in steps");
        }
    }
}

/// A viewer hears of all spikes and where the weights came to, at the end of a run and when it is paused, whether a
/// recording is made (of every change) or not.
#[test]
fn a_viewer_sees_the_spikes_and_weights() {
    let engine = Engine::new();
    let session = network(&engine, &in_file(), settings(None, 2));
    let info = session.network();
    let synapses = info.synapses.iter();
    let mut weights: BTreeMap<_, _> = synapses.map(|s| ((s.post, s.synapse), s.weight)).collect();
    let viewer = session.attach(ViewSettings {
        weights: Selection::All,
        ..ViewSettings::default()
    });
    let (mut seen, mut dropped) = (0, 0);
    // Runs, and takes the frames as they come until there are no more. (Few wait for whoever is late.) What has come is then
    // what the neurons say. Returns how many weights were told.
    let mut watch = |speed: Speed, duration: Option<SimDuration>, record: Option<PathBuf>| {
        let started = Instant::now();
        let settings = RunSettings {
            speed,
            duration,
            record,
        };
        session.start(settings).unwrap();
        let (mut told, mut paused) = (0, false);
        while let Some(bytes) = viewer.recv_timeout(Duration::from_millis(200)) {
            let frame = decode(&bytes).unwrap();
            dropped = dropped.max(frame.header.dropped_frames);
            seen += frame.spikes.len() as u64;
            told += frame.weights.len();
            let latest = frame.weights.iter().map(|&(post, synapse, w)| ((post, synapse), w));
            weights.extend(latest);
            if duration.is_none() && !paused && started.elapsed() > Duration::from_millis(200) {
                session.pause().unwrap();
                paused = true;
            }
        }
        let neurons = neurons(&session);
        if dropped == 0 {
            assert_eq!(seen, neurons.iter().map(|n| n.spikes).sum::<u64>());
        }
        for (i, neuron) in (0..).zip(&neurons) {
            for (synapse, &(_, w, _)) in (0..).zip(&neuron.synapses) {
                assert_eq!(weights[&(i, synapse)], w, "neuron {i}, synapse {synapse}");
            }
        }
        told
    };
    assert!(watch(Speed::AsFastAsPossible, Some(ms(400)), None) > 2_000);
    // Recorded.
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("in-steps");
    let _ = std::fs::remove_dir_all(&directory);
    let (notices, before) = (session.notices(), spikes(&session));
    watch(Speed::AsFastAsPossible, Some(ms(200)), Some(directory));
    let rows = notices.try_iter().find_map(|n| match n {
        SessionNotice::RunEnded { recording, .. } => Some(recording.unwrap().rows),
        _ => None,
    });
    let rows = rows.unwrap();
    assert_eq!(rows.spikes, spikes(&session) - before);
    assert!(rows.weights > 2_000, "{} changes", rows.weights);
    // Paused in the middle.
    assert!(watch(Speed::Factor(1.0), None, None) > 0);
    session.stop().unwrap();
    assert!(session.wait_for_run(Duration::from_secs(10)));
}
