//! Making a network's connections: receiver by receiver, on all cores.
//!
//! Each connection of the description has a random stream of its own for each of its receivers (for the choice of senders,
//! and for weights). So the same synapses come out in whatever order the receivers are done, and on whichever node.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro256PlusPlus;
use spikes_dna::{ConnectionDescription, NetworkDescription, NeuronRuns, Pattern, StableHash, WeightSpec, WiringSeed};
use spikes_model::{Sign, Synapse, Synapses};
use tempo_runtime::{EdgeIdx, EdgesOnto, MAX_ROUTE_DELAY, NumberedEdge, SimDuration, parallel};

use crate::build::{Kind, Kinds, SynapseRuns};
use crate::ids::NeuronIds;
use crate::locations::Locations;
use crate::near::{Near, Reach};
use crate::neuron::NetworkParams;
use crate::senders::Senders;

/// The neurons and tables that connections are made from.
pub(crate) struct Connecting<'a> {
    pub(crate) description: &'a NetworkDescription,
    pub(crate) params: &'a NetworkParams,
    /// Each neuron's ID and kind.
    pub(crate) ids: &'a NeuronIds,
    pub(crate) kinds: &'a Kinds,
    /// Where each is. `None`: only those that will be needed are to be at hand.
    pub(crate) locations: Option<Locations<'a>>,
    /// For each connection of the description, its synapses' parameter set, and its key.
    pub(crate) synapse_params: &'a [u16],
    pub(crate) keys: &'a [u64],
    pub(crate) seed: u64,
    pub(crate) min_delay: SimDuration,
}

/// The incoming connections of some receivers.
pub(crate) struct Made {
    pub(crate) receivers: Vec<Receiver>,
    /// The same connections, for the senders' routes. (The receivers' in this order.)
    pub(crate) edges: EdgesOnto,
}

/// A neuron's incoming connections.
pub(crate) struct Receiver {
    pub(crate) index: u32,
    pub(crate) synapses: Synapses,
    pub(crate) senders: Senders,
    pub(crate) runs: SynapseRuns,
}

/// So many connections are made at a time, about.
const AT_A_TIME: u64 = 50_000;
/// With fewer than this in all, one thread is as fast.
const FEW: u64 = 20_000;

/// A connection of the description, ready to be made.
struct Ready<'a> {
    of: &'a ConnectionDescription,
    pick: Pick,
    /// Its senders in ascending order, for those that pick at random.
    pool: NeuronRuns,
    /// The search for those that are near enough.
    near: Option<usize>,
    synaptic: SimDuration,
    params: u16,
}

/// Some consecutive receivers of a connection: these neurons, the first of which is its `place`-th receiver. (Not all of them
/// need be this node's.)
struct Onto {
    neurons: Range<u32>,
    connection: u32,
    place: u32,
}

/// Some of this node's neurons, whose connections one thread makes at a time.
struct Part<'a> {
    /// Each with about how many it gets.
    neurons: &'a [(u32, u64)],
    /// The connections that they, or some of them, are receivers of.
    onto: Vec<Onto>,
}

/// The description's connections, ready to be made, and what is needed for that.
struct Prepared<'a> {
    connections: Vec<Ready<'a>>,
    nears: Vec<Near>,
    locations: Locations<'a>,
}

impl<'a> Connecting<'a> {
    /// The connections onto the neurons `own` (ascending; each with about how many it gets), on up to `threads` threads.
    pub(crate) fn make(mut self, own: &[(u32, u64)], threads: usize) -> Vec<Made> {
        let total: u64 = own.iter().map(|&(_, work)| work).sum();
        let threads = if total < FEW { 1 } else { threads };
        let ready = self.prepare(own, threads);

        let at_a_time = AT_A_TIME.max(total / 1024);
        let mut parts: Vec<Part> = Vec::new();
        let (mut first, mut sum) = (0, 0);
        for (end, &(_, work)) in (1..).zip(own) {
            sum += work;
            if sum >= at_a_time || end == own.len() {
                parts.push(Part {
                    neurons: &own[first..end],
                    onto: Vec::new(),
                });
                (first, sum) = (end, 0);
            }
        }
        for (c, connection) in (0u32..).zip(&self.description.connections) {
            let mut place = 0;
            for neurons in connection.to.ranges() {
                let p = parts.partition_point(|part| part.neurons[part.neurons.len() - 1].0 < neurons.start);
                for part in parts[p..].iter_mut().take_while(|part| part.neurons[0].0 < neurons.end) {
                    part.onto.push(Onto {
                        place,
                        neurons: neurons.clone(),
                        connection: c,
                    });
                }
                place += neurons.end - neurons.start;
            }
        }
        parallel::map(threads, parts, |making: &mut Making, part| {
            self.receive(making, &ready, part)
        })
    }

    /// Every connection made ready, and the searches for near senders.
    fn prepare(&mut self, own: &[(u32, u64)], threads: usize) -> Prepared<'a> {
        // Many connections have the same senders within the same distance.
        let mut searches: HashMap<(u64, NeuronRuns), usize> = HashMap::new();
        let connections = (self.description.connections.iter().zip(self.synapse_params))
            .map(|(of, &params)| {
                let (pick, pool) = match of.pattern {
                    Pattern::FanIn(count) => (Pick::Count(count), of.from.ascending()),
                    Pattern::Random(p) => (Pick::Probability(p), of.from.ascending()),
                    Pattern::AllToAll | Pattern::OneToOne => (Pick::Count(u32::MAX), NeuronRuns::new()),
                };
                let near = of.within_um.and_then(|radius| match of.pattern {
                    Pattern::FanIn(_) | Pattern::Random(_) => Some((radius, pool.clone())),
                    // Those take the senders in the order written. (They compare rounded distances: a little further out,
                    // and then exactly.)
                    Pattern::AllToAll => Some((radius * (1.0 + 1e-9), of.from.ascending())).filter(|n| n.1 == of.from),
                    Pattern::OneToOne => None,
                });
                let near = near.map(|(radius, pool)| {
                    let next = searches.len();
                    *searches.entry((radius.to_bits(), pool)).or_insert(next)
                });
                Ready {
                    of,
                    pick,
                    pool,
                    near,
                    synaptic: SimDuration::from_millis_f64(of.synapse.delay_ms),
                    params,
                }
            })
            .collect();
        let mut searches: Vec<_> = searches.into_iter().collect();
        searches.sort_unstable_by_key(|&(_, i)| i);
        // (On a node of a cluster, the senders far from all of its own neurons aren't needed.)
        let neurons = &self.description.neurons;
        let known = self.locations.take();
        let mut reaches: HashMap<u64, Option<Reach>> = HashMap::new();
        if own.len() < neurons.len() && !searches.is_empty() {
            let place = |i: u32| known.as_ref().map_or_else(|| neurons.place(i), |known| known.of(i));
            let places: Vec<[f64; 3]> = own.iter().map(|&(i, _)| place(i)).collect();
            for ((radius, _), _) in &searches {
                (reaches.entry(*radius)).or_insert_with(|| Reach::new(places.iter().copied(), f64::from_bits(*radius)));
            }
        }
        let reach = |radius: u64| reaches.get(&radius).and_then(Option::as_ref);
        let searches = parallel::map(threads, searches, |(), ((radius, pool), _)| match reach(radius) {
            Some(reach) => (radius, neurons.around(&pool, &reach.boxes())),
            None => (radius, pool),
        });
        let locations = known.unwrap_or_else(|| {
            let mut needed: NeuronRuns = own.iter().map(|&(i, _)| i).collect();
            searches.iter().for_each(|(_, pool)| needed.append(pool));
            Locations::some(neurons, self.description.shape.as_ref(), &needed.ascending(), threads)
        });
        let nears = parallel::map(threads, searches, |(), (radius, pool)| {
            Near::new(&pool, |i| locations.of(i), f64::from_bits(radius), reach(radius))
        });
        Prepared {
            connections,
            nears,
            locations,
        }
    }

    /// Makes the connections onto these neurons.
    fn receive(&self, own: &mut Making, prepared: &Prepared<'_>, part: Part<'_>) -> Made {
        own.list(&part);
        let mut made = Made {
            receivers: Vec::with_capacity(part.neurons.len()),
            edges: EdgesOnto::default(),
        };
        let mut from = 0;
        for (i, &(post, _)) in part.neurons.iter().enumerate() {
            let received = from..own.ends[i];
            from = received.end;
            let gated = self.params.is_gated(self.kinds.of(post).population);
            let name = match self.description.wiring {
                WiringSeed::ByPosition => 0,
                WiringSeed::ByName => {
                    let neuron = self
                        .description
                        .neurons
                        .get(post as usize)
                        .expect("the receiver exists");
                    StableHash::of(&neuron.id())
                }
            };
            let target = made.receivers.len() as u32;
            let mut receiver = Receiver {
                index: post,
                synapses: Synapses::default(),
                senders: Senders::default(),
                runs: SynapseRuns::default(),
            };
            for r in received {
                let (c, place) = own.received[r];
                let ready = &prepared.connections[c as usize];
                let mut rng = Xoshiro256PlusPlus::seed_from_u64(match self.description.wiring {
                    WiringSeed::ByPosition => mix(self.seed, u64::from(c), u64::from(post)),
                    WiringSeed::ByName => mix(self.seed, self.keys[c as usize], name),
                });
                senders(&mut own.choice, prepared, ready, post, place, &mut rng);
                if !own.choice.chosen.is_empty() {
                    receiver.runs.push((c, own.choice.chosen.len() as u32));
                }
                for &from in &own.choice.chosen {
                    let (synapse, delay_ns) = self.synapse(ready, &prepared.locations, from, post, &mut rng);
                    let edge = u32::try_from(receiver.synapses.len()).expect("fewer than 2³² synapses per neuron");
                    receiver.synapses.push(&self.params.synapses, gated, &synapse);
                    receiver.senders.push(self.ids.at(from));
                    made.edges.edges.push(NumberedEdge {
                        from,
                        target,
                        edge: EdgeIdx(edge),
                        delay_ns,
                    });
                }
            }
            // (Built by pushing, so up to half their capacity is spare, and they are most of the network's memory.)
            receiver.synapses.shrink_to_fit();
            receiver.senders.shrink_to_fit();
            made.edges.targets.push(self.ids.at(post));
            made.receivers.push(receiver);
        }
        made
    }

    /// A synapse from `from` onto `post`, and its delay in ns.
    #[inline]
    fn synapse(
        &self,
        ready: &Ready<'_>,
        locations: &Locations<'_>,
        from: u32,
        post: u32,
        rng: &mut Xoshiro256PlusPlus,
    ) -> (Synapse, u32) {
        let spec = &ready.of.synapse;
        let weight = draw(spec.weight, rng);
        let equilibrium = match spec.equilibrium {
            None => weight,
            Some(e) => draw(e, rng),
        };
        let kind: &Kind = self.kinds.of(from);
        let sign = spec.sign.unwrap_or(if kind.inhibitory {
            Sign::Inhibitory
        } else {
            Sign::Excitatory
        });
        // Synaptic delay plus conduction along the axon. (µm/µs)
        let length = locations.between(from, post);
        let conduction = SimDuration::from_micros_f64(length / kind.conduction_m_per_s);
        let delay = (ready.synaptic + conduction).max(self.min_delay);
        let delay_ns = u32::try_from(delay.as_nanos())
            .unwrap_or_else(|_| panic!("a delay of {delay} is longer than the longest possible ({MAX_ROUTE_DELAY})"));
        (Synapse::new(weight, equilibrium, sign, ready.params), delay_ns)
    }
}

/// Chooses the senders of a connection for `post`, its `place`-th receiver.
fn senders(
    choice: &mut Choice,
    prepared: &Prepared<'_>,
    ready: &Ready<'_>,
    post: u32,
    place: u32,
    rng: &mut Xoshiro256PlusPlus,
) {
    let locations = &prepared.locations;
    let (of, near) = (ready.of, ready.near.map(|i| &prepared.nears[i]));
    let except = (!of.autapses).then_some(post);
    let meant = |&from: &u32| Some(from) != except && of.within_um.is_none_or(|r| locations.between(from, post) <= r);
    match (of.pattern, near) {
        (Pattern::FanIn(_) | Pattern::Random(_), None) => choice.among(&ready.pool, except, ready.pick, rng),
        (Pattern::FanIn(_) | Pattern::Random(_), Some(near)) => {
            near.within(locations.of(post), except, &mut choice.near);
            // (Inside a shape, some that are near enough have a longer way.)
            if locations.is_bent() {
                choice.near.retain(meant);
            }
            choice.among_near(ready.pick, rng);
        }
        (Pattern::AllToAll, Some(near)) => {
            near.within(locations.of(post), except, &mut choice.near);
            choice.near.retain(meant);
            choice.among_near(ready.pick, rng);
        }
        (Pattern::AllToAll, None) => {
            choice.chosen.clear();
            choice.chosen.extend(of.from.iter().filter(meant));
        }
        (Pattern::OneToOne, _) => {
            let from = of.from.get(place as usize).expect("as many senders as receivers");
            choice.chosen.clear();
            choice.chosen.extend(Some(from).filter(meant));
        }
    }
}

/// What a thread needs to make connections, kept for the next receivers.
#[derive(Default)]
struct Making {
    /// For each receiver after those of the ones before: the connections it receives, in the description's order, and its
    /// place among their receivers.
    received: Vec<(u32, u32)>,
    /// Where each receiver's end.
    ends: Vec<usize>,
    choice: Choice,
}

impl Making {
    /// Lists what each of these neurons receives.
    fn list(&mut self, part: &Part<'_>) {
        let Part { neurons, onto } = part;
        // (Which of them are receivers of a connection.)
        let among = |o: &Onto| {
            let before = |number: u32| neurons.partition_point(|&(i, _)| i < number);
            before(o.neurons.start)..before(o.neurons.end)
        };
        self.ends.clear();
        self.ends.resize(neurons.len() + 1, 0);
        for i in onto.iter().flat_map(among) {
            self.ends[i + 1] += 1;
        }
        for i in 0..neurons.len() {
            self.ends[i + 1] += self.ends[i];
        }
        // (Those are where they begin, so far, and each moves on to its end.)
        self.received.clear();
        self.received.resize(self.ends[neurons.len()], (0, 0));
        for o in onto {
            for i in among(o) {
                let next = &mut self.ends[i];
                self.received[*next] = (o.connection, o.place + (neurons[i].0 - o.neurons.start));
                *next += 1;
            }
        }
    }
}

/// How many senders a receiver picks at random.
#[derive(Copy, Clone, Debug)]
enum Pick {
    /// This many different ones, or all if there aren't more.
    Count(u32),
    /// Each with this probability.
    Probability(f64),
}

/// The choice of senders for one receiver, and what is needed for it, kept for the next.
#[derive(Default)]
struct Choice {
    /// The result.
    chosen: Vec<u32>,
    /// Those that are near enough, in no particular order.
    near: Vec<u32>,
    /// Which of those to choose from were picked, ascending.
    ranks: Vec<usize>,
    bits: Vec<u64>,
    counts: Vec<u32>,
    places: Vec<u32>,
    few: Vec<u32>,
}

impl Choice {
    /// Chooses from `pool` (ascending) but not `except`. The result is ascending.
    fn among(&mut self, pool: &NeuronRuns, except: Option<u32>, pick: Pick, rng: &mut Xoshiro256PlusPlus) {
        // Skip the receiver by index arithmetic, without copying the pool.
        let own = except.and_then(|post| pool.position(post));
        let len = pool.len() - usize::from(own.is_some());
        let all = self.pick(len, pick, rng);
        self.chosen.clear();
        if all {
            self.chosen.extend(pool.iter().filter(|&from| Some(from) != except));
        } else {
            let at = |&i: &usize| {
                let i = i + usize::from(own.is_some_and(|own| i >= own));
                pool.get(i).expect("in the pool")
            };
            self.chosen.extend(self.ranks.iter().map(at));
        }
    }

    /// Chooses from the near ones. The result is ascending.
    fn among_near(&mut self, pick: Pick, rng: &mut Xoshiro256PlusPlus) {
        let all = self.pick(self.near.len(), pick, rng);
        self.chosen.clear();
        if all {
            self.ranks.clear();
            self.ranks.extend(0..self.near.len());
        }
        self.at_ranks();
    }

    /// Picks from `len` at random: which ones goes to `ranks`, ascending, unless it is all of them.
    fn pick(&mut self, len: usize, pick: Pick, rng: &mut Xoshiro256PlusPlus) -> bool {
        self.ranks.clear();
        match pick {
            Pick::Count(k) if k as usize >= len => return true,
            Pick::Count(k) => {
                // Floyd's algorithm: k distinct indices in O(k).
                let k = k as usize;
                if len / 64 <= 4 * k + 64 {
                    self.bits.clear();
                    self.bits.resize(len.div_ceil(64), 0);
                    for j in len - k..len {
                        let t = rng.random_range(0..=j);
                        let new = self.bits[t / 64] >> (t % 64) & 1 == 0;
                        let i = if new { t } else { j };
                        self.bits[i / 64] |= 1 << (i % 64);
                    }
                    let ranks = (self.bits.iter().enumerate()).flat_map(|(w, &b)| ones(b).map(move |i| w * 64 + i));
                    self.ranks.extend(ranks);
                } else {
                    let mut picked = HashSet::with_capacity(k);
                    for j in len - k..len {
                        let t = rng.random_range(0..=j);
                        if !picked.insert(t) {
                            picked.insert(j);
                        }
                    }
                    self.ranks.extend(picked);
                    self.ranks.sort_unstable();
                }
            }
            Pick::Probability(p) if p >= 1.0 => return true,
            // `ln(1 − 0)` is 0: the skips below would all be 0 and pick everyone.
            Pick::Probability(p) if p <= 0.0 => {}
            Pick::Probability(p) => {
                // Geometric skips: O(chosen), not O(len).
                let log_q = (1.0 - p).ln();
                let mut i = 0usize;
                loop {
                    let u: f64 = 1.0 - rng.random::<f64>(); // (0, 1]
                    i += (u.ln() / log_q).floor() as usize;
                    if i >= len {
                        break;
                    }
                    self.ranks.push(i);
                    i += 1;
                }
            }
        }
        false
    }

    /// Puts into `chosen` what would be at `ranks` if the near ones were sorted, without sorting them.
    fn at_ranks(&mut self) {
        let (near, ranks) = (&mut self.near, &self.ranks);
        let (low, high) = near
            .iter()
            .fold((u32::MAX, 0), |(low, high), &i| (low.min(i), high.max(i)));
        if ranks.is_empty() {
            return;
        }
        let words = (high - low) as usize / 64 + 1;
        let few = near.len() >= 64 && 8 * ranks.len() <= near.len();
        if words <= near.len() * 4 / if few { 16 } else { 1 } {
            // Many of the numbers between: note which.
            self.bits.clear();
            self.bits.resize(words, 0);
            for i in &*near {
                self.bits[(i - low) as usize / 64] |= 1 << ((i - low) % 64);
            }
            let (mut before, mut ranks) = (0, ranks.iter().copied().peekable());
            for (w, &word) in self.bits.iter().enumerate() {
                let count = word.count_ones() as usize;
                if ranks.peek().is_some_and(|&rank| rank < before + count) {
                    for (rank, i) in (before..).zip(ones(word)) {
                        if ranks.next_if_eq(&rank).is_some() {
                            self.chosen.push(low + (w * 64 + i) as u32);
                        }
                    }
                }
                before += count;
            }
        } else if !few {
            near.sort_unstable();
            self.chosen.extend(ranks.iter().map(|&rank| near[rank]));
        } else {
            // A few of many: count how many there are in each of many equal ranges, and sort only the ranges needed.
            const UNUSED: u32 = u32::MAX;
            let shift = (u32::BITS - (high - low).leading_zeros()).saturating_sub(near.len().ilog2());
            let range = |i: u32| ((i - low) >> shift) as usize;
            self.counts.clear();
            self.counts.resize(range(high) + 1, 0);
            for &i in &*near {
                self.counts[range(i)] += 1;
            }
            self.places.clear();
            self.places.resize(self.counts.len(), UNUSED);
            // (Until they are found, `chosen` holds where they will be among the few.)
            let (mut r, mut before, mut few) = (0, 0, 0);
            for &rank in ranks {
                while before + self.counts[r] as usize <= rank {
                    before += self.counts[r] as usize;
                    r += 1;
                }
                if self.places[r] == UNUSED {
                    self.places[r] = few;
                    few += self.counts[r];
                }
                self.chosen.push(self.places[r] + (rank - before) as u32);
            }
            self.few.clear();
            self.few.resize(few as usize, 0);
            for &i in &*near {
                let place = &mut self.places[range(i)];
                if *place != UNUSED {
                    self.few[*place as usize] = i;
                    *place += 1;
                }
            }
            // (The ranges are in order, so sorting them all together leaves each in its place.)
            self.few.sort_unstable();
            for c in &mut self.chosen {
                *c = self.few[*c as usize];
            }
        }
    }
}

/// The places of the bits that are set, lowest first.
fn ones(mut word: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (word != 0).then(|| {
            let i = word.trailing_zeros() as usize;
            word &= word - 1;
            i
        })
    })
}

/// A weight is a magnitude (the sign comes from the synapse), so a draw below zero is zero.
fn draw(spec: WeightSpec, rng: &mut Xoshiro256PlusPlus) -> f64 {
    let w = match spec {
        WeightSpec::Fixed(w) => w,
        WeightSpec::Uniform { low, high } => low + (high - low) * rng.random::<f64>(),
        WeightSpec::Normal { mean, sd } => {
            // Box–Muller.
            let u1: f64 = 1.0 - rng.random::<f64>();
            let u2: f64 = rng.random();
            mean + sd * (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
        }
    };
    w.max(0.0)
}

/// A seed for one connection's synapses onto one receiving neuron.
fn mix(seed: u64, connection: u64, post: u64) -> u64 {
    let mut z = seed ^ connection.rotate_left(40) ^ post.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probability_zero_picks_no_one_and_one_picks_everyone() {
        let pool = NeuronRuns::from(0..50);
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
        let mut choice = Choice::default();
        choice.among(&pool, Some(7), Pick::Probability(0.0), &mut rng);
        assert!(choice.chosen.is_empty(), "p = 0 picked {}", choice.chosen.len());
        choice.among(&pool, Some(7), Pick::Probability(1.0), &mut rng);
        assert_eq!(choice.chosen.len(), 49, "p = 1 picks everyone but the receiver");
        choice.among(&pool, None, Pick::Count(1_000), &mut rng);
        assert_eq!(choice.chosen, (0..50).collect::<Vec<_>>());
    }

    /// Whoever is near, in any order: the choice is the same as from all of them in order, with the same random numbers.
    #[test]
    fn the_choice_is_the_same_from_a_list_in_any_order() {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(4);
        let mut choice = Choice::default();
        let mut some = 0;
        for size in [0, 1, 2, 63, 64, 100, 5_000] {
            // Close together, and far apart; and a few far from many.
            for spread in [1, 3, 700, 100_000] {
                let mut near: Vec<u32> = (0..size * spread).step_by(spread as usize).map(|i| i + 20).collect();
                if spread == 3 {
                    near.extend([4_000_000_000, 4_000_000_007, u32::MAX - 1]);
                }
                let pool = NeuronRuns::from(near.clone());
                for i in (1..near.len()).rev() {
                    near.swap(i, rng.random_range(0..=i));
                }
                for pick in [1, 2, 10, 70, 2_000, 10_000]
                    .map(Pick::Count)
                    .into_iter()
                    .chain([0.0, 0.001, 0.1, 0.9, 1.0].map(Pick::Probability))
                {
                    let mut same = rng.clone();
                    choice.among(&pool, None, pick, &mut rng);
                    let expected = choice.chosen.clone();
                    assert!(expected.is_sorted_by(|a, b| a < b));
                    if let Pick::Count(k) = pick {
                        assert_eq!(expected.len(), pool.len().min(k as usize));
                    }
                    choice.near.clone_from(&near);
                    choice.among_near(pick, &mut same);
                    assert_eq!(choice.chosen, expected, "{size} neurons {spread} apart, {pick:?}");
                    assert_eq!(same, rng);
                    some += expected.len();
                }
            }
        }
        assert!(some > 10_000, "{some}");
    }

    #[test]
    fn weights_are_never_negative() {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(2);
        let spec = WeightSpec::Normal { mean: 0.1, sd: 1.0 };
        assert!((0..1000).all(|_| draw(spec, &mut rng) >= 0.0));
    }
}
