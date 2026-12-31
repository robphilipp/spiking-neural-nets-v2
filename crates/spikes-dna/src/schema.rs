//! The description language's schema: every record, its keys, what they mean, their units, defaults and allowed
//! values. The parser checks keys against it, and the editor's completions and hover help are generated from it
//! (`cargo test -p spikes-dna` writes `apps/spikes-ui/src/language/schema.json`), so the two can't disagree.

use serde::Serialize;

/// A record type.
#[derive(Debug, Serialize)]
pub struct RecordSchema {
    /// Its id, used by [`Value::Record`] and [`Value::List`].
    pub name: &'static str,
    /// What it is.
    pub doc: &'static str,
    /// The key whose value selects which other keys apply (`dynamics`, `rule`), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind_key: Option<&'static str>,
    /// Its keys.
    pub keys: &'static [Key],
    /// Another record whose keys it also accepts, less these (a population takes every neuron setting).
    #[serde(skip)]
    pub extends: Option<(&'static str, &'static [&'static str])>,
}

/// One key of a record.
#[derive(Debug, Serialize)]
pub struct Key {
    /// The key as written.
    pub key: &'static str,
    /// What it means.
    pub doc: &'static str,
    /// What its value is.
    pub value: Value,
    /// The default, as written in a description (`None`: required, or absent means off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<&'static str>,
    /// Required.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// Only for these values of the record's kind key; empty means always.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub only: &'static [&'static str],
    /// Accepted for older files but not suggested.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// A key's value.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Value {
    /// A number with a unit of this kind; `unit` is the base unit written when none is given.
    Quantity {
        /// `potential`, `time`, `length`, `speed`, `frequency`, `flux`, `angle`.
        quantity: &'static str,
        /// Base unit.
        unit: &'static str,
    },
    /// A plain number.
    Number,
    /// One of these words.
    Choice {
        /// The words.
        values: &'static [&'static str],
    },
    /// A name (an identifier).
    Name,
    /// A reference to something defined elsewhere (a learning rule, a type…).
    Reference {
        /// What it refers to: `learning`, `stickiness`, `modulator`, `neuronType`, `synapseType`, `node`.
        to: &'static str,
    },
    /// Names of things defined elsewhere: one name, or a list of them `[a, b]`.
    References {
        /// What they refer to (as for [`Value::Reference`]).
        to: &'static str,
    },
    /// Neurons: a population, a set, a neuron name or an id range (`input-1{1:7:1}`), or a list of them.
    Ids,
    /// `true` or `false`.
    Bool,
    /// A number, `uniform(low, high)` or `normal(mean, sd)`.
    Weight,
    /// A point in µm: `[x, y, z]`, `(r=…, phi=…, z=…)` (cylindrical) or `(r=…, theta=…, phi=…)` (spherical).
    Point,
    /// A list of points.
    Points,
    /// A length, a list of lengths `[a, b, …]`, or a formula of `s` in double quotes.
    Lengths,
    /// A formula of `s` in double quotes, which gives µm; or a length.
    Formula,
    /// A record `(…)`.
    Record {
        /// The record type.
        record: &'static str,
    },
    /// A list of records `[(…), (…)]`.
    List {
        /// The element record type.
        record: &'static str,
    },
}

const fn key(key: &'static str, doc: &'static str, value: Value) -> Key {
    Key {
        key,
        doc,
        value,
        default: None,
        required: false,
        only: &[],
        hidden: false,
    }
}

const fn q(quantity: &'static str, unit: &'static str) -> Value {
    Value::Quantity { quantity, unit }
}

impl Key {
    const fn default(mut self, value: &'static str) -> Self {
        self.default = Some(value);
        self
    }
    const fn required(mut self) -> Self {
        self.required = true;
        self
    }
    const fn only(mut self, kinds: &'static [&'static str]) -> Self {
        self.only = kinds;
        self
    }
}

const MV: Value = q("potential", "mV");
const MS: Value = q("time", "ms");
const UM: Value = q("length", "µm");
const HZ: Value = q("frequency", "Hz");
const ANGLE: Value = q("angle", "rad");

/// The dynamics a neuron can have.
pub const DYNAMICS: &[&str] = &[
    "monostable_integrator",
    "bistable_integrator",
    "monostable_resonator",
    "bistable_resonator",
];
const INTEGRATORS_AND_RESONATORS: &[&str] = &["monostable_integrator", "monostable_resonator", "bistable_resonator"];
const RESONATORS: &[&str] = &["monostable_resonator", "bistable_resonator"];
const INTEGRATORS: &[&str] = &["monostable_integrator", "bistable_integrator"];

/// The learning rules.
pub const RULES: &[&str] = &[
    "stdp_hard",
    "stdp_soft",
    "stdp_alpha",
    "istdp",
    "stdp_mu",
    "stdp_triplet",
];
const EXPONENTIAL_RULES: &[&str] = &["stdp_hard", "stdp_soft", "stdp_mu", "stdp_triplet"];

/// The connection patterns.
pub const PATTERNS: &[&str] = &["all_to_all", "one_to_one", "fan_in", "random"];

/// What seeds the connections' random draws.
pub const WIRINGS: &[&str] = &["by_position", "by_name"];
/// How neurons are divided among shards and machines.
pub const PLACEMENTS: &[&str] = &["by_neuron", "by_area"];
/// The sides of a body.
pub const BODY_SIDES: &[&str] = &["back", "belly"];
pub const DEFAULTS: &[&str] = &["v1", "cortical"];

/// Every record type.
pub static RECORDS: &[RecordSchema] = &[
    RecordSchema {
        name: "network",
        doc: "A whole network description.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "nodes",
                "Machines (node agents) the network may run on besides the engine, named so neurons can be pinned to them \
                 with `node=`. Which machine each is, is set where the network runs (Settings).",
                Value::List { record: "node" },
            ),
            key(
                "neuron_types",
                "Neuron types: every neuron setting, for neurons and populations to use (`type=`) and override.",
                Value::List { record: "neuronType" },
            ),
            key(
                "synapse_types",
                "Synapse types: every synapse setting, for connections to use (`type=`) and override.",
                Value::List { record: "synapseType" },
            ),
            key("neurons", "Neurons one by one.", Value::List { record: "neuron" }),
            key(
                "populations",
                "Populations: many neurons of one type, placed together (named `<name>-0`, `<name>-1`, …).",
                Value::List { record: "population" },
            ),
            key(
                "sets",
                "Named sets of neurons, for connections and placement on nodes.",
                Value::List { record: "set" },
            ),
            key(
                "connections",
                "Connections: from some neurons to others, with a pattern and a synapse type.",
                Value::List { record: "connection" },
            ),
            key(
                "learning_rules",
                "Learning rules, referred to by synapses' `learning`.",
                Value::List { record: "learningRule" },
            ),
            key(
                "stickiness",
                "Weight-stickiness functions, referred to by synapses' `stickiness`.",
                Value::List { record: "stickiness" },
            ),
            key(
                "modulators",
                "Neuromodulators (dopamine, acetylcholine, …), referred to by receptors and releases.",
                Value::List { record: "modulator" },
            ),
            key(
                "shape",
                "A shape that all neurons have to be inside of, such as a tube around a curved body.",
                Value::Record { record: "shape" },
            ),
            key(
                "body",
                "A body that bends as the network's muscles pull, for drawing it.",
                Value::Record { record: "body" },
            ),
            key(
                "wiring",
                "What seeds each connection's random draws onto each neuron: places in the lists, or names (so adding \
                 neurons or connections leaves the rest as they were).",
                Value::Choice { values: WIRINGS },
            )
            .default("by_position"),
            key(
                "placement",
                "How the neurons are divided among threads and machines: one by one, or, for a very large network, by area, so \
                 that each machine needs to know only its own part.",
                Value::Choice { values: PLACEMENTS },
            )
            .default("by_neuron"),
            key(
                "time_step",
                "Computes all neurons together, in steps of this length (0.02 ms to 1 ms): much faster for a large network \
                 that is active everywhere, and as exact as the step is short. Without it, each event counts at its own time.",
                MS,
            ),
            key(
                "defaults",
                "Which defaults neurons get for settings they leave out: `v1`, the original simulator's (membrane decay \
                 250 ms, refractory period 20 ms, relative refractoriness 0.08, rise time 2 ms, membrane noise 0.1 mV), \
                 or `cortical`, closer to cortical neurons and with nothing implicit (decay 20 ms, refractory period 2 ms, \
                 no relative refractoriness, no rise time, no noise). Settings a file gives are used either way.",
                Value::Choice { values: DEFAULTS },
            )
            .default("v1"),
        ],
    },
    RecordSchema {
        name: "node",
        doc: "A machine the network may run on (besides the engine, `main`).",
        kind_key: None,
        extends: None,
        keys: &[key("name", "Its name, for `node=`.", Value::Name).required()],
    },
    RecordSchema {
        name: "neuronSettings",
        doc: "Every setting of a neuron.",
        kind_key: Some("dynamics"),
        extends: None,
        keys: &[
            key(
                "dynamics",
                "How the neuron behaves: integrates or resonates, fires once or keeps firing.",
                Value::Choice { values: DYNAMICS },
            )
            .default("monostable_integrator"),
            key(
                "inhibitory",
                "Its outgoing connections are inhibitory (unless their synapse type says otherwise).",
                Value::Bool,
            )
            .default("false"),
            key("threshold", "Firing threshold.", MV)
                .default("10 mV")
                .only(INTEGRATORS_AND_RESONATORS),
            key("tonic_on_threshold", "The threshold that starts tonic firing.", MV)
                .default("15 mV")
                .only(&["bistable_integrator"]),
            key(
                "tonic_off_threshold",
                "The threshold below which tonic firing stops.",
                MV,
            )
            .default("10 mV")
            .only(&["bistable_integrator"]),
            key("tonic_rate", "The tonic firing rate.", HZ)
                .default("10 Hz")
                .only(&["bistable_integrator"]),
            key(
                "refractory_period",
                "Absolute refractory period after a spike: input is lost and the potential held at rest.",
                MS,
            )
            .default("20 ms"),
            key(
                "relative_refractoriness",
                "Relative refractoriness after the absolute period: a kernel of this area (mV·ms) lowering the \
                 potential, decaying with time since the spike.",
                q("flux", "µWb"),
            )
            .default("0.08 µWb"),
            key("resting_potential", "Minimum (resting) membrane potential.", MV).default("0 mV"),
            key(
                "leak_reversal",
                "The potential the membrane relaxes to (default: 0 mV, starting at the resting potential).",
                MV,
            )
            .only(INTEGRATORS),
            key(
                "reset_potential",
                "The potential after a spike and during the refractory period (default: the resting potential).",
                MV,
            ),
            key(
                "excitatory_reversal",
                "Excitatory reversal potential: excitatory inputs shrink as the potential nears it (conductance-like).",
                MV,
            )
            .only(INTEGRATORS),
            key(
                "inhibitory_reversal",
                "Inhibitory reversal potential: inhibitory inputs shrink as the potential nears it, and reverse below.",
                MV,
            )
            .only(INTEGRATORS),
            key("decay_time", "Membrane potential decay time constant.", MS).default("250 ms"),
            key("rise_time", "How long a crossing input takes to make the spike.", MS).default("2 ms"),
            key(
                "membrane_noise",
                "Membrane noise: an Ornstein–Uhlenbeck process of this magnitude per √ms.",
                MV,
            )
            .default("0.1 mV"),
            key(
                "spike_potential",
                "Spike amplitude sent along outgoing connections (scaled by each synapse's weight).",
                MV,
            )
            .default("1 mV"),
            key(
                "conduction_speed",
                "Axon conduction speed: an outgoing connection's delay is its synaptic delay plus distance / speed.",
                q("speed", "m/s"),
            )
            .default("10 m/s"),
            key(
                "intrinsic_plasticity",
                "Intrinsic plasticity: the threshold shifts with each spike.",
                Value::Record {
                    record: "intrinsicPlasticity",
                },
            ),
            key(
                "homeostasis",
                "Homeostatic intrinsic plasticity: steer the firing rate toward a target.",
                Value::Record { record: "homeostasis" },
            ),
            key(
                "adaptation",
                "Integrators: a spike-triggered adaptation current that holds firing down and fades after it stops.",
                Value::Record { record: "adaptation" },
            ),
            key(
                "threshold_adaptation",
                "A spike-triggered rise of the threshold that fades after firing stops.",
                Value::Record {
                    record: "thresholdAdaptation",
                },
            ),
            key(
                "resonance",
                "Resonator settings.",
                Value::Record { record: "resonance" },
            )
            .only(RESONATORS),
            key(
                "receptors",
                "Neuromodulator receptors: how modulators change this neuron.",
                Value::List { record: "receptor" },
            ),
            key(
                "releases",
                "A modulator this neuron releases when it spikes.",
                Value::Record {
                    record: "modulatorRelease",
                },
            ),
            key(
                "muscle",
                "Makes the neuron a muscle of the network's `body`.",
                Value::Record { record: "muscle" },
            ),
            key(
                "touch",
                "Makes the neuron feel a touch on the network's `body`, which you give it with the mouse.",
                Value::Record { record: "touch" },
            ),
            key(
                "stretch",
                "Makes the neuron feel the network's `body` bend.",
                Value::List { record: "stretch" },
            ),
            key(
                "background",
                "Random input that the neuron gets all the time, whatever the run's inputs are: it can be active at rest.",
                Value::List { record: "background" },
            ),
        ],
    },
    RecordSchema {
        name: "neuronType",
        doc: "A neuron type: settings for neurons and populations to use and override.",
        kind_key: Some("dynamics"),
        extends: Some(("neuronSettings", &[])),
        keys: &[
            key("name", "Its name, for `type=`.", Value::Name).required(),
            key(
                "extends",
                "Another neuron type whose settings this one starts from.",
                Value::Reference { to: "neuronType" },
            ),
        ],
    },
    RecordSchema {
        name: "neuron",
        doc: "A neuron: a type, its own settings (overriding the type's), and where it is.",
        kind_key: Some("dynamics"),
        extends: Some(("neuronSettings", &[])),
        keys: &[
            key("name", "Its name; connections and sets refer to it.", Value::Name).required(),
            key("type", "Its neuron type.", Value::Reference { to: "neuronType" }),
            key("position", "Where its soma is.", Value::Point).required(),
            key(
                "node",
                "The machine it runs on (default: placed automatically).",
                Value::Reference { to: "node" },
            ),
        ],
    },
    RecordSchema {
        name: "population",
        doc: "Many neurons of one type, placed together: by a list of positions, at random in a box or ball, on a grid, \
              along a line, or around a ring.",
        kind_key: Some("dynamics"),
        extends: Some(("neuronSettings", &[])),
        keys: &[
            key(
                "name",
                "Its name; its neurons are `<name>-0`, `<name>-1`, … (unless named in `positions`).",
                Value::Name,
            )
            .required(),
            key("type", "Its neuron type.", Value::Reference { to: "neuronType" }),
            key(
                "count",
                "How many neurons (for `random`, `line`, `ring`).",
                Value::Number,
            ),
            key(
                "positions",
                "These points, in order; or `[(name=…, at=…), …]` to name the neurons too.",
                Value::Points,
            ),
            key(
                "random",
                "At random in a box or a ball.",
                Value::Record {
                    record: "randomPlacement",
                },
            ),
            key("grid", "On a regular grid.", Value::Record { record: "grid" }),
            key("line", "Evenly along a line.", Value::Record { record: "line" }),
            key("ring", "Evenly around a circle.", Value::Record { record: "ring" }),
            key("seed", "Seed for random positions.", Value::Number).default("1"),
            key(
                "node",
                "The machine it runs on (default: placed automatically).",
                Value::Reference { to: "node" },
            ),
        ],
    },
    RecordSchema {
        name: "shape",
        doc: "A shape that all neurons have to be inside of.",
        kind_key: None,
        extends: None,
        keys: &[key("tube", "A tube around a center line.", Value::Record { record: "tube" }).required()],
    },
    RecordSchema {
        name: "tube",
        doc: "A tube with round ends, around a smooth line through some points or given by formulas.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "points",
                "Points of its center line, from one end to the other (at least two).",
                Value::Points,
            ),
            key("x", "Instead of `points`: x along its center line, a formula of `s`.", Value::Formula).default("0"),
            key("y", "Instead of `points`: y along its center line, a formula of `s`.", Value::Formula).default("0"),
            key("z", "Instead of `points`: z along its center line, a formula of `s`.", Value::Formula).default("0"),
            key(
                "radius",
                "Its radius: one, a list with one for each point, or a formula of `s`.",
                Value::Lengths,
            )
            .required(),
        ],
    },
    RecordSchema {
        name: "body",
        doc: "A body that bends toward the side whose muscles fire more.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "pull_time",
                "How long a muscle keeps pulling after a spike: the time constant with which its pull fades.",
                q("time", "ms"),
            )
            .default("150 ms"),
            key(
                "follow_time",
                "How long the body takes to follow its muscles (a time constant).",
                q("time", "ms"),
            )
            .default("80 ms"),
            key(
                "full_difference",
                "How much more one side fires than the other to bend the body about 3/4 of the most it can.",
                q("frequency", "Hz"),
            )
            .default("25 Hz"),
            key(
                "most_bend",
                "The most it bends, over its whole length (a full circle is 2π rad).",
                q("angle", "rad"),
            )
            .default("11 rad"),
        ],
    },
    RecordSchema {
        name: "muscle",
        doc: "What makes a neuron a muscle: the side of the body it pulls on.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "side",
                "The side of the body it pulls on, and bends it toward.",
                Value::Choice { values: BODY_SIDES },
            )
            .required(),
            key("strength", "How strongly it pulls, times the usual.", Value::Number).default("1"),
        ],
    },
    RecordSchema {
        name: "touch",
        doc: "Which stretch of the body a neuron feels a touch on, and what it gets then.",
        kind_key: None,
        extends: None,
        keys: &[
            key("ahead", "How far it feels from its own place toward the body's start (its head).", UM).default("0 µm"),
            key("behind", "How far it feels from its own place toward the body's end (its tail).", UM).default("0 µm"),
            key("rate", "How often it gets input while it's touched, at random times.", q("frequency", "Hz")).default("100 Hz"),
            key("input", "Each of these inputs.", MV).default("12 mV"),
        ],
    },
    RecordSchema {
        name: "stretch",
        doc: "A stretch of the body whose bend a neuron feels, and what that does to the neuron.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "side",
                "A bend toward this side excites the neuron, one toward the other side inhibits it.",
                Value::Choice { values: BODY_SIDES },
            )
            .required(),
            key(
                "strength",
                "How fast it moves the neuron's potential when the body bends the most it can.",
                q("drive", "mV/ms"),
            )
            .required(),
            key("ahead", "How far it feels from its own place toward the body's start (its head).", UM).default("0 µm"),
            key("behind", "How far it feels from its own place toward the body's end (its tail).", UM).default("0 µm"),
            key("fade_time", "How long a bend that stays is felt: the time constant with which it stops.", MS),
        ],
    },
    RecordSchema {
        name: "background",
        doc: "Random input that a neuron gets all the time.",
        kind_key: None,
        extends: None,
        keys: &[
            key("rate", "How often it comes, at random times.", q("frequency", "Hz")).required(),
            key("input", "Each of these inputs. Below 0, it inhibits.", MV).required(),
        ],
    },
    RecordSchema {
        name: "namedPosition",
        doc: "A neuron of a population, named, and where it is.",
        kind_key: None,
        extends: None,
        keys: &[
            key("name", "Its name.", Value::Name).required(),
            key("at", "Where it is.", Value::Point).required(),
        ],
    },
    RecordSchema {
        name: "randomPlacement",
        doc: "Neurons placed uniformly at random: in a box or a ball.",
        kind_key: None,
        extends: None,
        keys: &[
            key("box", "A box.", Value::Record { record: "box" }),
            key("ball", "A ball.", Value::Record { record: "ball" }),
        ],
    },
    RecordSchema {
        name: "box",
        doc: "A box, from a corner.",
        kind_key: None,
        extends: None,
        keys: &[
            key("corner", "Its lowest corner.", Value::Point).required(),
            key("size", "Its sides: `[x, y, z]`.", Value::Point).required(),
        ],
    },
    RecordSchema {
        name: "ball",
        doc: "A ball.",
        kind_key: None,
        extends: None,
        keys: &[
            key("center", "Its center.", Value::Point).required(),
            key("radius", "Its radius.", UM).required(),
        ],
    },
    RecordSchema {
        name: "grid",
        doc: "A regular grid of nx × ny × nz neurons.",
        kind_key: None,
        extends: None,
        keys: &[
            key("origin", "The first neuron's position.", Value::Point).default("[0, 0, 0]"),
            key(
                "spacing",
                "Distance between neighbors along x, y and z: `[dx, dy, dz]`.",
                Value::Point,
            )
            .required(),
            key("shape", "How many along x, y and z: `[nx, ny, nz]`.", Value::Point).required(),
        ],
    },
    RecordSchema {
        name: "line",
        doc: "`count` neurons evenly along a line, both ends included.",
        kind_key: None,
        extends: None,
        keys: &[
            key("from", "The first neuron's position.", Value::Point).required(),
            key("to", "The last neuron's position.", Value::Point).required(),
        ],
    },
    RecordSchema {
        name: "ring",
        doc: "`count` neurons evenly around a circle.",
        kind_key: None,
        extends: None,
        keys: &[
            key("center", "The circle's center.", Value::Point).default("[0, 0, 0]"),
            key("radius", "Its radius.", UM).required(),
            key(
                "axis",
                "The axis it goes around.",
                Value::Choice {
                    values: &["x", "y", "z"],
                },
            )
            .default("z"),
            key("start_angle", "Where the first neuron is.", ANGLE).default("0"),
        ],
    },
    RecordSchema {
        name: "set",
        doc: "A named set of neurons.",
        kind_key: None,
        extends: None,
        keys: &[
            key("name", "Its name; connections and other sets refer to it.", Value::Name).required(),
            key("members", "Populations, sets, neuron names and id ranges.", Value::Ids).required(),
            key(
                "node",
                "The machine its neurons run on (unless they're pinned themselves).",
                Value::Reference { to: "node" },
            ),
        ],
    },
    RecordSchema {
        name: "intrinsicPlasticity",
        doc: "Intrinsic plasticity: the threshold shifts with each spike, and relaxes between spikes.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "step",
                "Offset b₀ in each spike's increment, amplitude·e^(−(b + b₀)).",
                MV,
            )
            .default("0 mV"),
            key("amplitude", "Excitability gained per spike (0: off).", MV).default("0 mV"),
            key("decay_time", "Decay time constant between spikes.", MS).default("10 min"),
            key(
                "ceiling",
                "A soft bound on the excitability gained: each spike adds amplitude·(1 − b/ceiling) instead of \
                 amplitude·e^(−(b + b₀)).",
                MV,
            ),
        ],
    },
    RecordSchema {
        name: "resonance",
        doc: "Resonate-and-fire dynamics: the potential oscillates as it decays.",
        kind_key: None,
        extends: None,
        keys: &[
            key("frequency", "Resonant frequency.", HZ).required(),
            key("damping_time", "Damping time constant of the oscillation.", MS).required(),
            key(
                "limit_cycle",
                "Bistable resonator: radius of the tonic limit cycle.",
                MV,
            ),
            key(
                "separatrix",
                "Bistable resonator: separatrix radius; pulses that leave the state inside it stop tonic firing.",
                MV,
            ),
        ],
    },
    RecordSchema {
        name: "adaptation",
        doc: "A spike-triggered adaptation current: each spike adds a negative current of charge `amount` that \
              decays over `time`. Firing steadily at rate r, it holds the potential down by about \
              decay_time × r × amount.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "amount",
                "Charge per spike: the drop in potential if the current were instantaneous.",
                MV,
            )
            .required(),
            key("time", "Decay time constant of the current.", MS).required(),
        ],
    },
    RecordSchema {
        name: "thresholdAdaptation",
        doc: "Spike-triggered threshold adaptation: each spike raises the threshold by `amount`, and the rise decays \
              over `time`. Firing steadily at rate r, the threshold sits about time × r × amount higher.",
        kind_key: None,
        extends: None,
        keys: &[
            key("amount", "Rise of the threshold per spike.", MV).required(),
            key("time", "Decay time constant of the rise.", MS).required(),
        ],
    },
    RecordSchema {
        name: "homeostasis",
        doc: "Homeostatic intrinsic plasticity: the threshold drifts so the firing rate approaches a target.",
        kind_key: None,
        extends: None,
        keys: &[
            key("target_rate", "Target firing rate.", HZ).required(),
            key(
                "strength",
                "mV of threshold shift per Hz of error per second.",
                Value::Number,
            )
            .required(),
            key("window", "Window over which the rate is estimated.", MS).default("1 s"),
            key("min_shift", "Lowest threshold shift.", MV),
            key("max_shift", "Highest threshold shift.", MV),
        ],
    },
    RecordSchema {
        name: "receptor",
        doc: "A neuromodulator receptor: each effect is linear in the modulator's concentration c at the neuron.",
        kind_key: None,
        extends: None,
        keys: &[
            key("modulator", "The modulator.", Value::Reference { to: "modulator" }).required(),
            key("excitatory_gain", "Excitatory input × (1 + gain·c).", Value::Number).default("0"),
            key("inhibitory_gain", "Inhibitory input × (1 + gain·c).", Value::Number).default("0"),
            key("threshold_gain", "Threshold × (1 + gain·c).", Value::Number).default("0"),
            key("plasticity_gain", "STDP changes × (1 + gain·c).", Value::Number).default("0"),
            key(
                "rules",
                "The learning rules `plasticity_gain` and `decay_gain` apply to (default: every rule, and every decaying synapse).",
                Value::References { to: "learning" },
            ),
            key(
                "decay_gain",
                "Weight decay rate × (1 + gain·c); not negative.",
                Value::Number,
            )
            .default("0"),
            key(
                "eligibility_time",
                "Three-factor learning: eligibility trace time constant (with `learning_rate`).",
                MS,
            ),
            key(
                "learning_rate",
                "Three-factor learning: weight change per unit eligibility × concentration × second.",
                Value::Number,
            ),
            key("direct_potential", "c × this added to the membrane potential.", MV).default("0 mV"),
        ],
    },
    RecordSchema {
        name: "modulatorRelease",
        doc: "Releasing a modulator at each spike.",
        kind_key: None,
        extends: None,
        keys: &[
            key("modulator", "The modulator.", Value::Reference { to: "modulator" }).required(),
            key("amount", "Amount per spike.", Value::Number).default("1"),
        ],
    },
    RecordSchema {
        name: "synapseSettings",
        doc: "Every setting of a synapse.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "weight",
                "Initial weight: a number, `uniform(low, high)` or `normal(mean, sd)`.",
                Value::Weight,
            ),
            key(
                "equilibrium",
                "The weight decay relaxes toward (default: the initial weight).",
                Value::Weight,
            ),
            key(
                "sign",
                "`excitatory` or `inhibitory` (default: from the sending neuron's `inhibitory`).",
                Value::Choice {
                    values: &["excitatory", "inhibitory"],
                },
            ),
            key(
                "delay",
                "Synaptic delay; the connection's delay adds distance / the sender's conduction speed.",
                MS,
            )
            .default("0.5 ms"),
            key(
                "learning",
                "A learning rule (default: none).",
                Value::Reference { to: "learning" },
            ),
            key(
                "stickiness",
                "A stickiness function (default: none).",
                Value::Reference { to: "stickiness" },
            ),
            key(
                "decay",
                "Weight decay toward the equilibrium (default: none).",
                Value::Record { record: "decay" },
            ),
            key(
                "limits",
                "Weight bounds (default: unbounded).",
                Value::Record { record: "limits" },
            ),
            key(
                "release",
                "Stochastic transmitter release (default: none; `release=()` for the standard model).",
                Value::Record { record: "release" },
            ),
            key(
                "weight_noise",
                "Noise added to the weight at each signal.",
                Value::Number,
            )
            .default("0"),
            key(
                "normalize",
                "Synaptic normalization: the receiver holds the total weight of these synapses fixed.",
                Value::Bool,
            )
            .default("false"),
            key(
                "normalization",
                "How normalization works: subtractive or multiplicative, to which total, how fast (turns it on).",
                Value::Record {
                    record: "normalization",
                },
            ),
            key(
                "scaling",
                "Synaptic scaling: the receiver strengthens these synapses while it fires below a target rate, and \
                 weakens them while it fires above it.",
                Value::Record { record: "scaling" },
            ),
            key(
                "current",
                "A slow synapse (NMDA-like): each signal injects a current with this time course instead of a jump in \
                 the potential (integrators only).",
                Value::Record {
                    record: "synapticCurrent",
                },
            ),
            key(
                "short_term",
                "Deterministic short-term plasticity (Tsodyks–Markram): facilitation and depression of each signal.",
                Value::Record { record: "shortTerm" },
            ),
        ],
    },
    RecordSchema {
        name: "synapseType",
        doc: "A synapse type: settings for connections to use and override.",
        kind_key: None,
        extends: Some(("synapseSettings", &[])),
        keys: &[
            key("name", "Its name, for `type=`.", Value::Name).required(),
            key(
                "extends",
                "Another synapse type whose settings this one starts from.",
                Value::Reference { to: "synapseType" },
            ),
        ],
    },
    RecordSchema {
        name: "decay",
        doc: "Exponential weight decay toward the equilibrium weight.",
        kind_key: None,
        extends: None,
        keys: &[key("time", "Decay time constant.", MS).required()],
    },
    RecordSchema {
        name: "limits",
        doc: "Weight bounds.",
        kind_key: None,
        extends: None,
        keys: &[
            key("min", "Lowest weight.", Value::Number).required(),
            key("max", "Highest weight.", Value::Number).required(),
        ],
    },
    RecordSchema {
        name: "synapticCurrent",
        doc: "A slow synaptic current: each signal of weight w injects charge w (mV) as a current decaying over \
              `time`, so the potential rises and falls slowly instead of jumping. With `half_activation` it is \
              voltage-gated like an NMDA receptor: the charge is scaled by 1/(1 + e^(−(u − half_activation)/slope)) at \
              the potential u when the signal arrives.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "time",
                "Decay time constant of the current (about 100 ms for NMDA).",
                MS,
            )
            .required(),
            key(
                "half_activation",
                "Voltage gate: the potential at which it is half open (default: no gate).",
                MV,
            ),
            key("slope", "Voltage gate: how sharply it opens.", MV).default("2 mV"),
            key(
                "magnesium",
                "Voltage gate from the NMDA receptor's Mg²⁺ block (Jahr & Stevens 1990) at this concentration in mM, \
                 for neurons with real potentials (`leak_reversal`): 1/(1 + [Mg]/3.57·e^(−0.062·u)). Instead of \
                 `half_activation` and `slope`.",
                Value::Number,
            ),
            key(
                "ratio",
                "Makes the synapse fast and slow at once, like AMPA and NMDA receptors side by side: a signal also makes \
                 its usual jump, and the current carries this many times its charge (default: the current carries the \
                 signal instead of the jump).",
                Value::Number,
            ),
        ],
    },
    RecordSchema {
        name: "normalization",
        doc: "Synaptic normalization's settings: how the receiver brings the total weight of these synapses back to \
              its target at each of its spikes.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "mode",
                "`subtractive`: every weight shifts by the same amount; `multiplicative`: every weight scales by the \
                 same factor.",
                Value::Choice {
                    values: &["subtractive", "multiplicative"],
                },
            )
            .default("subtractive"),
            key(
                "target",
                "The total weight to hold (default: the total of the equilibrium weights).",
                Value::Number,
            ),
            key(
                "time",
                "Relax toward the target with this time constant instead of all at once.",
                MS,
            ),
        ],
    },
    RecordSchema {
        name: "scaling",
        doc: "Synaptic scaling's settings: the firing rate that the receiver steers toward by scaling the weights of \
              these synapses, and how fast.",
        kind_key: None,
        extends: None,
        keys: &[
            key("target_rate", "The receiver's target firing rate.", HZ).required(),
            key(
                "time",
                "In a silent receiver the weights grow by a factor e (2.7) in this time.",
                MS,
            )
            .required(),
        ],
    },
    RecordSchema {
        name: "shortTerm",
        doc: "Tsodyks–Markram short-term plasticity: each signal uses a fraction u of the available resources x and \
              transmits weight × u·x / use (a signal at rest transmits the weight). u jumps toward 1 after each signal \
              and relaxes to `use` over `facilitation_time`; x drops by u·x and recovers over `recovery_time`.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "use",
                "Baseline use U, above 0 and at most 1: low U facilitates, high U depresses.",
                Value::Number,
            )
            .required(),
            key("facilitation_time", "Facilitation time constant.", MS).required(),
            key("recovery_time", "Recovery (depression) time constant.", MS).required(),
        ],
    },
    RecordSchema {
        name: "release",
        doc: "Stochastic transmitter release: each signal is transmitted with probability 1 − e^(−C·V), where \
              facilitation C and depletion V follow recent use.",
        kind_key: None,
        extends: None,
        keys: &[
            key("facilitation_base", "Facilitation base C₀.", Value::Number).default("5"),
            key("facilitation_step", "Facilitation added per signal.", Value::Number).default("0.1"),
            key("facilitation_time", "Facilitation decay time constant.", MS).default("100 ms"),
            key("depletion_base", "Available vesicles V₀ when rested.", Value::Number).default("10"),
            key("depletion_step", "Depletion per release.", Value::Number).default("1"),
            key("depletion_time", "Depletion recovery time constant.", MS).default("100 ms"),
        ],
    },
    RecordSchema {
        name: "connection",
        doc: "Connections from some neurons to others: a pattern, and a synapse type (with overrides).",
        kind_key: None,
        extends: Some(("synapseSettings", &[])),
        keys: &[
            key(
                "from",
                "Sending neurons: populations, sets, names, id ranges, or a list of them.",
                Value::Ids,
            )
            .required(),
            key("to", "Receiving neurons.", Value::Ids).required(),
            key(
                "pattern",
                "`all_to_all`; `one_to_one` (the i-th sender to the i-th receiver); `fan_in` (each receiver gets \
                 `count` inputs from different senders, at random); `random` (each pair with `probability`).",
                Value::Choice { values: PATTERNS },
            )
            .default("all_to_all"),
            key("count", "`fan_in`: inputs per receiver.", Value::Number),
            key("probability", "`random`: the probability of each pair.", Value::Number),
            key("within", "Only pairs closer than this.", UM),
            key("self", "A neuron may connect to itself.", Value::Bool).default("false"),
            key("type", "The synapse type.", Value::Reference { to: "synapseType" }),
        ],
    },
    RecordSchema {
        name: "learningRule",
        doc: "A learning rule.",
        kind_key: Some("rule"),
        extends: None,
        keys: &[
            key("name", "Its name, for synapses' `learning`.", Value::Name).required(),
            key(
                "rule",
                "`stdp_hard`: STDP with hard weight bounds; `stdp_soft`: STDP scaled by the distance to the bounds; \
                 `stdp_alpha`: alpha-function STDP; `istdp`: inhibitory STDP toward a target rate; `stdp_mu`: STDP with \
                 Gütig's μ soft bounds; `stdp_triplet`: the all-to-all triplet rule (Pfister & Gerstner 2006).",
                Value::Choice { values: RULES },
            )
            .required(),
            key("depression", "Depression amplitude (post before pre).", Value::Number)
                .only(EXPONENTIAL_RULES)
                .required(),
            key("depression_time", "Depression time constant.", MS)
                .only(EXPONENTIAL_RULES)
                .required(),
            key(
                "potentiation",
                "Potentiation amplitude (pre before post).",
                Value::Number,
            )
            .only(EXPONENTIAL_RULES)
            .required(),
            key("potentiation_time", "Potentiation time constant.", MS)
                .only(EXPONENTIAL_RULES)
                .required(),
            key("baseline", "Baseline.", Value::Number)
                .only(&["stdp_alpha"])
                .required(),
            key("time", "Time constant of the timing window.", MS)
                .only(&["stdp_alpha", "istdp"])
                .required(),
            key("rate", "Learning rate.", Value::Number)
                .only(&["stdp_alpha", "istdp"])
                .required(),
            key("target_rate", "The receiver's target firing rate.", HZ)
                .only(&["istdp"])
                .required(),
            key(
                "mu",
                "How soft the bounds are: 0 additive (hard bounds), 1 multiplicative; in between, the changes scale \
                 by the room left, as a fraction of the range, to this power.",
                Value::Number,
            )
            .only(&["stdp_mu"])
            .required(),
            key(
                "triplet_potentiation",
                "Triplet potentiation amplitude A₃⁺: potentiation grows with the receiver's recent spikes.",
                Value::Number,
            )
            .only(&["stdp_triplet"])
            .default("0"),
            key("triplet_time", "Time constant of the receiver's slow trace for triplet potentiation.", MS)
                .only(&["stdp_triplet"])
                .default("114 ms"),
            key(
                "homeostatic_rate",
                "Sliding depression: depression scales with (rate/homeostatic_rate)², so the receiver settles near this \
                 rate (default: fixed depression).",
                HZ,
            )
            .only(&["stdp_triplet"]),
            key("homeostatic_window", "Sliding depression: the window over which the receiver's rate is averaged.", MS)
                .only(&["stdp_triplet"])
                .default("1 s"),
        ],
    },
    RecordSchema {
        name: "stickiness",
        doc: "Sigmoid weight stickiness: how firmly learned weights resist decay.",
        kind_key: None,
        extends: None,
        keys: &[
            key("name", "Its name, for synapses' `stickiness`.", Value::Name).required(),
            key("time", "Time constant.", MS).required(),
        ],
    },
    RecordSchema {
        name: "modulator",
        doc: "A neuromodulator: how a release spreads and clears.",
        kind_key: None,
        extends: None,
        keys: &[
            key(
                "name",
                "Its name, for receptors' and releases' `modulator`.",
                Value::Name,
            )
            .required(),
            key("clearance_time", "Clearance time constant.", MS).required(),
            key("reach", "How far a release reaches (default: everywhere).", UM),
            key("speed", "Spreading speed (default: instantaneous).", q("speed", "m/s")),
            key(
                "latency",
                "Latency from release to spreading (with several shards, at least the lookahead).",
                MS,
            )
            .default("1 ms"),
            key("falloff", "Falloff length: amplitude × e^(−distance/falloff).", UM),
        ],
    },
];

/// Every key a record accepts: its own, then those of the record it extends (less the excluded ones).
pub fn all_keys(name: &str) -> Vec<&'static Key> {
    let r = record(name);
    let mut keys: Vec<&'static Key> = r.keys.iter().collect();
    if let Some((base, excluded)) = r.extends {
        keys.extend(
            all_keys(base)
                .into_iter()
                .filter(|k| !excluded.contains(&k.key) && !r.keys.iter().any(|own| own.key == k.key)),
        );
    }
    keys
}

/// A record with every key it accepts, for the editor's schema.
#[derive(Debug, Serialize)]
pub struct MergedRecord {
    /// Its id.
    pub name: &'static str,
    /// What it is.
    pub doc: &'static str,
    /// The kind key, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind_key: Option<&'static str>,
    /// Its keys, extended ones included.
    pub keys: Vec<MergedKey>,
}

/// A key with its long help.
#[derive(Debug, Serialize)]
pub struct MergedKey {
    #[serde(flatten)]
    pub key: &'static Key,
    /// What it does in detail (markdown): see [`crate::schema_details`].
    pub details: &'static str,
}

/// The long help of `key`, defined by record `owner`.
fn details(owner: &str, key: &str) -> &'static str {
    crate::schema_details::DETAILS
        .iter()
        .find(|(r, k, _)| *r == owner && *k == key)
        .map_or("", |(_, _, d)| d)
}

/// Every key a record accepts, with the record that defines it.
fn owned_keys(name: &str) -> Vec<(&'static str, &'static Key)> {
    let r = record(name);
    let mut keys: Vec<(&'static str, &'static Key)> = r.keys.iter().map(|k| (r.name, k)).collect();
    if let Some((base, excluded)) = r.extends {
        keys.extend(
            owned_keys(base)
                .into_iter()
                .filter(|(_, k)| !excluded.contains(&k.key) && !r.keys.iter().any(|own| own.key == k.key)),
        );
    }
    keys
}

/// Every record with its keys merged (what `schema.json` holds).
pub fn merged() -> Vec<MergedRecord> {
    RECORDS
        .iter()
        .map(|r| MergedRecord {
            name: r.name,
            doc: r.doc,
            kind_key: r.kind_key,
            keys: owned_keys(r.name)
                .into_iter()
                .map(|(owner, key)| MergedKey {
                    key,
                    details: details(owner, key.key),
                })
                .collect(),
        })
        .collect()
}

/// The schema of a record type.
///
/// # Panics
/// For an unknown record type (a bug).
pub fn record(name: &str) -> &'static RecordSchema {
    RECORDS
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no record type '{name}' in the schema"))
}

/// The keys a record accepts, for a given value of its kind key (or all of them).
pub fn keys(name: &str, kind: Option<&str>) -> Vec<&'static str> {
    all_keys(name)
        .into_iter()
        .filter(|k| k.only.is_empty() || kind.is_none_or(|kind| k.only.contains(&kind)))
        .map(|k| k.key)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_refer_to_records_that_exist() {
        for r in RECORDS {
            for k in r.keys {
                if let Value::Record { record: name } | Value::List { record: name } = k.value {
                    assert!(RECORDS.iter().any(|r| r.name == name), "{}.{} → {name}", r.name, k.key);
                }
            }
            let mut seen = std::collections::HashSet::new();
            assert!(r.keys.iter().all(|k| seen.insert(k.key)), "duplicate key in {}", r.name);
        }
    }

    #[test]
    fn keys_depend_on_the_kind() {
        assert!(keys("neuron", Some("monostable_integrator")).contains(&"threshold"));
        assert!(!keys("neuron", Some("bistable_integrator")).contains(&"threshold"));
        assert!(keys("neuron", None).contains(&"tonic_rate"));
        assert!(keys("neuron", None).contains(&"name"));
        assert!(keys("connection", None).contains(&"weight"));
        assert_eq!(
            keys("learningRule", Some("stdp_alpha")),
            ["name", "rule", "baseline", "time", "rate"]
        );
        assert_eq!(
            keys("learningRule", Some("istdp")),
            ["name", "rule", "time", "rate", "target_rate"]
        );
    }
}
