//! Neuromodulators in a running network: releases, the shard-local field that records them, and the per-neuron
//! view that turns them into concentrations (actors plan 09 §2).
//!
//! A release at time `t` and position `x` reaches a neuron at distance `d` (if `d ≤ radius`) at
//! `t + latency + d/speed`, with amplitude `amount·exp(−d/falloff)`, then decays with the clearance time constant.
//! Every shard holds the releases in a [`ModulatorField`]; neurons evaluate concentrations lazily, at their own
//! events, from their own position. Nothing ticks.
//!
//! A release is kept for as long as it can still matter (see [`ModulatorKind::retention_ms`]): until it has reached
//! every neuron it can reach and then cleared, to `e^(−20)` of its amplitude -- or, for a modulator that drives
//! three-factor learning, for at least [`RETENTION_MS`]: that integrates over the time since a synapse's last
//! update, so a synapse idle for longer than the release is kept loses its contribution. Neurons evaluate a
//! concentration from every release kept, so keeping releases longer than they matter makes every neuron's events
//! slower the longer a run goes on (a neuron releasing at 100 Hz kept 6,000 releases for a minute).

use std::sync::Arc;

use spikes_dna::ModulatorDescription;
use spikes_model::modulation::{pulse_integral, pulse_level};
use spikes_model::{Modulators, Pulse};
use tempo_runtime::{Actor, ActorId, Ctx, Field, SimDuration, SimTime, SpatialBroadcast};

use crate::messages::{Event, ModulatorMsg, NeuronMsg, SimMsg};

/// How long releases are kept, at least, in ms, for a modulator that drives three-factor learning (or one whose
/// spreading has no bound on its travel time; see [`ModulatorKind::retention_ms`]).
pub const RETENTION_MS: f64 = 60_000.0;

/// How many clearance time constants a release is kept for, after it reaches the last neuron it can reach: by then
/// it has decayed to `e^(−20)` (about 2·10⁻⁹) of its amplitude.
const CLEARANCE_SPANS: f64 = 20.0;

/// A modulator's spreading and clearance.
#[derive(Clone, Debug, PartialEq)]
pub struct ModulatorKind {
    /// Name.
    pub name: String,
    /// Clearance time constant in ms.
    pub clearance_ms: f64,
    /// Reach in µm.
    pub radius_um: f64,
    /// Spreading speed in µm/ms (= mm/s).
    pub speed_um_per_ms: f64,
    /// Delay from release to the start of spreading.
    pub latency: SimDuration,
    /// Falloff length in µm.
    pub falloff_um: Option<f64>,
    /// Whether any receptor has a direct-potential effect (then releases also wake the neurons they reach).
    pub direct: bool,
    /// Whether any receptor integrates it over time, for three-factor learning or weight decay (then releases are
    /// kept for at least [`RETENTION_MS`], so a synapse that is brought up to date late still sees them).
    pub integrated: bool,
}

impl ModulatorKind {
    /// From a parsed description; `direct` and `integrated` say whether any receptor uses it for a direct
    /// potential, and integrates it over time (three-factor learning or weight decay).
    pub fn from_description(d: &ModulatorDescription, direct: bool, integrated: bool) -> Self {
        Self {
            name: d.name.clone(),
            clearance_ms: d.clearance_ms,
            radius_um: d.radius_um,
            speed_um_per_ms: d.speed_m_per_s * 1e3,
            latency: SimDuration::from_millis_f64(d.latency_ms),
            falloff_um: d.falloff_um,
            direct,
            integrated,
        }
    }

    /// How long (ms) after it's released a release is kept: until it has reached every neuron it can reach (its
    /// latency, and the travel time across its reach) and then cleared ([`CLEARANCE_SPANS`] clearance times). For
    /// a modulator that drives three-factor learning, at least [`RETENTION_MS`]; and for one that spreads at a
    /// finite speed with no limit on its reach (so with no bound on its travel time), [`RETENTION_MS`] as well.
    pub fn retention_ms(&self) -> f64 {
        let travel_ms = if self.speed_um_per_ms.is_infinite() {
            0.0
        } else if self.radius_um.is_finite() {
            self.radius_um / self.speed_um_per_ms
        } else {
            RETENTION_MS
        };
        let cleared = self.latency.as_millis_f64() + travel_ms + CLEARANCE_SPANS * self.clearance_ms;
        if self.integrated {
            cleared.max(RETENTION_MS)
        } else {
            cleared
        }
    }

    /// When and how strongly a release at `center` at time `at` reaches `position`.
    fn pulse(&self, release: &ReleaseEvent, position: [f64; 3]) -> Option<Pulse> {
        let d = distance(release.center, position);
        if d > self.radius_um {
            return None;
        }
        let travel = if self.speed_um_per_ms.is_finite() {
            SimDuration::from_millis_f64(d / self.speed_um_per_ms)
        } else {
            SimDuration::ZERO
        };
        let falloff = self.falloff_um.map_or(1.0, |len| (-d / len).exp());
        Some(Pulse {
            arrival: release.at + self.latency + travel,
            amplitude: release.amount * falloff,
        })
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(&b).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()
}

/// One release.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReleaseEvent {
    /// Which modulator.
    pub kind: u16,
    /// When it was released.
    pub at: SimTime,
    /// Where, in µm.
    pub center: [f64; 3],
    /// How much.
    pub amount: f64,
}

/// The releases every shard knows about.
#[derive(Clone, Debug)]
pub struct ModulatorField {
    kinds: Arc<Vec<ModulatorKind>>,
    releases: Vec<ReleaseEvent>,
}

impl ModulatorField {
    /// A field for these modulators, with no releases yet.
    pub fn new(kinds: Arc<Vec<ModulatorKind>>) -> Self {
        Self {
            kinds,
            releases: Vec::new(),
        }
    }

    /// The modulators.
    pub fn kinds(&self) -> &[ModulatorKind] {
        &self.kinds
    }

    /// Releases currently retained.
    pub fn releases(&self) -> &[ReleaseEvent] {
        &self.releases
    }

    /// Replaces the releases still in effect (restoring a snapshot).
    pub fn set_releases(&mut self, releases: Vec<ReleaseEvent>) {
        self.releases = releases;
    }

    /// The concentrations seen from `position`.
    pub fn at(&self, position: [f64; 3]) -> FieldView<'_> {
        FieldView { field: self, position }
    }

    fn pulses(&self, kind: u16, position: [f64; 3]) -> impl Iterator<Item = Pulse> + '_ {
        let k = &self.kinds[usize::from(kind)];
        self.releases
            .iter()
            .filter(move |r| r.kind == kind)
            .filter_map(move |r| k.pulse(r, position))
    }
}

impl Field for ModulatorField {
    type Update = ReleaseEvent;

    fn apply(&mut self, at: SimTime, release: ReleaseEvent) {
        let kinds = Arc::clone(&self.kinds);
        self.releases.retain(|r| {
            let keep_ms = kinds[usize::from(r.kind)].retention_ms();
            at.saturating_duration_since(r.at).as_millis_f64() < keep_ms
        });
        self.releases.push(release);
    }
}

/// Modulator concentrations at one position.
#[derive(Copy, Clone, Debug)]
pub struct FieldView<'a> {
    field: &'a ModulatorField,
    position: [f64; 3],
}

impl Modulators for FieldView<'_> {
    fn level(&self, kind: u16, t: SimTime) -> f64 {
        pulse_level(self.field.pulses(kind, self.position), self.clearance_ms(kind), t)
    }

    fn decayed_integral(&self, kind: u16, t0: SimTime, t1: SimTime, tau_ms: f64) -> f64 {
        pulse_integral(
            self.field.pulses(kind, self.position),
            self.clearance_ms(kind),
            t0,
            t1,
            tau_ms,
        )
    }

    fn clearance_ms(&self, kind: u16) -> f64 {
        self.field.kinds[usize::from(kind)].clearance_ms
    }
}

/// Releases `amount` of modulator `kind` at `center` at time `at` (now or later, e.g. a spike after its rise
/// time): every shard's field learns of it after the modulator's latency, and, for modulators with
/// direct-potential receptors, the neurons it reaches are woken on arrival.
pub(crate) fn release(
    ctx: &mut Ctx<'_, SimMsg, Event>,
    kinds: &[ModulatorKind],
    kind: u16,
    amount: f64,
    center: [f64; 3],
    at: SimTime,
) {
    let Some(k) = kinds.get(usize::from(kind)) else {
        return;
    };
    let wait = at.saturating_duration_since(ctx.now()) + k.latency;
    ctx.update_field::<ModulatorField>(
        wait,
        ReleaseEvent {
            kind,
            at,
            center,
            amount,
        },
    );
    if k.direct {
        ctx.broadcast_spatial(
            SpatialBroadcast {
                center,
                radius: k.radius_um,
                base_delay: wait,
                speed: k.speed_um_per_ms * 1e3, // position units (µm) per second
            },
            SimMsg::Neuron(NeuronMsg::Modulate),
        );
    }
}

/// A release site that isn't a neuron, e.g. a "reward" button in the UI: send it
/// [`ModulatorMsg::Release`] (with `Control::inject_live`) to release a modulator at its position.
#[derive(Clone, Debug)]
pub struct ModulatorRelease {
    /// Where releases happen, in µm.
    pub position: [f64; 3],
    /// The network's modulators.
    pub kinds: Arc<Vec<ModulatorKind>>,
}

impl Actor<SimMsg, Event> for ModulatorRelease {
    fn on_message(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, _from: ActorId, msg: SimMsg) {
        if let SimMsg::Modulator(ModulatorMsg::Release { kind, amount }) = msg {
            let now = ctx.now();
            release(ctx, &self.kinds, kind, f64::from(amount), self.position, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: f64) -> SimTime {
        SimTime::from_start(SimDuration::from_millis_f64(v))
    }

    /// A modulator clearing in 30 ms after a 1 ms latency, spreading instantly everywhere (as `engram-ei`'s gate).
    fn kind(three_factor: bool) -> ModulatorKind {
        ModulatorKind {
            name: "m".into(),
            clearance_ms: 30.0,
            radius_um: f64::INFINITY,
            speed_um_per_ms: f64::INFINITY,
            latency: SimDuration::from_millis_f64(1.0),
            falloff_um: None,
            direct: false,
            integrated: three_factor,
        }
    }

    /// Releases every 10 ms for `until_ms`, and how many are kept.
    fn kept_after(kind: ModulatorKind, until_ms: f64) -> usize {
        let mut field = ModulatorField::new(Arc::new(vec![kind]));
        let mut t = 0.0;
        while t <= until_ms {
            field.apply(
                ms(t),
                ReleaseEvent {
                    kind: 0,
                    at: ms(t),
                    center: [0.0; 3],
                    amount: 1.0,
                },
            );
            t += 10.0;
        }
        field.releases().len()
    }

    #[test]
    fn keeps_a_release_until_it_has_cleared() {
        // latency + 20 clearance times: 601 ms
        assert!((kind(false).retention_ms() - 601.0).abs() < 1e-9);
        // releasing every 10 ms for 10 s keeps the last 601 ms' worth, not all 1,001
        assert_eq!(kept_after(kind(false), 10_000.0), 61);
    }

    #[test]
    fn keeps_a_three_factor_modulators_releases_for_a_minute() {
        assert_eq!(kind(true).retention_ms(), RETENTION_MS);
        assert_eq!(kept_after(kind(true), 10_000.0), 1_001);
    }

    #[test]
    fn keeps_a_release_until_it_has_reached_the_far_edge_of_its_reach() {
        // 1 mm reach at 1 mm/s: a second of travel after the latency
        let slow = ModulatorKind {
            radius_um: 1_000.0,
            speed_um_per_ms: 1.0,
            ..kind(false)
        };
        assert!((slow.retention_ms() - (1.0 + 1_000.0 + 600.0)).abs() < 1e-9);
        // with no limit on the reach, the travel time has no bound: a minute, as before
        let unbounded = ModulatorKind {
            speed_um_per_ms: 1.0,
            ..kind(false)
        };
        assert!(unbounded.retention_ms() >= RETENTION_MS);
    }

    #[test]
    fn a_dropped_release_no_longer_mattered() {
        // the level with and without the dropped releases: the same, to within what the dropped ones had left
        // (each decayed to below e^(−20) of its amplitude; together a few parts in 10⁹ here)
        let k = kind(false);
        let mut field = ModulatorField::new(Arc::new(vec![k.clone()]));
        let mut all = Vec::new();
        let mut t = 0.0;
        while t <= 5_000.0 {
            let r = ReleaseEvent {
                kind: 0,
                at: ms(t),
                center: [0.0; 3],
                amount: 1.0,
            };
            field.apply(ms(t), r);
            all.push(r);
            t += 10.0;
        }
        let now = ms(5_000.5);
        let kept = field.at([0.0; 3]).level(0, now);
        let mut everything = ModulatorField::new(Arc::new(vec![k]));
        everything.set_releases(all);
        let whole = everything.at([0.0; 3]).level(0, now);
        assert!((kept - whole).abs() <= 1e-8 * whole, "kept {kept}, all {whole}");
    }
}
