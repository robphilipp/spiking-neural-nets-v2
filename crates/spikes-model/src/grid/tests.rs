//! A [`Grid`] against [`Model`]: the same neurons with the same signals, which come at the steps' beginnings, one at a time.

use rand::RngExt;
use rand_core::SeedableRng;
use rand_xoshiro::Xoshiro256PlusPlus;

use super::*;
use crate::currents::{Adaptation, SynapticCurrent};
use crate::intrinsic::IntrinsicParams;
use crate::neuron::Input;
use crate::stdp::{ExponentialStdp, InhibitoryStdp};
use crate::synapse::{Release, ShortTerm, Synapse, WeightLimit};

const STEP: SimDuration = SimDuration::from_micros(100);

fn at(step: u64) -> SimTime {
    SimTime::from_start(STEP * step)
}

/// As the cells of a cortex. (The refractory period is a little shorter than 2 ms: a grid's ends at a step's beginning, and
/// the exact one right after that.)
fn cell() -> NeuronParams {
    NeuronParams {
        threshold_mv: -50.0,
        refractory_ms: 1.999_999,
        base_refractoriness: 0.0,
        min_potential_mv: -90.0,
        decay_ms: 20.0,
        rise_ms: 0.0,
        leak_mv: Some(-70.0),
        reset_mv: Some(-60.0),
        excitatory_reversal_mv: Some(0.0),
        inhibitory_reversal_mv: Some(-80.0),
        ..NeuronParams::monostable_integrator(-50.0)
    }
}

fn bounded(learning: LearningRule, upper: f64) -> SynapseParams {
    SynapseParams {
        learning,
        limit: WeightLimit::Bounded { lower: 0.0, upper },
        ..SynapseParams::fixed()
    }
}

fn triplet() -> LearningRule {
    LearningRule::Triplet(TripletStdp {
        pair_potentiation: 0.005,
        triplet_potentiation: 0.02,
        depression: 0.017,
        potentiation_ms: 14.8507,
        depression_ms: 26.7854,
        triplet_ms: 114.0,
        sliding: Some((15.0, 1600.0)),
    })
}

fn inhibitory() -> LearningRule {
    LearningRule::Inhibitory(InhibitoryStdp {
        learning_rate: 0.033,
        time_ms: 20.0,
        target_rate_hz: 5.0,
    })
}

fn pairs() -> ExponentialStdp {
    ExponentialStdp {
        inhibition_amplitude: 0.02,
        inhibition_period_ms: 30.0,
        excitation_amplitude: 0.03,
        excitation_period_ms: 15.0,
    }
}

const NMDA: SynapticCurrent = SynapticCurrent {
    tau_ms: 81.0,
    gate: Some(VoltageGate {
        half_mv: -20.5,
        slope_mv: 16.1,
    }),
    ratio: Some(11.4),
};

const GABA: SynapticCurrent = SynapticCurrent {
    tau_ms: 6.0,
    gate: None,
    ratio: None,
};

/// A neuron with so many synapses of each of these kinds.
struct One {
    neuron: NeuronParams,
    table: Vec<SynapseParams>,
    synapses: Vec<(u16, Sign, f64)>,
}

impl One {
    fn new(neuron: NeuronParams, kinds: &[(SynapseParams, Sign, usize, f64)]) -> Self {
        let mut synapses = Vec::new();
        for (k, &(_, sign, count, weight)) in (0..).zip(kinds) {
            // (Of different weights.)
            synapses.extend((0..count).map(|i| (k, sign, weight * (0.5 + i as f64 / count as f64))));
        }
        let table = kinds.iter().map(|k| k.0.clone()).collect();
        Self {
            neuron,
            table,
            synapses,
        }
    }

    fn start(&self) -> (NeuronState, Synapses) {
        let all = self.synapses.iter().map(|&(k, sign, w)| Synapse::new(w, w, sign, k));
        (
            NeuronState::at_rest(&self.neuron),
            Synapses::new(&self.table, false, all),
        )
    }

    fn grid(&self) -> Grid {
        assert_eq!(why_not(&self.neuron, &[], STEP), None);
        assert!(self.table.iter().all(|p| why_not_synapse(p).is_none()));
        Grid::new(STEP, 1, vec![self.neuron.clone()], self.table.clone(), Vec::new())
    }

    fn grid_on_the_dot(&self) -> Grid {
        let mut grid = self.grid();
        grid.on_the_dot = true;
        grid
    }

    /// Takes it both ways through random signals, one in every so many steps, and compares the spikes, the potential at each
    /// step, and in the end the whole state. (Where the potential is so close to the threshold that rounding decides, the
    /// grid goes on from the exact state. That must be rare.)
    fn compare(&self, steps: u64, every: f64, extra: f64) -> usize {
        let (mut st, mut syns) = self.start();
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
        let model = Model::new(&self.neuron, &self.table);
        let mut grid = self.grid_on_the_dot();
        load(&mut grid, 0, &[(&st, &syns)]);
        let (mut spikes, mut close) = (0, 0);
        for step in 0..steps {
            let now = at(step);
            let needed = self.neuron.threshold_mv - st.excitability();
            let outcome = if rng.random::<f64>() < 1.0 / every {
                let input = if rng.random::<f64>() < extra {
                    grid.input_from_outside(0, 0, 1.5);
                    Input::External { mv: 1.5 }
                } else {
                    let synapse = rng.random_range(0..self.synapses.len() as u32);
                    grid.signal(0, synapse, 0);
                    Input::Synaptic { synapse, mv: 1.0 }
                };
                model.on_input(&mut st, &mut syns, now, input, &mut rng, &mut Vec::new())
            } else {
                // (So that the gates are taken from the potential at each step here, too.)
                model.on_modulation(&mut st, &mut syns, now, &mut rng, &mut Vec::new())
            };
            let spike = outcome.spike;
            let own = grid.step(0).to_vec();
            if own.len() != usize::from(spike.is_some()) {
                let below = if own.is_empty() { grid.potential(0) } else { st.u };
                let short = needed - below;
                assert!(
                    short.abs() < 2e-2,
                    "step {step}: {} {}, {needed}",
                    st.u,
                    grid.potential(0)
                );
                close += 1;
                load(&mut grid, step + 1, &[(&st, &syns)]);
                continue;
            }
            if let (Some(own), Some(rise)) = (own.first(), spike) {
                assert!(
                    (own.rise.as_millis_f64() - rise.as_millis_f64()).abs() < 2e-3,
                    "{own:?} {rise}"
                );
                spikes += 1;
            }
            let differs = (grid.potential(0) - st.u).abs();
            assert!(
                differs < 2e-3,
                "step {step}: {} {}, {:?}",
                st.u,
                grid.potential(0),
                st.last_fire
            );
        }
        assert!(close <= 1 + spikes / 50, "{close} of {spikes} spikes came too close");
        let (mut own, mut own_syns) = self.start();
        grid.give_back(0, &mut own, &mut own_syns);
        assert_eq!(
            (own.spikes, own.last_fire, own.last_event),
            (st.spikes, st.last_fire, st.last_event)
        );
        let near = |a: f64, b: f64, what: &str| {
            assert!((a - b).abs() < 1e-3 * (1.0 + a.abs()), "{what}: {a} {b}");
        };
        near(own.b, st.b, "b");
        near(own.h, st.h, "h");
        near(own.rate_hz, st.rate_hz, "rate");
        near(own.theta, st.theta, "threshold");
        for c in &st.currents {
            let same = own.currents.iter().find(|o| o.tau_ms == c.tau_ms && o.gate == c.gate);
            near(same.map_or(0.0, |c| c.level), c.level, "current");
        }
        for (a, b) in own.post.iter().zip(&st.post) {
            near(a.o1, b.o1, "o1");
            near(a.o2, b.o2, "o2");
            near(a.rate_hz, b.rate_hz, "averaged rate");
        }
        let table = &self.table;
        for (i, (mut a, mut b)) in own_syns.iter().zip(syns.iter()).enumerate() {
            let p = &table[usize::from(a.params)];
            for s in [&mut a, &mut b] {
                let growth = p
                    .scaling
                    .map_or(1.0, |x| x.growth((at(steps) - s.last).as_millis_f64()));
                s.advance(p, at(steps), &mut rng);
                s.weight = p.limit.apply(f64::from(s.weight) * growth) as f32;
            }
            near(f64::from(a.weight), f64::from(b.weight), &format!("weight {i}"));
            near(f64::from(a.facilitation), f64::from(b.facilitation), "facilitation");
            near(f64::from(a.depletion), f64::from(b.depletion), "depletion");
            near(f64::from(a.trace[0]), f64::from(b.trace[0]), "trace");
        }
        spikes
    }
}

fn load(grid: &mut Grid, next: u64, neurons: &[(&NeuronState, &Synapses)]) {
    grid.clear(next);
    neurons.iter().for_each(|(_, syns)| grid.announce(0, syns));
    grid.lay_out();
    (0..)
        .zip(neurons)
        .for_each(|(id, (st, syns))| grid.take_over(id, st, syns));
}

#[test]
fn an_integrator_is_the_same() {
    let fixed = (SynapseParams::fixed(), Sign::Excitatory, 40, 2.0);
    let against = (SynapseParams::fixed(), Sign::Inhibitory, 10, 1.0);
    let spikes = One::new(cell(), &[fixed.clone(), against.clone()]).compare(60_000, 2.0, 0.1);
    assert!(spikes > 100, "{spikes}");
    // As in the first version: no leak reversal and no driving force, a rise time, refractoriness, and learning
    // excitability.
    let old = NeuronParams {
        decay_ms: 30.0,
        refractory_ms: 4.950_001,
        base_refractoriness: 2.0,
        rise_ms: 2.0,
        intrinsic: IntrinsicParams {
            base_mv: 0.5,
            learning_mv: 0.05,
            decay_ms: 20_000.0,
            homeostasis: None,
            ceiling_mv: None,
        },
        ..NeuronParams::monostable_integrator(10.0)
    };
    let spikes = One::new(old, &[fixed, against]).compare(60_000, 6.0, 0.1);
    assert!(spikes > 100, "{spikes}");
}

#[test]
fn slow_currents_and_adaptation_are_the_same() {
    let neuron = NeuronParams {
        adaptation: Some(Adaptation {
            amount_mv: 13.0,
            tau_ms: 376.0,
        }),
        threshold_adaptation: Some(Adaptation {
            amount_mv: 1.5,
            tau_ms: 40.0,
        }),
        ..cell()
    };
    let slow = |current| SynapseParams {
        current: Some(current),
        ..bounded(LearningRule::None, 5.0)
    };
    // (With a weight of 8 mV, a signal brings more charge than would take the potential to its reversal.)
    let unbounded = SynapseParams {
        limit: WeightLimit::Unbounded,
        ..slow(NMDA)
    };
    for kinds in [
        vec![
            (slow(NMDA), Sign::Excitatory, 40, 1.0),
            (slow(GABA), Sign::Inhibitory, 10, 2.0),
        ],
        vec![
            (unbounded, Sign::Excitatory, 10, 8.0),
            (slow(GABA), Sign::Inhibitory, 20, 4.0),
        ],
    ] {
        let spikes = One::new(neuron.clone(), &kinds).compare(60_000, 3.0, 0.1);
        assert!(spikes > 50, "{spikes}");
    }
}

#[test]
fn learning_is_the_same() {
    let scaled = |p: SynapseParams, target_hz: f64| SynapseParams {
        scaling: Some(Scaling {
            target_hz,
            time_ms: 20_000.0,
        }),
        ..p
    };
    let short_term = SynapseParams {
        short_term: Some(ShortTerm {
            use_base: 0.3,
            facilitation_tau_ms: 60.0,
            recovery_tau_ms: 150.0,
        }),
        ..bounded(triplet(), 4.0)
    };
    let rule = |p: SynapseParams, rule: u16| SynapseParams { rule, ..p };
    let gaba = SynapseParams {
        current: Some(GABA),
        ..rule(bounded(inhibitory(), 30.0), 1)
    };
    let hard = rule(bounded(LearningRule::HardLimit(pairs()), 4.0), 2);
    let soft = rule(bounded(LearningRule::SoftLimit(pairs()), 4.0), 3);
    for kinds in [
        vec![
            (scaled(bounded(triplet(), 4.0), 9.0), Sign::Excitatory, 40, 1.5),
            (gaba, Sign::Inhibitory, 10, 2.0),
        ],
        vec![
            (hard.clone(), Sign::Excitatory, 37, 1.5),
            (short_term, Sign::Excitatory, 21, 2.0),
        ],
        vec![
            (scaled(soft, 20.0), Sign::Excitatory, 40, 1.5),
            (scaled(hard, 15.0), Sign::Excitatory, 3, 1.5),
        ],
    ] {
        let spikes = One::new(cell(), &kinds).compare(100_000, 2.5, 0.05);
        assert!(spikes > 100, "{spikes}");
    }
}

#[test]
fn homeostasis_is_the_same() {
    // Signals only, so that the spikes don't depend on when within a millisecond the offset is changed.
    let neuron = NeuronParams {
        intrinsic: IntrinsicParams {
            base_mv: 0.0,
            learning_mv: 0.0,
            decay_ms: f64::INFINITY,
            homeostasis: Some(Homeostasis {
                target_hz: 5.0,
                strength: 0.02,
                window_ms: 2000.0,
                min_mv: -10.0,
                max_mv: 10.0,
            }),
            ceiling_mv: None,
        },
        ..cell()
    };
    let fixed = (SynapseParams::fixed(), Sign::Excitatory, 40, 2.0);
    let one = One::new(neuron, &[fixed]);
    let (mut st, mut syns) = one.start();
    let model = Model::new(&one.neuron, &one.table);
    let mut grid = one.grid_on_the_dot();
    load(&mut grid, 0, &[(&st, &syns)]);
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
    let mut spikes = [0, 0];
    for step in 0..200_000 {
        if rng.random::<f64>() < 0.3 {
            let synapse = rng.random_range(0..40);
            grid.signal(0, synapse, 0);
            let input = Input::Synaptic { synapse, mv: 1.0 };
            let outcome = model.on_input(&mut st, &mut syns, at(step), input, &mut rng, &mut Vec::new());
            spikes[0] += usize::from(outcome.spike.is_some());
        }
        spikes[1] += grid.step(0).len();
    }
    model.bring_to(&mut st, at(199_999));
    let (mut own, mut own_syns) = one.start();
    grid.give_back(0, &mut own, &mut own_syns);
    assert!(
        spikes[0] > 100 && spikes[0].abs_diff(spikes[1]) * 100 < spikes[0],
        "{spikes:?}"
    );
    assert!((own.h - st.h).abs() < 0.02 && st.h.abs() > 1.0, "{} {}", own.h, st.h);
    assert!(
        (own.rate_hz - st.rate_hz).abs() < 0.05 * st.rate_hz,
        "{} {}",
        own.rate_hz,
        st.rate_hz
    );
}

/// With signals at any time, a grid can't give the same spikes, but it must give as many: also for cells that fire as fast
/// as they can.
#[test]
fn cells_fire_as_often_as_with_signals_at_their_own_times() {
    let current = |current| SynapseParams {
        current: Some(current),
        ..SynapseParams::fixed()
    };
    let jumps = |mv| (SynapseParams::fixed(), Sign::Excitatory, 100, mv);
    let inhibition = |mv| (SynapseParams::fixed(), Sign::Inhibitory, 25, mv);
    let slow = |mv| (current(NMDA), Sign::Excitatory, 100, mv);
    let gaba = |mv| (current(GABA), Sign::Inhibitory, 25, mv);
    let adapting = NeuronParams {
        adaptation: Some(Adaptation {
            amount_mv: 13.0,
            tau_ms: 376.0,
        }),
        ..cell()
    };
    let refractory = |refractory_ms| NeuronParams {
        refractory_ms,
        ..cell()
    };
    let interneuron = NeuronParams {
        decay_ms: 10.0,
        ..refractory(1.0)
    };
    // (Signals per ms, streams of the cell's own in Hz and mV, and how far off its rate may be in percent.)
    type Case = (
        &'static str,
        NeuronParams,
        Vec<(SynapseParams, Sign, usize, f64)>,
        f64,
        Vec<(f32, f32)>,
        f64,
    );
    let cases: Vec<Case> = vec![
        ("jumps", refractory(2.0), vec![jumps(0.5)], 25.0, vec![], 0.5),
        ("strong jumps", refractory(1.0), vec![jumps(1.0)], 60.0, vec![], 0.5),
        (
            "an odd refractory period",
            refractory(1.23),
            vec![jumps(1.0)],
            40.0,
            vec![],
            0.5,
        ),
        (
            "jumps both ways",
            refractory(2.0),
            vec![jumps(1.0), inhibition(0.5)],
            30.0,
            vec![],
            2.0,
        ),
        // (The threshold is looked at once a step: the grid misses that excitation carried a cell over it before
        // inhibition of the same step came.)
        (
            "strong jumps both ways",
            refractory(1.0),
            vec![jumps(1.5), inhibition(1.0)],
            25.0,
            vec![],
            5.0,
        ),
        (
            "slow inhibition",
            refractory(2.0),
            vec![jumps(1.0), gaba(1.0)],
            30.0,
            vec![],
            3.0,
        ),
        // (Within a step, the inhibition pulls as far down as the excitation pushes up.)
        (
            "excitation against slow inhibition",
            interneuron,
            vec![jumps(0.85), (current(GABA), Sign::Inhibitory, 10, 3.15)],
            40.0,
            vec![(2274.0, 0.34)],
            4.0,
        ),
        ("slow excitation", refractory(2.0), vec![slow(0.1)], 30.0, vec![], 1.5),
        (
            "adaptation",
            adapting.clone(),
            vec![jumps(0.01)],
            0.1,
            vec![(4000.0, 2.0)],
            1.0,
        ),
        (
            "input of its own",
            cell(),
            vec![jumps(0.01)],
            0.1,
            vec![(4000.0, 2.0)],
            1.5,
        ),
        (
            "everything",
            adapting,
            vec![slow(0.2), gaba(1.0)],
            20.0,
            vec![(2274.0, 0.34), (4000.0, 2.0)],
            2.5,
        ),
    ];
    const MS: f64 = 20_000.0;
    for (name, neuron, kinds, per_ms, streams, percent) in cases {
        let one = One::new(neuron, &kinds);
        let (mut st, mut syns) = one.start();
        for (seed, &(hz, mv)) in (77..).zip(&streams) {
            st.background.start(hz, mv, SimTime::ZERO, seed);
        }
        let mut grid = one.grid();
        load(&mut grid, 0, &[(&st, &syns)]);
        let model = Model {
            wakes: false,
            ..Model::new(&one.neuron, &one.table)
        };
        model.begin_background(&mut st, SimTime::ZERO);
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
        let (mut exact, mut own) = (0, 0);
        let (mut ms, mut step) = (0.0, 0);
        while ms < MS {
            ms -= (1.0 - rng.random::<f64>()).ln() / per_ms;
            let now = SimTime::from_nanos((ms * 1e6) as u64);
            while at(step + 1) <= now {
                own += grid.step(0).len();
                step += 1;
            }
            let synapse = rng.random_range(0..one.synapses.len() as u32);
            grid.signal(0, synapse, 0);
            while model
                .run_background(&mut st, &mut syns, now, &mut rng, &mut Vec::new())
                .is_some()
            {
                exact += 1;
            }
            let input = Input::Synaptic { synapse, mv: 1.0 };
            let outcome = model.on_input(&mut st, &mut syns, now, input, &mut rng, &mut Vec::new());
            exact += usize::from(outcome.spike.is_some());
        }
        let more = (own as f64 / exact as f64 - 1.0) * 100.0;
        println!("{name}: {exact} spikes, on the grid {own} ({more:+.2} %)");
        assert!(exact > 1000 && more.abs() < percent, "{name}: {exact} {own}");
    }
}

/// Many cells of a cortex, with everything that has chance in it.
fn cortex() -> One {
    let release = Release {
        facilitation_base: 0.0627734,
        facilitation_magnitude: 0.007,
        facilitation_tau_ms: 100.0,
        depletion_base: 10.0,
        depletion_magnitude: 1.0,
        depletion_tau_ms: 200.0,
    };
    let excitatory = SynapseParams {
        release: Some(release),
        current: Some(NMDA),
        ..bounded(triplet(), 3.9)
    };
    let gaba = SynapseParams {
        current: Some(GABA),
        ..bounded(inhibitory(), 30.0)
    };
    One::new(
        cell(),
        &[
            (excitatory, Sign::Excitatory, 50, 1.0),
            (gaba, Sign::Inhibitory, 14, 1.0),
        ],
    )
}

/// The signals of one step: neuron, synapse.
fn some_signals(rng: &mut Xoshiro256PlusPlus, neurons: u32) -> Vec<(u32, u32)> {
    let mut signals: Vec<_> = (0..60)
        .map(|_| (rng.random_range(0..neurons), rng.random_range(0..64)))
        .collect();
    signals.sort_unstable();
    signals.dedup();
    signals
}

/// The potential is the same as event by event, too, whatever rows a signal's jump and its charge are added up in.
#[test]
fn signals_bring_as_much_as_event_by_event() {
    const MS: u32 = 4_000;
    let step = SimDuration::from_micros(20);
    let never = NeuronParams {
        threshold_mv: 100.0,
        ..cell()
    };
    let current = |ratio| SynapticCurrent {
        tau_ms: 50.0,
        gate: None,
        ratio,
    };
    let kind = |ratio, upper| SynapseParams {
        current: Some(current(ratio)),
        ..bounded(LearningRule::None, upper)
    };
    for (what, params, mv) in [
        ("jumps", bounded(LearningRule::None, 1e6), 4.0),
        ("a current", kind(None, 1e6), 4.0),
        ("both, in one row", kind(Some(1.0), 10.0), 2.0),
        ("both, in two rows", kind(Some(1.0), 1e6), 2.0),
        ("mostly a current, in two rows", kind(Some(9.0), 1e6), 0.4),
    ] {
        let one = One::new(never.clone(), &[(params, Sign::Excitatory, 10, mv)]);
        let model = Model::new(&one.neuron, &one.table);
        let (mut st, mut syns) = one.start();
        let mut grid = Grid::new(step, 1, vec![one.neuron.clone()], one.table.clone(), Vec::new());
        load(&mut grid, 0, &[(&st, &syns)]);
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(5);
        let (mut ms, mut steps, mut off) = (0.0, 0, 0.0);
        for k in 1..=MS {
            let until = f64::from(k);
            loop {
                let next = ms - (1.0 - rng.random::<f64>()).ln() / 0.4;
                // (Without a memory, it can start afresh each ms.)
                ms = next.min(until);
                let now = SimTime::from_start(SimDuration::from_millis_f64(ms));
                while SimTime::from_start(step * (steps + 1)) <= now {
                    grid.step(0);
                    steps += 1;
                }
                let synapse = rng.random_range(0..10);
                let input = if next < until {
                    grid.signal(0, synapse, 0);
                    Input::Synaptic { synapse, mv: 1.0 }
                } else {
                    Input::External { mv: 0.0 }
                };
                model.on_input(&mut st, &mut syns, now, input, &mut rng, &mut Vec::new());
                if next >= until {
                    break;
                }
            }
            off += (grid.potential(0) - st.u) / f64::from(MS);
        }
        assert!(st.u > -60.0, "{what}: {}", st.u);
        assert!(off.abs() < 0.03, "{what}: {off}");
    }
}

#[test]
fn release_is_as_likely_as_it_should_be() {
    let one = cortex();
    const N: u32 = 100;
    let start = one.start();
    let all: Vec<_> = (0..N).map(|_| (&start.0, &start.1)).collect();
    let mut grid = one.grid();
    load(&mut grid, 0, &all);
    let mut exact: Vec<Synapses> = (0..N).map(|_| start.1.clone()).collect();
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(9);
    let (mut released, mut signals) = (0.0, 0);
    // (Counted by what is used up: it has 200 ms to come back.)
    for step in 0..20_000u64 {
        for (neuron, synapse) in some_signals(&mut rng, N) {
            if synapse < 50 {
                grid.signal(neuron, synapse, 0);
                let mut s = exact[neuron as usize].get(synapse).unwrap();
                released += f64::from(u8::from(s.arrive(&one.table[0], at(step), &mut rng)));
                exact[neuron as usize].set(synapse, &s);
                signals += 1;
            }
        }
        grid.step(0);
    }
    let end = at(20_000);
    let used = |all: &[Synapses]| -> f64 {
        let mut sum = 0.0;
        for s in all.iter().flat_map(|s| s.iter().take(50)) {
            sum += f64::from(s.depletion) * decay((end - s.last).as_millis_f64(), 200.0);
        }
        sum
    };
    let mut own = Vec::new();
    for n in 0..N {
        let (mut st, mut syns) = one.start();
        grid.give_back(n, &mut st, &mut syns);
        own.push(syns);
    }
    let (a, b) = (used(&own), used(&exact));
    assert!(signals > 100_000 && released > 0.3 * f64::from(signals));
    assert!((a / b - 1.0).abs() < 0.03, "{a} {b}");
}

/// The spikes of a run (at which step, which cell), and how each cell and its connections are at the end.
type Outcome = (Vec<(u64, u32)>, Vec<(NeuronState, Synapses)>);

/// Takes neurons through random signals. Returns the spikes, and the states in the end. `order`: in which their numbers are
/// in the grids that share them; `looks`: the steps after which all states are given back and taken over again.
fn run(one: &One, order: &[Vec<u32>], looks: &[u64]) -> Outcome {
    const N: u32 = 90;
    let mut all: Vec<(NeuronState, Synapses)> = (0..N).map(|_| one.start()).collect();
    for (st, _) in &mut all {
        st.background.start(2000.0, 0.5, SimTime::ZERO, 1);
    }
    let mut grids: Vec<Grid> = order.iter().map(|_| one.grid()).collect();
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(9);
    let mut spikes = Vec::new();
    let mut coming = Vec::new();
    for step in 0..6000 {
        if step == 0 || looks.contains(&step) {
            for (grid, order) in grids.iter_mut().zip(order) {
                if step > 0 {
                    for (own, &n) in (0..).zip(order) {
                        let (st, syns) = &mut all[n as usize];
                        grid.give_back(own, st, syns);
                    }
                }
                grid.clear(step);
                order.iter().for_each(|&n| grid.announce(0, &all[n as usize].1));
                grid.lay_out();
                for &n in order {
                    grid.take_over(1000 + u64::from(n), &all[n as usize].0, &all[n as usize].1);
                }
            }
            coming.clear();
        }
        coming.extend(some_signals(&mut rng, N));
        for (grid, order) in grids.iter_mut().zip(order) {
            for (own, &n) in (0..).zip(order) {
                for &(_, synapse) in coming.iter().filter(|s| s.0 == n) {
                    grid.signal(own, synapse, 0);
                }
                if step == 777 && n % 7 == 0 {
                    grid.end_background(own, 0, 2000.0, 0.5);
                    grid.start_background(own, 0, 3000.0, 0.6);
                }
                if step == 800 && n % 5 == 0 {
                    grid.input_from_outside(own, 0, 20.0);
                }
            }
            spikes.extend(grid.step(0).iter().map(|s| (step, order[s.member as usize])));
        }
        coming.clear();
    }
    for (grid, order) in grids.iter().zip(order) {
        for (own, &n) in (0..).zip(order) {
            let (st, syns) = &mut all[n as usize];
            grid.give_back(own, st, syns);
        }
    }
    spikes.sort_unstable();
    (spikes, all)
}

fn assert_same(a: &Outcome, b: &Outcome) {
    assert!(a.0.len() > 500, "{}", a.0.len());
    assert_eq!(a.0, b.0);
    for ((st, syns), (st_b, syns_b)) in a.1.iter().zip(&b.1) {
        assert_eq!(st, st_b);
        assert!(syns.iter().eq(syns_b.iter()));
    }
}

#[test]
fn who_shares_a_grid_makes_no_difference() {
    let one = cortex();
    let all = run(&one, &[(0..90).collect()], &[]);
    let backwards = run(&one, &[(0..90).rev().collect()], &[]);
    assert_same(&all, &backwards);
    let shared = [
        (0..90).filter(|n| n % 3 == 0).collect(),
        (0..90).filter(|n| n % 3 != 0).collect(),
    ];
    assert_same(&all, &run(&one, &shared, &[]));
}

#[test]
fn states_go_back_and_forth_without_a_loss() {
    let one = cortex();
    let all = run(&one, &[(0..90).collect()], &[]);
    let looked = run(&one, &[(0..90).collect()], &[1, 7, 500, 777, 801, 4003]);
    assert_same(&all, &looked);
}

#[test]
fn changes_of_weights_are_told() {
    let one = cortex();
    let (st, mut syns) = one.start();
    let mut grid = one.grid();
    grid.report_changes(true);
    load(&mut grid, 0, &[(&st, &syns)]);
    let mut weights: Vec<f32> = syns.weights().collect();
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(9);
    let mut told = 0;
    for _ in 0..20_000 {
        for (_, synapse) in some_signals(&mut rng, 1).into_iter().take(8) {
            grid.signal(0, synapse, 0);
        }
        grid.step(0);
        for (member, change) in grid.changes() {
            assert_eq!((*member, change.before), (0, weights[change.synapse as usize]));
            weights[change.synapse as usize] = change.after;
            told += 1;
        }
    }
    grid.give_back(0, &mut st.clone(), &mut syns);
    assert!(told > 1000, "{told}");
    assert!(syns.weights().eq(weights));
}

#[test]
fn plasticity_can_be_turned_off_for_a_while() {
    let one = cortex();
    let (st, mut syns) = one.start();
    let schedule = vec![(SimTime::ZERO, 0.0), (at(5000), 1.0)];
    let mut grid = Grid::new(STEP, 1, vec![one.neuron.clone()], one.table.clone(), schedule);
    load(&mut grid, 0, &[(&st, &syns)]);
    let before: Vec<f32> = syns.weights().collect();
    let mut rng = Xoshiro256PlusPlus::seed_from_u64(9);
    let mut spikes = 0;
    for step in 0..10_000 {
        if step == 5000 {
            grid.give_back(0, &mut st.clone(), &mut syns);
            assert!(syns.weights().eq(before.iter().copied()));
            assert!(spikes > 3, "{spikes}");
        }
        for (_, synapse) in some_signals(&mut rng, 1).into_iter().take(8) {
            grid.signal(0, synapse, 0);
        }
        spikes += grid.step(0).len();
    }
    grid.give_back(0, &mut st.clone(), &mut syns);
    assert!(!syns.weights().eq(before));
}

#[test]
fn what_it_cannot_do_is_told() {
    let resonator = NeuronParams {
        kind: NeuronKind::MonostableResonator(crate::Resonance {
            frequency_hz: 40.0,
            damping_ms: 20.0,
        }),
        ..cell()
    };
    let noisy = NeuronParams {
        noise_mv: 0.1,
        ..cell()
    };
    let quick = NeuronParams {
        refractory_ms: 0.1,
        ..cell()
    };
    for neuron in [resonator, noisy, quick] {
        assert!(why_not(&neuron, &[], STEP).is_some());
    }
    assert_eq!(why_not(&cell(), &[], STEP), None);
    let normalized = SynapseParams {
        normalize: true,
        ..SynapseParams::fixed()
    };
    assert!(why_not_synapse(&normalized).is_some());
}
