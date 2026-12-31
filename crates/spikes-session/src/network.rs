//! What a built network looks like from outside: dense neuron indices, names, positions and synapses.

use std::sync::Arc;

use rand::{RngExt, SeedableRng};
use rand_xoshiro::Xoshiro256PlusPlus;
use spikes_dna::{NetworkDescription, NeuronNames};
use spikes_network::{Network, NeuronIds};
use tempo_runtime::{ActorId, SimDuration, parallel};

/// Networks with more synapses than this don't list them (in summaries, over the API, in the UI).
pub const SYNAPSE_LIST_LIMIT: u64 = 500_000;

/// Bigger networks don't list their neurons over the API, and so in the UI, but their populations and about so many of their
/// neurons (see [`NetworkInfo::shown`]).
pub const NEURON_LIST_LIMIT: usize = 50_000;

/// One neuron.
#[derive(Clone, Debug, PartialEq)]
pub struct NeuronInfo {
    /// Dense index, in description order.
    pub index: u32,
    /// Name (`nid`).
    pub name: String,
    /// Its population (empty for a neuron listed on its own).
    pub population: String,
    /// Dynamics class, e.g. `monostable_integrator`.
    pub kind: &'static str,
    /// Soma position in µm.
    pub position: [f64; 3],
    /// Whether its outgoing connections default to inhibitory.
    pub inhibitory: bool,
    /// Each spike's amplitude in mV (its `spike_potential`): what a spike delivers before a synapse's sign and
    /// weight.
    pub spike_mv: f32,
}

/// A population: neurons one after another that differ only in name and position.
#[derive(Clone, Debug, PartialEq)]
pub struct PopulationInfo {
    pub name: String,
    /// The index of its first neuron.
    pub first: u32,
    /// How many it has.
    pub count: u32,
    /// Their names, if they aren't `<name>-0`, `<name>-1`, …
    pub names: Option<Vec<String>>,
    /// Dynamics class.
    pub kind: &'static str,
    /// Whether their outgoing connections default to inhibitory.
    pub inhibitory: bool,
    /// Each spike's amplitude in mV.
    pub spike_mv: f32,
}

/// One synapse, as built.
#[derive(Clone, Debug, PartialEq)]
pub struct SynapseInfo {
    /// The receiving neuron's index.
    pub post: u32,
    /// The synapse's index on the receiving neuron.
    pub synapse: u32,
    /// The sending neuron's index.
    pub pre: u32,
    /// Initial weight.
    pub weight: f32,
    /// Inhibitory or excitatory.
    pub inhibitory: bool,
    /// How long after a spike of the sender it arrives, ns, if known.
    pub delay_ns: Option<u32>,
}

/// A network's neurons, by index: those of its description, which this shares, with each [`NeuronInfo`] made when asked for.
#[derive(Clone, Debug)]
pub struct NeuronList(List);

#[derive(Clone, Debug)]
enum List {
    Described(Arc<NeuronNames>),
    /// As recorded (a replay).
    Listed(Vec<NeuronInfo>),
}

impl Default for NeuronList {
    fn default() -> Self {
        Self(List::Listed(Vec::new()))
    }
}

impl NeuronList {
    /// How many.
    pub fn len(&self) -> usize {
        match &self.0 {
            List::Described(names) => names.len(),
            List::Listed(neurons) => neurons.len(),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Neuron `index`.
    pub fn get(&self, index: u32) -> Option<NeuronInfo> {
        match &self.0 {
            List::Described(names) => {
                let neuron = names.neurons().get(index as usize)?;
                Some(NeuronInfo {
                    index,
                    name: neuron.id().into_owned(),
                    population: neuron.population().unwrap_or_default().to_string(),
                    kind: neuron.params().kind.name(),
                    position: neuron.location_um(),
                    inhibitory: neuron.inhibitory(),
                    spike_mv: neuron.params().spike_mv as f32,
                })
            }
            List::Listed(neurons) => neurons.get(index as usize).cloned(),
        }
    }

    /// Neuron `index`'s position in µm.
    pub fn position(&self, index: u32) -> Option<[f64; 3]> {
        match &self.0 {
            List::Described(names) => names.neurons().get(index as usize).map(|n| n.location_um()),
            List::Listed(neurons) => neurons.get(index as usize).map(|n| n.position),
        }
    }

    /// Every neuron, in order.
    pub fn iter(&self) -> impl Iterator<Item = NeuronInfo> + '_ {
        (0..self.len() as u32).map(|i| self.get(i).expect("in range"))
    }

    /// The index of the neuron with this name.
    pub fn index(&self, name: &str) -> Option<u32> {
        match &self.0 {
            List::Described(names) => names.index(name),
            List::Listed(neurons) => neurons.iter().position(|n| n.name == name).map(|i| i as u32),
        }
    }

    /// The populations, in order.
    pub fn populations(&self) -> Vec<PopulationInfo> {
        match &self.0 {
            List::Described(names) => (names.neurons().populations())
                .map(|p| PopulationInfo {
                    name: p.name.to_string(),
                    first: p.first,
                    count: p.count,
                    names: p.names.map(<[String]>::to_vec),
                    kind: p.template.params.kind.name(),
                    inhibitory: p.template.inhibitory,
                    spike_mv: p.template.params.spike_mv as f32,
                })
                .collect(),
            List::Listed(neurons) => {
                let alike = |a: &NeuronInfo, b: &NeuronInfo| {
                    (&a.population, a.kind, a.inhibitory, a.spike_mv.to_bits())
                        == (&b.population, b.kind, b.inhibitory, b.spike_mv.to_bits())
                };
                (neurons.chunk_by(alike))
                    .filter(|members| !members[0].population.is_empty())
                    .map(|members| {
                        let first = &members[0];
                        let numbered = |(i, n): (usize, &NeuronInfo)| {
                            (n.name.strip_prefix(first.population.as_str()))
                                .and_then(|rest| rest.strip_prefix('-'))
                                .is_some_and(|number| number == i.to_string())
                        };
                        let own = !members.iter().enumerate().all(numbered);
                        PopulationInfo {
                            name: first.population.clone(),
                            first: first.index,
                            count: members.len() as u32,
                            names: own.then(|| members.iter().map(|n| n.name.clone()).collect()),
                            kind: first.kind,
                            inhibitory: first.inhibitory,
                            spike_mv: first.spike_mv,
                        }
                    })
                    .collect()
            }
        }
    }

    fn positions(&self) -> impl Iterator<Item = [f64; 3]> + '_ {
        (0..self.len() as u32).map(|i| self.position(i).expect("in range"))
    }
}

/// A built network, indexed densely.
#[derive(Clone, Debug, Default)]
pub struct NetworkInfo {
    /// Neurons by index.
    pub neurons: NeuronList,
    /// Synapses, grouped by receiving neuron: all of them, up to [`SYNAPSE_LIST_LIMIT`]; none beyond (ask a neuron
    /// for its own).
    pub synapses: Vec<SynapseInfo>,
    /// How many synapses there are.
    pub synapse_count: u64,
    /// Modulator names, by modulator index.
    pub modulators: Vec<String>,
    /// Learning rules new connections can use.
    pub learning_rules: Vec<String>,
    /// The description's sets: name and members (neuron indices), in description order.
    pub sets: Vec<(String, spikes_dna::NeuronRuns)>,
    /// The length of the steps that all neurons are computed in together, if they are.
    pub time_step: Option<SimDuration>,
    /// Why they aren't, although it was asked for.
    pub not_in_steps: Option<String>,
    /// What the network has to fit in, if the description says.
    pub shape: Option<spikes_dna::Shape>,
    /// The body that its muscles bend, if the description gives one.
    pub body: Option<spikes_dna::Body>,
    ids: NeuronIds,
    /// The corners of the box around all neurons.
    corners: [[f64; 3]; 2],
}

impl NetworkInfo {
    /// The network's neurons, and its synapses as given (every node's, on a cluster; see `synapse_rows`).
    pub(crate) fn new(net: &Network, description: &NetworkDescription, rows: &[spikes_record::SynapseRow]) -> Self {
        let neurons = NeuronList(List::Described(Arc::clone(net.names())));
        let index_of = |raw: u64| net.index(ActorId::from_raw(raw)).unwrap_or(u32::MAX);
        let mut synapses: Vec<SynapseInfo> = rows
            .iter()
            .map(|r| SynapseInfo {
                post: index_of(r.post),
                synapse: r.synapse,
                pre: index_of(r.pre),
                weight: r.weight,
                inhibitory: r.inhibitory,
                delay_ns: r.delay_ns,
            })
            .collect();
        // Grouped by receiving neuron, in synapse order, whichever node each came from.
        synapses.sort_by_key(|s| (s.post, s.synapse));
        Self {
            corners: corners(&neurons),
            neurons,
            synapses,
            synapse_count: net.synapse_count,
            modulators: description.modulators.iter().map(|m| m.name.clone()).collect(),
            learning_rules: net.learning_rules(),
            sets: description
                .sets
                .iter()
                .map(|s| (s.name.clone(), s.members.clone()))
                .collect(),
            time_step: net.time_step,
            not_in_steps: net.not_in_steps.clone(),
            shape: description.shape.clone(),
            body: description.body.clone(),
            ids: net.ids.clone(),
        }
    }

    /// Its neurons with fewer places: the same as `net` has now ([`Network::keep_own_places`]).
    pub(crate) fn keep_places_of(&mut self, net: &Network) {
        self.neurons = NeuronList(List::Described(Arc::clone(net.names())));
    }

    /// The corners of the listed synapses that aren't straight, in the synapses' order (none for a straight one): inside the
    /// network's shape, each takes the shortest way (see [`spikes_dna::Shape::path`]). Nothing at all without a shape.
    pub fn corners_of_paths(&self) -> Vec<Vec<[f64; 3]>> {
        let Some(shape) = &self.shape else {
            return Vec::new();
        };
        let corners = |s: &SynapseInfo| {
            let (Some(a), Some(b)) = (self.neurons.position(s.pre), self.neurons.position(s.post)) else {
                return Vec::new(); // (a pruned one)
            };
            let path = shape.path(a, b);
            path[1..path.len() - 1].to_vec()
        };
        let some: Vec<&[SynapseInfo]> = self.synapses.chunks(2_000).collect();
        let each = |(): &mut (), some: &[SynapseInfo]| some.iter().map(corners).collect::<Vec<_>>();
        parallel::map(parallel::cores(), some, each).concat()
    }

    /// The actor behind neuron `index`.
    pub fn id(&self, index: u32) -> Option<ActorId> {
        self.ids.get(index)
    }

    /// A network for a replayed recording: neurons and synapses as recorded, played by the actors `ids`.
    pub(crate) fn replayed(neurons: Vec<NeuronInfo>, synapses: Vec<SynapseInfo>, ids: Vec<ActorId>) -> Self {
        let neurons = NeuronList(List::Listed(neurons));
        Self {
            corners: corners(&neurons),
            ids: NeuronIds::new(ids.into_iter()),
            neurons,
            synapse_count: synapses.len() as u64,
            synapses,
            modulators: Vec::new(),
            learning_rules: Vec::new(),
            sets: Vec::new(),
            time_step: None,
            not_in_steps: None,
            shape: None,
            body: None,
        }
    }

    /// The description's body, for a network whose neurons are numbered otherwise, as in a recording: with the muscles by
    /// their names here. None if a side has none here.
    pub(crate) fn recorded_body(&self, description: &NetworkDescription) -> Option<spikes_dna::Body> {
        let mut body = description.body.clone()?;
        let names = description.neurons.names();
        let mut here = vec![None; description.neurons.len()];
        for i in 0..self.neurons.len() as u32 {
            if let Some(there) = self.neurons.get(i).and_then(|n| names.index(&n.name)) {
                here[there as usize] = Some(i);
            }
        }
        let renumber = |neurons: &mut spikes_dna::NeuronRuns| {
            let mut found: Vec<u32> = neurons.iter().filter_map(|i| here[i as usize]).collect();
            found.sort_unstable();
            *neurons = found.into();
        };
        body.muscles.iter_mut().for_each(|m| renumber(&mut m.neurons));
        body.touch.iter_mut().for_each(|t| renumber(&mut t.neurons));
        // (Nothing asks what feels it bend.)
        body.stretch.clear();
        body.muscles.retain(|m| !m.neurons.is_empty());
        body.touch.retain(|t| !t.neurons.is_empty());
        let has = |side| body.muscles.iter().any(|m| m.side == side);
        (has(spikes_dna::BodySide::Back) && has(spikes_dna::BodySide::Belly)).then_some(body)
    }

    /// Whether [`Self::synapses`] lists every synapse.
    pub fn lists_synapses(&self) -> bool {
        self.synapses.len() as u64 == self.synapse_count
    }

    /// The index of the neuron behind actor `id`.
    pub fn index(&self, id: ActorId) -> Option<u32> {
        self.ids.index(id)
    }

    /// The actors behind all neurons.
    pub fn ids(&self) -> &NeuronIds {
        &self.ids
    }

    /// The neurons to list over the API: all of them, up to [`NEURON_LIST_LIMIT`]. Of a bigger network, those that are in no
    /// population, and about so many of the others: some of every population, picked at random from equal stretches of it
    /// (always the same ones).
    pub fn shown(&self) -> Vec<u32> {
        let n = self.neurons.len() as u32;
        if self.neurons.len() <= NEURON_LIST_LIMIT {
            return (0..n).collect();
        }
        let mut shown = Vec::new();
        let mut next = 0;
        for p in self.neurons.populations() {
            shown.extend(next..p.first);
            next = p.first + p.count;
            let count = u64::from(p.count);
            let some = (count * NEURON_LIST_LIMIT as u64)
                .div_ceil(u64::from(n))
                .max(count.min(ALL_OF_A_SMALL_ONE));
            let mut rng = Xoshiro256PlusPlus::seed_from_u64(u64::from(p.first));
            shown.extend((0..some).map(|k| {
                let stretch = k * count / some..(k + 1) * count / some;
                p.first + rng.random_range(stretch) as u32
            }));
        }
        shown.extend(next..n);
        shown
    }

    /// Neuron `index`'s spatial cell (for binned spike frames): a 16 × 16 × 16 grid over the network's bounding box,
    /// numbered `ix + 16·(iy + 16·iz)`.
    pub fn cell(&self, index: u32) -> u32 {
        let position = self.neurons.position(index).unwrap_or(self.corners[0]);
        let [low, high] = &self.corners;
        (0..3).rev().fold(0, |cell, a| {
            let extent = high[a] - low[a];
            let i = if extent > 0.0 {
                (((position[a] - low[a]) / extent * f64::from(GRID)) as u32).min(GRID - 1)
            } else {
                0
            };
            cell * GRID + i
        })
    }

    /// The index of the neuron with this name.
    pub fn by_name(&self, name: &str) -> Option<u32> {
        self.neurons.index(name)
    }

    /// The center of the neurons' positions (where the default modulator release site sits).
    pub fn centroid(&self) -> [f64; 3] {
        let n = self.neurons.len().max(1) as f64;
        let mut c = [0.0; 3];
        for position in self.neurons.positions() {
            for (c, p) in c.iter_mut().zip(position) {
                *c += p / n;
            }
        }
        c
    }
}

/// A population of up to so many neurons is shown whole (see [`NetworkInfo::shown`]).
const ALL_OF_A_SMALL_ONE: u64 = 200;

/// Cells per axis of the spatial grid.
pub const GRID: u32 = 16;

fn corners(neurons: &NeuronList) -> [[f64; 3]; 2] {
    if let List::Described(names) = &neurons.0
        && !names.neurons().are_listed()
    {
        // (A box around them does: nobody goes through a billion.)
        let (low, high) = names.neurons().corners().unwrap_or_default();
        return [low, high];
    }
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for position in neurons.positions() {
        for a in 0..3 {
            low[a] = low[a].min(position[a]);
            high[a] = high[a].max(position[a]);
        }
    }
    [low, high]
}
