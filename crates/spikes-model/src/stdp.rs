//! Spike-timing-dependent plasticity (STDP), following v1's learning functions (`dna-defs.md`, `LRN=[...]`).
//!
//! **Potentiation** happens when the post-synaptic neuron fires: every pre-synaptic signal received since its
//! previous spike strengthens the synapse, by an amount that shrinks with how long before the spike it arrived.
//! **Depression** happens when a signal arrives after a spike without causing a new one: the synapse weakens, by
//! an amount that shrinks with how long after the spike the signal arrived.
//!
//! v1 kept a list of every signal since the last spike and summed over it. Here each synapse keeps exponential
//! **traces** instead, updated as signals arrive and reset at each spike:
//!
//! - `T0 = Σ exp(-dᵢ/τ)` and `T1 = Σ dᵢ·exp(-dᵢ/τ)`, where `dᵢ` is how long ago signal `i` arrived, plus a count.
//!
//! For the hard- and soft-limit rules, `A·T0` is *exactly* v1's sum. For the alpha rule, `T0`, `T1` and the count
//! give its sum exactly too, except that v1 clamps each term at the baseline and here the clamp is applied to the
//! total (they differ only when the alpha function's zero offset is negative and signals arrive very close to the
//! spike). The traces use constant memory per synapse, however busy the neuron.
//!
//! **Inhibitory STDP** (`istdp`, after Vogels et al. 2011, *Science* 334:1569) is meant for inhibitory synapses onto
//! excitatory neurons. It is symmetric in timing and holds the receiver near a target rate: a signal arriving
//! changes the weight by `η·(e^(−Δ/τ) − α)`, with `Δ` the time since the receiver last fired, and a spike of the
//! receiver changes it by `η·T0`. Cells that fire above the target get more inhibition, cells below it less. The
//! original rule uses traces over all of the receiver's spikes and all signals; here only the receiver's last spike
//! counts, and `T0` covers the signals since then, like the other rules. With that, `α = 2·r₀·τ/(1 + r₀·τ)` makes the
//! expected change zero at exactly the target rate `r₀` for independent Poisson spike trains (the original's
//! `α = 2·r₀·τ` would put it at `r₀/(1 − r₀·τ)`).

use crate::units::heaviside;

/// How a synapse learns.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LearningRule {
    /// No learning (`fnc=flat`).
    None,
    /// STDP with hard weight limits (`fnc=stdp_hard`): changes stop at the bounds.
    HardLimit(ExponentialStdp),
    /// STDP with soft weight limits (`fnc=stdp_soft`): changes shrink as the weight nears a bound.
    SoftLimit(ExponentialStdp),
    /// Alpha-function learning (`fnc=stdp_alpha`).
    Alpha(AlphaStdp),
    /// Inhibitory STDP toward a target rate (`rule=istdp`, Vogels et al. 2011).
    Inhibitory(InhibitoryStdp),
    /// The μ family of soft bounds (`rule=stdp_mu`, Gütig et al. 2003): each change is scaled by the room left
    /// before the bound it moves toward, as a fraction of the range, to the power μ. μ = 0 is additive (hard bounds),
    /// μ = 1 multiplicative; in between, weights spread without piling up at the bounds.
    Mu(ExponentialStdp, f64),
    /// The triplet rule (`rule=stdp_triplet`, Pfister & Gerstner 2006, minimal all-to-all form), optionally with
    /// homeostatic sliding depression (Clopath et al. 2010; Zenke et al. 2013).
    Triplet(TripletStdp),
}

/// The triplet rule. All spike pairs count (not only the nearest): at a presynaptic spike,
/// `Δw = −A₂⁻·o₁`; at a postsynaptic spike, `Δw = r₁·(A₂⁺ + A₃⁺·o₂)`, where `r₁` is the synapse's presynaptic trace
/// (time constant `τ₊`) and `o₁`, `o₂` the neuron's postsynaptic traces (`τ₋`, `τ_y`), each a sum of `e^(−d/τ)`
/// over past spikes (`o₂` taken just before the spike). With `sliding`, `A₂⁻` is scaled by `(ν̄/ν₀)²`, where `ν̄`
/// is the neuron's rate averaged over a window and `ν₀` the target: depression rises when the neuron fires faster
/// than the target, holding it there. Changes stop at the bound they move toward.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TripletStdp {
    /// `A₂⁺`: pair potentiation.
    pub pair_potentiation: f64,
    /// `A₃⁺`: triplet potentiation.
    pub triplet_potentiation: f64,
    /// `A₂⁻`: pair depression.
    pub depression: f64,
    /// `τ₊` in ms.
    pub potentiation_ms: f64,
    /// `τ₋` in ms.
    pub depression_ms: f64,
    /// `τ_y` in ms.
    pub triplet_ms: f64,
    /// Sliding depression: (target rate `ν₀` in Hz, averaging window in ms).
    pub sliding: Option<(f64, f64)>,
    /// How much the changes depend on the weight (not at all without it).
    pub by_weight: Option<ByWeight>,
}

/// How much changes depend on the weight `w`: potentiation is scaled by `(w/w₀)^p₊` and depression by `(w/w₀)^p₋`. With
/// `p₋ > p₊`, a strong synapse gains relatively less than a weak one, so weights settle where the two balance instead of
/// at a limit. `p₊ = 0`, `p₋ = 1` is van Rossum et al. (2000); `p₊ = 0.4`, `p₋ = 1` is Morrison et al.'s (2007) fit to
/// Bi & Poo (1998).
///
/// The scale changes with the weight while a change goes on, which matters for a large one: a loss of a share of the
/// weight never takes all of it, however large. So a change `a` at `w₀` is the exact solution of `dw/ds = ±(w/w₀)^p` over
/// `s = |a|`.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ByWeight {
    /// `w₀`: the weight at which the rule's amplitudes hold.
    pub reference: f64,
    /// Whether a synapse's own equilibrium takes the place of `w₀` where it is larger: its weight then settles around that,
    /// its lasting value.
    pub own: bool,
    /// `p₊`.
    pub potentiation: f64,
    /// `p₋`.
    pub depression: f64,
}

impl ByWeight {
    /// The change of a synapse of this weight and equilibrium that is `dw` at the reference weight.
    fn change(&self, dw: f64, weight: f64, equilibrium: f64) -> f64 {
        let power = if dw < 0.0 { self.depression } else { self.potentiation };
        if dw == 0.0 || power == 0.0 {
            return dw;
        }
        let reference = if self.own { equilibrium.max(self.reference) } else { self.reference };
        let (x, a) = (weight.max(0.0) / reference, dw / reference);
        let after = if power == 1.0 {
            x * a.exp()
        } else {
            let left = 1.0 - power;
            (x.powf(left) + left * a).max(0.0).powf(1.0 / left)
        };
        reference * after - weight
    }
}

/// A neuron's postsynaptic traces for one triplet rule, as of its last spike.
#[derive(Copy, Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PostTrace {
    /// `o₁`, with time constant `τ₋`.
    pub o1: f64,
    /// `o₂`, with time constant `τ_y`.
    pub o2: f64,
    /// The averaged rate `ν̄` in Hz.
    pub rate_hz: f64,
}

impl TripletStdp {
    /// The traces `dt_ms` after they were `trace`.
    pub fn decayed(&self, trace: PostTrace, dt_ms: f64) -> PostTrace {
        PostTrace {
            o1: trace.o1 * (-dt_ms / self.depression_ms).exp(),
            o2: trace.o2 * (-dt_ms / self.triplet_ms).exp(),
            rate_hz: self.sliding.map_or(0.0, |(_, w)| trace.rate_hz * (-dt_ms / w).exp()),
        }
    }

    /// The traces just after a spike, from those just before.
    pub fn spiked(&self, before: PostTrace) -> PostTrace {
        PostTrace {
            o1: before.o1 + 1.0,
            o2: before.o2 + 1.0,
            rate_hz: self.sliding.map_or(0.0, |(_, w)| before.rate_hz + 1e3 / w),
        }
    }

    /// The change at a postsynaptic spike, from the presynaptic trace `r1` and the traces just before the spike, of a synapse
    /// with this weight and equilibrium.
    pub fn potentiation(&self, r1: f64, before: PostTrace, synapse: (f64, f64), min: f64, max: f64) -> f64 {
        self.gate(r1 * self.amplitude(before), synapse, min, max)
    }

    /// The change at a postsynaptic spike per unit of the presynaptic trace, from the traces just before the spike.
    pub(crate) fn amplitude(&self, before: PostTrace) -> f64 {
        self.pair_potentiation + self.triplet_potentiation * before.o2
    }

    /// The change at a presynaptic spike `dt_ms` after the postsynaptic traces were `trace`, of a synapse with this weight and
    /// equilibrium.
    pub fn depression(&self, trace: PostTrace, dt_ms: f64, synapse: (f64, f64), min: f64, max: f64) -> f64 {
        // (As [`Self::decayed`], without the trace it doesn't need: this runs at every signal.)
        let o1 = trace.o1 * (-dt_ms / self.depression_ms).exp();
        let scale = self.sliding.map_or(1.0, |(target, window)| {
            if target > 0.0 {
                (trace.rate_hz * (-dt_ms / window).exp() / target).powi(2)
            } else {
                1.0
            }
        });
        self.gate(-self.depression * scale * o1, synapse, min, max)
    }

    /// A change as it is for a synapse of this weight and equilibrium.
    fn gate(&self, dw: f64, (weight, equilibrium): (f64, f64), min: f64, max: f64) -> f64 {
        match &self.by_weight {
            Some(by) => weight_gate(dw, (weight, equilibrium), min, max, by),
            None => hard_gate(dw, weight, min, max),
        }
    }
}

/// Inhibitory STDP (see the module docs).
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InhibitoryStdp {
    /// Learning rate `η`, in weight units.
    pub learning_rate: f64,
    /// Time constant `τ` of the timing window, in ms.
    pub time_ms: f64,
    /// The receiver's target rate `r₀`, in Hz.
    pub target_rate_hz: f64,
}

impl InhibitoryStdp {
    /// The depression offset `α = 2·r₀·τ/(1 + r₀·τ)`, which balances the rule at the target rate.
    pub fn offset(&self) -> f64 {
        let x = self.target_rate_hz * self.time_ms / 1e3;
        2.0 * x / (1.0 + x)
    }
}

/// Parameters of the exponential STDP windows.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExponentialStdp {
    /// Depression amplitude, `ina`.
    pub inhibition_amplitude: f64,
    /// Depression time constant in ms, `inp`.
    pub inhibition_period_ms: f64,
    /// Potentiation amplitude, `exa`.
    pub excitation_amplitude: f64,
    /// Potentiation time constant in ms, `exp`.
    pub excitation_period_ms: f64,
}

/// Alpha-function learning: `α(t) = max(β, e·(1−β)·x·e^(−x) + β)` with `x = (t₀ − t)/τ`, offset by `t₀` so that
/// `α(0) = 0`.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlphaStdp {
    /// Baseline `β`.
    pub baseline: f64,
    /// Time constant `τ` in ms.
    pub time_constant_ms: f64,
    /// Learning rate `η`.
    pub learning_rate: f64,
    /// The offset `t₀` (ms) at which `α(0) = 0`.
    zero_offset_ms: f64,
}

impl AlphaStdp {
    /// An alpha rule; computes the zero offset.
    pub fn new(baseline: f64, time_constant_ms: f64, learning_rate: f64) -> Self {
        Self {
            baseline,
            time_constant_ms,
            learning_rate,
            zero_offset_ms: time_constant_ms * alpha_zero(baseline),
        }
    }

    /// The zero offset `t₀` in ms.
    pub fn zero_offset_ms(&self) -> f64 {
        self.zero_offset_ms
    }

    /// `α(t)`.
    pub fn alpha(&self, t_ms: f64) -> f64 {
        let x = (self.zero_offset_ms - t_ms) / self.time_constant_ms;
        let beta = self.baseline;
        (std::f64::consts::E * (1.0 - beta) * x * (-x).exp() + beta).max(beta)
    }
}

/// Solves `e·(1−β)·y·e^(−y) + β = 0` for `y` (the zero offset in units of τ), by bisection.
fn alpha_zero(beta: f64) -> f64 {
    if beta >= 1.0 || beta == 0.0 {
        return 0.0;
    }
    let g = |y: f64| std::f64::consts::E * (1.0 - beta) * y * (-y).exp() + beta;
    // For β > 0 the root is negative; for β < 0 it lies in (0, 1].
    let (mut lo, mut hi) = if beta > 0.0 { (-50.0, 0.0) } else { (0.0, 1.0) };
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if (g(mid) > 0.0) == (g(hi) > 0.0) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

impl LearningRule {
    /// The time constant of this rule's potentiation trace, in ms (infinite for no learning).
    pub fn trace_time_constant_ms(&self) -> f64 {
        match self {
            Self::None => f64::INFINITY,
            Self::HardLimit(p) | Self::SoftLimit(p) | Self::Mu(p, _) => p.excitation_period_ms,
            Self::Triplet(t) => t.potentiation_ms,
            Self::Alpha(a) => a.time_constant_ms,
            Self::Inhibitory(p) => p.time_ms,
        }
    }

    /// The change for a signal that arrives at a receiver that has never fired: only inhibitory STDP's offset
    /// (`−η·α`); the other rules need a receiver spike.
    pub fn depression_before_any_spike(&self, weight: f64, min: f64) -> f64 {
        match self {
            Self::Inhibitory(p) => -heaviside(weight - min) * p.learning_rate * p.offset(),
            _ => 0.0,
        }
    }

    /// `true` if weights settle around the synapses' own equilibria ([`ByWeight::own`]), so that its changes need them.
    pub fn has_lasting_values(&self) -> bool {
        matches!(self, Self::Triplet(TripletStdp { by_weight: Some(by), .. }) if by.own)
    }

    /// `true` if this rule never changes weights.
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Potentiation when the post-synaptic neuron fires, from the synapse's traces (see the module docs).
    /// `t0`, `t1` are the traces at the spike time, `count` the number of signals since the previous spike. A change
    /// stops at the bound it moves toward (so a negative amplitude, which weakens the synapse, stops at `min`).
    pub fn potentiation(&self, t0: f64, t1: f64, count: u32, weight: f64, min: f64, max: f64) -> f64 {
        match self {
            Self::None => 0.0,
            Self::HardLimit(p) => hard_gate(p.excitation_amplitude * t0, weight, min, max),
            Self::SoftLimit(p) => soft_gate(p.excitation_amplitude * t0, weight, min, max),
            Self::Mu(p, mu) => mu_gate(p.excitation_amplitude * t0, weight, min, max, *mu),
            // Needs the neuron's traces: see `TripletStdp::potentiation`.
            Self::Triplet(_) => 0.0,
            Self::Alpha(a) => {
                let tau = a.time_constant_ms;
                let t_zero = a.zero_offset_ms;
                let beta = a.baseline;
                // Σ [e·(1−β)·xᵢ·e^(−xᵢ) + β] with xᵢ = (t₀ + dᵢ)/τ
                //   = e·(1−β)/τ · e^(−t₀/τ) · (t₀·T0 + T1) + β·count
                let sum = std::f64::consts::E * (1.0 - beta) / tau * (-t_zero / tau).exp() * (t_zero * t0 + t1)
                    + beta * f64::from(count);
                (a.learning_rate * heaviside(max - weight) * sum.max(beta * f64::from(count))).max(0.0)
            }
            Self::Inhibitory(p) => hard_gate(p.learning_rate * t0, weight, min, max),
        }
    }

    /// Depression when a signal arrives `delta_ms` after the post-synaptic neuron's last spike. As for
    /// potentiation, a change stops at the bound it moves toward.
    pub fn depression(&self, delta_ms: f64, weight: f64, min: f64, max: f64) -> f64 {
        match self {
            Self::None => 0.0,
            Self::HardLimit(p) => hard_gate(
                -p.inhibition_amplitude * (-delta_ms / p.inhibition_period_ms).exp(),
                weight,
                min,
                max,
            ),
            Self::SoftLimit(p) => soft_gate(
                -p.inhibition_amplitude * (-delta_ms / p.inhibition_period_ms).exp(),
                weight,
                min,
                max,
            ),
            Self::Mu(p, mu) => mu_gate(
                -p.inhibition_amplitude * (-delta_ms / p.inhibition_period_ms).exp(),
                weight,
                min,
                max,
                *mu,
            ),
            // Needs the neuron's traces: see `TripletStdp::depression`.
            Self::Triplet(_) => 0.0,
            Self::Alpha(a) => {
                (a.learning_rate * heaviside(weight - min) * a.alpha(delta_ms) * (-delta_ms / a.time_constant_ms).exp())
                    .min(0.0)
            }
            // Not only depression: a signal soon after the receiver fired strengthens the synapse. The upper limit
            // is applied when the change is.
            Self::Inhibitory(p) => {
                let dw = p.learning_rate * ((-delta_ms / p.time_ms).exp() - p.offset());
                if dw < 0.0 { heaviside(weight - min) * dw } else { dw }
            }
        }
    }
}

/// The room a weight has before the bound that a change moves it toward.
fn room(dw: f64, weight: f64, min: f64, max: f64) -> f64 {
    if dw > 0.0 { max - weight } else { weight - min }
}

/// A hard-limited change: none if the weight is already at the bound the change moves toward.
pub(crate) fn hard_gate(dw: f64, weight: f64, min: f64, max: f64) -> f64 {
    heaviside(room(dw, weight, min, max)) * dw
}

/// A soft-limited change: scaled by the room left before the bound it moves toward.
pub(crate) fn soft_gate(dw: f64, weight: f64, min: f64, max: f64) -> f64 {
    soft_room(room(dw, weight, min, max)) * dw
}

/// A μ-limited change (Gütig et al. 2003): scaled by `((bound − w)/(max − min))^μ` for the bound it moves toward.
/// Without finite bounds there is no range to scale by, so it is a hard-limited change.
pub(crate) fn mu_gate(dw: f64, weight: f64, min: f64, max: f64, mu: f64) -> f64 {
    let range = max - min;
    if !range.is_finite() || range <= 0.0 {
        return hard_gate(dw, weight, min, max);
    }
    let fraction = (room(dw, weight, min, max) / range).clamp(0.0, 1.0);
    if fraction == 0.0 {
        return 0.0;
    }
    dw * fraction.powf(mu)
}

/// A change that depends on the weight (and maybe on the equilibrium), and is hard-limited.
pub(crate) fn weight_gate(dw: f64, (weight, equilibrium): (f64, f64), min: f64, max: f64, by: &ByWeight) -> f64 {
    hard_gate(by.change(dw, weight, equilibrium), weight, min, max)
}

/// How much room a soft-limited weight has before its bound. With an infinite bound (an unbounded weight), the
/// factor is 1, so soft limits behave like hard limits (v1 multiplied by `f64::MAX` here).
fn soft_room(distance: f64) -> f64 {
    // (Asked in a way that can be done for several at once.)
    if distance.abs() < f64::INFINITY { distance.max(0.0) } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exp_rule() -> ExponentialStdp {
        ExponentialStdp {
            inhibition_amplitude: 0.035,
            inhibition_period_ms: 10.0,
            excitation_amplitude: 0.015,
            excitation_period_ms: 10.0,
        }
    }

    #[test]
    fn hard_limit_matches_v1_formulas() {
        let rule = LearningRule::HardLimit(exp_rule());
        // One signal 5 ms before the spike: T0 = e^(-5/10).
        let t0 = (-0.5f64).exp();
        assert!((rule.potentiation(t0, 0.0, 1, 1.0, 0.0, 5.0) - 0.015 * t0).abs() < 1e-15);
        assert_eq!(rule.potentiation(t0, 0.0, 1, 5.0, 0.0, 5.0), 0.0, "at the upper bound");
        let dep = rule.depression(5.0, 1.0, 0.0, f64::INFINITY);
        assert!((dep + 0.035 * (-0.5f64).exp()).abs() < 1e-15);
        assert_eq!(rule.depression(5.0, 0.0, 0.0, f64::INFINITY), 0.0, "at the lower bound");
    }

    #[test]
    fn a_change_stops_only_at_the_bound_it_moves_toward() {
        // A negative "potentiation" weakens the synapse: it stops at the lower bound, not the upper one.
        let anti = LearningRule::HardLimit(ExponentialStdp {
            inhibition_amplitude: -0.1,
            inhibition_period_ms: 10.0,
            excitation_amplitude: -0.2,
            excitation_period_ms: 10.0,
        });
        assert_eq!(anti.potentiation(1.0, 0.0, 1, 3.0, 0.0, 3.0), -0.2, "at the upper bound, it can still fall");
        assert_eq!(anti.potentiation(1.0, 0.0, 1, 0.0, 0.0, 3.0), 0.0, "at the lower bound, it can't");
        assert!((anti.depression(0.0, 0.0, 0.0, 3.0) - 0.1).abs() < 1e-15, "a negative depression strengthens");
        assert_eq!(anti.depression(0.0, 3.0, 0.0, 3.0), 0.0, "but not past the upper bound");
        let soft = LearningRule::SoftLimit(ExponentialStdp {
            inhibition_amplitude: 0.1,
            inhibition_period_ms: 10.0,
            excitation_amplitude: -0.2,
            excitation_period_ms: 10.0,
        });
        assert!((soft.potentiation(1.0, 0.0, 1, 2.0, 0.0, 3.0) + 0.4).abs() < 1e-15, "scaled by the room to 0");
    }

    #[test]
    fn soft_limit_scales_with_room_to_the_bound() {
        let rule = LearningRule::SoftLimit(exp_rule());
        assert!((rule.potentiation(1.0, 0.0, 1, 4.0, 0.0, 5.0) - 0.015).abs() < 1e-15);
        assert!((rule.potentiation(1.0, 0.0, 1, 3.0, 0.0, 5.0) - 0.03).abs() < 1e-15);
        assert!((rule.depression(0.0, 2.0, 0.0, f64::INFINITY) + 0.07).abs() < 1e-15);
        assert_eq!(rule.potentiation(1.0, 0.0, 1, 3.0, f64::NEG_INFINITY, f64::INFINITY), 0.015);
    }

    #[test]
    fn alpha_zero_offset_makes_alpha_vanish_at_zero() {
        for beta in [-0.5, -0.1, 0.1, 0.3, 0.6] {
            let a = AlphaStdp::new(beta, 20.0, 1.0);
            assert!(
                a.alpha(0.0).abs() < 1e-9 || a.alpha(0.0) == beta.max(0.0),
                "β={beta}: α(0)={}",
                a.alpha(0.0)
            );
        }
    }

    #[test]
    fn alpha_potentiation_matches_the_direct_sum_when_unclamped() {
        // A negative baseline gives a non-negative zero offset, where the trace formula is exact.
        let a = AlphaStdp::new(-0.2, 15.0, 0.5);
        assert!(a.zero_offset_ms() >= 0.0);
        let rule = LearningRule::Alpha(a);
        let ds: [f64; 4] = [1.0, 4.0, 9.5, 22.0];
        let tau = a.time_constant_ms;
        let t0: f64 = ds.iter().map(|d| (-d / tau).exp()).sum();
        let t1: f64 = ds.iter().map(|d| d * (-d / tau).exp()).sum();
        let direct: f64 = ds.iter().map(|d| (a.learning_rate * a.alpha(-d)).max(0.0)).sum();
        let traced = rule.potentiation(t0, t1, ds.len() as u32, 1.0, 0.0, 5.0);
        assert!((traced - direct).abs() < 1e-12, "{traced} vs {direct}");
    }

    #[test]
    fn inhibitory_offset_and_changes() {
        let p = InhibitoryStdp {
            learning_rate: 0.1,
            time_ms: 20.0,
            target_rate_hz: 5.0,
        };
        // r0·τ = 0.1, so α = 0.2/1.1.
        assert!((p.offset() - 0.2 / 1.1).abs() < 1e-15);
        let rule = LearningRule::Inhibitory(p);
        assert!((rule.potentiation(2.0, 0.0, 2, 1.0, 0.0, 5.0) - 0.2).abs() < 1e-15);
        assert_eq!(rule.potentiation(2.0, 0.0, 2, 5.0, 0.0, 5.0), 0.0, "at the upper bound");
        // Right after the receiver fired: strengthens; long after: weakens by η·α.
        assert!((rule.depression(0.0, 1.0, 0.0, f64::INFINITY) - 0.1 * (1.0 - p.offset())).abs() < 1e-15);
        assert!((rule.depression(1e6, 1.0, 0.0, f64::INFINITY) + 0.1 * p.offset()).abs() < 1e-15);
        assert_eq!(rule.depression(1e6, 0.0, 0.0, f64::INFINITY), 0.0, "at the lower bound");
        assert!((rule.depression_before_any_spike(1.0, 0.0) + 0.1 * p.offset()).abs() < 1e-15);
        assert_eq!(
            LearningRule::HardLimit(exp_rule()).depression_before_any_spike(1.0, 0.0),
            0.0
        );
    }

    /// The summed change over independent Poisson trains, applying the rule the way a neuron does: traces decay
    /// with τ, a signal adds 1 to T0 and is "depressed" against the receiver's last spike, and a receiver spike
    /// potentiates by T0 and resets it. Returns the change per second.
    fn inhibitory_drift(rule: &LearningRule, pre_hz: f64, post_hz: f64, seconds: f64, seed: u64) -> f64 {
        use rand_core::{Rng, SeedableRng};
        let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(seed);
        let tau = rule.trace_time_constant_ms();
        let end = seconds * 1e3;
        // An exponential interval, in ms (uniform from the top 53 bits).
        let next = |rate: f64, rng: &mut rand_xoshiro::Xoshiro256PlusPlus| {
            let u = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
            -1e3 / rate * (1.0 - u).ln()
        };
        let (mut t_pre, mut t_post) = (next(pre_hz, &mut rng), next(post_hz, &mut rng));
        let (mut now, mut t0, mut last_post, mut total) = (0.0, 0.0, None::<f64>, 0.0);
        while now < end {
            let t = t_pre.min(t_post);
            t0 *= (-(t - now) / tau).exp();
            now = t;
            if t_pre <= t_post {
                total += match last_post {
                    Some(f) => rule.depression(now - f, 1.0, f64::NEG_INFINITY, f64::INFINITY),
                    None => rule.depression_before_any_spike(1.0, f64::NEG_INFINITY),
                };
                t0 += 1.0;
                t_pre += next(pre_hz, &mut rng);
            } else {
                total += rule.potentiation(t0, 0.0, 1, 1.0, f64::NEG_INFINITY, f64::INFINITY);
                t0 = 0.0;
                last_post = Some(now);
                t_post += next(post_hz, &mut rng);
            }
        }
        total / seconds
    }

    #[test]
    fn inhibitory_rule_balances_at_the_target_rate() {
        let rule = LearningRule::Inhibitory(InhibitoryStdp {
            learning_rate: 0.01,
            time_ms: 20.0,
            target_rate_hz: 5.0,
        });
        let pre = 10.0;
        // Analytically the drift is η·ρ·(2·r·τ/(1 + r·τ) − α): 0 at r = r0, about ±η·ρ·(0.1..0.3) at r0/2 and 2·r0.
        let at = inhibitory_drift(&rule, pre, 5.0, 20_000.0, 1);
        let below = inhibitory_drift(&rule, pre, 2.5, 20_000.0, 2);
        let above = inhibitory_drift(&rule, pre, 10.0, 20_000.0, 3);
        assert!(at.abs() < 0.002, "at the target: {at}");
        assert!(below < -0.005, "below the target: {below}");
        assert!(above > 0.005, "above the target: {above}");
    }

    #[test]
    fn the_mu_rule_runs_from_additive_to_multiplicative() {
        let rule = |mu| LearningRule::Mu(exp_rule(), mu);
        let t0 = 1.0;
        // Bounds [0, 4]; weight 1: room up 3/4, room down 1/4.
        let up = |mu| rule(mu).potentiation(t0, 0.0, 1, 1.0, 0.0, 4.0);
        let down = |mu| rule(mu).depression(0.0, 1.0, 0.0, 4.0);
        let (a, b) = (exp_rule().excitation_amplitude, exp_rule().inhibition_amplitude);
        assert!((up(0.0) - a).abs() < 1e-15 && (down(0.0) + b).abs() < 1e-15, "μ = 0: additive");
        assert!((up(1.0) - a * 0.75).abs() < 1e-15 && (down(1.0) + b * 0.25).abs() < 1e-15, "μ = 1");
        assert!((up(0.5) - a * 0.75f64.sqrt()).abs() < 1e-15);
        assert_eq!(rule(0.5).potentiation(t0, 0.0, 1, 4.0, 0.0, 4.0), 0.0, "at the bound");
        // The same weights in other units learn alike: the scale is the range, not millivolts.
        let scaled = rule(1.0).potentiation(t0, 0.0, 1, 10.0, 0.0, 40.0);
        assert!((scaled - a * 0.75).abs() < 1e-15);
    }

    #[test]
    fn the_triplet_rule_matches_its_equations() {
        let t = TripletStdp {
            pair_potentiation: 0.001,
            triplet_potentiation: 0.006,
            depression: 0.007,
            potentiation_ms: 16.8,
            depression_ms: 33.7,
            triplet_ms: 114.0,
            sliding: None,
            by_weight: None,
        };
        // A post spike 10 ms after a pre spike, with an earlier post spike 50 ms before.
        let before = t.decayed(t.spiked(PostTrace::default()), 50.0);
        let r1 = (-10.0f64 / 16.8).exp();
        let dw = t.potentiation(r1, before, (1.0, 1.0), 0.0, 10.0);
        assert!((dw - r1 * (0.001 + 0.006 * (-50.0f64 / 114.0).exp())).abs() < 1e-15);
        // A pre spike 5 ms after that post spike (and 55 ms after the first).
        let now = t.decayed(t.spiked(before), 5.0);
        let o1 = (-5.0f64 / 33.7).exp() + (-55.0f64 / 33.7).exp();
        assert!((t.depression(now, 0.0, (1.0, 1.0), 0.0, 10.0) + 0.007 * o1).abs() < 1e-15);
        // Sliding depression: at twice the target rate, four times as strong.
        let s = TripletStdp { sliding: Some((5.0, 1_000.0)), ..t };
        let fast = PostTrace { o1: 1.0, o2: 0.0, rate_hz: 10.0 };
        assert!((s.depression(fast, 0.0, (1.0, 1.0), 0.0, 10.0) + 4.0 * 0.007).abs() < 1e-15);
    }

    /// A triplet rule, one that depends on the weight, and what a pair of spikes does by each to a synapse of some weight and
    /// equilibrium: a gain and a loss.
    fn by_weight() -> (TripletStdp, ByWeight) {
        let plain = TripletStdp {
            pair_potentiation: 0.0,
            triplet_potentiation: 0.006,
            depression: 0.007,
            potentiation_ms: 16.8,
            depression_ms: 33.7,
            triplet_ms: 114.0,
            sliding: None,
            by_weight: None,
        };
        let by = ByWeight {
            reference: 0.5,
            own: false,
            potentiation: 0.4,
            depression: 1.0,
        };
        (plain, by)
    }

    const ONES: PostTrace = PostTrace {
        o1: 1.0,
        o2: 1.0,
        rate_hz: 0.0,
    };

    fn up(t: &TripletStdp, synapse: (f64, f64)) -> f64 {
        t.potentiation(1.0, ONES, synapse, 0.0, 10.0)
    }

    fn down(t: &TripletStdp, synapse: (f64, f64)) -> f64 {
        t.depression(ONES, 0.0, synapse, 0.0, 10.0)
    }

    /// Where a weight settles with as many gains as losses in turn, all small.
    fn settled(by: ByWeight, start: f64, equilibrium: f64) -> f64 {
        let (plain, _) = by_weight();
        let rule = TripletStdp {
            triplet_potentiation: 6e-4,
            depression: 7e-4,
            by_weight: Some(by),
            ..plain
        };
        (0..50_000).fold(start, |w, _| {
            let w = w + up(&rule, (w, equilibrium));
            w + down(&rule, (w, equilibrium))
        })
    }

    #[test]
    fn a_triplet_rule_by_weight_strengthens_strong_synapses_relatively_less() {
        let (plain, by) = by_weight();
        // (A thousandth of the changes, so that the weight hardly moves while one goes on.)
        let small = |by_weight| TripletStdp {
            triplet_potentiation: 6e-6,
            depression: 7e-6,
            by_weight,
            ..plain
        };
        let (rule, same) = (small(Some(by)), small(None));
        let is_near = |a: f64, b: f64| (a / b - 1.0).abs() < 1e-4;
        // At the reference weight, as without.
        assert!(is_near(up(&rule, (0.5, 0.0)), up(&same, (0.5, 0.0))));
        assert!(is_near(down(&rule, (0.5, 0.0)), down(&same, (0.5, 0.0))));
        // Four times as strong: 4^0.4 times the gain, 4 times the loss.
        assert!(is_near(up(&rule, (2.0, 0.0)), 6e-6 * 4.0f64.powf(0.4)));
        assert!(is_near(down(&rule, (2.0, 0.0)), -7e-6 * 4.0));
        // Limits hold as ever.
        assert_eq!(up(&rule, (10.0, 0.0)), 0.0);
        // Without a power for gains, they are the same at any weight.
        let additive = small(Some(ByWeight {
            potentiation: 0.0,
            ..by
        }));
        assert_eq!(up(&additive, (0.0, 0.0)), 6e-6);
        // As many gains as losses in turn: the weight settles where the two balance, from below and from above.
        let balance = 0.5 * (0.006f64 / 0.007).powf(1.0 / 0.6);
        for start in [0.0, 0.05, 5.0] {
            let w = settled(by, start, 0.0);
            assert!((w - balance).abs() < 0.005 * balance, "from {start} to {w}, not {balance}");
        }
    }

    #[test]
    fn a_large_change_by_weight_is_as_many_small_ones() {
        let (plain, by) = by_weight();
        for (potentiation, depression) in [(0.4, 1.0), (0.0, 0.35), (0.7, 0.7)] {
            let by = ByWeight {
                potentiation,
                depression,
                ..by
            };
            let rule = |parts: f64| TripletStdp {
                triplet_potentiation: 0.75 / parts,
                depression: 0.75 / parts,
                by_weight: Some(by),
                ..plain
            };
            for start in [0.0, 0.3, 2.0] {
                let once = (up(&rule(1.0), (start, 0.0)), down(&rule(1.0), (start, 0.0)));
                let gained = (0..1000).fold(start, |w, _| w + up(&rule(1e3), (w, 0.0)));
                let lost = (0..1000).fold(start, |w, _| w + down(&rule(1e3), (w, 0.0)));
                assert!((start + once.0 - gained).abs() < 1e-9);
                assert!((start + once.1 - lost).abs() < 1e-9);
            }
        }
        // Three times what a loss in proportion would leave nothing of: a share of the weight is left.
        let rule = TripletStdp {
            depression: 1.5,
            by_weight: Some(by),
            ..plain
        };
        assert!((4.0 + down(&rule, (4.0, 0.0)) - 4.0 * (-3.0f64).exp()).abs() < 1e-12);
    }

    #[test]
    fn a_synapse_can_settle_around_a_weight_of_its_own() {
        let (_, by) = by_weight();
        let own = ByWeight { own: true, ..by };
        let ratio = (0.006f64 / 0.007).powf(1.0 / 0.6);
        for start in [0.05, 5.0] {
            // Its equilibrium, or the common reference if that is larger.
            for (equilibrium, around) in [(3.0, 3.0), (0.1, 0.5), (0.0, 0.5)] {
                let w = settled(own, start, equilibrium);
                assert!((w - ratio * around).abs() < 0.01 * around, "{equilibrium}: from {start} to {w}");
            }
        }
        assert!((settled(by, 5.0, 3.0) - ratio * 0.5).abs() < 0.005);
    }
}
