//! Random input from outside the network that a neuron draws **itself**.
//!
//! A cell of a larger brain gets thousands of small signals a second from places the network leaves out. Sent to it as
//! messages, they are most of the events of a calm network. Here they stay inside the neuron: it draws the times of its
//! own Poisson process from a random stream of its own, and works through its signals whenever something else happens to
//! it. Nothing is averaged. Each signal is a jump of `mv` at its exact time, as a message would be, so the process is
//! the same one; only the random numbers differ.
//!
//! **The neuron can stop on its way at any time, without a trace** ([`Own::walk`]). It goes from point to point: its own
//! signals, the ends of the stretches in which its currents are followed, and the end of its refractory period. Only
//! other events (a signal from another neuron) add a point. So its spikes don't depend on when it is looked at: a queue
//! can wake it when it is due, after it has looked ahead to know when that is, or it can be taken through a stretch of
//! time at once ([`Model::run_background`](crate::Model::run_background)).

use tempo_core::{SimDuration, SimTime};

use crate::currents::Current;
use crate::neuron::NeuronParams;
use crate::units::{decay, duration_ms, since_ms};

/// One stream of random signals.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Stream {
    /// Mean rate in Hz.
    hz: f32,
    /// What each signal adds to the potential, in mV.
    mv: f32,
    /// When the next one comes.
    next: SimTime,
    /// The state of its random numbers (SplitMix64).
    random: u64,
}

impl Stream {
    /// Goes on to the signal after the next.
    #[inline]
    fn advance(&mut self) {
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        // In (0, 1], so the logarithm is finite.
        let u = 1.0 - (z >> 11) as f64 * (1.0 / (1u64 << 53) as f64);
        let wait = (-u.ln() * 1e9 / f64::from(self.hz)) as u64;
        self.next = self.next.saturating_add(SimDuration::from_nanos(wait.max(1)));
    }
}

/// The random signals a neuron draws itself, and how far it has got with them. (Boxed: a neuron without them pays 8
/// bytes.)
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Background(pub(crate) Option<Box<Own>>);

/// See [`Background`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Own {
    /// The first stream: most neurons have one.
    first: Stream,
    more: Vec<Stream>,
    /// How far the neuron has got.
    pub(crate) way: Way,
    /// The neuron looked ahead to this time, and asked to be woken then.
    pub(crate) until: SimTime,
    /// How far that was, in ms.
    pub(crate) reach_ms: f32,
    /// How much more input it can take before that without reaching its threshold, in mV. Below 0: it has to look anew.
    pub(crate) spare_mv: f32,
}

impl Background {
    /// The same, without how far the neuron has looked ahead (which doesn't change its course).
    #[doc(hidden)]
    pub fn without_look(&self) -> Self {
        let mut same = self.clone();
        if let Some(own) = &mut same.0 {
            (own.until, own.reach_ms, own.spare_mv) = (SimTime::ZERO, 0.0, 0.0);
            own.way.u_to = None;
            own.way.free_to = 0.0;
        }
        same
    }

    /// Whether there are no signals.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// The next point on the neuron's way (never, without signals): nothing happens before, except that a current may
    /// carry it over its threshold.
    pub fn next_point(&self) -> SimTime {
        self.0.as_ref().map_or(SimTime::MAX, |own| own.way.to)
    }

    /// What it keeps elsewhere in memory.
    #[doc(hidden)]
    pub fn boxed(&self) -> Option<&impl Sized> {
        self.0.as_deref()
    }

    /// For a neuron that has been taken through its input ([`Model::run_background`](crate::Model::run_background)):
    /// nothing happens to it before this time, unless something comes from elsewhere.
    #[inline]
    pub fn quiet_until(&self) -> Option<SimTime> {
        let way = &self.0.as_ref()?.way;
        // (On its way to the next point, the potential goes over the threshold only if it is over it there, which has
        // been looked at if `u_to` is known.)
        Some(if way.rises && way.refractory_until.is_none() && way.u_to.is_none() {
            SimTime::ZERO
        } else {
            way.to
        })
    }

    /// The potential of the neuron at `at`, if it draws its own input: no earlier than where it has been taken to, and no
    /// later than the next signal.
    pub fn potential(&self, at: SimTime, neuron: &NeuronParams) -> Option<f64> {
        self.0.as_ref().map(|own| own.way.potential_at(at, neuron))
    }

    /// Adds signals of `mv` at `hz` on average, from `now` on, with the random numbers `seed`.
    pub fn start(&mut self, hz: f32, mv: f32, now: SimTime, seed: u64) {
        let mut stream = Stream {
            hz,
            mv,
            next: now,
            random: seed,
        };
        stream.advance();
        match &mut self.0 {
            Some(own) => own.more.push(stream),
            None => {
                self.0 = Some(Box::new(Own {
                    first: stream,
                    more: Vec::new(),
                    way: Way::default(),
                    until: SimTime::ZERO,
                    reach_ms: 0.0,
                    spare_mv: -1.0,
                }));
            }
        }
    }

    /// The rate in Hz and size in mV of each of its streams of signals.
    pub(crate) fn streams(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        let own = self.0.iter();
        own.flat_map(|own| std::iter::once(&own.first).chain(&own.more).map(|s| (s.hz, s.mv)))
    }

    /// Ends the signals started with this rate and size (of several alike, the first).
    pub fn end(&mut self, hz: f32, mv: f32) {
        let Some(own) = &mut self.0 else { return };
        let same = |s: &Stream| s.hz == hz && s.mv == mv;
        if !same(&own.first) {
            if let Some(i) = own.more.iter().position(same) {
                own.more.remove(i);
            }
        } else if own.more.is_empty() {
            self.0 = None;
        } else {
            own.first = own.more.remove(0);
        }
    }
}

/// Where a walk stopped.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum Stop {
    /// Before the limit: everything until then is done.
    Limit,
    /// At its threshold, from the potential `before` a signal to `after` it (the same, if a current brought it there).
    Threshold { before: f64, after: f64 },
    /// At the end of a stretch, long after the neuron's slow changes were last brought up to date.
    Slow,
}

/// The potential at which a neuron fires.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Threshold {
    /// Without what follows.
    pub(crate) fixed_mv: f64,
    /// Its own adaptation, as of `since`, and its time constant.
    pub(crate) adapted_mv: f64,
    pub(crate) adaptation_ms: f64,
    /// When the neuron's slow changes were last brought up to date.
    pub(crate) since: SimTime,
    /// Higher just after a spike by this, in mV·ms, over the time since `free`.
    pub(crate) refractoriness: f64,
    pub(crate) free: SimTime,
}

impl Threshold {
    #[inline]
    pub(crate) fn at(&self, t: SimTime) -> f64 {
        if self.adapted_mv == 0.0 && self.refractoriness == 0.0 {
            self.fixed_mv
        } else {
            self.moving(t)
        }
    }

    /// It won't be lower than this, without a spike.
    #[inline(always)]
    fn lowest(&self) -> f64 {
        self.fixed_mv + self.adapted_mv.min(0.0)
    }

    fn moving(&self, t: SimTime) -> f64 {
        let refractoriness = if self.refractoriness == 0.0 {
            0.0
        } else {
            self.refractoriness / since_ms(t, self.free).max(1e-9)
        };
        self.fixed_mv + self.adapted_mv * decay(since_ms(t, self.since), self.adaptation_ms) + refractoriness
    }
}

impl Own {
    /// When the next signal comes.
    #[inline]
    fn next(&self) -> SimTime {
        if self.more.is_empty() {
            self.first.next
        } else {
            self.more.iter().map(|s| s.next).fold(self.first.next, SimTime::min)
        }
    }

    /// Takes the next signal: its size in mV.
    #[inline]
    fn take(&mut self) -> f64 {
        let next = self.next();
        let stream = if self.first.next == next {
            &mut self.first
        } else {
            self.more
                .iter_mut()
                .find(|s| s.next == next)
                .expect("the next signal is some stream's")
        };
        stream.advance();
        f64::from(stream.mv)
    }

    /// The neuron is at potential `u` now, with new currents or without a past: it goes on from here. After a spike it
    /// is held at its reset potential until `refractory_until`.
    pub(crate) fn begin(
        &mut self,
        p: &NeuronParams,
        currents: &[Current],
        now: SimTime,
        u: f64,
        refractory_until: Option<SimTime>,
    ) {
        self.way.at = now;
        self.way.refractory_until = refractory_until;
        self.way.start_stretch(p, currents, u);
        self.way.look_to(self.next());
    }

    /// Something happens at `now`, up to where the neuron has been taken: returns its potential. (While it is refractory,
    /// that isn't kept at the reset potential here.)
    pub(crate) fn come_to(&mut self, now: SimTime) -> f64 {
        self.way.go(now);
        self.way.potential()
    }

    /// The potential jumps by `mv`, where the neuron is.
    pub(crate) fn jump(&mut self, mv: f64) {
        self.way.free += mv;
        self.way.look_to(self.next());
    }

    /// Notes input for a neuron that looked ahead: by how much it can raise the potential until then. `jump` in mV, and
    /// `charge` for a current with time constant `tau_ms`.
    pub(crate) fn note_input(
        &mut self,
        currents: &[Current],
        decay_ms: f64,
        now: SimTime,
        jump: f64,
        charge: f64,
        tau_ms: f64,
    ) {
        // (A time constant of 0 or less means no leak.)
        let tau_m = if decay_ms > 0.0 { decay_ms } else { f64::INFINITY };
        let left = since_ms(self.until, now).min(tau_m);
        // A higher potential also opens gates, which raises it further. While that is less than what leaks out, the
        // difference shrinks.
        let opening: f64 = currents
            .iter()
            .filter(|c| c.level > 0.0)
            .filter_map(|c| c.gate.map(|g| c.level / (4.0 * g.slope_mv)))
            .sum();
        let raised = if opening == 0.0 || opening * tau_m < 1.0 {
            jump.max(0.0) + charge.max(0.0) / tau_ms * left
        } else {
            f64::INFINITY
        };
        self.spare_mv -= raised as f32;
    }

    /// Goes on through all points before `limit`, or until the neuron reaches its threshold (then it is there). Keeps
    /// how near the threshold came in `spare`.
    #[inline(always)]
    pub(crate) fn walk<const NOTE_SPARE: bool>(
        &mut self,
        p: &NeuronParams,
        currents: &mut [Current],
        threshold: &Threshold,
        limit: SimTime,
        spare: &mut f64,
    ) -> Stop {
        // (Most often there is nothing to do.)
        if !NOTE_SPARE && self.is_quiet(threshold, limit) {
            return Stop::Limit;
        }
        self.go_on::<NOTE_SPARE>(p, currents, threshold, limit, spare)
    }

    /// Whether nothing happens before `limit`: there is no point, and the potential doesn't get to the threshold. Without a
    /// current that raises it, it only does so with a signal, unless the threshold falls to where the potential is.
    #[inline(always)]
    fn is_quiet(&self, threshold: &Threshold, limit: SimTime) -> bool {
        self.way.to >= limit && !self.way.rises && self.way.highest() < threshold.lowest()
    }

    fn go_on<const NOTE_SPARE: bool>(
        &mut self,
        p: &NeuronParams,
        currents: &mut [Current],
        threshold: &Threshold,
        limit: SimTime,
        spare: &mut f64,
    ) -> Stop {
        loop {
            if !NOTE_SPARE && self.is_quiet(threshold, limit) {
                return Stop::Limit;
            }
            let to = self.way.to;
            if self.way.refractory_until.is_none() {
                let needed = threshold.at(to);
                let u = self.way.u_to();
                if NOTE_SPARE {
                    *spare = spare.min(needed - u);
                }
                if u >= needed {
                    // The currents carry it over on the way there, or the threshold falls to it.
                    let at = self.way.first_over(threshold);
                    if at >= limit {
                        (self.way.rises, self.way.u_to) = (true, None); // (see `Background::quiet_until`)
                        return Stop::Limit;
                    }
                    self.way.go(at);
                    let u = self.way.potential();
                    return Stop::Threshold { before: u, after: u };
                }
                if to >= limit {
                    return Stop::Limit;
                }
                self.way.at = to;
                self.way.free = self.way.free_to;
                if to == self.next() {
                    let after = (u + self.take()).max(p.min_potential_mv);
                    if after >= needed {
                        return Stop::Threshold { before: u, after };
                    }
                    if NOTE_SPARE {
                        *spare = spare.min(needed - after);
                    }
                    self.way.free += after - u;
                    self.way.look_to(self.next());
                    continue;
                }
                self.way.settle(currents);
                self.way.start_stretch(p, currents, u.max(p.min_potential_mv));
            } else {
                // Refractory: signals are lost, and each puts it back to its reset potential.
                if to >= limit {
                    return Stop::Limit;
                }
                self.way.go(to);
                if to == self.next() {
                    self.take();
                    self.way.reset(p);
                    self.way.look_to(self.next());
                    continue;
                }
                if self.way.refractory_until == Some(to) {
                    self.way.refractory_until = None;
                    self.way.reset(p);
                    self.way.look_to(self.next());
                    continue;
                }
                self.way.settle(currents);
                let u = self.way.potential();
                self.way.start_stretch(p, currents, u);
            }
            self.way.look_to(self.next());
            if since_ms(to, threshold.since) >= SLOW_MS {
                return Stop::Slow;
            }
        }
    }
}

/// `e^(−x)`: a short series for the small steps between signals (to 1e-12), otherwise [`f64::exp`].
#[inline]
fn decayed(x: f64) -> f64 {
    if x.abs() < 0.03 {
        // (Grouped so that the processor can work on several terms at once.)
        let xx = x * x;
        (1.0 - x) + xx * (1.0 / 2.0 - x * (1.0 / 6.0)) + (xx * xx) * (1.0 / 24.0 - x * (1.0 / 120.0))
    } else {
        (-x).exp()
    }
}

/// Milliseconds from `then` to `now`.
#[inline]
fn ms_between(then: SimTime, now: SimTime) -> f64 {
    now.saturating_duration_since(then).as_nanos() as i64 as f64 * 1e-6
}

/// More different currents than this on one neuron, and it can't look ahead.
pub const MAX_CURRENTS: usize = 8;

/// The currents are followed in stretches, of a quarter of the shortest time constant at most.
const STRETCH: f64 = 0.25;

/// No stretch is longer than this, in ms: a gate opens in a straight line for each, so the potential shouldn't get far.
const LONGEST_MS: f64 = 2.0;

/// The neuron's slow changes (of its excitability) are brought up to date at least this often, in ms.
const SLOW_MS: f64 = 25.0;

/// How far an integrator has got: its potential, and what its currents do to it.
///
/// Its potential is the leak and what the currents add to it since the stretch began (`held`, the same whatever
/// signals come), and a rest that only fades and jumps with the signals (`free`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Way {
    /// The last point it passed.
    at: SimTime,
    free: f64,
    /// How fast the rest fades, per ms: `1/τm`, less what open gates add with every mV (below 0 while they add more than
    /// leaks out).
    rate: f64,
    /// As a polynomial in the time since the stretch began (right to 1e-5 of the currents' share).
    held: [f64; 5],
    /// The stretch's start (when the currents had their present levels) and end.
    start: SimTime,
    end: SimTime,
    /// After a spike: when the absolute refractory period ends.
    pub(crate) refractory_until: Option<SimTime>,
    /// Whether it may get over the threshold on the way to the next point: with a current that raises the potential, or
    /// because the threshold falls to it.
    rises: bool,
    /// The next point, and `free` and the potential there, once worked out.
    to: SimTime,
    free_to: f64,
    u_to: Option<f64>,
}

impl Way {
    #[inline]
    fn held_at(&self, at: SimTime) -> f64 {
        let (h, t) = (&self.held, ms_between(self.start, at));
        let tt = t * t;
        (h[0] + h[1] * t) + tt * (h[2] + h[3] * t) + (tt * tt) * h[4]
    }

    /// Whether something may happen at the very time up to which it has been [walked](Own::walk), without that.
    #[inline(always)]
    pub(crate) fn stops_at(&self, limit: SimTime) -> bool {
        self.to <= limit || self.rises && self.refractory_until.is_none() && self.u_to.is_none()
    }

    /// The potential won't be higher than this without a signal, unless it [rises](Self::rises).
    #[inline(always)]
    fn highest(&self) -> f64 {
        self.held[0] + self.free.max(0.0)
    }

    /// The potential where it is.
    #[inline]
    pub(crate) fn potential(&self) -> f64 {
        self.free + self.held_at(self.at)
    }

    #[inline]
    fn free_at(&self, at: SimTime) -> f64 {
        self.free * decayed(ms_between(self.at, at) * self.rate)
    }

    /// Where it is.
    #[inline]
    pub(crate) fn at(&self) -> SimTime {
        self.at
    }

    /// The potential at `at`, if nothing happens before.
    #[inline]
    pub(crate) fn potential_at(&self, at: SimTime, p: &NeuronParams) -> f64 {
        if self.refractory_until.is_some() {
            p.reset()
        } else {
            self.free_at(at) + self.held_at(at)
        }
    }

    /// Puts it at its reset potential.
    fn reset(&mut self, p: &NeuronParams) {
        self.free = p.reset() - self.held_at(self.at);
    }

    /// Goes to `at`, without a signal.
    #[inline]
    fn go(&mut self, at: SimTime) {
        self.free = self.free_at(at);
        self.at = at;
    }

    /// Finds the next point, given when the next signal comes.
    #[inline]
    fn look_to(&mut self, signal: SimTime) {
        self.to = signal.min(self.end);
        if let Some(until) = self.refractory_until {
            self.to = self.to.min(until);
        }
        self.u_to = None;
    }

    /// The potential at the next point.
    #[inline]
    fn u_to(&mut self) -> f64 {
        if let Some(u) = self.u_to {
            return u;
        }
        self.free_to = self.free_at(self.to);
        let u = self.free_to + self.held_at(self.to);
        self.u_to = Some(u);
        u
    }

    /// The first time on the way to the next point at which the potential is over the threshold, as it is there.
    #[cold]
    fn first_over(&self, threshold: &Threshold) -> SimTime {
        let (mut below, mut over) = (self.at.as_nanos(), self.to.as_nanos());
        while over - below > 1 {
            let mid = below + (over - below) / 2;
            let at = SimTime::from_nanos(mid);
            if self.free_at(at) + self.held_at(at) >= threshold.at(at) {
                over = mid;
            } else {
                below = mid;
            }
        }
        SimTime::from_nanos(over)
    }

    /// Brings the currents up to where it is. (A new stretch has to start then.)
    #[inline]
    pub(crate) fn settle(&self, currents: &mut [Current]) {
        let ms = ms_between(self.start, self.at);
        for c in currents {
            c.level *= (-ms / c.tau_ms).exp();
        }
    }

    /// Starts a stretch where it is, at potential `u`, with settled currents.
    #[inline]
    fn start_stretch(&mut self, p: &NeuronParams, currents: &[Current], u: f64) {
        self.start = self.at;
        self.held = [p.leak(), 0.0, 0.0, 0.0, 0.0];
        self.free = u - p.leak();
        // (0 or less: no leak.)
        let per_tau = if p.decay_ms > 0.0 { 1.0 / p.decay_ms } else { 0.0 };
        self.rate = per_tau;
        // (See `highest`: that doesn't go for gated ones, by the way they are followed here.)
        self.rises = currents.iter().any(|c| c.level > 0.0 || c.gate.is_some());
        if currents.is_empty() {
            self.end = self.at.saturating_add(duration_ms(SLOW_MS));
            return;
        }
        let length = currents
            .iter()
            .fold(LONGEST_MS, |s, c| s.min(c.tau_ms * STRETCH))
            .max(1e-3);
        self.end = self.at.saturating_add(SimDuration::from_nanos((length * 1e6) as u64));
        // What flows in, as a polynomial. Within the stretch each gate opens in a straight line: by `open` now, and a
        // little more for every mV above `u`. What the latter adds (`more`, per ms, halfway through the stretch) acts
        // like a smaller leak toward `u`.
        let (mut flow, mut more) = ([0.0; 4], 0.0);
        for c in currents {
            let mut term = c.level;
            if let Some(g) = c.gate {
                let open = g.open(u);
                term *= open;
                more += term * (1.0 - open) / g.slope_mv * (1.0 - 0.5 * length / c.tau_ms);
            }
            let per_s = -1.0 / c.tau_ms;
            for (f, n) in flow.iter_mut().zip([1.0, 1.0 / 2.0, 1.0 / 3.0, 1.0 / 4.0]) {
                *f += term;
                term *= per_s * n;
            }
        }
        flow[0] -= more * self.free;
        self.rate = per_tau - more;
        // What it adds up to while it leaks out at `rate`: `held′ = flow − rate·held`, term by term.
        let mut term = 0.0;
        for ((h, f), n) in self.held[1..]
            .iter_mut()
            .zip(flow)
            .zip([1.0, 1.0 / 2.0, 1.0 / 3.0, 1.0 / 4.0])
        {
            term = (f - self.rate * term) * n;
            *h = term;
        }
    }
}

#[cfg(test)]
mod tests {
    use rand_core::SeedableRng;
    use rand_xoshiro::Xoshiro256PlusPlus;

    use super::*;
    use crate::currents::{Adaptation, SynapticCurrent, VoltageGate};
    use crate::{Input, Model, NeuronState, Sign, Synapse, SynapseParams, Synapses, Wakeup};

    fn cell(adaptation: Option<Adaptation>) -> NeuronParams {
        NeuronParams {
            leak_mv: Some(-70.0),
            reset_mv: Some(-60.0),
            min_potential_mv: -90.0,
            decay_ms: 20.0,
            refractory_ms: 2.0,
            base_refractoriness: 0.0,
            rise_ms: 0.0,
            adaptation,
            ..NeuronParams::monostable_integrator(-50.0)
        }
    }

    fn slow(tau_ms: f64, gate: Option<VoltageGate>, ratio: Option<f64>) -> SynapseParams {
        SynapseParams {
            current: Some(SynapticCurrent { tau_ms, gate, ratio }),
            ..SynapseParams::fixed()
        }
    }

    /// `n` random times, 2 ms apart on average.
    fn arrivals(n: usize) -> Vec<SimTime> {
        let mut stream = Stream {
            hz: 500.0,
            mv: 0.0,
            next: SimTime::ZERO,
            random: 9,
        };
        (0..n)
            .map(|_| {
                stream.advance();
                stream.next
            })
            .collect()
    }

    const STREAMS: [(f32, f32, u64); 2] = [(2_300.0, 0.34, 5), (700.0, 0.3, 6)];

    /// How a neuron gets [`STREAMS`].
    #[derive(PartialEq)]
    enum Given {
        /// Drawn by the neuron.
        Own,
        /// The same signals, sent to it one by one.
        Sent,
        /// Sent, and the neuron woken every 10 µs too, so that hardly anything is held for long.
        SentFinely,
    }

    /// The spikes of a neuron that gets [`STREAMS`] and signals of `mv` through its synapses in turn at `arrivals`, and
    /// how many events that took. (The second synapse inhibits, if inhibition has a reversal potential.)
    fn spikes(
        p: &NeuronParams,
        table: &[SynapseParams],
        arrivals: &[SimTime],
        mv: f64,
        given: Given,
    ) -> (Vec<SimTime>, usize) {
        let model = Model::new(p, table);
        let mut st = NeuronState::at_rest(p);
        let synapses = (0..table.len()).map(|i| {
            let inhibits = i == 1 && p.inhibitory_reversal_mv.is_some();
            let sign = if inhibits { Sign::Inhibitory } else { Sign::Excitatory };
            Synapse::new(1.0, 1.0, sign, i as u16)
        });
        let mut syns = Synapses::new(table, false, synapses);
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
        let mut outside = Background::default();
        for (hz, mv, seed) in STREAMS {
            outside.start(hz, mv, SimTime::ZERO, seed);
        }
        let mut one_by_one = outside.0.clone().expect("it has streams");
        let own = given == Given::Own;
        let (mut wake, mut last) = (None, SimTime::ZERO);
        let (mut fired, mut events, mut next) = (Vec::new(), 0, 0);
        if own {
            let start = |b: &mut Background| *b = outside.clone();
            let o = model.on_background(&mut st, &mut syns, SimTime::ZERO, start, &mut rng, &mut Vec::new());
            if let Wakeup::In(d) = o.wakeup {
                wake = Some(SimTime::ZERO.saturating_add(d));
            }
        }
        while next < arrivals.len() {
            let sent = if own { SimTime::MAX } else { one_by_one.next() };
            if given == Given::SentFinely {
                wake = Some(wake.unwrap_or(SimTime::MAX).min(last.saturating_add(duration_ms(0.01))));
            }
            let now = arrivals[next].min(sent).min(wake.unwrap_or(SimTime::MAX));
            let o = if wake == Some(now) {
                wake = None;
                model.on_wakeup(&mut st, &mut syns, now, &mut rng, &mut Vec::new())
            } else {
                let input = if now == sent {
                    Input::External { mv: one_by_one.take() }
                } else {
                    next += 1;
                    let synapse = (next % syns.len()) as u32;
                    Input::Synaptic { synapse, mv }
                };
                model.on_input(&mut st, &mut syns, now, input, &mut rng, &mut Vec::new())
            };
            match o.wakeup {
                Wakeup::In(d) => wake = Some(now.saturating_add(d)),
                Wakeup::Cancel => wake = None,
                Wakeup::Keep => {}
            }
            if o.spike.is_some() {
                fired.push(now);
            }
            events += 1;
            last = now;
        }
        (fired, events)
    }

    /// How many of `a` are in `b` too, to a microsecond.
    fn in_both(a: &[SimTime], b: &[SimTime]) -> usize {
        let near = |t: &&SimTime| {
            let i = b.partition_point(|u| u.saturating_add(SimDuration::MICROSECOND) < **t);
            b.get(i).is_some_and(|u| u.as_nanos() <= t.as_nanos() + 1_000)
        };
        a.iter().filter(near).count()
    }

    #[test]
    fn a_neuron_spikes_the_same_with_signals_it_draws_and_signals_it_is_sent() {
        let adaptation = Some(Adaptation {
            amount_mv: 40.0,
            tau_ms: 290.0,
        });
        let arrivals = arrivals(2_500);
        let no_leak = NeuronParams {
            decay_ms: 0.0,
            ..cell(None)
        };
        let reversals = NeuronParams {
            excitatory_reversal_mv: Some(0.0),
            inhibitory_reversal_mv: Some(-80.0),
            ..cell(None)
        };
        for (name, p, table) in [
            ("jumps", cell(None), vec![SynapseParams::fixed()]),
            ("adaptation", cell(adaptation), vec![SynapseParams::fixed()]),
            (
                "currents",
                cell(None),
                vec![slow(6.0, None, None), slow(10.0, None, None)],
            ),
            (
                "one that fades like the potential",
                cell(None),
                vec![slow(20.0, None, None)],
            ),
            ("jumps and currents", cell(None), vec![slow(100.0, None, Some(1.0))]),
            ("no leak", no_leak, vec![SynapseParams::fixed()]),
            // An inhibitory signal acts by the potential it meets: the reset potential while the neuron is refractory.
            (
                "inhibition",
                reversals,
                vec![slow(7.0, None, Some(6.0)), slow(6.0, None, None)],
            ),
        ] {
            let (sent, one_by_one) = spikes(&p, &table, &arrivals, 1.0, Given::Sent);
            let (own, events) = spikes(&p, &table, &arrivals, 1.0, Given::Own);
            assert!(sent.len() > 50, "{name}: only {} spikes", sent.len());
            assert_eq!((own.len(), in_both(&sent, &own)), (sent.len(), sent.len()), "{name}");
            assert!(
                3 * events < one_by_one,
                "{name}: {events} events instead of {one_by_one}"
            );
        }
    }

    /// Just after the refractory period the threshold is high, and falls. A strong signal then leaves the potential where the
    /// threshold comes down to it a little later: that is when the neuron fires, however far it is taken at a time.
    #[test]
    fn a_threshold_that_falls_to_the_potential_is_noticed_in_time() {
        let p = NeuronParams {
            base_refractoriness: 2.0,
            ..cell(None)
        };
        let table = [SynapseParams::fixed()];
        let arrivals = arrivals(3_000);
        let input = Input::Synaptic { synapse: 0, mv: 14.0 };
        // Takes it so far at a time, or else wakes it when it asks for that: its spikes.
        let spikes = |step_ms: Option<f64>| {
            let model = Model {
                wakes: step_ms.is_none(),
                ..Model::new(&p, &table)
            };
            let mut st = NeuronState::at_rest(&p);
            let mut syns = Synapses::new(&table, false, [Synapse::new(1.0, 1.0, Sign::Excitatory, 0)]);
            let (mut rng, mut changes) = (Xoshiro256PlusPlus::seed_from_u64(1), Vec::new());
            let start = |b: &mut Background| b.start(60.0, 0.5, SimTime::ZERO, 7);
            let mut last = model.on_background(&mut st, &mut syns, SimTime::ZERO, start, &mut rng, &mut changes);
            let (mut fired, mut done, mut wake) = (Vec::new(), SimTime::ZERO, SimTime::MAX);
            for &now in &arrivals {
                while done < now {
                    match last.wakeup {
                        Wakeup::In(d) => wake = done.saturating_add(d),
                        Wakeup::Cancel => wake = SimTime::MAX,
                        Wakeup::Keep => {}
                    }
                    let Some(step_ms) = step_ms else {
                        if wake >= now {
                            break;
                        }
                        done = wake;
                        last = model.on_wakeup(&mut st, &mut syns, done, &mut rng, &mut changes);
                        fired.extend(last.spike.map(|_| done));
                        continue;
                    };
                    let limit = now.min(done.saturating_add(duration_ms(step_ms)));
                    while let Some((at, _)) = model.run_background(&mut st, &mut syns, limit, &mut rng, &mut changes) {
                        assert!((done..limit).contains(&at), "found at {done}, not at {at}");
                        fired.push(at);
                    }
                    done = limit;
                }
                done = now;
                last = model.on_input(&mut st, &mut syns, now, input, &mut rng, &mut changes);
                fired.extend(last.spike.map(|_| now));
            }
            fired
        };
        let far = spikes(Some(1e6));
        let between = far.iter().filter(|t| arrivals.binary_search(t).is_err()).count();
        assert!(between > 30 && between < far.len(), "{between} of {}", far.len());
        for step_ms in [Some(5.0), Some(0.5), Some(0.03), None] {
            let same = spikes(step_ms);
            assert_eq!(same.len(), far.len(), "{step_ms:?}");
            assert_eq!(in_both(&same, &far), far.len(), "{step_ms:?}");
        }
    }

    #[test]
    fn a_strong_current_carries_it_over_the_threshold_between_two_signals() {
        // (Not for longer: a neuron that is sent nothing at all during a refractory period isn't held at its reset
        // potential, as one that draws its signals is. That happens after 3.1 s.)
        let (p, table, arrivals) = (cell(None), [slow(100.0, None, None)], arrivals(1_500));
        let (sent, _) = spikes(&p, &table, &arrivals, 8.0, Given::Sent);
        let (own, _) = spikes(&p, &table, &arrivals, 8.0, Given::Own);
        assert!(sent.len() > 600, "only {} spikes", sent.len());
        assert_eq!((own.len(), in_both(&sent, &own)), (sent.len(), sent.len()));
    }

    #[test]
    fn gated_currents_open_as_if_followed_finely() {
        // (Sent signals hold each gate from one to the next, which makes the neuron fire a little more. So this is
        // compared with a neuron followed in fine steps.) The stronger the gated current, the more it feeds itself.
        for (ratio, mv, same) in [(1.5, 1.0, 0.98), (13.0, 0.6, 0.9)] {
            let table = [slow(100.0, Some(VoltageGate::magnesium_block(1.0)), Some(ratio))];
            let adaptation = Adaptation {
                amount_mv: 40.0,
                tau_ms: 290.0,
            };
            let (p, arrivals) = (cell((ratio > 2.0).then_some(adaptation)), arrivals(4_000));
            let (fine, _) = spikes(&p, &table, &arrivals, mv, Given::SentFinely);
            let (own, _) = spikes(&p, &table, &arrivals, mv, Given::Own);
            let label = format!(
                "{} spikes, {}, {} the same",
                fine.len(),
                own.len(),
                in_both(&fine, &own)
            );
            assert!(
                fine.len() > 100 && fine.len().abs_diff(own.len()) <= 1,
                "{ratio}: {label}"
            );
            assert!(
                in_both(&fine, &own) as f64 > same * fine.len() as f64,
                "{ratio}: {label}"
            );
        }
    }

    #[test]
    fn a_gate_opens_at_once_when_the_potential_jumps() {
        let gate = VoltageGate::magnesium_block(1.0);
        let p = cell(None);
        let table = [slow(100.0, Some(gate), Some(20.0)), SynapseParams::fixed()];
        let model = Model::new(&p, &table);
        let synapses = [0, 1].map(|i| Synapse::new(1.0, 1.0, Sign::Excitatory, i));
        let mut syns = Synapses::new(&table, false, synapses);
        let mut st = NeuronState::at_rest(&p);
        let (mut rng, mut changes) = (Xoshiro256PlusPlus::seed_from_u64(1), Vec::new());
        // (Signals too rare and small to matter.)
        let start = |b: &mut Background| b.start(1.0, 1e-6, SimTime::ZERO, 1);
        model.on_background(&mut st, &mut syns, SimTime::ZERO, start, &mut rng, &mut changes);
        // 3 mV with a current through the first synapse, then 14 mV without one through the second.
        for (synapse, mv) in [(0, 3.0), (1, 14.0)] {
            let input = Input::Synaptic { synapse, mv };
            model.on_input(&mut st, &mut syns, SimTime::ZERO, input, &mut rng, &mut changes);
        }
        let at = SimTime::ZERO + SimDuration::from_micros(1_500);
        let potential = model
            .on_wakeup(&mut st, &mut syns, at, &mut rng, &mut changes)
            .membrane_mv;

        let (mut u, mut level) = (-70.0 + 3.0 + 14.0, 20.0 * 3.0 / 100.0);
        for _ in 0..15_000 {
            u += 1e-4 * (level * gate.open(u) - (u + 70.0) / 20.0);
            level -= 1e-4 * level / 100.0;
        }
        assert!((potential - u).abs() < 1e-3, "{potential} mV instead of {u}");
    }

    #[test]
    fn signals_come_at_their_rate_until_they_end() {
        let mut b = Background::default();
        assert!(b.is_empty());
        let from = SimTime::from_nanos(5_000_000_000);
        for (hz, mv, seed) in STREAMS {
            b.start(hz, mv, from, seed);
        }
        let end = from.saturating_add(duration_ms(20_000.0));
        let (mut counts, mut last) = ([0_u32; 2], from);
        let own = b.0.as_mut().expect("it has streams");
        while own.next() < end {
            assert!(own.next() >= last);
            last = own.next();
            let mv = own.take();
            counts[usize::from(mv < 0.32)] += 1;
        }
        // (Poisson: ±√n, so these are over 4 standard deviations.)
        assert!(counts[0].abs_diff(46_000) < 900, "{counts:?}");
        assert!(counts[1].abs_diff(14_000) < 500, "{counts:?}");

        b.end(STREAMS[0].0, STREAMS[0].1);
        assert_eq!(b.0.as_mut().expect("one is left").take(), f64::from(STREAMS[1].1));
        b.end(1.0, 1.0); // no such signals
        assert!(!b.is_empty());
        b.end(STREAMS[1].0, STREAMS[1].1);
        assert!(b.is_empty());
    }

    #[test]
    fn neurons_that_need_every_signal_as_an_event_dont_draw_their_own() {
        let p = cell(None);
        assert!(Model::draws_background(&p, &[]));
        assert!(!Model::draws_background(
            &NeuronParams {
                noise_mv: 0.5,
                ..p.clone()
            },
            &[]
        ));
        let bistable = NeuronParams {
            kind: crate::NeuronKind::BistableIntegrator {
                tonic_rate_hz: 50.0,
                resting_threshold_mv: -55.0,
            },
            ..p
        };
        assert!(!Model::draws_background(&bistable, &[]));
    }
}
