//! The network description: what a `.boo` file says, with units converted, types and overrides applied, and every
//! reference resolved (see `docs/plans/dna/README.md`).

use std::collections::BTreeMap;

use spikes_model::{
    LearningRule, NeuronParams, Receptor, Release, ShortTerm, Sign, Stickiness, SynapticCurrent, WeightDecay,
    WeightLimit,
};

use crate::{NeuronRuns, Span};

/// A whole network.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NetworkDescription {
    /// Machines the network may run on besides the engine itself (`nodes`), for pinning neurons with `node=`.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// Every neuron: listed ones (`neurons`), then each population's (`populations`), in order.
    pub neurons: crate::Neurons,
    /// Populations: which ranges of `neurons` they are.
    #[serde(default)]
    pub populations: Vec<PopulationDescription>,
    /// Named sets of neurons (`sets`).
    #[serde(default)]
    pub sets: Vec<SetDescription>,
    /// Connections (`connections`), expanded when the network is built: in order, and for each receiving neuron by
    /// receiving neuron.
    pub connections: Vec<ConnectionDescription>,
    /// Learning rules by name (`learning_rules`); `flat` (no learning) is always defined.
    pub learning: BTreeMap<String, LearningRule>,
    /// Weight-stickiness functions by name (`stickiness`); `none` is always defined.
    pub stickiness: BTreeMap<String, Stickiness>,
    /// Neuromodulators (`modulators`), in definition order: receptors and releases refer to them by index.
    pub modulators: Vec<ModulatorDescription>,
    /// What seeds each receiving neuron's random draws (`wiring`).
    #[serde(default)]
    pub wiring: WiringSeed,
    /// How neurons are divided among shards and machines (`placement`).
    #[serde(default)]
    pub placement: Placement,
    /// The length in ms of the steps that neurons are computed in together (`time_step`), if they are to be: `None`
    /// computes each event at its own time.
    #[serde(default)]
    pub time_step_ms: Option<f64>,
    /// What every neuron is inside of (`shape`), if anything.
    #[serde(default)]
    pub shape: Option<crate::Shape>,
    /// The body that its muscles bend (`body`), if any.
    #[serde(default)]
    pub body: Option<crate::Body>,
    /// The random input that neurons get all the time (`background`), those with the same together. A neuron with several
    /// is in several.
    #[serde(default)]
    pub background: Vec<Background>,
}

/// Random input that neurons get all the time, each at times of its own.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Background {
    /// Mean rate for each neuron, in Hz (`rate`).
    pub rate_hz: f64,
    /// Each input, in mV (`input`).
    pub input_mv: f64,
    /// Which neurons they are, in ascending order.
    pub neurons: crate::NeuronRuns,
}

/// What seeds the random draws (weights, random patterns) of each connection onto each receiving neuron (`wiring`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WiringSeed {
    /// The connection's place in the list and the receiver's place among the neurons (`by_position`): adding a
    /// neuron or a connection above others changes their draws.
    #[default]
    ByPosition,
    /// The connection's senders, receivers and pattern, and the receiver's name (`by_name`): adding neurons or
    /// connections leaves the others' draws as they were.
    ByName,
}

/// How neurons are divided among shards and machines (`placement`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Placement {
    /// Each neuron by its place (`by_neuron`): every machine knows all of them.
    #[default]
    ByNeuron,
    /// By patches of neurons that are close together (`by_area`): a machine knows only those in its area and near it. Random
    /// places in a box follow from the neurons' numbers ([`crate::Scattered`]).
    ByArea,
}

/// A neuromodulator: how it spreads from a release and how fast it is cleared.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModulatorDescription {
    /// Name.
    pub name: String,
    /// Clearance time constant in ms (`clearance_time`).
    pub clearance_ms: f64,
    /// Reach in µm (`reach`; infinite by default).
    pub radius_um: f64,
    /// Spreading speed in m/s (`speed`; infinite, i.e. instantaneous, by default).
    pub speed_m_per_s: f64,
    /// Delay from release to the start of spreading, in ms (`latency`; default 1 ms). With several shards it must be
    /// at least the lookahead, so every shard learns of a release before it reaches any neuron.
    pub latency_ms: f64,
    /// Spatial falloff length in µm (`falloff`): amplitude × `exp(−distance/len)`; `None` means no falloff.
    pub falloff_um: Option<f64>,
}

/// One neuron: its type's settings with its own overrides applied, and where it is.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NeuronDescription {
    /// Its name.
    pub id: String,
    /// The node it's pinned to (`node`), if any.
    #[serde(default)]
    pub node: Option<String>,
    /// Default sign of its outgoing connections (`inhibitory`).
    pub inhibitory: bool,
    /// Dynamics parameters.
    pub params: NeuronParams,
    /// Axon conduction speed in m/s (`conduction_speed`): connection delays add `distance / speed`.
    pub conduction_m_per_s: f64,
    /// Soma position in µm, cartesian.
    pub location_um: [f64; 3],
    /// Neuromodulator receptors (`receptors`).
    pub receptors: Vec<Receptor>,
    /// Modulator released when this neuron spikes, and how much (`releases`).
    pub release: Option<(u16, f64)>,
    /// Where it is defined.
    pub span: Span,
}

/// A value drawn for each connection when the network is built (with the network's seed), or fixed.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WeightSpec {
    /// A fixed value.
    Fixed(f64),
    /// Uniform in `[low, high)` (`uniform(low, high)`).
    Uniform {
        /// Lower end.
        low: f64,
        /// Upper end.
        high: f64,
    },
    /// Normal (`normal(mean, sd)`).
    Normal {
        /// Mean.
        mean: f64,
        /// Standard deviation.
        sd: f64,
    },
}

/// Everything about a synapse: a synapse type's settings with a connection's overrides applied.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SynapseSpec {
    /// Initial weight.
    pub weight: WeightSpec,
    /// The weight decay relaxes toward; `None`: the initial weight.
    pub equilibrium: Option<WeightSpec>,
    /// Excitatory or inhibitory; `None`: from the sending neuron's `inhibitory`.
    pub sign: Option<Sign>,
    /// Synaptic delay in ms; the connection's delay adds `distance / conduction speed`.
    pub delay_ms: f64,
    /// Learning rule name (`flat`: none).
    pub learning: String,
    /// Stickiness function name (`none`: none).
    pub stickiness: String,
    /// Weight decay toward the equilibrium.
    pub decay: WeightDecay,
    /// Weight bounds.
    pub limit: WeightLimit,
    /// Stochastic transmitter release.
    pub release: Option<Release>,
    /// Noise added to the weight at each signal.
    pub weight_noise: f64,
    /// Synaptic normalization: the receiver holds the total weight of its normalized synapses fixed.
    #[serde(default)]
    pub normalize: bool,
    /// How normalization works.
    #[serde(default)]
    pub normalization: spikes_model::Normalization,
    /// Synaptic scaling: the receiver steers its rate by scaling these weights.
    #[serde(default)]
    pub scaling: Option<spikes_model::Scaling>,
    /// A slow synapse's current (NMDA-like), if any.
    #[serde(default)]
    pub current: Option<SynapticCurrent>,
    /// Tsodyks–Markram short-term plasticity, if any.
    #[serde(default)]
    pub short_term: Option<ShortTerm>,
}

impl SynapseSpec {
    /// Synaptic delay of a synapse nothing says anything about, ms.
    pub const DEFAULT_DELAY_MS: f64 = 0.5;

    /// A plain synapse: no learning, decay, limits, release or noise.
    pub fn plain(weight: f64) -> Self {
        Self {
            weight: WeightSpec::Fixed(weight),
            equilibrium: None,
            sign: None,
            delay_ms: Self::DEFAULT_DELAY_MS,
            learning: "flat".into(),
            stickiness: "none".into(),
            decay: WeightDecay::None,
            limit: WeightLimit::Unbounded,
            release: None,
            weight_noise: 0.0,
            normalize: false,
            normalization: spikes_model::Normalization::default(),
            scaling: None,
            current: None,
            short_term: None,
        }
    }
}

/// How a connection's senders and receivers are paired.
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Pattern {
    /// Every sender to every receiver.
    AllToAll,
    /// The i-th sender to the i-th receiver.
    OneToOne,
    /// Each receiver gets this many inputs, from different senders chosen at random.
    FanIn(u32),
    /// Each (sender, receiver) pair with this probability.
    Random(f64),
}

/// Connections from some neurons to others (`connections`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConnectionDescription {
    /// Sending neurons (indices into [`NetworkDescription::neurons`]), in order.
    pub from: NeuronRuns,
    /// Receiving neurons, in order.
    pub to: NeuronRuns,
    /// How they're paired.
    pub pattern: Pattern,
    /// Only pairs closer than this, µm.
    pub within_um: Option<f64>,
    /// A neuron may connect to itself.
    pub autapses: bool,
    /// The synapses.
    pub synapse: SynapseSpec,
    /// Where it is defined.
    pub span: Span,
}

/// A population: neurons of one type, placed together (`populations`). Its neurons are in
/// [`NetworkDescription::neurons`] at `first .. first + count`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PopulationDescription {
    /// Name; its neurons are `<name>-<i>` unless named one by one.
    pub name: String,
    /// Index of its first neuron.
    pub first: u32,
    /// How many.
    pub count: u32,
    /// The node it's pinned to, if any.
    #[serde(default)]
    pub node: Option<String>,
    /// Where it is defined.
    pub span: Span,
}

/// A named set of neurons (`sets`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SetDescription {
    /// Name.
    pub name: String,
    /// Its neurons (indices, ascending, without repeats).
    pub members: NeuronRuns,
    /// The node it's pinned to, if any.
    #[serde(default)]
    pub node: Option<String>,
    /// Where it is defined.
    pub span: Span,
}

impl NetworkDescription {
    /// Each connection's key: a hash of its senders' and receivers' names (in order), its pattern, distance limit and
    /// autapses, and of how many connections above it have the same, so it doesn't depend on where the connection
    /// or its neurons are in the lists. Saved weights find their synapses with it, and `wiring=by_name` seeds with it.
    pub fn connection_keys(&self) -> Vec<u64> {
        let names = self.neurons.names();
        let mut seen: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        self.connections
            .iter()
            .map(|c| {
                let mut h = StableHash::new();
                for (list, tag) in [(&c.from, b'f'), (&c.to, b't')] {
                    h.bytes(&[tag]);
                    match self.placement {
                        Placement::ByNeuron => {
                            for i in list.iter() {
                                h.bytes(names.name(i).as_deref().unwrap_or("").as_bytes());
                                h.bytes(&[0]);
                            }
                        }
                        Placement::ByArea => self.neurons.hash_names(list, &mut h),
                    }
                }
                match c.pattern {
                    Pattern::AllToAll => h.bytes(b"a"),
                    Pattern::OneToOne => h.bytes(b"o"),
                    Pattern::FanIn(k) => {
                        h.bytes(b"k");
                        h.bytes(&k.to_le_bytes());
                    }
                    Pattern::Random(p) => {
                        h.bytes(b"r");
                        h.bytes(&p.to_bits().to_le_bytes());
                    }
                }
                h.bytes(&c.within_um.map_or(u64::MAX, f64::to_bits).to_le_bytes());
                h.bytes(&[u8::from(c.autapses)]);
                let base = h.finish();
                let n = seen.entry(base).or_insert(0);
                let mut h = StableHash::new();
                h.bytes(&base.to_le_bytes());
                h.bytes(&n.to_le_bytes());
                *n += 1;
                h.finish()
            })
            .collect()
    }

    /// The neuron with this name (for many lookups, use [`crate::Neurons::names`]).
    pub fn neuron(&self, id: &str) -> Option<crate::NeuronView<'_>> {
        let i = self.neurons.names().index(id)?;
        self.neurons.get(i as usize)
    }

    /// The neurons (indices, ascending) of a population or set, if one has that name.
    pub fn members(&self, name: &str) -> Option<NeuronRuns> {
        if let Some(p) = self.populations.iter().find(|p| p.name == name) {
            return Some((p.first..p.first + p.count).into());
        }
        self.sets.iter().find(|s| s.name == name).map(|s| s.members.clone())
    }

    /// Whether any neuron is pinned to a node.
    pub fn pins_any(&self) -> bool {
        self.neurons.listed().iter().any(|n| n.node.is_some())
            || self.neurons.populations().any(|p| p.template.node.is_some())
            || self.sets.iter().any(|s| s.node.is_some())
    }

    /// The node each neuron is pinned to: see [`Self::pins_of`].
    pub fn pinned_nodes(&self) -> Vec<Option<String>> {
        let every: Vec<u32> = (0..self.neurons.len() as u32).collect();
        self.pins_of(&every)
    }

    /// The node each of these neurons is pinned to (`None`: placed automatically): its own `node` (or its population's), or
    /// else the first set's that pins it.
    pub fn pins_of(&self, neurons: &[u32]) -> Vec<Option<String>> {
        if !self.pins_any() {
            return vec![None; neurons.len()];
        }
        let sets: Vec<(&String, NeuronRuns)> = (self.sets.iter())
            .filter_map(|set| Some((set.node.as_ref()?, set.members.ascending())))
            .collect();
        let pin = |&i: &u32| {
            let own = self.neurons.get(i as usize).and_then(|n| n.node().map(str::to_string));
            let set = || sets.iter().find(|(_, members)| members.position(i).is_some());
            own.or_else(|| set().map(|(node, _)| (*node).clone()))
        };
        neurons.iter().map(pin).collect()
    }
}

/// What `release=()` with nothing set means (v1's release model).
pub const DEFAULT_RELEASE: Release = Release::V1_DEFAULT;

/// FNV-1a, 64 bits: a hash that is the same on every machine and in every version (unlike the standard library's).
#[derive(Clone, Copy, Debug)]
pub struct StableHash(u64);

impl StableHash {
    /// An empty hash.
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    /// Adds bytes.
    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    /// The hash.
    pub fn finish(self) -> u64 {
        self.0
    }

    /// The hash of a string.
    pub fn of(s: &str) -> u64 {
        let mut h = Self::new();
        h.bytes(s.as_bytes());
        h.finish()
    }
}

impl Default for StableHash {
    fn default() -> Self {
        Self::new()
    }
}
