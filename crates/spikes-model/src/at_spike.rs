//! What a neuron's own spike does to its synapses, several at once.
//!
//! At each of its spikes a neuron goes over nearly all of its learning synapses: brings each up to date, strengthens those
//! that carried a signal lately, and scales them. In a busy network that is as many visits as there are signals. So for
//! the commonest kinds of synapses all of it is done in one visit, for [`SOME`] synapses at a time, in short loops
//! without questions that the compiler can turn into vector instructions.
//!
//! These are the very same operations in the same order as one by one ([`Synapse::advance`] and
//! [`Model`](crate::neuron::Model)'s `learn` and `scale`), so results are the same to the last bit.
//!
//! [`Synapse::advance`]: crate::synapse::Synapse::advance

use std::ops::Range;

use tempo_core::SimTime;

use crate::neuron::WeightChange;
use crate::stdp::{LearningRule, PostTrace, hard_gate, mu_gate, soft_gate, weight_gate};
use crate::synapse::{SynapseParams, WeightLimit};
use crate::synapses::{Synapses, TOP};
use crate::units::{decay, since_ms};

/// How many synapses are done at once, at most.
const SOME: usize = 16;

/// A triplet rule's trace that is smaller is as good as none.
pub(crate) const NEGLIGIBLE_TRACE: f32 = 1e-6;

/// A spike, as a run of synapses with the same parameters sees it.
#[derive(Copy, Clone, Debug)]
pub(crate) struct AtSpike<'a> {
    pub(crate) now: SimTime,
    /// The receiver's previous spike (or the start): many synapses were last brought up to date then.
    pub(crate) previous: SimTime,
    pub(crate) params: &'a SynapseParams,
    /// The factor on the learning rule's changes.
    pub(crate) gain: f64,
    /// The triplet rule's traces just before the spike.
    pub(crate) trace: PostTrace,
    /// The factor to scale all of them by after that, if they are scaled.
    pub(crate) scale: Option<f64>,
    /// Whether the changes of weights are wanted.
    pub(crate) reports: bool,
}

/// How much a run's synapses decay (or grow) from some times on. What isn't used stays 1.
struct Decays {
    /// The times in ns. The first is that of the receiver's previous spike.
    since: [u64; SOME + 2],
    growth: [f64; SOME + 2],
    trace: [f32; SOME + 2],
    facilitation: [f32; SOME + 2],
    depletion: [f32; SOME + 2],
}

impl Decays {
    /// `shares`: whether synapses may have been left alone since the previous spike.
    fn new(spike: &AtSpike<'_>, shares: bool) -> Self {
        let mut decays = Self {
            since: [u64::MAX; SOME + 2],
            growth: [1.0; SOME + 2],
            trace: [1.0; SOME + 2],
            facilitation: [1.0; SOME + 2],
            depletion: [1.0; SOME + 2],
        };
        if shares {
            decays.since[0] = spike.previous.as_nanos();
            decays.compute(spike, 0..1);
        }
        decays
    }

    /// Computes those over the times with these numbers.
    #[inline(always)]
    fn compute(&mut self, spike: &AtSpike<'_>, times: Range<usize>) {
        let p = spike.params;
        let mut over = [0.0; SOME + 2];
        let over = &mut over[times.clone()];
        for (dt, since) in over.iter_mut().zip(&self.since[times.clone()]) {
            *dt = since_ms(spike.now, SimTime::from_nanos(*since));
        }
        if let Some(s) = p.scaling {
            for (d, dt) in self.growth[times.clone()].iter_mut().zip(&*over) {
                *d = s.growth(*dt);
            }
        }
        let tau_ms = p.learning.trace_time_constant_ms();
        for (d, dt) in self.trace[times.clone()].iter_mut().zip(&*over) {
            *d = decay(*dt, tau_ms) as f32;
        }
        let (facilitation_ms, depletion_ms) = match (&p.release, &p.short_term) {
            (Some(r), _) => (r.facilitation_tau_ms, r.depletion_tau_ms),
            (None, Some(s)) => (s.facilitation_tau_ms, s.recovery_tau_ms),
            (None, None) => return,
        };
        for (d, dt) in self.facilitation[times.clone()].iter_mut().zip(&*over) {
            *d = decay(*dt, facilitation_ms) as f32;
        }
        if depletion_ms == facilitation_ms {
            self.depletion[times.clone()].copy_from_slice(&self.facilitation[times]);
            return;
        }
        for (d, dt) in self.depletion[times].iter_mut().zip(&*over) {
            *d = decay(*dt, depletion_ms) as f32;
        }
    }
}

/// Where changes of weights go: those to report first, and those that come after the ones of all the neuron's synapses.
#[derive(Debug)]
pub(crate) struct Changes<'a> {
    /// By learning, and by growing until then of those that learn.
    pub(crate) learning: &'a mut Vec<WeightChange>,
    /// By scaling, and by growing until then of the others.
    pub(crate) scaling: &'a mut Vec<WeightChange>,
}

impl Synapses {
    /// Does all that a spike does to the synapses in a run, if this is for them ([`Self::has_common`]).
    pub(crate) fn at_spike(&mut self, r: usize, spike: &AtSpike<'_>, changes: Changes<'_>) {
        let p = spike.params;
        let (min, max) = p.limit.bounds();
        let hard = |dw, w, _| hard_gate(dw, w, min, max);
        match &p.learning {
            LearningRule::HardLimit(e) => self.at_spike_by::<false>(r, spike, e.excitation_amplitude, changes, hard),
            LearningRule::Inhibitory(i) => self.at_spike_by::<false>(r, spike, i.learning_rate, changes, hard),
            LearningRule::Triplet(t) => match &t.by_weight {
                None => self.at_spike_by::<true>(r, spike, t.amplitude(spike.trace), changes, hard),
                Some(by) => {
                    let gate = |dw, w, equilibrium| weight_gate(dw, (w, equilibrium), min, max, by);
                    self.at_spike_by::<true>(r, spike, t.amplitude(spike.trace), changes, gate);
                }
            },
            LearningRule::SoftLimit(e) => {
                let soft = |dw, w, _| soft_gate(dw, w, min, max);
                self.at_spike_by::<false>(r, spike, e.excitation_amplitude, changes, soft);
            }
            LearningRule::Mu(e, mu) => {
                let gate = |dw, w, _| mu_gate(dw, w, min, max, *mu);
                self.at_spike_by::<false>(r, spike, e.excitation_amplitude, changes, gate);
            }
            LearningRule::None | LearningRule::Alpha(_) => unreachable!("not a common kind"),
        }
    }

    /// The learning rule's change is a synapse's trace times `amplitude`, taken through a `gate` for its weight (and its
    /// equilibrium, if that is its lasting value).
    #[inline(always)]
    fn at_spike_by<const TRIPLET: bool>(
        &mut self,
        r: usize,
        spike: &AtSpike<'_>,
        amplitude: f64,
        changes: Changes<'_>,
        gate: impl Fn(f64, f64, f64) -> f64 + Copy,
    ) {
        let first = self.numbers(r).start;
        match (self.runs()[r].releases(), spike.params.learning.has_lasting_values()) {
            (true, false) => pass::<6, 5, TRIPLET>(self.run_words(r), first, spike, amplitude, changes, gate),
            (false, false) => pass::<4, 3, TRIPLET>(self.run_words(r), first, spike, amplitude, changes, gate),
            (true, true) => pass::<7, 5, TRIPLET>(self.run_words(r), first, spike, amplitude, changes, gate),
            (false, true) => pass::<5, 3, TRIPLET>(self.run_words(r), first, spike, amplitude, changes, gate),
        }
    }
}

/// Goes over a run of synapses of `W` words each: the weight with its sign, the two of the time of its last update (the second
/// with the flag for signals), the release sums if there are any, the STDP trace (which is number `T`), and the equilibrium if
/// it is the synapse's lasting value.
fn pass<const W: usize, const T: usize, const TRIPLET: bool>(
    run: &mut [[u32; W]],
    first: u32,
    spike: &AtSpike<'_>,
    amplitude: f64,
    changes: Changes<'_>,
    gate: impl Fn(f64, f64, f64) -> f64,
) {
    let now = spike.now.as_nanos();
    let (min, max) = limits(spike.params.limit);
    let within32 = |w: f32| {
        let w = if w > min { w } else { min };
        if w < max { w } else { max }
    };
    let within = |w: f64| within32(w as f32);
    // (Without scaling, most rules only update synapses that carried a signal since the previous spike.)
    let mut decays = Decays::new(spike, TRIPLET || spike.scale.is_some());
    // Of each synapse, in this order: its place, whether it carried a signal, which of the times it was brought up to date
    // at, whether it has to be again, and what is computed.
    let mut at = [0usize; SOME];
    let mut marked = [0.0f64; SOME];
    let mut time = [0usize; SOME];
    let mut late = [0.0f32; SOME];
    let mut growth = [0.0f64; SOME];
    let mut trace = [0.0f32; SOME];
    let mut lasting = [0.0f32; SOME];
    let mut kept = [0.0f32; SOME];
    let mut grown = [0.0f32; SOME];
    let mut learned = [0.0f32; SOME];
    let mut after = [0.0f32; SOME];

    let mut next = 0;
    while next < run.len() {
        let mut n = 0;
        if spike.scale.is_some() {
            n = SOME.min(run.len() - next);
            for (l, at) in at[..n].iter_mut().enumerate() {
                *at = next + l;
            }
            next += n;
        } else {
            // Without scaling, only those that carried a signal are updated.
            while next < run.len() && n < SOME {
                at[n] = next;
                n += usize::from(is_marked::<W, T, TRIPLET>(&run[next]));
                next += 1;
            }
        }
        let n = n.min(SOME);
        let mut times = 1;
        for l in 0..n {
            let s = &run[at[l]];
            let since = u64::from(s[1]) | u64::from(s[2] & !TOP) << 32;
            marked[l] = f64::from(u8::from(is_marked::<W, T, TRIPLET>(s)));
            late[l] = f32::from(u8::from(since < now));
            // Many were last updated at the previous spike, or together with the one before.
            decays.since[times] = since;
            let is_first = since == decays.since[0];
            let is_new = !is_first & (since != decays.since[times - 1]);
            time[l] = if is_first { 0 } else { times - usize::from(!is_new) };
            times += usize::from(is_new);
        }
        decays.compute(spike, 1..times);
        for l in 0..n {
            let s = &run[at[l]];
            kept[l] = f32::from_bits(s[0] & !TOP);
            growth[l] = decays.growth[time[l]];
            trace[l] = f32::from_bits(s[T]) * decays.trace[time[l]];
            // (Without a lasting value this is the trace, which no rule asks for.)
            lasting[l] = f32::from_bits(s[W - 1]);
        }

        // Bring the weights up to date,
        for l in 0..n {
            let w = within32(kept[l]);
            kept[l] = if late[l] > 0.0 { w } else { kept[l] };
        }
        if spike.params.scaling.is_some() {
            for l in 0..n {
                let w = within(f64::from(kept[l]) * growth[l]);
                grown[l] = if late[l] > 0.0 { w } else { kept[l] };
            }
        } else {
            grown = kept;
        }
        // learn,
        for l in 0..n {
            let old = f64::from(grown[l]);
            let dw = marked[l] * gate(f64::from(trace[l]) * amplitude, old, f64::from(lasting[l]));
            let w = within(old + dw * spike.gain);
            learned[l] = if dw != 0.0 { w } else { grown[l] };
        }
        // and scale.
        if let Some(factor) = spike.scale {
            for l in 0..n {
                after[l] = within(f64::from(learned[l]) * factor);
            }
        } else {
            after = learned;
        }

        for l in 0..n {
            let s = &mut run[at[l]];
            let is_marked = marked[l] != 0.0;
            s[0] = after[l].to_bits() | s[0] & TOP;
            s[1] = now as u32;
            s[2] = (now >> 32) as u32 | if is_marked { 0 } else { s[2] & TOP };
            if T == 5 {
                s[3] = (f32::from_bits(s[3]) * decays.facilitation[time[l]]).to_bits();
                s[4] = (f32::from_bits(s[4]) * decays.depletion[time[l]]).to_bits();
            }
            s[T] = if is_marked && !TRIPLET { 0 } else { trace[l].to_bits() };
        }
        if spike.reports {
            for l in 0..n {
                let change = |before: f32, after: f32| {
                    (before != after).then_some(WeightChange {
                        synapse: first + at[l] as u32,
                        before,
                        after,
                    })
                };
                let growing = change(kept[l], grown[l]);
                if marked[l] != 0.0 {
                    changes.learning.extend(growing);
                    changes.learning.extend(change(grown[l], learned[l]));
                } else {
                    changes.scaling.extend(growing);
                }
                changes.scaling.extend(change(learned[l], after[l]));
            }
        }
    }
}

/// A weight's limits. It can as well be brought within them once it is rounded: a number beyond a limit is still at or beyond
/// it when both are rounded.
fn limits(limit: WeightLimit) -> (f32, f32) {
    match limit {
        WeightLimit::Unbounded => (0.0, f32::INFINITY),
        WeightLimit::Bounded { .. } => {
            let (min, max) = limit.bounds();
            (min as f32, max as f32)
        }
    }
}

/// Whether a synapse carried a signal that counts at this spike.
#[inline(always)]
fn is_marked<const W: usize, const T: usize, const TRIPLET: bool>(synapse: &[u32; W]) -> bool {
    if TRIPLET {
        // All pairs count: every earlier signal, not only those since the previous spike, and the trace isn't cleared.
        // (Its stored value only decays, so a negligible one stays negligible.)
        f32::from_bits(synapse[T]) >= NEGLIGIBLE_TRACE
    } else {
        synapse[2] & TOP != 0
    }
}

#[cfg(test)]
mod tests {
    use rand_core::{Rng, SeedableRng};
    use rand_xoshiro::Xoshiro256PlusPlus;

    use super::*;
    use crate::neuron::{Input, Model, NeuronParams, NeuronState};
    use crate::stdp::{AlphaStdp, ByWeight, ExponentialStdp, InhibitoryStdp, TripletStdp};
    use crate::synapse::{Release, Scaling, ShortTerm, Sign, Synapse};

    /// Synapses that learn by each rule, with and without release, short-term plasticity, scaling and limits.
    fn kinds() -> Vec<SynapseParams> {
        let e = ExponentialStdp {
            inhibition_amplitude: 0.02,
            inhibition_period_ms: 20.0,
            excitation_amplitude: 0.05,
            excitation_period_ms: 15.0,
        };
        let triplet = TripletStdp {
            pair_potentiation: 0.01,
            triplet_potentiation: 0.02,
            depression: 0.01,
            potentiation_ms: 15.0,
            depression_ms: 27.0,
            triplet_ms: 114.0,
            sliding: Some((15.0, 1000.0)),
            by_weight: None,
        };
        let by_weight = ByWeight {
            reference: 0.5,
            own: false,
            potentiation: 0.4,
            depression: 1.0,
        };
        let rules = [
            LearningRule::HardLimit(e),
            // (Weakens at the receiver's spikes.)
            LearningRule::HardLimit(ExponentialStdp {
                excitation_amplitude: -0.05,
                ..e
            }),
            LearningRule::SoftLimit(e),
            LearningRule::Mu(e, 0.4),
            LearningRule::Inhibitory(InhibitoryStdp {
                learning_rate: 0.03,
                time_ms: 20.0,
                target_rate_hz: 5.0,
            }),
            LearningRule::Triplet(triplet),
            LearningRule::Triplet(TripletStdp {
                sliding: None,
                ..triplet
            }),
            LearningRule::Triplet(TripletStdp {
                by_weight: Some(by_weight),
                ..triplet
            }),
            LearningRule::Triplet(TripletStdp {
                by_weight: Some(ByWeight { own: true, ..by_weight }),
                ..triplet
            }),
            LearningRule::Alpha(AlphaStdp::new(-0.1, 20.0, 0.1)),
        ];
        let mut kinds = Vec::new();
        for (rule, learning) in (0u16..).zip(rules) {
            for variant in 0..12 {
                let mut p = SynapseParams {
                    learning: learning.clone(),
                    rule,
                    ..SynapseParams::fixed()
                };
                match variant % 3 {
                    0 => {}
                    1 => p.release = Some(Release::V1_DEFAULT),
                    _ => {
                        p.short_term = Some(ShortTerm {
                            use_base: 0.5,
                            facilitation_tau_ms: 20.0,
                            recovery_tau_ms: 200.0,
                        });
                    }
                }
                if variant / 3 % 2 == 1 {
                    p.scaling = Some(Scaling {
                        target_hz: 5.0,
                        time_ms: 500.0,
                    });
                }
                if variant / 6 == 1 {
                    // (Neither is a number that a weight can have.)
                    p.limit = WeightLimit::Bounded { lower: 0.1, upper: 1.3 };
                }
                kinds.push(p);
            }
        }
        kinds
    }

    #[test]
    fn several_at_once_do_the_same_as_one_by_one() {
        let table = kinds();
        let neuron = NeuronParams {
            refractory_ms: 0.0,
            ..NeuronParams::monostable_integrator(1e6)
        };
        for reports in [false, true] {
            let model = Model {
                reports,
                ..Model::new(&neuron, &table)
            };
            for (kind, p) in (0u16..).zip(&table) {
                // Between runs that are updated several at once are two that aren't: of few synapses, and of an unusual
                // kind (the last, which is scaled). Some weights begin outside their limits.
                let kinds = table.len() as u16;
                let runs = [
                    (kind, SOME + 7),
                    ((kind + 1) % kinds, 3),
                    (kinds - 1, 5),
                    ((kind + 5) % kinds, SOME * 2 + 1),
                ];
                let synapses: Vec<Synapse> = runs
                    .iter()
                    .flat_map(|&(kind, n)| (0..n).map(move |i| (kind, i)))
                    .map(|(kind, i)| {
                        let sign = if i % 3 == 0 { Sign::Inhibitory } else { Sign::Excitatory };
                        Synapse::new((i % 16) as f64 * 0.1, (i % 5) as f64 * 0.3, sign, kind)
                    })
                    .collect();
                // With room for three-factor learning they are updated one by one.
                let mut some = Synapses::new(&table, false, synapses.iter().cloned());
                let mut single = Synapses::new(&table, true, synapses.iter().cloned());
                assert_eq!(some.has_common(0, p), !matches!(p.learning, LearningRule::Alpha(_)));
                assert!(!single.has_common(0, p));

                let start = || (NeuronState::at_rest(&neuron), Xoshiro256PlusPlus::seed_from_u64(1));
                let ((mut a, mut rng_a), (mut b, mut rng_b)) = (start(), start());
                let mut events = Xoshiro256PlusPlus::seed_from_u64(u64::from(kind));
                let (mut changes_a, mut changes_b) = (Vec::new(), Vec::new());
                let mut now = 0;
                for step in 0..1500 {
                    let random = events.next_u64();
                    // Several events at a time, and now and then a long pause.
                    now += match random % 64 {
                        0 => 400_000_000,
                        1..24 => 0,
                        short => short * 7_919,
                    };
                    let input = if step % 29 == 5 || step == 1 {
                        Input::External { mv: 1e9 }
                    } else {
                        let synapse = (random >> 32) as u32 % synapses.len() as u32;
                        Input::Synaptic { synapse, mv: 1.0 }
                    };
                    let at = SimTime::from_nanos(now);
                    let one = model.on_input(&mut a, &mut some, at, input, &mut rng_a, &mut changes_a);
                    let other = model.on_input(&mut b, &mut single, at, input, &mut rng_b, &mut changes_b);
                    assert_eq!(one, other);
                    if reports {
                        assert_eq!(changes_a, changes_b, "{p:?}");
                    }
                    changes_a.clear();
                    changes_b.clear();
                }
                assert!(a.spikes > 50);
                assert_eq!(a, b);
                for (one, other) in some.iter().zip(single.iter()) {
                    let bits = |s: &Synapse| {
                        [
                            s.weight,
                            s.facilitation,
                            s.depletion,
                            s.trace[0],
                            s.trace[1],
                            s.equilibrium,
                        ]
                        .map(f32::to_bits)
                    };
                    assert_eq!(bits(&one), bits(&other), "{p:?}");
                    assert_eq!(one, other);
                }
            }
        }
    }
}
