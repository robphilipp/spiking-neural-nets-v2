//! Synapses: weights, their decay and limits, stochastic release, and STDP traces.
//!
//! A synapse lives with the **receiving** neuron (decision 4). Everything about it is brought up to date lazily,
//! when a signal arrives or the neuron fires, using the time since *this synapse's* last update (v1 used the time
//! since the neuron's last input from any synapse, discrepancy 7).

use rand_core::Rng;
use tempo_core::SimTime;

use crate::currents::SynapticCurrent;
use crate::stdp::LearningRule;
use crate::units::{decay, ou_noise, since_ms, uniform};

/// Excitatory or inhibitory: a property of the synapse, so one neuron can have both kinds (decision 13).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Sign {
    /// Raises the receiver's membrane potential.
    Excitatory,
    /// Lowers it.
    Inhibitory,
}

impl Sign {
    /// `+1` or `-1`.
    pub fn factor(self) -> f64 {
        match self {
            Self::Excitatory => 1.0,
            Self::Inhibitory => -1.0,
        }
    }
}

/// How a weight relaxes toward its equilibrium between events (`WDF`).
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WeightDecay {
    /// No decay (`fnc=zer`).
    None,
    /// `factor = exp(-Δt/τ)` (`fnc=exp, dhl=τ`; v1 calls τ the "half-life", but uses it as a time constant).
    Exponential {
        /// Time constant in ms.
        tau_ms: f64,
    },
}

impl WeightDecay {
    /// The fraction of the distance from equilibrium that remains after `dt_ms`.
    pub fn factor(self, dt_ms: f64) -> f64 {
        match self {
            Self::None => 1.0,
            Self::Exponential { tau_ms } => decay(dt_ms, tau_ms),
        }
    }
}

/// Bounds on a weight (`WLF`). A weight is a magnitude, its sign the synapse's [`Sign`] (Dale's law), so it never
/// goes below zero, bounded or not.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WeightLimit {
    /// No bounds (`fnc=unb`) other than zero below.
    Unbounded,
    /// Clamp to `[lower, upper]` (`fnc=bnd`).
    Bounded {
        /// Lower bound.
        lower: f64,
        /// Upper bound.
        upper: f64,
    },
}

impl WeightLimit {
    /// The weight clamped to the bounds.
    pub fn apply(self, w: f64) -> f64 {
        match self {
            Self::Unbounded => w.max(0.0),
            Self::Bounded { lower, upper } => w.clamp(lower.max(0.0), upper.max(0.0)),
        }
    }

    /// `(lower, upper)`, infinite when unbounded (for the learning rules' soft limits; [`Self::apply`] still stops
    /// an unbounded weight at zero).
    pub fn bounds(self) -> (f64, f64) {
        match self {
            Self::Unbounded => (f64::NEG_INFINITY, f64::INFINITY),
            Self::Bounded { lower, upper } => (lower.max(0.0), upper.max(0.0)),
        }
    }
}

/// Weight stickiness (`CST`): slows the decay toward equilibrium after long gaps between updates, so learned
/// weights are retained (v1 parsed this but never applied it, discrepancy 6). The adjusted decay factor is
/// `d + (1 − d)·s(Δt)` with `s(Δt) = 2·(1/(1 + exp(−Δt/τ)) − ½)`, as v1 defined it.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Stickiness {
    /// No stickiness (`fnc=none`).
    None,
    /// Sigmoid stickiness (`fnc=sig, dhl=τ`).
    Sigmoid {
        /// Time constant in ms.
        tau_ms: f64,
    },
}

impl Stickiness {
    /// The decay factor after stickiness.
    pub fn adjust(self, decay_factor: f64, dt_ms: f64) -> f64 {
        match self {
            Self::None => decay_factor,
            Self::Sigmoid { tau_ms } => {
                let s = 2.0 * (1.0 / (1.0 + (-dt_ms.max(0.0) / tau_ms).exp()) - 0.5);
                decay_factor + (1.0 - decay_factor) * s
            }
        }
    }
}

/// Stochastic release (`SRP`), after Maass: `p = 1 − exp(−C·V)` with facilitation
/// `C = C₀ + α·Σ exp(−(t−tᵢ)/τc)` over earlier action potentials and depletion
/// `V = max(0, V₀ − β·Σ exp(−(t−tⱼ)/τv))` over earlier releases.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Release {
    /// `C₀` (`fcb`).
    pub facilitation_base: f64,
    /// `α` (`fcm`).
    pub facilitation_magnitude: f64,
    /// `τc` in ms (`fct`).
    pub facilitation_tau_ms: f64,
    /// `V₀` (`dpb`).
    pub depletion_base: f64,
    /// `β` (`dpm`).
    pub depletion_magnitude: f64,
    /// `τv` in ms (`dpt`).
    pub depletion_tau_ms: f64,
}

impl Release {
    /// v1's defaults: `C₀ = 5, α = 0.1, τc = 100 ms, V₀ = 10, β = 1, τv = 100 ms`.
    pub const V1_DEFAULT: Self = Self {
        facilitation_base: 5.0,
        facilitation_magnitude: 0.1,
        facilitation_tau_ms: 100.0,
        depletion_base: 10.0,
        depletion_magnitude: 1.0,
        depletion_tau_ms: 100.0,
    };
}

/// Short-term plasticity after Tsodyks and Markram: each signal uses a fraction `u` of the available resources `x`,
/// and transmits `w·u·x/U`, so a signal at rest transmits the weight `w`. Use facilitates (`u ← u + U(1 − u)` after
/// each signal, relaxing to `U` with `τF`) and resources deplete (`x ← x − u·x`, recovering to 1 with `τD`).
/// Deterministic, unlike [`Release`], and background firing at a few Hz leaves it near rest when `τF` and `τD` are
/// short next to the gaps between signals.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShortTerm {
    /// Baseline use `U` in `(0, 1]`.
    pub use_base: f64,
    /// Facilitation time constant `τF` in ms.
    pub facilitation_tau_ms: f64,
    /// Recovery (depression) time constant `τD` in ms.
    pub recovery_tau_ms: f64,
}

/// Parameters shared by a class of synapses (indexed by [`Synapse::params`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SynapseParams {
    /// Decay toward equilibrium.
    pub decay: WeightDecay,
    /// Weight bounds.
    pub limit: WeightLimit,
    /// Stickiness.
    pub stickiness: Stickiness,
    /// Stochastic release; `None` always releases.
    pub release: Option<Release>,
    /// Learning rule.
    pub learning: LearningRule,
    /// The learning rule's index (its position among the network's rules), for receptors that name the rules they
    /// modulate.
    #[serde(default)]
    pub rule: u16,
    /// Weight noise magnitude `Ω_w` (Wiener process, per √ms; `wnm`).
    pub weight_noise: f64,
    /// Synaptic normalization: at each of the receiver's spikes, its normalized incoming synapses are shifted by
    /// equal amounts so that their total weight is back at the total of their equilibrium weights.
    #[serde(default)]
    pub normalize: bool,
    /// How normalization works, with `normalize`. Synapses with the same settings are normalized together.
    #[serde(default)]
    pub normalization: Normalization,
    /// Synaptic scaling: the receiver steers its firing rate by scaling these weights (see [`Scaling`]).
    #[serde(default)]
    pub scaling: Option<Scaling>,
    /// A slow synapse: its signals inject a current with this time course instead of a jump in the potential (see
    /// [`crate::currents`]). Integrators only.
    #[serde(default)]
    pub current: Option<SynapticCurrent>,
    /// Tsodyks–Markram short-term plasticity (not with `release`).
    #[serde(default)]
    pub short_term: Option<ShortTerm>,
}

impl SynapseParams {
    /// A synapse that never changes and always releases.
    pub fn fixed() -> Self {
        Self {
            decay: WeightDecay::None,
            limit: WeightLimit::Unbounded,
            stickiness: Stickiness::None,
            release: None,
            learning: LearningRule::None,
            rule: 0,
            weight_noise: 0.0,
            normalize: false,
            normalization: Normalization::default(),
            scaling: None,
            current: None,
            short_term: None,
        }
    }
}

/// How synaptic normalization holds a neuron's total weight. The default is v1's and Litwin-Kumar & Doiron's
/// (2014): subtractive, to the total of the equilibrium weights, all at once at each receiver spike.
#[derive(Copy, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Normalization {
    /// Scale the weights (`w ← w·target/total`) instead of shifting them all by the same amount.
    pub multiplicative: bool,
    /// The total to hold, in weight units; `None` is the total of the equilibrium weights.
    pub target: Option<f64>,
    /// Relax toward the target with this time constant in ms (at each receiver spike, a fraction
    /// `1 − e^(−Δ/τ)` of the way, Δ since the previous spike) instead of all at once.
    pub time_ms: Option<f64>,
}

/// Synaptic scaling (Turrigiano et al. 1998): a neuron that fires less than its target strengthens its synapses, one
/// that fires more weakens them, all by the same factor: `d(ln w)/dt = (1 − r/r₀)/T`, with the rate `r` taken as the
/// neuron's spikes themselves. So a weight grows by `e^(Δt/T)` over time, silence included, and shrinks by
/// `e^(−1/(r₀·T))` at each of the neuron's spikes. Both are exact and need no estimate of the rate.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Scaling {
    /// The receiver's target rate `r₀` in Hz.
    pub target_hz: f64,
    /// The time constant `T` in ms: in a silent neuron the weights grow by a factor e in this time.
    pub time_ms: f64,
}

impl Scaling {
    /// The factor for `dt_ms` without a spike.
    pub fn growth(self, dt_ms: f64) -> f64 {
        (dt_ms / self.time_ms).exp()
    }

    /// The factor at each of the receiver's spikes.
    pub fn at_spike(self) -> f64 {
        (-1e3 / (self.target_hz * self.time_ms)).exp()
    }
}

/// One incoming synapse's state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Synapse {
    /// Current weight (efficacy).
    pub weight: f32,
    /// The weight it relaxes toward.
    pub equilibrium: f32,
    /// Excitatory or inhibitory.
    pub sign: Sign,
    /// Index of its [`SynapseParams`].
    pub params: u16,
    /// When this synapse was last brought up to date.
    pub last: SimTime,
    /// Facilitation sum `Σ exp(−(t−tᵢ)/τc)·α` (without the base); with [`ShortTerm`], the use above its base,
    /// `u − U`.
    pub facilitation: f32,
    /// Depletion sum `Σ exp(−(t−tⱼ)/τv)·β` (without the base); with [`ShortTerm`], the resources used, `1 − x`.
    pub depletion: f32,
    /// STDP traces `[T0, T1]` since the receiver's last spike.
    pub trace: [f32; 2],
    /// Signals since the receiver's last spike.
    pub count: u32,
    /// Three-factor learning: the eligibility trace (STDP changes waiting for a modulator), as of `last`.
    pub eligibility: f32,
}

impl Synapse {
    /// A new synapse at rest.
    pub fn new(weight: f64, equilibrium: f64, sign: Sign, params: u16) -> Self {
        Self {
            weight: weight as f32,
            equilibrium: equilibrium as f32,
            sign,
            params,
            last: SimTime::ZERO,
            facilitation: 0.0,
            depletion: 0.0,
            trace: [0.0, 0.0],
            count: 0,
            eligibility: 0.0,
        }
    }

    /// The signed weight.
    pub fn efficacy(&self) -> f64 {
        self.sign.factor() * f64::from(self.weight)
    }

    /// Brings the synapse up to `now`: weight noise and decay toward equilibrium, release sums and STDP traces.
    pub fn advance<R: Rng + ?Sized>(&mut self, p: &SynapseParams, now: SimTime, rng: &mut R) {
        self.advance_with(p, now, 0.0, &mut Factors::default(), rng);
    }

    /// As [`advance`](Self::advance), with the weight decaying as if `extra_ms` more had passed (a receptor's
    /// `decay` speeding it up: `∫ α_δ·c(s) ds` over the interval). `factors` are only for synapses with these
    /// parameters.
    #[inline]
    pub(crate) fn advance_with<R: Rng + ?Sized>(
        &mut self,
        p: &SynapseParams,
        now: SimTime,
        extra_ms: f64,
        factors: &mut Factors,
        rng: &mut R,
    ) {
        let dt = since_ms(now, self.last);
        if dt <= 0.0 {
            return;
        }
        factors.over(dt);
        // Weight: w ← w_eq + (w − w_eq)·d + noise, then bounded (paper eq. for w(t), without the learning term).
        // Without decay or noise that is just w, bounded: skip the arithmetic (and stickiness's exp).
        if matches!(p.decay, WeightDecay::None) && p.weight_noise == 0.0 {
            self.weight = p.limit.apply(f64::from(self.weight)) as f32;
        } else {
            let factor = p.stickiness.adjust(p.decay.factor(dt + extra_ms), dt);
            // Exact Ornstein–Uhlenbeck noise about the equilibrium, relaxing at the same (effective) rate as the
            // weight: without decay it is a random walk, with it the spread saturates at σ·√(τ/2).
            let noise = ou_noise(p.weight_noise, dt, factor, rng);
            let eq = f64::from(self.equilibrium);
            let w = eq + (f64::from(self.weight) - eq) * factor + noise;
            self.weight = p.limit.apply(w) as f32;
        }
        // Release sums decay with their own time constants.
        let time_constants = match (&p.release, &p.short_term) {
            (Some(r), _) => Some((r.facilitation_tau_ms, r.depletion_tau_ms)),
            (None, Some(s)) => Some((s.facilitation_tau_ms, s.recovery_tau_ms)),
            (None, None) => None,
        };
        if let Some((facilitation_ms, depletion_ms)) = time_constants {
            let (facilitation, depletion) = factors.release(facilitation_ms, depletion_ms);
            self.facilitation *= facilitation;
            self.depletion *= depletion;
        }
        // STDP traces: every signal is dt older. T1 = Σ d·e^(−d/τ) needs T0 before it decays. (The triplet rule
        // keeps its trace across receiver spikes, after `count` is cleared.)
        if self.count > 0 || self.trace[0] != 0.0 {
            let k = factors.trace(&p.learning);
            let [t0, t1] = self.trace;
            self.trace = [t0 * k as f32, ((f64::from(t1) + dt * f64::from(t0)) * k) as f32];
        }
        self.last = now;
    }

    /// The release probability for an action potential arriving now (call after [`Self::advance`]). Uses only
    /// earlier action potentials and releases, as in Maass' definition.
    pub fn release_probability(&self, p: &SynapseParams) -> f64 {
        match &p.release {
            None => 1.0,
            Some(r) => {
                let c = r.facilitation_base + f64::from(self.facilitation);
                let v = (r.depletion_base - f64::from(self.depletion)).max(0.0);
                1.0 - (-c * v).exp()
            }
        }
    }

    /// An action potential arrives at `now`: brings the synapse up to date, decides whether it releases
    /// (drawing from `rng` only when release is stochastic), and updates facilitation and depletion.
    pub fn arrive<R: Rng + ?Sized>(&mut self, p: &SynapseParams, now: SimTime, rng: &mut R) -> bool {
        self.advance(p, now, rng);
        let Some(r) = &p.release else {
            return true;
        };
        let released = uniform(rng) < self.release_probability(p);
        self.facilitation += r.facilitation_magnitude as f32;
        if released {
            self.depletion += r.depletion_magnitude as f32;
        }
        released
    }

    /// Short-term plasticity for a signal arriving now (after [`Self::arrive`]): the factor `u·x/U` its weight is
    /// scaled by (1 without [`ShortTerm`]), then facilitation and depletion.
    pub fn short_term(&mut self, p: &SynapseParams) -> f64 {
        let Some(s) = &p.short_term else {
            return 1.0;
        };
        let u = s.use_base + f64::from(self.facilitation);
        let x = 1.0 - f64::from(self.depletion);
        let used = u * x;
        let u_next = u + s.use_base * (1.0 - u);
        self.facilitation = (u_next - s.use_base) as f32;
        self.depletion = (1.0 - (x - used)) as f32;
        used / s.use_base
    }

    /// Records a released signal for STDP potentiation at the receiver's next spike (d = 0: adds 1 to T0).
    pub fn record_signal(&mut self) {
        self.trace[0] += 1.0;
        self.count += 1;
    }

    /// Clears the STDP traces (after the receiver fires).
    pub fn reset_traces(&mut self) {
        self.trace = [0.0, 0.0];
        self.count = 0;
    }
}

/// How much a synapse's sums and traces decay over some time: kept for the next synapse with the same parameters, which has
/// often been left alone for as long (since the receiver's previous spike).
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Factors {
    /// The time in ms.
    dt: f64,
    release: Option<(f32, f32)>,
    trace: Option<f64>,
}

impl Factors {
    /// Those over `dt` ms from now on.
    #[inline(always)]
    fn over(&mut self, dt: f64) {
        if self.dt != dt {
            *self = Self {
                dt,
                release: None,
                trace: None,
            };
        }
    }

    #[inline(always)]
    fn release(&mut self, facilitation_ms: f64, depletion_ms: f64) -> (f32, f32) {
        *self.release.get_or_insert_with(|| {
            let facilitation = decay(self.dt, facilitation_ms) as f32;
            if depletion_ms == facilitation_ms {
                (facilitation, facilitation)
            } else {
                (facilitation, decay(self.dt, depletion_ms) as f32)
            }
        })
    }

    #[inline(always)]
    fn trace(&mut self, rule: &LearningRule) -> f64 {
        *self
            .trace
            .get_or_insert_with(|| decay(self.dt, rule.trace_time_constant_ms()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_core::SeedableRng;
    use tempo_core::SimDuration;

    fn at_ms(ms: u64) -> SimTime {
        SimTime::from_start(SimDuration::from_millis(ms))
    }

    #[test]
    fn a_weight_never_changes_sign() {
        // Dale's law: the sign is the synapse's, so a weight is a magnitude, bounded or not.
        assert_eq!(WeightLimit::Unbounded.apply(-1.0), 0.0);
        assert_eq!(WeightLimit::Unbounded.apply(7.0), 7.0);
        let bounded = WeightLimit::Bounded { lower: 0.5, upper: 2.0 };
        assert_eq!(bounded.apply(-1.0), 0.5);
        assert_eq!(bounded.apply(3.0), 2.0);
    }

    #[test]
    fn weight_decays_toward_equilibrium_by_its_own_elapsed_time() {
        let p = SynapseParams {
            decay: WeightDecay::Exponential { tau_ms: 100.0 },
            ..SynapseParams::fixed()
        };
        let mut s = Synapse::new(3.0, 1.0, Sign::Excitatory, 0);
        let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(0);
        s.advance(&p, at_ms(100), &mut rng);
        let expected = 1.0 + 2.0 * (-1.0f64).exp();
        assert!((f64::from(s.weight) - expected).abs() < 1e-6);
    }

    #[test]
    fn limits_and_stickiness() {
        assert_eq!(WeightLimit::Bounded { lower: 0.0, upper: 5.0 }.apply(7.0), 5.0);
        let sticky = Stickiness::Sigmoid { tau_ms: 10.0 };
        assert_eq!(sticky.adjust(0.5, 0.0), 0.5, "no effect for a zero gap");
        assert!(sticky.adjust(0.5, 1_000.0) > 0.999, "long gaps: almost no decay");
    }

    #[test]
    fn release_probability_follows_facilitation_and_depletion() {
        let p = SynapseParams {
            release: Some(Release {
                facilitation_base: 0.1,
                facilitation_magnitude: 0.5,
                facilitation_tau_ms: 50.0,
                depletion_base: 1.0,
                depletion_magnitude: 0.5,
                depletion_tau_ms: 200.0,
            }),
            ..SynapseParams::fixed()
        };
        let mut s = Synapse::new(1.0, 1.0, Sign::Excitatory, 0);
        let p0 = s.release_probability(&p);
        assert!(
            (p0 - (1.0 - (-0.1f64).exp())).abs() < 1e-12,
            "resting probability 1 − e^(−C₀V₀)"
        );
        // Facilitation without release raises the probability.
        s.facilitation = 0.5;
        let p1 = s.release_probability(&p);
        assert!(p1 > p0);
        // Depletion after a release lowers it.
        s.depletion = 0.5;
        assert!(s.release_probability(&p) < p1);
        // Both decay back toward rest.
        let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(0);
        s.advance(&p, at_ms(10_000), &mut rng);
        assert!((s.release_probability(&p) - p0).abs() < 1e-6);
    }

    #[test]
    fn traces_decay_exactly() {
        let p = SynapseParams {
            learning: LearningRule::HardLimit(crate::stdp::ExponentialStdp {
                inhibition_amplitude: 0.0,
                inhibition_period_ms: 10.0,
                excitation_amplitude: 0.0,
                excitation_period_ms: 10.0,
            }),
            ..SynapseParams::fixed()
        };
        let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(0);
        let mut s = Synapse::new(1.0, 1.0, Sign::Excitatory, 0);
        s.record_signal(); // at t = 0
        s.advance(&p, at_ms(5), &mut rng);
        s.record_signal(); // at t = 5
        s.advance(&p, at_ms(12), &mut rng);
        // Signals are 12 ms and 7 ms old.
        let t0 = (-1.2f64).exp() + (-0.7f64).exp();
        let t1 = 12.0 * (-1.2f64).exp() + 7.0 * (-0.7f64).exp();
        assert!((f64::from(s.trace[0]) - t0).abs() < 1e-6);
        assert!((f64::from(s.trace[1]) - t1).abs() < 1e-5);
        assert_eq!(s.count, 2);
    }

    #[test]
    fn tsodyks_markram_facilitates_or_depresses() {
        let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(1);
        let run = |use_base: f64,
                   facilitation_tau_ms: f64,
                   recovery_tau_ms: f64,
                   rng: &mut rand_xoshiro::Xoshiro256PlusPlus| {
            let p = SynapseParams {
                short_term: Some(ShortTerm {
                    use_base,
                    facilitation_tau_ms,
                    recovery_tau_ms,
                }),
                ..SynapseParams::fixed()
            };
            let mut s = Synapse::new(1.0, 1.0, Sign::Excitatory, 0);
            [0, 10, 20, 2_000].map(|t| {
                assert!(s.arrive(&p, at_ms(t), rng));
                s.short_term(&p)
            })
        };
        // Facilitating (U = 0.1, τF = 1 s, τD = 100 ms): at rest 1, then u = 0.19 at 10 ms (barely decayed), x ≈ 0.9.
        let f = run(0.1, 1_000.0, 100.0, &mut rng);
        assert!((f[0] - 1.0).abs() < 1e-6);
        assert!(f[1] > 1.5 && f[2] > f[1], "{f:?}");
        // Depressing (U = 0.8, τF = 10 ms, τD = 500 ms): each signal in a burst transmits less; rested 2 s later.
        let d = run(0.8, 10.0, 500.0, &mut rng);
        assert!(d[1] < 0.4 && d[2] < d[1], "{d:?}");
        assert!(d[3] > 0.9, "{d:?}");
    }
}
