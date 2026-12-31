//! JSON messages between clients and the engine (app plan 02 §1–3). TypeScript types are generated from these
//! with `ts-rs` (`cargo test -p spikes-api` writes them to `packages/spikes-client/src/generated/`).
//!
//! Conventions: field and variant names are camelCase; times are milliseconds (`f64`); neurons are dense `u32`
//! indices in description order; ids are `u32`.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A request from a client, with an id echoed in its response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClientMessage {
    /// Chosen by the client; echoed in the response.
    pub id: u32,
    /// What to do.
    pub request: Request,
}

/// A message from the engine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ServerMessage {
    /// The answer to a request.
    Response {
        /// The request's id.
        id: u32,
        /// What happened.
        result: Outcome,
    },
    /// Something happened to a session.
    Notice {
        /// The session.
        session: u32,
        /// What happened.
        notice: Notice,
    },
}

/// A response's result: a value, or an error.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Outcome {
    /// Success.
    Ok(Response),
    /// Failure.
    Error(ApiError),
}

/// Why a request failed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApiError {
    /// What kind of failure.
    pub code: ErrorCode,
    /// A message for people.
    pub message: String,
    /// For parse errors: where in the description.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<SourceError>,
}

/// Kinds of failure.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ErrorCode {
    /// The description doesn't parse (see `spans`).
    Parse,
    /// Not allowed in the session's current state.
    InvalidState,
    /// No such session, neuron, viewer, sensor or modulator.
    NotFound,
    /// An argument is out of range or malformed.
    Invalid,
    /// Recording failed.
    Io,
    /// The simulation didn't answer in time.
    Timeout,
    /// A bug.
    Internal,
}

/// A parse error's position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceError {
    /// Line, from 1.
    pub line: u32,
    /// Column in characters, from 1.
    pub column: u32,
    /// What's wrong.
    pub message: String,
}

/// Everything a client can ask.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Request {
    /// All sessions.
    ListSessions,
    /// A new session from a `.boo` description.
    CreateSession {
        /// A name for people.
        name: String,
        /// The description's text.
        description: String,
    },
    /// Replaces a session's description (not while running); the session goes back to `loaded`.
    UpdateDescription {
        /// The session.
        session: u32,
        /// The new text.
        description: String,
    },
    /// Stops and removes a session.
    CloseSession {
        /// The session.
        session: u32,
    },
    /// Builds (or rebuilds) the network.
    Build {
        /// The session.
        session: u32,
        /// Settings; omitted ones take their defaults.
        #[serde(default)]
        settings: BuildSettings,
    },
    /// Puts the built network back as it was built: time 0, its initial weights and state, and the inputs added
    /// before it first ran. Not while running.
    Reset {
        /// The session.
        session: u32,
    },
    /// The session's description text.
    GetDescription {
        /// The session.
        session: u32,
    },
    /// How the session's cluster is doing (only for a session built on nodes).
    GetCluster {
        /// The session.
        session: u32,
    },
    /// Checks that these node agents answer and run the engine's version, and measures the network to each, before
    /// building on them (no session needed). Takes up to a few seconds if one doesn't answer.
    CheckNodes {
        /// Each as in `build`'s `nodes`; at most 64.
        nodes: Vec<String>,
    },
    /// A description's network, built just to look at (no session needed, nothing runs).
    PreviewNetwork {
        /// The `.boo` text.
        text: String,
    },
    /// Where the built network runs: its nodes and shards, each neuron's node and shard, and its populations and
    /// sets with their pins.
    GetDeployment {
        /// The session.
        session: u32,
    },
    /// The built network: neurons, synapses, modulators.
    GetNetwork {
        /// The session.
        session: u32,
    },
    /// These neurons of the built network, at most 50,000 at once: for a network too big for `getNetwork` to list them all.
    GetNeurons {
        /// The session.
        session: u32,
        /// Neuron indices.
        neurons: Vec<u32>,
    },
    /// Starts or continues a run.
    Start {
        /// The session.
        session: u32,
        /// Simulated seconds per wall second; `null` for as fast as possible.
        speed: Option<f64>,
        /// Run this long, then stop; `null` until stopped.
        #[serde(default)]
        duration_ms: Option<f64>,
        /// Record the run (the engine chooses where; see `listRecordings`).
        #[serde(default)]
        record: bool,
        /// For a session built on nodes, at a set speed: keep every node in lockstep (exact; the default), or let
        /// each follow its copy of the clock (best effort: spikes may arrive late; see `getCluster`).
        #[serde(default)]
        #[ts(optional)]
        lockstep: Option<bool>,
        /// Slow down when the run can't keep up with its speed (see `setAutoSlowdown`); omit to leave it as it is.
        #[serde(default)]
        #[ts(optional)]
        auto_slowdown: Option<bool>,
    },
    /// Pauses a run.
    Pause {
        /// The session.
        session: u32,
    },
    /// Resumes a paused run.
    Resume {
        /// The session.
        session: u32,
    },
    /// Advances a paused run, or a ready session, by this much.
    Step {
        /// The session.
        session: u32,
        /// How far.
        ms: f64,
    },
    /// Changes the speed.
    SetSpeed {
        /// The session.
        session: u32,
        /// Simulated seconds per wall second; `null` for as fast as possible.
        speed: Option<f64>,
    },
    /// Whether a run that can't keep up with its speed slows down to what it can manage, and speeds up again as soon
    /// as it can (off at first), instead of falling behind and catching up later. Frames then give the speed achieved.
    /// Applies at once, and to later runs.
    SetAutoSlowdown {
        /// The session.
        session: u32,
        /// On or off.
        on: bool,
    },
    /// Stops a run. Answered once it has ended; if it was recorded on a cluster, its recording may still be being
    /// collected from the other nodes then ([`Notice::Collecting`]): stopping again leaves the rest there.
    Stop {
        /// The session.
        session: u32,
    },
    /// Sends input to neurons now.
    Stimulate {
        /// The session.
        session: u32,
        /// Neuron indices.
        neurons: Vec<u32>,
        /// Input in mV.
        mv: f32,
    },
    /// Releases a modulator at the network's release site.
    ReleaseModulator {
        /// The session.
        session: u32,
        /// Modulator index.
        modulator: u16,
        /// How much.
        amount: f32,
    },
    /// Adds a synthetic input (only while ready).
    AddInput {
        /// The session.
        session: u32,
        /// The input.
        input: Input,
    },
    /// Gives the run its inputs (an input file's sources, with trials expanded into them) and its trials: once per
    /// build, before it runs; a reset applies them again. Trials are recorded with recorded runs. Replies `done`.
    SetInputs {
        /// The session.
        session: u32,
        /// The sources (unique names).
        sources: Vec<InputSource>,
        /// The run's trials, in order (none without a trial schedule).
        #[serde(default)]
        trials: Vec<Trial>,
        /// The data files the sources' formulas look up with `data("name", t, c)` (CSV or WAV; see
        /// `spikes_signal::data`). Parsed and checked here; each signal keeps the ones it uses.
        #[serde(default)]
        data: Vec<DataFile>,
    },
    /// The run's trials: as given with its inputs, or as recorded for a replay. Replies `trials`.
    GetTrials {
        /// The session.
        session: u32,
    },
    /// The whole run at a glance, since the network was built (or since a saved run went on), or the whole recording for
    /// a replay: how many spikes each group of neighboring neurons made in each stretch of time. Every spike is always
    /// counted, whatever the views show. Allowed once built, also while running. Replies `overview`.
    GetOverview {
        /// The session.
        session: u32,
        /// From when, simulated ms (it starts with the column this is in).
        from_ms: f64,
        /// Until when at most; `null` for all there is.
        #[serde(default)]
        to_ms: Option<f64>,
        /// The simulated ms each column covers: a multiple of 10. At most 5000 columns are possible.
        bin_ms: f64,
        /// The most rows, up to 2000 (but each population has one at least).
        rows: u32,
    },
    /// The spikes of a stretch of time one by one. A run keeps the latest ones, some 30 million on each node; a replay has
    /// all of its recording. Allowed once built, also while running. Replies `spikes`.
    GetSpikes {
        /// The session.
        session: u32,
        /// From when, simulated ms.
        from_ms: f64,
        /// Until when (without it).
        to_ms: f64,
        /// The most to list, up to 100000. If there are more, the reply says only how many.
        most: u32,
    },
    /// Saves a stretch of the run after it happened, as a recording with its spikes, as long as they are kept (see
    /// `getSpikes`). Allowed once built, also while running; not for a replay. Replies `moment`.
    SaveMoment {
        /// The session.
        session: u32,
        /// From when, simulated ms.
        from_ms: f64,
        /// Until when (without it).
        to_ms: f64,
    },
    /// Has runs save moments by themselves, when neurons fire faster than this (`null`: no more): the current run from now
    /// on, and later ones. Each is told of with the notices `momentDue` and
    /// then `momentSaved` or `momentFailed`. After one, the rate has to be
    /// lower for a second before there's another, and a run saves 20 at most. Not for a replay.
    SetTrigger {
        /// The session.
        session: u32,
        /// When to save one.
        trigger: Option<Trigger>,
    },
    /// Runs the session's network with these inputs for a few simulated seconds in a throwaway network of its own,
    /// as fast as possible, and counts the spikes of the whole network and of groups of neurons per time bin. The
    /// session itself (its state, time, inputs) is not touched; it needs only its description (built or not). The
    /// throwaway is built with the session's last build settings (`seed` overrides the seed) and runs on this
    /// engine alone, also for a session on a cluster. Refused for a replay. Replies `testRun`.
    TestRun {
        /// The session whose description is run.
        session: u32,
        /// The sources (unique names), as for `setInputs`.
        sources: Vec<InputSource>,
        /// The trials, as for `setInputs`.
        #[serde(default)]
        trials: Vec<Trial>,
        /// How long to run, in simulated ms (> 0).
        duration_ms: f64,
        /// The width of the bins spikes are counted in, ms (> 0).
        bin_ms: f64,
        /// The groups to count: a name and neuron indices (of the session's network).
        groups: Vec<TestGroup>,
        /// Stop after this much wall-clock time (ms), whatever was reached; default 30000.
        #[serde(default)]
        budget_ms: Option<u32>,
        /// The seed of the throwaway network, instead of the session's last build's.
        #[serde(default)]
        seed: Option<u32>,
        /// The data files the sources' formulas look up, as for `setInputs`.
        #[serde(default)]
        data: Vec<DataFile>,
    },
    /// Fires a pulse source of the run's inputs now (a manual trigger). Replies `done`.
    Fire {
        /// The session.
        session: u32,
        /// The pulse source's name.
        source: String,
    },
    /// Adds a connection, now (also while running).
    Connect {
        /// The session.
        session: u32,
        /// Sending neuron.
        pre: u32,
        /// Receiving neuron.
        post: u32,
        /// Initial (and equilibrium) weight.
        weight: f32,
        /// Inhibitory; `null` for the sending neuron's default.
        #[serde(default)]
        inhibitory: Option<bool>,
        /// A learning rule from the description; `null` for none.
        #[serde(default)]
        learning: Option<String>,
    },
    /// Removes a connection (also while running).
    Prune {
        /// The session.
        session: u32,
        /// Sending neuron.
        pre: u32,
        /// Receiving neuron.
        post: u32,
    },
    /// A neuron's current state.
    QueryNeuron {
        /// The session.
        session: u32,
        /// Neuron index.
        neuron: u32,
    },
    /// Turns membrane recording on or off for neurons.
    Observe {
        /// The session.
        session: u32,
        /// Neuron indices.
        neurons: Vec<u32>,
        /// On or off.
        on: bool,
    },
    /// Starts a live view; frames arrive as binary messages.
    Attach {
        /// The session.
        session: u32,
        /// What to show.
        view: View,
    },
    /// Changes a view.
    UpdateView {
        /// The session.
        session: u32,
        /// The viewer.
        viewer: u32,
        /// What to show.
        view: View,
    },
    /// Ends a view.
    Detach {
        /// The session.
        session: u32,
        /// The viewer.
        viewer: u32,
    },
    /// Connects an external sensor; samples are sent as binary input batches.
    ConnectSensor {
        /// The session.
        session: u32,
        /// The sensor.
        sensor: SensorSpec,
    },
    /// Takes over the sensor called `name` that another connection (the UI, for a source of an input file) declared:
    /// returns a sensor id on this connection to send batches to. The newest sensor of that name; it stays
    /// connected while any connection holds it.
    ClaimSensor {
        /// The session.
        session: u32,
        /// The sensor's name.
        name: String,
    },
    /// Disconnects a sensor.
    DisconnectSensor {
        /// The session.
        session: u32,
        /// The sensor.
        sensor: u32,
    },
    /// The sensors connected to a session (through any connection).
    ListSensors {
        /// The session.
        session: u32,
    },
    /// Recorded runs.
    ListRecordings,
    /// Opens a recorded run (by its id from `listRecordings`) as a replay session; build and start it like a run.
    OpenRecording {
        /// The recording.
        id: String,
    },
    /// Converts a recorded run's tables to Parquet (sorted by time), beside its Arrow files.
    ExportParquet {
        /// The recording.
        id: String,
    },
    /// A replay: jumps to this simulated time (not while running).
    Seek {
        /// The session.
        session: u32,
        /// Where to.
        ms: f64,
    },
    /// Saves a session's run so far, to continue later with `openSave`: once it's built, also while it runs or is paused
    /// (the run waits while its state is written, and then goes on).
    SaveRun {
        /// The session.
        session: u32,
        /// A name for it.
        name: String,
    },
    /// Has runs save themselves every so many minutes (`null`: no more; the default): the current run from now on, and
    /// later ones. The last two of these saves are kept. Each is told of with the notice `runSaved`, or `saveFailed`. Not
    /// for a replay.
    SetAutoSave {
        /// The session.
        session: u32,
        /// How long the run goes on from one save to the next, in real time.
        every_minutes: Option<f64>,
    },
    /// Saved runs.
    ListSaves,
    /// Opens a saved run as a new session, ready at the saved time: start it to continue.
    OpenSave {
        /// The saved run (its id from `listSaves`).
        id: String,
        /// Worker threads (default 1, as for `build`); on each node, with `nodes`.
        #[serde(default)]
        shards: Option<u32>,
        /// Node agents to build it on (as for `build`); none: the engine alone. It may have been saved on others.
        #[serde(default)]
        nodes: Option<Vec<String>>,
        /// Worker threads of each of those nodes (as for `build`).
        #[serde(default)]
        node_shards: Option<Vec<u32>>,
        /// How much of the network each node runs (as for `build`).
        #[serde(default)]
        node_shares: Option<Vec<f64>>,
        /// The shortest delay between those nodes in ms (as for `build`).
        #[serde(default)]
        node_delay_ms: Option<f64>,
    },
    /// Goes on with a session's run after it failed, from the last save there is of it (`goOnFromMs` in its summary): builds
    /// it on those of these nodes that answer, and starts it as it was. If it was recorded, the recording goes on, too:
    /// what came after the save is cut off, and the run records it again. The answer is `wentOn`. After an error it can be
    /// tried again, with other nodes for example.
    GoOn {
        /// The session.
        session: u32,
        /// Worker threads (default 1, as for `build`); on each node, with `nodes`.
        #[serde(default)]
        shards: Option<u32>,
        /// Node agents to go on with (as for `build`); none: the engine alone.
        #[serde(default)]
        nodes: Option<Vec<String>>,
        /// Worker threads of each of those nodes (as for `build`).
        #[serde(default)]
        node_shards: Option<Vec<u32>>,
        /// How much of the network each node runs (as for `build`). The others divide the part of one that doesn't answer.
        #[serde(default)]
        node_shares: Option<Vec<f64>>,
        /// The shortest delay between those nodes in ms (as for `build`).
        #[serde(default)]
        node_delay_ms: Option<f64>,
    },
}

/// How to build a network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct BuildSettings {
    /// Random seed (default 1).
    #[ts(optional)]
    pub seed: Option<u32>,
    /// Worker threads (default 1).
    #[ts(optional)]
    pub shards: Option<u32>,
    /// The shortest connection delay in ms (default 0.1).
    #[ts(optional)]
    pub min_delay_ms: Option<f64>,
    /// Compute all neurons together in steps of this length, in ms (0.02 to 1), if the network allows it
    /// (`Network.timeStepMs` says): much faster for a large network that is active everywhere. 0: each event at its own
    /// time. Omitted: as the description says (`time_step`).
    #[ts(optional)]
    pub time_step_ms: Option<f64>,
    /// Report learning weight changes (default true).
    #[ts(optional)]
    pub record_weights: Option<bool>,
    /// Node agents (`host:port`, each a `spikes-server --node`) to spread the network over, as one cluster this
    /// server coordinates; omitted or empty for this server alone. `name=host:port` for the node the description
    /// calls `name`.
    #[ts(optional)]
    pub nodes: Option<Vec<String>>,
    /// Worker threads of each of `nodes` (in the same order), if not `shards` each as this server.
    #[ts(optional)]
    pub node_shards: Option<Vec<u32>>,
    /// How much of the network each node runs, this server first and then `nodes`: any numbers above 0, relative to
    /// each other (75 and 25, or 3 and 1). Omitted: equal shares. Rounded to whole partitions, of which the network
    /// has 64; each node needs at least as many as it has threads. Results don't depend on it, unless `nodeDelayMs`
    /// is set or the network pins neurons to nodes (then neurons' random numbers do).
    #[ts(optional)]
    pub node_shares: Option<Vec<f64>>,
    /// The shortest delay in ms between neurons on different nodes: connections between them (and modulator releases)
    /// take at least this long. The nodes check in with each other once per shortest delay between them, so a longer
    /// one means fewer check-ins over the network, down to one per 10 ms. Default 0: every delay as described, and
    /// results exactly those of one machine. Otherwise results depend on which neurons share a node.
    #[ts(optional)]
    pub node_delay_ms: Option<f64>,
}

/// Neurons by index, in order: one by one, or consecutive ones by the first and the last.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, type = "Array<number | [number, number]>")]
pub struct Neurons(pub Vec<Neighbors>);

/// Some of [`Neurons`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Neighbors {
    /// One.
    One(u32),
    /// From the first to the last.
    All(u32, u32),
}

impl Neurons {
    /// Adds these at the end: as a range if there are more than two.
    pub fn push(&mut self, range: std::ops::Range<u32>) {
        if range.len() > 2 {
            self.0.push(Neighbors::All(range.start, range.end - 1));
        } else {
            self.0.extend(range.map(Neighbors::One));
        }
    }
}

impl From<Vec<u32>> for Neurons {
    fn from(neurons: Vec<u32>) -> Self {
        let mut some = Self::default();
        for run in neurons.chunk_by(|&a, &b| a.checked_add(1) == Some(b)) {
            some.push(run[0]..run[0] + run.len() as u32);
        }
        some
    }
}

/// A synthetic input running inside the simulation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Input {
    /// Events at Poisson times, each to one random target.
    Poisson {
        /// Neuron indices.
        targets: Neurons,
        /// Mean rate over all targets.
        rate_hz: f64,
        /// Input per event.
        mv: f32,
        /// How long; `null` for ever.
        #[serde(default)]
        duration_ms: Option<f64>,
        /// The neurons draw their events themselves instead of being sent them: the same random process with other
        /// random numbers, and faster at hundreds of events a second for each neuron. (Neurons that can't, and slow
        /// inputs, are sent them all the same.)
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        in_neurons: bool,
    },
    /// Every target, every period.
    Periodic {
        /// Neuron indices.
        targets: Neurons,
        /// Interval.
        period_ms: f64,
        /// Input per pulse.
        mv: f32,
        /// How long; `null` for ever.
        #[serde(default)]
        duration_ms: Option<f64>,
    },
    /// Every target at each time.
    Pulses {
        /// Neuron indices.
        targets: Neurons,
        /// When, ms from the input's start.
        at_ms: Vec<f64>,
        /// Input per pulse.
        mv: f32,
    },
    /// A formula sampled in simulated time (`t`: ms from the input's start), encoded into each channel's neurons.
    Signal {
        /// Each channel's neuron indices.
        channels: Vec<Neurons>,
        /// The formula (the signal language: `t`, `c`, `n`, functions, `rand()`, `gauss()`).
        formula: String,
        /// Time between samples, ms.
        sample_ms: f64,
        /// How samples become input (`current`, `rate` or `threshold`).
        encoding: Encoding,
        /// How long; `null` for ever.
        #[serde(default)]
        duration_ms: Option<f64>,
    },
}

/// A trial of a run's input protocol.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Trial {
    /// Its number, from 1.
    pub number: u32,
    /// Its condition (empty without conditions).
    pub condition: String,
    /// When it starts, ms from the run's start.
    pub start_ms: f64,
    /// When it ends, ms from the run's start.
    pub end_ms: f64,
}

/// A group of neurons whose spikes a test run counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TestGroup {
    /// Its name.
    pub name: String,
    /// Its neurons (indices; a neuron may be in several groups).
    pub neurons: Vec<u32>,
}

/// What a test run counted for one group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TestGroupResult {
    /// Its name, as asked.
    pub name: String,
    /// How many neurons it has (indices out of range don't count).
    pub neurons: u32,
    /// Its spikes in all, within the simulated time reached.
    pub spikes: f64,
    /// Its spikes per bin from time 0.
    pub counts: Vec<u32>,
}

/// The outcome of a test run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TestRunResult {
    /// The simulated time reached, ms (the duration asked, unless the budget stopped it).
    pub sim_ms: f64,
    /// The wall-clock time it took, ms.
    pub elapsed_ms: f64,
    /// False if the wall-clock budget stopped it before the duration.
    pub complete: bool,
    /// The bin width, ms.
    pub bin_ms: f64,
    /// The spikes of the whole network.
    pub spikes: f64,
    /// The whole network's spikes per bin.
    pub counts: Vec<u32>,
    /// The groups, in the order asked.
    pub groups: Vec<TestGroupResult>,
}

/// A data file of a run's inputs, for formulas' `data("name", t, c)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DataFile {
    /// The name formulas use.
    pub name: String,
    /// The file's bytes (a CSV or WAV file), base64.
    pub base64: String,
}

/// A named source of a run's inputs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InputSource {
    /// Its name.
    pub name: String,
    /// When it starts, ms from the run's start.
    #[serde(default)]
    pub start_ms: f64,
    /// What it does.
    pub input: Input,
}

/// Which neurons a view wants.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Selection {
    /// All of them.
    All,
    /// These.
    Neurons {
        /// Neuron indices.
        neurons: Vec<u32>,
    },
    /// None.
    Nothing,
}

/// What a live view shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct View {
    /// Wall-clock ms between frames (default 16).
    #[serde(default = "default_frame_ms")]
    pub frame_ms: f64,
    /// Bytes per second the client can take (default 4 MB/s).
    #[serde(default = "default_budget")]
    pub budget_bytes_per_s: u32,
    /// Spikes from these neurons.
    pub spikes: Selection,
    /// Membrane potential of these neurons, on every update.
    #[serde(default)]
    pub membrane: Vec<u32>,
    /// Weights of synapses onto these neurons that have changed: where each has come to, every frame, or less often
    /// if that is more than the client can take.
    pub weights: Selection,
}

fn default_frame_ms() -> f64 {
    16.0
}

fn default_budget() -> u32 {
    4 << 20
}

/// An external sensor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SensorSpec {
    /// A name for people.
    pub name: String,
    /// Neurons (by index) each channel drives; its length is the channel count.
    pub targets: Vec<Vec<u32>>,
    /// How samples become input.
    pub encoding: Encoding,
    /// Time from a batch's arrival to its first sample, ms (default 20): covers the batch interval plus jitter.
    #[serde(default)]
    #[ts(optional)]
    pub ingress_delay_ms: Option<f64>,
    /// Keep samples that arrive while paused, instead of dropping them (default false: live sensors).
    #[serde(default)]
    pub buffer_while_paused: bool,
}

/// How a sensor's samples become neuron input.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Encoding {
    /// `gainMv × value` per sample.
    Current {
        /// mV per unit.
        gain_mv: f32,
    },
    /// Poisson events at `clamp(value, 0, 1) × maxHz`.
    Rate {
        /// Rate at value 1.
        max_hz: f64,
        /// Input per event.
        mv: f32,
    },
    /// An event per `level` of change, `±mv`.
    Threshold {
        /// Change per event.
        level: f32,
        /// Input per event.
        mv: f32,
    },
    /// The sensor sends events itself.
    Spikes {
        /// Input per event.
        mv: f32,
    },
}

/// Successful results.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Response {
    /// Done; nothing to return.
    Done,
    /// The sessions.
    Sessions {
        /// One summary each.
        sessions: Vec<SessionSummary>,
    },
    /// One session.
    Session {
        /// Its summary.
        session: SessionSummary,
    },
    /// A built network.
    Network {
        /// The network.
        network: Box<Network>,
    },
    /// Neurons of a built network, in the order asked for.
    Neurons {
        /// They.
        neurons: Vec<Neuron>,
    },
    /// A description's text.
    Description {
        /// The `.boo` text.
        text: String,
    },
    /// A cluster's state.
    Cluster {
        /// The state.
        cluster: Cluster,
    },
    /// Node agents checked (`checkNodes`).
    NodeChecks {
        /// Each one's, in the order given.
        checks: Vec<NodeCheck>,
        /// How many shards suit the engine's own machine: its fast cores.
        cores: u32,
    },
    /// A description's network, to look at.
    Preview {
        /// The network.
        preview: Box<NetworkPreview>,
    },
    /// Where a network runs.
    Deployment {
        /// The deployment.
        deployment: Deployment,
    },
    /// What a test run counted.
    TestRun {
        /// The result.
        result: Box<TestRunResult>,
    },
    /// The whole run at a glance.
    Overview {
        /// It.
        overview: Overview,
    },
    /// The spikes of a stretch of time.
    Spikes {
        /// They.
        spikes: Spikes,
    },
    /// A moment was saved.
    Moment {
        /// It.
        moment: Moment,
    },
    /// A run's trials.
    Trials {
        /// In order.
        trials: Vec<Trial>,
    },
    /// A neuron's state.
    Neuron {
        /// The state.
        neuron: NeuronState,
    },
    /// A new viewer.
    Viewer {
        /// Its id; its frames carry it in their header (`viewer`, modulo 2¹⁶).
        viewer: u32,
    },
    /// A new sensor.
    Sensor {
        /// Its id, used in binary input batches.
        sensor: u32,
    },
    /// A session's connected sensors.
    Sensors {
        /// One each.
        sensors: Vec<SensorInfo>,
    },
    /// Recorded runs.
    Recordings {
        /// One each.
        recordings: Vec<Recording>,
    },
    /// A saved run.
    Saved {
        /// It.
        save: SavedRun,
    },
    /// Saved runs.
    Saves {
        /// One each, oldest first.
        saves: Vec<SavedRun>,
    },
    /// A run goes on after a failure (`goOn`).
    WentOn {
        /// From when on.
        from_ms: f64,
        /// The nodes that didn't answer: it goes on without them.
        without: Vec<LeftOut>,
        /// The run is recorded, but its recording couldn't go on, and why not: there's a new one from there on.
        new_recording: Option<String>,
    },
}

/// A node agent that a run goes on without (see `goOn`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LeftOut {
    /// The node, as it was given.
    pub node: String,
    /// Why.
    pub why: String,
}

/// A saved run (see `saveRun`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedRun {
    /// Id (the file name).
    pub id: String,
    /// The name it was given.
    pub name: String,
    /// The simulated time it was saved at.
    pub at_ms: f64,
    /// Size in bytes.
    pub bytes: f64,
    /// The run saved itself (see `setAutoSave`).
    pub automatic: bool,
}

/// Where a session is in its life.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum State {
    /// Parsed, not built.
    Loaded,
    /// Built, not running.
    Ready,
    /// Running.
    Running,
    /// Running, clock paused.
    Paused,
    /// Its run failed: go on from its last save (`goOn`), if there is one, or rebuild.
    Failed,
}

/// A session at a glance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionSummary {
    /// Id.
    pub id: u32,
    /// Name.
    pub name: String,
    /// State.
    pub state: State,
    /// Simulation time.
    pub sim_ms: f64,
    /// Simulated seconds per wall second; `null` for as fast as possible.
    pub speed: Option<f64>,
    /// Neurons (0 until built).
    pub neurons: u32,
    /// A replay of a recording: the recording's last event time; `null` for a live session.
    pub replay_end_ms: Option<f64>,
    /// For a replay: when the recording begins (0, unless it's of a later part of a run).
    #[serde(default)]
    pub replay_start_ms: Option<f64>,
    /// Nodes the session runs on: 1 for this server alone.
    pub nodes: u32,
    /// Why its run failed, if it did.
    #[serde(default)]
    pub failure: Option<String>,
    /// After a failure: the time of the run's last save, from which it can go on (`goOn`).
    #[serde(default)]
    pub go_on_from_ms: Option<f64>,
}

/// A sensor connected to a session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SensorInfo {
    /// Unique among the session's sensors.
    #[ts(type = "number")]
    pub id: u64,
    /// Its name.
    pub name: String,
    /// The neurons (indices) each channel drives.
    pub channels: Vec<Vec<u32>>,
    /// How samples become input: `current`, `rate`, `threshold` or `spikes`.
    pub encoding: String,
    /// Samples (or events) received so far.
    #[ts(type = "number")]
    pub samples: u64,
    /// Neuron inputs produced so far.
    #[ts(type = "number")]
    pub inputs: u64,
    /// Batches received so far.
    #[ts(type = "number")]
    pub batches: u64,
    /// Batches that arrived too late for their place in time, after which the sensor re-anchored its clock.
    #[ts(type = "number")]
    pub late_batches: u64,
    /// Samples discarded while the run was paused (a sensor that doesn't buffer).
    #[ts(type = "number")]
    pub dropped: u64,
}

/// A description's network, built just to look at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NetworkPreview {
    /// Its neurons, and its synapses (for networks of listable size).
    pub network: Network,
    /// The incoming connections of each neuron that the network lists (all of them, unless it's a big one). The others here,
    /// too.
    pub incoming: Vec<u32>,
    /// How many of them are inhibitory.
    pub incoming_inhibitory: Vec<u32>,
    /// Each neuron's outgoing connections.
    pub outgoing: Vec<u32>,
    /// How many of them are inhibitory.
    pub outgoing_inhibitory: Vec<u32>,
    /// The node each neuron is pinned to (`node=`), if any.
    pub pinned: Vec<Option<String>>,
}

/// Where a built network runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Deployment {
    /// Every node: this engine (`main`) first, then the node agents in the order given.
    pub nodes: Vec<DeployedNode>,
    /// The node (an index into `nodes`) of each neuron that `getNetwork` lists: of all of them, unless it's a big network.
    /// The next two, too.
    pub neuron_nodes: Vec<u32>,
    /// Each neuron's shard on its node.
    pub neuron_shards: Vec<u16>,
    /// The node each neuron is pinned to (`node=`), if any, whether or not the pin could be honored.
    pub neuron_pins: Vec<Option<String>>,
    /// Populations, sets, and pinned neurons listed alone, in description order.
    pub groups: Vec<DeployedGroup>,
    /// The nodes the description names (`nodes=[(name=…)]`).
    pub declared_nodes: Vec<String>,
    /// What doesn't fit (pins that weren't honored, named nodes no agent is).
    pub warnings: Vec<String>,
}

/// One node of a deployment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeployedNode {
    /// `main` for this engine, a node agent's name (`name=host:port`), or empty.
    pub name: String,
    /// A node agent's `host:port`; empty for this engine.
    pub address: String,
    /// Neurons on each of its shards.
    #[ts(type = "number[]")]
    pub shard_neurons: Vec<u64>,
    /// Synapses it made (onto its own neurons), when built.
    #[ts(type = "number")]
    pub synapses: u64,
}

/// A population, set or pinned neuron, and where its neurons run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DeployedGroup {
    /// Its name.
    pub name: String,
    /// `population`, `set` or `neuron`.
    pub kind: String,
    /// The node it's pinned to (`node=`), if any.
    pub pinned: Option<String>,
    /// Its neurons on each node.
    #[ts(type = "number[]")]
    pub per_node: Vec<u64>,
}

/// A session's cluster: this server (the coordinator, node 0) and its node agents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Cluster {
    /// Every node, the coordinator first.
    pub nodes: Vec<ClusterNode>,
    /// How often the nodes have checked in with each other in the current (or last) run.
    #[ts(type = "number")]
    pub rounds: u64,
    /// Wall time the coordinator spent waiting for the other nodes in that run, in ms: for them to do their part, and
    /// for the network (`networkMs` of it).
    pub waited_ms: f64,
    /// Spikes and other events received from the other nodes in that run.
    #[ts(type = "number")]
    pub received: u64,
    /// Events that arrived too late for their time and were delivered late, since the network was built (always 0 in
    /// lockstep).
    #[ts(type = "number")]
    pub late: u64,
    /// The current (or last) run kept every node in lockstep.
    pub lockstep: bool,
    /// The current (or last) run went as fast as possible from its start to its end, without a pause: the shards waited
    /// only for each other and for other nodes, never for the clock.
    pub flat_out: bool,
    /// How much of the current (or last) run every node spent waiting at once, in ms: for the network between them
    /// (0 without lockstep).
    pub network_ms: f64,
    /// The shortest delay between nodes it was built with, in ms (0: as described).
    pub node_delay_ms: f64,
    /// How timely events have been on each link between nodes since the network was built.
    pub links: Vec<ClusterLink>,
    /// Why the cluster failed, if it did.
    pub failure: Option<String>,
}

/// What checking a node agent found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NodeCheck {
    /// How long a message to it and its answer took, on average, in ms: what each check-in of a run in lockstep takes at
    /// least. `null` if it can't be used.
    pub round_trip_ms: Option<f64>,
    /// The slowest of them, in ms.
    pub slowest_ms: Option<f64>,
    /// Each of them, in ms, in order: up to 200, sent one after the other for at most about 2 s.
    pub times_ms: Vec<f64>,
    /// How many shards suit its machine: its cores, without the slow (efficiency) cores of a Mac. `null` if it can't be
    /// used.
    pub cores: Option<u32>,
    /// Why it can't be used: it didn't answer, or runs another version.
    pub error: Option<String>,
}

/// Events from one node to another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClusterLink {
    /// Sending node (0 is the coordinator).
    pub from: u32,
    /// Receiving node.
    pub to: u32,
    /// Events received.
    #[ts(type = "number")]
    pub events: u64,
    /// Of those, events that arrived after their time and were delivered late.
    #[ts(type = "number")]
    pub late: u64,
    /// The largest lateness, in ms of simulation time.
    pub max_late_ms: f64,
    /// The 99th percentile of lateness over late events, in ms.
    pub p99_late_ms: f64,
}

/// One node of a cluster.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ClusterNode {
    /// `host:port` of its agent; "coordinator" for this server.
    pub address: String,
    /// Events the coordinator sent it in the current (or last) run.
    #[ts(type = "number")]
    pub events_sent: u64,
    /// Bytes the coordinator sent it in that run.
    #[ts(type = "number")]
    pub bytes_sent: u64,
    /// Wall time since the current run started, or the last run's, in ms, when the node measured `shardsWaitedMs`.
    pub run_ms: f64,
    /// How much of `runMs` each of the node's shards has waited: for other shards or nodes, or for the clock. The rest
    /// it was busy. Empty until the node first reports it (every half second, and at the run's end).
    pub shards_waited_ms: Vec<f64>,
    /// How many events (spikes arriving, inputs, timers) the neurons of each partition the node runs handled in the
    /// run, in order: where the work is. The network's partitions are numbered through its nodes. Reported with
    /// `shardsWaitedMs`.
    #[ts(type = "Array<number>")]
    pub partition_events: Vec<u64>,
    /// How many shards its machine can run at once (its processor's cores or threads). Reported with `shardsWaitedMs`.
    pub cores: u32,
    /// How far behind the clock the node is, in ms of wall time. `None` in lockstep (the nodes wait for each other, and
    /// don't follow the clock on their own), or when not running.
    pub behind_ms: Option<f64>,
    /// How many of the network's 64 partitions it runs (each expected to be about the same work): its share.
    pub partitions: u32,
    /// How much of the network's expected work is pinned to it (0 to 1; `node=` in the description), whatever its
    /// share.
    pub pinned: f64,
}

/// A built network.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Network {
    /// How many neurons there are.
    pub neuron_count: u32,
    /// The neurons, in order of index: all of them for networks of up to 50,000. Of a bigger one, those in no population,
    /// and about 50,000 of the others: some of each population (`getNeurons` gives any).
    pub neurons: Vec<Neuron>,
    /// A bigger network's populations, in order: all neurons but for their positions. (None for smaller ones.)
    pub populations: Vec<Population>,
    /// Synapses, grouped by receiving neuron: all of them for networks of up to 500,000 synapses, none for bigger
    /// ones (`getNeuron` gives a neuron's own).
    pub synapses: Vec<Synapse>,
    /// How many synapses there are.
    #[ts(type = "number")]
    pub synapse_count: u64,
    /// Modulator names by index.
    pub modulators: Vec<String>,
    /// Learning rules new connections can use.
    pub learning_rules: Vec<String>,
    /// The description's sets, in description order.
    pub sets: Vec<NeuronSet>,
    /// The length of the steps that all neurons are computed in together, in ms; none: each event at its own time.
    pub time_step_ms: Option<f64>,
    /// Why they aren't computed in steps, although it was asked for.
    pub not_in_steps: Option<String>,
    /// What the network has to fit in, if the description says.
    pub shape: Option<Box<Shape>>,
    /// The body that its muscles bend, if the description gives one.
    pub body: Option<Box<Body>>,
    /// The random input that the description gives neurons all the time, besides the run's inputs. (None in a replay.)
    pub background: Vec<Background>,
}

/// Random input that neurons get all the time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Background {
    /// Mean rate for each neuron, Hz.
    pub rate_hz: f64,
    /// Each input, mV.
    pub input_mv: f64,
    /// Which neurons they are, as ranges of indices: from the first, up to but not including the second.
    pub members: Vec<(u32, u32)>,
}

/// A body that bends toward the side whose muscles fire more.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Body {
    /// The time constant with which a muscle's pull fades after a spike, ms.
    pub pull_ms: f64,
    /// The time constant with which the body follows its muscles, ms.
    pub follow_ms: f64,
    /// How much more one side fires than the other, Hz, to bend it `tanh(1)`, about 3/4, of the most it can.
    pub full_difference_hz: f64,
    /// The most it bends, radians over its whole length.
    pub most_bend: f64,
    /// Its muscles, those with the same settings together. There are some on each side.
    pub muscles: Vec<Muscles>,
    /// The neurons that feel a touch on it, those with the same settings together.
    pub touch: Vec<Touch>,
}

/// Neurons that feel a touch on the body, with the same settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Touch {
    /// How far each feels from its own place along the body, µm: toward the body's start (its head).
    pub ahead_um: f64,
    /// The same toward its end.
    pub behind_um: f64,
    /// While it's touched, a neuron gets input at this rate, Hz.
    pub rate_hz: f64,
    /// Each of these inputs, mV.
    pub input_mv: f64,
    /// Which neurons they are, as ranges of indices: from the first, up to but not including the second.
    pub members: Vec<(u32, u32)>,
}

/// Neurons that are muscles with the same settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Muscles {
    /// The side of the body they pull on.
    pub side: BodySide,
    /// How strongly each pulls, times the usual.
    pub strength: f64,
    /// Which neurons they are, as ranges of indices: from the first, up to but not including the second.
    pub members: Vec<(u32, u32)>,
}

/// A side of a body.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BodySide {
    /// Its back.
    Back,
    /// Its belly.
    Belly,
}

/// What a network has to fit in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Shape {
    /// A tube with round ends: every point within the radius of its center line.
    Tube {
        /// Points of the center line, in µm, close enough together to go straight from each to the next.
        points: Vec<[f64; 3]>,
        /// The radius at each of them, in µm.
        radii: Vec<f64>,
    },
}

impl Network {
    /// The indices of the neurons whose names start with `prefix`, listed or not, in order.
    pub fn neurons_named(&self, prefix: &str) -> Vec<u32> {
        let listed = self
            .neurons
            .iter()
            .filter(|n| n.name.starts_with(prefix))
            .map(|n| n.index);
        let others = self.populations.iter().flat_map(|p| {
            (0..p.count)
                .filter(|&k| p.neuron_name(k).starts_with(prefix))
                .map(|k| p.first + k)
        });
        let mut found: Vec<u32> = listed.chain(others).collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// A population of a big network: neurons one after another that differ only in name and position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Population {
    /// Its name.
    pub name: String,
    /// The index of its first neuron.
    pub first: u32,
    /// How many neurons it has.
    pub count: u32,
    /// Their names, if they aren't `<name>-0`, `<name>-1`, …
    pub names: Option<Vec<String>>,
    /// Dynamics class.
    pub kind: String,
    /// Outgoing connections default to inhibitory.
    pub inhibitory: bool,
    /// Each spike's amplitude in mV.
    pub spike_mv: f32,
}

impl Population {
    /// The name of its `k`th neuron, from 0.
    fn neuron_name(&self, k: u32) -> Cow<'_, str> {
        match self.names.as_ref().and_then(|names| names.get(k as usize)) {
            Some(name) => name.into(),
            None => format!("{}-{k}", self.name).into(),
        }
    }
}

/// How many spikes each group of neurons made in each stretch of simulated time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Overview {
    /// When the counting began: 0, or where a saved run went on. It can be within the first column.
    pub began_ms: f64,
    /// When the first column starts.
    pub from_ms: f64,
    /// Until when the spikes are counted: so far, or until the end of what was asked for. It can be within the last
    /// column.
    pub until_ms: f64,
    /// The simulated ms each column covers: as asked, or 100 or more if so much detail isn't kept any more of a time so
    /// long ago.
    pub bin_ms: f64,
    /// Population by population; within one, from one end to the other along its longest side.
    pub rows: Vec<OverviewRow>,
    /// The spikes: all rows of the first column, then of the next.
    pub counts: Vec<u32>,
}

/// One row of an overview: neighbors of one population.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OverviewRow {
    /// The population's name (empty for neurons listed on their own).
    pub population: String,
    /// How many neurons the row stands for.
    pub neurons: u32,
}

/// The spikes of a stretch of simulated time, one by one, in the order of time: the first neuron, place and time are the
/// first spike's, and so on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Spikes {
    /// All of them are known from here on: as asked, or later if older ones aren't kept any more.
    pub from_ms: f64,
    /// And until here (without it): as asked, or as far as the run has come.
    pub until_ms: f64,
    /// How many there are.
    #[ts(type = "number")]
    pub count: u64,
    /// Which neuron, by index. This and the others are empty if there are more than were to be listed.
    pub neurons: Vec<u32>,
    /// The neuron's place in the order that an overview's rows are in: those of its first row come first.
    pub places: Vec<u32>,
    /// When, simulated ms.
    pub times_ms: Vec<f64>,
}

/// When a run saves a moment by itself: as soon as the mean rate, over 100 ms, is at least so high.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Trigger {
    /// Hz per neuron.
    pub above_hz: f64,
    /// Whose rate.
    pub of: TriggerOf,
    /// The moment begins so many simulated ms before that.
    pub before_ms: f64,
    /// And ends so many after it.
    pub after_ms: f64,
}

/// Whose rate a trigger looks at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum TriggerOf {
    /// That of all neurons.
    Network,
    /// Each population's: one is enough.
    AnyPopulation,
    /// One population's.
    Population {
        /// Its name.
        name: String,
    },
}

/// A moment of a run that was saved as a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Moment {
    /// The recording's id.
    pub recording: String,
    /// When it begins: as asked, or later if older spikes weren't kept any more.
    pub from_ms: f64,
    /// When it ends: as asked, or where the run was.
    pub until_ms: f64,
    /// Its spikes.
    #[ts(type = "number")]
    pub spikes: u64,
}

/// A named set of neurons from the network description.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NeuronSet {
    /// Its name.
    pub name: String,
    /// Its neurons, in order: from one index up to (not including) another, and so on.
    pub members: Vec<(u32, u32)>,
}

/// One neuron.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Neuron {
    /// Index.
    pub index: u32,
    /// Name.
    pub name: String,
    /// Its population (empty for a neuron listed on its own).
    pub population: String,
    /// Dynamics class.
    pub kind: String,
    /// Position in µm.
    pub position: [f64; 3],
    /// Outgoing connections default to inhibitory.
    pub inhibitory: bool,
    /// Each spike's amplitude in mV (its `spike_potential`).
    pub spike_mv: f32,
    /// Spatial cell (for binned frames).
    pub cell: u32,
}

/// One synapse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Synapse {
    /// Receiving neuron.
    pub post: u32,
    /// Index on the receiving neuron.
    pub synapse: u32,
    /// Sending neuron.
    pub pre: u32,
    /// Initial weight.
    pub weight: f32,
    /// Inhibitory.
    pub inhibitory: bool,
    /// How long after a spike of the sender it arrives: the synaptic delay and the way along the axon. (Left out where it
    /// isn't known, as in some recordings.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub delay_ms: Option<f64>,
    /// Where it bends to stay inside the network's shape, µm, from the sending neuron to the receiving one. Left out if it is
    /// straight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub corners: Option<Vec<[f64; 3]>>,
}

/// A neuron's state as of its last update.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NeuronState {
    /// Membrane potential, mV.
    pub membrane_mv: f64,
    /// Intrinsic-plasticity offset, mV.
    pub intrinsic_mv: f64,
    /// Firing-rate estimate, Hz.
    pub rate_hz: f64,
    /// Time of the last update.
    pub last_event_ms: f64,
    /// Time of the last spike.
    pub last_spike_ms: Option<f64>,
    /// The session's simulated time when this was queried (e.g. for how long ago the last spike was).
    pub now_ms: f64,
    /// Firing tonically.
    pub tonic: bool,
    /// Spikes so far.
    pub spikes: u32,
    /// Incoming synapses.
    pub synapses: Vec<SynapseState>,
}

/// An incoming synapse's state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SynapseState {
    /// Sending neuron.
    pub pre: u32,
    /// Weight.
    pub weight: f32,
    /// Three-factor eligibility.
    pub eligibility: f32,
}

/// A recorded run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Recording {
    /// Id (the directory name).
    pub id: String,
    /// Where it is on the engine's machine.
    pub path: String,
    /// Its tables' files.
    pub files: Vec<RecordingFile>,
}

/// One file of a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecordingFile {
    /// File name, e.g. `spikes.parquet`.
    pub name: String,
    /// Size in bytes.
    pub bytes: f64,
}

/// Things that happen to a session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum Notice {
    /// The state changed.
    StateChanged {
        /// The new state.
        state: State,
    },
    /// A run ended.
    RunEnded {
        /// Simulation time at the end.
        sim_ms: f64,
        /// The recording's id, if recorded.
        recording: Option<String>,
    },
    /// The run is over, and its recording is being collected from the cluster's other nodes. (The state is still
    /// `running` meanwhile. Sent only if it takes a while.)
    Collecting {
        /// How many bytes have come.
        #[ts(type = "number")]
        done_bytes: u64,
        /// Of so many.
        #[ts(type = "number")]
        total_bytes: u64,
    },
    /// Recording failed, or a part of it is missing (the run went on).
    RecordingFailed {
        /// Why.
        message: String,
    },
    /// A rate got as high as the session's trigger says (see `setTrigger`): the moment is saved once the run gets to its
    /// end.
    MomentDue {
        /// Since when it's so high, simulated ms.
        at_ms: f64,
        /// Where the moment ends.
        until_ms: f64,
    },
    /// A moment was saved by itself.
    MomentSaved {
        /// When it was due, simulated ms.
        at_ms: f64,
        /// It.
        moment: Moment,
        /// This run saves no more by itself.
        last: bool,
    },
    /// One couldn't be saved.
    MomentFailed {
        /// When it was due, simulated ms.
        at_ms: f64,
        /// Why not.
        message: String,
    },
    /// The run has saved itself (see `setAutoSave`).
    RunSaved {
        /// It.
        save: SavedRun,
    },
    /// It couldn't. It goes on, and will try again.
    SaveFailed {
        /// Why not.
        message: String,
    },
    /// Connections were added or pruned: fetch the network again.
    NetworkChanged,
    /// A sensor connected or disconnected: list them again (`listSensors`).
    SensorsChanged,
    /// The run failed.
    Failed {
        /// Why.
        message: String,
        /// The time of its last save, from which it can go on (`goOn`); `null` if there is none.
        #[serde(default)]
        go_on_from_ms: Option<f64>,
    },
}
