//! Neurons: the per-event update for the four dynamics classes.
//!
//! | Class | Below threshold | At threshold |
//! |-------|-----------------|--------------|
//! | Monostable integrator | potential integrates inputs and decays | one spike, reset, refractory |
//! | Bistable integrator | as above | tonic firing at a fixed rate until the potential decays below a resting threshold |
//! | Monostable resonator | damped oscillation (resonate-and-fire): inputs in phase add up, out of phase cancel | one spike, reset |
//! | Bistable resonator | damped oscillation | a stable limit cycle (tonic firing at the resonant frequency) until a pulse knocks it inside the separatrix |
//!
//! All four share the membrane-potential noise, the refractoriness kernel, intrinsic plasticity (with optional
//! homeostasis), and the synapse machinery (weights, stochastic release, STDP). Everything between events is
//! computed in closed form. When the dynamics will cross threshold, or fire tonically, *between* events, the
//! update asks for a **wake-up** at that time ([`Wakeup::In`]); the actor layer schedules it as a self-message
//! and must cancel stale ones (a later request replaces an earlier one).
//!
//! Potentials are in mV and times in ms. The refractoriness kernel is evaluated, not stored (v1 accumulated it,
//! discrepancy 8): the potential tested against the threshold is `u + η(t) + b`, with
//! `η(s) = −η₀/(s − τr)` after the absolute refractory period `τr` and no firing during it.

use std::f64::consts::{FRAC_PI_2, TAU};

use rand_core::Rng;
use tempo_core::{SimDuration, SimTime};

use crate::at_spike::{AtSpike, Changes, NEGLIGIBLE_TRACE};
use crate::background::{self, Background};
use crate::crossing;
use crate::currents::{self, Adaptation, Current, SynapticCurrent};
use crate::intrinsic::IntrinsicParams;
use crate::modulation::{Effects, Modulators, NoModulators, Receptor, ThreeFactor};
use crate::stdp::{LearningRule, PostTrace, TripletStdp};
use crate::synapse::{Factors, Scaling, Synapse, SynapseParams, WeightDecay};
use crate::synapses::{Slot, Synapses};
use crate::units::{decay, duration_ms, ou_noise, since_ms, wiener};

/// Sub-threshold resonance: a damped oscillation at `frequency_hz` with amplitude time constant `damping_ms`.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Resonance {
    /// Oscillation frequency in Hz.
    pub frequency_hz: f64,
    /// Amplitude decay time constant in ms (infinite: undamped).
    pub damping_ms: f64,
}

impl Resonance {
    /// Angular frequency in rad/ms.
    pub fn omega(&self) -> f64 {
        TAU * self.frequency_hz / 1e3
    }

    /// Growth rate of the amplitude in 1/ms (≤ 0).
    pub fn rate(&self) -> f64 {
        if self.damping_ms.is_finite() && self.damping_ms > 0.0 {
            -1.0 / self.damping_ms
        } else {
            0.0
        }
    }

    /// The oscillation period in ms.
    pub fn period_ms(&self) -> f64 {
        1e3 / self.frequency_hz
    }
}

/// The dynamics class and its own parameters.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum NeuronKind {
    /// Monostable integrator (`nty=mi`).
    MonostableIntegrator,
    /// Bistable integrator (`nty=bi`): crossing the threshold starts tonic firing.
    BistableIntegrator {
        /// Tonic firing stops when the potential decays below this (`rst`).
        resting_threshold_mv: f64,
        /// Tonic firing rate in Hz (`tfr`).
        tonic_rate_hz: f64,
    },
    /// Monostable resonator: resonate-and-fire.
    MonostableResonator(Resonance),
    /// Bistable resonator: a resting focus and a stable limit cycle.
    BistableResonator {
        /// Sub-threshold resonance.
        resonance: Resonance,
        /// Radius of the limit cycle (its peak potential) in mV.
        cycle_mv: f64,
        /// Radius of the separatrix in mV: a pulse that leaves the state inside it returns the neuron to rest.
        separatrix_mv: f64,
    },
}

impl NeuronKind {
    /// A short, stable name: `monostable_integrator`, `bistable_integrator`, `monostable_resonator` or
    /// `bistable_resonator`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::MonostableIntegrator => "monostable_integrator",
            Self::BistableIntegrator { .. } => "bistable_integrator",
            Self::MonostableResonator(_) => "monostable_resonator",
            Self::BistableResonator { .. } => "bistable_resonator",
        }
    }
}

/// Parameters shared by a population of neurons.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NeuronParams {
    /// Dynamics class.
    pub kind: NeuronKind,
    /// Firing threshold in mV (`mst`, or `lct` for bistable neurons).
    pub threshold_mv: f64,
    /// Absolute refractory period in ms (`rfp`).
    pub refractory_ms: f64,
    /// Base refractoriness `η₀` in mV·ms (`rfb`; 1 µWb = 1 mV·ms).
    pub base_refractoriness: f64,
    /// Minimum and reset potential in mV (`mnp`).
    pub min_potential_mv: f64,
    /// Membrane decay time constant in ms (`mpd`); integrators only.
    pub decay_ms: f64,
    /// Rise time constant in ms (`mpr`): delays an integrator's spike by its rise through the threshold.
    pub rise_ms: f64,
    /// Membrane noise magnitude in mV per √ms (`mpn`).
    pub noise_mv: f64,
    /// Amplitude of outgoing spikes in mV (`spp`).
    pub spike_mv: f64,
    /// Intrinsic plasticity.
    pub intrinsic: IntrinsicParams,
    /// Spike-triggered adaptation current (integrators only; see [`crate::currents`]).
    #[serde(default)]
    pub adaptation: Option<Adaptation>,
    /// Spike-triggered threshold adaptation: each spike raises the threshold by `amount_mv`, which decays back
    /// with `tau_ms` (exact between events).
    #[serde(default)]
    pub threshold_adaptation: Option<Adaptation>,
    /// Integrators: the leak reversal `E_L` in mV, the potential the membrane relaxes to. `None` is v1's: 0 mV,
    /// with a neuron starting at its floor.
    #[serde(default)]
    pub leak_mv: Option<f64>,
    /// The potential after a spike and during the refractory period, in mV. `None` is v1's: the floor.
    #[serde(default)]
    pub reset_mv: Option<f64>,
    /// Integrators: reversal potentials `E_e` and `E_i` in mV. With one, a synaptic input of weight `w` (its jump
    /// at the leak reversal) moves the potential by `w·(E − V)/(E − E_L)`, the exact effect of a brief conductance
    /// pulse; `None` keeps current-based input.
    #[serde(default)]
    pub excitatory_reversal_mv: Option<f64>,
    #[serde(default)]
    pub inhibitory_reversal_mv: Option<f64>,
}

impl NeuronParams {
    /// v1's monostable-integrator defaults with the given threshold.
    pub fn monostable_integrator(threshold_mv: f64) -> Self {
        Self {
            kind: NeuronKind::MonostableIntegrator,
            threshold_mv,
            refractory_ms: 20.0,
            base_refractoriness: 0.08,
            min_potential_mv: 0.0,
            decay_ms: 250.0,
            rise_ms: 2.0,
            noise_mv: 0.0,
            spike_mv: 1.0,
            intrinsic: IntrinsicParams::OFF,
            adaptation: None,
            threshold_adaptation: None,
            leak_mv: None,
            reset_mv: None,
            excitatory_reversal_mv: None,
            inhibitory_reversal_mv: None,
        }
    }

    /// The leak reversal in mV (0 unless set).
    pub fn leak(&self) -> f64 {
        self.leak_mv.unwrap_or(0.0)
    }

    /// The reset potential in mV (the floor unless set).
    pub fn reset(&self) -> f64 {
        self.reset_mv.unwrap_or(self.min_potential_mv)
    }

    /// The jump a synaptic input of signed weight `value` makes at potential `v`: `value` for current-based input,
    /// `value·(E − v)/(E − E_L)` with a reversal potential `E`, never past `E`.
    pub fn synaptic_jump(&self, value: f64, v: f64) -> f64 {
        let reversal = if value >= 0.0 {
            self.excitatory_reversal_mv
        } else {
            self.inhibitory_reversal_mv
        };
        let Some(e) = reversal else {
            return value;
        };
        let span = e - self.leak();
        if span == 0.0 || span.signum() != value.signum() {
            // A reversal on the wrong side of the leak reversal can't be reached this way: leave the input alone.
            return value;
        }
        // V⁺ = E + (V − E)·(1 − w/(E − E_L)); the fraction is at most 1 (a pulse can't carry V past E).
        (e - v) * (value / span).min(1.0)
    }
}

/// How far a neuron that draws its own random input looks ahead at least and at most, in ms.
const LOOK_MS: (f32, f32) = (0.5, 12.0);

/// Tonic or not.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Below threshold (or the only phase, for monostable neurons).
    Rest,
    /// Firing tonically (bistable neurons).
    Tonic,
}

/// A neuron's state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NeuronState {
    /// Membrane potential in mV (for resonators, the imaginary part of the oscillator state).
    pub u: f64,
    /// Resonators: the real part of the oscillator state, in mV.
    pub x: f64,
    /// LTP-IE offset in mV (intrinsic plasticity).
    pub b: f64,
    /// Firing-rate estimate in Hz (for homeostasis).
    pub rate_hz: f64,
    /// Time of the last update.
    pub last_event: SimTime,
    /// Time of the last spike, if any.
    pub last_fire: Option<SimTime>,
    /// Tonic or resting.
    pub phase: Phase,
    /// Bistable resonators while tonic: the phase angle on the limit cycle at `last_event` (radians).
    pub angle: f64,
    /// Spikes fired so far.
    pub spikes: u64,
    /// Integrators: slow synaptic and adaptation currents (see [`crate::currents`]), as of `last_event`.
    #[serde(default)]
    pub currents: Vec<Current>,
    /// Homeostatic offset in mV.
    #[serde(default)]
    pub h: f64,
    /// Threshold adaptation in mV (raises the threshold), as of `last_event`.
    #[serde(default)]
    pub theta: f64,
    /// Postsynaptic traces for the triplet rule, by learning-rule index, as of the last spike.
    #[serde(default)]
    pub post: Vec<PostTrace>,
    /// Random input from outside that the neuron draws itself (see [`crate::background`]), only for neurons that
    /// [`Model::draws_background`].
    #[serde(skip)]
    pub background: Background,
}

impl NeuronState {
    /// A neuron at rest at time zero.
    pub fn at_rest(p: &NeuronParams) -> Self {
        Self {
            u: p.leak_mv.map_or(p.min_potential_mv, |l| l.max(p.min_potential_mv)),
            x: 0.0,
            b: 0.0,
            rate_hz: 0.0,
            last_event: SimTime::ZERO,
            last_fire: None,
            phase: Phase::Rest,
            angle: 0.0,
            spikes: 0,
            currents: Vec::new(),
            h: 0.0,
            theta: 0.0,
            post: Vec::new(),
            background: Background::default(),
        }
    }

    /// The total excitability offset in mV, added to the potential when it's compared with the threshold:
    /// LTP-IE and homeostasis raise it, threshold adaptation lowers it.
    pub fn excitability(&self) -> f64 {
        self.b + self.h - self.theta
    }
}

/// What arrives at a neuron.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Input {
    /// From outside the network (a sensor): weight 1, no synapse.
    External {
        /// Signal in mV.
        mv: f64,
    },
    /// A spike through one of the neuron's synapses.
    Synaptic {
        /// Index of the synapse in the neuron's synapse table.
        synapse: u32,
        /// The spike's amplitude in mV (the sender's `spp`); the synapse's sign and weight are applied here.
        mv: f64,
    },
}

/// Whether the neuron needs a wake-up message.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Wakeup {
    /// No change to any pending wake-up.
    Keep,
    /// Cancel any pending wake-up.
    Cancel,
    /// Replace any pending wake-up with one this long from now.
    In(SimDuration),
}

/// A change of phase (bistable neurons).
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Transition {
    /// Started firing tonically.
    StartedTonic,
    /// Returned to rest.
    Rested,
}

/// A weight changed by learning.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeightChange {
    /// The synapse.
    pub synapse: u32,
    /// Weight before.
    pub before: f32,
    /// Weight after.
    pub after: f32,
}

/// The result of an update.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    /// A spike, emitted this long after the event (the rise time).
    pub spike: Option<SimDuration>,
    /// A phase change.
    pub transition: Option<Transition>,
    /// What to do about wake-ups.
    pub wakeup: Wakeup,
    /// The membrane potential after the update (as tested against the threshold, less intrinsic plasticity).
    pub membrane_mv: f64,
    /// For synaptic input: whether the synapse released (if not, nothing else happened).
    pub released: bool,
}

impl Outcome {
    pub(crate) fn quiet(membrane_mv: f64) -> Self {
        Self {
            spike: None,
            transition: None,
            wakeup: Wakeup::Keep,
            membrane_mv,
            released: true,
        }
    }

    fn spike(delay: SimDuration, membrane_mv: f64) -> Self {
        Self {
            spike: Some(delay),
            ..Self::quiet(membrane_mv)
        }
    }
}

/// The spike delay due to the membrane potential's finite rise time (v1's linear approximation of the alpha
/// kernel): `τrise·(min(θ, u) − u₀)/θ`, or 0 if the input didn't raise the potential or it was already at θ.
pub fn rise_delay_ms(before: f64, after: f64, threshold: f64, rise_ms: f64) -> f64 {
    if after <= before || before >= threshold || threshold <= 0.0 {
        0.0
    } else {
        rise_ms * (threshold.min(after) - before) / threshold
    }
}

/// A neuron population's parameters plus the synapse parameter table, its receptors and access to modulator
/// concentrations: everything needed to update a neuron.
#[derive(Copy, Clone)]
pub struct Model<'a> {
    /// The neuron's population parameters.
    pub neuron: &'a NeuronParams,
    /// Synapse parameters, indexed by [`Synapse::params`].
    pub synapses: &'a [SynapseParams],
    /// The neuron's receptors.
    pub receptors: &'a [Receptor],
    /// Modulator concentrations at the neuron.
    pub modulators: &'a dyn Modulators,
    /// The run's plasticity schedule: from each time on, every STDP change is scaled by its gain (1 before the
    /// first). Set by the experimenter's protocol, not by the network.
    pub schedule: &'a [(SimTime, f64)],
    /// Whether a neuron that draws its own random input asks to be woken when that makes it spike. If not, it has to be
    /// taken through it, up to each event ([`Self::run_background`]).
    pub wakes: bool,
    /// Whether the changes of weights are wanted. If not, it doesn't always collect them.
    pub reports: bool,
}

impl std::fmt::Debug for Model<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Model")
            .field("neuron", &self.neuron)
            .field("receptors", &self.receptors)
            .finish_non_exhaustive()
    }
}

impl<'a> Model<'a> {
    /// A model without neuromodulation.
    pub fn new(neuron: &'a NeuronParams, synapses: &'a [SynapseParams]) -> Self {
        Self {
            neuron,
            synapses,
            receptors: &[],
            modulators: &NoModulators,
            schedule: &[],
            wakes: true,
            reports: true,
        }
    }

    /// The same model with a plasticity schedule (sorted by time).
    pub fn with_schedule(self, schedule: &'a [(SimTime, f64)]) -> Self {
        Self { schedule, ..self }
    }

    /// The scheduled plasticity gain at `now`.
    pub fn scheduled_gain(&self, now: SimTime) -> f64 {
        match self.schedule.partition_point(|&(t, _)| t <= now) {
            0 => 1.0,
            i => self.schedule[i - 1].1,
        }
    }

    /// Neuromodulator effects at `now`, with the scheduled plasticity gain.
    /// (`room` is for where they are to be; most networks have none.)
    #[inline(always)]
    pub(crate) fn effects<'e>(&self, now: SimTime, room: &'e mut Option<Effects>) -> &'e Effects {
        if self.receptors.is_empty() && self.schedule.is_empty() {
            return &Effects::NONE;
        }
        let mut fx = Effects::at(self.receptors, self.modulators, now);
        fx.plasticity *= self.scheduled_gain(now);
        room.insert(fx)
    }

    /// The same model with receptors and modulator concentrations.
    pub fn with_modulation(self, receptors: &'a [Receptor], modulators: &'a dyn Modulators) -> Self {
        Self {
            receptors,
            modulators,
            ..self
        }
    }
}

impl Model<'_> {
    /// Handles an input. Weight changes from learning are appended to `changes`.
    pub fn on_input<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        now: SimTime,
        input: Input,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let mut room = None;
        let fx = self.effects(now, &mut room);
        let (value, synapse, current) = match input {
            Input::External { mv } => (mv, None, None),
            Input::Synaptic { synapse, mv } => {
                let slot = syns.slot(synapse);
                let params = &self.synapses[slot.params()];
                // A resonator has no slow currents: it takes a slow synapse's signal as a jump.
                let integrator = matches!(
                    self.neuron.kind,
                    NeuronKind::MonostableIntegrator | NeuronKind::BistableIntegrator { .. }
                );
                let current = params.current.filter(|_| integrator);
                if slot.is_only_a_weight() && params.release.is_none() {
                    // Nothing of it ever changes, except that it is within its limits from its first signal on.
                    let efficacy = syns.efficacy_within(slot, params.limit);
                    return self.take(
                        st,
                        syns,
                        now,
                        fx,
                        fx.gate(efficacy * mv),
                        Some(slot),
                        current,
                        rng,
                        changes,
                    );
                }
                let mut syn = syns.load(slot);
                self.catch_up(&mut syn, synapse, now, &mut Factors::default(), rng, changes);
                let released = syn.arrive(params, now, rng);
                // Only a learning synapse needs its signals counted (for STDP at the next spike); a fixed one is
                // then left alone when the neuron fires.
                if released && slot.learns() {
                    syn.record_signal();
                }
                // Short-term plasticity scales the signal; modulators scale it by the gain for its sign.
                let short_term = if released { syn.short_term(params) } else { 0.0 };
                syns.store(slot, &syn);
                if !released {
                    return Outcome {
                        released: false,
                        ..Outcome::quiet(st.u)
                    };
                }
                (fx.gate(syn.efficacy() * mv * short_term), Some(slot), current)
            }
        };
        self.take(st, syns, now, fx, value, synapse, current, rng, changes)
    }

    /// Takes an input of `value` mV that has got through, by way of a synapse or not.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn take<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        now: SimTime,
        fx: &Effects,
        value: f64,
        synapse: Option<Slot>,
        current: Option<SynapticCurrent>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        // A slow synapse's signal goes into a current instead of the potential, or besides it.
        let (jump, charge) = current.map_or((value, 0.0), |c| c.divide(value));
        let event = Event {
            now,
            value: Some(jump),
            synapse,
            fx,
            current: current.map(|c| (c, charge)),
            depressed: false,
        };
        self.take_event(st, syns, &event, rng, changes)
    }

    /// Input reaches the membrane.
    #[inline(always)]
    pub(crate) fn take_event<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        match self.neuron.kind {
            NeuronKind::MonostableIntegrator => self.integrator(st, syns, event, rng, changes),
            NeuronKind::BistableIntegrator { tonic_rate_hz, .. } => match st.phase {
                Phase::Rest => self.integrator(st, syns, event, rng, changes),
                Phase::Tonic => self.bistable_integrator_tonic(st, syns, event, tonic_rate_hz, rng, changes),
            },
            NeuronKind::MonostableResonator(_) => self.resonator_rest(st, syns, event, rng, changes),
            NeuronKind::BistableResonator { .. } => match st.phase {
                Phase::Rest => self.resonator_rest(st, syns, event, rng, changes),
                Phase::Tonic => self.bistable_resonator_tonic(st, syns, event, rng, changes),
            },
        }
    }

    /// Handles a wake-up the neuron asked for (a tonic spike, or a predicted threshold crossing).
    pub fn on_wakeup<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        now: SimTime,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let mut room = None;
        let event = Event {
            now,
            value: None,
            synapse: None,
            fx: self.effects(now, &mut room),
            current: None,
            depressed: false,
        };
        match (self.neuron.kind, st.phase) {
            (NeuronKind::BistableIntegrator { tonic_rate_hz, .. }, Phase::Tonic) => {
                self.bistable_integrator_tonic(st, syns, &event, tonic_rate_hz, rng, changes)
            }
            (NeuronKind::MonostableResonator(_), _) | (NeuronKind::BistableResonator { .. }, Phase::Rest) => {
                self.resonator_rest(st, syns, &event, rng, changes)
            }
            (NeuronKind::BistableResonator { .. }, Phase::Tonic) => {
                self.bistable_resonator_tonic(st, syns, &event, rng, changes)
            }
            // An integrator at rest asked to be woken for a modulator-driven threshold crossing.
            _ => self.integrator(st, syns, &event, rng, changes),
        }
    }

    /// Whether a neuron with these parameters and receptors can draw its random outside input itself (see
    /// [`crate::background`]): a monostable integrator without membrane noise, and without modulators that move its
    /// potential or threshold. Others need it as messages.
    pub fn draws_background(neuron: &NeuronParams, receptors: &[Receptor]) -> bool {
        matches!(neuron.kind, NeuronKind::MonostableIntegrator)
            && neuron.noise_mv == 0.0
            && receptors.iter().all(|r| r.direct_mv == 0.0 && r.threshold == 0.0)
    }

    /// The random input the neuron draws itself has changed (or begun): looks ahead anew.
    #[cold]
    pub fn on_background<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        now: SimTime,
        change: impl FnOnce(&mut Background),
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let mut outcome = self.on_modulation(st, syns, now, rng, changes);
        if let Some(own) = &mut st.background.0 {
            st.u = own.come_to(now);
            own.way.settle(&mut st.currents);
            self.elapse(st, now);
        }
        let refractory_until = self.refractory_end(st).filter(|&until| now <= until);
        change(&mut st.background);
        if let Some(own) = &mut st.background.0 {
            own.begin(self.neuron, &st.currents, now, st.u, refractory_until);
            outcome.wakeup = self.look_ahead(st, now);
            outcome
        } else {
            // From now on it needs to be woken as any other neuron.
            let plain = self.on_modulation(st, syns, now, rng, changes);
            Outcome {
                spike: outcome.spike.or(plain.spike),
                ..plain
            }
        }
    }

    /// A modulator has just reached the neuron (for modulators with direct-potential receptors): re-evaluates the
    /// threshold and any predicted crossing. Unlike [`Self::on_wakeup`], it never produces a tonic spike.
    pub fn on_modulation<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        now: SimTime,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let mut room = None;
        let event = Event {
            now,
            value: None,
            synapse: None,
            fx: self.effects(now, &mut room),
            current: None,
            depressed: false,
        };
        match (self.neuron.kind, st.phase) {
            (_, Phase::Tonic) => Outcome::quiet(st.u),
            (NeuronKind::MonostableResonator(_) | NeuronKind::BistableResonator { .. }, _) => {
                self.resonator_rest(st, syns, &event, rng, changes)
            }
            _ => self.integrator(st, syns, &event, rng, changes),
        }
    }

    // ----- shared pieces -----

    /// Advances intrinsic plasticity to `now` and returns the time since the last update in ms.
    pub(crate) fn elapse(&self, st: &mut NeuronState, now: SimTime) -> f64 {
        let dt = since_ms(now, st.last_event);
        self.neuron.intrinsic.advance(&mut st.b, &mut st.h, &mut st.rate_hz, dt);
        if st.theta != 0.0
            && let Some(a) = &self.neuron.threshold_adaptation
        {
            st.theta *= decay(dt, a.tau_ms);
        }
        st.last_event = now;
        dt
    }

    /// A monostable integrator stays at its reset potential until its absolute refractory period ends, whatever flows into
    /// it. If that was in the last `dt` ms or is still to come: for how many ms its potential has been free since.
    #[inline]
    pub(crate) fn freed(&self, st: &NeuronState, now: SimTime, dt: f64) -> Option<f64> {
        let free = since_ms(now, self.refractory_end(st)?);
        (free < dt && self.neuron.kind == NeuronKind::MonostableIntegrator).then_some(free)
    }

    /// As [`Self::elapse`], but returns the time in which the potential moves from where it is then (see
    /// [`Self::freed`]).
    fn elapse_free(&self, st: &mut NeuronState, now: SimTime) -> f64 {
        let dt = self.elapse(st, now);
        let Some(free) = self.freed(st, now, dt) else {
            return dt;
        };
        currents::fade(&mut st.currents, dt - free);
        st.u = self.neuron.reset();
        free
    }

    /// The neuron's three-factor learning receptor, if any.
    fn three_factor(&self, rule: u16) -> Option<(u16, ThreeFactor)> {
        let bit = 1u64.checked_shl(u32::from(rule)).unwrap_or(0);
        self.receptors
            .iter()
            .filter(|r| r.rules == 0 || r.rules & bit != 0)
            .find_map(|r| r.three_factor.map(|tf| (r.modulator, tf)))
    }

    /// Brings a synapse up to `now`: first the three-factor weight change accumulated since its last update
    /// (`rate·e₀·∫ e^(−(s−t₀)/τe)·c(s) ds`, exact), then decay, noise, release sums and traces. `factors` are only for
    /// synapses with the same parameters.
    pub(crate) fn catch_up<R: Rng + ?Sized>(
        &self,
        syn: &mut Synapse,
        index: u32,
        now: SimTime,
        factors: &mut Factors,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) {
        if syn.last == now {
            return; // it is
        }
        let params = &self.synapses[usize::from(syn.params)];
        if let Some((kind, tf)) = self.three_factor(params.rule)
            && syn.eligibility != 0.0
        {
            let e0 = f64::from(syn.eligibility);
            let integral = self.modulators.decayed_integral(kind, syn.last, now, tf.eligibility_ms);
            syn.eligibility = (e0 * decay(since_ms(now, syn.last), tf.eligibility_ms)) as f32;
            let dw = tf.rate * e0 * integral / 1e3; // integral in concentration·ms; rate per second
            if dw != 0.0 {
                let before = syn.weight;
                syn.weight = params.limit.apply(f64::from(before) + dw) as f32;
                changes.push(WeightChange {
                    synapse: index,
                    before,
                    after: syn.weight,
                });
            }
        }
        let growth = params.scaling.map(|s| s.growth(since_ms(now, syn.last)));
        let extra_ms = self.extra_decay_ms(params, syn.last, now);
        syn.advance_with(params, now, extra_ms, factors, rng);
        if let Some(factor) = growth {
            self.scale(syn, index, factor, changes);
        }
    }

    /// Multiplies a weight by a synaptic-scaling factor, within its limits.
    fn scale(&self, syn: &mut Synapse, index: u32, factor: f64, changes: &mut Vec<WeightChange>) {
        let before = syn.weight;
        let limit = self.synapses[usize::from(syn.params)].limit;
        syn.weight = limit.apply(f64::from(before) * factor) as f32;
        if syn.weight != before {
            changes.push(WeightChange {
                synapse: index,
                before,
                after: syn.weight,
            });
        }
    }

    /// How much longer than `[t0, now]` a synapse's weight decays over that interval, from the receptors with a
    /// `decay` effect that apply to its rule: `Σ α_δ·∫ c(s) ds`, in ms. A rate `(1 + α_δ·c)/τ` decays by
    /// `exp(−(Δt + α_δ·∫c)/τ)`.
    fn extra_decay_ms(&self, params: &SynapseParams, t0: SimTime, now: SimTime) -> f64 {
        if matches!(params.decay, WeightDecay::None) {
            return 0.0;
        }
        let bit = 1u64.checked_shl(u32::from(params.rule)).unwrap_or(0);
        self.receptors
            .iter()
            .filter(|r| r.decay != 0.0 && (r.rules == 0 || r.rules & bit != 0))
            .map(|r| r.decay * self.modulators.decayed_integral(r.modulator, t0, now, f64::INFINITY))
            .sum()
    }

    /// Applies an STDP change: to the eligibility trace for three-factor learning, otherwise to the weight
    /// (scaled by the plasticity modulation). Every rule is treated alike: a receptor with `rules` acts only on
    /// those rules, one without acts on all.
    fn learn(&self, syn: &mut Synapse, index: u32, dw: f64, fx: &Effects, changes: &mut Vec<WeightChange>) {
        if dw == 0.0 {
            return;
        }
        let params = &self.synapses[usize::from(syn.params)];
        if self.three_factor(params.rule).is_some() {
            syn.eligibility += dw as f32;
            return;
        }
        let gain = fx.plasticity_for(params.rule);
        let before = syn.weight;
        syn.weight = params.limit.apply(f64::from(before) + dw * gain) as f32;
        if syn.weight != before {
            changes.push(WeightChange {
                synapse: index,
                before,
                after: syn.weight,
            });
        }
    }

    /// The refractoriness kernel at `now`: `None` during the absolute refractory period, otherwise `η ≤ 0`.
    pub(crate) fn refractoriness(&self, st: &NeuronState, now: SimTime) -> Option<f64> {
        let Some(fired) = st.last_fire else {
            return Some(0.0);
        };
        let s = since_ms(now, fired) - self.neuron.refractory_ms;
        (s > 0.0).then(|| -self.neuron.base_refractoriness / s)
    }

    /// When the absolute refractory period ends.
    fn refractory_end(&self, st: &NeuronState) -> Option<SimTime> {
        st.last_fire
            .map(|t| t.saturating_add(duration_ms(self.neuron.refractory_ms)))
    }

    /// A spike: counts it, updates intrinsic plasticity, applies STDP potentiation to every synapse that carried a
    /// signal since the previous spike, then synaptic normalization and scaling.
    fn fire<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) {
        let now = event.now;
        let since_previous = st.last_fire.map(|f| since_ms(now, f));
        let previous = st.last_fire.unwrap_or(SimTime::ZERO);
        // The triplet rules' postsynaptic traces just before this spike (they are kept as of the previous one).
        self.for_triplet_rules(&mut st.post, |t, trace| t.decayed(trace, since_previous.unwrap_or(0.0)));
        st.spikes += 1;
        st.last_fire = Some(now);
        if let Some(a) = self.neuron.adaptation {
            currents::add(&mut st.currents, a.tau_ms, -a.amount_mv, None);
        }
        self.neuron.intrinsic.on_spike(&mut st.b, &mut st.h, &mut st.rate_hz);
        if let Some(a) = &self.neuron.threshold_adaptation {
            st.theta += a.amount_mv;
        }
        // A run that is updated several synapses at once is scaled in the same go: nothing between the two concerns it. But
        // changes come in this order: those of learning in all runs, then those of scaling.
        let mut scaled = Vec::with_capacity(if self.reports { syns.len() } else { 0 });
        for r in 0..syns.runs().len() {
            let run = syns.runs()[r];
            let params = &self.synapses[run.params()];
            // (Without a learning rule there is nothing to potentiate.)
            if matches!(params.learning, LearningRule::None) {
                continue;
            }
            let trace = st.post.get(usize::from(params.rule)).copied().unwrap_or_default();
            if self.has_common(syns, r) {
                let spike = AtSpike {
                    now,
                    previous,
                    params,
                    gain: event.fx.plasticity_for(params.rule),
                    trace,
                    scale: params.scaling.map(Scaling::at_spike),
                    reports: self.reports,
                };
                let changes = Changes {
                    learning: changes,
                    scaling: &mut scaled,
                };
                syns.at_spike(r, &spike, changes);
                continue;
            }
            let (lower, upper) = params.limit.bounds();
            let mut factors = Factors::default();
            if let LearningRule::Triplet(t) = &params.learning {
                for i in syns.numbers(r) {
                    let slot = run.slot(i);
                    // All pairs count: every earlier signal, not only those since the previous spike, and the trace
                    // isn't cleared. (Its stored value only decays, so a negligible one stays negligible.)
                    if syns.trace(slot) < NEGLIGIBLE_TRACE {
                        continue;
                    }
                    let mut syn = syns.load(slot);
                    self.catch_up(&mut syn, i, now, &mut factors, rng, changes);
                    let dw = t.potentiation(f64::from(syn.trace[0]), trace, f64::from(syn.weight), lower, upper);
                    syn.count = 0;
                    self.learn(&mut syn, i, dw, event.fx, changes);
                    syns.store(slot, &syn);
                }
                continue;
            }
            for i in syns.numbers(r) {
                let slot = run.slot(i);
                if !syns.has_signals(slot) {
                    continue;
                }
                let mut syn = syns.load(slot);
                self.catch_up(&mut syn, i, now, &mut factors, rng, changes);
                let dw = params.learning.potentiation(
                    f64::from(syn.trace[0]),
                    f64::from(syn.trace[1]),
                    syn.count,
                    f64::from(syn.weight),
                    lower,
                    upper,
                );
                syn.reset_traces();
                self.learn(&mut syn, i, dw, event.fx, changes);
                syns.store(slot, &syn);
            }
        }
        self.for_triplet_rules(&mut st.post, |t, trace| t.spiked(trace));
        self.normalize(syns, now, since_previous, rng, changes);
        for r in 0..syns.runs().len() {
            let run = syns.runs()[r];
            let Some(scaling) = self.synapses[run.params()].scaling else {
                continue;
            };
            if self.has_common(syns, r) {
                let end = scaled.partition_point(|c: &WeightChange| c.synapse < syns.numbers(r).end);
                changes.extend(scaled.drain(..end));
                continue;
            }
            let factor = scaling.at_spike();
            let mut factors = Factors::default();
            for i in syns.numbers(r) {
                let slot = run.slot(i);
                let mut syn = syns.load(slot);
                self.catch_up(&mut syn, i, now, &mut factors, rng, changes);
                self.scale(&mut syn, i, factor, changes);
                syns.store(slot, &syn);
            }
        }
    }

    /// Whether the synapses in a run are updated several at once when the neuron spikes ([`Synapses::at_spike`]).
    fn has_common(&self, syns: &Synapses, r: usize) -> bool {
        syns.has_common(r) && self.three_factor(self.synapses[syns.runs()[r].params()].rule).is_none()
    }

    /// Changes the neuron's postsynaptic trace (by learning-rule index) for each triplet rule of the network.
    fn for_triplet_rules(&self, traces: &mut Vec<PostTrace>, change: impl Fn(&TripletStdp, PostTrace) -> PostTrace) {
        let is_triplet = |p: &SynapseParams| matches!(p.learning, LearningRule::Triplet(_)) && p.rule != u16::MAX;
        for (k, p) in self.synapses.iter().enumerate() {
            let LearningRule::Triplet(t) = &p.learning else {
                continue;
            };
            // Each rule once. (Synapse types that share one are mostly next to each other.)
            if !is_triplet(p) || self.synapses[k + 1..].iter().any(|q| q.rule == p.rule && is_triplet(q)) {
                continue;
            }
            let i = usize::from(p.rule);
            if traces.len() <= i {
                traces.resize(i + 1, PostTrace::default());
            }
            traces[i] = change(t, traces[i]);
        }
    }

    /// Synaptic normalization: brings the total weight of each group of normalized synapses (those with the same
    /// [`Normalization`](crate::synapse::Normalization)) back to its target, by shifting them all by equal amounts
    /// (subtractive) or scaling them (multiplicative). A weight that reaches a limit stops there and the rest goes to
    /// the others (a few rounds at most). With a time constant, the total moves only part of the way.
    /// `since_ms` is the time since the previous spike (`None` for the first).
    fn normalize<R: Rng + ?Sized>(
        &self,
        syns: &mut Synapses,
        now: SimTime,
        since_ms: Option<f64>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) {
        if !syns.runs().iter().any(|run| self.synapses[run.params()].normalize) {
            return;
        }
        let mut groups: Vec<crate::synapse::Normalization> = Vec::new();
        for p in self.synapses.iter().filter(|p| p.normalize) {
            if !groups.contains(&p.normalization) {
                groups.push(p.normalization);
            }
        }
        for g in groups {
            self.normalize_group(g, syns, now, since_ms, rng, changes);
        }
    }

    fn normalize_group<R: Rng + ?Sized>(
        &self,
        g: crate::synapse::Normalization,
        syns: &mut Synapses,
        now: SimTime,
        since_ms: Option<f64>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) {
        let mut before: Vec<(Slot, f32)> = Vec::new();
        let (mut total, mut equilibrium) = (0.0f64, 0.0f64);
        for r in 0..syns.runs().len() {
            let run = syns.runs()[r];
            let p = &self.synapses[run.params()];
            if !(p.normalize && p.normalization == g) {
                continue;
            }
            let mut factors = Factors::default();
            for i in syns.numbers(r) {
                let slot = run.slot(i);
                let mut syn = syns.load(slot);
                self.catch_up(&mut syn, i, now, &mut factors, rng, changes);
                total += f64::from(syn.weight);
                equilibrium += f64::from(syn.equilibrium);
                before.push((slot, syn.weight));
                syns.store(slot, &syn);
            }
        }
        if before.is_empty() {
            return;
        }
        let full = g.target.unwrap_or(equilibrium);
        let fraction = match (g.time_ms, since_ms) {
            (Some(tau), Some(dt)) => 1.0 - decay(dt, tau),
            _ => 1.0,
        };
        let target = total + (full - total) * fraction;
        let tolerance = 1e-5 * target.abs().max(1e-6);
        let mut excess = total - target;
        for _ in 0..8 {
            if excess.abs() <= tolerance {
                break;
            }
            // The synapses that can still move in the needed direction.
            let lowering = excess > 0.0;
            let free = |syn: &Synapse| {
                let (lower, upper) = self.synapses[usize::from(syn.params)].limit.bounds();
                let w = f64::from(syn.weight);
                if lowering { w > lower } else { w < upper }
            };
            let movable: f64 = before
                .iter()
                .map(|&(slot, _)| syns.load(slot))
                .filter(|syn| free(syn))
                .map(|syn| if g.multiplicative { f64::from(syn.weight) } else { 1.0 })
                .sum();
            if movable <= 0.0 {
                break;
            }
            // Subtractive: the same shift for each; multiplicative: a shift in proportion to the weight.
            let per_unit = excess / movable;
            for &(slot, _) in &before {
                let mut syn = syns.load(slot);
                if !free(&syn) {
                    continue;
                }
                let limit = self.synapses[usize::from(syn.params)].limit;
                let old = f64::from(syn.weight);
                let shift = if g.multiplicative { per_unit * old } else { per_unit };
                syn.weight = limit.apply(old - shift) as f32;
                excess -= old - f64::from(syn.weight);
                syns.store(slot, &syn);
            }
        }
        for (slot, w) in before {
            let after = syns.load(slot).weight;
            if after != w {
                changes.push(WeightChange {
                    synapse: slot.index,
                    before: w,
                    after,
                });
            }
        }
    }

    /// STDP depression for a signal that arrived after the last spike, whether or not it causes a new one. Before the
    /// neuron's first spike only inhibitory STDP changes anything (its offset).
    fn depress(&self, st: &NeuronState, syns: &mut Synapses, event: &Event<'_>, changes: &mut Vec<WeightChange>) {
        if event.depressed {
            return;
        }
        let Some(slot) = event.synapse.filter(Slot::learns) else {
            return;
        };
        let mut syn = syns.load(slot);
        self.depress_synapse(st, &mut syn, slot.index, event.now, event.fx, changes);
        syns.store(slot, &syn);
    }

    /// [`Self::depress`] for a synapse that learns.
    #[inline]
    pub(crate) fn depress_synapse(
        &self,
        st: &NeuronState,
        syn: &mut Synapse,
        index: u32,
        now: SimTime,
        fx: &Effects,
        changes: &mut Vec<WeightChange>,
    ) {
        let params = &self.synapses[usize::from(syn.params)];
        let (lower, upper) = params.limit.bounds();
        let weight = f64::from(syn.weight);
        let dw = match (&params.learning, st.last_fire) {
            (LearningRule::Triplet(t), last) => {
                let stored = st.post.get(usize::from(params.rule)).copied().unwrap_or_default();
                let since = last.map_or(0.0, |f| since_ms(now, f));
                t.depression(stored, since, weight, lower, upper)
            }
            (rule, Some(fired)) => rule.depression(since_ms(now, fired), weight, lower, upper),
            (rule, None) => rule.depression_before_any_spike(weight, lower),
        };
        self.learn(syn, index, dw, fx, changes);
    }

    /// What moves an integrator toward or away from its threshold between events, besides its own potential and
    /// currents, as (mV now, time constant in ms): direct-potential modulators, and threshold adaptation as it
    /// fades (a negative term).
    fn moving_terms(&self, st: &NeuronState, now: SimTime) -> Vec<(f64, f64)> {
        let mut terms: Vec<(f64, f64)> = self
            .receptors
            .iter()
            .filter(|r| r.direct_mv != 0.0)
            .map(|r| {
                (
                    r.direct_mv * self.modulators.level(r.modulator, now),
                    self.modulators.clearance_ms(r.modulator),
                )
            })
            .filter(|(m, _)| *m != 0.0)
            .collect();
        if st.theta != 0.0
            && let Some(a) = &self.neuron.threshold_adaptation
        {
            terms.push((-st.theta, a.tau_ms));
        }
        terms
    }

    /// For an integrator below threshold: when will its slow currents and direct-potential modulators carry it to
    /// `target`? Without currents, see [`Self::predict_direct_crossing`]. With them the potential is
    /// `u·e^(−t/τm) + Σ I·κ(t) + Σ m·e^(−t/τ)`: a bound rules most cases out cheaply, and the rest are scanned. The
    /// relative refractoriness as of `now`, which `target` has in it, fades meanwhile. (It is without bound right after the
    /// refractory period: held as it is, it would rule everything out.)
    #[inline]
    fn predict_crossing(&self, st: &NeuronState, u: f64, now: SimTime, target: f64) -> Wakeup {
        if st.currents.is_empty() {
            return self.predict_direct_crossing(st, u, now, target);
        }
        // Relative to the leak reversal, the potential decays toward 0 (the gates still see the real potential).
        let (v, leak) = (u, self.neuron.leak());
        let (base, free) = match st.last_fire {
            Some(fired) => (
                self.neuron.base_refractoriness,
                since_ms(now, fired) - self.neuron.refractory_ms,
            ),
            None => (0.0, 1.0),
        };
        let (u, target) = (u - leak, target - base / free - leak);
        let tau_m = self.neuron.decay_ms;
        let terms = self.moving_terms(st, now);
        let bound = u.max(0.0)
            + currents::excitatory_bound(&st.currents, tau_m)
            + terms.iter().map(|(m, _)| m.max(0.0)).sum::<f64>();
        if bound < target {
            return Wakeup::Cancel;
        }
        let f = |t: f64| {
            u * decay(t, tau_m)
                + currents::contribution(&st.currents, tau_m, t, v)
                + terms.iter().map(|(m, tau)| m * decay(t, *tau)).sum::<f64>()
                - base / (free + t)
        };
        let horizon = 5.0
            * st.currents
                .iter()
                .map(|c| c.tau_ms)
                .chain(terms.iter().map(|(_, tau)| *tau))
                .fold(tau_m, f64::max);
        // The scan holds each gate at its present opening; a gated current that raises the potential opens its gate
        // further, so while one could carry the neuron over, look again soon.
        let refresh = currents::gated_excitation(&st.currents).then_some(currents::GATE_REFRESH_MS);
        let until = refresh.unwrap_or(horizon);
        match (crossing::first_crossing_until(f, target, horizon, until), refresh) {
            (Some(t), Some(r)) => Wakeup::In(duration_ms(t.min(r)).max(SimDuration::NANOSECOND)),
            (Some(t), None) => Wakeup::In(duration_ms(t).max(SimDuration::NANOSECOND)),
            (None, Some(r)) => Wakeup::In(duration_ms(r)),
            (None, None) => Wakeup::Cancel,
        }
    }

    /// For an integrator below threshold: when will direct-potential modulators carry `u + m(t)` to `target`?
    /// `u` decays with the membrane time constant and each modulator's contribution with its clearance time
    /// constant; future releases arrive as their own events, so they needn't be predicted.
    #[inline(always)]
    fn predict_direct_crossing(&self, st: &NeuronState, u: f64, now: SimTime, target: f64) -> Wakeup {
        if self.receptors.is_empty() && st.theta == 0.0 {
            return Wakeup::Keep;
        }
        self.predict_moved_crossing(st, u, now, target)
    }

    fn predict_moved_crossing(&self, st: &NeuronState, u: f64, now: SimTime, target: f64) -> Wakeup {
        let leak = self.neuron.leak();
        let (u, target) = (u - leak, target - leak);
        let terms = self.moving_terms(st, now);
        let decays = self.neuron.decay_ms.is_finite();
        let crossing = match terms.as_slice() {
            [] => return Wakeup::Keep,
            // Falling from below a target above rest, with a pull downward besides (mostly an adapted threshold).
            [(m, tau_m)] if *m < 0.0 && u < target && target > 0.0 && tau_m.is_finite() && decays => {
                return Wakeup::Cancel;
            }
            [(m, tau_m)] => crossing::two_exponentials(u, self.neuron.decay_ms, *m, *tau_m, target),
            _ => {
                let f = |t: f64| {
                    u * decay(t, self.neuron.decay_ms) + terms.iter().map(|(m, tau)| m * decay(t, *tau)).sum::<f64>()
                };
                let horizon = 5.0 * terms.iter().map(|(_, tau)| *tau).fold(self.neuron.decay_ms, f64::max);
                crossing::first_crossing(f, target, horizon)
            }
        };
        match crossing {
            Some(t) => Wakeup::In(duration_ms(t).max(SimDuration::NANOSECOND)),
            None => Wakeup::Cancel,
        }
    }

    // ----- integrators -----

    /// The threshold of a neuron that draws its own random input.
    pub(crate) fn own_threshold(&self, st: &NeuronState) -> background::Threshold {
        let adaptation = self.neuron.threshold_adaptation.as_ref();
        let refractoriness = st.last_fire.map_or(0.0, |_| self.neuron.base_refractoriness);
        background::Threshold {
            fixed_mv: self.neuron.threshold_mv - st.b - st.h,
            adapted_mv: adaptation.map_or(0.0, |_| st.theta),
            adaptation_ms: adaptation.map_or(1.0, |a| a.tau_ms),
            since: st.last_event,
            refractoriness,
            free: if refractoriness == 0.0 {
                SimTime::ZERO // (not needed)
            } else {
                self.refractory_end(st).unwrap_or(SimTime::ZERO)
            },
        }
    }

    /// For a neuron that draws its own random input: goes through it up to `limit` (not included), or to the first spike
    /// it causes before, and returns that. After a spike, call it again for the rest.
    ///
    /// Until where it is called doesn't change the neuron's course.
    pub fn run_background<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        limit: SimTime,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Option<(SimTime, Outcome)> {
        loop {
            let threshold = self.own_threshold(st);
            let own = st.background.0.as_mut()?;
            match own.walk::<false>(self.neuron, &mut st.currents, &threshold, limit, &mut 0.0) {
                background::Stop::Limit => return None,
                background::Stop::Slow => {
                    let now = own.way.at();
                    self.elapse(st, now);
                    currents::drop_negligible(&mut st.currents);
                }
                background::Stop::Threshold { before, after } => {
                    return Some(self.reach_threshold(st, syns, (before, after), rng, changes));
                }
            }
        }
    }

    /// A neuron that draws its own random input has got to its threshold with that, or with its currents.
    pub(crate) fn reach_threshold<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        potentials: (f64, f64),
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> (SimTime, Outcome) {
        let own = st.background.0.as_ref().expect("it draws its own input");
        let now = own.way.at();
        own.way.settle(&mut st.currents);
        let mut room = None;
        let event = Event {
            now,
            value: None,
            synapse: None,
            fx: self.effects(now, &mut room),
            current: None,
            depressed: false,
        };
        (now, self.fire_own(st, syns, &event, potentials, rng, changes))
    }

    /// Brings a monostable integrator without membrane noise up to `now`, if nothing has happened to it since its last
    /// update, and it doesn't fire on the way.
    pub(crate) fn bring_to(&self, st: &mut NeuronState, now: SimTime) {
        let p = self.neuron;
        if let Some(own) = &mut st.background.0 {
            st.u = own.come_to(now);
            own.way.settle(&mut st.currents);
            self.elapse(st, now);
        } else {
            let dt = self.elapse_free(st, now);
            let from_currents = currents::advance(&mut st.currents, p.decay_ms, dt, st.u);
            let decayed = p.leak() + (st.u - p.leak()) * decay(dt, p.decay_ms) + from_currents;
            st.u = decayed.max(p.min_potential_mv);
        }
        if self.refractoriness(st, now).is_none() {
            st.u = p.reset();
        }
    }

    /// Has a neuron go on with its own random input from the state it is in.
    pub(crate) fn begin_background(&self, st: &mut NeuronState, now: SimTime) {
        let refractory_until = self.refractory_end(st).filter(|&until| now <= until);
        if let Some(own) = &mut st.background.0 {
            own.begin(self.neuron, &st.currents, now, st.u, refractory_until);
        }
    }

    /// For a neuron that draws its own random input and has been taken through it up to `now` without looking ahead
    /// ([`Self::wakes`]): when it has to be woken, if nothing else happens.
    pub fn next_wakeup(&self, st: &mut NeuronState, now: SimTime) -> Wakeup {
        self.look_ahead(st, now)
    }

    /// The spike of a neuron that draws its own random input, whose potential went from `before` to `after`.
    fn fire_own<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        (before, after): (f64, f64),
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let p = self.neuron;
        let raised = self.refractoriness(st, event.now).unwrap_or(0.0) + st.excitability();
        let rise = rise_delay_ms(before + raised, after + raised, p.threshold_mv, p.rise_ms);
        self.elapse(st, event.now);
        self.fire(st, syns, event, rng, changes);
        currents::drop_negligible(&mut st.currents);
        st.u = p.reset();
        let until = self.refractory_end(st);
        if let Some(own) = &mut st.background.0 {
            own.begin(p, &st.currents, event.now, st.u, until);
        }
        Outcome::spike(duration_ms(rise), st.u)
    }

    /// An event at a neuron that draws its own random input: input from elsewhere, or a wake-up.
    #[inline(never)]
    fn integrate_background<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let now = event.now;
        let mut spike = None;
        while let Some((at, fired)) =
            self.run_background(st, syns, now.saturating_add(SimDuration::NANOSECOND), rng, changes)
        {
            debug_assert!(
                at == now || !self.wakes,
                "it looked ahead, and didn't see its spike at {at}"
            );
            spike = spike.or(fired.spike);
        }
        let mut outcome = if event.value.is_some() {
            let threshold = self.own_threshold(st).at(now);
            self.take_input(st, syns, event, threshold, rng, changes)
        } else {
            let own = st.background.0.as_ref().expect("it draws its own input");
            Outcome::quiet(own.way.potential_at(now, self.neuron))
        };
        outcome.spike = spike.or(outcome.spike);
        if let Some(own) = &st.background.0 {
            st.u = own.way.potential_at(now, self.neuron); // (only to be shown)
        }
        if self.wakes
            && let Some(own) = &st.background.0
        {
            outcome.wakeup = if outcome.spike.is_none() && own.spare_mv >= 0.0 && now < own.until {
                Wakeup::Keep
            } else {
                self.look_ahead(st, now)
            };
        }
        outcome
    }

    /// Input from elsewhere for a neuron that draws its own random input, and has gone through that up to now, when its
    /// threshold is this.
    #[inline(always)]
    pub(crate) fn take_input<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        threshold: f64,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let p = self.neuron;
        let now = event.now;
        self.depress(st, syns, event, changes);
        let own = st.background.0.as_mut().expect("it draws its own input");
        let met = own.come_to(now);
        let refractory_until = own.way.refractory_until;
        let before = if refractory_until.is_some() { p.reset() } else { met };
        let value = event.value.unwrap_or(0.0);
        let jump = if event.synapse.is_some() {
            p.synaptic_jump(value, before)
        } else {
            value
        };
        let after = if refractory_until.is_some() {
            before
        } else {
            (before + jump).max(p.min_potential_mv)
        };
        let fires = refractory_until.is_none() && after >= threshold;
        // A gate is only followed in a straight line from where the potential was: a jump needs a new start.
        let anew = event.current.is_some() || fires || currents::gated_excitation(&st.currents);
        if anew {
            own.way.settle(&mut st.currents);
        }
        let (mut charge, mut tau_ms) = (0.0, 1.0);
        if let Some((c, q)) = event.current {
            // With a reversal potential, the driving force is taken at arrival and held for the current's course.
            (charge, tau_ms) = (p.synaptic_jump(q, before), c.tau_ms);
            currents::add(&mut st.currents, tau_ms, charge, c.gate);
        }
        if self.wakes {
            own.note_input(&st.currents, p.decay_ms, now, jump, charge, tau_ms);
        }
        if fires {
            return self.fire_own(st, syns, event, (before, after), rng, changes);
        }
        if anew {
            own.begin(p, &st.currents, now, after, refractory_until);
        } else {
            own.jump(after - met);
        }
        let eta = self.refractoriness(st, now).unwrap_or(0.0);
        Outcome::quiet((after + eta).max(p.min_potential_mv))
    }

    /// For a neuron that draws its own random input: when to wake it, if nothing else happens before. That is when a
    /// signal or a slow current takes it over the threshold, or, if none does for a while, when to look again.
    fn look_ahead(&self, st: &mut NeuronState, now: SimTime) -> Wakeup {
        let threshold = self.own_threshold(st);
        let Some(own) = &mut st.background.0 else {
            return Wakeup::Cancel;
        };
        // The longer the last look was good for, the further this one goes: each takes the neuron through all signals.
        let last = own.reach_ms;
        let lasted = last - since_ms(own.until, now) as f32;
        let reach = if lasted >= last { 2.0 * last } else { 1.5 * lasted };
        let limit = now.saturating_add(duration_ms(f64::from(reach.clamp(LOOK_MS.0, LOOK_MS.1))));
        let mut copied = [Current {
            tau_ms: 1.0,
            level: 0.0,
            gate: None,
        }; background::MAX_CURRENTS];
        let currents = &mut copied[..st.currents.len()];
        currents.copy_from_slice(&st.currents);
        let mut ahead = (**own).clone();
        let mut spare = f64::INFINITY;
        let stop = ahead.walk::<true>(self.neuron, currents, &threshold, limit, &mut spare);
        let at = if stop == background::Stop::Limit {
            limit
        } else {
            ahead.way.at()
        };
        own.until = at.max(now.saturating_add(SimDuration::NANOSECOND));
        own.reach_ms = since_ms(own.until, now) as f32;
        own.spare_mv = match stop {
            background::Stop::Threshold { .. } => 0.0,
            // (Less a little, for rounding.)
            _ => (spare - 1e-3) as f32,
        };
        Wakeup::In(own.until.saturating_duration_since(now))
    }

    /// Monostable integrator, and bistable integrator at rest.
    fn integrator<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        if !st.background.is_empty() {
            return self.integrate_background(st, syns, event, rng, changes);
        }
        let p = self.neuron;
        let now = event.now;
        let since = since_ms(now, st.last_event);
        let dt = self.elapse_free(st, now);
        let from_currents = currents::advance(&mut st.currents, p.decay_ms, dt, st.u);
        let d = decay(dt, p.decay_ms);
        // Membrane noise is exact Ornstein–Uhlenbeck: its spread saturates at σ·√(τ/2) however long the gap.
        let noise = if dt > 0.0 {
            ou_noise(p.noise_mv, dt, d, rng)
        } else {
            // (Drawn while it is refractory, too, so that random numbers don't depend on who is.)
            ou_noise(p.noise_mv, since, 1.0, rng);
            0.0
        };
        let leak = p.leak();
        let decayed = (leak + (st.u - leak) * d + noise + from_currents).max(p.min_potential_mv);
        if let Some((c, q)) = event.current {
            // With a reversal potential, the driving force is taken at arrival and held for the current's course.
            currents::add(&mut st.currents, c.tau_ms, p.synaptic_jump(q, decayed), c.gate);
        }
        let value = event.value.map(|v| {
            if event.synapse.is_some() {
                p.synaptic_jump(v, decayed)
            } else {
                v
            }
        });
        let threshold = p.threshold_mv * event.fx.threshold;
        let direct = event.fx.direct_mv;
        let Some(eta) = self.refractoriness(st, now) else {
            // Absolute refractory period: the potential is held at the reset potential and input is lost (v1). A
            // direct modulator may still push it over when the period ends, so look again then.
            st.u = p.reset();
            self.depress(st, syns, event, changes);
            let driven = direct > 0.0 || st.currents.iter().any(|c| c.level > 0.0);
            let wakeup = match self.refractory_end(st) {
                Some(end) if driven => Wakeup::In(end.saturating_duration_since(now).max(SimDuration::NANOSECOND)),
                _ => Wakeup::Keep,
            };
            return Outcome {
                wakeup,
                ..Outcome::quiet(st.u)
            };
        };
        let reached = (value.unwrap_or(0.0) + decayed).max(p.min_potential_mv);
        let effective = reached + eta + st.excitability() + direct;
        // A bistable neuron's potential is capped at its threshold (as in v1), but only once it is known whether it fires:
        // the least refractoriness, or a raised threshold, would keep a capped one from it forever.
        let updated = match p.kind {
            NeuronKind::BistableIntegrator { .. } => reached.min(threshold),
            _ => reached,
        };
        if effective < threshold {
            st.u = updated;
            self.depress(st, syns, event, changes);
            return Outcome {
                wakeup: self.predict_crossing(st, updated, now, threshold - eta - st.b - st.h),
                ..Outcome::quiet((updated + eta).max(p.min_potential_mv))
            };
        }

        let rise = duration_ms(rise_delay_ms(
            decayed + eta + st.excitability() + direct,
            effective,
            threshold,
            p.rise_ms,
        ));
        // The input that makes it fire came after the previous spike too: it is depressed like any other (the
        // last straw isn't exempt), then potentiated with the rest at this spike.
        self.depress(st, syns, event, changes);
        self.fire(st, syns, event, rng, changes);
        match p.kind {
            NeuronKind::BistableIntegrator { tonic_rate_hz, .. } => {
                // Into the limit cycle: the potential stays, tonic spikes follow at the tonic rate.
                st.u = updated;
                st.phase = Phase::Tonic;
                Outcome {
                    transition: Some(Transition::StartedTonic),
                    wakeup: Wakeup::In(duration_ms(1e3 / tonic_rate_hz)),
                    ..Outcome::spike(rise, updated)
                }
            }
            _ => {
                st.u = p.reset();
                // Slow excitatory currents may carry it over again once the refractory period ends: look then, as the
                // potential stays where it is until.
                let wakeup = match self.refractory_end(st) {
                    Some(end) if st.currents.iter().any(|c| c.level > 0.0) => {
                        Wakeup::In(end.saturating_duration_since(now).max(SimDuration::NANOSECOND))
                    }
                    _ => Wakeup::Keep,
                };
                Outcome {
                    wakeup,
                    ..Outcome::spike(rise, st.u)
                }
            }
        }
    }

    /// Bistable integrator while tonic. Inputs keep adding to the potential (v1 dropped them, discrepancy 4);
    /// each wake-up is a tonic spike, after which firing stops if the potential has decayed below the resting
    /// threshold.
    fn bistable_integrator_tonic<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        tonic_rate_hz: f64,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let p = self.neuron;
        let NeuronKind::BistableIntegrator {
            resting_threshold_mv, ..
        } = p.kind
        else {
            unreachable!()
        };
        let now = event.now;
        let dt = self.elapse(st, now);
        let from_currents = currents::advance(&mut st.currents, p.decay_ms, dt, st.u);
        let d = decay(dt, p.decay_ms);
        // Membrane noise is exact Ornstein–Uhlenbeck: its spread saturates at σ·√(τ/2) however long the gap.
        let leak = p.leak();
        let decayed =
            (leak + (st.u - leak) * d + ou_noise(p.noise_mv, dt, d, rng) + from_currents).max(p.min_potential_mv);
        if let Some((c, q)) = event.current {
            // With a reversal potential, the driving force is taken at arrival and held for the current's course.
            currents::add(&mut st.currents, c.tau_ms, p.synaptic_jump(q, decayed), c.gate);
        }
        let value = event.value.map(|v| {
            if event.synapse.is_some() {
                p.synaptic_jump(v, decayed)
            } else {
                v
            }
        });
        st.u = (value.unwrap_or(0.0) + decayed)
            .max(p.min_potential_mv)
            .min(p.threshold_mv * event.fx.threshold);
        if value.is_some() {
            self.depress(st, syns, event, changes);
            return Outcome::quiet(st.u);
        }
        // A tonic spike.
        self.fire(st, syns, event, rng, changes);
        if st.u + st.excitability() + event.fx.direct_mv < resting_threshold_mv * event.fx.threshold {
            st.phase = Phase::Rest;
            Outcome {
                transition: Some(Transition::Rested),
                wakeup: Wakeup::Cancel,
                ..Outcome::spike(SimDuration::ZERO, st.u)
            }
        } else {
            Outcome {
                wakeup: Wakeup::In(duration_ms(1e3 / tonic_rate_hz)),
                ..Outcome::spike(SimDuration::ZERO, st.u)
            }
        }
    }

    // ----- resonators -----

    /// Advances the damped oscillator `z = x + i·u` by `dt` ms: `z ← z·e^((b + iω)·dt)`.
    fn rotate(st: &mut NeuronState, dt: f64, r: Resonance) {
        let k = (r.rate() * dt).exp();
        let (s, c) = (r.omega() * dt).sin_cos();
        let (x, y) = (st.x, st.u);
        st.x = k * (x * c - y * s);
        st.u = k * (x * s + y * c);
    }

    fn resonance(&self) -> Resonance {
        match self.neuron.kind {
            NeuronKind::MonostableResonator(r) | NeuronKind::BistableResonator { resonance: r, .. } => r,
            _ => unreachable!("not a resonator"),
        }
    }

    /// A resonator below threshold (monostable resonators always; bistable resonators at rest).
    fn resonator_rest<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let p = self.neuron;
        let r = self.resonance();
        let now = event.now;
        let dt = self.elapse(st, now);
        Self::rotate(st, dt, r);
        st.u += wiener(p.noise_mv, dt, rng);

        let Some(eta) = self.refractoriness(st, now) else {
            // Absolute refractory period: inputs are lost; look again when it ends.
            self.depress(st, syns, event, changes);
            let end = self.refractory_end(st).unwrap_or(now);
            return Outcome {
                wakeup: Wakeup::In(end.saturating_duration_since(now).max(SimDuration::NANOSECOND)),
                ..Outcome::quiet(st.u)
            };
        };
        if let Some(value) = event.value {
            st.u += value; // a pulse kicks the voltage-like component
        }

        let target = p.threshold_mv * event.fx.threshold - eta - st.excitability() - event.fx.direct_mv;
        if st.u < target {
            self.depress(st, syns, event, changes);
            // Will the oscillation carry it over the threshold before the next input? (The refractoriness and
            // intrinsic plasticity are held at their current values for the prediction.)
            let wakeup = match crossing::damped_oscillator(st.x, st.u, r.rate(), r.omega(), target) {
                Some(t) => Wakeup::In(duration_ms(t).max(SimDuration::NANOSECOND)),
                None => Wakeup::Cancel,
            };
            return Outcome {
                wakeup,
                ..Outcome::quiet(st.u + eta)
            };
        }

        // The input that makes it fire came after the previous spike too: it is depressed like any other (the
        // last straw isn't exempt), then potentiated with the rest at this spike.
        self.depress(st, syns, event, changes);
        self.fire(st, syns, event, rng, changes);
        match p.kind {
            NeuronKind::BistableResonator { cycle_mv, .. } => {
                // Onto the limit cycle, at its peak; the next tonic spike is one period later.
                st.phase = Phase::Tonic;
                st.angle = FRAC_PI_2;
                st.x = 0.0;
                st.u = cycle_mv;
                Outcome {
                    transition: Some(Transition::StartedTonic),
                    wakeup: Wakeup::In(duration_ms(r.period_ms())),
                    ..Outcome::spike(SimDuration::ZERO, cycle_mv)
                }
            }
            _ => {
                st.x = 0.0;
                st.u = p.reset();
                Outcome {
                    wakeup: Wakeup::Cancel,
                    ..Outcome::spike(SimDuration::ZERO, st.u)
                }
            }
        }
    }

    /// A bistable resonator on its limit cycle. Wake-ups are tonic spikes at the cycle's peak. A pulse moves the
    /// state off the cycle: if it ends up inside the separatrix the neuron returns to rest; otherwise it is pulled
    /// back onto the cycle at the new phase (the cycle attracts much faster than an oscillation period).
    fn bistable_resonator_tonic<R: Rng + ?Sized>(
        &self,
        st: &mut NeuronState,
        syns: &mut Synapses,
        event: &Event<'_>,
        rng: &mut R,
        changes: &mut Vec<WeightChange>,
    ) -> Outcome {
        let NeuronKind::BistableResonator {
            resonance: r,
            cycle_mv,
            separatrix_mv,
        } = self.neuron.kind
        else {
            unreachable!()
        };
        let now = event.now;
        let dt = self.elapse(st, now);
        st.angle = (st.angle + r.omega() * dt).rem_euclid(TAU);

        let Some(value) = event.value else {
            // A tonic spike at the peak of the cycle.
            st.angle = FRAC_PI_2;
            st.x = 0.0;
            st.u = cycle_mv;
            self.fire(st, syns, event, rng, changes);
            return Outcome {
                wakeup: Wakeup::In(duration_ms(r.period_ms())),
                ..Outcome::spike(SimDuration::ZERO, cycle_mv)
            };
        };

        let (s, c) = st.angle.sin_cos();
        let x = cycle_mv * c;
        let y = cycle_mv * s + value;
        self.depress(st, syns, event, changes);
        if x.hypot(y) < separatrix_mv {
            // Knocked inside the separatrix: back to the resting focus, as a damped oscillation from here.
            st.phase = Phase::Rest;
            st.x = x;
            st.u = y;
            let mut outcome = self.resonator_rest(
                st,
                syns,
                &Event {
                    value: None,
                    synapse: None,
                    ..*event
                },
                rng,
                changes,
            );
            outcome.transition = Some(Transition::Rested);
            if outcome.spike.is_none() && outcome.wakeup == Wakeup::Keep {
                outcome.wakeup = Wakeup::Cancel;
            }
            return outcome;
        }
        st.angle = y.atan2(x).rem_euclid(TAU);
        st.x = cycle_mv * st.angle.cos();
        st.u = cycle_mv * st.angle.sin();
        let mut to_peak = (FRAC_PI_2 - st.angle).rem_euclid(TAU);
        if to_peak < 1e-12 {
            to_peak = TAU;
        }
        Outcome {
            wakeup: Wakeup::In(duration_ms(to_peak / r.omega())),
            ..Outcome::quiet(st.u)
        }
    }
}

/// One event being processed.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Event<'e> {
    pub(crate) now: SimTime,
    /// The (signed, weighted) input in mV, or `None` for a wake-up.
    pub(crate) value: Option<f64>,
    /// The synapse it came through, if any.
    pub(crate) synapse: Option<Slot>,
    /// Neuromodulator effects at this moment.
    pub(crate) fx: &'e Effects,
    /// A slow synapse's signal: its current and its charge in mV (`value` is then 0, unless the synapse is also fast).
    pub(crate) current: Option<(SynapticCurrent, f64)>,
    /// Whether [`Model::depress`] has been seen to already.
    pub(crate) depressed: bool,
}
