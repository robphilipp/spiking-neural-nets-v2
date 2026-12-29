//! Building a runtime network from a [`NetworkDescription`].

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use spikes_dna::{NetworkDescription, Pattern, SynapseSpec};
use spikes_model::{LearningRule, NeuronParams, Receptor, Sign, SynapseParams};
use tempo_runtime::parallel::cores;
use tempo_runtime::placement::{spatial_partitions_pinned, spatial_partitions_weighted};
use tempo_runtime::{ActorId, Jitter, RouteId, SimDuration};

use crate::Runtime;
use crate::connect::Connecting;
use crate::messages::{ModulatorRef, NeuronRef};
use crate::modulators::{ModulatorField, ModulatorKind, ModulatorRelease};
use crate::neuron::{NetworkParams, NeuronActor};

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

/// What a kind of neuron (a population, or a neuron listed on its own) gives the connections it makes.
#[derive(Clone, Debug)]
pub(crate) struct Wire {
    pub(crate) conduction_m_per_s: f64,
    pub(crate) inhibitory: bool,
}

#[derive(Clone, Debug)]
struct Wiring {
    kinds: Vec<Wire>,
    /// Each neuron's kind and position.
    neurons: Vec<(u32, [f64; 3])>,
    /// Learning rule name → the parameter set of a plain synapse with it (for connections made during a run).
    params: HashMap<String, u16>,
    min_delay: SimDuration,
}

/// A neuron's synapses as runs of (connection index, how many).
pub(crate) type SynapseRuns = Box<[(u32, u32)]>;

/// A built network: its neurons, findable by the names in the description.
#[derive(Clone, Debug)]
pub struct Network {
    /// Neurons in description order.
    pub neurons: Vec<NeuronRef>,
    /// The shared parameter tables.
    pub params: Arc<NetworkParams>,
    /// Each neuron's outgoing route (every neuron has one, possibly empty, so connections can be added during a
    /// run).
    pub routes: Vec<RouteId>,
    /// Connections onto this node's neurons (on a cluster each node builds only those; without one, all of them).
    pub synapse_count: u64,
    /// What new connections need: positions, delays, signs and synapse parameter sets.
    wiring: Arc<Wiring>,
    names: Arc<spikes_dna::NeuronNames>,
    /// (actor ID, neuron index), by ID.
    indices: Arc<Vec<(ActorId, u32)>>,
    /// Each connection's key ([`spikes_dna::NetworkDescription::connection_keys`]).
    connection_keys: Arc<[u64]>,
    /// Each neuron's synapses (built ones; those added during a run follow) as runs of (connection, how many), in
    /// the order they are stored.
    synapse_runs: Arc<Vec<SynapseRuns>>,
}

impl Network {
    /// The neuron with this name.
    pub fn neuron(&self, name: &str) -> Option<NeuronRef> {
        self.neurons.get(self.names.index(name)? as usize).copied()
    }

    /// The index (in description order) of the neuron with this ID.
    pub fn index(&self, id: ActorId) -> Option<u32> {
        let i = self.indices.binary_search_by_key(&id, |&(id, _)| id).ok()?;
        Some(self.indices[i].1)
    }

    /// The name of the neuron with this ID.
    pub fn name(&self, id: ActorId) -> Option<std::borrow::Cow<'_, str>> {
        self.names.name(self.index(id)?)
    }

    /// The key of the connection that made each of neuron `index`'s first `count` synapses
    /// ([`spikes_dna::NetworkDescription::connection_keys`]); [`Self::ADDED_DURING_RUN`] for synapses past the built
    /// ones.
    pub fn synapse_connections(&self, index: u32, count: usize) -> Vec<u64> {
        let mut keys = Vec::with_capacity(count);
        if let Some(runs) = self.synapse_runs.get(index as usize) {
            for &(c, n) in runs.iter() {
                let key = self.connection_keys[c as usize];
                keys.extend(std::iter::repeat_n(key, n as usize));
            }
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
        let (&(from_kind, from_at), &(to_kind, to_at)) = (w.neurons.get(pre)?, w.neurons.get(post)?);
        let from = &w.kinds[from_kind as usize];
        let _ = to_kind;
        let distance_um = from_at
            .iter()
            .zip(&to_at)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            .sqrt();
        let delay = (SimDuration::from_millis_f64(SynapseSpec::DEFAULT_DELAY_MS)
            + SimDuration::from_micros_f64(distance_um / from.conduction_m_per_s))
        .max(w.min_delay);
        let params = *w.params.get(learning.unwrap_or("flat"))?;
        Some(NewConnection {
            delay,
            sign: if from.inhibitory {
                Sign::Inhibitory
            } else {
                Sign::Excitatory
            },
            params,
        })
    }

    /// The learning rules new connections can use.
    pub fn learning_rules(&self) -> Vec<String> {
        let mut names: Vec<String> = self.wiring.params.keys().cloned().collect();
        names.sort();
        names
    }

    /// The neurons whose names satisfy `matches`, in description order.
    pub fn matching(&self, matches: impl Fn(&str) -> bool) -> Vec<NeuronRef> {
        self.neurons
            .iter()
            .zip(0u32..)
            .filter(|&(_, i)| self.names.name(i).is_some_and(|name| matches(&name)))
            .map(|(&n, _)| n)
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

/// A population: dynamics, receptors, and modulator release on spiking.
type Population = (NeuronParams, Vec<Receptor>, Option<(u16, f64)>);

/// Each neuron's expected work, for placement: 1, plus its expected incoming connections (a connection with
/// `within` is counted as if the radius took in every sender).
fn expected_work(description: &NetworkDescription) -> Vec<u64> {
    let mut work = vec![1u64; description.neurons.len()];
    for c in &description.connections {
        let senders = c.from.len() as u64;
        let each = match c.pattern {
            Pattern::AllToAll => senders,
            Pattern::OneToOne => 1,
            Pattern::FanIn(k) => u64::from(k).min(senders),
            Pattern::Random(p) => (p * senders as f64).round() as u64,
        };
        for post in c.to.iter() {
            work[post as usize] += each;
        }
    }
    work
}

/// How much of a description's expected work each of `nodes` nodes has pinned to it (0 to 1). `names`: which node each
/// node name of the description is, as in [`BuildOptions::nodes`].
pub fn pinned_work(description: &NetworkDescription, names: &HashMap<String, u32>, nodes: usize) -> Vec<f64> {
    let work = expected_work(description);
    let total = work.iter().sum::<u64>().max(1) as f64;
    let mut pinned = vec![0.0; nodes];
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
fn neuron_params(d: &spikes_dna::NeuronView<'_>, frozen: bool) -> (NeuronParams, Vec<Receptor>, Option<(u16, f64)>) {
    let mut params = d.params().clone();
    let mut receptors = d.receptors().to_vec();
    if frozen {
        params.intrinsic.learning_mv = 0.0;
        params.intrinsic.homeostasis = None;
        for r in &mut receptors {
            r.three_factor = None;
        }
    }
    (params, receptors, d.release())
}

/// Builds `description` into `rt`: one actor per neuron, placed by location; one route per neuron with
/// connection delays `distance / conduction speed` (at least `min_delay`); synapses on the receiving neurons.
///
/// # Panics
/// If the description refers to undefined neurons, learning functions or stickiness functions (a description
/// from [`spikes_dna::parse`] never does).
pub fn build(rt: &mut Runtime, description: &NetworkDescription, options: &BuildOptions) -> Network {
    let n = description.neurons.len();
    let names = description.neurons.names();

    // Parameter tables, shared by all neurons. A population is a distinct combination of dynamics, receptors and
    // modulator release. Each neuron of a description population shares its template: tables are filled once per
    // template (by address), not once per neuron.
    let mut population_table: Table<Population> = Table::new();
    let mut synapse_table: Table<SynapseParams> = Table::new();
    let mut kinds: Vec<Wire> = Vec::new();
    // Per template: (population, kind).
    let mut seen: HashMap<*const spikes_dna::NeuronDescription, (u32, u32)> = HashMap::new();
    let mut populations: Vec<u32> = Vec::with_capacity(n);
    let mut neuron_kinds: Vec<u32> = Vec::with_capacity(n);
    for d in description.neurons.iter() {
        let &mut (population, kind) = seen.entry(std::ptr::from_ref(d.template())).or_insert_with(|| {
            kinds.push(Wire {
                conduction_m_per_s: d.conduction_m_per_s(),
                inhibitory: d.inhibitory(),
            });
            (
                population_table.insert(neuron_params(&d, options.freeze_plasticity)),
                kinds.len() as u32 - 1,
            )
        });
        populations.push(population);
        neuron_kinds.push(kind);
    }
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
            .flat_map(|(_, receptors, _)| receptors)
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
    let (neurons, receptors, releases) = population_table.items.into_iter().fold(
        (Vec::new(), Vec::new(), Vec::new()),
        |(mut n, mut r, mut l), (neuron, receptors, release)| {
            n.push(neuron);
            r.push(receptors);
            l.push(release);
            (n, r, l)
        },
    );
    let params = Arc::new(NetworkParams {
        neurons,
        receptors,
        releases,
        modulators,
        synapses: synapse_table.items,
        record_weights: options.record_weights,
        weight_events: Arc::new(AtomicBool::new(true)),
        plasticity_schedule: Vec::new(),
    });

    // Neurons, placed so that nearby neurons share a partition, and partitions get equal work: a neuron's work is
    // mostly its incoming connections.
    let locations: Vec<[f64; 3]> = description.neurons.iter().map(|d| d.location_um()).collect();
    // Neurons pinned to a node get that node's partitions (on a cluster, when its nodes are named).
    let placement = rt.placement().clone();
    let pins: Vec<Option<(u32, u32)>> = if placement.nodes() > 1 && !options.nodes.is_empty() {
        description
            .pinned_nodes()
            .into_iter()
            .map(|node| {
                let k = *options.nodes.get(node.as_deref()?)?;
                (k < placement.nodes()).then(|| placement.partitions_of(k, rt.partitions()))
            })
            .collect()
    } else {
        Vec::new()
    };
    let work = expected_work(description);
    let partitions = if pins.iter().any(Option::is_some) {
        spatial_partitions_pinned(&locations, &work, &pins, rt.partitions())
    } else {
        spatial_partitions_weighted(&locations, &work, rt.partitions())
    };
    let ids: Vec<ActorId> = (0..n)
        .map(|i| {
            let actor = NeuronActor::new(Arc::clone(&params), populations[i], locations[i]);
            let id = rt.spawn_in(partitions[i], actor);
            rt.set_position(id, locations[i]);
            id
        })
        .collect();

    // Every neuron has a route. On a cluster, a neuron's targets may all be on other nodes: every neuron sends along its
    // route (an empty one costs a lookup per spike). Alone, only the neurons with targets do: it's switched on when a neuron
    // gains a connection.
    let routes: Vec<RouteId> = (ids.iter())
        .map(|&id| rt.add_route(id, Vec::new(), options.jitter))
        .collect();
    let clustered = rt.placement().nodes() > 1;

    // Connections: synapses on the receiver, route edges with them (the runtime keeps a route's edges with their
    // targets). On a node of a cluster only the connections onto this node's neurons are made. The senders' nodes learn
    // where their routes reach afterwards (`Runtime::reached_from_elsewhere`).
    let local: Vec<bool> = ids.iter().map(|&id| rt.is_local(id)).collect();
    let connection_keys: Arc<[u64]> = description.connection_keys().into();
    let threads = if options.threads == 0 { cores() } else { options.threads };
    let made = Connecting {
        description,
        params: &params,
        ids: &ids,
        locations: &locations,
        populations: &populations,
        neuron_kinds: &neuron_kinds,
        kinds: &kinds,
        synapse_params: &connection_params,
        keys: &connection_keys,
        seed: options.seed,
        min_delay: options.min_delay,
    }
    .make(&local, &work, threads);
    let mut synapse_count = 0;
    let mut synapse_runs: Vec<SynapseRuns> = vec![SynapseRuns::default(); n];
    let mut edges = Vec::with_capacity(made.len());
    for made in made {
        synapse_count += made.edges.edges.len() as u64;
        edges.push(made.edges);
        for receiver in made.receivers {
            let i = receiver.index as usize;
            let actor = (rt.actor_mut::<NeuronActor>(ids[i])).expect("receivers are on this node");
            actor.synapses = receiver.synapses;
            *actor.pre = receiver.senders;
            actor.out = clustered.then_some(routes[i]);
            synapse_runs[i] = receiver.runs;
        }
    }
    for sender in rt.add_edges(n as u32, |i| routes[i as usize], edges, threads) {
        if let Some(actor) = rt.actor_mut::<NeuronActor>(ids[sender as usize]) {
            actor.out = Some(routes[sender as usize]);
        }
    }
    let wiring = Wiring {
        kinds,
        neurons: neuron_kinds.into_iter().zip(locations).collect(),
        params: new_params,
        min_delay: options.min_delay,
    };

    let neurons: Vec<NeuronRef> = ids.iter().map(|&id| NeuronRef::new(id)).collect();
    let mut indices: Vec<(ActorId, u32)> = ids.iter().copied().zip(0u32..).collect();
    indices.sort_unstable();
    Network {
        params,
        routes,
        synapse_count,
        wiring: Arc::new(wiring),
        names: Arc::new(names),
        indices: Arc::new(indices),
        neurons,
        connection_keys,
        synapse_runs: Arc::new(synapse_runs),
    }
}
