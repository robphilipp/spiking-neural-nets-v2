//! Neuromodulation effects on single neurons.

use rand_core::SeedableRng;
use rand_xoshiro::Xoshiro256PlusPlus;
use spikes_model::modulation::{pulse_integral, pulse_level};
use spikes_model::{
    ExponentialStdp, InhibitoryStdp, Input, LearningRule, Model, Modulators, NeuronParams, NeuronState, Pulse,
    Receptor, Sign, Synapse, SynapseParams, Synapses, ThreeFactor, WeightChange,
};
use tempo_core::{SimDuration, SimTime};

fn ms(v: f64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis_f64(v))
}

/// One modulator (index 0) given as pulses.
struct Pulses {
    pulses: Vec<Pulse>,
    clearance_ms: f64,
}

impl Modulators for Pulses {
    fn level(&self, _: u16, t: SimTime) -> f64 {
        pulse_level(self.pulses.iter().copied(), self.clearance_ms, t)
    }
    fn decayed_integral(&self, _: u16, t0: SimTime, t1: SimTime, tau_ms: f64) -> f64 {
        pulse_integral(self.pulses.iter().copied(), self.clearance_ms, t0, t1, tau_ms)
    }
    fn clearance_ms(&self, _: u16) -> f64 {
        self.clearance_ms
    }
}

/// A unit pulse of modulator arriving at `at_ms`, cleared with τ = 100 ms.
fn pulse_at(at_ms: f64) -> Pulses {
    Pulses {
        pulses: vec![Pulse {
            arrival: ms(at_ms),
            amplitude: 1.0,
        }],
        clearance_ms: 100.0,
    }
}

struct Rig {
    params: NeuronParams,
    synapse_params: Vec<SynapseParams>,
    receptors: Vec<Receptor>,
    modulators: Pulses,
    state: NeuronState,
    synapses: Vec<Synapse>,
    rng: Xoshiro256PlusPlus,
    changes: Vec<WeightChange>,
}

impl Rig {
    /// Handles an event with the synapses stored as in a network, and only for it: what isn't kept would be lost.
    fn stored<T>(&mut self, handle: impl FnOnce(&mut Self, &mut Synapses) -> T) -> T {
        let gated = self.receptors.iter().any(|r| r.three_factor.is_some());
        let mut stored = Synapses::new(&self.synapse_params, gated, self.synapses.drain(..));
        let outcome = handle(self, &mut stored);
        self.synapses = stored.iter().collect();
        outcome
    }

    fn new(receptor: Receptor, modulators: Pulses) -> Self {
        let params = NeuronParams {
            decay_ms: f64::INFINITY,
            ..NeuronParams::monostable_integrator(10.0)
        };
        Self {
            state: NeuronState::at_rest(&params),
            params,
            synapse_params: vec![SynapseParams::fixed()],
            receptors: vec![receptor],
            modulators,
            synapses: vec![Synapse::new(1.0, 1.0, Sign::Excitatory, 0)],
            rng: Xoshiro256PlusPlus::seed_from_u64(1),
            changes: Vec::new(),
        }
    }

    fn modulation(&mut self, at_ms: f64) -> spikes_model::Outcome {
        self.stored(|rig, synapses| {
            let model = Model::new(&rig.params, &rig.synapse_params).with_modulation(&rig.receptors, &rig.modulators);
            model.on_modulation(&mut rig.state, synapses, ms(at_ms), &mut rig.rng, &mut rig.changes)
        })
    }

    fn input(&mut self, at_ms: f64, input: Input) -> spikes_model::Outcome {
        self.stored(|rig, synapses| {
            let model = Model::new(&rig.params, &rig.synapse_params).with_modulation(&rig.receptors, &rig.modulators);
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

    fn synaptic(&mut self, at_ms: f64, mv: f64) -> spikes_model::Outcome {
        self.input(at_ms, Input::Synaptic { synapse: 0, mv })
    }
}

#[test]
fn excitatory_gain_scales_synaptic_input() {
    // α_exc = 1 and c = 1: synaptic input doubles. External input is unaffected.
    let mut rig = Rig::new(
        Receptor {
            excitatory_gain: 1.0,
            ..Receptor::new(0)
        },
        pulse_at(0.0),
    );
    assert_eq!(rig.synaptic(0.0, 3.0).membrane_mv, 6.0);
    assert_eq!(rig.input(0.0, Input::External { mv: 1.0 }).membrane_mv, 7.0);
    // Before the modulator arrives there's no effect.
    let mut early = Rig::new(
        Receptor {
            excitatory_gain: 1.0,
            ..Receptor::new(0)
        },
        pulse_at(50.0),
    );
    assert_eq!(early.synaptic(10.0, 3.0).membrane_mv, 3.0);
}

#[test]
fn inhibitory_gain_can_silence_inhibition() {
    let mut rig = Rig::new(
        Receptor {
            inhibitory_gain: -1.0,
            ..Receptor::new(0)
        },
        pulse_at(0.0),
    );
    rig.synapses = vec![Synapse::new(2.0, 2.0, Sign::Inhibitory, 0)];
    rig.input(0.0, Input::External { mv: 5.0 });
    assert_eq!(
        rig.synaptic(0.0, 1.0).membrane_mv,
        5.0,
        "inhibition fully suppressed at c = 1"
    );
}

#[test]
fn threshold_modulation_lets_weaker_input_fire() {
    // α_θ = −0.5 at c = 1 halves the 10 mV threshold.
    let receptor = Receptor {
        threshold: -0.5,
        ..Receptor::new(0)
    };
    assert!(Rig::new(receptor, pulse_at(0.0)).synaptic(1.0, 6.0).spike.is_some());
    assert!(Rig::new(receptor, pulse_at(50.0)).synaptic(1.0, 6.0).spike.is_none());
}

#[test]
fn direct_potential_fires_a_resting_neuron_when_the_modulator_arrives() {
    let mut rig = Rig::new(
        Receptor {
            direct_mv: 4.0,
            ..Receptor::new(0)
        },
        pulse_at(20.0),
    );
    rig.input(0.0, Input::External { mv: 7.0 }); // 7 mV, below the 10 mV threshold
    assert!(rig.modulation(10.0).spike.is_none(), "nothing has arrived yet");
    let at_arrival = rig.modulation(20.0);
    assert!(at_arrival.spike.is_some(), "7 mV + 4 mV·c(=1) ≥ 10 mV");
}

fn stdp() -> SynapseParams {
    SynapseParams {
        learning: LearningRule::HardLimit(ExponentialStdp {
            inhibition_amplitude: 0.0,
            inhibition_period_ms: 10.0,
            excitation_amplitude: 0.02,
            excitation_period_ms: 10.0,
        }),
        ..SynapseParams::fixed()
    }
}

#[test]
fn plasticity_modulation_scales_stdp() {
    let mut rig = Rig::new(
        Receptor {
            plasticity: 2.0,
            ..Receptor::new(0)
        },
        pulse_at(0.0),
    );
    rig.synapse_params = vec![stdp()];
    rig.synaptic(1.0, 1.0);
    rig.input(1.0, Input::External { mv: 20.0 }); // fires with the synaptic signal 0 ms before
    let change = rig.changes.pop().unwrap();
    // Δw = 0.02·e⁰, times (1 + 2·c) with c = e^(−1/100) at 1 ms.
    let c = (-0.01f64).exp();
    assert!((f64::from(change.after - change.before) - 0.02 * (1.0 + 2.0 * c)).abs() < 1e-6);
}

#[test]
fn three_factor_learning_waits_for_the_modulator() {
    let receptor = Receptor {
        three_factor: Some(ThreeFactor {
            eligibility_ms: 500.0,
            rate: 2.0,
        }),
        ..Receptor::new(0)
    };
    // Pre-before-post pairing at 1 ms marks the synapse; dopamine arrives at 200 ms; the synapse's next signal
    // (at 400 ms) brings its weight up to date.
    let run = |modulators: Pulses| {
        let mut rig = Rig::new(receptor, modulators);
        rig.synapse_params = vec![stdp()];
        rig.synaptic(1.0, 1.0);
        rig.input(1.0, Input::External { mv: 20.0 });
        assert!(
            rig.changes.is_empty(),
            "STDP goes to the eligibility trace, not the weight"
        );
        assert!((f64::from(rig.synapses[0].eligibility) - 0.02).abs() < 1e-7);
        rig.synaptic(400.0, 0.0);
        f64::from(rig.synapses[0].weight) - 1.0
    };
    assert_eq!(
        run(Pulses {
            pulses: Vec::new(),
            clearance_ms: 100.0
        }),
        0.0,
        "no dopamine, no learning"
    );

    let dopamine = pulse_at(200.0);
    let integral = pulse_integral(dopamine.pulses.clone(), 100.0, ms(1.0), ms(400.0), 500.0);
    let expected = 2.0 * 0.02 * integral / 1e3;
    let got = run(dopamine);
    assert!(got > 0.0);
    assert!((got - expected).abs() < 1e-6, "{got} vs {expected}");
}

#[test]
fn a_gate_that_names_other_rules_leaves_inhibitory_stdp_alone() {
    // A gate that switches STDP off (gain −1 at concentration ≥ 1) is present throughout. It names rule 1 only;
    // the synapse's rule is 0.
    let mut rig = Rig::new(
        Receptor {
            plasticity: -1.0,
            rules: 0b10,
            ..Receptor::new(0)
        },
        pulse_at(0.0),
    );
    let rule = InhibitoryStdp {
        learning_rate: 0.1,
        time_ms: 20.0,
        target_rate_hz: 5.0,
    };
    rig.synapse_params = vec![SynapseParams {
        learning: LearningRule::Inhibitory(rule),
        ..SynapseParams::fixed()
    }];
    // Before the receiver has ever fired, a signal weakens the synapse by η·α.
    rig.synaptic(1.0, 1.0);
    let change = rig.changes.pop().expect("istdp learns while the gate is on");
    assert!((f64::from(change.after - change.before) + 0.1 * rule.offset()).abs() < 1e-6);
    // The receiver fires 1 ms after a second signal: strengthened by η·T0.
    rig.synaptic(10.0, 1.0);
    rig.changes.clear();
    rig.input(11.0, Input::External { mv: 20.0 });
    let change = rig.changes.pop().expect("potentiation at the receiver's spike");
    let t0 = (-1.0f64 / 20.0).exp() + (-10.0f64 / 20.0).exp();
    assert!(
        (f64::from(change.after - change.before) - 0.1 * t0).abs() < 1e-5,
        "{change:?}"
    );
}

#[test]
fn a_gate_without_rules_stops_inhibitory_stdp_too() {
    // Every rule is treated alike: istdp isn't exempt from a plasticity gate.
    let mut rig = Rig::new(
        Receptor {
            plasticity: -1.0,
            ..Receptor::new(0)
        },
        pulse_at(0.0),
    );
    rig.synapse_params = vec![SynapseParams {
        learning: LearningRule::Inhibitory(InhibitoryStdp {
            learning_rate: 0.1,
            time_ms: 20.0,
            target_rate_hz: 5.0,
        }),
        ..SynapseParams::fixed()
    }];
    rig.synaptic(1.0, 1.0);
    rig.synaptic(10.0, 1.0);
    rig.input(11.0, Input::External { mv: 20.0 });
    // Ungated, these come to about 0.02 + 0.02 + 0.16 (see above); the gate, still near full, keeps them small.
    let total: f32 = rig.changes.iter().map(|c| (c.after - c.before).abs()).sum();
    assert!(total < 0.2 * 0.2, "{:?}", rig.changes);
}
