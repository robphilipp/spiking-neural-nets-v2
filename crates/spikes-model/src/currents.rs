//! Slow currents into an integrator's membrane: synaptic currents with their own time course, and adaptation.
//!
//! Most input moves the membrane potential at once (a synapse's weight is a jump in mV). A **slow synapse** instead
//! injects a current that decays with its own time constant `τs`, like an NMDA receptor's: the potential then follows
//! `du/dt = −u/τm + I(t)`, with `I` jumping by `q/τs` at each signal and decaying as `e^(−t/τs)`. The charge `q`
//! is the signal's weight in mV: a slow synapse delivers the same total drive as a fast one of the same weight, but
//! spread out. Its effect on the potential is `q·κ(t)/τs`, the difference of two exponentials
//! `κ(t) = (e^(−t/τs) − e^(−t/τm)) / (1/τm − 1/τs)`, which peaks later and lower than a jump (for `τs` = 100 ms and
//! `τm` = 20 ms, at about 40 ms and 0.13 q) and lasts about `τs`.
//!
//! A slow synapse may also be **voltage-gated**, as NMDA receptors are by magnesium: its current flows into the
//! membrane scaled by `1/(1 + e^(−(u − u½)/k))` at the present potential `u`, while the current itself (the open
//! channels) decays regardless. So it adds most to cells that are already depolarized, and a cell it depolarizes
//! lets more of it in: a threshold effect. The gate is held constant between updates and taken again from the
//! potential at each one: every event at the neuron, and wake-ups at most [`GATE_REFRESH_MS`] apart while a gated
//! current could still carry the neuron over threshold.
//!
//! **Adaptation** is the same kind of current, negative, triggered by the neuron's own spikes: each spike adds
//! `−a/τa`. Firing steadily at rate `r` it holds the potential down by about `τm·r·a` (for `τm` = 20 ms, 50 Hz and
//! `a` = 1 mV, 1 mV), and it fades with `τa` after the firing stops.
//!
//! Everything is in closed form: currents with the same time constant share one entry, and the neuron asks for a
//! wake-up when the currents will carry it over threshold between events.

use crate::units::decay;

/// One slow current: its level `I` in mV/ms, decaying with `tau_ms`, and its voltage gate, if any.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Current {
    /// Time constant in ms.
    pub tau_ms: f64,
    /// Level in mV/ms, before the gate.
    pub level: f64,
    /// Voltage gate on its flow into the membrane.
    #[serde(default)]
    pub gate: Option<VoltageGate>,
}

impl Current {
    /// The gate's opening at potential `u_mv` (1 without a gate).
    fn open(&self, u_mv: f64) -> f64 {
        self.gate.map_or(1.0, |g| g.open(u_mv))
    }
}

/// While a voltage-gated current could still carry a neuron over threshold, the neuron wakes at least this often
/// (ms) to take the gate again.
pub const GATE_REFRESH_MS: f64 = 2.0;

/// A slow synapse's current (see the module documentation).
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SynapticCurrent {
    /// Decay time constant `τs` in ms.
    pub tau_ms: f64,
    /// Voltage gate, if any.
    pub gate: Option<VoltageGate>,
    /// A synapse that is fast and slow at once (AMPA and NMDA receptors): the signal also jumps the potential by its
    /// weight, and the current carries this many times that charge. `None`: slow only, the current carries it all.
    pub ratio: Option<f64>,
}

impl SynapticCurrent {
    /// How a signal of this size divides: the jump, and the current's charge (mV).
    pub fn divide(&self, value: f64) -> (f64, f64) {
        self.ratio.map_or((0.0, value), |r| (value, r * value))
    }
}

/// A sigmoid voltage gate: `1/(1 + e^(−(u − u½)/k))`.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VoltageGate {
    /// Half-activation potential `u½` in mV.
    pub half_mv: f64,
    /// Slope `k` in mV (> 0).
    pub slope_mv: f64,
}

impl VoltageGate {
    /// The NMDA receptor's Mg²⁺ block (Jahr & Stevens 1990), `1/(1 + [Mg]/3.57 mM · e^(−0.062 u))` with `u` in mV:
    /// a sigmoid with slope 1/0.062 ≈ 16.1 mV, half open at `ln([Mg]/3.57)/0.062` (−20.5 mV at 1 mM).
    pub fn magnesium_block(mg_mm: f64) -> Self {
        Self {
            half_mv: (mg_mm / 3.57).ln() / 0.062,
            slope_mv: 1.0 / 0.062,
        }
    }

    /// The gate's opening at potential `u_mv`, in `(0, 1)`.
    pub fn open(self, u_mv: f64) -> f64 {
        1.0 / (1.0 + (-(u_mv - self.half_mv) / self.slope_mv).exp())
    }
}

/// Spike-triggered adaptation (see the module documentation).
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Adaptation {
    /// Charge per spike `a` in mV.
    pub amount_mv: f64,
    /// Decay time constant `τa` in ms.
    pub tau_ms: f64,
}

/// Below this charge (`|I|·τ`, mV) a current is dropped.
const NEGLIGIBLE_MV: f64 = 1e-6;

/// `κ(t)`: the potential at `t` from a unit current level that decays with `tau_s`, into a membrane with `tau_m`.
pub fn kernel(tau_m: f64, tau_s: f64, t: f64) -> f64 {
    let rate = 1.0 / tau_m - 1.0 / tau_s;
    if rate.abs() < 1e-12 {
        t * decay(t, tau_m)
    } else {
        (decay(t, tau_s) - decay(t, tau_m)) / rate
    }
}

/// The largest value of [`kernel`] over `t ≥ 0`.
pub fn kernel_peak(tau_m: f64, tau_s: f64) -> f64 {
    let rate = 1.0 / tau_m - 1.0 / tau_s;
    let t = if rate.abs() < 1e-12 {
        tau_m
    } else {
        (tau_s / tau_m).ln() / rate
    };
    kernel(tau_m, tau_s, t)
}

/// Adds charge `q` (mV, before any gate) to the current with time constant `tau_ms` and gate `gate`.
pub fn add(currents: &mut Vec<Current>, tau_ms: f64, q: f64, gate: Option<VoltageGate>) {
    match currents.iter_mut().find(|c| c.tau_ms == tau_ms && c.gate == gate) {
        Some(c) => c.level += q / tau_ms,
        None => currents.push(Current {
            tau_ms,
            level: q / tau_ms,
            gate,
        }),
    }
}

/// What the currents add to the potential over the next `dt` ms (into a membrane with `tau_m`), with each gate held
/// at its opening at potential `u_mv`, without changing them.
pub fn contribution(currents: &[Current], tau_m: f64, dt: f64, u_mv: f64) -> f64 {
    currents
        .iter()
        .map(|c| c.level * c.open(u_mv) * kernel(tau_m, c.tau_ms, dt))
        .sum()
}

/// Advances the currents by `dt` ms from potential `u_mv` and returns what they added to the potential meanwhile
/// (gates held at `u_mv`). Negligible ones are dropped.
#[inline(always)]
pub fn advance(currents: &mut Vec<Current>, tau_m: f64, dt: f64, u_mv: f64) -> f64 {
    if currents.is_empty() || dt <= 0.0 {
        return 0.0;
    }
    advance_some(currents, tau_m, dt, u_mv)
}

fn advance_some(currents: &mut Vec<Current>, tau_m: f64, dt: f64, u_mv: f64) -> f64 {
    let added = contribution(currents, tau_m, dt, u_mv);
    fade(currents, dt);
    added
}

/// Lets `dt` ms pass for the currents, without a membrane that they flow into.
pub(crate) fn fade(currents: &mut Vec<Current>, dt: f64) {
    for c in currents.iter_mut() {
        c.level *= decay(dt, c.tau_ms);
    }
    drop_negligible(currents);
}

/// Drops the currents that have faded.
pub(crate) fn drop_negligible(currents: &mut Vec<Current>) {
    currents.retain(|c| (c.level * c.tau_ms).abs() > NEGLIGIBLE_MV);
}

/// Whether a voltage-gated excitatory current is flowing.
pub fn gated_excitation(currents: &[Current]) -> bool {
    currents.iter().any(|c| c.gate.is_some() && c.level > 0.0)
}

/// An upper bound on what the excitatory currents can still add to the potential, whatever their gates do.
pub fn excitatory_bound(currents: &[Current], tau_m: f64) -> f64 {
    currents
        .iter()
        .filter(|c| c.level > 0.0)
        .map(|c| c.level * kernel_peak(tau_m, c.tau_ms))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Euler integration of du/dt = −u/τm + I(t) with I decaying, as a reference.
    fn euler(u0: f64, tau_m: f64, level: f64, tau_s: f64, t: f64) -> f64 {
        let steps = 200_000;
        let h = t / f64::from(steps);
        let (mut u, mut i) = (u0, level);
        for _ in 0..steps {
            u += h * (-u / tau_m + i);
            i -= h * i / tau_s;
        }
        u
    }

    #[test]
    fn the_kernel_solves_the_membrane_equation() {
        for (tau_m, tau_s) in [(20.0, 100.0), (20.0, 5.0), (20.0, 20.0), (10.0, 150.0)] {
            for t in [1.0, 10.0, 40.0, 200.0] {
                let exact = 3.0 * kernel(tau_m, tau_s, t);
                let reference = euler(0.0, tau_m, 3.0, tau_s, t);
                assert!(
                    (exact - reference).abs() < 1e-3 * reference.abs().max(1.0),
                    "τm {tau_m}, τs {tau_s}, t {t}"
                );
            }
        }
    }

    #[test]
    fn a_slow_synapse_delivers_the_same_charge_later_and_lower() {
        // Charge 1 mV through τs = 100 ms into τm = 20 ms: the peak is about 0.13 mV, about 40 ms in.
        let peak = kernel_peak(20.0, 100.0) / 100.0;
        assert!((peak - 0.134).abs() < 0.002, "{peak}");
        // As τs shrinks it becomes a jump of the full charge.
        assert!((kernel(20.0, 1e-3, 0.05) / 1e-3 - 1.0).abs() < 0.01);
    }

    #[test]
    fn advancing_in_steps_is_the_same_as_in_one() {
        let mut a = Vec::new();
        add(&mut a, 100.0, 2.0, None);
        add(&mut a, 5.0, -1.0, None);
        let mut b = a.clone();
        let one = advance(&mut a, 20.0, 30.0, 0.0);
        // u0 = 0: the two-step potential is the first step's, decayed, plus the second step's.
        let first = advance(&mut b, 20.0, 12.0, 0.0);
        let second = advance(&mut b, 20.0, 18.0, 0.0);
        let two = first * decay(18.0, 20.0) + second;
        assert!((one - two).abs() < 1e-12, "{one} {two}");
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.tau_ms, y.tau_ms);
            assert!((x.level - y.level).abs() < 1e-15);
        }
    }

    #[test]
    fn the_bound_is_never_exceeded() {
        let mut c = Vec::new();
        add(&mut c, 100.0, 5.0, None);
        add(&mut c, 8.0, 2.0, None);
        add(&mut c, 150.0, -3.0, None);
        let bound = excitatory_bound(&c, 20.0);
        for t in 0..1000 {
            assert!(contribution(&c, 20.0, f64::from(t), 0.0) <= bound + 1e-12);
        }
    }

    #[test]
    fn the_gate_opens_with_depolarization() {
        let g = VoltageGate {
            half_mv: 5.0,
            slope_mv: 2.0,
        };
        assert!((g.open(5.0) - 0.5).abs() < 1e-12);
        assert!(g.open(-10.0) < 0.001 && g.open(15.0) > 0.99);
    }

    #[test]
    fn a_gated_current_follows_the_potential_it_raises() {
        // Euler with the gate applied continuously, against the event-based update taken every 0.5 ms (as the
        // refresh wake-ups and incoming events do): they agree closely, and both rise well above a gate frozen at
        // the starting potential (about 17.6 mV against 5.3 at 60 ms).
        let g = VoltageGate {
            half_mv: 8.0,
            slope_mv: 2.0,
        };
        let (tau_m, tau_s, u0, q) = (20.0, 100.0, 6.0, 150.0);
        let steps = 400_000;
        let h = 60.0 / f64::from(steps);
        let (mut u, mut i) = (u0, q / tau_s);
        for _ in 0..steps {
            u += h * (-u / tau_m + i * g.open(u));
            i -= h * i / tau_s;
        }
        let mut c = Vec::new();
        add(&mut c, tau_s, q, Some(g));
        let mut stepped = u0;
        for _ in 0..120 {
            stepped = stepped * decay(0.5, tau_m) + advance(&mut c, tau_m, 0.5, stepped);
        }
        let mut frozen = Vec::new();
        add(&mut frozen, tau_s, q, Some(g));
        let once = u0 * decay(60.0, tau_m) + advance(&mut frozen, tau_m, 60.0, u0);
        assert!((stepped - u).abs() < 0.05 * u.abs(), "{stepped} {u}");
        assert!(u > 2.0 * once, "{u} {once}");
        assert!(gated_excitation(&c) && !gated_excitation(&[]));
    }

    #[test]
    fn the_magnesium_block_is_jahr_and_stevens() {
        let g = VoltageGate::magnesium_block(1.0);
        for u in [-80.0, -65.0, -40.0, -20.0, 0.0, 20.0] {
            let js = 1.0 / (1.0 + (1.0 / 3.57) * (-0.062f64 * u).exp());
            assert!((g.open(u) - js).abs() < 1e-12, "{u}");
        }
    }
}
