//! **Prototype** (phase 4 of the plan for a billion neurons): runs a network neuron by neuron instead of event by
//! event.
//!
//! No spike reaches another neuron sooner than the network's shortest delay. So time is cut into windows of that
//! length: at a window's start, everything that arrives in it is known. Each neuron then handles all its events of the
//! window, in the same order and at the same exact times as in the event queue of `tempo-runtime`. Its results are the
//! same, but its memory is fetched once per window, there is no queue, and what the next neurons need is fetched ahead.
//!
//! One case is left out: a slow current that carries a neuron over its threshold in the very nanosecond in which a
//! signal arrives. The event queue goes by the sender's ID then; here the signal's synapse is brought up to date first.
//!
//! Not for use yet: one thread, no modulators, no inputs except what neurons draw themselves.

use rand::RngExt;
use spikes_model::{Input, Model, NeuronState, Synapse, Wakeup};
use spikes_network::{Event, Network, NetworkParams, NeuronActor, Runtime};
use std::sync::Arc;
use tempo_runtime::{ActorId, ActorRng, SimDuration, SimTime};

/// So many signals ahead, their synapses are fetched from memory.
const AHEAD: usize = 24;

/// Has the processor fetch `items[i]` from memory while it goes on.
#[inline(always)]
#[allow(unsafe_code)]
fn fetch<T>(items: &[T], i: usize) {
    let Some(item) = items.get(i) else { return };
    let start = std::ptr::from_ref(item).cast::<i8>();
    // (It may lie across two lines.)
    let end = start.wrapping_add(size_of::<T>() - 1);
    // SAFETY: fetching ahead reads nothing, and any address is allowed.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
        _mm_prefetch::<_MM_HINT_T0>(start);
        _mm_prefetch::<_MM_HINT_T0>(end);
    }
    // SAFETY: as above.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!("prfm pldl1keep, [{}]", in(reg) start, options(nostack, preserves_flags));
        std::arch::asm!("prfm pldl1keep, [{}]", in(reg) end, options(nostack, preserves_flags));
    }
}

/// When a neuron is to be woken, after an event at `now`.
#[inline]
fn next_wake(before: SimTime, now: SimTime, wakeup: Wakeup) -> SimTime {
    match wakeup {
        Wakeup::Keep => before,
        Wakeup::Cancel => SimTime::MAX,
        Wakeup::In(delay) => now + delay,
    }
}

/// A connection, stored with its sender.
#[derive(Copy, Clone, Debug)]
struct Out {
    /// The receiving neuron.
    target: u32,
    /// The receiver's synapse, counted over all neurons.
    synapse: u32,
    delay_ns: u32,
}

/// A signal on its way.
#[derive(Copy, Clone, Debug, Default)]
struct Signal {
    /// When it arrives, in ns since its window's start.
    at: u32,
    target: u32,
    synapse: u32,
}

/// What a run did.
#[derive(Copy, Clone, Debug, Default)]
pub struct Counts {
    /// Signals that arrived at a synapse.
    pub signals: u64,
    /// Those the synapse released.
    pub released: u64,
    /// Wake-ups.
    pub wakeups: u64,
}

/// When a spike left its neuron, and which that was.
pub type Spike = (SimTime, u32);

/// How a run differs from the same run event by event.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    /// Its spikes.
    pub spikes: usize,
    /// The first spike that isn't in both, there and here.
    pub first_different: Option<[Option<Spike>; 2]>,
    /// How many synapses differ, in anything.
    pub synapses: usize,
    /// How many neurons differ, in anything.
    pub neurons: usize,
}

impl Comparison {
    /// Whether the two are the same.
    pub fn same(&self) -> bool {
        self.first_different.is_none() && self.synapses + self.neurons == 0
    }
}

/// A network to run neuron by neuron.
#[derive(Debug)]
pub struct Sweep {
    params: Arc<NetworkParams>,
    ids: Vec<ActorId>,
    populations: Vec<u32>,
    /// Each neuron's state, its random numbers, and when it asked to be woken.
    states: Vec<NeuronState>,
    rngs: Vec<ActorRng>,
    wakes: Vec<SimTime>,
    /// All neurons' synapses, one neuron after the other.
    synapses: Vec<Synapse>,
    /// Where each neuron's synapses start (and the last one's end).
    starts: Vec<u32>,
    pre: Vec<u32>,
    outs: Vec<Out>,
    out_starts: Vec<u32>,
    window: SimDuration,
    /// A spike's size in mV, if it is the same for all neurons.
    mv: Option<f32>,
    /// Signals on their way, by the window they arrive in (its number modulo the length).
    coming: Vec<Vec<Signal>>,
    sorted: Vec<Signal>,
    now: SimTime,
    /// The spikes so far.
    pub spikes: Vec<Spike>,
    /// What was done so far.
    pub counts: Counts,
}

impl Sweep {
    /// Takes over a network that has just been built, with random input of (hz, mV) that each neuron draws itself.
    ///
    /// # Panics
    /// If the network has what the prototype can't do.
    pub fn new(rt: &mut Runtime, net: &Network, background: impl Fn(u32) -> Option<(f32, f32)>) -> Self {
        let n = net.neurons.len();
        assert!(net.params.modulators.is_empty(), "no modulators");
        let ids: Vec<ActorId> = net.neurons.iter().map(|r| r.id()).collect();
        let (mut states, mut rngs, mut populations) = (Vec::new(), Vec::new(), Vec::new());
        let (mut synapses, mut starts, mut pre) = (Vec::new(), vec![0u32], Vec::new());
        for &id in &ids {
            rngs.push(rt.actor_rng(id).expect("lives here"));
            let actor = rt.actor::<NeuronActor>(id).expect("a neuron");
            states.push(actor.state.clone());
            populations.push(actor.population);
            synapses.extend(actor.synapses.iter().cloned());
            pre.extend(actor.pre.iter().map(|&p| net.index(p).expect("a neuron")));
            starts.push(u32::try_from(synapses.len()).expect("fewer than 2³² synapses"));
        }
        let (mut outs, mut out_starts) = (Vec::with_capacity(synapses.len()), vec![0u32]);
        for &route in &net.routes {
            outs.extend(rt.route_edges(route).into_iter().map(|e| {
                let target = net.index(e.target).expect("a neuron");
                Out {
                    target,
                    synapse: starts[target as usize] + e.edge.0,
                    delay_ns: u32::try_from(e.delay.as_nanos()).expect("a short delay"),
                }
            }));
            out_starts.push(outs.len() as u32);
        }
        let shortest = outs.iter().map(|o| o.delay_ns).min().unwrap_or(1_000_000);
        let longest = outs.iter().map(|o| o.delay_ns).max().unwrap_or(1_000_000);
        // (A spike leaves up to a rise time after its event.)
        let rise = net.params.neurons.iter().map(|p| p.rise_ms).fold(0.0, f64::max) * 1e6;
        let windows = (f64::from(longest) + rise) / f64::from(shortest);
        assert!(shortest > 0 && windows < 1e5, "the shortest delay is too short");
        let mut sweep = Self {
            params: Arc::clone(&net.params),
            ids,
            populations,
            states,
            rngs,
            wakes: vec![SimTime::MAX; n],
            synapses,
            starts,
            pre,
            outs,
            out_starts,
            window: SimDuration::from_nanos(u64::from(shortest)),
            mv: {
                let mut sizes = net.params.neurons.iter().map(|p| p.spike_mv as f32);
                let first = sizes.next();
                first.filter(|&mv| sizes.all(|other| other == mv))
            },
            coming: vec![Vec::new(); windows as usize + 3],
            sorted: Vec::new(),
            now: SimTime::ZERO,
            spikes: Vec::new(),
            counts: Counts::default(),
        };
        let mut changes = Vec::new();
        for i in 0..n {
            let Some((hz, mv)) = background(i as u32) else { continue };
            let seed = sweep.rngs[i].random();
            let neuron = &sweep.params.neurons[sweep.populations[i] as usize];
            assert!(
                Model::draws_background(neuron, &[]),
                "neuron {i} can't draw its own input"
            );
            Model::new(neuron, &sweep.params.synapses).on_background(
                &mut sweep.states[i],
                &mut [],
                SimTime::ZERO,
                |own| own.start(hz, mv, SimTime::ZERO, seed),
                &mut sweep.rngs[i],
                &mut changes,
            );
        }
        sweep
    }

    /// Runs the same network event by event until `end`, where this one has got to, and compares every spike, every
    /// synapse and every neuron.
    ///
    /// # Panics
    /// If the network isn't the one this was made from.
    pub fn compare(&self, rt: &mut Runtime, net: &Network) -> Comparison {
        rt.buffer_events();
        rt.run_until(self.now);
        let index = |id| net.index(id).expect("a neuron");
        let mut spikes: Vec<Spike> = rt
            .take_events()
            .into_iter()
            .filter_map(|e| match e.event {
                Event::Spike { at } => Some((at, index(e.src))),
                _ => None,
            })
            .collect();
        spikes.sort_unstable();
        let mut mine = self.spikes.clone();
        mine.sort_unstable();
        let first = (0..spikes.len().max(mine.len())).find(|&k| spikes.get(k) != mine.get(k));
        let (mut synapses, mut neurons) = (0, 0);
        for (i, &id) in self.ids.iter().enumerate() {
            let actor = rt.actor::<NeuronActor>(id).expect("a neuron");
            let own = &self.synapses[self.starts[i] as usize..self.starts[i + 1] as usize];
            synapses += own.iter().zip(&actor.synapses).filter(|(a, b)| a != b).count();
            neurons += usize::from(self.up_to_date(i, &self.states[i]) != self.up_to_date(i, &actor.state));
        }
        Comparison {
            spikes: spikes.len(),
            first_different: first.map(|k| [spikes.get(k).copied(), mine.get(k).copied()]),
            synapses,
            neurons,
        }
    }

    /// Neuron `i`'s state, taken through its own random input up to now.
    fn up_to_date(&self, i: usize, state: &NeuronState) -> NeuronState {
        let mut state = state.clone();
        if state.background.is_empty() {
            return state;
        }
        let model = self.model(&self.params, i);
        let spike = model.run_background(
            &mut state,
            &mut [],
            self.now,
            &mut self.rngs[i].clone(),
            &mut Vec::new(),
        );
        assert!(spike.is_none(), "it is past its spikes");
        // (How far it looked ahead, and the potential when last looked at, are not part of its course.)
        state.background = state.background.without_look();
        state.u = 0.0;
        state
    }

    /// How neuron `i` works.
    #[inline]
    fn model<'a>(&self, params: &'a NetworkParams, i: usize) -> Model<'a> {
        Model {
            wakes: false,
            ..Model::new(&params.neurons[self.populations[i] as usize], &params.synapses)
                .with_schedule(&params.plasticity_schedule)
        }
    }

    /// How many synapses it has.
    pub fn synapses(&self) -> usize {
        self.synapses.len()
    }

    /// Runs until `end`.
    pub fn run_until(&mut self, end: SimTime) {
        while self.now < end {
            self.step(end);
        }
    }

    fn step(&mut self, limit: SimTime) {
        let number = self.now.as_nanos() / self.window.as_nanos();
        let start = SimTime::from_nanos(number * self.window.as_nanos());
        let end = (start + self.window).min(limit);
        let slot = (number % self.coming.len() as u64) as usize;
        let from_neuron = self.spikes.len();
        self.sort(slot);
        let signals = std::mem::take(&mut self.sorted);
        let (mut next, mut fetched) = (0, 0);
        let mut changes = Vec::new();
        let params = Arc::clone(&self.params);
        for i in 0..self.states.len() {
            let first = next;
            while next < signals.len() && signals[next].target == i as u32 {
                next += 1;
            }
            let draws = !self.states[i].background.is_empty();
            if first == next && !draws && self.wakes[i] >= end {
                continue;
            }
            while fetched < signals.len().min(next + AHEAD) {
                fetch(&self.synapses, signals[fetched].synapse as usize);
                fetched += 1;
            }
            let model = self.model(&params, i);
            let state = &mut self.states[i];
            let rng = &mut self.rngs[i];
            let base = self.starts[i];
            let own = &mut self.synapses[base as usize..self.starts[i + 1] as usize];
            let mut wake = self.wakes[i];
            // What it does by itself up to each signal, then the signal.
            for k in first..=next {
                let signal = signals.get(k).filter(|_| k < next);
                let arrives = signal.map_or(SimTime::MAX, |s| start + SimDuration::from_nanos(u64::from(s.at)));
                let mut limit = arrives.min(end);
                if let Some(s) = signal
                    && arrives < end
                    && arrives == if draws { state.background.next_point() } else { wake }
                    && self.ids[i] <= self.ids[self.pre[s.synapse as usize] as usize]
                {
                    // At the same instant, the event of the sender with the lower ID comes first.
                    limit += SimDuration::NANOSECOND;
                }
                loop {
                    let (at, outcome) = if draws {
                        let Some(spike) = model.run_background(state, own, limit, rng, &mut changes) else {
                            break;
                        };
                        spike
                    } else if wake < limit {
                        let at = std::mem::replace(&mut wake, SimTime::MAX);
                        (at, model.on_wakeup(state, own, at, rng, &mut changes))
                    } else {
                        break;
                    };
                    self.counts.wakeups += 1;
                    self.spikes.extend(outcome.spike.map(|rise| (at + rise, i as u32)));
                    wake = next_wake(wake, at, outcome.wakeup);
                }
                let Some(signal) = signal.filter(|_| arrives < end) else {
                    break;
                };
                let mv = self.mv.unwrap_or_else(|| {
                    let sender = self.pre[signal.synapse as usize] as usize;
                    params.neurons[self.populations[sender] as usize].spike_mv as f32
                });
                let input = Input::Synaptic {
                    synapse: signal.synapse - base,
                    mv: f64::from(mv),
                };
                let outcome = model.on_input(state, own, arrives, input, rng, &mut changes);
                changes.clear();
                self.counts.signals += 1;
                self.counts.released += u64::from(outcome.released);
                self.spikes.extend(outcome.spike.map(|rise| (arrives + rise, i as u32)));
                wake = next_wake(wake, arrives, outcome.wakeup);
            }
            changes.clear();
            self.wakes[i] = wake;
        }
        self.sorted = signals;
        if end < start + self.window {
            // The run ends within the window: what comes later in it stays.
            let from = u32::try_from((end - start).as_nanos()).expect("within a window");
            self.coming[slot] = self.sorted.iter().copied().filter(|s| s.at >= from).collect();
        }
        self.deliver(from_neuron);
        self.now = end;
    }

    /// Takes this window's signals, sorted by neuron, and each neuron's by time.
    fn sort(&mut self, slot: usize) {
        let mut unsorted = std::mem::take(&mut self.coming[slot]);
        let mut places = vec![0u32; self.states.len() + 1];
        for s in &unsorted {
            places[s.target as usize + 1] += 1;
        }
        for i in 1..places.len() {
            places[i] += places[i - 1];
        }
        self.sorted.clear();
        self.sorted.resize(unsorted.len(), Signal::default());
        for s in &unsorted {
            let place = &mut places[s.target as usize];
            self.sorted[*place as usize] = *s;
            *place += 1;
        }
        let (ids, pre) = (&self.ids, &self.pre);
        // (`places` now holds where each neuron's end.)
        let mut from = 0;
        for &to in &places[..self.states.len()] {
            let to = to as usize;
            if to - from > 1 {
                // At the same instant: by sender, then by the order it sent them in, then by synapse. A sender's
                // signals are already in the order it sent them in, and the sort keeps that.
                self.sorted[from..to].sort_by(|a, b| {
                    a.at.cmp(&b.at)
                        .then_with(|| ids[pre[a.synapse as usize] as usize].cmp(&ids[pre[b.synapse as usize] as usize]))
                });
            }
            from = to;
        }
        unsorted.clear();
        self.coming[slot] = unsorted;
    }

    /// Sends the spikes from the `from`th on along their connections.
    fn deliver(&mut self, from: usize) {
        let width = self.window.as_nanos();
        for k in from..self.spikes.len() {
            let (at, i) = self.spikes[k];
            let range = self.out_starts[i as usize] as usize..self.out_starts[i as usize + 1] as usize;
            for out in &self.outs[range] {
                let arrives = at.as_nanos() + u64::from(out.delay_ns);
                let slot = (arrives / width % self.coming.len() as u64) as usize;
                self.coming[slot].push(Signal {
                    at: (arrives % width) as u32,
                    target: out.target,
                    synapse: out.synapse,
                });
            }
        }
    }
}
