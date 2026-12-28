//! Neuron by neuron and event by event give the same spikes, synapses and neurons, whatever the network has.

use spikes_network::{BackgroundInput, BuildOptions, Runtime, build};
use spikes_sweep::Sweep;
use tempo_runtime::{RuntimeConfig, SimDuration, SimTime};

/// Excitatory and inhibitory cells of a cortical sheet, some of which get no input from outside. Spikes have two
/// sizes, connections different delays, and there is all that the big sheets have: slow currents with a gate, unreliable
/// transmission, three ways to learn, adaptation, and a moving threshold.
const SHEET: &str = "(
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-52 mV, membrane_noise=0 mV, reset_potential=-60 mV,
        resting_potential=-90 mV, decay_time=20 ms, refractory_period=2 ms, excitatory_reversal=0 mV,
        inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s, spike_potential=1 mV,
        adaptation=(amount=20 mV, time=100 ms)),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-52 mV, membrane_noise=0 mV, reset_potential=-60 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV,
        inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s, spike_potential=2 mV),
],
learning_rules=[
    (name=pairs, rule=stdp_soft, depression=0.01, depression_time=20 ms, potentiation=0.02, potentiation_time=20 ms),
    (name=triplet, rule=stdp_triplet, potentiation=0, triplet_potentiation=0.02, depression=0.02,
        potentiation_time=18 ms, depression_time=32 ms, triplet_time=114 ms, homeostatic_rate=8 Hz,
        homeostatic_window=1.3 s),
    (name=balance, rule=istdp, rate=0.05, time=20 ms, target_rate=5 Hz),
],
synapse_types=[
    (name=slow, weight=normal(2, 1), delay=0.8 ms, limits=(min=0, max=8), learning=triplet,
        release=(facilitation_base=0.1, facilitation_step=0.02, depletion_time=100 ms),
        scaling=(target_rate=5 Hz, time=10 s), current=(time=50 ms, magnesium=1, ratio=5)),
    (name=quick, weight=normal(2, 1), delay=1.5 ms, limits=(min=0, max=8), learning=pairs),
    (name=calm, weight=3, delay=0.5 ms, limits=(min=0, max=30), current=(time=6 ms), learning=balance),
],
populations=[
    (name=driven, type=exc, count=150, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])),
        homeostasis=(target_rate=5 Hz, strength=0.05, window=1 s, min_shift=-10 mV, max_shift=10 mV)),
    (name=follower, type=exc, count=50, threshold=-60 mV, random=(box=(corner=[0, 0, 0], size=[500, 500, 100]))),
    (name=inh, type=inh, count=50, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])), seed=2),
],
connections=[
    (from=driven, to=driven, pattern=fan_in, count=30, type=slow),
    (from=driven, to=follower, pattern=fan_in, count=40, type=slow),
    (from=driven, to=follower, pattern=fan_in, count=40, type=quick),
    (from=follower, to=driven, pattern=fan_in, count=10, type=quick),
    (from=driven, to=inh, pattern=fan_in, count=40, type=quick),
    (from=inh, to=driven, pattern=fan_in, count=10, type=calm),
    (from=inh, to=follower, pattern=fan_in, count=5, type=calm),
],
)";

/// Runs `text` both ways, to each of the times in ms in turn.
fn check(text: &str, inputs: &[(&str, f32, f32)], times: &[f64]) -> Sweep {
    let config = RuntimeConfig {
        seed: 3,
        ..RuntimeConfig::default()
    };
    let mut rt = Runtime::new(config);
    let options = BuildOptions {
        seed: 3,
        record_weights: false,
        ..BuildOptions::default()
    };
    let net = build(&mut rt, &spikes_dna::parse(text).expect("a network"), &options);
    let mut sweep = Sweep::new(&mut rt, &net, |i| {
        let name = net.name_of(i).expect("a name");
        inputs
            .iter()
            .find(|(p, ..)| name.starts_with(p))
            .map(|&(_, hz, mv)| (hz, mv))
    });
    for &ms in times {
        sweep.run_until(SimTime::ZERO + SimDuration::from_millis_f64(ms));
    }
    for &(prefix, hz, mv) in inputs {
        rt.spawn(BackgroundInput {
            hz,
            targets: net.matching(|name| name.starts_with(prefix)),
            mv,
            delay: SimDuration::ZERO,
            start: SimTime::ZERO,
            until: SimTime::MAX,
        });
    }
    let result = sweep.compare(&mut rt, &net);
    assert!(result.same(), "{result:?}");
    sweep
}

#[test]
fn a_sheet_with_everything_runs_the_same() {
    let inputs = [("driven", 2_500.0, 0.35), ("inh", 4_000.0, 0.35)];
    let sweep = check(SHEET, &inputs, &[2_000.0]);
    let (c, spikes) = (sweep.counts, sweep.spikes.len());
    assert!(
        spikes > 1_000 && c.signals > 50_000 && c.released < c.signals,
        "{spikes} spikes, {c:?}"
    );
}

#[test]
fn stopping_on_the_way_changes_nothing() {
    let inputs = [("driven", 2_500.0, 0.35), ("inh", 4_000.0, 0.35)];
    let once = check(SHEET, &inputs, &[600.0]);
    let often: Vec<f64> = (1..=400).map(|k| f64::from(k) * 1.437).chain([600.0]).collect();
    let often = check(SHEET, &inputs, &often);
    assert_eq!(once.spikes.len(), often.spikes.len());
}
