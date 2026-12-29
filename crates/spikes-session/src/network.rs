//! What a built network looks like from outside: dense neuron indices, names, positions and synapses.

use std::sync::Arc;

use spikes_dna::{NetworkDescription, NeuronNames};
use spikes_network::{Network, NeuronIds};
use tempo_runtime::ActorId;

/// Networks with more synapses than this don't list them (in summaries, over the API, in the UI).
pub const SYNAPSE_LIST_LIMIT: u64 = 500_000;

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
            ids: net.ids.clone(),
        }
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
        }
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

/// Cells per axis of the spatial grid.
pub const GRID: u32 = 16;

fn corners(neurons: &NeuronList) -> [[f64; 3]; 2] {
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for position in neurons.positions() {
        for a in 0..3 {
            low[a] = low[a].min(position[a]);
            high[a] = high[a].max(position[a]);
        }
    }
    [low, high]
}
