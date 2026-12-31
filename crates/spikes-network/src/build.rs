//! Building a runtime network from a [`NetworkDescription`].

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use spikes_dna::{NetworkDescription, NeuronRuns, Neurons, Placement, SynapseSpec};
use spikes_model::{LearningRule, NeuronParams, Receptor, Sign, SynapseParams};
use tempo_runtime::parallel::cores;
use tempo_runtime::placement::{Partition, spatial_partitions_pinned, spatial_partitions_weighted};
use tempo_runtime::{ActorId, Jitter, SimDuration};

use crate::Runtime;
use crate::areas::{Divided, Work};
use crate::body::Body;
use crate::connect::Connecting;
use crate::ids::NeuronIds;
use crate::locations::Locations;
use crate::messages::{ModulatorRef, NeuronRef};
use crate::modulators::{ModulatorField, ModulatorKind, ModulatorRelease};
use crate::neuron::{NetworkParams, NeuronActor};
use crate::steps::{self, NeuronsInSteps};

/// How to build a network.
#[derive(Clone, Debug)]
pub struct BuildOptions {
    /// Seed for random initial weights (`weight=uniform(0, 1)`) and random connection patterns.
    pub seed: u64,
    /// The shortest allowed connection delay. Neurons closer than `min_delay × speed` get this delay; it also keeps
    /// the lookahead (and so parallelism) from collapsing when neurons sit very close together.
    pub min_delay: SimDuration,
    /// Intentional timing noise on every connection.
    pub jitter: Jitter,
    /// Report every weight change from learning as an event.
    pub record_weights: bool,
    /// Build with plasticity off: no STDP (any rule), three-factor learning, synaptic normalization, intrinsic
    /// plasticity or homeostasis, whatever the description says. Weight decay and noise stay: they are part of
    /// what the synapse is, not learning. For testing a trained network without changing it.
    pub freeze_plasticity: bool,
    /// On a cluster: which node each node name of the description is (`main` is 0). Neurons pinned to a node
    /// (`node=`) run there; without names (or on one node) pins are ignored.
    pub nodes: HashMap<String, u32>,
    /// How many threads build a large network, at most (0: as many as the machine has cores). The network is the same with
    /// any number.
    pub threads: usize,
    /// Compute all neurons together in steps of this length ([`Runtime::run_in_steps`]) instead of each event at its own
    /// time, if everything in the network can be: [`Network::time_step`], [`Network::not_in_steps`]. On a cluster every
    /// node must be asked for the same, and [told](Network::agree_on_steps) whether the others can.
    pub time_step: Option<SimDuration>,
    /// How often the bend of a body that neurons feel is worked out and felt ([`crate::body::TICK`]).
    pub body_tick: SimDuration,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            seed: 0,
            min_delay: SimDuration::ZERO,
            jitter: Jitter::None,
            record_weights: true,
            freeze_plasticity: false,
            nodes: HashMap::new(),
            threads: 0,
            time_step: None,
            body_tick: crate::body::TICK,
        }
    }
}

/// A connection to be made during a run.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct NewConnection {
    /// Synaptic delay plus conduction time (at least the minimum delay).
    pub delay: SimDuration,
    /// The sending neuron's default sign.
    pub sign: Sign,
    /// The synapse parameter set.
    pub params: u16,
}

/// A kind of neuron (a population, or a neuron listed on its own).
#[derive(Clone, Debug)]
pub(crate) struct Kind {
    /// Its parameter set.
    pub(crate) population: u32,
    /// What it gives the connections it makes.
    pub(crate) conduction_m_per_s: f64,
    pub(crate) inhibitory: bool,
}

/// Which kind each neuron is.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kinds {
    /// Of the neurons listed one by one.
    listed: Vec<Kind>,
    /// Of each population with any neurons: the first one's number, and what they all are.
    populations: Vec<(u32, Kind)>,
}

impl Kinds {
    #[inline]
    pub(crate) fn of(&self, neuron: u32) -> &Kind {
        match self.listed.get(neuron as usize) {
            Some(own) => own,
            None => &self.populations[self.populations.partition_point(|p| p.0 <= neuron) - 1].1,
        }
    }

    /// Each kind and the first neuron that is it, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u32, &Kind)> {
        let populations = self.populations.iter().map(|(first, kind)| (*first, kind));
        (0..).zip(&self.listed).chain(populations)
    }
}

#[derive(Clone, Debug)]
struct Wiring {
    /// Learning rule name → the parameter set of a plain synapse with it (for connections made during a run).
    params: HashMap<String, u16>,
    min_delay: SimDuration,
    /// What the network's connections stay inside of.
    shape: Option<spikes_dna::Shape>,
}

/// A neuron's synapses as runs of (connection index, how many).
pub(crate) type SynapseRuns = Vec<(u32, u32)>;

/// The synapse runs of this node's neurons.
#[derive(Clone, Debug, Default)]
struct BuiltRuns {
    /// The neurons with any, ascending, and where each one's end in `runs`.
    neurons: Vec<u32>,
    ends: Vec<usize>,
    runs: SynapseRuns,
}

impl BuiltRuns {
    /// Adds those of a neuron, which comes after the ones before.
    fn push(&mut self, neuron: u32, runs: &[(u32, u32)]) {
        if !runs.is_empty() {
            self.runs.extend_from_slice(runs);
            self.neurons.push(neuron);
            self.ends.push(self.runs.len());
        }
    }

    fn of(&self, neuron: u32) -> &[(u32, u32)] {
        match self.neurons.binary_search(&neuron) {
            Ok(i) => &self.runs[i.checked_sub(1).map_or(0, |before| self.ends[before])..self.ends[i]],
            Err(_) => &[],
        }
    }
}

/// A built network: its neurons, findable by the names in the description.
#[derive(Clone, Debug)]
pub struct Network {
    /// Which actor each neuron is, in description order.
    pub ids: NeuronIds,
    /// The shared parameter tables.
    pub params: Arc<NetworkParams>,
    /// Connections onto this node's neurons (on a cluster each node builds only those; without one, all of them).
    pub synapse_count: u64,
    /// The length of the steps that the neurons are computed in together, if they are.
    pub time_step: Option<SimDuration>,
    /// Why they aren't, although it was asked for ([`BuildOptions::time_step`]).
    pub not_in_steps: Option<String>,
    /// What new connections need, besides the neurons.
    wiring: Arc<Wiring>,
    names: Arc<spikes_dna::NeuronNames>,
    /// Each connection's key ([`spikes_dna::NetworkDescription::connection_keys`]).
    connection_keys: Arc<[u64]>,
    /// The synapses of each neuron here (built ones; those added during a run follow) as runs of (connection, how many), in
    /// the order they are stored.
    synapse_runs: Arc<BuiltRuns>,
}

impl Network {
    /// On a cluster, once: has the neurons computed in steps ([`BuildOptions::time_step`]) if every node's can be.
    /// `others_cant`: why another node's can't, if so.
    pub fn agree_on_steps(&mut self, rt: &mut Runtime, others_cant: Option<String>) {
        if self.time_step.is_some() && others_cant.is_some() {
            self.time_step = None;
            self.not_in_steps = others_cant;
        }
        if let Some(step) = self.time_step {
            let seed = rt.seed();
            rt.run_in_steps(step, |_| NeuronsInSteps::new(step, seed));
        }
    }

    /// The neuron with this name.
    pub fn neuron(&self, name: &str) -> Option<NeuronRef> {
        self.ids.get(self.names.index(name)?).map(NeuronRef::new)
    }

    /// The index (in description order) of the neuron with this ID.
    pub fn index(&self, id: ActorId) -> Option<u32> {
        self.ids.index(id)
    }

    /// The name of the neuron with this ID.
    pub fn name(&self, id: ActorId) -> Option<std::borrow::Cow<'_, str>> {
        self.names.name(self.index(id)?)
    }

    /// The key of the connection that made each of neuron `index`'s first `count` synapses
    /// ([`spikes_dna::NetworkDescription::connection_keys`]); [`Self::ADDED_DURING_RUN`] for synapses past the built
    /// ones. (Only for a neuron of this node.)
    pub fn synapse_connections(&self, index: u32, count: usize) -> Vec<u64> {
        let mut keys = Vec::with_capacity(count);
        for &(c, n) in self.synapse_runs.of(index) {
            let key = self.connection_keys[c as usize];
            keys.extend(std::iter::repeat_n(key, n as usize));
        }
        keys.resize(count, Self::ADDED_DURING_RUN);
        keys.truncate(count);
        keys
    }

    /// The connection key of synapses added during a run.
    pub const ADDED_DURING_RUN: u64 = u64::MAX;

    /// Every neuron's name, by index.
    pub fn names(&self) -> &Arc<spikes_dna::NeuronNames> {
        &self.names
    }

    /// The name of neuron `index`.
    pub fn name_of(&self, index: u32) -> Option<std::borrow::Cow<'_, str>> {
        self.names.name(index)
    }

    /// Adds a modulator release site at `position` (µm), e.g. for a UI "reward" button. Send it
    /// `ModulatorMsg::Release` to release a modulator there.
    pub fn add_release_site(&self, rt: &mut Runtime, position: [f64; 3]) -> ModulatorRef {
        let id = rt.spawn(ModulatorRelease {
            position,
            kinds: Arc::clone(&self.params.modulators),
        });
        ModulatorRef::new(id)
    }

    /// The index of the modulator with this name (as used in `ModulatorMsg::Release`).
    pub fn modulator(&self, name: &str) -> Option<u16> {
        self.params
            .modulators
            .iter()
            .position(|m| m.name == name)
            .map(|i| i as u16)
    }

    /// What a new connection from `pre` to `post` (description indices) would be: its delay (the default synaptic
    /// delay plus conduction), its default sign, and the parameter set of a plain synapse (no decay, limits or
    /// release) with `learning` (a rule defined in the description; `None` for `flat`).
    pub fn connection(&self, pre: usize, post: usize, learning: Option<&str>) -> Option<NewConnection> {
        let w = &self.wiring;
        let neurons = self.names.neurons();
        let (from, to) = (neurons.get(pre)?, neurons.get(post)?);
        let (a, b) = (from.location_um(), to.location_um());
        let length_um = match &w.shape {
            Some(shape) => shape.length_um((a, shape.whereabouts(a)), (b, shape.whereabouts(b))),
            None => (a.iter().zip(&b)).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt(),
        };
        let delay = (SimDuration::from_millis_f64(SynapseSpec::DEFAULT_DELAY_MS)
            + SimDuration::from_micros_f64(length_um / from.conduction_m_per_s()))
        .max(w.min_delay);
        let (sign, params) = self.new_synapse(pre, learning)?;
        Some(NewConnection { delay, sign, params })
    }

    /// What the synapse of a new connection from `pre` would be ([`NewConnection`]): its default sign and its parameter set.
    pub fn new_synapse(&self, pre: usize, learning: Option<&str>) -> Option<(Sign, u16)> {
        let sign = if self.names.neurons().get(pre)?.inhibitory() {
            Sign::Inhibitory
        } else {
            Sign::Excitatory
        };
        Some((sign, *self.wiring.params.get(learning.unwrap_or("flat"))?))
    }

    /// The learning rules new connections can use.
    pub fn learning_rules(&self) -> Vec<String> {
        let mut names: Vec<String> = self.wiring.params.keys().cloned().collect();
        names.sort();
        names
    }

    /// Forgets the listed places of all neurons but its `own` (ascending): after that, how long a new connection from or onto
    /// another one would be ([`Self::connection`]) isn't known here. Returns the neurons as they are now, if there are such
    /// places.
    pub fn keep_own_places(&mut self, own: &NeuronRuns) -> Option<Neurons> {
        let neurons = self.names.neurons();
        if !neurons.are_listed() {
            return None;
        }
        let neurons = neurons.keeping(own);
        self.names = Arc::new(self.names.of(neurons.clone()));
        Some(neurons)
    }

    /// The neurons whose names satisfy `matches`, in description order.
    pub fn matching(&self, matches: impl Fn(&str) -> bool) -> Vec<NeuronRef> {
        (self.ids.iter().zip(0u32..))
            .filter(|&(_, i)| self.names.name(i).is_some_and(|name| matches(&name)))
            .map(|(id, _)| NeuronRef::new(id))
            .collect()
    }
}

/// Deduplicates parameter sets (which hold floats, so they can't be hashed directly) by their debug form.
struct Table<T> {
    items: Vec<T>,
    index: HashMap<String, u32>,
}

impl<T: std::fmt::Debug> Table<T> {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            index: HashMap::new(),
        }
    }

    fn insert(&mut self, item: T) -> u32 {
        let key = format!("{item:?}");
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        let i = u32::try_from(self.items.len()).expect("parameter table fits u32");
        self.items.push(item);
        self.index.insert(key, i);
        i
    }
}

/// Neurons computed in steps are numbered on their shard with 20 bits. (Fewer than that, as the shares of the shards
/// differ a little.)
const MOST_NEURONS_IN_STEPS: usize = 900_000;

/// A population: dynamics, receptors, modulator release on spiking, and whether its spikes pull a body that neurons
/// feel.
type Population = (NeuronParams, Vec<Receptor>, Option<(u16, f64)>, bool);

/// How much of a description's expected work each of `nodes` nodes has pinned to it (0 to 1). `names`: which node each
/// node name of the description is, as in [`BuildOptions::nodes`].
pub fn pinned_work(description: &NetworkDescription, names: &HashMap<String, u32>, nodes: usize) -> Vec<f64> {
    let mut pinned = vec![0.0; nodes];
    if !description.pins_any() {
        return pinned;
    }
    let work: Vec<u64> = Work::of(description)
        .each(0..description.neurons.len() as u32)
        .collect();
    let total = work.iter().sum::<u64>().max(1) as f64;
    for (node, work) in description.pinned_nodes().iter().zip(work) {
        if let Some(slot) = node
            .as_deref()
            .and_then(|name| names.get(name))
            .and_then(|&k| pinned.get_mut(k as usize))
        {
            *slot += work as f64 / total;
        }
    }
    pinned
}

/// The model's synapse parameters for a synapse spec.
fn synapse_params(spec: &SynapseSpec, description: &NetworkDescription, frozen: bool) -> SynapseParams {
    let params = SynapseParams {
        decay: spec.decay,
        limit: spec.limit,
        stickiness: description.stickiness[&spec.stickiness],
        release: spec.release,
        learning: description.learning[&spec.learning].clone(),
        rule: description
            .learning
            .keys()
            .position(|name| *name == spec.learning)
            .and_then(|i| u16::try_from(i).ok())
            .unwrap_or(u16::MAX),
        weight_noise: spec.weight_noise,
        normalize: spec.normalize,
        normalization: spec.normalization,
        scaling: spec.scaling,
        current: spec.current,
        short_term: spec.short_term,
    };
    if frozen {
        SynapseParams {
            learning: LearningRule::None,
            normalize: false,
            scaling: None,
            ..params
        }
    } else {
        params
    }
}

/// A neuron's parameters, receptors and release; with plasticity frozen, without intrinsic plasticity,
/// homeostasis or three-factor learning.
fn neuron_params(d: &spikes_dna::NeuronView<'_>, frozen: bool, pulls: bool) -> Population {
    let mut params = d.params().clone();
    let mut receptors = d.receptors().to_vec();
    if frozen {
        params.intrinsic.learning_mv = 0.0;
        params.intrinsic.homeostasis = None;
        for r in &mut receptors {
            r.three_factor = None;
        }
    }
    (params, receptors, d.release(), pulls)
}

/// Builds `description` into `rt`: one actor per neuron, placed by location; one route per neuron with
/// connection delays `length / conduction speed` (at least `min_delay`; a connection is straight, or takes the shortest way
/// inside the description's shape); synapses on the receiving neurons.
///
/// # Panics
/// If the description refers to undefined neurons, learning functions or stickiness functions (a description
/// from [`spikes_dna::parse`] never does).
pub fn build(rt: &mut Runtime, description: &NetworkDescription, options: &BuildOptions) -> Network {
    let n = description.neurons.len() as u32;
    let names = Arc::new(description.neurons.names());

    // Parameter tables, shared by all neurons. A population is a distinct combination of dynamics, receptors and
    // modulator release. The neurons of a description's population are all alike, so its first one stands for them.
    let mut population_table: Table<Population> = Table::new();
    let mut synapse_table: Table<SynapseParams> = Table::new();
    let felt = description.body.as_ref().filter(|b| b.is_felt());
    let is_muscle = |i: u32| felt.is_some_and(|b| b.muscles.iter().any(|m| m.neurons.position(i).is_some()));
    let mut kind_of = |i: u32| {
        let d = description.neurons.get(i as usize).expect("a neuron of the network");
        Kind {
            population: population_table.insert(neuron_params(&d, options.freeze_plasticity, is_muscle(i))),
            conduction_m_per_s: d.conduction_m_per_s(),
            inhibitory: d.inhibitory(),
        }
    };
    let kinds = Kinds {
        listed: (0..description.neurons.listed().len() as u32)
            .map(&mut kind_of)
            .collect(),
        populations: (description.neurons.populations().filter(|p| p.count > 0))
            .map(|p| (p.first, kind_of(p.first)))
            .collect(),
    };
    let mut table = |params: SynapseParams| {
        u16::try_from(synapse_table.insert(params)).expect("fewer than 65,536 distinct synapse parameter sets")
    };
    // Each connection's synapse parameters; and a plain synapse with each learning rule, for connections made
    // during a run.
    let connection_params: Vec<u16> = description
        .connections
        .iter()
        .map(|c| table(synapse_params(&c.synapse, description, options.freeze_plasticity)))
        .collect();
    let new_params: HashMap<String, u16> = description
        .learning
        .keys()
        .map(|name| {
            let mut plain = SynapseSpec::plain(1.0);
            plain.learning.clone_from(name);
            (
                name.clone(),
                table(synapse_params(&plain, description, options.freeze_plasticity)),
            )
        })
        .collect();
    // Each modulator: whether any receptor uses it for a direct potential, and integrates it over time
    // (three-factor learning or weight decay).
    let uses = |k: usize, effect: &dyn Fn(&spikes_model::Receptor) -> bool| {
        population_table
            .items
            .iter()
            .flat_map(|(_, receptors, ..)| receptors)
            .any(|r| usize::from(r.modulator) == k && effect(r))
    };
    let modulators: Arc<Vec<ModulatorKind>> = Arc::new(
        description
            .modulators
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let direct = uses(k, &|r| r.direct_mv != 0.0);
                let integrated = uses(k, &|r| r.three_factor.is_some() || r.decay != 0.0);
                ModulatorKind::from_description(m, direct, integrated)
            })
            .collect(),
    );
    if !modulators.is_empty() {
        rt.add_field(ModulatorField::new(Arc::clone(&modulators)));
    }
    // Where the muscles' spikes go. (The body itself comes after the neurons, whose IDs it doesn't change so.)
    let body = felt.map(|_| rt.add_group(&[]));
    let pull_delay = crate::body::PULL_DELAY.max(rt.node_delay());
    let (mut neurons, mut receptors, mut releases, mut pulls) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (neuron, own, release, muscle) in population_table.items {
        neurons.push(neuron);
        receptors.push(own);
        releases.push(release);
        pulls.push(body.filter(|_| muscle).map(|body| (body, pull_delay)));
    }
    let params = Arc::new(NetworkParams {
        neurons,
        receptors,
        releases,
        pulls,
        modulators,
        synapses: synapse_table.items,
        record_weights: options.record_weights,
        weight_events: Arc::new(AtomicBool::new(true)),
        plasticity_schedule: Vec::new(),
    });

    // Neurons, placed so that nearby neurons share a partition, and partitions get equal work: a neuron's work is
    // mostly its incoming connections. `own`: this node's, ascending, each with its work.
    let threads = if options.threads == 0 { cores() } else { options.threads };
    let work = Work::of(description);
    let make = |i: u32, place: [f64; 3]| NeuronActor::new(Arc::clone(&params), kinds.of(i).population, place);
    let (ids, own, locations) = match description.placement {
        Placement::ByNeuron => {
            let locations = Locations::all(&description.neurons, description.shape.as_ref(), threads);
            let work: Vec<u64> = work.each(0..n).collect();
            let ids = one_by_one(rt, description, &options.nodes, locations.places(), &work, make);
            let own: Vec<(u32, u64)> = ((0u32..).zip(ids.iter()).zip(work))
                .filter(|&((_, id), _)| rt.is_local(id))
                .map(|((i, _), work)| (i, work))
                .collect();
            (ids, own, Some(locations))
        }
        Placement::ByArea => {
            let (ids, own) = by_area(rt, description, &work, make);
            (ids, own, None)
        }
    };
    if let Some(group) = body
        && let Some(body) = Body::of(description, |i| ids.at(i), options.body_tick)
    {
        let body = rt.spawn_replicated(body);
        rt.join_group(group, body);
    }

    // On a cluster, a neuron's targets may all be on other nodes: every neuron sends along its route (an empty one costs a
    // lookup per spike). Alone, only the neurons with targets do: it's switched on when a neuron gains a connection.
    let clustered = rt.placement().nodes() > 1;
    rt.set_jitter(options.jitter);

    // Connections: synapses on the receiver, route edges with them (the runtime keeps a route's edges with their
    // targets). On a node of a cluster only the connections onto this node's neurons are made. The senders' nodes learn
    // where their routes reach afterwards (`Runtime::reached_from_elsewhere`).
    let connection_keys: Arc<[u64]> = description.connection_keys().into();
    let made = Connecting {
        description,
        params: &params,
        ids: &ids,
        kinds: &kinds,
        locations,
        synapse_params: &connection_params,
        keys: &connection_keys,
        seed: options.seed,
        min_delay: options.min_delay,
    }
    .make(&own, threads);
    let mut synapse_count = 0;
    let mut shortest = u32::MAX;
    let mut synapse_runs = BuiltRuns::default();
    let mut edges = Vec::with_capacity(made.len());
    for made in made {
        synapse_count += made.edges.edges.len() as u64;
        shortest = made.edges.edges.iter().map(|e| e.delay_ns).fold(shortest, u32::min);
        edges.push(made.edges);
        for receiver in made.receivers {
            let actor = (rt.actor_mut::<NeuronActor>(ids.at(receiver.index))).expect("receivers are on this node");
            actor.synapses = receiver.synapses;
            *actor.pre = receiver.senders;
            actor.sends = clustered;
            synapse_runs.push(receiver.index, &receiver.runs);
        }
    }
    for sender in rt.add_edges(n, |i| ids.at(i), edges, threads) {
        if let Some(actor) = rt.actor_mut::<NeuronActor>(ids.at(sender)) {
            actor.sends = true;
        }
    }
    let not_in_steps = options.time_step.and_then(|step| {
        let populations = kinds.iter().map(|(first, kind)| (first, kind.population));
        let shortest = SimDuration::from_nanos(u64::from(shortest));
        if !matches!(options.jitter, Jitter::None) {
            Some("delays have random timing noise".to_string())
        } else if own.len() > MOST_NEURONS_IN_STEPS * rt.shards() {
            Some(format!(
                "there are more than {MOST_NEURONS_IN_STEPS} neurons to a thread"
            ))
        } else if shortest < step {
            Some(format!("a connection takes only {shortest}"))
        } else {
            steps::why_not(description, &params, step, populations, &connection_params)
        }
    });
    let time_step = options.time_step.filter(|_| not_in_steps.is_none());
    let mut network = Network {
        ids,
        params,
        synapse_count,
        time_step,
        not_in_steps,
        wiring: Arc::new(Wiring {
            params: new_params,
            min_delay: options.min_delay,
            shape: description.shape.clone(),
        }),
        names,
        connection_keys,
        synapse_runs: Arc::new(synapse_runs),
    };
    if !clustered {
        network.agree_on_steps(rt, None);
    }
    network
}

/// Whether the runtime has to find neurons by their places: only for modulators, which spread through space. (It takes more
/// than 80 bytes for each neuron.)
fn needs_positions(description: &NetworkDescription) -> bool {
    !description.modulators.is_empty()
}

/// Adds the neurons in the description's order, each in the partition for its place. Returns their IDs.
fn one_by_one(
    rt: &mut Runtime,
    description: &NetworkDescription,
    nodes: &HashMap<String, u32>,
    places: &[[f64; 3]],
    work: &[u64],
    make: impl Fn(u32, [f64; 3]) -> NeuronActor,
) -> NeuronIds {
    // Neurons pinned to a node get that node's partitions (on a cluster, when its nodes are named).
    let placement = rt.placement().clone();
    let pins: Vec<Option<(u32, u32)>> = if placement.nodes() > 1 && !nodes.is_empty() && description.pins_any() {
        description
            .pinned_nodes()
            .into_iter()
            .map(|node| {
                let k = *nodes.get(node.as_deref()?)?;
                (k < placement.nodes()).then(|| placement.partitions_of(k, rt.partitions()))
            })
            .collect()
    } else {
        Vec::new()
    };
    let partitions = if pins.iter().any(Option::is_some) {
        spatial_partitions_pinned(places, work, &pins, rt.partitions())
    } else {
        spatial_partitions_weighted(places, work, rt.partitions())
    };
    let spreads = needs_positions(description);
    let ids: Vec<ActorId> = ((0..).zip(places).zip(partitions))
        .map(|((i, &place), partition)| {
            let id = rt.spawn_in_with(partition, || make(i, place));
            if spreads {
                rt.set_position(id, place);
            }
            id
        })
        .collect();
    NeuronIds::new(ids.into_iter())
}

/// Adds the neurons partition by partition, dividing the network by area ([`Divided`]). Returns their IDs, and which are on
/// this node, ascending, each with its expected work.
fn by_area(
    rt: &mut Runtime,
    description: &NetworkDescription,
    work: &Work,
    make: impl Fn(u32, [f64; 3]) -> NeuronActor,
) -> (NeuronIds, Vec<(u32, u64)>) {
    let neurons = &description.neurons;
    let divided = Divided::new(neurons, work, rt.partitions());
    let mut runs: Vec<(u32, u32, ActorId)> = Vec::new();
    for p in 0..rt.partitions() {
        let here = divided.within(p);
        let count = here.iter().map(|run| run.len() as u32).sum();
        // (They are asked for in order.)
        let mut next = here.iter().cloned().flatten();
        let blocks = rt.spawn_many_in(Partition(p), count, |_| {
            let i = next.next().expect("as many as counted");
            make(i, neurons.place(i))
        });
        // Each run's first neuron gets the next place in the partition's blocks. (A run may go on in the next block.)
        let mut blocks = blocks.into_iter();
        let mut open: Option<(ActorId, u32)> = None;
        for run in here {
            let mut first = run.start;
            while first < run.end {
                let (id, room) = open
                    .take()
                    .or_else(|| blocks.next())
                    .expect("as many places as neurons");
                let count = room.min(run.end - first);
                runs.push((first, count, id));
                first += count;
                if count < room {
                    let next = u32::from(id.index_in_block()) + count;
                    open = Some((ActorId::from_parts(id.block(), next as u16), room - count));
                }
            }
        }
    }
    let placement = rt.placement();
    let (first, end) = placement.partitions_of(placement.node, rt.partitions());
    let own = divided.among(first..end);
    drop(divided);
    let ids = NeuronIds::in_runs(neurons.len() as u32, runs);
    let own: Vec<(u32, u64)> = own.ranges().flat_map(|run| run.clone().zip(work.each(run))).collect();
    if needs_positions(description) {
        for &(i, _) in &own {
            rt.set_position(ids.at(i), neurons.place(i));
        }
    }
    (ids, own)
}
