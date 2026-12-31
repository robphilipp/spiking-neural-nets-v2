//! Behavior of each neuron class, checked against hand-computed values.

use rand_core::SeedableRng;
use rand_xoshiro::Xoshiro256PlusPlus;
use spikes_model::{
    ExponentialStdp, Input, LearningRule, Model, NeuronKind, NeuronParams, NeuronState, Phase, Release, Resonance,
    Sign, Synapse, SynapseParams, Synapses, Transition, Wakeup, WeightChange,
};
use tempo_core::{SimDuration, SimTime};

fn ms(v: f64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis_f64(v))
}

/// A neuron plus everything needed to drive it.
struct Rig {
    params: NeuronParams,
    synapse_params: Vec<SynapseParams>,
    state: NeuronState,
    synapses: Vec<Synapse>,
    rng: Xoshiro256PlusPlus,
    changes: Vec<WeightChange>,
}

impl Rig {
    /// Handles an event with the synapses stored as in a network, and only for it: what isn't kept would be lost.
    fn stored<T>(&mut self, handle: impl FnOnce(&mut Self, &mut Synapses) -> T) -> T {
        let mut stored = Synapses::new(&self.synapse_params, false, self.synapses.drain(..));
        let outcome = handle(self, &mut stored);
        self.synapses = stored.iter().collect();
        outcome
    }

    fn new(params: NeuronParams) -> Self {
        Self {
            state: NeuronState::at_rest(&params),
            params,
            synapse_params: vec![SynapseParams::fixed()],
            synapses: vec![Synapse::new(1.0, 1.0, Sign::Excitatory, 0)],
            rng: Xoshiro256PlusPlus::seed_from_u64(1),
            changes: Vec::new(),
        }
    }

    fn input(&mut self, at_ms: f64, input: Input) -> spikes_model::Outcome {
        self.stored(|rig, synapses| {
            let model = Model::new(&rig.params, &rig.synapse_params);
            model.on_input(
                &mut rig.state,
                synapses,
                ms(at_ms),
                input,
                &mut rig.rng,
                &mut rig.changes,
            )
        })
    }

    fn external(&mut self, at_ms: f64, mv: f64) -> spikes_model::Outcome {
        self.input(at_ms, Input::External { mv })
    }

    fn wakeup(&mut self, at: SimTime) -> spikes_model::Outcome {
        self.stored(|rig, synapses| {
            let model = Model::new(&rig.params, &rig.synapse_params);
            model.on_wakeup(&mut rig.state, synapses, at, &mut rig.rng, &mut rig.changes)
        })
    }
}

// ---------- monostable integrator ----------

#[test]
fn integrator_fires_when_inputs_arrive_close_enough_together() {
    // Threshold 10 mV, decay τ = 250 ms: two 6 mV inputs fire if 6 + 6·e^(−Δ/250) ≥ 10, i.e. Δ ≤ 250·ln 1.5 ≈ 101.4 ms.
    let mut close = Rig::new(NeuronParams::monostable_integrator(10.0));
    assert!(close.external(0.0, 6.0).spike.is_none());
    assert!(close.external(100.0, 6.0).spike.is_some());

    let mut far = Rig::new(NeuronParams::monostable_integrator(10.0));
    far.external(0.0, 6.0);
    let out = far.external(103.0, 6.0);
    assert!(out.spike.is_none());
    assert!((out.membrane_mv - (6.0 + 6.0 * (-103.0f64 / 250.0).exp())).abs() < 1e-9);
}

#[test]
fn rise_delay_follows_the_linear_approximation() {
    // From 0 to above threshold: delay = τrise·(θ − 0)/θ = 2 ms. From 8 mV: 2·(10 − 8)/10 = 0.4 ms.
    let mut a = Rig::new(NeuronParams::monostable_integrator(10.0));
    assert_eq!(a.external(0.0, 12.0).spike, Some(SimDuration::from_millis(2)));
    let mut b = Rig::new(NeuronParams {
        decay_ms: f64::INFINITY,
        ..NeuronParams::monostable_integrator(10.0)
    });
    b.external(0.0, 8.0);
    assert_eq!(b.external(1.0, 4.0).spike, Some(SimDuration::from_micros(400)));
}

#[test]
fn refractoriness_blocks_then_fades_without_accumulating() {
    let mut rig = Rig::new(NeuronParams {
        base_refractoriness: 50.0, // η(s) = −50/(s − 20) mV, s in ms
        ..NeuronParams::monostable_integrator(10.0)
    });
    assert!(rig.external(0.0, 12.0).spike.is_some());
    // Absolute refractory period (20 ms): even a huge input is lost.
    assert!(rig.external(10.0, 100.0).spike.is_none());
    // At s = 25 ms: η = −10 mV, so 15 mV gives an effective 5 mV.
    let out = rig.external(25.0, 11.0);
    assert!(out.spike.is_none());
    assert!((out.membrane_mv - 1.0).abs() < 1e-9);
    // Many small inputs don't pile up extra refractoriness (v1 subtracted η at every input).
    for i in 0..20 {
        rig.external(26.0 + i as f64, 0.01);
    }
    // At s = 70 ms: η = −1 mV. The stored potential is the decayed sum of the inputs, untouched by η.
    let out = rig.external(70.0, 0.0);
    let stored = rig.state.u;
    assert!((out.membrane_mv - (stored - 1.0)).abs() < 1e-9);
    assert_eq!(rig.state.spikes, 1, "stayed below threshold");
    assert!(
        stored > 11.0 * (-45.0f64 / 250.0).exp(),
        "decayed only by the membrane time constant: {stored}"
    );
}

// ---------- STDP ----------

fn learning_rig() -> Rig {
    let mut rig = Rig::new(NeuronParams {
        refractory_ms: 2.0,
        ..NeuronParams::monostable_integrator(10.0)
    });
    rig.synapse_params = vec![SynapseParams {
        learning: LearningRule::HardLimit(ExponentialStdp {
            inhibition_amplitude: 0.035,
            inhibition_period_ms: 10.0,
            excitation_amplitude: 0.015,
            excitation_period_ms: 10.0,
        }),
        limit: spikes_model::WeightLimit::Bounded { lower: 0.0, upper: 5.0 },
        ..SynapseParams::fixed()
    }];
    rig
}

#[test]
fn pre_before_post_potentiates_and_post_before_pre_depresses() {
    let mut rig = learning_rig();
    // A synaptic signal at 0 ms, then the neuron fires (from external input) at 5 ms.
    rig.input(0.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!(rig.external(5.0, 20.0).spike.is_some());
    let up = rig.changes.pop().expect("potentiation");
    assert!((f64::from(up.after - up.before) - 0.015 * (-0.5f64).exp()).abs() < 1e-6);

    // A synaptic signal 3 ms after that spike, not causing another: depression.
    rig.input(8.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    let down = rig.changes.pop().expect("depression");
    assert!((f64::from(down.after - down.before) + 0.035 * (-0.3f64).exp()).abs() < 1e-6);
}

#[test]
fn the_input_that_makes_it_fire_is_depressed_too() {
    // Nearest-neighbor pairing: a signal 25 ms after a spike pairs with that spike (depression), and with the
    // spike it causes (potentiation). The last straw used to skip the first.
    let mut rig = learning_rig();
    assert!(rig.external(5.0, 20.0).spike.is_some());
    rig.changes.clear();
    assert!(
        rig.input(30.0, Input::Synaptic { synapse: 0, mv: 20.0 })
            .spike
            .is_some()
    );
    assert_eq!(rig.changes.len(), 2, "{:?}", rig.changes);
    let down = rig.changes[0];
    assert!(
        (f64::from(down.after - down.before) + 0.035 * (-2.5f64).exp()).abs() < 1e-6,
        "{down:?}"
    );
    assert!(rig.changes[1].after > rig.changes[1].before);
}

#[test]
fn potentiation_sums_every_signal_since_the_last_spike() {
    let mut rig = learning_rig();
    for t in [0.0, 2.0, 4.0] {
        rig.input(t, Input::Synaptic { synapse: 0, mv: 1.0 });
    }
    rig.external(10.0, 20.0);
    let expected: f64 = [10.0, 8.0, 6.0].iter().map(|d: &f64| 0.015 * (-d / 10.0).exp()).sum();
    let change = rig.changes.pop().unwrap();
    assert!((f64::from(change.after - change.before) - expected).abs() < 1e-6);
}

#[test]
fn inhibitory_synapses_lower_the_potential() {
    let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
    rig.synapses = vec![
        Synapse::new(2.0, 2.0, Sign::Excitatory, 0),
        Synapse::new(1.5, 1.5, Sign::Inhibitory, 0),
    ];
    rig.input(0.0, Input::Synaptic { synapse: 0, mv: 3.0 }); // +6 mV
    let out = rig.input(0.0, Input::Synaptic { synapse: 1, mv: 3.0 }); // −4.5 mV
    assert!((out.membrane_mv - 1.5).abs() < 1e-9);
}

// ---------- stochastic release ----------

#[test]
fn release_is_stochastic_at_the_documented_resting_probability() {
    let release = Release {
        facilitation_base: 0.5,
        facilitation_magnitude: 0.0,
        facilitation_tau_ms: 10.0,
        depletion_base: 1.0,
        depletion_magnitude: 0.0,
        depletion_tau_ms: 10.0,
    };
    let mut rig = Rig::new(NeuronParams::monostable_integrator(1e9));
    rig.synapse_params = vec![SynapseParams {
        release: Some(release),
        ..SynapseParams::fixed()
    }];
    let n = 20_000;
    let released = (0..n)
        .filter(|i| {
            rig.input(*i as f64 * 1_000.0, Input::Synaptic { synapse: 0, mv: 1.0 })
                .released
        })
        .count();
    let p = 1.0 - (-0.5f64).exp();
    let observed = released as f64 / n as f64;
    assert!((observed - p).abs() < 0.015, "observed {observed}, expected {p}");
}

// ---------- bistable integrator ----------

fn bistable() -> NeuronParams {
    NeuronParams {
        kind: NeuronKind::BistableIntegrator {
            resting_threshold_mv: 10.0,
            tonic_rate_hz: 10.0,
        },
        ..NeuronParams::monostable_integrator(15.0)
    }
}

/// Follows wake-ups until the neuron stops asking for them; returns the tonic spike times in ms.
fn run_tonic(rig: &mut Rig, mut next: Wakeup, mut now: SimTime, inputs: &[(f64, f64)]) -> Vec<f64> {
    let mut spikes = Vec::new();
    let mut inputs = inputs.to_vec();
    while let Wakeup::In(delay) = next {
        let at = now + delay;
        // Deliver any input that comes first.
        if let Some(&(t, mv)) = inputs.first()
            && ms(t) < at
        {
            inputs.remove(0);
            let out = rig.external(t, mv);
            if out.wakeup != Wakeup::Keep {
                next = out.wakeup;
                now = ms(t);
            }
            continue;
        }
        let out = rig.wakeup(at);
        if out.spike.is_some() {
            spikes.push(at.since_start().as_millis_f64());
        }
        next = out.wakeup;
        now = at;
    }
    spikes
}

#[test]
fn bistable_integrator_fires_tonically_until_the_potential_decays() {
    let mut rig = Rig::new(bistable());
    let start = rig.external(0.0, 20.0);
    assert_eq!(start.transition, Some(Transition::StartedTonic));
    assert!(start.spike.is_some());
    assert_eq!(start.membrane_mv, 15.0, "capped at the firing threshold");
    // u = 15·e^(−t/250): still ≥ 10 at 100 ms (10.05), below at 200 ms (6.7). Tonic spikes at 100 and 200 ms.
    let spikes = run_tonic(&mut rig, start.wakeup, ms(0.0), &[]);
    assert_eq!(spikes, [100.0, 200.0]);
    assert_eq!(rig.state.phase, Phase::Rest);
}

#[test]
fn bistable_integrator_keeps_integrating_input_while_tonic() {
    let mut rig = Rig::new(bistable());
    let start = rig.external(0.0, 20.0);
    // An input at 150 ms tops the potential back up, so firing continues past 200 ms (v1 dropped such input).
    let spikes = run_tonic(&mut rig, start.wakeup, ms(0.0), &[(150.0, 10.0)]);
    assert!(spikes.len() > 2, "{spikes:?}");
    assert_eq!(&spikes[..2], [100.0, 200.0]);
}

#[test]
fn a_bistable_integrator_starts_firing_again_after_it_has_rested() {
    let mut rig = Rig::new(bistable());
    let start = rig.external(0.0, 20.0);
    run_tonic(&mut rig, start.wakeup, ms(0.0), &[]);
    assert_eq!(rig.state.phase, Phase::Rest, "since 200 ms");
    // What is left of its relative refractoriness (a few thousandths of a mV here) is no more in its way than in any other
    // neuron's: a weak input doesn't start it, a strong one does.
    let weak = rig.external(600.0, 5.0);
    assert_eq!((weak.spike, rig.state.phase), (None, Phase::Rest));
    let strong = rig.external(700.0, 20.0);
    assert_eq!(strong.transition, Some(Transition::StartedTonic));
    assert_eq!(strong.membrane_mv, 15.0, "capped at the firing threshold");
    let spikes = run_tonic(&mut rig, strong.wakeup, ms(700.0), &[]);
    assert_eq!(spikes, [800.0, 900.0], "for as long as the first time");
}

#[test]
fn a_bistable_integrator_with_a_raised_threshold_needs_more_input() {
    // (As homeostasis raises it. Its potential is capped all the same.)
    let with = |mv: f64| {
        let mut rig = Rig::new(bistable());
        rig.state.h = -2.0;
        let out = rig.external(0.0, mv);
        (out.transition, rig.state.u)
    };
    assert_eq!(with(16.0), (None, 15.0));
    assert_eq!(with(18.0), (Some(Transition::StartedTonic), 15.0));
}

// ---------- resonators ----------

fn resonator(threshold: f64, damping_ms: f64) -> NeuronParams {
    NeuronParams {
        kind: NeuronKind::MonostableResonator(Resonance {
            frequency_hz: 50.0, // period 20 ms
            damping_ms,
        }),
        ..NeuronParams::monostable_integrator(threshold)
    }
}

#[test]
fn a_resonator_fires_for_inputs_in_phase_but_not_out_of_phase() {
    // One period later the first pulse has decayed to 6·e^(−20/50) = 4.02 mV, in phase: 4.02 + 6 ≥ 10.
    let mut in_phase = Rig::new(resonator(10.0, 50.0));
    in_phase.external(0.0, 6.0);
    assert!(in_phase.external(20.0, 6.0).spike.is_some());
    // Half a period later the oscillation is at −6·e^(−10/50) = −4.9 mV: the second pulse cancels it.
    let mut out_of_phase = Rig::new(resonator(10.0, 50.0));
    out_of_phase.external(0.0, 6.0);
    let out = out_of_phase.external(10.0, 6.0);
    assert!(out.spike.is_none());
    assert!((out.membrane_mv - (6.0 - 6.0 * (-0.2f64).exp())).abs() < 1e-9);
    assert_eq!(out.wakeup, Wakeup::Cancel, "too small to reach the threshold later");
}

#[test]
fn a_resonator_predicts_and_fires_at_a_later_threshold_crossing() {
    // 11 mV at 0 ms; three-quarters of a period later the oscillation sits at y = 0, x = +10.67 mV, so a 6 mV
    // pulse leaves it rising toward an amplitude of about 12.2 mV, above the 12 mV threshold.
    let mut rig = Rig::new(resonator(12.0, 500.0));
    rig.external(0.0, 11.0);
    let out = rig.external(15.0, 6.0);
    assert!(out.spike.is_none());
    let Wakeup::In(delay) = out.wakeup else {
        panic!("expected a predicted crossing, got {:?}", out.wakeup);
    };
    assert!(delay < SimDuration::from_millis(5), "within a quarter period: {delay}");
    // Just before the predicted time it's below threshold; at the predicted time it fires.
    let mut early = Rig::new(resonator(12.0, 500.0));
    early.external(0.0, 11.0);
    early.external(15.0, 6.0);
    let before = early.wakeup(ms(15.0) + delay - SimDuration::from_micros(1));
    assert!(before.spike.is_none());
    assert!(rig.wakeup(ms(15.0) + delay).spike.is_some());
}

fn bistable_resonator() -> NeuronParams {
    NeuronParams {
        kind: NeuronKind::BistableResonator {
            resonance: Resonance {
                frequency_hz: 50.0,
                damping_ms: 50.0,
            },
            cycle_mv: 12.0,
            separatrix_mv: 6.0,
        },
        ..NeuronParams::monostable_integrator(10.0)
    }
}

#[test]
fn a_bistable_resonator_fires_at_its_resonant_frequency() {
    let mut rig = Rig::new(bistable_resonator());
    let start = rig.external(0.0, 12.0);
    assert_eq!(start.transition, Some(Transition::StartedTonic));
    assert_eq!(start.wakeup, Wakeup::In(SimDuration::from_millis(20)));
    for k in 1..=5 {
        let out = rig.wakeup(ms(20.0 * k as f64));
        assert!(out.spike.is_some());
        assert_eq!(out.wakeup, Wakeup::In(SimDuration::from_millis(20)));
    }
    assert_eq!(rig.state.spikes, 6);
}

#[test]
fn only_a_well_timed_pulse_switches_a_bistable_resonator_off() {
    // At the peak of the cycle (y = 12) an −8 mV pulse leaves radius 4 < 6: back to rest.
    let mut at_peak = Rig::new(bistable_resonator());
    at_peak.external(0.0, 12.0);
    at_peak.wakeup(ms(20.0));
    let off = at_peak.external(20.0, -8.0);
    assert_eq!(off.transition, Some(Transition::Rested));
    assert_eq!(at_peak.state.phase, Phase::Rest);

    // Half a cycle later (y = −12) the same pulse leaves radius 20: it stays on the cycle, phase shifted.
    let mut at_trough = Rig::new(bistable_resonator());
    at_trough.external(0.0, 12.0);
    at_trough.wakeup(ms(20.0));
    let on = at_trough.external(30.0, -8.0);
    assert_eq!(on.transition, None);
    assert_eq!(at_trough.state.phase, Phase::Tonic);
    assert!(matches!(on.wakeup, Wakeup::In(_)));
}

// ---------- noise and determinism ----------

#[test]
fn noise_is_reproducible_and_absent_when_zero() {
    let noisy = NeuronParams {
        noise_mv: 0.5,
        ..NeuronParams::monostable_integrator(100.0)
    };
    let run = |params: &NeuronParams, seed| {
        let mut rig = Rig::new(params.clone());
        rig.rng = Xoshiro256PlusPlus::seed_from_u64(seed);
        (0..50)
            .map(|i| rig.external(i as f64 * 5.0, 1.0).membrane_mv)
            .collect::<Vec<_>>()
    };
    assert_eq!(run(&noisy, 1), run(&noisy, 1));
    assert_ne!(run(&noisy, 1), run(&noisy, 2));
    let quiet = NeuronParams::monostable_integrator(100.0);
    assert_eq!(
        run(&quiet, 1),
        run(&quiet, 2),
        "no noise: the random stream doesn't matter"
    );
}

#[test]
fn noise_never_takes_away_input_arriving_at_rest() {
    // A quiet neuron sits at its floor (the resting potential): noise gathered while quiet can raise it but not
    // push it below, so it never cancels input. (It used to: the floor was applied after adding the input, and
    // after 250 quiet ms the noise is ~8 mV either way here; a ring network lost spikes to it and stopped.)
    let noisy = NeuronParams {
        noise_mv: 0.5,
        ..NeuronParams::monostable_integrator(100.0)
    };
    let mut lowest = f64::MAX;
    for seed in 0..200 {
        let mut rig = Rig::new(noisy.clone());
        rig.rng = Xoshiro256PlusPlus::seed_from_u64(seed);
        lowest = lowest.min(rig.external(250.0, 3.0).membrane_mv);
    }
    assert!(lowest >= 3.0 - 1e-9, "input was lost to noise: {lowest} mV");
}

/// Hebbian synapses (potentiation only) with synaptic normalization and limits [0, 2].
fn normalized_stdp() -> SynapseParams {
    SynapseParams {
        learning: LearningRule::HardLimit(ExponentialStdp {
            inhibition_amplitude: 0.0,
            inhibition_period_ms: 10.0,
            excitation_amplitude: 0.2,
            excitation_period_ms: 10.0,
        }),
        limit: spikes_model::WeightLimit::Bounded { lower: 0.0, upper: 2.0 },
        normalize: true,
        ..SynapseParams::fixed()
    }
}

/// Fires the rig after a signal on synapse 0: synapse 0 is potentiated, then the spike normalizes.
fn potentiate_and_fire(rig: &mut Rig) {
    rig.input(1.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    let out = rig.input(2.0, Input::External { mv: 50.0 });
    assert!(out.spike.is_some());
}

fn normalized_total(rig: &Rig) -> f64 {
    rig.synapses
        .iter()
        .filter(|s| rig.synapse_params[usize::from(s.params)].normalize)
        .map(|s| f64::from(s.weight))
        .sum()
}

#[test]
fn normalization_takes_a_potentiated_synapse_s_gain_from_the_others() {
    let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
    rig.synapse_params = vec![normalized_stdp(), SynapseParams::fixed()];
    rig.synapses = (0..4).map(|_| Synapse::new(0.5, 0.5, Sign::Excitatory, 0)).collect();
    rig.synapses.push(Synapse::new(0.5, 0.5, Sign::Excitatory, 1)); // not normalized
    potentiate_and_fire(&mut rig);
    // Δw = 0.2·e^(−1/10) on synapse 0, then every normalized synapse gives back a quarter of it.
    let dw = 0.2 * (-0.1f64).exp();
    let w: Vec<f64> = rig.synapses.iter().map(|s| f64::from(s.weight)).collect();
    assert!((w[0] - (0.5 + dw - dw / 4.0)).abs() < 1e-6, "{w:?}");
    for &x in &w[1..4] {
        assert!((x - (0.5 - dw / 4.0)).abs() < 1e-6, "{w:?}");
    }
    assert_eq!(w[4], 0.5, "a synapse without normalize is left alone");
    assert!((normalized_total(&rig) - 2.0).abs() < 1e-5);
    // One change for the potentiation, then one per normalized synapse (synapse 0 twice).
    assert_eq!(rig.changes.len(), 5);
}

#[test]
fn normalization_stops_at_the_limits_and_shares_out_the_rest() {
    let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
    rig.synapse_params = vec![normalized_stdp()];
    // Total equilibrium 2.0; synapse 1 is almost at the lower limit, so it can give back only 0.01.
    rig.synapses = vec![
        Synapse::new(0.99, 0.5, Sign::Excitatory, 0),
        Synapse::new(0.01, 0.5, Sign::Excitatory, 0),
        Synapse::new(0.5, 0.5, Sign::Excitatory, 0),
        Synapse::new(0.5, 0.5, Sign::Excitatory, 0),
    ];
    potentiate_and_fire(&mut rig);
    let w: Vec<f32> = rig.synapses.iter().map(|s| s.weight).collect();
    assert_eq!(w[1], 0.0, "stopped at the lower limit: {w:?}");
    assert!(w.iter().all(|&x| (0.0..=2.0).contains(&x)));
    assert!((normalized_total(&rig) - 2.0).abs() < 1e-5, "{w:?}");
    assert!((w[2] - w[3]).abs() < 1e-7, "the others share the rest equally");
}

#[test]
fn normalization_does_nothing_while_the_total_is_at_its_equilibrium() {
    let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
    rig.synapse_params = vec![SynapseParams {
        normalize: true,
        ..SynapseParams::fixed()
    }];
    rig.synapses = (0..3)
        .map(|i| Synapse::new(0.2 * f64::from(i + 1), 0.2 * f64::from(i + 1), Sign::Excitatory, 0))
        .collect();
    assert!(rig.input(1.0, Input::External { mv: 50.0 }).spike.is_some());
    assert!(rig.changes.is_empty());
}

// ---------- synaptic scaling ----------

fn scaled(upper: f64) -> SynapseParams {
    SynapseParams {
        scaling: Some(spikes_model::Scaling {
            target_hz: 5.0,
            time_ms: 10_000.0,
        }),
        limit: spikes_model::WeightLimit::Bounded { lower: 0.0, upper },
        ..SynapseParams::fixed()
    }
}

#[test]
fn scaling_strengthens_the_synapses_of_a_silent_neuron_up_to_the_limit() {
    let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
    rig.synapse_params = vec![scaled(2.0)];
    rig.synapses = vec![Synapse::new(0.5, 0.5, Sign::Excitatory, 0)];
    // However often the synapse is updated, it has grown by e^(t/T).
    for t in [10.0, 3_000.0, 5_000.0] {
        rig.input(t, Input::Synaptic { synapse: 0, mv: 0.1 });
    }
    assert!((f64::from(rig.synapses[0].weight) - 0.5 * 0.5f64.exp()).abs() < 1e-5);
    assert!(!rig.changes.is_empty(), "the changes are reported");
    rig.input(60_000.0, Input::Synaptic { synapse: 0, mv: 0.1 });
    assert_eq!(rig.synapses[0].weight, 2.0);
}

#[test]
fn scaling_balances_at_the_target_rate_and_keeps_the_weights_ratios() {
    let run = |period_ms: f64| {
        let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
        rig.synapse_params = vec![scaled(100.0), SynapseParams::fixed()];
        rig.synapses = vec![
            Synapse::new(0.5, 0.5, Sign::Excitatory, 0),
            Synapse::new(1.0, 1.0, Sign::Excitatory, 0),
            Synapse::new(0.5, 0.5, Sign::Excitatory, 1),
        ];
        for k in 1..=100 {
            let out = rig.input(period_ms * f64::from(k), Input::External { mv: 50.0 });
            assert!(out.spike.is_some());
        }
        let w: Vec<f64> = rig.synapses.iter().map(|s| f64::from(s.weight)).collect();
        assert!((w[1] / w[0] - 2.0).abs() < 1e-4, "{w:?}");
        assert_eq!(w[2], 0.5, "a synapse without scaling is left alone");
        w[0]
    };
    assert!((run(200.0) - 0.5).abs() < 1e-4, "5 Hz: in balance");
    // 10 s at twice the target: down by a factor e. 40 s at half of it: up by e^(4·½).
    assert!((run(100.0) - 0.5 * (-1f64).exp()).abs() < 1e-4);
    assert!((run(400.0) - 0.5 * 2f64.exp()).abs() < 1e-3);
}

// ---------- slow currents and adaptation ----------

fn slow_rig(weight: f64, gate: Option<spikes_model::VoltageGate>) -> Rig {
    let mut params = NeuronParams::monostable_integrator(10.0);
    params.decay_ms = 20.0;
    params.refractory_ms = 2.0;
    let mut rig = Rig::new(params);
    rig.synapse_params[0].current = Some(spikes_model::SynapticCurrent {
        tau_ms: 100.0,
        gate,
        ratio: None,
    });
    rig.synapses[0] = Synapse::new(weight, weight, Sign::Excitatory, 0);
    rig
}

/// `κ(t)` for τm = 20 ms, τs = 100 ms: the potential from a current of 1 mV/ms.
fn kappa(t: f64) -> f64 {
    ((-t / 100.0).exp() - (-t / 20.0).exp()) / (1.0 / 20.0 - 1.0 / 100.0)
}

#[test]
fn a_slow_synapse_fires_the_neuron_later_through_a_wakeup() {
    // Weight 100 as a current of 100 mV / 100 ms = 1 mV/ms: the potential is κ(t), which reaches 10 mV before its
    // peak (13.4 mV at about 40 ms). A jump of 100 mV would fire at once; the slow synapse asks to be woken then.
    let mut rig = slow_rig(100.0, None);
    let out = rig.input(0.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!(out.spike.is_none());
    let expected = (1..400_000)
        .map(|i| f64::from(i) * 1e-4)
        .find(|&t| kappa(t) >= 10.0)
        .unwrap();
    let Wakeup::In(after) = out.wakeup else {
        panic!("expected a wake-up, got {:?}", out.wakeup)
    };
    assert!(
        (after.as_millis_f64() - expected).abs() < 0.01,
        "{} against {expected}",
        after.as_millis_f64()
    );
    let fired = rig.wakeup(SimTime::from_start(after));
    assert!(fired.spike.is_some());
}

#[test]
fn a_weak_slow_input_rises_and_falls_without_firing() {
    let mut rig = slow_rig(50.0, None);
    let out = rig.input(0.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!(out.spike.is_none());
    assert_eq!(out.wakeup, Wakeup::Cancel);
    // 40 ms later the potential is κ(40)/2 (an external 0 mV input reads it).
    let at40 = rig.external(40.0, 0.0);
    assert!(
        (at40.membrane_mv - kappa(40.0) / 2.0).abs() < 1e-9,
        "{}",
        at40.membrane_mv
    );
}

#[test]
fn a_synapse_can_be_fast_and_slow_at_once() {
    // A jump of 2 mV, and a current with 10 times that charge: 20 mV over 100 ms.
    let mut rig = slow_rig(2.0, None);
    rig.synapse_params[0].current.as_mut().unwrap().ratio = Some(10.0);
    let out = rig.input(0.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!((out.membrane_mv - 2.0).abs() < 1e-9, "{}", out.membrane_mv);
    let at40 = rig.external(40.0, 0.0).membrane_mv;
    let expected = 2.0 * (-2.0f64).exp() + 0.2 * kappa(40.0);
    assert!((at40 - expected).abs() < 1e-9, "{at40} against {expected}");
}

#[test]
fn a_voltage_gated_slow_synapse_adds_most_to_a_depolarized_neuron() {
    let gate = Some(spikes_model::VoltageGate {
        half_mv: 5.0,
        slope_mv: 1.0,
    });
    let read = |depolarize: f64| {
        let mut rig = slow_rig(50.0, gate);
        rig.external(0.0, depolarize);
        rig.input(1.0, Input::Synaptic { synapse: 0, mv: 1.0 });
        let without = depolarize * (-41.0f64 / 20.0).exp();
        rig.external(41.0, 0.0).membrane_mv - without
    };
    let (rest, depolarized) = (read(0.0), read(8.0));
    // Gate at 0 mV: 1/(1 + e^5) ≈ 0.0067; at 8·e^(−1/20) ≈ 7.6 mV: ≈ 0.93.
    assert!((depolarized - 0.5 * kappa(40.0) * 0.931).abs() < 0.01, "{depolarized}");
    assert!(depolarized > 100.0 * rest, "{rest} {depolarized}");
}

#[test]
fn adaptation_slows_firing_under_steady_drive() {
    let spikes = |adaptation: Option<spikes_model::Adaptation>| {
        let mut params = NeuronParams::monostable_integrator(10.0);
        params.decay_ms = 20.0;
        params.refractory_ms = 2.0;
        params.adaptation = adaptation;
        let mut rig = Rig::new(params);
        (0..200)
            .filter_map(|i| {
                let t = f64::from(i) * 2.5;
                rig.external(t, 2.0).spike.map(|_| t)
            })
            .collect::<Vec<_>>()
    };
    let plain = spikes(None);
    let adapted = spikes(Some(spikes_model::Adaptation {
        amount_mv: 10.0,
        tau_ms: 100.0,
    }));
    assert!(
        adapted.len() < plain.len() * 3 / 4,
        "{} against {}",
        adapted.len(),
        plain.len()
    );
    // Without adaptation the intervals are regular; with it they lengthen.
    let interval = |s: &[f64], k: usize| s[k + 1] - s[k];
    assert_eq!(interval(&plain, 0), interval(&plain, plain.len() - 2));
    assert!(interval(&adapted, adapted.len() - 2) > interval(&adapted, 0));
}

#[test]
fn threshold_adaptation_raises_the_threshold_and_the_wakeup_follows_its_decay() {
    // No leak: a 12 mV potential stays put. The spike at 0 raises the threshold by 5 mV, decaying with 50 ms; at
    // 30 ms the rise is 5·e^(−0.6) ≈ 2.74 mV, so 12 < 12.74 and it doesn't fire, but it will once the rise is
    // below 2 mV: 50·ln(5/2) = 45.8 ms after the spike.
    let params = NeuronParams {
        decay_ms: f64::INFINITY,
        rise_ms: 0.0,
        base_refractoriness: 0.0,
        threshold_adaptation: Some(spikes_model::Adaptation {
            amount_mv: 5.0,
            tau_ms: 50.0,
        }),
        ..NeuronParams::monostable_integrator(10.0)
    };
    let mut rig = Rig::new(params);
    assert!(rig.external(0.0, 20.0).spike.is_some());
    assert!((rig.state.theta - 5.0).abs() < 1e-12);
    let out = rig.external(30.0, 12.0);
    assert!(out.spike.is_none());
    let Wakeup::In(delay) = out.wakeup else {
        panic!("expected a predicted crossing, got {:?}", out.wakeup);
    };
    let at = 30.0 + delay.as_millis_f64();
    assert!((at - 50.0 * 2.5f64.ln()).abs() < 1e-3, "{at}");
    assert!(rig.wakeup(ms(at)).spike.is_some());
    assert!((rig.state.theta - 7.0).abs() < 1e-3, "2 mV left, plus 5");
}

/// A cortical-style membrane: rest at −65 mV, threshold −50 mV, reset −70 mV, floor −90 mV, reversals 0 and −70 mV.
fn conductance_like() -> NeuronParams {
    NeuronParams {
        decay_ms: 20.0,
        refractory_ms: 2.0,
        base_refractoriness: 0.0,
        rise_ms: 0.0,
        min_potential_mv: -90.0,
        leak_mv: Some(-65.0),
        reset_mv: Some(-70.0),
        excitatory_reversal_mv: Some(0.0),
        inhibitory_reversal_mv: Some(-70.0),
        ..NeuronParams::monostable_integrator(-50.0)
    }
}

#[test]
fn the_membrane_relaxes_to_its_leak_reversal_and_resets_to_its_reset_potential() {
    let mut rig = Rig::new(conductance_like());
    assert_eq!(rig.state.u, -65.0, "starts at rest");
    // An external 10 mV (not synaptic: no driving force) at 0, then 20 ms later it has relaxed by e^(−1).
    rig.external(0.0, 10.0);
    let out = rig.external(20.0, 0.0);
    assert!(
        (out.membrane_mv - (-65.0 + 10.0 * (-1.0f64).exp())).abs() < 1e-9,
        "{}",
        out.membrane_mv
    );
    // Over threshold: a spike, then the reset potential.
    assert!(rig.external(30.0, 20.0).spike.is_some());
    assert_eq!(rig.state.u, -70.0);
}

#[test]
fn a_refractory_neuron_stays_at_its_reset_potential() {
    // Each spike brings an adaptation current of 80 mV that fades with 40 ms, so it is pulled down by 2 mV/ms at first.
    let mut rig = Rig::new(NeuronParams {
        adaptation: Some(spikes_model::Adaptation {
            amount_mv: 80.0,
            tau_ms: 40.0,
        }),
        inhibitory_reversal_mv: Some(-80.0),
        ..conductance_like()
    });
    let refractory = rig.params.refractory_ms;
    let (leak, reset) = (rig.params.leak(), rig.params.reset());
    rig.synapses[0].sign = Sign::Inhibitory;
    rig.synapse_params[0].current = Some(spikes_model::SynapticCurrent {
        tau_ms: 6.0,
        gate: None,
        ratio: None,
    });
    assert!(rig.external(0.0, 100.0).spike.is_some());

    // An inhibitory signal of 1 mV that comes meanwhile pulls from there, not from where the current would have it.
    let at = 0.75 * refractory;
    rig.input(at, Input::Synaptic { synapse: 0, mv: 1.0 });
    let inhibition = rig.state.currents.iter().find(|c| c.tau_ms == 6.0).unwrap().level;
    let expected = rig.params.synaptic_jump(-1.0, reset) / 6.0;
    assert!((inhibition - expected).abs() < 1e-12, "{inhibition} {expected}");

    // And from there it goes on, only when the period ends.
    let (tau_m, free) = (rig.params.decay_ms, 3.0);
    let out = rig.external(refractory + free, 0.0);
    let adds = |level: f64, tau: f64, since: f64| {
        let flows = |t: f64| (-t / tau).exp();
        level * flows(since) * (flows(free) - (-free / tau_m).exp()) / (1.0 / tau_m - 1.0 / tau)
    };
    let expected = leak
        + (reset - leak) * (-free / tau_m).exp()
        + adds(-80.0 / 40.0, 40.0, refractory)
        + adds(inhibition, 6.0, refractory - at);
    assert!(
        (out.membrane_mv - expected).abs() < 1e-9,
        "{} {expected}",
        out.membrane_mv
    );
}

#[test]
fn a_neuron_is_looked_at_again_when_its_refractory_period_ends() {
    // It fires while a slow current raises it and a stronger quick one lowers it. As of then they wouldn't carry it over
    // the threshold again, but by the end of its refractory period the quick one has faded: they do from there, with or
    // without relative refractoriness.
    for base_refractoriness in [0.0, 0.08] {
        let mut rig = Rig::new(NeuronParams {
            refractory_ms: 10.0,
            base_refractoriness,
            ..conductance_like()
        });
        let current = |level, tau_ms| spikes_model::currents::Current {
            level,
            tau_ms,
            gate: None,
        };
        rig.state.currents = vec![current(1.4, 100.0), current(-30.0, 2.0)];
        let mut out = rig.external(0.0, 100.0);
        assert!(out.spike.is_some());
        let (mut now, mut looks) = (ms(0.0), 0);
        loop {
            let Wakeup::In(after) = out.wakeup else {
                panic!("expected a wake-up, got {:?}", out.wakeup)
            };
            now = now.saturating_add(after);
            out = rig.wakeup(now);
            looks += 1;
            if out.spike.is_some() {
                break;
            }
            assert!(looks < 10);
        }
        assert!(now > ms(30.0) && now < ms(50.0), "{now:?}");
    }
}

#[test]
fn reversal_potentials_scale_synaptic_input_by_the_driving_force() {
    let p = conductance_like();
    // At rest, a synaptic input moves the potential by its weight.
    assert_eq!(p.synaptic_jump(10.0, -65.0), 10.0);
    assert_eq!(p.synaptic_jump(-4.0, -65.0), -4.0);
    // Excitation shrinks toward E_e = 0: at −32.5 mV, half the driving force.
    assert!((p.synaptic_jump(10.0, -32.5) - 5.0).abs() < 1e-12);
    // Inhibition does nothing at E_i, and depolarizes below it (shunting, reversed).
    assert_eq!(p.synaptic_jump(-4.0, -70.0), 0.0);
    assert!(p.synaptic_jump(-4.0, -80.0) > 0.0);
    // A pulse can't carry the potential past the reversal.
    assert_eq!(p.synaptic_jump(-20.0, -65.0), -5.0);
    // Through a synapse, at rest, the jump is the weight; at the inhibitory reversal, inhibition is lost.
    let mut rig = Rig::new(p);
    rig.synapses = vec![Synapse::new(4.0, 4.0, Sign::Inhibitory, 0)];
    let out = rig.input(1.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!((out.membrane_mv - (-69.0)).abs() < 1e-9, "{}", out.membrane_mv);
    let out = rig.input(1.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!(
        (out.membrane_mv - (-69.0 - 1.0 * 4.0 / 5.0)).abs() < 1e-9,
        "{}",
        out.membrane_mv
    );
}

#[test]
fn the_triplet_rule_pairs_every_spike_and_keeps_its_traces() {
    let t = spikes_model::TripletStdp {
        pair_potentiation: 0.01,
        triplet_potentiation: 0.02,
        depression: 0.03,
        potentiation_ms: 16.8,
        depression_ms: 33.7,
        triplet_ms: 114.0,
        sliding: None,
    };
    let mut rig = learning_rig();
    rig.synapse_params[0].learning = LearningRule::Triplet(t);
    rig.synapse_params[0].rule = 0;
    let delta = |c: &WeightChange| f64::from(c.after - c.before);
    // Pre at 0, post at 10: r₁ = e^(−10/16.8), o₂ = 0.
    rig.input(0.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!(rig.external(10.0, 20.0).spike.is_some());
    let up = rig.changes.pop().expect("potentiation");
    assert!((delta(&up) - 0.01 * (-10.0f64 / 16.8).exp()).abs() < 1e-6, "{up:?}");
    // Post again at 40: the same pre spike pairs again (all pairs), now with o₂ = e^(−30/114) from the first post.
    assert!(rig.external(40.0, 20.0).spike.is_some());
    let up = rig.changes.pop().expect("potentiation from the same pre spike");
    let expect = (-40.0f64 / 16.8).exp() * (0.01 + 0.02 * (-30.0f64 / 114.0).exp());
    assert!((delta(&up) - expect).abs() < 1e-6, "{up:?} vs {expect}");
    // Pre at 45: depressed by both post spikes, o₁ = e^(−35/33.7) + e^(−5/33.7).
    rig.changes.clear();
    rig.input(45.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    let down = rig.changes.pop().expect("depression");
    let o1 = (-35.0f64 / 33.7).exp() + (-5.0f64 / 33.7).exp();
    assert!((delta(&down) + 0.03 * o1).abs() < 1e-6, "{down:?}");
}

#[test]
fn multiplicative_normalization_scales_and_a_target_and_time_constant_are_honored() {
    // Multiplicative, to an explicit total of 3: weights 1, 0.5, 0.5 → total 2 (+ synapse 0's potentiation),
    // scaled by the same factor.
    let mut rig = Rig::new(NeuronParams::monostable_integrator(10.0));
    let mut p = normalized_stdp();
    p.normalization = spikes_model::Normalization {
        multiplicative: true,
        target: Some(3.0),
        time_ms: None,
    };
    rig.synapse_params = vec![p.clone()];
    rig.synapses = vec![
        Synapse::new(1.0, 1.0, Sign::Excitatory, 0),
        Synapse::new(0.5, 0.5, Sign::Excitatory, 0),
        Synapse::new(0.5, 0.5, Sign::Excitatory, 0),
    ];
    potentiate_and_fire(&mut rig);
    let dw = 0.2 * (-0.1f64).exp();
    let factor = 3.0 / (2.0 + dw);
    let w: Vec<f64> = rig.synapses.iter().map(|s| f64::from(s.weight)).collect();
    assert!((w[0] - (1.0 + dw) * factor).abs() < 1e-5, "{w:?}");
    assert!(
        (w[1] - 0.5 * factor).abs() < 1e-5 && (w[2] - 0.5 * factor).abs() < 1e-5,
        "{w:?}"
    );

    // With a time constant: the first spike normalizes fully (no previous spike); 100 ms later, with τ = 100 ms,
    // the total moves 1 − e^(−1) of the way back.
    let mut rig = Rig::new(NeuronParams {
        refractory_ms: 2.0,
        ..NeuronParams::monostable_integrator(10.0)
    });
    p.normalization = spikes_model::Normalization {
        multiplicative: false,
        target: None,
        time_ms: Some(100.0),
    };
    rig.synapse_params = vec![p];
    rig.synapses = (0..4).map(|_| Synapse::new(0.5, 0.5, Sign::Excitatory, 0)).collect();
    potentiate_and_fire(&mut rig);
    assert!((normalized_total(&rig) - 2.0).abs() < 1e-5);
    rig.input(101.0, Input::Synaptic { synapse: 0, mv: 1.0 });
    assert!(rig.input(102.0, Input::External { mv: 50.0 }).spike.is_some());
    let excess = (normalized_total(&rig) - 2.0) / dw;
    assert!((excess - (-1.0f64).exp()).abs() < 1e-4, "{excess}");
}
