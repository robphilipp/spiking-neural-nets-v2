//! The body that the network's muscles bend, and that neurons feel (`stretch` in the description). Its actor hears the
//! muscles' spikes, works out the bend once a tick, and sends the neurons that feel it small inputs.
//!
//! The bend is worked out as the app does to draw it (`apps/spikes-ui/src/body.ts`); a test keeps the two in agreement.

use std::collections::HashMap;

use spikes_dna::{BodySide, NetworkDescription, Shape};
use tempo_runtime::{Actor, ActorId, Ctx, SimDuration, SimTime};

use crate::messages::{Event, InputMsg, NeuronMsg, NeuronRef, SimMsg, Tell};

/// The body is worked out in this many sections.
pub const SECTIONS: usize = 60;

/// The time from a muscle's spike to its pull. The same however the network is spread over threads and machines, so that
/// results are too (on several machines with a longer shortest delay between them, it's that).
pub const PULL_DELAY: SimDuration = SimDuration::from_millis(5);

/// How often the bend is worked out and felt.
pub const TICK: SimDuration = SimDuration::from_millis(1);

/// Drives weaker than this, in mV per ms, are not sent: a body that has come to rest costs the neurons nothing.
const WEAKEST: f64 = 1e-4;

/// A body's bend, as its muscles pull.
#[derive(Clone, Debug)]
pub struct Bend {
    pull_ms: f64,
    follow_ms: f64,
    full_difference_hz: f64,
    most_bend: f64,
    /// Each muscle's strength: above 0 for the back's, below for the belly's.
    strengths: Vec<f64>,
    /// Each section's muscles and their shares of its pull, which add up to 1 on each side.
    shares: Vec<Vec<(u32, f64)>>,
    /// Each muscle's recent rate, Hz, times its strength.
    pulls: Vec<f64>,
    /// How much each section bends, in radians over the body's length: above 0 toward the back.
    bend: Vec<f64>,
}

impl Bend {
    /// That of a straight body. `muscles`: each one's place along it, from 0 to 1, and its strength, below 0 for the
    /// belly's.
    pub fn new(body: &spikes_dna::Body, muscles: &[(f64, f64)]) -> Self {
        let shares = (0..SECTIONS)
            .map(|s| {
                // A section goes by the muscles near it: within about the distance between neighbors, and at least the
                // nearest one.
                let at = (s as f64 + 0.5) / SECTIONS as f64;
                let side = |back: bool| {
                    let own = (0u32..).zip(muscles).filter(move |(_, m)| (m.1 > 0.0) == back);
                    let away: Vec<(u32, f64)> = own.map(|(i, m)| (i, (m.0 - at).abs())).collect();
                    let width = away.iter().map(|a| a.1).fold(f64::INFINITY, f64::min).max(0.03);
                    let weight = |d: f64| (-(d / width).powi(2) / 2.0).exp();
                    let sum: f64 = away.iter().map(|a| weight(a.1)).sum();
                    let shares = away.into_iter().map(move |(i, d)| (i, weight(d) / sum));
                    shares.filter(|s| s.1 > 0.001).collect::<Vec<_>>()
                };
                [side(true), side(false)].concat()
            })
            .collect();
        Self {
            pull_ms: body.pull_ms,
            follow_ms: body.follow_ms,
            full_difference_hz: body.full_difference_hz,
            most_bend: body.most_bend,
            strengths: muscles.iter().map(|m| m.1).collect(),
            shares,
            pulls: vec![0.0; muscles.len()],
            bend: vec![0.0; SECTIONS],
        }
    }

    /// A spike of this muscle, this long after the last [`Self::pass`].
    pub fn pull(&mut self, muscle: u32, after_ms: f64) {
        // (As much more now as will have faded until then.)
        let amount = 1000.0 / self.pull_ms * (after_ms / self.pull_ms).exp();
        self.pulls[muscle as usize] += self.strengths[muscle as usize] * amount;
    }

    /// Lets time pass.
    pub fn pass(&mut self, ms: f64) {
        let fade = (-ms / self.pull_ms).exp();
        self.pulls.iter_mut().for_each(|p| *p *= fade);
        let follow = 1.0 - (-ms / self.follow_ms).exp();
        for (bend, shares) in self.bend.iter_mut().zip(&self.shares) {
            let difference: f64 = shares.iter().map(|&(i, share)| self.pulls[i as usize] * share).sum();
            let to = self.most_bend * (difference / self.full_difference_hz).tanh();
            *bend += (to - *bend) * follow;
        }
    }

    /// How much each section bends, in radians over the body's length: above 0 toward the back.
    pub fn sections(&self) -> &[f64] {
        &self.bend
    }
}

/// The stretch of a body that a neuron feels.
#[derive(Copy, Clone, Debug)]
struct Feeler {
    /// From here to here, in sections from the start.
    from: f64,
    to: f64,
    /// In mV per ms at the most bend: above 0 if a bend toward the back excites.
    strength: f64,
    fade_ms: Option<f64>,
}

/// The body as an actor.
#[derive(Debug)]
pub struct Body {
    tick: SimDuration,
    bend: Bend,
    /// Which muscle each of its actors is.
    muscles: HashMap<ActorId, u32>,
    /// The neurons that feel it, and what they feel: this many of the feelers each, in order.
    feeling: Vec<(NeuronRef, u32)>,
    feelers: Vec<Feeler>,
    /// What changes.
    state: BodyState,
}

/// What changes of a body, besides the bend itself.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct BodyState {
    /// The last tick, once it has started.
    at: Option<SimTime>,
    /// What each feeler has got used to.
    usual: Vec<f64>,
}

/// A body, as saved.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BodySnapshot {
    state: BodyState,
    pulls: Vec<f64>,
    bend: Vec<f64>,
}

impl Body {
    /// The body of a network, if its bend does anything to a neuron. `id`: each neuron's actor.
    pub fn of(description: &NetworkDescription, id: impl Fn(u32) -> ActorId, tick: SimDuration) -> Option<Self> {
        let body = description.body.as_ref().filter(|b| b.is_felt())?;
        let mut muscles: Vec<(u32, f64)> = Vec::new();
        for m in &body.muscles {
            let sign = if m.side == BodySide::Back { 1.0 } else { -1.0 };
            muscles.extend(m.neurons.iter().map(|i| (i, sign * m.strength)));
        }
        let line = Line::of(description, &muscles);
        let place = |neuron: u32| {
            line.place(
                description
                    .neurons
                    .get(neuron as usize)
                    .expect("it's there")
                    .location_um(),
            )
        };
        let placed: Vec<(f64, f64)> = muscles.iter().map(|&(i, strength)| (place(i), strength)).collect();

        // Each neuron's stretches together, neurons in order.
        let mut felt: Vec<(u32, Feeler)> = Vec::new();
        for s in body.stretch.iter().filter(|s| s.strength > 0.0) {
            let sign = if s.side == BodySide::Back { 1.0 } else { -1.0 };
            for neuron in s.neurons.iter() {
                let at = place(neuron);
                let section = |at: f64| at.clamp(0.0, 1.0) * SECTIONS as f64;
                felt.push((
                    neuron,
                    Feeler {
                        from: section(at - s.ahead_um / line.length_um()),
                        to: section(at + s.behind_um / line.length_um()),
                        strength: sign * s.strength,
                        fade_ms: s.fade_ms,
                    },
                ));
            }
        }
        felt.sort_by_key(|f| f.0);
        let feeling = (felt.chunk_by(|a, b| a.0 == b.0))
            .map(|own| (NeuronRef::new(id(own[0].0)), own.len() as u32))
            .collect();
        Some(Self {
            tick,
            bend: Bend::new(body, &placed),
            muscles: (0..).zip(&muscles).map(|(k, m)| (id(m.0), k)).collect(),
            feeling,
            state: BodyState {
                at: None,
                usual: vec![0.0; felt.len()],
            },
            feelers: felt.into_iter().map(|f| f.1).collect(),
        })
    }

    /// Its bend.
    pub fn bend(&self) -> &Bend {
        &self.bend
    }

    pub(crate) fn save_state(&self) -> BodySnapshot {
        BodySnapshot {
            state: self.state.clone(),
            pulls: self.bend.pulls.clone(),
            bend: self.bend.bend.clone(),
        }
    }

    pub(crate) fn restore_state(&mut self, s: BodySnapshot) {
        self.state = s.state;
        self.bend.pulls = s.pulls;
        self.bend.bend = s.bend;
    }

    /// Lets a tick pass, and calls `send` with each neuron that feels something now and the mV it gets.
    fn feel(&mut self, mut send: impl FnMut(NeuronRef, f32)) {
        let ms = self.tick.as_millis_f64();
        self.bend.pass(ms);
        // The bend added up from the start to each section's start, so that a stretch's mean is a difference.
        let mut sums = [0.0; SECTIONS + 1];
        for (s, bend) in self.bend.bend.iter().enumerate() {
            sums[s + 1] = sums[s] + bend;
        }
        let up_to = |at: f64| {
            let s = (at as usize).min(SECTIONS - 1);
            sums[s] + (at - s as f64) * self.bend.bend[s]
        };
        let mut feelers = self.feelers.iter().zip(&mut self.state.usual);
        for &(neuron, count) in &self.feeling {
            let mut drive = 0.0;
            for (f, usual) in feelers.by_ref().take(count as usize) {
                let mean = if f.to - f.from > 1e-6 {
                    (up_to(f.to) - up_to(f.from)) / (f.to - f.from)
                } else {
                    // (All of its stretch is beyond an end: the end's bend.)
                    self.bend.bend[(f.from as usize).min(SECTIONS - 1)]
                };
                let felt = mean / self.bend.most_bend;
                if let Some(fade_ms) = f.fade_ms {
                    *usual += (felt - *usual) * (1.0 - (-ms / fade_ms).exp());
                }
                drive += f.strength * (felt - *usual);
            }
            if drive.abs() > WEAKEST {
                send(neuron, (drive * ms) as f32);
            }
        }
    }
}

impl Actor<SimMsg, Event> for Body {
    fn on_start(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>) {
        // (Resuming from a snapshot, the pending tick is restored with it.)
        if self.state.at.is_none() {
            self.state.at = Some(ctx.now());
            ctx.schedule_self(self.tick, SimMsg::Input(InputMsg::Tick));
        }
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, from: ActorId, msg: SimMsg) {
        let now = ctx.now();
        match msg {
            SimMsg::Input(InputMsg::Pull) => {
                let last = self.state.at.unwrap_or(now);
                if let Some(&muscle) = self.muscles.get(&from) {
                    let after = now.saturating_duration_since(last);
                    self.bend.pull(muscle, after.as_millis_f64());
                }
            }
            SimMsg::Input(InputMsg::Tick) => {
                self.state.at = Some(now);
                self.feel(|neuron, mv| ctx.tell(neuron, crate::INPUT_DELAY, NeuronMsg::External { mv }));
                ctx.schedule_self(self.tick, SimMsg::Input(InputMsg::Tick));
            }
            _ => {}
        }
    }
}

/// The line along which a body has its places: the network's shape, or without one, the longest side of the space that the
/// muscles take up.
struct Line {
    points: Vec<[f64; 3]>,
    axis: usize,
    /// Where the first muscle is on it and where the last one, µm.
    ends: (f64, f64),
}

impl Line {
    fn of(description: &NetworkDescription, muscles: &[(u32, f64)]) -> Self {
        let at = |i: u32| description.neurons.get(i as usize).expect("it's there").location_um();
        let points = match &description.shape {
            Some(Shape::Tube(tube)) => tube.line().iter().map(|p| p.0).collect(),
            None => Vec::new(),
        };
        let range = |values: &mut dyn Iterator<Item = f64>| {
            values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            })
        };
        let side = |k: usize| {
            let (low, high) = range(&mut muscles.iter().map(|m| at(m.0)[k]));
            high - low
        };
        let axis = (1..3).fold(0, |best, k| if side(k) > side(best) { k } else { best });
        let mut line = Self {
            points,
            axis,
            ends: (0.0, 0.0),
        };
        line.ends = range(&mut muscles.iter().map(|m| line.along(at(m.0))));
        line
    }

    fn length_um(&self) -> f64 {
        // (With all muscles in one place, any stretch is all of the body.)
        (self.ends.1 - self.ends.0).max(1e-9)
    }

    /// A point's place along the body: 0 at the first muscle, 1 at the last.
    fn place(&self, p: [f64; 3]) -> f64 {
        if self.ends.1 > self.ends.0 {
            ((self.along(p) - self.ends.0) / self.length_um()).clamp(0.0, 1.0)
        } else {
            0.5
        }
    }

    /// How far along the line the nearest point of it is, in µm.
    fn along(&self, p: [f64; 3]) -> f64 {
        if self.points.len() < 2 {
            return p[self.axis];
        }
        let (mut best, mut at, mut before) = (f64::INFINITY, 0.0, 0.0);
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let d: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
            let length2: f64 = d.iter().map(|v| v * v).sum();
            let dot: f64 = (0..3).map(|k| d[k] * (p[k] - a[k])).sum();
            let f = if length2 == 0.0 {
                0.0
            } else {
                (dot / length2).clamp(0.0, 1.0)
            };
            let away: f64 = (0..3).map(|k| (a[k] + f * d[k] - p[k]).powi(2)).sum();
            let length = length2.sqrt();
            if away < best {
                (best, at) = (away, before + f * length);
            }
            before += length;
        }
        at
    }
}
