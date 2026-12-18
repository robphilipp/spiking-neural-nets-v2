//! Intrinsic plasticity: an excitability offset `b` (mV) added to the membrane potential when testing against the
//! threshold.
//!
//! - **LTP-IE** (as in v1): each spike raises `b` by `η·exp(−(b + b₀))`; between spikes `b` decays with time
//!   constant `τ_b`.
//! - **Homeostasis** (new, optional): the neuron keeps a firing-rate estimate `r(t)` (an exponential trace of its
//!   spikes with window `τ_r`) and `b` is pushed toward the value that keeps `r` at a target: sustained firing
//!   above the target lowers excitability, inactivity raises it. `db/dt = κ·(r* − r(t))`, integrated exactly
//!   between events (no ticks):
//!   `∫₀^Δ (r* − r₀·e^(−s/τ_r)) ds = r*·Δ − r₀·τ_r·(1 − e^(−Δ/τ_r))`.

use crate::units::decay;

/// Intrinsic-plasticity parameters (`ipb`, `ipl`, `ipd`, plus the optional homeostasis).
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IntrinsicParams {
    /// `b₀` in mV (`ipb`).
    pub base_mv: f64,
    /// Learning rate `η` in mV (`ipl`). Zero turns LTP-IE off.
    pub learning_mv: f64,
    /// Decay time constant `τ_b` in ms (`ipd`).
    pub decay_ms: f64,
    /// Homeostatic regulation; `None` keeps v1's LTP-IE only.
    pub homeostasis: Option<Homeostasis>,
}

impl IntrinsicParams {
    /// No intrinsic plasticity.
    pub const OFF: Self = Self {
        base_mv: 0.0,
        learning_mv: 0.0,
        decay_ms: f64::INFINITY,
        homeostasis: None,
    };
}

/// Homeostatic intrinsic plasticity.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Homeostasis {
    /// Target firing rate `r*` in Hz.
    pub target_hz: f64,
    /// Regulation strength `κ` in mV per (Hz·s): how fast `b` moves per unit of rate error.
    pub strength: f64,
    /// Rate-estimate window `τ_r` in ms.
    pub window_ms: f64,
    /// Lower bound on `b` in mV.
    pub min_mv: f64,
    /// Upper bound on `b` in mV.
    pub max_mv: f64,
}

impl IntrinsicParams {
    /// Advances `b` and the rate estimate over `dt_ms` without spikes.
    pub fn advance(&self, b: &mut f64, rate_hz: &mut f64, dt_ms: f64) {
        if dt_ms <= 0.0 {
            return;
        }
        let db = decay(dt_ms, self.decay_ms);
        let Some(h) = &self.homeostasis else {
            // (Zero stays zero: skip the exp when intrinsic plasticity hasn't moved `b`.)
            if *b != 0.0 {
                *b *= db;
            }
            return;
        };
        // Exact solution of db/dt = −b/τ_b + κ·(r* − r(t)), with r(t) = r₀·e^(−t/τ_r) decaying between spikes:
        //   b(Δ) = b₀·e^(−Δ/τ_b) + κ·r*·∫₀^Δ e^(−(Δ−s)/τ_b) ds − κ·r₀·∫₀^Δ e^(−s/τ_r)·e^(−(Δ−s)/τ_b) ds.
        // (κ is in mV per Hz·s, times in ms: hence the 1e-3.) The bounds are applied at events.
        let dr = decay(dt_ms, h.window_ms);
        let target = h.target_hz * kernel(dt_ms, self.decay_ms, f64::INFINITY);
        let estimate = *rate_hz * kernel(dt_ms, self.decay_ms, h.window_ms);
        *b = (*b * db + h.strength * 1e-3 * (target - estimate)).clamp(h.min_mv, h.max_mv);
        *rate_hz *= dr;
    }

    /// Updates `b` and the rate estimate for a spike.
    pub fn on_spike(&self, b: &mut f64, rate_hz: &mut f64) {
        if self.learning_mv != 0.0 {
            *b += self.learning_mv * (-(*b + self.base_mv)).exp();
        }
        if let Some(h) = &self.homeostasis {
            *rate_hz += 1e3 / h.window_ms;
            *b = b.clamp(h.min_mv, h.max_mv);
        }
    }
}

/// `∫₀^Δ e^(−s/τ_r)·e^(−(Δ−s)/τ_b) ds` in ms, for time constants that may be infinite (no decay) or equal.
fn kernel(dt_ms: f64, tau_b: f64, tau_r: f64) -> f64 {
    let rate = |tau: f64| if tau.is_finite() && tau > 0.0 { 1.0 / tau } else { 0.0 };
    let (kb, kr) = (rate(tau_b), rate(tau_r));
    let k = kb - kr;
    if (k * dt_ms).abs() < 1e-6 {
        // Equal rates (or both zero): Δ·e^(−Δ/τ), with the first-order correction.
        dt_ms * (-kr * dt_ms).exp() * (1.0 - 0.5 * k * dt_ms)
    } else {
        ((-kr * dt_ms).exp() - (-kb * dt_ms).exp()) / k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ltp_ie_matches_v1() {
        let p = IntrinsicParams {
            base_mv: 0.5,
            learning_mv: 0.01,
            decay_ms: 1_000.0,
            homeostasis: None,
        };
        let (mut b, mut r) = (0.2, 0.0);
        p.on_spike(&mut b, &mut r);
        assert!((b - (0.2 + 0.01 * (-0.7f64).exp())).abs() < 1e-15);
        let before = b;
        p.advance(&mut b, &mut r, 1_000.0);
        assert!((b - before * (-1.0f64).exp()).abs() < 1e-15);
    }

    fn homeostatic() -> IntrinsicParams {
        IntrinsicParams {
            base_mv: 0.0,
            learning_mv: 0.0,
            decay_ms: f64::INFINITY,
            homeostasis: Some(Homeostasis {
                target_hz: 10.0,
                strength: 0.5,
                window_ms: 1_000.0,
                min_mv: -5.0,
                max_mv: 5.0,
            }),
        }
    }

    /// Fires regularly at `hz` for `seconds`, starting with the rate estimate already at `hz` (its steady state),
    /// and returns the final `b`. The rate is imposed, not affected by `b`, so this checks the regulation signal
    /// alone.
    fn drive(p: &IntrinsicParams, hz: f64, seconds: f64) -> f64 {
        let (mut b, mut r) = (0.0, hz);
        let step = 1e3 / hz;
        let mut t = 0.0;
        while t < seconds * 1e3 {
            p.advance(&mut b, &mut r, step);
            p.on_spike(&mut b, &mut r);
            t += step;
        }
        b
    }

    #[test]
    fn homeostasis_lowers_excitability_when_firing_fast_and_raises_it_when_quiet() {
        let p = homeostatic();
        assert!(drive(&p, 50.0, 2.0) < -1.0, "firing above the target lowers b");
        assert!(
            drive(&p, 10.0, 10.0).abs() < 0.5,
            "firing at the target holds b near where it was"
        );
        // Silence: b rises at κ·r* per second until it hits the bound.
        let (mut b, mut r) = (0.0, 0.0);
        p.advance(&mut b, &mut r, 400.0);
        assert!((b - 0.5 * 10.0 * 0.4).abs() < 1e-12);
        p.advance(&mut b, &mut r, 10_000.0);
        assert_eq!(b, 5.0, "clamped at the upper bound");
    }

    #[test]
    fn homeostasis_integration_is_exact_across_splits() {
        let p = homeostatic();
        let (mut b1, mut r1) = (0.3, 25.0);
        p.advance(&mut b1, &mut r1, 700.0);
        let (mut b2, mut r2) = (0.3, 25.0);
        for _ in 0..7 {
            p.advance(&mut b2, &mut r2, 100.0);
        }
        assert!((b1 - b2).abs() < 1e-12 && (r1 - r2).abs() < 1e-12);
    }

    #[test]
    fn homeostasis_with_decay_is_exact_across_splits_and_matches_fine_steps() {
        // With a finite τ_b the old update (decay, then add the undecayed integral) depended on the step size.
        for tau_b in [500.0, 1_000.0] {
            let p = IntrinsicParams {
                decay_ms: tau_b,
                ..homeostatic()
            };
            let (mut b1, mut r1) = (0.3, 25.0);
            p.advance(&mut b1, &mut r1, 700.0);
            let (mut b2, mut r2) = (0.3, 25.0);
            for _ in 0..7 {
                p.advance(&mut b2, &mut r2, 100.0);
            }
            assert!((b1 - b2).abs() < 1e-12 && (r1 - r2).abs() < 1e-12, "τ_b = {tau_b}");
            // Euler with 1 µs steps.
            let h = p.homeostasis.unwrap();
            let (mut b, mut r, step) = (0.3f64, 25.0f64, 1e-3);
            for _ in 0..700_000 {
                b += step * (-b / tau_b + h.strength * 1e-3 * (h.target_hz - r));
                r -= step * r / h.window_ms;
            }
            assert!((b1 - b.clamp(h.min_mv, h.max_mv)).abs() < 1e-5, "τ_b = {tau_b}: {b1} vs {b}");
        }
    }

    #[test]
    fn kernel_is_continuous_where_the_time_constants_meet() {
        let near = kernel(300.0, 1_000.0, 1_000.0 * (1.0 + 1e-9));
        let at = kernel(300.0, 1_000.0, 1_000.0);
        let apart = kernel(300.0, 1_000.0, 1_001.0);
        assert!((near - at).abs() < 1e-7 && (apart - at).abs() < 0.1, "{near} {at} {apart}");
        assert!((kernel(300.0, f64::INFINITY, f64::INFINITY) - 300.0).abs() < 1e-12);
    }
}
