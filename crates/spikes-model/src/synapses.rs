//! A neuron's incoming synapses, stored small.
//!
//! Connections are nearly all of a large network's memory, and most of what a run waits for. A [`Synapse`] has room for
//! everything any synapse can do. But a fixed one only needs its weight, and one that learns by the triplet rule doesn't
//! need what the alpha rule does. So [`Synapses`] keeps of each synapse what its [`SynapseParams`] use, and nothing else:
//! 4 bytes for a fixed one, 24 for one with stochastic release and triplet learning, instead of 48.
//!
//! What is kept is kept exactly, so results don't depend on it.

use std::ops::Range;

use tempo_core::SimTime;

use crate::stdp::LearningRule;
use crate::synapse::{Sign, Synapse, SynapseParams, WeightDecay, WeightLimit};

/// What is kept of a synapse besides its weight and sign.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct Kept(u8);

impl Kept {
    /// When it was last brought up to date.
    const LAST: u8 = 1;
    const FACILITATION: u8 = 1 << 1;
    const DEPLETION: u8 = 1 << 2;
    /// `T0`, and whether a signal has come since the receiver's last spike. (All synapses that learn, and no others.)
    const TRACE: u8 = 1 << 3;
    /// `T1` and the number of signals, which only the alpha rule needs.
    const ALPHA: u8 = 1 << 4;
    const ELIGIBILITY: u8 = 1 << 5;
    /// The equilibrium, for a synapse whose updates need it. (For the others, see [`Equilibria`].)
    const EQUILIBRIUM: u8 = 1 << 6;
    /// Not kept, but true of it: its weight changes during a run.
    const CHANGES: u8 = 1 << 7;

    // The commonest kinds, for which there is code without questions:
    const RELEASES: Self = Self(Self::LAST | Self::FACILITATION | Self::DEPLETION);
    const LEARNS: Self = Self(Self::LAST | Self::TRACE | Self::CHANGES);
    const RELEASES_AND_LEARNS: Self = Self(Self::RELEASES.0 | Self::LEARNS.0);
    const RELEASES_AND_LEARNS_AROUND: Self = Self(Self::RELEASES_AND_LEARNS.0 | Self::EQUILIBRIUM);
    const LEARNS_AROUND: Self = Self(Self::LEARNS.0 | Self::EQUILIBRIUM);

    /// What a synapse with these parameters needs; `gated`: if its receiver has receptors for three-factor learning.
    fn of(p: &SynapseParams, gated: bool) -> Self {
        let learns = !matches!(p.learning, LearningRule::None);
        let relaxes = !matches!(p.decay, WeightDecay::None) || p.weight_noise != 0.0;
        let (facilitates, depletes) = match (&p.release, &p.short_term) {
            (Some(r), _) => (r.facilitation_magnitude != 0.0, r.depletion_magnitude != 0.0),
            (None, Some(_)) => (true, true),
            (None, None) => (false, false),
        };
        let gated = learns && gated;
        let flags = [
            (
                Self::LAST,
                facilitates || depletes || learns || relaxes || p.scaling.is_some(),
            ),
            (Self::FACILITATION, facilitates),
            (Self::DEPLETION, depletes),
            (Self::TRACE, learns),
            (Self::ALPHA, matches!(p.learning, LearningRule::Alpha(_))),
            (Self::ELIGIBILITY, gated),
            (
                Self::EQUILIBRIUM,
                relaxes || p.normalize || p.learning.has_lasting_values(),
            ),
            (Self::CHANGES, learns || relaxes || p.normalize || p.scaling.is_some()),
        ];
        Self(flags.iter().filter(|f| f.1).map(|f| f.0).sum())
    }

    #[inline(always)]
    fn has(self, what: u8) -> bool {
        self.0 & what != 0
    }

    /// How many words of 4 bytes that takes, with the weight.
    #[inline(always)]
    fn words(self) -> u8 {
        let kept = (self.0 & !Self::CHANGES).count_ones() as u8;
        1 + kept + u8::from(self.has(Self::LAST)) + u8::from(self.has(Self::ALPHA))
    }
}

/// Synapses in a row with the same parameters, all stored alike.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Run {
    /// The number of the first of them.
    first: u32,
    /// Where it is in [`Synapses::words`].
    start: u32,
    params: u16,
    kept: Kept,
    words: u8,
}

impl Run {
    /// The index of their [`SynapseParams`].
    pub(crate) fn params(&self) -> usize {
        usize::from(self.params)
    }

    /// Whether they keep the sums for stochastic release.
    pub(crate) fn releases(&self) -> bool {
        self.kept.has(Kept::FACILITATION)
    }

    #[inline(always)]
    pub(crate) fn slot(&self, index: u32) -> Slot {
        Slot {
            index,
            start: self.start as usize + (index - self.first) as usize * usize::from(self.words),
            params: self.params,
            words: self.words,
            kept: self.kept,
        }
    }
}

/// Where the equilibria of a run are that updates don't need.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
enum Equilibria {
    /// Nowhere: every weight in the run is its equilibrium.
    #[default]
    Weights,
    /// It is the same for the whole run (as when a type of synapse gives the initial weight), at this place in
    /// [`Rest::numbers`].
    One(u32),
    /// The first is at this place in [`Rest::numbers`], the others' come after it.
    Each(u32),
}

/// What is needed only to save or show synapses, or for a neuron with many kinds of them.
#[derive(Clone, Debug, Default)]
struct Rest {
    /// For each run; for those after the last here, [`Equilibria::Weights`].
    equilibria: Vec<Equilibria>,
    numbers: Vec<f32>,
    /// All runs, if there are more than [`FEW`].
    runs: Vec<Run>,
}

/// So many runs are kept with the neuron, as every signal needs its synapse's: most neurons have no more.
const FEW: usize = 2;

/// Where a synapse is.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Slot {
    pub(crate) index: u32,
    start: usize,
    params: u16,
    words: u8,
    kept: Kept,
}

impl Slot {
    /// The index of its [`SynapseParams`].
    #[inline(always)]
    pub(crate) fn params(&self) -> usize {
        usize::from(self.params)
    }

    #[inline(always)]
    pub(crate) fn learns(&self) -> bool {
        self.kept.has(Kept::TRACE)
    }

    /// Whether no more than its weight is kept, because nothing about it ever changes.
    #[inline(always)]
    pub(crate) fn is_only_a_weight(&self) -> bool {
        self.words == 1
    }
}

/// A neuron's incoming synapses (see the module docs), numbered in the order they were added.
///
/// (Itself small, too: a neuron is read at each of its turns.)
#[derive(Clone, Debug, Default)]
pub struct Synapses {
    /// For each synapse its weight, with the sign of its efficacy, and then what else its run [keeps](Kept) of it, in the
    /// order of the flags.
    words: Vec<u32>,
    /// The runs, unless there are more.
    few: [Run; FEW],
    runs: u32,
    len: u32,
    rest: Option<Box<Rest>>,
}

/// The highest bit of a word: of a time, whether a signal has come since the receiver's last spike. (Times are far below
/// 2⁶³ ns: 292 years.) Of a weight, whether it is inhibitory.
pub(crate) const TOP: u32 = 1 << 31;

impl Synapses {
    /// The synapses in this order. `table` has their parameters (indexed by [`Synapse::params`]). `gated`: whether the
    /// receiver has receptors for three-factor learning; without, eligibility isn't kept.
    pub fn new(table: &[SynapseParams], gated: bool, synapses: impl IntoIterator<Item = Synapse>) -> Self {
        let mut all = Self::default();
        for synapse in synapses {
            all.push(table, gated, &synapse);
        }
        all.shrink_to_fit();
        all
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Adds a synapse after the others (see [`Self::new`]).
    ///
    /// # Panics
    /// With 2³² synapses, or more than 16 GB of them.
    pub fn push(&mut self, table: &[SynapseParams], gated: bool, synapse: &Synapse) {
        let kept = Kept::of(&table[usize::from(synapse.params)], gated);
        if self
            .runs()
            .last()
            .is_none_or(|run| (run.params, run.kept) != (synapse.params, kept))
        {
            self.push_run(Run {
                first: self.len,
                start: u32::try_from(self.words.len()).expect("less than 16 GB of synapses per neuron"),
                params: synapse.params,
                kept,
                words: kept.words(),
            });
            if kept.has(Kept::CHANGES) && !kept.has(Kept::EQUILIBRIUM) {
                let one = Equilibria::One(self.keep_equilibria([synapse.equilibrium]));
                self.set_equilibria(self.runs as usize - 1, one);
            }
        }
        let r = self.runs as usize - 1;
        let run = self.runs()[r];
        let slot = run.slot(self.len);
        self.len = self.len.checked_add(1).expect("fewer than 2³² synapses per neuron");
        self.words.resize(slot.start + usize::from(slot.words), 0);
        self.write(slot, synapse);
        if let Equilibria::Each(start) = self.equilibria(r)
            && let Some(rest) = &mut self.rest
        {
            let own = start as usize..(start + slot.index - run.first) as usize;
            if own.end != rest.numbers.len() {
                // (Another run's have come after them since.)
                rest.equilibria[r] = Equilibria::Each(rest.numbers.len() as u32);
                rest.numbers.extend_from_within(own);
            }
            rest.numbers.push(synapse.equilibrium);
        } else {
            self.set_equilibrium(slot, synapse.equilibrium);
        }
    }

    fn push_run(&mut self, run: Run) {
        let n = self.runs as usize;
        if n < FEW {
            self.few[n] = run;
        } else {
            let rest = self.rest.get_or_insert_default();
            if n == FEW {
                rest.runs = self.few.to_vec();
            }
            rest.runs.push(run);
        }
        self.runs += 1;
    }

    /// Gives back unused memory.
    pub fn shrink_to_fit(&mut self) {
        self.words.shrink_to_fit();
        if let Some(rest) = &mut self.rest {
            rest.runs.shrink_to_fit();
            rest.equilibria.shrink_to_fit();
            rest.numbers.shrink_to_fit();
        }
    }

    /// The synapse with this number. What its parameters don't use is as in a [new](Synapse::new) one, except that
    /// [`Synapse::count`] is at most 1 where only the alpha rule would need more.
    pub fn get(&self, index: u32) -> Option<Synapse> {
        (index < self.len).then(|| {
            let r = self.run_of(index);
            self.read(r, index)
        })
    }

    /// The synapse with this number, which is in run `r`.
    fn read(&self, r: usize, index: u32) -> Synapse {
        let run = &self.runs()[r];
        let mut synapse = self.load(run.slot(index));
        if !run.kept.has(Kept::EQUILIBRIUM) {
            let number = |place: u32| self.rest.as_ref().map_or(f32::NAN, |rest| rest.numbers[place as usize]);
            synapse.equilibrium = match self.equilibria(r) {
                Equilibria::Weights => synapse.weight,
                Equilibria::One(place) => number(place),
                Equilibria::Each(start) => number(start + index - run.first),
            };
        }
        synapse
    }

    /// All of them, as [`Self::get`] gives them.
    pub fn iter(&self) -> impl Iterator<Item = Synapse> + '_ {
        (0..self.runs().len()).flat_map(move |r| self.numbers(r).map(move |i| self.read(r, i)))
    }

    /// Every synapse's weight, in the order of their numbers. (Much faster than [`Self::iter`].)
    pub fn weights(&self) -> impl Iterator<Item = f32> + '_ {
        self.runs().iter().enumerate().flat_map(move |(r, run)| {
            let words = self.words[run.start as usize..].chunks_exact(usize::from(run.words));
            words
                .take(self.numbers(r).len())
                .map(|words| f32::from_bits(words[0] & !TOP))
        })
    }

    /// Changes the synapse with this number, except for its parameters.
    ///
    /// # Panics
    /// If there is no such synapse.
    pub fn set(&mut self, index: u32, synapse: &Synapse) {
        assert!(index < self.len, "no synapse {index}");
        let slot = self.slot(index);
        self.store(slot, synapse);
        self.set_equilibrium(slot, synapse.equilibrium);
    }

    /// The runs of synapses with the same parameters.
    #[inline(always)]
    pub(crate) fn runs(&self) -> &[Run] {
        match &self.rest {
            Some(rest) if self.runs as usize > FEW => &rest.runs,
            _ => &self.few[..(self.runs as usize).min(FEW)],
        }
    }

    /// The numbers of the synapses in a run.
    pub(crate) fn numbers(&self, r: usize) -> Range<u32> {
        let runs = self.runs();
        runs[r].first..runs.get(r + 1).map_or(self.len, |next| next.first)
    }

    /// Whether the synapses in a run, with these parameters, learn and keep no more than most that do: [`Self::at_spike`] is
    /// for these. (So their weights have no decay, noise or normalization, and no modulator turns their traces into changes.
    /// They may have lasting values.) A run of only a few is faster done one by one.
    pub(crate) fn has_common(&self, r: usize, p: &SynapseParams) -> bool {
        let common = match self.runs()[r].kept {
            Kept::LEARNS | Kept::RELEASES_AND_LEARNS => true,
            // (The equilibrium must be there as the lasting value, and for nothing else.)
            Kept::LEARNS_AROUND | Kept::RELEASES_AND_LEARNS_AROUND => {
                p.learning.has_lasting_values()
                    && !p.normalize
                    && matches!(p.decay, WeightDecay::None)
                    && p.weight_noise == 0.0
            }
            _ => false,
        };
        common && self.numbers(r).len() >= 4
    }

    /// The memory of a run's synapses, `W` words each.
    pub(crate) fn run_words<const W: usize>(&mut self, r: usize) -> &mut [[u32; W]] {
        let run = self.runs()[r];
        debug_assert_eq!(usize::from(run.words), W);
        let words = self.numbers(r).len() * W;
        self.words[run.start as usize..][..words].as_chunks_mut().0
    }

    /// Which run this synapse is in.
    #[inline(always)]
    fn run_of(&self, index: u32) -> usize {
        if self.runs as usize <= FEW {
            return usize::from(self.runs > 1 && index >= self.few[1].first);
        }
        self.runs().partition_point(|run| run.first <= index) - 1
    }

    /// Where the synapse with this number is.
    #[inline(always)]
    pub(crate) fn slot(&self, index: u32) -> Slot {
        if self.runs as usize <= FEW {
            return self.few[self.run_of(index).min(FEW - 1)].slot(index);
        }
        self.runs()[self.run_of(index)].slot(index)
    }

    /// A synapse's memory, to be fetched before it is needed.
    #[inline(always)]
    pub fn memory(&self, index: u32) -> &[u32] {
        if index >= self.len {
            return &[];
        }
        let slot = self.slot(index);
        self.words
            .get(slot.start..slot.start + usize::from(slot.words))
            .unwrap_or(&[])
    }

    /// The signed weight, which is brought within its limits if it isn't.
    #[inline(always)]
    pub(crate) fn efficacy_within(&mut self, slot: Slot, limit: WeightLimit) -> f64 {
        let efficacy = f32::from_bits(self.words[slot.start]);
        let weight = efficacy.abs();
        let within = limit.apply(f64::from(weight)) as f32;
        if within == weight {
            return f64::from(efficacy);
        }
        let mut synapse = self.load(slot);
        synapse.weight = within;
        self.store(slot, &synapse);
        synapse.efficacy()
    }

    /// The first STDP trace of a synapse that learns.
    #[inline(always)]
    pub(crate) fn trace(&self, slot: Slot) -> f32 {
        let before = slot.kept.0 & (Kept::FACILITATION | Kept::DEPLETION);
        f32::from_bits(self.words[slot.start + 3 + before.count_ones() as usize])
    }

    /// Whether a signal has reached a synapse that learns since the receiver's last spike.
    #[inline(always)]
    pub(crate) fn has_signals(&self, slot: Slot) -> bool {
        self.words[slot.start + 2] & TOP != 0
    }

    /// The synapse, for an update: its equilibrium is there only if its updates need it (otherwise it is NaN).
    #[inline(always)]
    pub(crate) fn load(&self, slot: Slot) -> Synapse {
        match slot.kept {
            Kept::RELEASES => self.unpack(slot, Kept::RELEASES),
            Kept::RELEASES_AND_LEARNS => self.unpack(slot, Kept::RELEASES_AND_LEARNS),
            Kept::RELEASES_AND_LEARNS_AROUND => self.unpack(slot, Kept::RELEASES_AND_LEARNS_AROUND),
            Kept::LEARNS => self.unpack(slot, Kept::LEARNS),
            kept => self.unpack(slot, kept),
        }
    }

    #[inline(always)]
    fn unpack(&self, slot: Slot, kept: Kept) -> Synapse {
        let words = &self.words[slot.start..][..usize::from(kept.words())];
        let mut words = words.iter().copied();
        let mut next = || words.next().unwrap_or_default();
        let weight = next();
        let (mut last, mut signals) = (0, false);
        if kept.has(Kept::LAST) {
            let (low, high) = (next(), next());
            last = u64::from(low) | u64::from(high & !TOP) << 32;
            signals = high & TOP != 0;
        }
        let mut number = |what: u8| if kept.has(what) { f32::from_bits(next()) } else { 0.0 };
        let facilitation = number(Kept::FACILITATION);
        let depletion = number(Kept::DEPLETION);
        let trace = [number(Kept::TRACE), number(Kept::ALPHA)];
        let count = if kept.has(Kept::ALPHA) {
            next()
        } else {
            u32::from(signals)
        };
        let eligibility = if kept.has(Kept::ELIGIBILITY) {
            f32::from_bits(next())
        } else {
            0.0
        };
        let equilibrium = if kept.has(Kept::EQUILIBRIUM) {
            f32::from_bits(next())
        } else {
            f32::NAN
        };
        Synapse {
            weight: f32::from_bits(weight & !TOP),
            equilibrium,
            sign: if weight & TOP == 0 {
                Sign::Excitatory
            } else {
                Sign::Inhibitory
            },
            params: slot.params,
            last: SimTime::from_nanos(last),
            facilitation,
            depletion,
            trace,
            count,
            eligibility,
        }
    }

    /// Puts a synapse back after an update. (Its equilibrium stays as it was: no update changes it.)
    #[inline(always)]
    pub(crate) fn store(&mut self, slot: Slot, synapse: &Synapse) {
        // (With parameters that never change it, only when its first signal brings it within its limits, or by hand.)
        if !slot.kept.has(Kept::CHANGES | Kept::EQUILIBRIUM) && self.words[slot.start] != signed(synapse) {
            self.keep_each_equilibrium(slot.index);
        }
        self.write(slot, synapse);
    }

    #[inline(always)]
    fn write(&mut self, slot: Slot, s: &Synapse) {
        match slot.kept {
            Kept::RELEASES => self.pack(slot, Kept::RELEASES, s),
            Kept::RELEASES_AND_LEARNS => self.pack(slot, Kept::RELEASES_AND_LEARNS, s),
            Kept::RELEASES_AND_LEARNS_AROUND => self.pack(slot, Kept::RELEASES_AND_LEARNS_AROUND, s),
            Kept::LEARNS => self.pack(slot, Kept::LEARNS, s),
            kept => self.pack(slot, kept, s),
        }
    }

    #[inline(always)]
    fn pack(&mut self, slot: Slot, kept: Kept, s: &Synapse) {
        let words = &mut self.words[slot.start..][..usize::from(kept.words())];
        let mut words = words.iter_mut();
        let mut put = |word: u32| {
            if let Some(w) = words.next() {
                *w = word;
            }
        };
        put(signed(s));
        if kept.has(Kept::LAST) {
            let last = s.last.as_nanos();
            put(last as u32);
            put((last >> 32) as u32 & !TOP | if s.count > 0 { TOP } else { 0 });
        }
        if kept.has(Kept::FACILITATION) {
            put(s.facilitation.to_bits());
        }
        if kept.has(Kept::DEPLETION) {
            put(s.depletion.to_bits());
        }
        if kept.has(Kept::TRACE) {
            put(s.trace[0].to_bits());
        }
        if kept.has(Kept::ALPHA) {
            put(s.trace[1].to_bits());
            put(s.count);
        }
        if kept.has(Kept::ELIGIBILITY) {
            put(s.eligibility.to_bits());
        }
    }

    fn equilibria(&self, r: usize) -> Equilibria {
        let rest = self.rest.as_ref();
        rest.and_then(|rest| rest.equilibria.get(r))
            .copied()
            .unwrap_or_default()
    }

    fn set_equilibria(&mut self, r: usize, equilibria: Equilibria) {
        let all = &mut self.rest.get_or_insert_default().equilibria;
        if all.len() <= r {
            all.resize(r + 1, Equilibria::Weights);
        }
        all[r] = equilibria;
    }

    /// Keeps these and says from which place on.
    fn keep_equilibria(&mut self, numbers: impl IntoIterator<Item = f32>) -> u32 {
        let all = &mut self.rest.get_or_insert_default().numbers;
        let start = all.len() as u32;
        all.extend(numbers);
        start
    }

    fn set_equilibrium(&mut self, slot: Slot, equilibrium: f32) {
        if slot.kept.has(Kept::EQUILIBRIUM) {
            self.words[slot.start + usize::from(slot.words) - 1] = equilibrium.to_bits();
            return;
        }
        let r = self.run_of(slot.index);
        if self.read(r, slot.index).equilibrium.to_bits() == equilibrium.to_bits() {
            return;
        }
        let place = self.keep_each_equilibrium(slot.index) + slot.index - self.runs()[r].first;
        if let Some(rest) = &mut self.rest {
            rest.numbers[place as usize] = equilibrium;
        }
    }

    /// From now on keeps an equilibrium for each synapse in this one's run, and says from which place on.
    #[cold]
    fn keep_each_equilibrium(&mut self, index: u32) -> u32 {
        let r = self.run_of(index);
        if let Equilibria::Each(start) = self.equilibria(r) {
            return start;
        }
        let each: Vec<f32> = self.numbers(r).map(|i| self.read(r, i).equilibrium).collect();
        let start = self.keep_equilibria(each);
        self.set_equilibria(r, Equilibria::Each(start));
        start
    }
}

/// A synapse's weight with the sign of its efficacy. (A weight is never below zero.)
#[inline(always)]
fn signed(s: &Synapse) -> u32 {
    let sign = if matches!(s.sign, Sign::Inhibitory) { TOP } else { 0 };
    s.weight.max(0.0).to_bits() & !TOP | sign
}

#[cfg(test)]
mod tests {
    use rand_core::SeedableRng;
    use rand_xoshiro::Xoshiro256PlusPlus;
    use tempo_core::SimDuration;

    use super::*;
    use crate::stdp::{AlphaStdp, ByWeight, ExponentialStdp, TripletStdp};
    use crate::synapse::{Release, Scaling, ShortTerm};

    /// Parameters of every kind, and how many words their synapses take without and with three-factor learning.
    fn kinds() -> Vec<(SynapseParams, [u8; 2])> {
        let release = Release::V1_DEFAULT;
        let steady = Release {
            facilitation_magnitude: 0.0,
            depletion_magnitude: 0.0,
            ..release
        };
        let hard = LearningRule::HardLimit(ExponentialStdp {
            inhibition_amplitude: -0.1,
            inhibition_period_ms: 20.0,
            excitation_amplitude: 0.1,
            excitation_period_ms: 20.0,
        });
        let alpha = LearningRule::Alpha(AlphaStdp::new(-0.1, 20.0, 0.1));
        let around = LearningRule::Triplet(TripletStdp {
            pair_potentiation: 0.0,
            triplet_potentiation: 0.01,
            depression: 0.01,
            potentiation_ms: 20.0,
            depression_ms: 20.0,
            triplet_ms: 100.0,
            sliding: None,
            by_weight: Some(ByWeight {
                reference: 0.5,
                own: true,
                potentiation: 0.4,
                depression: 1.0,
            }),
        });
        let kind = |words, change: &dyn Fn(&mut SynapseParams)| {
            let mut p = SynapseParams::fixed();
            change(&mut p);
            (p, words)
        };
        vec![
            kind([1, 1], &|_| {}),
            kind([1, 1], &|p| p.release = Some(steady)),
            kind([5, 5], &|p| p.release = Some(release)),
            kind([5, 5], &|p| {
                p.short_term = Some(ShortTerm {
                    use_base: 0.5,
                    facilitation_tau_ms: 20.0,
                    recovery_tau_ms: 200.0,
                });
            }),
            kind([4, 5], &|p| p.learning = hard.clone()),
            kind([6, 7], &|p| (p.release, p.learning) = (Some(release), hard.clone())),
            kind([6, 7], &|p| p.learning = alpha.clone()),
            kind([5, 6], &|p| p.learning = around.clone()),
            kind([7, 8], &|p| (p.release, p.learning) = (Some(release), around.clone())),
            kind([4, 4], &|p| p.decay = WeightDecay::Exponential { tau_ms: 100.0 }),
            kind([4, 4], &|p| p.weight_noise = 0.1),
            kind([2, 2], &|p| p.normalize = true),
            kind([3, 3], &|p| {
                p.scaling = Some(Scaling {
                    target_hz: 5.0,
                    time_ms: 1e4,
                });
            }),
        ]
    }

    fn at_ms(ms: f64) -> SimTime {
        SimTime::from_start(SimDuration::from_millis_f64(ms))
    }

    /// What happens to a synapse at a signal, or (`fires`) when its receiver fires.
    fn update(s: &mut Synapse, p: &SynapseParams, now: SimTime, fires: bool, rng: &mut Xoshiro256PlusPlus) {
        s.advance(p, now, rng);
        if fires {
            s.reset_traces();
            return;
        }
        if s.arrive(p, now, rng) {
            s.short_term(p);
            if !matches!(p.learning, LearningRule::None) {
                s.record_signal();
                s.weight = p.limit.apply(f64::from(s.weight) + 0.01 * f64::from(s.trace[0])) as f32;
                s.eligibility += 0.1;
            }
        }
    }

    #[test]
    fn a_synapse_does_the_same_stored_small_and_whole() {
        for gated in [false, true] {
            let (table, words): (Vec<_>, Vec<_>) = kinds().into_iter().unzip();
            // Runs of several lengths, some of them of the same kind with others in between, of both signs.
            let mut whole: Vec<Synapse> = (0..200u16)
                .map(|i| {
                    let kind = (i / 5) % table.len() as u16;
                    let sign = if i % 3 == 0 { Sign::Inhibitory } else { Sign::Excitatory };
                    let weight = 0.25 + f64::from(i % 7) / 10.0;
                    let equilibrium = if i < 100 { weight } else { 0.5 };
                    Synapse::new(weight, equilibrium, sign, kind)
                })
                .collect();
            let mut small = Synapses::new(&table, gated, whole.iter().cloned());
            assert_eq!(small.len(), whole.len());
            for (i, s) in (0..).zip(&whole) {
                assert_eq!(
                    small.slot(i).words,
                    words[usize::from(s.params)][usize::from(gated)],
                    "{s:?}"
                );
            }

            let seeded = || Xoshiro256PlusPlus::seed_from_u64(3);
            let (mut a, mut b) = (seeded(), seeded());
            for step in 0..4000u32 {
                let i = (step * 37) % whole.len() as u32;
                let (now, fires) = (at_ms(f64::from(step) * 0.7), step % 11 == 0);
                let one = &mut whole[i as usize];
                let p = &table[usize::from(one.params)];
                update(one, p, now, fires, &mut a);
                let slot = small.slot(i);
                assert_eq!(slot.params(), usize::from(one.params));
                let mut other = small.load(slot);
                update(&mut other, p, now, fires, &mut b);
                small.store(slot, &other);
                if slot.learns() {
                    assert_eq!(small.trace(slot).to_bits(), one.trace[0].to_bits());
                    assert_eq!(small.has_signals(slot), one.count > 0);
                }
            }
            assert_eq!(small.iter().count(), whole.len());
            for (i, (got, one)) in (0u32..).zip(small.iter().zip(&whole)) {
                assert_eq!(small.get(i).as_ref(), Some(&got));
                let p = &table[usize::from(one.params)];
                assert_eq!((got.sign, got.params), (one.sign, one.params));
                assert_eq!(got.weight.to_bits(), one.weight.to_bits(), "{p:?}");
                assert_eq!(got.equilibrium.to_bits(), one.equilibrium.to_bits(), "{p:?}");
                assert_eq!(got.facilitation.to_bits(), one.facilitation.to_bits(), "{p:?}");
                assert_eq!(got.depletion.to_bits(), one.depletion.to_bits(), "{p:?}");
                if !matches!(p.learning, LearningRule::None) {
                    assert_eq!(got.trace[0].to_bits(), one.trace[0].to_bits());
                    assert_eq!(got.last, one.last);
                    if gated {
                        assert_eq!(got.eligibility.to_bits(), one.eligibility.to_bits());
                    }
                }
                if matches!(p.learning, LearningRule::Alpha(_)) {
                    assert_eq!((got.trace, got.count), (one.trace, one.count));
                }
            }
            assert_eq!(small.get(200), None);
            assert!(small.weights().eq(whole.iter().map(|one| one.weight)));
        }
    }

    #[test]
    fn a_fixed_synapse_takes_four_bytes_until_its_weight_is_changed_by_hand() {
        let table: Vec<_> = kinds().into_iter().map(|(p, _)| p).collect();
        let fixed = |weight, equilibrium| Synapse::new(weight, equilibrium, Sign::Inhibitory, 0);
        let mut small = Synapses::new(&table, false, (0..100).map(|_| fixed(0.5, 0.5)));
        assert_eq!(small.words.len() * 4, 400);
        assert!(small.rest.is_none());
        // Its equilibrium is still what it was afterwards, and so are the others'.
        small.set(3, &fixed(0.75, 0.5));
        assert_eq!(small.get(3), Some(fixed(0.75, 0.5)));
        assert!(
            (0..100)
                .filter(|&i| i != 3)
                .all(|i| small.get(i) == Some(fixed(0.5, 0.5)))
        );
        small.set(4, &fixed(0.0, 0.0));
        assert_eq!(small.get(4), Some(fixed(0.0, 0.0)));
        // Another run keeps its equilibria after these; then the first kind goes on, in a run of its own.
        small.push(&table, false, &Synapse::new(0.1, 0.2, Sign::Excitatory, 4));
        small.push(&table, false, &fixed(0.3, 0.3));
        small.set(101, &fixed(0.4, 0.3));
        small.push(&table, false, &fixed(0.6, 0.7));
        let last: Vec<_> = small.iter().skip(100).collect();
        assert_eq!(last[0], Synapse::new(0.1, 0.2, Sign::Excitatory, 4));
        assert_eq!(last[1..], [fixed(0.4, 0.3), fixed(0.6, 0.7)]);
        assert_eq!(small.get(3), Some(fixed(0.75, 0.5)));
    }

    #[test]
    fn equilibria_stay_with_their_run_when_another_has_come_between() {
        let table: Vec<_> = kinds().into_iter().map(|(p, _)| p).collect();
        let of = |kind, weight, equilibrium| Synapse::new(weight, equilibrium, Sign::Excitatory, kind);
        let mut small = Synapses::new(&table, false, [of(4, 0.1, 0.1), of(0, 0.2, 0.2), of(0, 0.3, 0.3)]);
        // The first run keeps its equilibria from now on, behind the last one's.
        small.set(2, &of(0, 0.4, 0.3));
        let mut first = Synapses::new(&table, false, [of(0, 0.2, 0.2), of(4, 0.1, 0.5)]);
        first.set(0, &of(0, 0.9, 0.2));
        for i in 0..5u8 {
            first.push(&table, false, &of(4, 0.6, f64::from(i)));
        }
        assert_eq!(first.get(0), Some(of(0, 0.9, 0.2)));
        assert_eq!(first.get(1), Some(of(4, 0.1, 0.5)));
        for i in 0..5u8 {
            assert_eq!(first.get(2 + u32::from(i)), Some(of(4, 0.6, f64::from(i))));
        }
        small.push(&table, false, &of(0, 0.5, 0.6));
        let all: Vec<_> = small.iter().collect();
        assert_eq!(
            all,
            [of(4, 0.1, 0.1), of(0, 0.2, 0.2), of(0, 0.4, 0.3), of(0, 0.5, 0.6)]
        );
    }

    #[test]
    fn a_weight_outside_its_limits_is_brought_within_them() {
        let limit = WeightLimit::Bounded { lower: 0.2, upper: 1.0 };
        let table = [SynapseParams {
            limit,
            ..SynapseParams::fixed()
        }];
        let of = |weight| Synapse::new(weight, 0.5, Sign::Inhibitory, 0);
        let mut small = Synapses::new(&table, false, [of(3.0), of(0.1), of(0.5)]);
        for (i, weight) in [(0, 1.0), (1, 0.2), (2, 0.5)] {
            let weight = f64::from(weight as f32);
            assert_eq!(small.efficacy_within(small.slot(i), limit), -weight);
            assert_eq!(small.get(i), Some(of(weight)));
        }
    }
}
