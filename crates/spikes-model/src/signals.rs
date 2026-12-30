//! Signals one after the other: almost all that ever happens to a neuron in a large network. [`Model::on_input`] looks at
//! each by itself; [`Model::on_signals`] takes a row of them, with the same results, and doesn't look anew at each at what
//! stays as it is: the threshold, the kind of neuron, whom to tell.

use rand_core::Rng;
use tempo_core::SimTime;

use crate::background::Stop;
use crate::currents;
use crate::modulation::Effects;
use crate::neuron::{Event, Model, NeuronKind, NeuronState, Outcome, WeightChange};
use crate::synapse::Factors;
use crate::synapses::Synapses;
use crate::units::{decay, since_ms};

/// The signals that come to a neuron.
pub trait Signals {
    /// The neuron's random numbers.
    type Rng: Rng;

    /// When the next one comes, if nothing else happens to the neuron before or at the same time. Asked before each.
    fn next_at(&mut self) -> Option<SimTime>;

    /// Takes the next one: the synapse it comes through, and its size in mV. (`None`: there is nothing in it.)
    fn take(&mut self) -> Option<(u32, f64)>;

    /// The neuron's random numbers.
    fn rng(&mut self) -> &mut Self::Rng;
}

impl Model<'_> {
    /// Handles signals one after the other, each as [`Self::on_input`] does. A neuron that draws its own random input
    /// goes through that up to each.
    ///
    /// Returns once something has to be known elsewhere: when it happened, and what. That includes changes of weights
    /// if [they are wanted](Self::reports); otherwise they are forgotten. `None`: there are no more signals, or what comes next has to
    /// be looked at by itself (which gives the same for any signal). Not told is what the potential was at each signal.
    ///
    /// Only for a neuron without receptors that isn't to look ahead ([`Self::wakes`]); for others it does nothing.
    #[inline]
    pub fn on_signals<S: Signals>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        signals: &mut S,
        changes: &mut Vec<WeightChange>,
    ) -> Option<(SimTime, Outcome)> {
        if self.wakes || !self.receptors.is_empty() || !matches!(self.neuron.kind, NeuronKind::MonostableIntegrator) {
            None
        } else if st.background.is_empty() {
            self.without_own(st, syns, signals, changes)
        } else {
            self.with_own(st, syns, signals, changes)
        }
    }

    /// For a neuron without random input of its own.
    fn without_own<S: Signals>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        signals: &mut S,
        changes: &mut Vec<WeightChange>,
    ) -> Option<(SimTime, Outcome)> {
        let p = self.neuron;
        let leak = p.leak();
        loop {
            let now = signals.next_at()?;
            let mut room = None;
            let fx = self.effects(now, &mut room);
            let event = self.next_signal(st, syns, signals, now, fx, changes);
            if !self.reports {
                changes.clear();
            }
            let Some(event) = event else {
                if changes.is_empty() {
                    continue;
                }
                return Some((now, Outcome::quiet(st.u)));
            };
            // As long as nothing moves the potential but the leak and the signals, only it has to be worked out.
            let simple = st.currents.is_empty() && st.theta == 0.0 && p.noise_mv == 0.0;
            if let Some(jump) = event.value.filter(|_| simple && event.current.is_none()) {
                let dt = since_ms(now, st.last_event);
                let (mut b, mut h, mut rate_hz) = (st.b, st.h, st.rate_hz);
                p.intrinsic.advance(&mut b, &mut h, &mut rate_hz, dt);
                let (from, dt) = self.freed(st, now, dt).map_or((st.u, dt), |free| (p.reset(), free));
                let decayed = (leak + (from - leak) * decay(dt, p.decay_ms)).max(p.min_potential_mv);
                let updated = (p.synaptic_jump(jump, decayed) + decayed).max(p.min_potential_mv);
                let u = match self.refractoriness(st, now) {
                    Some(eta) => (updated + eta + (b + h) < p.threshold_mv).then_some(updated),
                    None => Some(p.reset()),
                };
                if let Some(u) = u {
                    (st.u, st.b, st.h, st.rate_hz) = (u, b, h, rate_hz);
                    st.last_event = now;
                    if changes.is_empty() {
                        continue;
                    }
                    return Some((now, Outcome::quiet(u)));
                }
            }
            return Some((now, self.take_event(st, syns, &event, signals.rng(), changes)));
        }
    }

    /// For a neuron that draws its own random input.
    fn with_own<S: Signals>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        signals: &mut S,
        changes: &mut Vec<WeightChange>,
    ) -> Option<(SimTime, Outcome)> {
        let p = self.neuron;
        let mut threshold = self.own_threshold(st);
        loop {
            let now = signals.next_at()?;
            loop {
                let own = st.background.0.as_mut()?;
                match own.walk::<false>(p, &mut st.currents, &threshold, now, &mut 0.0) {
                    Stop::Limit => break,
                    Stop::Slow => {
                        let at = own.way.at();
                        self.elapse(st, at);
                        currents::drop_negligible(&mut st.currents);
                        threshold = self.own_threshold(st);
                    }
                    Stop::Threshold { before, after } => {
                        return Some(self.reach_threshold(st, syns, (before, after), signals.rng(), changes));
                    }
                }
            }
            if st.background.0.as_ref()?.way.stops_at(now) {
                return None; // (Which comes first has to be looked at.)
            }
            let mut room = None;
            let fx = self.effects(now, &mut room);
            let event = self.next_signal(st, syns, signals, now, fx, changes);
            if !self.reports {
                changes.clear();
            }
            if let Some(event) = event {
                let outcome = self.take_input(st, syns, &event, threshold.at(now), signals.rng(), changes);
                if outcome.spike.is_some() {
                    return Some((now, outcome));
                }
            }
            if !changes.is_empty() {
                return Some((now, Outcome::quiet(st.u)));
            }
        }
    }

    /// Takes the next signal, which comes at `now`, and sees to its synapse. Returns what gets to the membrane, if
    /// anything.
    #[inline(always)]
    fn next_signal<'e, S: Signals>(
        &self,
        st: &NeuronState,
        syns: &mut Synapses,
        signals: &mut S,
        now: SimTime,
        fx: &'e Effects,
        changes: &mut Vec<WeightChange>,
    ) -> Option<Event<'e>> {
        let (index, mv) = signals.take()?;
        let slot = syns.slot(index);
        let params = &self.synapses[slot.params()];
        let value = if slot.is_only_a_weight() && params.release.is_none() {
            // Nothing of it ever changes, except that it is within its limits from its first signal on.
            fx.gate(syns.efficacy_within(slot, params.limit) * mv)
        } else {
            let mut syn = syns.load(slot);
            let rng = signals.rng();
            self.catch_up(&mut syn, index, now, &mut Factors::default(), rng, changes);
            if !syn.arrive(params, now, rng) {
                syns.store(slot, &syn);
                return None;
            }
            if slot.learns() {
                syn.record_signal();
            }
            let short_term = syn.short_term(params);
            let value = fx.gate(syn.efficacy() * mv * short_term);
            if slot.learns() {
                self.depress_synapse(st, &mut syn, index, now, fx, changes);
            }
            syns.store(slot, &syn);
            value
        };
        let (jump, charge) = params.current.map_or((value, 0.0), |c| c.divide(value));
        Some(Event {
            now,
            value: Some(jump),
            synapse: Some(slot),
            fx,
            current: params.current.map(|c| (c, charge)),
            depressed: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use rand_core::SeedableRng;
    use rand_xoshiro::Xoshiro256PlusPlus;

    use super::*;
    use crate::currents::{Adaptation, SynapticCurrent, VoltageGate};
    use crate::neuron::{Input, NeuronParams};
    use crate::stdp::{ExponentialStdp, LearningRule, TripletStdp};
    use crate::synapse::{Release, Scaling, ShortTerm, Sign, Synapse, SynapseParams, WeightLimit};
    use crate::units::uniform;
    use crate::{Homeostasis, Wakeup};

    /// Signals from a list.
    struct Listed<'a> {
        list: &'a [(SimTime, u32, f64)],
        next: usize,
        rng: Xoshiro256PlusPlus,
    }

    impl Signals for Listed<'_> {
        type Rng = Xoshiro256PlusPlus;

        fn next_at(&mut self) -> Option<SimTime> {
            self.list.get(self.next).map(|s| s.0)
        }

        fn take(&mut self) -> Option<(u32, f64)> {
            self.next += 1;
            let (_, synapse, mv) = self.list[self.next - 1];
            Some((synapse, mv))
        }

        fn rng(&mut self) -> &mut Self::Rng {
            &mut self.rng
        }
    }

    /// What a neuron has done and become, given the signals one by one or in a row: its spikes, its weight changes, its
    /// state and its synapses', and how many signals had to be looked at by themselves.
    #[allow(clippy::type_complexity)]
    fn run(
        p: &NeuronParams,
        table: &[SynapseParams],
        list: &[(SimTime, u32, f64)],
        own: bool,
        in_a_row: bool,
    ) -> (
        Vec<(SimTime, Outcome)>,
        Vec<WeightChange>,
        NeuronState,
        Vec<Synapse>,
        usize,
    ) {
        let schedule = [(SimTime::ZERO, 1.0), (SimTime::from_nanos(300_000_000), 0.5)];
        let model = Model {
            wakes: false,
            schedule: &schedule,
            ..Model::new(p, table)
        };
        let mut st = NeuronState::at_rest(p);
        let synapses = (0..2 * table.len()).map(|i| {
            let kind = i / 2;
            let sign = if table[kind].rule == 1 {
                Sign::Inhibitory
            } else {
                Sign::Excitatory
            };
            Synapse::new(1.0 + 0.1 * i as f64, 1.0, sign, kind as u16)
        });
        let mut syns = Synapses::new(table, false, synapses);
        let mut signals = Listed {
            list,
            next: 0,
            rng: Xoshiro256PlusPlus::seed_from_u64(5),
        };
        if own {
            st.background.start(2_000.0, 0.45, SimTime::ZERO, 7);
            let own = st.background.0.as_mut().unwrap();
            own.begin(p, &st.currents, SimTime::ZERO, st.u, None);
        }
        let (mut spikes, mut changes, mut all, mut alone) = (Vec::new(), Vec::new(), Vec::new(), 0);
        let mut wake: Option<SimTime> = None;
        loop {
            let next = signals.next_at();
            let limit = next.unwrap_or(SimTime::from_nanos(1_200_000_000));
            let done = if let Some(done) = model.run_background(&mut st, &mut syns, limit, signals.rng(), &mut changes)
            {
                done
            } else if let Some(now) = wake.filter(|w| *w <= limit) {
                wake = None;
                (
                    now,
                    model.on_wakeup(&mut st, &mut syns, now, signals.rng(), &mut changes),
                )
            } else if in_a_row
                && wake.is_none()
                && let Some(done) = model.on_signals(&mut st, &mut syns, &mut signals, &mut changes)
            {
                done
            } else if let Some(now) = signals.next_at() {
                let (synapse, mv) = signals.take().unwrap();
                let input = Input::Synaptic { synapse, mv };
                alone += 1;
                (
                    now,
                    model.on_input(&mut st, &mut syns, now, input, signals.rng(), &mut changes),
                )
            } else if next.is_some() {
                continue; // (All have been taken. What the neuron does by itself afterwards is left.)
            } else {
                break;
            };
            match done.1.wakeup {
                Wakeup::In(d) => wake = Some(done.0.saturating_add(d)),
                Wakeup::Cancel => wake = None,
                Wakeup::Keep => {}
            }
            if done.1.spike.is_some() {
                spikes.push(done);
            }
            all.append(&mut changes);
        }
        if own {
            st.u = 0.0; // (only kept up to date for show)
        }
        let synapses = (0..syns.len() as u32).map(|i| syns.get(i).unwrap()).collect();
        (spikes, all, st, synapses, alone)
    }

    #[test]
    fn signals_in_a_row_do_the_same_as_one_by_one() {
        let slow = |tau_ms, gate, ratio| Some(SynapticCurrent { tau_ms, gate, ratio });
        let fixed = SynapseParams::fixed;
        let pairs = SynapseParams {
            learning: LearningRule::HardLimit(ExponentialStdp {
                inhibition_amplitude: 0.01,
                inhibition_period_ms: 20.0,
                excitation_amplitude: 0.012,
                excitation_period_ms: 20.0,
            }),
            limit: WeightLimit::Bounded { lower: 0.0, upper: 3.0 },
            ..fixed()
        };
        let triplets = SynapseParams {
            learning: LearningRule::Triplet(TripletStdp {
                pair_potentiation: 0.005,
                triplet_potentiation: 0.006,
                depression: 0.007,
                potentiation_ms: 17.0,
                depression_ms: 34.0,
                triplet_ms: 114.0,
                sliding: Some((8.0, 1_000.0)),
            }),
            release: Some(Release::V1_DEFAULT),
            scaling: Some(Scaling {
                target_hz: 5.0,
                time_ms: 3e5,
            }),
            current: slow(100.0, Some(VoltageGate::magnesium_block(1.0)), Some(1.0)),
            ..pairs.clone()
        };
        let resources = SynapseParams {
            short_term: Some(ShortTerm {
                use_base: 0.4,
                facilitation_tau_ms: 3.0,
                recovery_tau_ms: 5.0,
            }),
            ..fixed()
        };
        let inhibits = SynapseParams {
            rule: 1,
            current: slow(8.0, None, None),
            ..fixed()
        };
        let plain = NeuronParams {
            leak_mv: Some(-70.0),
            reset_mv: Some(-60.0),
            min_potential_mv: -90.0,
            decay_ms: 20.0,
            refractory_ms: 2.0,
            base_refractoriness: 0.0,
            rise_ms: 0.1,
            ..NeuronParams::monostable_integrator(-50.0)
        };
        let mut busy = NeuronParams {
            base_refractoriness: 3.0,
            excitatory_reversal_mv: Some(0.0),
            inhibitory_reversal_mv: Some(-80.0),
            adaptation: Some(Adaptation {
                amount_mv: 10.0,
                tau_ms: 290.0,
            }),
            ..plain.clone()
        };
        busy.intrinsic.homeostasis = Some(Homeostasis {
            target_hz: 5.0,
            strength: 0.5,
            window_ms: 1_000.0,
            min_mv: -5.0,
            max_mv: 5.0,
        });
        let noisy = NeuronParams {
            noise_mv: 0.5,
            ..plain.clone()
        };
        let adapting = NeuronParams {
            threshold_adaptation: Some(Adaptation {
                amount_mv: 1.0,
                tau_ms: 100.0,
            }),
            ..plain.clone()
        };
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(3);
        for (name, table, mv) in [
            ("fixed", vec![fixed()], 1.2),
            ("pairs", vec![pairs.clone()], 1.2),
            ("resources", vec![resources], 9.0),
            ("everything", vec![triplets, inhibits, pairs, fixed()], 1.5),
        ] {
            // (Some come at the same time.)
            let mut at = 0.0;
            let list: Vec<_> = (0..4_000)
                .map(|_| {
                    at += -0.25 * (1.0 - uniform(&mut rng)).ln();
                    let synapse = uniform(&mut rng) * 2.0 * table.len() as f64;
                    (SimTime::from_nanos((at * 100.0) as u64 * 10_000), synapse as u32, mv)
                })
                .collect();
            for (kind, p, own) in [
                ("plain", &plain, false),
                ("busy", &busy, false),
                ("noisy", &noisy, false),
                ("adapting", &adapting, false),
                ("plain with its own input", &plain, true),
                ("busy with its own input", &busy, true),
                ("adapting with its own input", &adapting, true),
            ] {
                let one_by_one = run(p, &table, &list, own, false);
                let row = run(p, &table, &list, own, true);
                let label = format!("{name}, {kind}");
                assert!(one_by_one.0.len() > 10, "{label}: {} spikes", one_by_one.0.len());
                let differs = row.0.iter().zip(&one_by_one.0).find(|(a, b)| a != b);
                assert_eq!(differs, None, "{label}: the first spike that differs");
                assert_eq!(row.0.len(), one_by_one.0.len(), "{label}: spikes");
                assert_eq!(row.1, one_by_one.1, "{label}: weight changes");
                assert_eq!(row.2, one_by_one.2, "{label}: neuron");
                assert_eq!(row.3, one_by_one.3, "{label}: synapses");
                assert_eq!(one_by_one.4, list.len());
                if own || name == "fixed" && kind == "plain" {
                    assert!(row.4 < 50, "{label}: {} by themselves", row.4);
                }
            }
        }
    }
}
