//! The inner loops of a [`Grid`](super::Grid).
//!
//! These are the equations of [`crate::synapse`], [`crate::stdp`] and [`crate::neuron`] once more, each for [`L`] cells or
//! connections at a time. They are written so that the compiler can use the processor's instructions for several numbers at
//! once: short loops over arrays of a fixed length, each doing one thing, without a branch that depends on the numbers. The
//! tests of [`super`] hold them against the originals.

// Loops over the lanes of a block all look the same, whatever they read and write, and the compiler makes vector
// instructions of them.
#![allow(clippy::needless_range_loop, clippy::manual_memcpy)]

use std::ops::Range;

/// So many are computed at once.
pub(super) const L: usize = 16;

/// A number for each.
pub(super) type F = [f32; L];

/// `e^x`, to about 2·10⁻⁷ of it. (`f32::exp` is a call for each number.) Below −80 it is that of −80, and `x` is at most
/// 80.
#[inline(always)]
pub(super) fn exp(x: f32) -> f32 {
    let x = if x < -80.0 { -80.0 } else { x };
    // x = n·ln 2 + r. (Adding and taking away 1.5·2²³ rounds to a whole number, which is then in the lowest bits.)
    let k = x * std::f32::consts::LOG2_E + 12_582_912.0;
    let n = k - 12_582_912.0;
    let r = x - n * 0.693_145_75 - n * 1.428_606_8e-6;
    let p =
        1.0 + r * (1.0 + r * (0.5 + r * (0.166_666_57 + r * (0.041_665_79 + r * (0.008_363_74 + r * 0.001_381_4)))));
    f32::from_bits(((k.to_bits() << 23).wrapping_add(127 << 23)) & 0x7f80_0000) * p
}

/// `1 / (1 + e^x)`, to 10⁻⁴: `(1 − tanh(x/2)) / 2` by the continued fraction of the hyperbolic tangent. (With [`exp`] it
/// takes twice as long.)
#[inline(always)]
fn logistic(x: f32) -> f32 {
    let y = max(min(0.5 * x, 4.97), -4.97);
    let s = y * y;
    let above = y * (135_135.0 + s * (17_325.0 + s * (378.0 + s)));
    let below = 135_135.0 + s * (62_370.0 + s * (3_150.0 + s * 28.0));
    0.5 * (below - above) / below
}

#[inline(always)]
fn min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline(always)]
fn max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// The random numbers of one step: the same for the same key, whatever else is computed, and in which order.
#[derive(Copy, Clone, Debug)]
pub(super) struct Dice(u32, u32);

impl Dice {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed as u32, (seed >> 32) as u32)
    }

    /// 32 random bits.
    #[inline(always)]
    pub(super) fn roll(self, key: u32) -> u32 {
        let mut x = key ^ self.0;
        x ^= x >> 16;
        x = x.wrapping_mul(0x85eb_ca6b).wrapping_add(self.1);
        x ^= x >> 13;
        x = x.wrapping_mul(0xc2b2_ae35);
        x ^ (x >> 16)
    }

    /// A number in `[0, 1)`.
    #[inline(always)]
    fn unit(self, key: u32) -> f32 {
        (self.roll(key) >> 8) as i32 as f32 * (1.0 / 16_777_216.0)
    }
}

// ----- connections -----

/// A connection's state, with its receiver: all that a signal needs of it is in one place.
#[derive(Copy, Clone, Debug, Default)]
#[repr(C)]
pub(super) struct Connection {
    pub(super) weight: f32,
    /// The step up to which the rest is brought.
    pub(super) last: i32,
    pub(super) facilitation: f32,
    pub(super) depletion: f32,
    pub(super) trace: f32,
    /// Its receiver's cell (the lower [`CELL_BITS`]), and its kind.
    pub(super) to: u32,
}

pub(super) const CELL_BITS: u32 = 20;

impl Connection {
    pub(super) fn new(cell: u32, kind: usize) -> Self {
        Self {
            to: cell | (kind as u32) << CELL_BITS,
            ..Self::default()
        }
    }

    #[inline(always)]
    pub(super) fn cell(&self) -> usize {
        (self.to & ((1 << CELL_BITS) - 1)) as usize
    }

    #[inline(always)]
    pub(super) fn kind(&self) -> usize {
        (self.to >> CELL_BITS) as usize
    }
}

/// How a signal gets through.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Passing {
    Always,
    /// [`crate::Release`]
    AtRandom,
    /// [`crate::ShortTerm`]
    InPart,
}

/// Which loops connections need.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Needs {
    pub(super) passing: Passing,
    pub(super) learns: bool,
    /// Changes shrink as the weight nears a limit.
    pub(super) soft: bool,
    /// Its weight grows while its receiver is silent ([`crate::Scaling`]).
    pub(super) grows: bool,
}

/// What signals do to connections of one kind. Times are in ms, and a `fade` is 1/(time constant).
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct AtSignal {
    /// With [`Passing::InPart`]: the use at rest.
    pub(super) facilitation_base: f32,
    pub(super) facilitation_step: f32,
    pub(super) facilitation_fade: f32,
    pub(super) depletion_base: f32,
    pub(super) depletion_step: f32,
    pub(super) depletion_fade: f32,
    pub(super) trace_fade: f32,
    /// The change by a signal is this times the amplitude its receiver keeps, less with the time since that spiked.
    pub(super) window: f32,
    pub(super) window_fade: f32,
    pub(super) growth: f32,
    pub(super) lower: f32,
    pub(super) upper: f32,
    /// The most that one signal can bring, in mV.
    pub(super) most: f32,
    /// If the charge for a current is added up apart: how much it is per mV of the signal, and the most.
    pub(super) charge: f32,
    pub(super) most_charge: f32,
}

/// Up to [`L`] signals to connections of the same kind.
#[derive(Clone, Debug, Default)]
pub(super) struct Batch {
    pub(super) n: usize,
    pub(super) connection: [u32; L],
    pub(super) cell: [u32; L],
    pub(super) key: [u32; L],
    /// How large the sender's spike is.
    pub(super) mv: F,
    pub(super) weight: F,
    /// The time since the last signal.
    pub(super) ms: F,
    pub(super) facilitation: F,
    pub(super) depletion: F,
    pub(super) trace: F,
    /// The time since the receiver spiked, and what it keeps for the learning rule.
    pub(super) since_ms: F,
    pub(super) amplitude: F,
    pub(super) offset: F,
    /// What comes out: the signal in mV, and the charge it brings.
    pub(super) value: F,
    pub(super) charge: F,
}

pub(super) type Arrive = fn(&AtSignal, Dice, f32, &mut Batch);

const ALWAYS: u8 = 0;
const AT_RANDOM: u8 = 1;
const IN_PART: u8 = 2;

/// The loop for connections with these needs.
pub(super) fn arrive_of(needs: Needs) -> Arrive {
    fn passing<const PASSING: u8>(needs: Needs) -> Arrive {
        match (needs.learns, needs.soft, needs.grows) {
            (false, _, false) => arrive::<PASSING, false, false, false>,
            (false, _, true) => arrive::<PASSING, false, false, true>,
            (true, false, false) => arrive::<PASSING, true, false, false>,
            (true, false, true) => arrive::<PASSING, true, false, true>,
            (true, true, false) => arrive::<PASSING, true, true, false>,
            (true, true, true) => arrive::<PASSING, true, true, true>,
        }
    }
    match needs.passing {
        Passing::Always => passing::<ALWAYS>(needs),
        Passing::AtRandom => passing::<AT_RANDOM>(needs),
        Passing::InPart => passing::<IN_PART>(needs),
    }
}

/// Signals arrive at a batch of connections: see [`crate::Synapse::arrive`], and what [`crate::Model`] makes of it.
/// `plasticity` scales what is learned.
#[inline(never)]
fn arrive<const PASSING: u8, const LEARNS: bool, const SOFT: bool, const GROWS: bool>(
    k: &AtSignal,
    dice: Dice,
    plasticity: f32,
    b: &mut Batch,
) {
    let mut released = [1.0; L];
    let mut passed = [1.0; L];
    if PASSING != ALWAYS {
        for l in 0..L {
            b.facilitation[l] *= exp(-b.ms[l] * k.facilitation_fade);
        }
        for l in 0..L {
            b.depletion[l] *= exp(-b.ms[l] * k.depletion_fade);
        }
    }
    if PASSING == AT_RANDOM {
        let mut random = [0.0; L];
        for l in 0..L {
            random[l] = dice.unit(b.key[l]);
        }
        for l in 0..L {
            let room = max(k.depletion_base - b.depletion[l], 0.0);
            let fails = exp(-(k.facilitation_base + b.facilitation[l]) * room);
            released[l] = if random[l] < 1.0 - fails { 1.0 } else { 0.0 };
        }
        for l in 0..L {
            b.facilitation[l] += k.facilitation_step;
            b.depletion[l] += released[l] * k.depletion_step;
            passed[l] = released[l];
        }
    }
    if PASSING == IN_PART {
        for l in 0..L {
            let using = k.facilitation_base + b.facilitation[l];
            let left = 1.0 - b.depletion[l];
            let used = using * left;
            b.facilitation[l] = using * (1.0 - k.facilitation_base);
            b.depletion[l] = 1.0 - (left - used);
            passed[l] = used / k.facilitation_base;
        }
    }
    if GROWS {
        for l in 0..L {
            b.weight[l] *= exp(min(b.ms[l] * k.growth, 80.0));
        }
    }
    for l in 0..L {
        b.weight[l] = min(max(b.weight[l], k.lower), k.upper);
        b.value[l] = min(b.weight[l] * b.mv[l] * passed[l], k.most);
    }
    for l in 0..L {
        b.charge[l] = min(b.value[l] * k.charge, k.most_charge);
    }
    if !LEARNS {
        return;
    }
    for l in 0..L {
        b.trace[l] = b.trace[l] * exp(-b.ms[l] * k.trace_fade) + released[l];
    }
    let mut change = [0.0; L];
    for l in 0..L {
        let timed = k.window * b.amplitude[l] * exp(-b.since_ms[l] * k.window_fade);
        change[l] = (timed + b.offset[l]) * released[l] * plasticity;
    }
    if SOFT {
        soften(&mut change, &b.weight, k.lower, k.upper);
    }
    for l in 0..L {
        b.weight[l] = min(max(b.weight[l] + change[l], k.lower), k.upper);
    }
}

/// Scales changes by the room that the weights have before the limit they move toward.
#[inline(always)]
fn soften(change: &mut F, weight: &F, lower: f32, upper: f32) {
    // (An unbounded weight has only the lower limit of 0, which isn't a soft one.)
    if upper == f32::MAX {
        return;
    }
    for l in 0..L {
        let room = if change[l] > 0.0 {
            upper - weight[l]
        } else {
            weight[l] - lower
        };
        change[l] *= room;
    }
}

/// What a neuron's spike does to those of its incoming connections that are of one kind.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(super) struct AtSpike {
    pub(super) trace_fade: f32,
    pub(super) growth: f32,
    /// The factor of [`crate::Scaling`] at a spike.
    pub(super) scale: f32,
    pub(super) lower: f32,
    pub(super) upper: f32,
}

pub(super) type Spiked = fn(&AtSpike, f32, i32, f32, &mut [Connection]);

/// The loop for connections with these needs, whose traces a spike `clears` or not.
pub(super) fn spiked_of(needs: Needs, clears: bool) -> Spiked {
    match (needs.soft, needs.grows, clears) {
        (false, false, false) => spiked::<false, false, false>,
        (false, false, true) => spiked::<false, false, true>,
        (false, true, false) => spiked::<false, true, false>,
        (false, true, true) => spiked::<false, true, true>,
        (true, false, false) => spiked::<true, false, false>,
        (true, false, true) => spiked::<true, false, true>,
        (true, true, false) => spiked::<true, true, false>,
        (true, true, true) => spiked::<true, true, true>,
    }
}

/// Their receiver spiked at step `now`: each weight grows by `amplitude` times the trace of its signals. Then it is scaled.
///
/// The rest of the connection stays as of its last signal, and the weight is written down as it would have to be then to be
/// what it is now.
#[inline(never)]
fn spiked<const SOFT: bool, const GROWS: bool, const CLEARS: bool>(
    k: &AtSpike,
    amplitude: f32,
    now: i32,
    step_ms: f32,
    connections: &mut [Connection],
) {
    let (whole, rest) = connections.as_chunks_mut::<L>();
    for some in whole {
        spiked_batch::<SOFT, GROWS, CLEARS>(k, amplitude, now, step_ms, some);
    }
    if !rest.is_empty() {
        let mut some = [Connection {
            last: now,
            ..Connection::default()
        }; L];
        some[..rest.len()].copy_from_slice(rest);
        spiked_batch::<SOFT, GROWS, CLEARS>(k, amplitude, now, step_ms, &mut some);
        rest.copy_from_slice(&some[..rest.len()]);
    }
}

#[inline(always)]
fn spiked_batch<const SOFT: bool, const GROWS: bool, const CLEARS: bool>(
    k: &AtSpike,
    amplitude: f32,
    now: i32,
    step_ms: f32,
    some: &mut [Connection; L],
) {
    let (mut weight, mut ms, mut change, mut growth) = ([0.0; L], [0.0; L], [0.0; L], [1.0; L]);
    for l in 0..L {
        weight[l] = some[l].weight;
        ms[l] = (now - some[l].last) as f32 * step_ms;
        change[l] = some[l].trace;
    }
    for l in 0..L {
        change[l] *= amplitude * exp(-ms[l] * k.trace_fade);
    }
    if GROWS {
        for l in 0..L {
            growth[l] = exp(min(ms[l] * k.growth, 80.0));
        }
        for l in 0..L {
            weight[l] = min(weight[l] * growth[l], k.upper);
        }
    }
    if SOFT {
        soften(&mut change, &weight, k.lower, k.upper);
    }
    for l in 0..L {
        weight[l] = min(max(weight[l] + change[l], k.lower), k.upper);
    }
    if GROWS {
        for l in 0..L {
            weight[l] = max(weight[l] * k.scale, k.lower) / growth[l];
        }
    }
    for l in 0..L {
        some[l].weight = weight[l];
        if CLEARS {
            some[l].trace = 0.0;
        }
    }
}

// ----- cells -----

/// Input is added up in whole numbers of 1/`UNITS` mV: then the sum doesn't depend on the order.
pub(super) const UNITS: f32 = 262_144.0;

/// As whole units. (What can't be is held at the largest.)
#[inline(always)]
pub(super) fn units(mv: f32) -> i32 {
    (mv * UNITS + 0.5) as i32
}

/// What signals bring to a cell in a step: the sum of them in [`UNITS`], and that of their squares, in 1/1024 mV².
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub(super) struct Sum {
    of: i32,
    squares: i32,
}

impl Sum {
    /// Adds a signal of so many mV.
    #[inline(always)]
    pub(super) fn add(&mut self, mv: f32) {
        self.of = self.of.saturating_add(units(mv));
        self.squares = self.squares.saturating_add((mv * mv * 1024.0 + 0.5) as i32);
    }

    /// Adds input that only its sum matters of.
    pub(super) fn add_units(&mut self, units: i32) {
        self.of = self.of.saturating_add(units);
    }

    #[inline(always)]
    fn mv(self) -> f32 {
        self.of as f32 * (1.0 / UNITS)
    }

    /// The mean of the signals in mV, each counting as much as it brings.
    #[inline(always)]
    fn mean(self) -> f32 {
        (self.squares as f32 * (1.0 / 1024.0)) / max(self.mv(), 1.0 / UNITS)
    }
}

/// What signals bring to each cell of a block, in mV.
#[inline(always)]
fn mv(input: &[Sum; L]) -> F {
    let mut mv = [0.0; L];
    for l in 0..L {
        mv[l] = input[l].mv();
    }
    mv
}

/// A slow current that flows into the cells of a population.
#[derive(Copy, Clone, Debug)]
pub(super) struct Level {
    /// Its row in [`Cells::levels`].
    pub(super) row: usize,
    /// What a level of 1 mV/ms adds to the potential in a step.
    pub(super) adds: f32,
    /// What is left of it after a step.
    pub(super) fade: f32,
    /// The potential at which it is half open, and 1/slope.
    pub(super) gate: Option<(f32, f32)>,
}

/// What signals of some kinds do to the cells of a population.
#[derive(Copy, Clone, Debug)]
pub(super) struct Sink {
    /// Its row in [`Cells::inputs`].
    pub(super) row: usize,
    /// The reversal potential, and 1/(its distance from the leak reversal).
    pub(super) reversal: Option<(f32, f32)>,
    /// 1, or −1 for inhibition.
    pub(super) sign: f32,
    /// Whether they move the potential at once.
    pub(super) jumps: bool,
    /// How far the same signals do per mV here, be it by way of another row.
    pub(super) jump: f32,
    /// The row of the current they add to, and how much per mV.
    pub(super) current: Option<(usize, f32)>,
}

impl Sink {
    /// How far signals of so many mV (at the leak reversal) move the potential from `u`.
    #[inline(always)]
    fn moves(&self, u: &F, mv: &F) -> F {
        let mut moves = [0.0; L];
        match self.reversal {
            Some((reversal, per_mv)) => {
                for l in 0..L {
                    moves[l] = (reversal - u[l]) * min(mv[l] * per_mv, 1.0);
                }
            }
            None => {
                for l in 0..L {
                    moves[l] = mv[l] * self.sign;
                }
            }
        }
        moves
    }
}

/// The constants of a population's cells, for one step.
#[derive(Clone, Debug)]
pub(super) struct Population {
    pub(super) leak: f32,
    pub(super) fade: f32,
    pub(super) floor: f32,
    pub(super) reset: f32,
    /// The absolute refractory period, in steps.
    pub(super) refractory: i32,
    /// How much of what the potential would have done by itself since the step before it does in the first step after that:
    /// as much as the period is shorter than so many steps.
    pub(super) first: f32,
    /// How much higher the threshold is half a step after that.
    pub(super) refractoriness: f32,
    /// What is left of a raised threshold after a step.
    pub(super) threshold_fade: Option<f32>,
    pub(super) levels: Vec<Level>,
    pub(super) sinks: Vec<Sink>,
    /// Whether any of them have a reversal potential.
    pub(super) pulled: bool,
    /// Whether signals come at the beginning of their step indeed, as in some tests.
    pub(super) on_the_dot: bool,
}

/// Random signals from outside at one rate: how many come in a step is one random number.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stream {
    pub(super) hz: f32,
    pub(super) mv: f32,
    /// So many come at least.
    least: f32,
    /// One more for each of these that a random number (of all `i32`) isn't below.
    more: Vec<i32>,
    /// From this one on, they are reached so rarely that it is worth to look whether any cell of a block does.
    rare: usize,
}

/// The random numbers of streams start afresh from hashes once every so many steps.
///
/// In between, each is made from the one before, which is much less work. A cell's number still depends only on the
/// seed, the cell, the stream and the step.
pub(super) const RANDOM_STEPS: u64 = 256;

/// The next random number of a stream (Marsaglia's xorshift).
#[inline(always)]
fn next_random(x: u32) -> u32 {
    let x = x ^ (x << 13);
    let x = x ^ (x >> 17);
    x ^ (x << 5)
}

/// What a cell's stream has for a random number before this step.
pub(super) fn random_before(step: u64, key: u32, stream: usize, seed: impl Fn(u64) -> Dice) -> u32 {
    let first = seed(step / RANDOM_STEPS).of(stream as u32).roll(key).max(1);
    (0..step % RANDOM_STEPS).fold(first, |x, _| next_random(x))
}

impl Stream {
    pub(super) fn new(hz: f32, mv: f32, step_ms: f64) -> Self {
        let mean = f64::from(hz) * step_ms / 1e3;
        let (mut below, mut more, mut least, mut rare) = (0.0, Vec::new(), 0.0, None);
        // P(n) = e^(−mean)·meanⁿ/n!, by its logarithm (for any mean).
        let mut log = -mean;
        for n in 1.. {
            below += log.exp();
            // (Hardly ever more than this: it is a millionth of the mean at most.)
            if (1.0 - below) * f64::from(n) < 1e-6 * mean || mean <= 0.0 {
                break;
            }
            if below > 0.995 {
                rare.get_or_insert(more.len());
            }
            let bound = (below * 4_294_967_296.0) as i64 + i64::from(i32::MIN);
            if bound == i64::from(i32::MIN) {
                least += 1.0;
            } else {
                more.push(bound as i32);
            }
            log += (mean / f64::from(n)).ln();
        }
        let rare = rare.unwrap_or(more.len());
        Self {
            hz,
            mv,
            least,
            more,
            rare,
        }
    }

    #[inline(always)]
    fn count(&self, random: u32) -> f32 {
        let random = (random ^ 0x8000_0000) as i32;
        self.least + self.more.iter().filter(|&&bound| random >= bound).count() as f32
    }

    /// Adds a step's signals to each cell, and their squares. Takes the random numbers on by one.
    #[inline(always)]
    fn add(&self, state: &mut [u32; L], to: &mut F, squares: &mut F) {
        let mut random = [0; L];
        for l in 0..L {
            state[l] = next_random(state[l]);
            random[l] = (state[l] ^ 0x8000_0000) as i32;
        }
        let mut n = [0; L];
        let (usual, rare) = self.more.split_at(self.rare);
        for &bound in usual {
            for l in 0..L {
                n[l] += i32::from(random[l] >= bound);
            }
        }
        if let Some(&first) = rare.first()
            && random.iter().fold(0, |any, &r| any | i32::from(r >= first)) != 0
        {
            for &bound in rare {
                for l in 0..L {
                    n[l] += i32::from(random[l] >= bound);
                }
            }
        }
        for l in 0..L {
            let mv = (self.least + n[l] as f32) * self.mv;
            to[l] += mv;
            squares[l] += mv * self.mv;
        }
    }
}

/// In place of the number of a block's streams, if its cells have different ones.
pub(super) const MIXED: u16 = u16::MAX;

/// The state of all cells, in blocks of [`L`] that belong to one population. A `row` has a number for each cell.
#[derive(Clone, Debug, Default)]
pub(super) struct Cells {
    /// How many blocks there are, and so how long a row is.
    pub(super) blocks: usize,
    pub(super) potential: Vec<F>,
    /// The potential at which a cell fires, without what fades fast.
    pub(super) needed: Vec<F>,
    /// How much its own spikes raise that.
    pub(super) raised: Vec<F>,
    /// The step of the last spike.
    pub(super) fired: Vec<[i32; L]>,
    /// The step of a block's last spike.
    pub(super) last: Vec<i32>,
    /// Slow currents, in mV/ms: a row for each.
    pub(super) levels: Vec<F>,
    /// What signals have brought in this step: a row for each sink. The first is input from outside.
    pub(super) inputs: Vec<[Sum; L]>,
    /// Whether they have brought anything, for each block of these rows (0 or 1).
    pub(super) touched: Vec<u8>,
    /// What a cell's random numbers depend on.
    pub(super) key: Vec<[u32; L]>,
    /// Random numbers of its streams: a row for each stream (see [`RANDOM_STEPS`]).
    pub(super) random: Vec<[u32; L]>,
    /// Which random signals each cell gets: 0 for none.
    pub(super) drive: Vec<[u16; L]>,
    /// The same for a whole block.
    pub(super) drives: Vec<u16>,
}

/// A cell that fires.
#[derive(Copy, Clone, Debug)]
pub(super) struct Hit {
    pub(super) cell: u32,
    /// Its potential before this step's input and after, and what it takes.
    pub(super) before: f32,
    pub(super) after: f32,
    pub(super) needed: f32,
}

/// What changes from step to step.
#[derive(Copy, Clone, Debug)]
pub(super) struct Moment<'a> {
    pub(super) now: i32,
    /// For when in the first step after its refractory period a cell is free.
    pub(super) dice: Dice,
    /// The kinds of random signals: [`Cells::drive`] is one more than the number here.
    pub(super) streams: &'a [Vec<Stream>],
}

/// What is less than this is nothing: numbers below 10⁻³⁸ take a processor many times as long.
const NOTHING: f32 = 1e-20;

impl Cells {
    /// Does away with what has faded. (Once every [`TIDY_STEPS`]: nothing fades so fast that it gets too small before.)
    pub(super) fn tidy(&mut self) {
        for row in [&mut self.levels, &mut self.raised, &mut self.potential] {
            for x in row.as_flattened_mut() {
                *x = if x.abs() > NOTHING { *x } else { 0.0 };
            }
        }
    }

    /// Has a stream of a cell go on from this random number.
    pub(super) fn set_random(&mut self, stream: usize, cell: usize, random: u32) {
        let row = stream * self.blocks;
        if self.random.len() < row + self.blocks {
            self.random.resize(row + self.blocks, [0; L]);
        }
        self.random[row + cell / L][cell % L] = random;
    }
}

pub(super) const TIDY_STEPS: u64 = 64;

/// Added to what may be 0 and is divided by.
const TINY: f32 = 1e-12;

/// How far above where it begins the potential comes within a step, on average, when signals raise it by `up` in all (the
/// sum of their squares is `squares`), others lower it by `down`, and it goes down by `drift` by itself.
///
/// Signals count as of the middle of their step, as they come at random times. But the potential is highest right after one
/// that raises it, mostly the last, and the last of n comes `n/(n + 1)` into the step: so more of what lowers it has
/// happened by then than half. If that is more than what raises it, the highest point is rather after one of the first.
/// (The numbers are fitted to random steps. Without this, a cell with strong excitation and inhibition fires up to 17% too
/// often at steps of 0.1 ms.)
#[inline(always)]
fn highest(up: f32, squares: f32, down: f32, drift: f32) -> f32 {
    // (The square of the sum, over the sum of squares, is the number of signals.)
    let square = up * up;
    let later = 0.8 * square / (square + squares + TINY) - 0.4;
    let lasts = min(max(1.5 + 0.75 * (down + drift) / (up + TINY), 0.0), 1.0);
    let late = later * lasts;
    up + down * (0.5 + late) + drift * late
}

/// One step of a population's cells: see [`crate::Model`]'s integrator. Those that fire are noted.
#[inline(never)]
pub(super) fn step(p: &Population, blocks: Range<usize>, m: Moment<'_>, cells: &mut Cells, hits: &mut Vec<Hit>) {
    let row = cells.blocks;
    for b in blocks {
        let u = &mut cells.potential[b];
        let mut added = [0.0; L];
        for level in &p.levels {
            let current = &mut cells.levels[level.row * row + b];
            match level.gate {
                Some((half, per_mv)) => {
                    for l in 0..L {
                        added[l] += current[l] * level.adds * logistic((half - u[l]) * per_mv);
                    }
                }
                None => {
                    for l in 0..L {
                        added[l] += current[l] * level.adds;
                    }
                }
            }
            for l in 0..L {
                current[l] *= level.fade;
            }
        }
        let mut needed = cells.needed[b];
        if let Some(fade) = p.threshold_fade {
            let raised = &mut cells.raised[b];
            for l in 0..L {
                raised[l] *= fade;
                needed[l] += raised[l];
            }
        }
        // What it would be without this step's signals, and how much of those counts.
        let mut before = [0.0; L];
        // How far it goes by itself in a step.
        let mut drift = [0.0; L];
        for l in 0..L {
            before[l] = p.leak + (u[l] - p.leak) * p.fade + added[l];
            drift[l] = before[l] - u[l];
        }
        let mut counts = [1.0; L];
        // Whether the refractory period of any of them has just ended.
        let mut freed = false;
        // (Mostly, no cell of a block has fired of late.)
        let rested = m.now - cells.last[b] > p.refractory;
        let mut free = [true; L];
        if !rested || p.refractoriness != 0.0 {
            let mut since = [0; L];
            for l in 0..L {
                since[l] = m.now - cells.fired[b][l] - p.refractory;
                free[l] = since[l] >= 0;
            }
            if p.refractoriness != 0.0 {
                for l in 0..L {
                    needed[l] += p.refractoriness * 0.5 / (since[l] as f32 + 0.5);
                }
            }
            for l in 0..L {
                let first = p.reset + (before[l] - p.reset) * p.first;
                let after = if since[l] == 0 { first } else { before[l] };
                before[l] = if free[l] { after } else { p.reset };
                counts[l] = if free[l] { 1.0 } else { 0.0 };
            }
            freed = !p.on_the_dot && since.iter().fold(0, |any, &s| any | i32::from(s == 0)) != 0;
            if freed {
                for l in 0..L {
                    let free_for = min(max(m.dice.unit(cells.key[b][l]) + p.first, 0.0), 1.0);
                    counts[l] = if since[l] == 0 { free_for } else { counts[l] };
                }
            }
        }
        for l in 0..L {
            before[l] = max(before[l], p.floor);
        }
        // What comes from outside, and the squares of its signals. (Those sent to the cell count as one.)
        let mut outside = [0.0; L];
        let mut squares = [0.0; L];
        if cells.touched[b] != 0 {
            cells.touched[b] = 0;
            outside = mv(&cells.inputs[b]);
            cells.inputs[b] = [Sum::default(); L];
            for l in 0..L {
                squares[l] = outside[l] * outside[l];
            }
        }
        match cells.drives[b] {
            0 => {}
            MIXED => {
                for l in 0..L {
                    let Some(drive) = usize::from(cells.drive[b][l]).checked_sub(1) else {
                        continue;
                    };
                    for (i, stream) in m.streams[drive].iter().enumerate() {
                        let random = &mut cells.random[i * row + b][l];
                        *random = next_random(*random);
                        let mv = stream.count(*random) * stream.mv;
                        outside[l] += mv;
                        squares[l] += mv * stream.mv;
                    }
                }
            }
            drive => {
                for (i, stream) in m.streams[usize::from(drive) - 1].iter().enumerate() {
                    stream.add(&mut cells.random[i * row + b], &mut outside, &mut squares);
                }
            }
        }
        // Signals that pull toward a reversal potential do more, the further that is from the present potential. The others
        // of the step change it meanwhile: half of them, on average, come before a signal. (Without that, inhibition would
        // be much too weak in a burst.)
        let mut others = outside;
        if p.pulled {
            for sink in p.sinks.iter().filter(|s| s.jumps) {
                if cells.touched[sink.row * row + b] == 0 {
                    continue;
                }
                let moves = sink.moves(&before, &mv(&cells.inputs[sink.row * row + b]));
                for l in 0..L {
                    others[l] += moves[l];
                }
            }
        }
        let (mut up, mut down) = ([0.0; L], [0.0; L]);
        for l in 0..L {
            up[l] = max(outside[l], 0.0);
            down[l] = min(outside[l], 0.0);
        }
        for sink in &p.sinks {
            if std::mem::take(&mut cells.touched[sink.row * row + b]) == 0 {
                continue;
            }
            let input = &mut cells.inputs[sink.row * row + b];
            let mv = mv(input);
            let mut at = before;
            let mut own = [0.0; L];
            if sink.jump > 0.0 {
                for l in 0..L {
                    own[l] = input[l].mean() * sink.jump;
                }
                own = sink.moves(&before, &own);
            }
            if p.pulled {
                for l in 0..L {
                    let most = max(needed[l] - before[l], 0.0);
                    at[l] = max(before[l] + 0.5 * counts[l] * min(others[l] - own[l], most), p.floor);
                }
            }
            *input = [Sum::default(); L];
            if sink.jumps {
                let jumps = sink.moves(&at, &mv);
                for l in 0..L {
                    let mv = max(jumps[l], 0.0);
                    up[l] += mv;
                    down[l] += min(jumps[l], 0.0);
                    squares[l] += mv * own[l];
                }
            }
            if let Some((level, per_unit)) = sink.current {
                let current = &mut cells.levels[level * row + b];
                match sink.reversal {
                    Some((reversal, per_mv)) => {
                        let per_unit = per_unit * per_mv;
                        for l in 0..L {
                            current[l] += (reversal - at[l]) * mv[l] * per_unit;
                        }
                    }
                    None => {
                        for l in 0..L {
                            current[l] += mv[l] * sink.sign * per_unit;
                        }
                    }
                }
            }
        }
        if freed {
            // Of n signals of the first step, any number from none to all is as likely to come after the refractory period.
            // (Not all of them with a part of their strength: one that is strong enough would always make the cell fire.)
            for l in 0..L {
                let n = max((up[l] * up[l] / (squares[l] + TINY) + 0.5) as i32 as f32, 1.0);
                let come = min(((n + 1.0) * counts[l]) as i32 as f32 / n, 1.0);
                up[l] *= come;
                squares[l] *= come;
                down[l] *= counts[l];
            }
        } else if !rested {
            for l in 0..L {
                up[l] *= counts[l];
                down[l] *= counts[l];
            }
        }
        let mut hit = [0; L];
        let mut near = 0;
        for l in 0..L {
            let after = max(before[l] + up[l] + down[l], p.floor);
            u[l] = if free[l] { after } else { p.reset };
            hit[l] = u32::from(free[l] & (after >= needed[l]));
            // (See `highest`: it is no more than this.)
            near |= u32::from(before[l] + up[l] + max(-0.4 * drift[l], 0.0) >= needed[l]);
        }
        if near != 0 && !p.on_the_dot {
            for l in 0..L {
                let highest = before[l] + highest(up[l], squares[l], down[l], min(drift[l], 0.0) * counts[l]);
                hit[l] = u32::from(free[l] & (highest >= needed[l]));
            }
        }
        // (Not `!= [0; L]`: that is a call.)
        if hit.iter().fold(0, |any, h| any | h) != 0 {
            hits.extend((0..L).filter(|&l| hit[l] != 0).map(|l| Hit {
                cell: (b * L + l) as u32,
                before: before[l],
                after: max(u[l], needed[l]),
                needed: needed[l],
            }));
        }
    }
}

impl Dice {
    /// Others, for a cell's stream `i`.
    #[inline(always)]
    fn of(self, i: u32) -> Self {
        Self(self.0.wrapping_add(i.wrapping_mul(0x9e37_79b9)), self.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exponential_is_right() {
        for i in -80_000..80_000 {
            let x = i as f32 * 1e-3;
            let (own, exact) = (f64::from(exp(x)), f64::from(x).exp());
            assert!((own / exact - 1.0).abs() < 4e-7, "{x}: {own} {exact}");
        }
        assert_eq!(exp(0.0), 1.0);
        assert!(exp(-1e30) > 0.0 && exp(-1e30) < 1e-34);
    }

    #[test]
    fn the_logistic_function_is_right() {
        for i in -40_000..40_000 {
            let x = i as f32 * 1e-3;
            let (own, exact) = (f64::from(logistic(x)), 1.0 / (1.0 + f64::from(x).exp()));
            assert!((own - exact).abs() < 1e-4, "{x}: {own} {exact}");
            // (Where a gate is neither shut nor wide open, to much less.)
            assert!(x.abs() > 5.0 || (own - exact).abs() < 2e-6, "{x}: {own} {exact}");
        }
    }

    #[test]
    fn random_numbers_are_even_and_independent() {
        const N: u32 = 1 << 20;
        let (one, other) = (Dice::new(0x1234_5678_9abc_def0), Dice::new(0x0fed_cba9_8765_4321));
        // (Keys in a row, as a neuron's connections have.)
        let unit = |dice: Dice, key: u32| f64::from(dice.unit(1_000_000 + key)) - 0.5;
        let mean = |f: &dyn Fn(u32) -> f64| (0..N).map(f).sum::<f64>() / f64::from(N);
        let sigma = 1.0 / f64::from(N).sqrt();
        assert!(mean(&|k| unit(one, k)).abs() < 4.0 * sigma * 12f64.sqrt().recip());
        assert!((mean(&|k| unit(one, k).powi(2)) - 1.0 / 12.0).abs() < 4.0 * sigma * 0.0746);
        for (a, b, ahead) in [
            (one, one, 1),
            (one, one, 2),
            (one, one, 300),
            (one, other, 0),
            (one, one.of(1), 0),
        ] {
            let together = mean(&|k| unit(a, k) * unit(b, k + ahead));
            assert!(together.abs() < 4.0 * sigma / 12.0, "{ahead}: {together}");
        }
        let mut counts = [0u32; 256];
        for k in 0..N {
            counts[(one.roll(k) >> 24) as usize] += 1;
        }
        let expected = f64::from(N) / 256.0;
        let chi: f64 = counts
            .iter()
            .map(|&n| (f64::from(n) - expected).powi(2) / expected)
            .sum();
        assert!((chi - 255.0).abs() < 5.0 * 510f64.sqrt(), "{chi}");
    }

    #[test]
    fn as_many_random_signals_come_as_in_a_poisson_process() {
        for (hz, step_ms) in [
            (100.0, 0.1),
            (2273.76, 0.1),
            (4380.62, 0.1),
            (4000.0, 1.0),
            (60_000.0, 1.0),
        ] {
            let stream = Stream::new(hz, 1.0, step_ms);
            let mean = f64::from(hz) * step_ms / 1e3;
            const N: u32 = 1 << 19;
            let (mut sum, mut squares, mut together) = (0.0, 0.0, [0.0; 3]);
            let seed = |epoch: u64| Dice::new(epoch.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let mut random = [0; L];
            let mut past = [[0.0; L]; 3];
            for step in 0..u64::from(N / 16) {
                if step.is_multiple_of(RANDOM_STEPS) {
                    random = std::array::from_fn(|l| random_before(step, l as u32 * 7919, 0, seed));
                }
                let mut n = [0.0; L];
                stream.add(&mut random, &mut n, &mut [0.0; L]);
                for l in 0..L {
                    assert_eq!(n[l], stream.count(random[l]));
                    sum += f64::from(n[l]);
                    squares += f64::from(n[l]).powi(2);
                    for (sum, past) in together.iter_mut().zip(past) {
                        *sum += (f64::from(n[l]) - mean) * (f64::from(past[l]) - mean);
                    }
                }
                past = [n, past[0], past[1]];
            }
            let n = f64::from(N);
            let variance = squares / n - (sum / n).powi(2);
            assert!(
                (sum / n - mean).abs() < 4.0 * (mean / n).sqrt(),
                "{hz} Hz: {} {mean}",
                sum / n
            );
            assert!((variance / mean - 1.0).abs() < 0.03, "{hz} Hz: {variance} {mean}");
            // As many come whatever came in the steps before.
            for together in together {
                assert!(
                    (together / n).abs() < 4.5 * mean / n.sqrt(),
                    "{hz} Hz: {} {mean}",
                    together / n
                );
            }
        }
    }

    #[test]
    fn a_connection_is_small() {
        assert_eq!(size_of::<Connection>(), 24);
        let c = Connection::new(1_048_575, 4095);
        assert_eq!((c.cell(), c.kind()), (1_048_575, 4095));
    }
}
