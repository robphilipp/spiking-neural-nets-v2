//! Random input from outside the network that a neuron draws **itself**.
//!
//! A cell of a larger brain gets thousands of small signals a second from places the network leaves out. Sent to it as
//! messages, they are most of the events of a calm network. Here they stay inside the neuron: it draws the times of its
//! own Poisson process from a random stream of its own, and works through the signals before `now` whenever something
//! else happens to it. Nothing is averaged. Each signal is a jump of `mv` at its exact time, as a message would be, so
//! the process is the same one; only the random numbers differ.
//!
//! Between other events the neuron has to know when its own signals will carry it over the threshold. As their times are
//! fixed by its stream, it can look ahead ([`Model::look_ahead`](crate::Model)): it follows the potential until a signal
//! (or a slow current) reaches the threshold, and asks to be woken then; or, if nothing does for a while, to look again
//! later. An event before that makes it look ahead anew.

use tempo_core::{SimDuration, SimTime};

use crate::currents::Current;
use crate::neuron::NeuronParams;
use crate::units::duration_ms;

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
    /// No signals.
    const NONE: Self = Self {
        hz: 0.0,
        mv: 0.0,
        next: SimTime::MAX,
        random: 0,
    };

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

/// The random signals a neuron draws itself, and how far it has looked ahead.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Background {
    /// The first stream here, next to the neuron's other state: most neurons have one, and use it at every event.
    first: Stream,
    /// (Boxed so that a neuron with one stream, or none, pays 8 bytes for it.)
    #[allow(clippy::box_collection)]
    more: Option<Box<Vec<Stream>>>,
    /// The neuron looked ahead to this time, and asked to be woken then.
    pub(crate) until: SimTime,
    /// How far that was, in ms.
    pub(crate) reach_ms: f32,
    /// How much more input it can take before that without reaching its threshold, in mV. Below 0: it has to look anew.
    pub(crate) spare_mv: f32,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            first: Stream::NONE,
            more: None,
            until: SimTime::ZERO,
            reach_ms: 0.0,
            spare_mv: -1.0,
        }
    }
}

impl Background {
    /// Whether there are no signals.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.first.hz == 0.0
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
        if self.is_empty() {
            self.first = stream;
        } else {
            self.more.get_or_insert_default().push(stream);
        }
        self.spare_mv = -1.0;
    }

    /// Ends the signals started with this rate and size (of several alike, the first).
    pub fn end(&mut self, hz: f32, mv: f32) {
        let same = |s: &Stream| s.hz == hz && s.mv == mv;
        let mut more = self.more.take().map(|m| *m).unwrap_or_default();
        if same(&self.first) {
            self.first = if more.is_empty() { Stream::NONE } else { more.remove(0) };
        } else if let Some(i) = more.iter().position(same) {
            more.remove(i);
        }
        self.more = (!more.is_empty()).then(|| Box::new(more));
        self.spare_mv = -1.0;
    }

    /// What the signals bring on average, in mV/ms.
    pub(crate) fn drive(&self) -> f64 {
        let of = |s: &Stream| f64::from(s.hz) * f64::from(s.mv) * 1e-3;
        of(&self.first) + self.more.iter().flat_map(|m| m.iter()).map(of).sum::<f64>()
    }

    /// When the next signal comes (never, without any).
    #[inline]
    pub(crate) fn next(&self) -> SimTime {
        match &self.more {
            None => self.first.next,
            Some(more) => more.iter().map(|s| s.next).fold(self.first.next, SimTime::min),
        }
    }

    /// Takes the next signal: its size in mV.
    #[inline]
    pub(crate) fn take(&mut self) -> f64 {
        let next = self.next();
        let stream = match &mut self.more {
            Some(more) if self.first.next > next => more.iter_mut().find(|s| s.next == next).unwrap_or(&mut self.first),
            _ => &mut self.first,
        };
        stream.advance();
        f64::from(stream.mv)
    }
}

/// `e^(−x)` for `x ≥ 0`: a short series for the small steps between signals (to 1e-12), otherwise [`f64::exp`].
#[inline]
fn decayed(x: f64) -> f64 {
    if x < 0.03 {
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

/// The currents' gates are held for each stretch, so none is longer than this (in ms).
const GATE_HOLD_MS: f64 = 2.0;

/// An integrator followed from signal to signal: its potential and its currents.
///
/// With its gates held, a current that decays with `τs` holds the potential at `b·e^(−t/τs)` above where it would be
/// without, for `b = I·g/(1/τm − 1/τs)`. So the potential is the leak, plus those of all currents together (`held`), plus
/// a rest that only decays with the membrane and jumps with the signals (`free`): that is all there is to follow.
pub(crate) struct Walk<'a> {
    p: &'a NeuronParams,
    per_tau: f64,
    at: SimTime,
    free: f64,
    /// The leak and what the currents hold, over this stretch: the coefficients of a polynomial in the time since its
    /// start (5 terms of their series: right to 1e-5 of the currents' share).
    held: [f64; 5],
    currents: &'a mut [Current],
    /// How long a stretch is, and how far into this one the walk is, in ms.
    stretch: f64,
    into: f64,
    /// When the absolute refractory period ends (at the start of the run, if there was no spike).
    refractory_until: SimTime,
    /// What the signals bring on average, in mV/ms.
    drive: f64,
}

impl<'a> Walk<'a> {
    pub(crate) fn new(
        p: &'a NeuronParams,
        u: f64,
        at: SimTime,
        currents: &'a mut [Current],
        last_fire: Option<SimTime>,
        drive: f64,
    ) -> Self {
        debug_assert!(currents.len() <= MAX_CURRENTS);
        let mut walk = Self {
            p,
            per_tau: 1.0 / p.decay_ms,
            at,
            free: 0.0,
            held: [p.leak(), 0.0, 0.0, 0.0, 0.0],
            stretch: currents
                .iter()
                .fold(GATE_HOLD_MS, |s, c| s.min(c.tau_ms * STRETCH))
                .max(1e-3),
            currents,
            into: 0.0,
            refractory_until: last_fire.map_or(SimTime::ZERO, |t| t.saturating_add(duration_ms(p.refractory_ms))),
            drive,
        };
        walk.start_stretch(u);
        walk
    }

    /// The potential now.
    #[inline]
    pub(crate) fn potential(&self) -> f64 {
        self.free + self.held()
    }

    #[inline]
    fn held(&self) -> f64 {
        let (h, t) = (&self.held, self.into);
        let tt = t * t;
        (h[0] + h[1] * t) + tt * (h[2] + h[3] * t) + (tt * tt) * h[4]
    }

    /// How fast the potential rises now, in mV/ms.
    pub(crate) fn slope(&self) -> f64 {
        let (h, t) = (&self.held, self.into);
        h[1] + t * (2.0 * h[2] + t * (3.0 * h[3] + t * 4.0 * h[4])) - self.free * self.per_tau
    }

    /// Starts a stretch at potential `u`.
    #[inline]
    fn start_stretch(&mut self, u: f64) {
        self.into = 0.0;
        self.held = [self.p.leak(), 0.0, 0.0, 0.0, 0.0];
        // Each gate is taken for the middle of the stretch: `ahead` is how far the potential will have come by then, at
        // the pace of now. (It is a few tenths of a mV, over which a gate's curve is straight.)
        let mut flow = self.drive - (u - self.p.leak()) * self.per_tau;
        let mut open = [1.0; MAX_CURRENTS];
        for (c, open) in self.currents.iter().zip(&mut open) {
            *open = c.open(u);
            flow += c.level * *open;
        }
        let ahead = flow * 0.5 * self.stretch;
        for (c, open) in self.currents.iter().zip(open) {
            let open = open + c.gate.map_or(0.0, |g| open * (1.0 - open) * ahead / g.slope_mv);
            let per_s = 1.0 / c.tau_ms;
            // (Equal time constants would divide by zero. A hair apart they behave the same.)
            let apart = self.per_tau - per_s;
            let apart = if apart.abs() < 1e-6 { 1e-6 } else { apart };
            let mut term = c.level * open.clamp(0.0, 1.0) / apart;
            self.held[0] += term;
            for (h, n) in self.held[1..].iter_mut().zip([1.0, 1.0 / 2.0, 1.0 / 3.0, 1.0 / 4.0]) {
                term *= -per_s * n;
                *h += term;
            }
        }
        self.free = u - self.held[0];
    }

    /// Brings the currents themselves up to where the walk is, and returns the potential there.
    pub(crate) fn settle(&mut self) -> f64 {
        for c in self.currents.iter_mut() {
            c.level *= (-self.into / c.tau_ms).exp();
        }
        self.potential()
    }

    /// Goes on to `to`, without a signal.
    #[inline]
    pub(crate) fn pass(&mut self, to: SimTime) {
        if self.at < self.refractory_until && self.refractory_until < to {
            // A neuron that a current drives is looked at when its refractory period ends (see
            // [`Model`](crate::Model)): it starts from the reset potential then.
            let end = self.refractory_until;
            if self.currents.iter().any(|c| c.level > 0.0) {
                self.go(end);
                self.free = self.p.reset() - self.held();
            }
        }
        self.go(to);
    }

    #[inline]
    fn go(&mut self, to: SimTime) {
        let mut dt = ms_between(self.at, to);
        self.at = to;
        if !self.currents.is_empty() {
            while self.into + dt > self.stretch {
                let rest = self.stretch - self.into;
                self.leap(rest);
                dt -= rest;
                let u = self.settle();
                self.start_stretch(u);
            }
        }
        self.leap(dt);
    }

    #[inline]
    fn leap(&mut self, dt: f64) {
        self.free *= decayed(dt * self.per_tau);
        self.into += dt;
        self.floor();
    }

    /// The potential doesn't fall below its minimum.
    #[inline]
    fn floor(&mut self) {
        let short = self.p.min_potential_mv - self.potential();
        if short > 0.0 {
            self.free += short;
        }
    }

    /// A signal of `mv` now: lost while the neuron is refractory, which holds it at its reset potential.
    #[inline]
    pub(crate) fn signal(&mut self, mv: f64) {
        if self.at <= self.refractory_until {
            self.free = self.p.reset() - self.held();
        } else {
            self.free += mv;
            self.floor();
        }
    }
}

#[cfg(test)]
mod tests {
    use rand_core::SeedableRng;
    use rand_xoshiro::Xoshiro256PlusPlus;

    use super::*;
    use crate::currents::{Adaptation, SynapticCurrent, VoltageGate};
    use crate::{Input, Model, NeuronState, Sign, Synapse, SynapseParams, Wakeup};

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
    /// how many events that took.
    fn spikes(
        p: &NeuronParams,
        table: &[SynapseParams],
        arrivals: &[SimTime],
        mv: f64,
        given: Given,
    ) -> (Vec<SimTime>, usize) {
        let model = Model::new(p, table);
        let mut st = NeuronState::at_rest(p);
        let mut syns: Vec<Synapse> = (0..table.len())
            .map(|i| Synapse::new(1.0, 1.0, Sign::Excitatory, i as u16))
            .collect();
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
        let mut outside = Background::default();
        for (hz, mv, seed) in STREAMS {
            outside.start(hz, mv, SimTime::ZERO, seed);
        }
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
            let sent = if own { SimTime::MAX } else { outside.next() };
            if given == Given::SentFinely {
                wake = Some(wake.unwrap_or(SimTime::MAX).min(last.saturating_add(duration_ms(0.01))));
            }
            let now = arrivals[next].min(sent).min(wake.unwrap_or(SimTime::MAX));
            let o = if wake == Some(now) {
                wake = None;
                model.on_wakeup(&mut st, &mut syns, now, &mut rng, &mut Vec::new())
            } else {
                let input = if now == sent {
                    Input::External { mv: outside.take() }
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
        for (name, table, adaptation, mv) in [
            ("jumps", vec![SynapseParams::fixed()], None, 1.0),
            ("adaptation", vec![SynapseParams::fixed()], adaptation, 1.0),
            (
                "currents",
                vec![slow(6.0, None, None), slow(10.0, None, None)],
                None,
                1.0,
            ),
            ("jumps and currents", vec![slow(100.0, None, Some(1.0))], None, 1.0),
        ] {
            let p = cell(adaptation);
            let (sent, one_by_one) = spikes(&p, &table, &arrivals, mv, Given::Sent);
            let (own, events) = spikes(&p, &table, &arrivals, mv, Given::Own);
            assert!(sent.len() > 50, "{name}: only {} spikes", sent.len());
            assert_eq!((own.len(), in_both(&sent, &own)), (sent.len(), sent.len()), "{name}");
            assert!(
                4 * events < one_by_one,
                "{name}: {events} events instead of {one_by_one}"
            );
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
        // Between events a gate is held, so the two differ a little; both should be close to what fine steps give.
        let table = [slow(100.0, Some(VoltageGate::magnesium_block(1.0)), Some(1.5))];
        let (p, arrivals) = (cell(None), arrivals(2_500));
        let (fine, _) = spikes(&p, &table, &arrivals, 1.0, Given::SentFinely);
        let (own, _) = spikes(&p, &table, &arrivals, 1.0, Given::Own);
        assert!(fine.len() > 200);
        assert!(
            fine.len().abs_diff(own.len()) <= 3,
            "{} spikes, {}",
            fine.len(),
            own.len()
        );
        assert!(
            in_both(&fine, &own) > fine.len() * 8 / 10,
            "{} of {}",
            in_both(&fine, &own),
            fine.len()
        );
    }

    #[test]
    fn signals_come_at_their_rate_until_they_end() {
        let mut b = Background::default();
        assert!(b.is_empty());
        assert_eq!(b.next(), SimTime::MAX);
        let from = SimTime::from_nanos(5_000_000_000);
        for (hz, mv, seed) in STREAMS {
            b.start(hz, mv, from, seed);
        }
        let end = from.saturating_add(duration_ms(20_000.0));
        let (mut counts, mut last) = ([0_u32; 2], from);
        while b.next() < end {
            assert!(b.next() >= last);
            last = b.next();
            let mv = b.take();
            counts[usize::from(mv < 0.32)] += 1;
        }
        // (Poisson: ±√n, so these are over 4 standard deviations.)
        assert!(counts[0].abs_diff(46_000) < 900, "{counts:?}");
        assert!(counts[1].abs_diff(14_000) < 500, "{counts:?}");

        b.end(STREAMS[0].0, STREAMS[0].1);
        assert!(!b.is_empty());
        assert_eq!(b.take(), f64::from(STREAMS[1].1));
        b.end(1.0, 1.0); // no such signals
        assert!(!b.is_empty());
        b.end(STREAMS[1].0, STREAMS[1].1);
        assert!(b.is_empty());
        assert_eq!(b.next(), SimTime::MAX);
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
