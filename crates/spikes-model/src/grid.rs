//! Many neurons and their connections computed **together**, in equal steps of time.
//!
//! [`Model`](crate::Model) takes one neuron through one event at a time, exactly, wherever in time the event is. That is
//! as right as it can be, and as slow: for each signal the processor waits for the synapse, then for the neuron, then
//! computes with single numbers. A [`Grid`] has the same equations for the same neurons, but goes in steps of, say,
//! 0.1 ms: all signals that come within a step are taken together, then all neurons. So it can fetch many connections at a
//! time and compute them 4 or 8 at once, and there is nothing to be sorted or looked for.
//!
//! What a step changes, compared with event by event:
//!
//! - **Time is rounded.** What comes within a step counts as of that step, and a neuron spikes at the beginning of one.
//!   Between steps everything decays as exactly as before. Where a sum over the signals of a step would be wrong on
//!   average, it is corrected: in the first step after the refractory period, only a part of them counts; with a reversal
//!   potential, each finds the potential as half of the others leave it; and the threshold is compared with the highest
//!   potential on the way, not with the last. So a neuron spikes as often as event by event, to a percent or two at
//!   0.1 ms. (Somewhat more is left where strong excitation and inhibition meet in every step, as in a seizure.)
//! - **Random numbers** are others (and depend only on the seed, the neuron, the connection and the step: so results don't
//!   depend on who shares a grid with whom, or where runs stop). A neuron's outside input is as many signals as come in a
//!   step.
//! - **Slow changes** of a neuron's excitability ([`crate::intrinsic`]) are made once every [`SLOW_MS`].
//! - Numbers have 24 bits, those of the slow changes 53.
//!
//! A neuron's state goes back and forth without a loss: [`Grid::give_back`] and then [`Grid::take_over`] changes nothing.
//!
//! It is for integrators with fast and slow currents, adaptation, stochastic release or short-term plasticity, and most
//! learning rules. [`why_not`] and [`why_not_synapse`] tell what it can't do.

mod kernels;

use std::collections::HashMap;

use tempo_core::{SimDuration, SimTime, fetch_ahead};

use crate::background::Background;
use crate::currents::{Current, VoltageGate, kernel};
use crate::intrinsic::Homeostasis;
use crate::modulation::Receptor;
use crate::neuron::{Model, NeuronKind, NeuronParams, NeuronState, WeightChange, rise_delay_ms};
use crate::stdp::{LearningRule, PostTrace, TripletStdp};
use crate::synapse::{Scaling, Sign, SynapseParams, WeightDecay};
use crate::synapses::Synapses;
use crate::units::{decay, duration_ms};
use kernels::{
    Arrive, AtSignal, AtSpike, Batch, CELL_BITS, Cells, Connection, Dice, Hit, L, Level, MIXED, Moment, Needs, Passing,
    Population, Sink, Spiked, Stream, Sum, random_before,
};

/// The slow changes of a neuron's excitability are made this often, in ms, or at each step if those are longer.
pub const SLOW_MS: f64 = 1.0;

/// Why neurons with these parameters and receptors can't be computed in steps of this length, if they can't.
pub fn why_not(neuron: &NeuronParams, receptors: &[Receptor], step: SimDuration) -> Option<String> {
    let step_ms = step.as_millis_f64();
    // (Spikes further apart than this can't bring two signals to a connection in the same step. A neuron with a threshold
    // of 0 mV or less has no rise time: see `rise_delay_ms`.)
    let rise_ms = if neuron.threshold_mv > 0.0 { neuron.rise_ms } else { 0.0 };
    let shortest = rise_ms + 2.0 * step_ms;
    if !matches!(neuron.kind, NeuronKind::MonostableIntegrator) {
        Some(format!("has {}s", neuron.kind.name().replace('_', " ")))
    } else if neuron.noise_mv != 0.0 {
        Some("has membrane noise".to_string())
    } else if !receptors.is_empty() {
        Some("has receptors for neuromodulators".to_string())
    } else if neuron.refractory_ms < shortest - 1e-9 {
        Some(format!(
            "has a refractory period of {} ms, and it takes {shortest} ms (the rise time and 2 steps)",
            neuron.refractory_ms
        ))
    } else if neuron.spike_mv < 0.0 {
        Some("has spikes of less than 0 mV".to_string())
    } else {
        None
    }
}

/// Why synapses with these parameters can't be, if they can't.
pub fn why_not_synapse(synapse: &SynapseParams) -> Option<&'static str> {
    if synapse.decay != WeightDecay::None {
        Some("have weights that decay")
    } else if synapse.weight_noise != 0.0 {
        Some("have weight noise")
    } else if synapse.normalize {
        Some("are normalized")
    } else {
        match synapse.learning {
            LearningRule::Alpha(_) => Some("learn by the alpha rule"),
            LearningRule::Mu(..) => Some("learn by the mu rule"),
            _ => None,
        }
    }
}

/// Connections with the same parameters, to the same population, with the same sign, are of one kind. This is what a
/// signal needs to know.
#[derive(Copy, Clone, Debug)]
struct Kind {
    /// Kinds whose signals are computed together are in one group.
    group: u32,
    /// Where in [`Grid::amplitudes`] the row is with what a receiver keeps for its learning rule.
    amplitudes: u32,
    /// What each signal changes the weight by, whatever its time.
    offset: f32,
}

/// What a kind of connection does when its receiver spikes.
#[derive(Clone, Debug)]
struct SpikeKind {
    constants: AtSpike,
    run: Spiked,
    amplitude: Amplitude,
}

/// By how much a weight grows at a spike, times its trace.
#[derive(Copy, Clone, Debug, PartialEq)]
enum Amplitude {
    Fixed(f32),
    /// By this triplet rule (its place in [`Grid::triplets`]).
    Triplet(usize),
}

/// Kinds of connections whose signals are computed together.
#[derive(Clone, Debug)]
struct Group {
    needs: Needs,
    constants: AtSignal,
    run: Arrive,
    /// Where signals go: the row of [`Cells::inputs`], and that for the charges, if they need one.
    row: usize,
    charge_row: Option<usize>,
}

/// What rows of [`Cells::inputs`] are for.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Input {
    sign: Sign,
    jumps: bool,
    /// The current they add to (its place in [`Grid::currents`]), and the charge per mV.
    current: Option<(usize, f64)>,
    /// How far they jump per mV: by way of this row, or of another that has the same signals.
    jump: f64,
}

/// How a neuron's excitability changes slowly.
#[derive(Copy, Clone, Debug, Default)]
struct Slow {
    b: f64,
    h: f64,
    rate_hz: f64,
}

/// Neurons with the same parameters.
#[derive(Clone, Debug)]
struct Members {
    /// Which parameters.
    params: usize,
    /// So many.
    count: usize,
    /// Its first block of cells.
    block: usize,
    constants: Population,
    /// The row of the adaptation current, and what a spike adds to it.
    adapts: Option<(usize, f32)>,
}

/// Connections of a neuron in a row that are of one kind.
#[derive(Copy, Clone, Debug)]
struct Stretch {
    kind: u32,
    end: u32,
}

/// A neuron that spiked in this step.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Spiker {
    /// Its number in the grid.
    pub member: u32,
    /// How long after the step's beginning its spike is (see [`rise_delay_ms`]).
    pub rise: SimDuration,
}

/// What comes to a neuron from outside the network, at some step.
#[derive(Copy, Clone, Debug, PartialEq)]
enum Outside {
    Input(f32),
    Starts { hz: f32, mv: f32 },
    Ends { hz: f32, mv: f32 },
}

/// What comes in one step.
#[derive(Clone, Debug, Default)]
struct Coming {
    /// Connections that get a signal of the usual size.
    signals: Vec<u32>,
    /// And of any other.
    others: Vec<(u32, f32)>,
    outside: Vec<(u32, Outside)>,
}

/// So many steps before now are kept apart at least. (Times are kept as steps since [`Grid::origin`] in 32 bits.)
const PAST: u64 = 1 << 30;

/// In place of the step of the last spike, for a neuron that has never fired: long enough ago for anything.
const NEVER: i32 = -(1 << 20);
/// With a step's number: random numbers for its cells (without, they are for its signals).
const FREED: u64 = 1 << 62;

/// Neurons and their incoming connections, computed together in steps (see the module docs).
#[derive(Clone, Debug)]
pub struct Grid {
    step: SimDuration,
    step_ms: f32,
    seed: u64,
    neurons: Vec<NeuronParams>,
    synapses: Vec<SynapseParams>,
    schedule: Vec<(SimTime, f64)>,
    reports: bool,
    /// How large most spikes are.
    usual_mv: f32,
    /// The size of the signals that are being told.
    mv: f32,

    /// Whether signals come at the beginning of their step indeed, as in some tests.
    on_the_dot: bool,
    /// The next step to compute.
    next: u64,
    /// Steps are counted from here.
    origin: u64,
    /// The population of each neuron (its place in [`Self::members`]).
    populations: Vec<u32>,
    members: Vec<Members>,
    kinds: Vec<Kind>,
    /// What each kind does when its receiver spikes, if anything.
    spike_kinds: Vec<Option<SpikeKind>>,
    kind_of: HashMap<(usize, usize, Sign), usize>,
    groups: Vec<Group>,
    batches: Vec<Batch>,
    inputs: Vec<Input>,
    /// The slow currents of all populations.
    currents: Vec<(f64, Option<VoltageGate>)>,
    /// The triplet rules, with their index among the network's.
    triplets: Vec<(usize, TripletStdp)>,

    /// Each neuron's cell, and each cell's neuron.
    cell_of: Vec<u32>,
    member_of: Vec<u32>,
    cells: Cells,
    /// Rows, one after the other: first whether a cell has ever fired (0 or 1), then for each triplet rule how much a signal
    /// weakens a connection right after the last spike.
    amplitudes: Vec<f32>,
    slow: Vec<Slow>,
    spikes: Vec<u64>,
    /// Traces of a cell's own spikes, for each triplet rule in turn.
    posts: Vec<PostTrace>,
    /// Added to a connection's number, it is the same random number wherever the neuron is.
    salt: Vec<u32>,
    streams: Vec<Vec<Stream>>,

    /// All connections, by receiver.
    connections: Vec<Connection>,
    /// How many there will be.
    announced: usize,
    /// Where each neuron's begin (and the last one's end).
    first: Vec<u32>,
    stretches: Vec<Stretch>,
    /// Where each neuron's stretches begin.
    first_stretch: Vec<u32>,

    coming: Vec<Coming>,
    hits: Vec<Hit>,
    spikers: Vec<Spiker>,
    changes: Vec<(u32, WeightChange)>,
}

/// One 64-bit hash after another (SplitMix64).
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 1/τ, or 0 for a time constant that means no decay.
fn fade(tau_ms: f64) -> f32 {
    if tau_ms.is_finite() && tau_ms > 0.0 {
        (1.0 / tau_ms) as f32
    } else {
        0.0
    }
}

impl Grid {
    /// An empty grid with steps of this length, for neurons and synapses with these parameters: none that
    /// [`why_not`] or [`why_not_synapse`] has anything against. `schedule` scales what is learned
    /// ([`Model::schedule`]).
    pub fn new(
        step: SimDuration,
        seed: u64,
        neurons: Vec<NeuronParams>,
        synapses: Vec<SynapseParams>,
        schedule: Vec<(SimTime, f64)>,
    ) -> Self {
        let usual_mv = neurons.first().map_or(1.0, |n| n.spike_mv as f32);
        let mut triplets: Vec<(usize, TripletStdp)> = Vec::new();
        for p in &synapses {
            if let LearningRule::Triplet(t) = p.learning
                && triplets.iter().all(|(rule, _)| *rule != usize::from(p.rule))
            {
                triplets.push((usize::from(p.rule), t));
            }
        }
        Self {
            step,
            step_ms: step.as_millis_f64() as f32,
            seed,
            neurons,
            synapses,
            schedule,
            reports: false,
            usual_mv,
            mv: usual_mv,
            on_the_dot: false,
            next: 0,
            origin: 0,
            populations: Vec::new(),
            members: Vec::new(),
            kinds: Vec::new(),
            spike_kinds: Vec::new(),
            kind_of: HashMap::new(),
            groups: Vec::new(),
            batches: Vec::new(),
            inputs: Vec::new(),
            currents: Vec::new(),
            triplets,
            cell_of: Vec::new(),
            member_of: Vec::new(),
            cells: Cells::default(),
            amplitudes: Vec::new(),
            slow: Vec::new(),
            spikes: Vec::new(),
            posts: Vec::new(),
            salt: Vec::new(),
            streams: Vec::new(),
            connections: Vec::new(),
            announced: 0,
            first: Vec::new(),
            stretches: Vec::new(),
            first_stretch: Vec::new(),
            coming: Vec::new(),
            hits: Vec::new(),
            spikers: Vec::new(),
            changes: Vec::new(),
        }
    }

    /// Whether the changes of weights are wanted ([`Self::changes`]). It takes time to collect them.
    pub fn report_changes(&mut self, wanted: bool) {
        self.reports = wanted;
    }

    /// The beginning of step `step`.
    fn time_of(&self, step: u64) -> SimTime {
        SimTime::from_start(self.step * step)
    }

    /// When the cells' states are of: the beginning of the last step. (At the beginning of the next, they first fade by a
    /// step.)
    fn as_of(&self) -> SimTime {
        self.time_of(self.next.saturating_sub(1))
    }

    // ----- taking neurons over -----

    /// Forgets all neurons, to begin afresh with step `next`: then come [`Self::announce`] for each neuron,
    /// [`Self::lay_out`], and [`Self::take_over`] for each neuron in the same order.
    pub fn clear(&mut self, next: u64) {
        self.next = next;
        self.origin = next.saturating_sub(PAST);
        self.populations.clear();
        self.members.clear();
        self.kinds.clear();
        self.kind_of.clear();
        self.groups.clear();
        self.spike_kinds.clear();
        self.batches.clear();
        // (The first row is for input from outside.)
        let outside = Input {
            sign: Sign::Excitatory,
            jumps: true,
            current: None,
            jump: 1.0,
        };
        self.inputs = vec![outside];
        self.currents.clear();
        self.cell_of.clear();
        self.stretches.clear();
        self.first_stretch.clear();
        self.connections.clear();
        self.announced = 0;
        self.first.clear();
        self.streams.clear();
        self.coming.iter_mut().for_each(|c| *c = Coming::default());
    }

    /// Tells of a neuron that will come: its parameters (`population`) and incoming connections.
    pub fn announce(&mut self, population: u32, synapses: &Synapses) {
        let params = population as usize;
        let at = match self.members.iter().position(|m| m.params == params) {
            Some(at) => at,
            None => {
                self.add_population(params);
                self.members.len() - 1
            }
        };
        self.members[at].count += 1;
        self.populations.push(at as u32);
        self.announced += synapses.len();
        for (r, run) in synapses.runs().iter().enumerate() {
            for sign in [Sign::Excitatory, Sign::Inhibitory] {
                let key = (params, run.params(), sign);
                if !self.kind_of.contains_key(&key) && synapses.has_sign(r, sign) {
                    let kind = self.kinds.len();
                    assert!(
                        kind < 1 << (32 - CELL_BITS),
                        "a grid can't have {kind} kinds of synapses"
                    );
                    self.add_kind(params, run.params(), sign);
                    self.kind_of.insert(key, kind);
                }
            }
        }
    }

    /// The place of a slow current in [`Self::currents`].
    fn current(&mut self, tau_ms: f64, gate: Option<VoltageGate>) -> usize {
        let same = |&(tau, g): &(f64, Option<VoltageGate>)| tau == tau_ms && g == gate;
        self.currents.iter().position(same).unwrap_or_else(|| {
            self.currents.push((tau_ms, gate));
            self.currents.len() - 1
        })
    }

    fn add_population(&mut self, params: usize) {
        let p = self.neurons[params].clone();
        let step_ms = f64::from(self.step_ms);
        let adapts = p.adaptation.map(|a| {
            let row = self.current(a.tau_ms, None);
            (row, (-a.amount_mv / a.tau_ms) as f32)
        });
        // A signal counts at the beginning of its step, and so does a spike: on average, a step's signals come half a step
        // before that to half a step after, and the spike when it says. Then in the first step after the refractory period,
        // only some of the signals come late enough: half of them on average, if the period is a whole number of steps. (With
        // all of them, a cell with a refractory period of 1 ms would fire up to a tenth too often at steps of 0.1 ms.)
        let steps = p.refractory_ms / step_ms;
        let refractory = steps.round();
        let first = (refractory - steps) as f32;
        let mut constants = Population {
            leak: p.leak() as f32,
            fade: decay(step_ms, p.decay_ms) as f32,
            floor: p.min_potential_mv as f32,
            reset: p.reset() as f32,
            refractory: refractory as i32,
            first,
            refractoriness: (2.0 * p.base_refractoriness / step_ms) as f32,
            threshold_fade: p.threshold_adaptation.map(|a| decay(step_ms, a.tau_ms) as f32),
            levels: Vec::new(),
            sinks: Vec::new(),
            pulled: false,
            on_the_dot: self.on_the_dot,
        };
        if let Some((row, _)) = adapts {
            constants.levels.push(self.level(&p, row));
        }
        self.members.push(Members {
            params,
            count: 0,
            block: 0,
            constants,
            adapts,
        });
    }

    /// How the current in this row flows into neurons with these parameters.
    fn level(&self, p: &NeuronParams, row: usize) -> Level {
        let (tau_ms, gate) = self.currents[row];
        let step_ms = f64::from(self.step_ms);
        let tau_m = if p.decay_ms > 0.0 { p.decay_ms } else { f64::INFINITY };
        Level {
            row,
            adds: kernel(tau_m, tau_ms, step_ms) as f32,
            fade: decay(step_ms, tau_ms) as f32,
            gate: gate.map(|g| (g.half_mv as f32, (1.0 / g.slope_mv) as f32)),
        }
    }

    /// The row for signals that do this to neurons with the parameters `params`.
    fn input(&mut self, params: usize, input: Input) -> usize {
        let row = self.inputs[1..].iter().position(|i| *i == input).map(|i| i + 1);
        let row = row.unwrap_or_else(|| {
            self.inputs.push(input);
            self.inputs.len() - 1
        });
        let at = (self.members.iter().position(|m| m.params == params)).expect("it was announced");
        if self.members[at].constants.sinks.iter().any(|s| s.row == row) {
            return row;
        }
        let p = &self.neurons[params];
        let constants = &self.members[at].constants;
        let level = input.current.map(|(current, _)| current);
        let level = level.filter(|current| constants.levels.iter().all(|l| l.row != *current));
        let level = level.map(|current| self.level(p, current));
        let sink = Sink {
            row,
            reversal: reversal(p, input.sign).map(|(e, span)| (e as f32, (1.0 / span) as f32)),
            sign: input.sign.factor() as f32,
            jumps: input.jumps,
            jump: input.jump as f32,
            current: input.current.map(|(current, per_mv)| {
                let tau_ms = self.currents[current].0;
                (current, (per_mv / tau_ms) as f32)
            }),
        };
        let constants = &mut self.members[at].constants;
        constants.pulled |= sink.reversal.is_some() && !self.on_the_dot;
        constants.sinks.push(sink);
        constants.levels.extend(level);
        row
    }

    fn add_kind(&mut self, population: usize, params: usize, sign: Sign) {
        let p = self.synapses[params].clone();
        let (lower, upper) = p.limit.bounds();
        let (lower, upper) = (lower.max(0.0), upper.min(f64::from(f32::MAX)));
        let upper_mv = upper * f64::from(self.largest_spike());
        let distance = reversal(&self.neurons[population], sign).map(|(_, span)| span);

        // Where the signals go. A single one never brings more than would carry the potential to its reversal: if one of
        // these could, their charges are added up apart, each held to that.
        const ANY: f64 = f32::MAX as f64;
        let current = p.current.map(|c| (self.current(c.tau_ms, c.gate), c.ratio));
        let (mut most, mut charge, mut most_charge, mut charge_row) = (ANY, 0.0, 0.0, None);
        let row = match current {
            None => self.input(population, input_of(sign, true, None, 1.0)),
            Some((current, None)) => {
                most = distance.unwrap_or(ANY);
                self.input(population, input_of(sign, false, Some((current, 1.0)), 0.0))
            }
            Some((current, Some(ratio))) => match distance.filter(|most| upper_mv * ratio > *most) {
                None => self.input(population, input_of(sign, true, Some((current, ratio)), 1.0)),
                Some(distance) => {
                    (charge, most_charge) = (ratio, distance);
                    let charges = input_of(sign, false, Some((current, 1.0)), 1.0 / ratio);
                    charge_row = Some(self.input(population, charges));
                    self.input(population, input_of(sign, true, None, 1.0))
                }
            },
        };

        let mut constants = AtSignal {
            facilitation_base: 0.0,
            facilitation_step: 0.0,
            facilitation_fade: 0.0,
            depletion_base: 0.0,
            depletion_step: 0.0,
            depletion_fade: 0.0,
            trace_fade: fade(p.learning.trace_time_constant_ms()),
            window: 0.0,
            window_fade: 0.0,
            growth: p.scaling.map_or(0.0, |s| fade(s.time_ms)),
            lower: lower as f32,
            upper: upper as f32,
            most: most as f32,
            charge: charge as f32,
            most_charge: most_charge as f32,
        };
        let mut passing = Passing::Always;
        if let Some(r) = p.release {
            passing = Passing::AtRandom;
            constants.facilitation_base = r.facilitation_base as f32;
            constants.facilitation_step = r.facilitation_magnitude as f32;
            constants.facilitation_fade = fade(r.facilitation_tau_ms);
            constants.depletion_base = r.depletion_base as f32;
            constants.depletion_step = r.depletion_magnitude as f32;
            constants.depletion_fade = fade(r.depletion_tau_ms);
        } else if let Some(s) = p.short_term {
            passing = Passing::InPart;
            constants.facilitation_base = s.use_base as f32;
            constants.facilitation_fade = fade(s.facilitation_tau_ms);
            constants.depletion_fade = fade(s.recovery_tau_ms);
        }
        let needs = Needs {
            passing,
            learns: !p.learning.is_none(),
            soft: matches!(p.learning, LearningRule::SoftLimit(_)),
            grows: p.scaling.is_some(),
        };

        // Learning: what a signal does, and what the receiver's spike does.
        let (mut offset, mut amplitudes, mut clears) = (0.0, 0, true);
        let mut amplitude = Amplitude::Fixed(0.0);
        match &p.learning {
            LearningRule::HardLimit(s) | LearningRule::SoftLimit(s) => {
                constants.window = -s.inhibition_amplitude as f32;
                constants.window_fade = fade(s.inhibition_period_ms);
                amplitude = Amplitude::Fixed(s.excitation_amplitude as f32);
            }
            LearningRule::Inhibitory(s) => {
                constants.window = s.learning_rate as f32;
                constants.window_fade = fade(s.time_ms);
                offset = (-s.learning_rate * s.offset()) as f32;
                amplitude = Amplitude::Fixed(s.learning_rate as f32);
            }
            LearningRule::Triplet(t) => {
                let rule = self.triplets.iter().position(|(rule, _)| *rule == usize::from(p.rule));
                let rule = rule.expect("the rule is one of the synapses'");
                constants.window = -1.0;
                constants.window_fade = fade(t.depression_ms);
                if let Some((target, window)) = t.sliding
                    && target > 0.0
                {
                    constants.window_fade += 2.0 * fade(window);
                }
                amplitudes = 1 + rule as u32;
                amplitude = Amplitude::Triplet(rule);
                clears = false;
            }
            _ => clears = false,
        }
        let spike = (needs.learns || needs.grows).then(|| SpikeKind {
            constants: AtSpike {
                trace_fade: constants.trace_fade,
                growth: constants.growth,
                scale: p.scaling.map_or(1.0, |s| Scaling::at_spike(s) as f32),
                lower: constants.lower,
                upper: constants.upper,
            },
            run: kernels::spiked_of(needs, clears),
            amplitude,
        });

        let same = |g: &Group| (g.needs, g.constants, g.row, g.charge_row) == (needs, constants, row, charge_row);
        let group = self.groups.iter().position(same).unwrap_or_else(|| {
            self.groups.push(Group {
                needs,
                constants,
                run: kernels::arrive_of(needs),
                row,
                charge_row,
            });
            self.batches.push(Batch::default());
            self.groups.len() - 1
        });
        self.spike_kinds.push(spike);
        self.kinds.push(Kind {
            group: group as u32,
            amplitudes,
            offset,
        });
    }

    /// Makes room for all neurons that were [announced](Self::announce).
    pub fn lay_out(&mut self) {
        let mut blocks = 0;
        for m in &mut self.members {
            m.block = blocks;
            blocks += m.count.div_ceil(L);
        }
        let cells = blocks * L;
        assert!(cells <= 1 << CELL_BITS, "a grid can't have {cells} neurons");
        let n = self.populations.len();
        self.cells = Cells {
            blocks,
            potential: vec![[0.0; L]; blocks],
            // (No cell fires where there is none.)
            needed: vec![[f32::INFINITY; L]; blocks],
            raised: vec![[0.0; L]; blocks],
            fired: vec![[NEVER; L]; blocks],
            last: vec![NEVER; blocks],
            levels: vec![[0.0; L]; blocks * self.currents.len()],
            inputs: vec![[Sum::default(); L]; blocks * self.inputs.len()],
            touched: vec![0; blocks * self.inputs.len()],
            key: vec![[0; L]; blocks],
            random: Vec::new(),
            drive: vec![[0; L]; blocks],
            drives: vec![0; blocks],
        };
        self.member_of = vec![u32::MAX; cells];
        self.amplitudes = vec![0.0; cells * (1 + self.triplets.len())];
        self.slow = vec![Slow::default(); cells];
        self.spikes = vec![0; cells];
        self.posts = vec![PostTrace::default(); cells * self.triplets.len()];
        self.salt = vec![0; cells];
        self.cell_of.reserve(n);
        self.connections.reserve_exact(self.announced);
        self.first.reserve(n + 1);
        self.first.push(0);
        self.first_stretch.reserve(n + 1);
        self.first_stretch.push(0);
        // (Each kind's row, from here on by its first number.)
        self.kinds.iter_mut().for_each(|k| k.amplitudes *= cells as u32);
        self.members.iter_mut().for_each(|m| m.count = 0);
    }

    /// Takes over the state of the next neuron. `id` is what its random numbers depend on.
    pub fn take_over(&mut self, id: u64, state: &NeuronState, synapses: &Synapses) {
        let member = self.cell_of.len();
        let now = self.as_of();
        let m = &mut self.members[self.populations[member] as usize];
        let params = m.params;
        let cell = m.block * L + m.count;
        m.count += 1;
        self.cell_of.push(cell as u32);
        self.member_of[cell] = member as u32;

        // Its own state, brought up to the last step if it isn't.
        let brought = (state.last_event != now).then(|| {
            let mut state = state.clone();
            Model::new(&self.neurons[params], &self.synapses).bring_to(&mut state, now);
            state
        });
        let state = brought.as_ref().unwrap_or(state);
        let (b, l) = (cell / L, cell % L);
        self.cells.potential[b][l] = state.u as f32;
        self.cells.raised[b][l] = state.theta as f32;
        self.slow[cell] = Slow {
            b: state.b,
            h: state.h,
            rate_hz: state.rate_hz,
        };
        self.need(cell, params);
        self.spikes[cell] = state.spikes;
        if let Some(at) = state.last_fire {
            let at = self.steps_since_origin(at);
            self.cells.fired[b][l] = at;
            self.cells.last[b] = self.cells.last[b].max(at);
            self.amplitudes[cell] = 1.0;
        }
        for current in &state.currents {
            let same = |&(tau, gate): &(f64, Option<VoltageGate>)| tau == current.tau_ms && gate == current.gate;
            // (Without such synapses any more, there is nowhere for it to go.)
            if let Some(row) = self.currents.iter().position(same) {
                self.cells.levels[row * self.cells.blocks + b][l] = current.level as f32;
            }
        }
        for rule in 0..self.triplets.len() {
            let trace = state.post.get(self.triplets[rule].0).copied().unwrap_or_default();
            self.posts[cell * self.triplets.len() + rule] = trace;
            self.keep_post(cell, rule);
        }
        let random = mix(self.seed ^ mix(id));
        self.cells.key[b][l] = (random >> 32) as u32;
        let first = self.first[member];
        self.salt[cell] = (random as u32).wrapping_sub(first);
        let streams = state.background.streams();
        let streams: Vec<(f32, f32)> = streams.collect();
        self.set_streams(cell, &streams, self.next);

        // Its connections.
        let mut stretch: Option<Stretch> = None;
        for (r, run) in synapses.runs().iter().enumerate() {
            let of = |sign| self.kind_of.get(&(params, run.params(), sign)).copied();
            let kinds = [of(Sign::Excitatory), of(Sign::Inhibitory)];
            for i in synapses.numbers(r) {
                let s = synapses.load(run.slot(i));
                let kind = kinds[usize::from(s.sign == Sign::Inhibitory)].expect("it was announced");
                self.connections.push(Connection {
                    weight: s.weight,
                    last: self.steps_since_origin(s.last),
                    facilitation: s.facilitation,
                    depletion: s.depletion,
                    trace: s.trace[0],
                    ..Connection::new(cell as u32, kind)
                });
                let end = u32::try_from(self.connections.len()).expect("fewer than 2³² connections in a grid");
                match &mut stretch {
                    Some(own) if own.kind as usize == kind => own.end = end,
                    _ => {
                        let kind = kind as u32;
                        self.stretches.extend(stretch.replace(Stretch { kind, end }));
                    }
                }
            }
        }
        self.stretches.extend(stretch);
        self.first.push(self.connections.len() as u32);
        self.first_stretch.push(self.stretches.len() as u32);
    }

    /// The step `at` is in, as steps since the origin.
    fn steps_since_origin(&self, at: SimTime) -> i32 {
        let step = at.as_nanos() / self.step.as_nanos();
        step.saturating_sub(self.origin) as i32
    }

    /// The beginning of a step that is counted from the origin.
    fn since_origin(&self, step: i32) -> SimTime {
        self.time_of(self.origin + step.max(0) as u64)
    }

    /// Sets a cell's threshold after a slow change.
    fn need(&mut self, cell: usize, params: usize) {
        let slow = &self.slow[cell];
        self.cells.needed[cell / L][cell % L] = (self.neurons[params].threshold_mv - slow.b - slow.h) as f32;
    }

    /// Notes how much signals weaken a cell's connections by a triplet rule, after a change of its trace.
    fn keep_post(&mut self, cell: usize, rule: usize) {
        let trace = self.posts[cell * self.triplets.len() + rule];
        let t = &self.triplets[rule].1;
        let scale = match t.sliding {
            Some((target, _)) if target > 0.0 => (trace.rate_hz / target).powi(2),
            _ => 1.0,
        };
        self.amplitudes[(1 + rule) * self.salt.len() + cell] = (t.depression * scale * trace.o1) as f32;
    }

    /// Has a cell get these random signals (Hz and mV each) from this step on.
    fn set_streams(&mut self, cell: usize, streams: &[(f32, f32)], step: u64) {
        let key = self.cells.key[cell / L][cell % L];
        for stream in 0..streams.len() {
            let random = random_before(step, key, stream, |epoch| self.dice(!epoch));
            self.cells.set_random(stream, cell, random);
        }
        let same = |own: &Vec<Stream>| own.iter().map(|s| (s.hz, s.mv)).eq(streams.iter().copied());
        let drive = if streams.is_empty() {
            0
        } else {
            let at = self.streams.iter().position(same).unwrap_or_else(|| {
                let step_ms = f64::from(self.step_ms);
                let streams = streams.iter().map(|&(hz, mv)| Stream::new(hz, mv, step_ms));
                self.streams.push(streams.collect());
                self.streams.len() - 1
            });
            let drive = u16::try_from(at + 1).ok().filter(|&d| d != MIXED);
            drive.expect("fewer than 65,534 kinds of random input in a grid")
        };
        let b = cell / L;
        self.cells.drive[b][cell % L] = drive;
        // (Where there is no cell, anything will do.)
        let mut own = (0..L).filter(|l| self.member_of[b * L + l] != u32::MAX);
        let all = own.all(|l| self.cells.drive[b][l] == drive);
        self.cells.drives[b] = if all { drive } else { MIXED };
    }

    /// Random numbers for this purpose.
    fn dice(&self, what: u64) -> Dice {
        Dice::new(mix(self.seed ^ mix(what)))
    }

    /// The random signals (Hz and mV each) that a cell gets.
    fn streams_of(&self, cell: usize) -> Vec<(f32, f32)> {
        let drive = usize::from(self.cells.drive[cell / L][cell % L]);
        let streams = drive.checked_sub(1).map(|d| &self.streams[d]);
        streams.into_iter().flatten().map(|s| (s.hz, s.mv)).collect()
    }

    /// Gives back the state of a neuron, as of the last step: nothing more happens to it before the next begins.
    pub fn give_back(&self, member: u32, state: &mut NeuronState, synapses: &mut Synapses) {
        let cell = self.cell_of[member as usize] as usize;
        let params = self.members[self.populations[member as usize] as usize].params;
        let now = self.as_of();
        let (b, l) = (cell / L, cell % L);
        state.u = f64::from(self.cells.potential[b][l]);
        state.theta = f64::from(self.cells.raised[b][l]);
        let slow = self.slow[cell];
        (state.b, state.h, state.rate_hz) = (slow.b, slow.h, slow.rate_hz);
        state.last_event = now;
        state.spikes = self.spikes[cell];
        state.last_fire = (self.amplitudes[cell] > 0.0).then(|| self.since_origin(self.cells.fired[b][l]));
        state.currents.clear();
        for (row, &(tau_ms, gate)) in self.currents.iter().enumerate() {
            let level = f64::from(self.cells.levels[row * self.cells.blocks + b][l]);
            if level != 0.0 {
                state.currents.push(Current { tau_ms, level, gate });
            }
        }
        for (rule, &(index, _)) in self.triplets.iter().enumerate() {
            if state.post.len() <= index {
                state.post.resize(index + 1, PostTrace::default());
            }
            state.post[index] = self.posts[cell * self.triplets.len() + rule];
        }
        state.background = Background::default();
        for (i, (hz, mv)) in (1..).zip(self.streams_of(cell)) {
            let random = mix(self.seed ^ mix(u64::from(self.cells.key[b][l]) ^ self.next << 32) ^ mix(i));
            state.background.start(hz, mv, self.time_of(self.next), random);
        }
        Model::new(&self.neurons[params], &self.synapses).begin_background(state, now);

        let first = self.first[member as usize];
        for r in 0..synapses.runs().len() {
            let run = synapses.runs()[r];
            for i in synapses.numbers(r) {
                let c = &self.connections[(first + i) as usize];
                let slot = run.slot(i);
                let mut s = synapses.load(slot);
                if slot.is_only_a_weight() && s.weight == c.weight {
                    continue;
                }
                s.weight = c.weight;
                s.last = self.since_origin(c.last);
                (s.facilitation, s.depletion) = (c.facilitation, c.depletion);
                s.trace[0] = c.trace;
                s.count = u32::from(c.trace != 0.0);
                synapses.store(slot, &s);
            }
        }
    }

    /// The potential of a neuron after the last step, in mV.
    pub fn potential(&self, member: u32) -> f64 {
        let cell = self.cell_of[member as usize] as usize;
        f64::from(self.cells.potential[cell / L][cell % L])
    }

    /// It has to begin afresh ([`Self::clear`]) before this step.
    pub fn lasts_until(&self) -> u64 {
        self.origin + (1 << 31) - (1 << 21)
    }

    /// The memory it takes, in bytes.
    pub fn memory_bytes(&self) -> usize {
        fn of<T>(items: &Vec<T>) -> usize {
            items.capacity() * size_of::<T>()
        }
        let c = &self.cells;
        let cells = [&c.potential, &c.needed, &c.raised, &c.levels]
            .map(of)
            .iter()
            .sum::<usize>()
            + of(&c.fired)
            + of(&c.last)
            + of(&c.inputs)
            + of(&c.touched)
            + of(&c.key)
            + of(&c.random)
            + of(&c.drive)
            + of(&c.drives);
        let coming = |c: &Coming| of(&c.signals) + of(&c.others) + of(&c.outside);
        cells
            + [
                &self.populations,
                &self.cell_of,
                &self.member_of,
                &self.salt,
                &self.first,
                &self.first_stretch,
            ]
            .map(of)
            .iter()
            .sum::<usize>()
            + of(&self.connections)
            + of(&self.stretches)
            + of(&self.amplitudes)
            + of(&self.slow)
            + of(&self.spikes)
            + of(&self.posts)
            + self.coming.iter().map(coming).sum::<usize>()
    }

    // ----- what comes -----

    /// The signals after this are of spikes of `mv`.
    #[inline(always)]
    pub fn send(&mut self, mv: f32) {
        self.mv = mv;
    }

    fn coming(&mut self, ahead: u32) -> &mut Coming {
        let at = ahead as usize;
        if self.coming.len() <= at {
            self.coming.resize_with(at + 1, Coming::default);
        }
        &mut self.coming[at]
    }

    /// A signal reaches a neuron's connection with this number, `ahead` steps after the next. In no order.
    #[inline(always)]
    pub fn signal(&mut self, member: u32, synapse: u32, ahead: u32) {
        let connection = self.first[member as usize] + synapse;
        if let Some(coming) = self.coming.get_mut(ahead as usize)
            && self.mv == self.usual_mv
        {
            coming.signals.push(connection);
        } else {
            self.odd_signal(connection, ahead);
        }
    }

    #[cold]
    fn odd_signal(&mut self, connection: u32, ahead: u32) {
        let mv = self.mv;
        self.coming(ahead).others.push((connection, mv));
    }

    /// Input of `mv` from outside the network reaches a neuron, `ahead` steps after the next.
    pub fn input_from_outside(&mut self, member: u32, ahead: u32, mv: f32) {
        self.coming(ahead).outside.push((member, Outside::Input(mv)));
    }

    /// A neuron gets random signals of `mv` from then on, at `hz` on average.
    pub fn start_background(&mut self, member: u32, ahead: u32, hz: f32, mv: f32) {
        self.coming(ahead).outside.push((member, Outside::Starts { hz, mv }));
    }

    /// It gets them no longer.
    pub fn end_background(&mut self, member: u32, ahead: u32, hz: f32, mv: f32) {
        self.coming(ahead).outside.push((member, Outside::Ends { hz, mv }));
    }

    // ----- computing -----

    /// Computes the next step, the `ahead`th since signals were last told. Returns the neurons that spiked, by their
    /// numbers.
    pub fn step(&mut self, ahead: usize) -> &[Spiker] {
        let step = self.next;
        let now = (step - self.origin) as i32;
        self.next += 1;
        self.changes.clear();
        let mut coming = self.coming.get_mut(ahead).map(std::mem::take).unwrap_or_default();
        self.take_outside(&mut coming.outside, step);
        let plasticity = if self.schedule.is_empty() {
            1.0
        } else {
            let model = Model::new(&self.neurons[0], &self.synapses).with_schedule(&self.schedule);
            model.scheduled_gain(self.time_of(step)) as f32
        };
        self.arrive(&coming.signals, &coming.others, now, self.dice(step), plasticity);
        coming.signals.clear();
        coming.others.clear();
        if let Some(own) = self.coming.get_mut(ahead) {
            *own = coming; // (to be filled again)
        }
        self.change_slowly(step);
        if step.is_multiple_of(kernels::TIDY_STEPS) {
            self.cells.tidy();
        }
        if step.is_multiple_of(kernels::RANDOM_STEPS) {
            self.begin_random_numbers(step);
        }
        let moment = Moment {
            now,
            dice: self.dice(FREED | step),
            streams: &self.streams,
        };
        for m in &self.members {
            let blocks = m.block..m.block + m.count.div_ceil(L);
            kernels::step(&m.constants, blocks, moment, &mut self.cells, &mut self.hits);
        }
        self.spikers.clear();
        let hits = std::mem::take(&mut self.hits);
        for hit in &hits {
            self.fire(hit, now, plasticity);
        }
        self.hits = hits;
        self.hits.clear();
        self.spikers.sort_unstable_by_key(|s| s.member);
        // (A weight can change twice in a step: with a signal, and then with the spike. In this order.)
        self.changes.sort_by_key(|(member, change)| (*member, change.synapse));
        &self.spikers
    }

    /// The weights that changed in the last step, by receiver, if they are [wanted](Self::report_changes).
    pub fn changes(&self) -> &[(u32, WeightChange)] {
        &self.changes
    }

    /// The random numbers of all streams start afresh.
    fn begin_random_numbers(&mut self, step: u64) {
        let dice = self.dice(!(step / kernels::RANDOM_STEPS));
        for (at, random) in self.cells.random.iter_mut().enumerate() {
            let (stream, b) = (at / self.cells.blocks, at % self.cells.blocks);
            for (random, &key) in random.iter_mut().zip(&self.cells.key[b]) {
                *random = random_before(step, key, stream, |_| dice);
            }
        }
    }

    /// Takes what comes from outside in this step.
    fn take_outside(&mut self, coming: &mut Vec<(u32, Outside)>, step: u64) {
        for (member, what) in coming.drain(..) {
            let cell = self.cell_of[member as usize] as usize;
            match what {
                Outside::Input(mv) => {
                    self.cells.touched[cell / L] = 1;
                    let units = (f64::from(mv) * f64::from(kernels::UNITS)).round() as i32;
                    self.cells.inputs[cell / L][cell % L].add_units(units);
                }
                Outside::Starts { hz, mv } => {
                    let mut streams = self.streams_of(cell);
                    streams.push((hz, mv));
                    self.set_streams(cell, &streams, step);
                }
                Outside::Ends { hz, mv } => {
                    let mut streams = self.streams_of(cell);
                    if let Some(i) = streams.iter().position(|s| *s == (hz, mv)) {
                        streams.remove(i);
                    }
                    self.set_streams(cell, &streams, step);
                }
            }
        }
    }

    /// The step's signals arrive at their connections, and go on to the cells.
    fn arrive(&mut self, signals: &[u32], others: &[(u32, f32)], now: i32, dice: Dice, plasticity: f32) {
        // (So far ahead that memory has time to answer, and what has come is still in the cache.)
        const AHEAD: usize = 2 * L;
        let usual = self.usual_mv;
        for (i, &c) in signals.iter().enumerate() {
            if let Some(&next) = signals.get(i + AHEAD) {
                fetch_ahead(&self.connections[next as usize]);
            }
            self.arrive_at(c, usual, now, dice, plasticity);
        }
        for &(c, mv) in others {
            self.arrive_at(c, mv, now, dice, plasticity);
        }
        for group in 0..self.groups.len() {
            if self.batches[group].n > 0 {
                self.compute(group, now, dice, plasticity);
            }
        }
    }

    /// Adds a signal to the batch of its connection's group, which is computed when it is full.
    #[inline(always)]
    fn arrive_at(&mut self, number: u32, mv: f32, now: i32, dice: Dice, plasticity: f32) {
        let c = &self.connections[number as usize];
        let kind = self.kinds[c.kind()];
        let batch = &mut self.batches[kind.group as usize];
        let (l, cell) = (batch.n % L, c.cell());
        batch.connection[l] = number;
        batch.cell[l] = cell as u32;
        batch.key[l] = self.salt[cell].wrapping_add(number);
        batch.mv[l] = mv;
        batch.weight[l] = c.weight;
        batch.ms[l] = (now - c.last) as f32 * self.step_ms;
        batch.facilitation[l] = c.facilitation;
        batch.depletion[l] = c.depletion;
        batch.trace[l] = c.trace;
        batch.since_ms[l] = (now - self.cells.fired.as_flattened()[cell]) as f32 * self.step_ms;
        batch.amplitude[l] = self.amplitudes[kind.amplitudes as usize + cell];
        batch.offset[l] = kind.offset;
        batch.n = l + 1;
        if batch.n == L {
            self.compute(kind.group as usize, now, dice, plasticity);
        }
    }

    /// Computes a batch of signals.
    fn compute(&mut self, group: usize, now: i32, dice: Dice, plasticity: f32) {
        let g = &self.groups[group];
        let batch = &mut self.batches[group];
        (g.run)(&g.constants, dice, plasticity, batch);
        let blocks = self.cells.blocks;
        let inputs = &mut self.cells.inputs;
        let touched = &mut self.cells.touched;
        let (values, charges) = (g.row * blocks, g.charge_row.map(|r| r * blocks));
        for l in 0..batch.n % (L + 1) {
            let (number, cell) = (batch.connection[l], batch.cell[l] as usize);
            let c = &mut self.connections[number as usize];
            if self.reports && c.weight != batch.weight[l] {
                let member = self.member_of[cell];
                let change = WeightChange {
                    synapse: number - self.first[member as usize],
                    before: c.weight,
                    after: batch.weight[l],
                };
                self.changes.push((member, change));
            }
            c.weight = batch.weight[l];
            c.last = now;
            c.facilitation = batch.facilitation[l];
            c.depletion = batch.depletion[l];
            c.trace = batch.trace[l];
            if batch.value[l] == 0.0 {
                continue; // (it failed)
            }
            let block = cell / L;
            inputs[values + block][cell % L].add(batch.value[l]);
            touched[values + block] = 1;
            if let Some(charges) = charges {
                inputs[charges + block][cell % L].add(batch.charge[l]);
                touched[charges + block] = 1;
            }
        }
        batch.n = 0;
    }

    /// Homeostasis and the like, once every [`SLOW_MS`].
    fn change_slowly(&mut self, step: u64) {
        let every = ((SLOW_MS / f64::from(self.step_ms)).round() as u64).max(1);
        if !step.is_multiple_of(every) {
            return;
        }
        let ms = every as f64 * f64::from(self.step_ms);
        for m in &self.members {
            let p = &self.neurons[m.params];
            let Some(h) = p.intrinsic.homeostasis else {
                if p.intrinsic.learning_mv != 0.0 {
                    let fade = decay(ms, p.intrinsic.decay_ms);
                    for cell in m.block * L..m.block * L + m.count {
                        let slow = &mut self.slow[cell];
                        slow.b *= fade;
                        self.cells.needed[cell / L][cell % L] = (p.threshold_mv - slow.b - slow.h) as f32;
                    }
                }
                continue;
            };
            let over = Regulation::over(&p.intrinsic, &h, ms);
            for cell in m.block * L..m.block * L + m.count {
                let slow = &mut self.slow[cell];
                slow.b *= over.fade;
                slow.h = (slow.h * over.fade + over.target - slow.rate_hz * over.per_hz).clamp(h.min_mv, h.max_mv);
                slow.rate_hz *= over.rate_fade;
                self.cells.needed[cell / L][cell % L] = (p.threshold_mv - slow.b - slow.h) as f32;
            }
        }
    }

    /// A cell spikes: see [`crate::Model`].
    fn fire(&mut self, hit: &Hit, now: i32, plasticity: f32) {
        let cell = hit.cell as usize;
        let member = self.member_of[cell] as usize;
        let population = self.populations[member] as usize;
        let params = self.members[population].params;
        let (b, l) = (cell / L, cell % L);
        let since = (self.amplitudes[cell] > 0.0).then(|| now - self.cells.fired[b][l]);
        let since_ms = f64::from(since.unwrap_or(0)) * f64::from(self.step_ms);
        let rules = self.triplets.len();
        for (trace, (_, rule)) in self.posts[cell * rules..][..rules].iter_mut().zip(&self.triplets) {
            *trace = rule.decayed(*trace, since_ms);
        }

        // Its incoming connections.
        let mut start = self.first[member] as usize;
        let stretches = self.first_stretch[member] as usize..self.first_stretch[member + 1] as usize;
        for stretch in &self.stretches[stretches] {
            let end = stretch.end as usize;
            if let Some(spike) = &self.spike_kinds[stretch.kind as usize] {
                let amplitude = match spike.amplitude {
                    Amplitude::Fixed(amplitude) => amplitude,
                    Amplitude::Triplet(rule) => self.triplets[rule].1.amplitude(self.posts[cell * rules + rule]) as f32,
                };
                let own = &mut self.connections[start..end];
                let before: Vec<f32> = if self.reports {
                    own.iter().map(|c| c.weight).collect()
                } else {
                    Vec::new()
                };
                (spike.run)(&spike.constants, amplitude * plasticity, now, self.step_ms, own);
                for (i, (before, c)) in (start as u32..).zip(before.into_iter().zip(own)) {
                    if before != c.weight {
                        let change = WeightChange {
                            synapse: i - self.first[member],
                            before,
                            after: c.weight,
                        };
                        self.changes.push((member as u32, change));
                    }
                }
            }
            start = end;
        }

        // The cell itself.
        for rule in 0..rules {
            let trace = &mut self.posts[cell * rules + rule];
            *trace = self.triplets[rule].1.spiked(*trace);
            self.keep_post(cell, rule);
        }
        let p = &self.neurons[params];
        if let Some((row, level)) = self.members[population].adapts {
            self.cells.levels[row * self.cells.blocks + b][l] += level;
        }
        if let Some(a) = p.threshold_adaptation {
            self.cells.raised[b][l] += a.amount_mv as f32;
        }
        let threshold = f64::from(hit.needed);
        let slow = &mut self.slow[cell];
        p.intrinsic.on_spike(&mut slow.b, &mut slow.h, &mut slow.rate_hz);
        let rise = if p.rise_ms > 0.0 {
            // (As much as it takes less than the threshold, the potential counts as higher.)
            let raised = p.threshold_mv - threshold;
            let (before, after) = (f64::from(hit.before) + raised, f64::from(hit.after) + raised);
            duration_ms(rise_delay_ms(before, after, p.threshold_mv, p.rise_ms))
        } else {
            SimDuration::ZERO
        };
        self.cells.potential[b][l] = p.reset() as f32;
        self.cells.fired[b][l] = now;
        self.cells.last[b] = now;
        self.amplitudes[cell] = 1.0;
        self.spikes[cell] += 1;
        self.need(cell, params);
        self.spikers.push(Spiker {
            member: member as u32,
            rise,
        });
    }

    /// The largest spikes that come, in mV.
    fn largest_spike(&self) -> f32 {
        self.neurons.iter().map(|n| n.spike_mv as f32).fold(0.0, f32::max)
    }
}

/// See [`Input`].
fn input_of(sign: Sign, jumps: bool, current: Option<(usize, f64)>, jump: f64) -> Input {
    Input {
        sign,
        jumps,
        current,
        jump,
    }
}

/// The potential that signals of this sign pull toward, and how far from the leak reversal it is. (See
/// [`NeuronParams::synaptic_jump`].)
fn reversal(p: &NeuronParams, sign: Sign) -> Option<(f64, f64)> {
    let e = match sign {
        Sign::Excitatory => p.excitatory_reversal_mv,
        Sign::Inhibitory => p.inhibitory_reversal_mv,
    }?;
    let span = e - p.leak();
    (span != 0.0 && span.signum() == sign.factor()).then_some((e, span.abs()))
}

/// What [`crate::IntrinsicParams::advance`] does over a fixed time.
struct Regulation {
    fade: f64,
    rate_fade: f64,
    /// Added to the homeostatic offset, and taken from it for each Hz of the estimated rate.
    target: f64,
    per_hz: f64,
}

impl Regulation {
    fn over(p: &crate::IntrinsicParams, h: &Homeostasis, ms: f64) -> Self {
        // (It is linear in the estimate: two points are enough to know it all.)
        let free = Homeostasis {
            min_mv: f64::NEG_INFINITY,
            max_mv: f64::INFINITY,
            ..*h
        };
        let p = crate::IntrinsicParams {
            homeostasis: Some(free),
            ..*p
        };
        let after = |rate: f64| {
            let (mut b, mut offset, mut rate) = (1.0, 0.0, rate);
            p.advance(&mut b, &mut offset, &mut rate, ms);
            (b, offset, rate)
        };
        let ((fade, target, _), (_, with, rate_fade)) = (after(0.0), after(1.0));
        Self {
            fade,
            rate_fade,
            target,
            per_hz: target - with,
        }
    }
}

#[cfg(test)]
mod tests;
