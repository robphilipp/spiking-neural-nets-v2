//! One network: its description, the built runtime, and the run thread.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use spikes_dna::NetworkDescription;
use spikes_model::Phase;
use spikes_network::{
    BackgroundInput, BuildOptions, Event, ModulatorMsg, ModulatorRef, Network, NeuronActor, NeuronMsg, NeuronRef,
    PeriodicInput, PoissonInput, PulseInput, Runtime, SignalInput, SimMsg,
};
use spikes_record::{MomentRecorder, RecordOptions, Recorder, RunInfo, SensorLog, Summary};
use tempo_runtime::{ClockHandle, Control, Jitter, RuntimeConfig, SimDuration, SimTime, Visit};

use crate::cluster::{
    ClockOrder, ClusterPlan, Coordinator, Follower, Forwarder, NewSynapse, NodeSetup, NodeSplit, RouteChange,
    node_entries,
};
use crate::moments::{Moments, SavedMoment, Watcher};
use crate::network::NetworkInfo;
use crate::overview::{Counted, Overview, OverviewQuery, SpikeCounts};
use crate::recent::{RecentSpikes, SpikeList};
use crate::sensors::{Moment, Sensor, SensorSpec};
use crate::viewer::{Hub, Reports, ViewSettings, Viewer};
use crate::watching::{NodeViews, Wanted, Wishes};
use crate::weights::WeightWatch;
use crate::{SessionError, SessionId};

/// How long a query waits for a running simulation to answer.
const QUERY_TIMEOUT: Duration = Duration::from_secs(5);

/// Where a session is in its life.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// The description is parsed; nothing is built.
    Loaded,
    /// Built, and not running: ready to start (or continue) a run.
    Ready,
    /// A run is in progress.
    Running,
    /// A run is in progress with the clock paused.
    Paused,
    /// Something failed; rebuild to continue.
    Failed,
}

/// How fast simulation time passes.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Speed {
    /// As fast as the machine can go.
    AsFastAsPossible,
    /// Simulated seconds per wall-clock second: 1 is real time, 0.25 is four times slower, 4 is four times faster.
    Factor(f64),
}

impl Speed {
    /// Sets the clock running at this speed (a clock left paused by an earlier run is resumed).
    fn apply(self, clock: &ClockHandle) {
        match self {
            Self::AsFastAsPossible => clock.set_as_fast_as_possible(),
            Self::Factor(f) => {
                clock.set_time_factor(1.0 / f);
                clock.resume();
            }
        }
    }

    fn check(self) -> Result<Self, SessionError> {
        match self {
            Self::Factor(f) if !(f.is_finite() && f > 0.0) => Err(SessionError::Invalid(format!(
                "speed must be positive and finite, not {f}"
            ))),
            _ => Ok(self),
        }
    }
}

/// The default shortest connection delay: 100 µs. Chemical synapses take ~0.3 ms or more to transmit, and shorter
/// delays (from neurons a few µm apart) would shrink the shards' synchronization windows to µs, making multi-shard
/// runs slower than one shard. Set `BuildSettings::min_delay` to zero for the raw `distance / speed` delays.
pub const DEFAULT_MIN_DELAY: SimDuration = SimDuration::from_micros(100);

/// The most shards a session, or a node of its cluster, can run on: one per partition of the network.
pub(crate) const MAX_SHARDS: usize = 64;

/// How to build the network.
#[derive(Copy, Clone, Debug)]
pub struct BuildSettings {
    /// Seed for the runtime and for random initial weights.
    pub seed: u64,
    /// Worker threads.
    pub shards: usize,
    /// The shortest connection delay (see [`DEFAULT_MIN_DELAY`]).
    pub min_delay: SimDuration,
    /// Timing noise on every connection.
    pub jitter: Jitter,
    /// Report every learning weight change, while something uses them: a recording, or a viewer that shows weights.
    pub record_weights: bool,
    /// Build with plasticity off (see [`BuildOptions::freeze_plasticity`]), to test a trained network.
    pub freeze_plasticity: bool,
}

impl Default for BuildSettings {
    fn default() -> Self {
        let options = BuildOptions::default();
        Self {
            seed: 1,
            shards: 1,
            min_delay: DEFAULT_MIN_DELAY,
            jitter: options.jitter,
            record_weights: true,
            freeze_plasticity: false,
        }
    }
}

/// How to run.
#[derive(Clone, Debug)]
pub struct RunSettings {
    /// Simulation speed.
    pub speed: Speed,
    /// Run for this long, then stop; `None` runs until stopped (or, as fast as possible, until nothing is left to
    /// do).
    pub duration: Option<SimDuration>,
    /// Record the run into this directory.
    pub record: Option<PathBuf>,
}

impl Default for RunSettings {
    fn default() -> Self {
        Self {
            speed: Speed::Factor(1.0),
            duration: None,
            record: None,
        }
    }
}

/// A synthetic input running inside the simulation, from the current time on.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InputSpec {
    /// Each event goes to one target chosen at random, at Poisson-distributed times.
    Poisson {
        /// Neurons (by index).
        targets: Vec<u32>,
        /// Mean rate in Hz (over all targets).
        rate_hz: f64,
        /// Input per event in mV.
        mv: f32,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
    },
    /// Every target, every `period`.
    Periodic {
        /// Neurons (by index).
        targets: Vec<u32>,
        /// Interval.
        period: SimDuration,
        /// Input per pulse in mV.
        mv: f32,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
    },
    /// Every target at each of `times` (from the input's start).
    Pulses {
        /// Neurons (by index).
        targets: Vec<u32>,
        /// When, from the input's start.
        times: Vec<SimDuration>,
        /// Input per pulse in mV.
        mv: f32,
    },
    /// A formula sampled in simulated time (`t` in ms from the input's start), encoded, into each channel's neurons.
    Signal {
        /// Each channel's neurons (by index).
        channels: Vec<Vec<u32>>,
        /// The formula (see `spikes_signal::formula`).
        formula: String,
        /// Time between samples.
        sample: SimDuration,
        /// How samples become input.
        encoding: spikes_signal::SampleEncoding,
        /// The noise key (set by [`Session::set_inputs`] from the seed and the source's name).
        key: u64,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
        /// The data files the formula's `data(…)` looks up (those it uses). Part of the spec, so a reset and a
        /// saved run keep them.
        data: Vec<spikes_signal::DataFile>,
    },
    /// [`Self::Poisson`] with the events drawn inside the neurons rather than sent to them: the same random process
    /// (other random numbers), and much less to compute where every neuron gets hundreds of events a second or more.
    /// Neurons that can't (see `spikes_model::Model::draws_background`), and slow sources, get them sent.
    Background {
        /// Neurons (by index).
        targets: Vec<u32>,
        /// Mean rate in Hz (over all targets).
        rate_hz: f64,
        /// Input per event in mV.
        mv: f32,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
    },
}

/// Below this rate per neuron, in Hz, a neuron doesn't draw its events itself: it would wake to look ahead about as
/// often as they come.
const MIN_BACKGROUND_HZ: f64 = 200.0;

impl InputSpec {
    /// Every neuron it reaches.
    fn targets(&self) -> Vec<u32> {
        match self {
            Self::Poisson { targets, .. }
            | Self::Background { targets, .. }
            | Self::Periodic { targets, .. }
            | Self::Pulses { targets, .. } => targets.clone(),
            Self::Signal { channels, .. } => channels.iter().flatten().copied().collect(),
        }
    }

    /// Checks it can run, without starting it.
    fn validate(&self, network: &NetworkInfo) -> Result<(), SessionError> {
        if let Some(&i) = self.targets().iter().find(|&&i| network.id(i).is_none()) {
            return Err(SessionError::NotFound(format!("neuron {i}")));
        }
        match self {
            Self::Poisson { rate_hz, .. } | Self::Background { rate_hz, .. }
                if !(rate_hz.is_finite() && *rate_hz > 0.0) =>
            {
                Err(SessionError::Invalid(format!("rate must be positive, not {rate_hz}")))
            }
            Self::Periodic { period, .. } if period.is_zero() => {
                Err(SessionError::Invalid("the period must be positive".into()))
            }
            Self::Signal {
                formula,
                sample,
                channels,
                data,
                ..
            } => {
                if sample.is_zero() {
                    return Err(SessionError::Invalid("the sample interval must be positive".into()));
                }
                let compiled = spikes_signal::Formula::compile(formula)
                    .map_err(|e| SessionError::Invalid(format!("formula: {e}")))?;
                check_data(&compiled, data, channels.len())
            }
            _ => Ok(()),
        }
    }
}

/// Checks that every data file a formula looks up is given, can be read, and has the channels the formula reads
/// (`data("x", t, c)` needs one per channel of the source; `data("x", t)` one; `data("x", t, 3)` four).
fn check_data(
    formula: &spikes_signal::Formula,
    files: &[spikes_signal::DataFile],
    channels: usize,
) -> Result<(), SessionError> {
    use spikes_signal::DataChannel;
    let invalid = |m: String| SessionError::Invalid(m);
    let sets = spikes_signal::DataSets::load(files).map_err(|e| invalid(e.to_string()))?;
    for u in formula.data_uses() {
        let set = sets
            .get(&u.name)
            .ok_or_else(|| invalid(format!("no data file named '{}'", u.name)))?;
        let needed = match u.channel {
            DataChannel::Zero => 1,
            DataChannel::C => channels,
            DataChannel::Fixed(k) => k as usize + 1,
            DataChannel::Computed => 0,
        };
        if set.channel_count() < needed {
            return Err(invalid(format!(
                "data file '{}' has {} channel{}, the source needs {needed}",
                u.name,
                set.channel_count(),
                if set.channel_count() == 1 { "" } else { "s" }
            )));
        }
    }
    Ok(())
}

/// A trial of a run's input protocol (app plan 05 §2.1): the UI expands an input file's trials into its sources'
/// on-periods, and gives the engine the trials too, to record them and show them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trial {
    /// Its number, from 1.
    pub number: u32,
    /// Its condition (empty without conditions).
    pub condition: String,
    /// When it starts and ends, from the run's start.
    pub start: SimDuration,
    pub end: SimDuration,
}

/// A named input of an input file, as the engine runs it (app plan 05): [`Session::set_inputs`].
#[derive(Clone, Debug, PartialEq)]
pub struct InputSource {
    /// Its name (unique in the set; it keys the signal's noise, and [`Session::fire`] finds it by it).
    pub name: String,
    /// When it starts, from the run's start.
    pub start: SimDuration,
    /// What it does.
    pub input: InputSpec,
}

/// Something that happened to a session.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionNotice {
    /// The state changed.
    StateChanged(State),
    /// Connections were added or pruned: fetch the network again.
    NetworkChanged,
    /// A sensor connected or disconnected: list them again.
    SensorsChanged,
    /// A run ended (reached its duration, was stopped, or ran out of events).
    RunEnded {
        /// Simulation time at the end.
        at: SimTime,
        /// The recording, if the run was recorded.
        recording: Option<Summary>,
    },
    /// The run is over, and its recording is being collected from the cluster's other nodes.
    Collecting {
        /// How many bytes have come.
        done: u64,
        /// Of so many.
        total: u64,
    },
    /// Recording failed, or a part of it is missing; the run itself was not affected.
    RecordingFailed(String),
    /// A rate got as high as the session's trigger says, at `at`: the moment is saved once the run gets to `until`.
    MomentDue {
        /// Since when it's so high.
        at: SimTime,
        /// Where the moment ends.
        until: SimTime,
    },
    /// A moment was saved by itself (see [`Session::set_trigger`]).
    MomentSaved {
        /// When it was due.
        at: SimTime,
        /// The moment.
        moment: SavedMoment,
        /// This run saves no more by itself.
        last: bool,
    },
    /// One couldn't be saved.
    MomentFailed {
        /// When it was due.
        at: SimTime,
        /// Why not.
        why: String,
    },
    /// The run thread panicked.
    Failed(String),
}

/// A neuron's state, as of its last update.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NeuronSnapshot {
    /// Membrane potential in mV at `last_event`.
    pub membrane_mv: f64,
    /// Intrinsic-plasticity offset in mV.
    pub intrinsic_mv: f64,
    /// Firing-rate estimate in Hz.
    pub rate_hz: f64,
    /// When it last updated.
    pub last_event: SimTime,
    /// When it last spiked.
    pub last_spike: Option<SimTime>,
    /// Whether it is firing tonically.
    pub tonic: bool,
    /// Spikes so far.
    pub spikes: u64,
    /// Incoming synapses: (pre index, weight, eligibility).
    pub synapses: Vec<(u32, f32, f32)>,
}

struct Built {
    rt: Runtime,
    /// The built network (`None` for a replay, whose actors are ghosts of a recorded run).
    net: Option<Network>,
}

enum Stage {
    Loaded,
    Ready(Box<Built>),
    Running {
        control: Control<SimMsg, Event>,
        clock: ClockHandle,
    },
    Failed(String),
}

struct Inner {
    text: String,
    description: NetworkDescription,
    settings: BuildSettings,
    speed: Speed,
    phase: Stage,
    network: Arc<NetworkInfo>,
    /// The spikes since the network was built, or of the whole recording.
    counts: Option<Arc<SpikeCounts>>,
    /// The latest of them one by one (a replay has them all).
    recent: Option<Arc<RecentSpikes>>,
    /// For a replay: the recording.
    replay: Option<Arc<crate::replay::ReplayData>>,
    /// The built network's wiring (routes, delays, synapse parameter sets), for connections made later.
    wiring: Option<Arc<Network>>,
    release_site: Option<ModulatorRef>,
    /// Node agents to build on (see [`crate::cluster`]); empty for this process alone.
    nodes: Vec<String>,
    /// How the network is divided between them (see [`Session::set_split`]).
    split: NodeSplit,
    /// The shortest delay between those nodes (see [`Session::set_node_delay`]).
    node_delay: SimDuration,
    /// The cluster this session coordinates, once built on nodes.
    cluster: Option<Arc<Coordinator>>,
    /// This session is a node of another session's cluster.
    member: Option<Arc<Forwarder>>,
    /// As a node: why its part of the last run's recording failed, if it did.
    part_failed: Option<String>,
    /// A cluster's paced runs wait for every node at every window (exact), rather than each node following its copy
    /// of the clock (best effort).
    lockstep: bool,
    /// Paced runs that can't keep up slow their clock down (see [`Session::set_auto_slowdown`]).
    auto_slowdown: bool,
    /// Inputs added since the build, and when: a saved run adds them again before restoring.
    inputs: Vec<(InputSpec, SimTime)>,
    /// The input set given since the build ([`Session::set_inputs`]), and its trials, which a reset applies again.
    input_set: Option<(Vec<InputSource>, Vec<Trial>)>,
    /// What the network was last built on; none after a build that failed.
    built_on: Option<BuiltOn>,
    /// Each neuron's node and shard, once asked for or a run starts (a run takes the runtime, but not the neurons'
    /// homes with it).
    homes: Option<Arc<Vec<(u32, u16)>>>,
}

/// What a network was built on: node agents (none for this process alone), how it's divided between them, and the
/// synapses each node made (this one first; none for this process alone).
#[derive(Clone, Default)]
struct BuiltOn {
    nodes: Vec<String>,
    split: NodeSplit,
    node_delay: SimDuration,
    synapses: Vec<u64>,
}

struct Shared {
    id: SessionId,
    name: String,
    inner: Mutex<Inner>,
    /// Signaled when a run ends, and when its recording is about to be collected.
    changed: Condvar,
    collecting: Collecting,
    moments: Moments,
    listeners: Mutex<Vec<Sender<SessionNotice>>>,
    hub: Arc<Hub>,
    /// Sensor data of the current recorded run.
    sensor_log: Mutex<Option<SensorLog>>,
    /// Connected sensors (from any connection), and the next key for one.
    sensors: Mutex<Vec<crate::sensors::SensorEntry>>,
    next_sensor_key: std::sync::atomic::AtomicU64,
    next_sensor: std::sync::atomic::AtomicU32,
}

/// Collecting a recording from the other nodes of a cluster, after its run.
#[derive(Default)]
struct Collecting {
    now: AtomicBool,
    /// Whatever hasn't come yet is to stay on the nodes.
    leave: AtomicBool,
}

/// A handle to a session. Cheap to clone; every method can be called from any thread.
#[derive(Clone)]
pub struct Session {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("id", &self.shared.id)
            .field("name", &self.shared.name)
            .field("state", &self.state())
            .finish()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Session {
    pub(crate) fn new(id: SessionId, name: String, text: String) -> Result<Self, SessionError> {
        let description = spikes_dna::parse(&text).map_err(SessionError::Parse)?;
        Ok(Self::described(id, name, text, description))
    }

    pub(crate) fn described(id: SessionId, name: String, text: String, description: NetworkDescription) -> Self {
        Self {
            shared: Arc::new(Shared {
                id,
                name,
                inner: Mutex::new(Inner {
                    text,
                    description,
                    settings: BuildSettings::default(),
                    speed: Speed::Factor(1.0),
                    phase: Stage::Loaded,
                    network: Arc::default(),
                    counts: None,
                    recent: None,
                    wiring: None,
                    replay: None,
                    release_site: None,
                    nodes: Vec::new(),
                    split: NodeSplit::default(),
                    node_delay: SimDuration::ZERO,
                    cluster: None,
                    member: None,
                    part_failed: None,
                    lockstep: true,
                    auto_slowdown: false,
                    inputs: Vec::new(),
                    input_set: None,
                    built_on: None,
                    homes: None,
                }),
                changed: Condvar::new(),
                collecting: Collecting::default(),
                moments: Moments::default(),
                listeners: Mutex::new(Vec::new()),
                hub: Hub::start(id.0),
                sensor_log: Mutex::new(None),
                next_sensor: std::sync::atomic::AtomicU32::new(0),
                sensors: Mutex::new(Vec::new()),
                next_sensor_key: std::sync::atomic::AtomicU64::new(1),
            }),
        }
    }

    /// The session's id.
    pub fn id(&self) -> SessionId {
        self.shared.id
    }

    /// The session's name.
    pub fn name(&self) -> &str {
        &self.shared.name
    }

    /// Notices from now on. Dropping the receiver unsubscribes.
    pub fn notices(&self) -> Receiver<SessionNotice> {
        let (tx, rx) = channel();
        lock(&self.shared.listeners).push(tx);
        rx
    }

    pub(crate) fn notify(&self, notice: SessionNotice) {
        lock(&self.shared.listeners).retain(|tx| tx.send(notice.clone()).is_ok());
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        lock(&self.shared.inner)
    }

    /// The current state.
    pub fn state(&self) -> State {
        state_of(&self.inner())
    }

    /// Why the session failed, if it did.
    pub fn failure(&self) -> Option<String> {
        match &self.inner().phase {
            Stage::Failed(message) => Some(message.clone()),
            _ => None,
        }
    }

    /// The network description's source text.
    pub fn description_text(&self) -> String {
        self.inner().text.clone()
    }

    /// The settings of the last build (the defaults before any).
    pub(crate) fn build_settings(&self) -> BuildSettings {
        self.inner().settings
    }

    /// Every event the built network emits from now on, losing none (for [`crate::test_run`]); `None` unless ready.
    /// Weight changes come only while a recording uses them, or a viewer: then not each, but what has changed since the
    /// viewer's last frame.
    pub(crate) fn subscribe_events(&self) -> Option<tempo_runtime::EventStream<Event>> {
        match &self.inner().phase {
            Stage::Ready(built) => Some(built.rt.subscribe_lossless()),
            _ => None,
        }
    }

    /// The parsed description.
    pub fn description(&self) -> NetworkDescription {
        self.inner().description.clone()
    }

    /// The built network (empty until built).
    pub fn network(&self) -> Arc<NetworkInfo> {
        Arc::clone(&self.inner().network)
    }

    /// The current simulation time: while running, how far the shards have got (to within one synchronization
    /// window); while paused, the exact pause point.
    pub fn sim_time(&self) -> SimTime {
        match &self.inner().phase {
            Stage::Ready(built) => built.rt.now(),
            // Paused: exactly where the clock stopped (the shards run up to it). Running: how far the shards have
            // got, published once per synchronization window.
            Stage::Running { clock, .. } if clock.is_paused() => clock.horizon().unwrap_or_else(|| clock.sim_time()),
            Stage::Running { clock, .. } => clock.sim_time(),
            Stage::Loaded | Stage::Failed(_) => SimTime::ZERO,
        }
    }

    /// Until when everything that happened is known: a run that can't keep up with its clock may have a while to go to
    /// where that was paused.
    pub(crate) fn known_until(&self) -> SimTime {
        match &self.inner().phase {
            Stage::Ready(built) => built.rt.now(),
            Stage::Running { clock, .. } => clock.sim_time(),
            Stage::Loaded | Stage::Failed(_) => SimTime::ZERO,
        }
    }

    /// Replaces the description. Allowed unless running; discards the built network.
    pub fn update_description(&self, text: String) -> Result<(), SessionError> {
        let mut inner = self.inner();
        expect_not_running(&inner)?;
        inner.description = spikes_dna::parse(&text).map_err(SessionError::Parse)?;
        inner.text = text;
        inner.phase = Stage::Loaded;
        inner.network = Arc::default();
        inner.counts = None;
        inner.recent = None;
        inner.wiring = None;
        inner.release_site = None;
        drop(inner);
        self.notify(SessionNotice::StateChanged(State::Loaded));
        Ok(())
    }

    /// Builds (or rebuilds) the network. Allowed unless running. If it can't be built with these settings, or on these
    /// nodes as they are divided, the network built before stays; if building it fails later, there is none.
    pub fn build(&self, settings: BuildSettings) -> Result<Arc<NetworkInfo>, SessionError> {
        let before = self.state();
        let built = self.try_build(settings);
        if built.is_err() && self.state() != before {
            self.notify(SessionNotice::StateChanged(self.state()));
        }
        built
    }

    fn try_build(&self, settings: BuildSettings) -> Result<Arc<NetworkInfo>, SessionError> {
        if settings.shards == 0 {
            return Err(SessionError::Invalid("at least one shard is needed".into()));
        }
        if settings.shards > MAX_SHARDS || self.inner().split.shards.iter().any(|&s| s > MAX_SHARDS) {
            return Err(SessionError::Invalid(format!(
                "at most {MAX_SHARDS} shards are possible"
            )));
        }
        let mut inner = self.inner();
        expect_not_running(&inner)?;
        if let Some(data) = inner.replay.clone() {
            return Ok(self.build_replay(&mut inner, &data, settings, data.began));
        }
        if settings.freeze_plasticity && !inner.nodes.is_empty() {
            return Err(SessionError::Invalid(
                "plasticity can be frozen only for a run in one process".into(),
            ));
        }
        let plan = if inner.nodes.is_empty() {
            None
        } else {
            Some(ClusterPlan::new(
                &inner.nodes,
                &inner.split,
                &inner.description,
                settings.shards,
            )?)
        };
        // A network built on nodes is gone from here on: a node agent serves one cluster at a time.
        if let Some(old) = inner.cluster.take() {
            old.close();
            inner.phase = Stage::Loaded;
        }
        let cluster = match plan {
            Some(plan) => Some(Coordinator::start(
                plan,
                inner.node_delay,
                &inner.text,
                &inner.description,
                &settings,
            )?),
            None => None,
        };
        let (rt, net, network) = match self.build_network(&mut inner, settings, cluster.as_ref().map(|(_, s)| s)) {
            Ok(built) => built,
            Err(e) => {
                if let Some((coordinator, _)) = cluster {
                    coordinator.close();
                }
                inner.phase = Stage::Loaded;
                return Err(e);
            }
        };
        let cluster = match cluster {
            Some((coordinator, setup)) => {
                // Events from the other nodes may arrive as soon as the mesh is up.
                coordinator.listen(&rt, &self.shared.hub);
                if let Err(e) = (setup.connect)(&setup.link) {
                    coordinator.close();
                    inner.phase = Stage::Loaded;
                    return Err(e);
                }
                Some((coordinator, ()))
            }
            None => None,
        };
        let (mut rt, mut net) = (rt, net);
        let mut network = network;
        if let Some((coordinator, _)) = &cluster {
            // Each node made the connections onto its own neurons: the senders' nodes learn where their routes
            // reach, and the counts add up.
            match coordinator.exchange_reach(&mut rt) {
                Ok(others) => {
                    let mut per_node = vec![net.synapse_count];
                    per_node.extend(&others);
                    net.synapse_count += others.iter().sum::<u64>();
                    inner.built_on = Some(BuiltOn {
                        nodes: inner.nodes.clone(),
                        split: inner.split.clone(),
                        node_delay: inner.node_delay,
                        synapses: per_node,
                    });
                }
                Err(e) => {
                    coordinator.close();
                    inner.phase = Stage::Loaded;
                    return Err(e);
                }
            }
            // The other nodes' neurons have their synapses there (listed only for networks of listable size).
            let rows = if net.synapse_count <= crate::network::SYNAPSE_LIST_LIMIT {
                coordinator
                    .synapses()
                    .map(|remote| [spikes_record::synapse_rows(&rt, &net), remote].concat())
            } else {
                Ok(Vec::new())
            };
            match rows {
                Ok(rows) => {
                    network = Arc::new(NetworkInfo::new(&net, &inner.description, &rows));
                    inner.network = Arc::clone(&network);
                }
                Err(e) => {
                    coordinator.close();
                    inner.phase = Stage::Loaded;
                    return Err(e);
                }
            }
            let owners = (0..network.neurons.len() as u32)
                .map(|i| network.id(i).and_then(|id| rt.node_of(id)).unwrap_or(0))
                .collect();
            coordinator.set_owners(owners);
        }
        inner.cluster = cluster.map(|(c, _)| c);
        inner.built_on.get_or_insert_default();
        let weights = WeightWatch::new(&rt, Arc::clone(&network), &net.params);
        let reports = Reports::new(weights, inner.cluster.as_ref());
        self.shared.hub.connect(&rt, Arc::clone(&network), Some(reports));
        inner.phase = Stage::Ready(Box::new(Built { rt, net: Some(net) }));
        drop(inner);
        let _ = self.observe(&self.shared.hub.membrane_neurons(), true);
        self.notify(SessionNotice::StateChanged(State::Ready));
        Ok(network)
    }

    /// Puts the network back as it was built: time 0, its initial weights and state. It's built again with the
    /// last build's settings (and nodes), so its random draws are the same, and the inputs added before it first ran
    /// (such as background input) are added again; connections made or pruned since, and later inputs, are gone. A
    /// replay goes back to its start. Allowed unless running.
    pub fn reset(&self) -> Result<Arc<NetworkInfo>, SessionError> {
        let (settings, set, inputs) = {
            let mut inner = self.inner();
            expect_not_running(&inner)?;
            if matches!(inner.phase, Stage::Loaded) && inner.network.neurons.is_empty() {
                return Err(SessionError::Invalid("build the network first".into()));
            }
            let set = inner.input_set.clone();
            // Other inputs added before the run, besides the input set's.
            let in_set = |input: &InputSpec| set.iter().flat_map(|(s, _)| s).any(|s| &s.input == input);
            let at_start: Vec<InputSpec> = inner
                .inputs
                .iter()
                .filter(|(input, at)| *at == SimTime::ZERO && !in_set(input))
                .map(|(input, _)| input.clone())
                .collect();
            if let Some(on) = inner.built_on.clone() {
                (inner.nodes, inner.split, inner.node_delay) = (on.nodes, on.split, on.node_delay);
            }
            (inner.settings, set, at_start)
        };
        let network = self.build(settings)?;
        if let Some((sources, trials)) = set {
            self.set_inputs(sources, trials)?;
        }
        for input in inputs {
            self.add_input_at(input, Some(SimTime::ZERO))?;
        }
        Ok(network)
    }

    /// Gives the run its inputs (an input file's sources, app plan 05), and its trials (none without a trial
    /// schedule): once per build, before it runs (a reset applies them again; to change them, build again). Each
    /// source starts at its `start`; signals' noise is keyed by the build's seed and the source's name, so a run
    /// repeats exactly. Everything is checked before anything starts. Trials are recorded with each recorded run
    /// (`trials.arrow`) and listed by [`Self::trials`].
    ///
    /// # Errors
    /// Unless built and at time 0 without inputs given yet; for a replay; for an invalid source (with its name) or
    /// trials out of order.
    pub fn set_inputs(&self, sources: Vec<InputSource>, trials: Vec<Trial>) -> Result<(), SessionError> {
        for (i, t) in trials.iter().enumerate() {
            if t.end < t.start {
                return Err(SessionError::Invalid(format!(
                    "trial {} ends before it starts",
                    t.number
                )));
            }
            if i > 0 && t.start < trials[i - 1].start {
                return Err(SessionError::Invalid("trials must be in order of their start".into()));
            }
        }
        self.not_replay("take input")?;
        let (seed, network) = {
            let inner = self.inner();
            let state = state_of(&inner);
            let Stage::Ready(built) = &inner.phase else {
                return Err(SessionError::State {
                    state,
                    action: "give inputs to",
                });
            };
            if built.rt.now() != SimTime::ZERO || inner.input_set.is_some() {
                return Err(SessionError::Invalid(
                    "the run already has its inputs: reset or build again to change them".into(),
                ));
            }
            (inner.settings.seed, Arc::clone(&inner.network))
        };
        let mut names = std::collections::HashSet::new();
        let mut sources = sources;
        for source in &mut sources {
            if !names.insert(source.name.clone()) {
                return Err(SessionError::Invalid(format!(
                    "two sources are named '{}'",
                    source.name
                )));
            }
            if let InputSpec::Signal { key, .. } = &mut source.input {
                *key = spikes_signal::noise::key(seed, &source.name);
            }
            source
                .input
                .validate(&network)
                .map_err(|e| SessionError::Invalid(format!("input '{}': {e}", source.name)))?;
        }
        for source in &sources {
            self.add_input_at(source.input.clone(), Some(SimTime::ZERO.saturating_add(source.start)))?;
        }
        self.inner().input_set = Some((sources, trials));
        Ok(())
    }

    /// The run's trials: as given with its inputs, or, for a replay, as recorded (none without a trial schedule).
    pub fn trials(&self) -> Vec<Trial> {
        let inner = self.inner();
        if let Some(replay) = &inner.replay {
            return replay.trials.clone();
        }
        inner.input_set.as_ref().map(|(_, t)| t.clone()).unwrap_or_default()
    }

    /// Fires a pulse source of the input set now (a manual trigger: what Stimulate did), whatever its times.
    ///
    /// # Errors
    /// If there's no such pulse source; unless built.
    pub fn fire(&self, source: &str) -> Result<(), SessionError> {
        let (targets, mv) = {
            let inner = self.inner();
            let found = inner.input_set.iter().flat_map(|(s, _)| s).find(|s| s.name == source);
            match found.map(|s| &s.input) {
                Some(InputSpec::Pulses { targets, mv, .. }) => (targets.clone(), *mv),
                Some(_) => return Err(SessionError::Invalid(format!("input '{source}' isn't a pulse"))),
                None => return Err(SessionError::NotFound(format!("input '{source}'"))),
            }
        };
        self.stimulate(&targets, mv)
    }

    /// Builds the runtime and network (as one node of a cluster with `node`).
    fn build_network(
        &self,
        inner: &mut MutexGuard<'_, Inner>,
        settings: BuildSettings,
        node: Option<&NodeSetup>,
    ) -> Result<(Runtime, Network, Arc<NetworkInfo>), SessionError> {
        let mut rt = Runtime::new(RuntimeConfig {
            seed: settings.seed,
            shards: settings.shards,
            // Windows are as long as the shortest delay between shards: of connections (known when built), and of
            // direct messages (inputs, modulator releases), declared here.
            min_remote_delay: Some(spikes_network::direct_delay(&inner.description)),
            min_node_delay: Some(spikes_network::direct_delay_between_nodes(&inner.description)),
            node_delay: node.map_or(SimDuration::ZERO, |n| n.node_delay),
            cluster: node.map(|n| n.placement.clone()),
            by_actor: true,
            ..RuntimeConfig::default()
        });
        let options = BuildOptions {
            seed: settings.seed,
            min_delay: settings.min_delay,
            jitter: settings.jitter,
            record_weights: settings.record_weights,
            freeze_plasticity: settings.freeze_plasticity,
            nodes: node.map(|n| n.node_names.clone()).unwrap_or_default(),
            threads: 0,
        };
        let net = spikes_network::build(&mut rt, &inner.description, &options);
        // Sensors belong to a built network: numbering them afresh makes a rebuilt network with the same inputs
        // reproduce (a sensor's random numbers depend on the seed and its id).
        self.shared.next_sensor.store(0, std::sync::atomic::Ordering::Relaxed);
        let rows = if net.synapse_count <= crate::network::SYNAPSE_LIST_LIMIT {
            spikes_record::synapse_rows(&rt, &net)
        } else {
            Vec::new()
        };
        let network = Arc::new(NetworkInfo::new(&net, &inner.description, &rows));
        let (counts, recent) = SpikeCounts::of_run(&mut rt, &network);
        (inner.counts, inner.recent) = (Some(counts), Some(recent));
        inner.wiring = Some(Arc::new(net.clone()));
        inner.release_site =
            (!network.modulators.is_empty()).then(|| net.add_release_site(&mut rt, network.centroid()));
        if let Some(node) = node {
            rt.set_link(Arc::new(node.link.clone()));
        }
        inner.network = Arc::clone(&network);
        inner.settings = settings;
        inner.inputs.clear();
        inner.input_set = None;
        inner.built_on = None;
        inner.homes = None;
        Ok((rt, net, network))
    }

    /// Which node each neuron runs on (0: this process; on a cluster, a node agent's number in the order given to
    /// [`Self::set_nodes`], from 1), once built.
    pub fn neuron_nodes(&self) -> Option<Vec<u32>> {
        let inner = self.inner();
        let Stage::Ready(built) = &inner.phase else { return None };
        let network = &inner.network;
        Some(
            (0..network.neurons.len() as u32)
                .map(|i| network.id(i).and_then(|id| built.rt.node_of(id)).unwrap_or(0))
                .collect(),
        )
    }

    /// Where the built network runs: its nodes and their shards, each neuron's node and shard, and how its
    /// populations and sets are spread over the nodes (with their pins), once built.
    pub fn deployment(&self) -> Option<crate::deployment::Deployment> {
        let mut inner = self.inner();
        let homes = homes(&mut inner)?;
        let network = &inner.network;
        let on = inner.built_on.clone().unwrap_or_default();
        let synapses = if on.synapses.is_empty() {
            vec![network.synapse_count]
        } else {
            on.synapses
        };
        Some(crate::deployment::Deployment::new(
            &inner.description,
            &on.nodes,
            inner.settings.shards,
            &on.split.shards,
            &homes,
            &synapses,
            inner.replay.is_some(),
        ))
    }

    /// Builds node agents on these addresses from the next build on, as one cluster that this session coordinates;
    /// empty for this process alone. Each is `host:port`, or `name=host:port` to be the node a description's
    /// `node=name` pins neurons to (see [`crate::cluster`]). They get equal shares of the network, unless
    /// [`Self::set_split`] says otherwise afterwards.
    pub fn set_nodes(&self, nodes: Vec<String>) -> Result<(), SessionError> {
        let mut inner = self.inner();
        expect_not_running(&inner)?;
        if !nodes.is_empty() && inner.replay.is_some() {
            return Err(SessionError::Invalid("a replay runs in this process".into()));
        }
        inner.nodes = nodes;
        inner.split = NodeSplit::default();
        Ok(())
    }

    /// From the next build on, how the network is divided between the nodes last given to [`Self::set_nodes`], and how
    /// many shards each runs: for machines that aren't equally fast. Results don't depend on it, unless there's a node
    /// delay (see [`Self::set_node_delay`]) or the network pins neurons to nodes: then neurons' random numbers do, and a
    /// saved run can continue only with the division it was saved with. The build fails if it doesn't fit the nodes, or
    /// gives one fewer partitions of the network (of 64) than shards.
    pub fn set_split(&self, split: NodeSplit) -> Result<(), SessionError> {
        let mut inner = self.inner();
        expect_not_running(&inner)?;
        inner.split = split;
        Ok(())
    }

    /// From the next build on, makes everything between two nodes of the cluster (see [`Self::set_nodes`]) take at
    /// least this long: connections between their neurons (also ones made during a run) and modulator releases. The
    /// nodes check in with each other once per shortest delay between them, so a longer one means fewer check-ins over
    /// the network (up to 10 ms: they check in at least that often). Zero, the default, changes no delay, and gives
    /// exactly the results of this process alone; otherwise results depend on which neurons share a node.
    pub fn set_node_delay(&self, delay: SimDuration) -> Result<(), SessionError> {
        let mut inner = self.inner();
        expect_not_running(&inner)?;
        inner.node_delay = delay;
        Ok(())
    }

    /// For a session built on nodes: whether paced runs keep every node in lockstep (exact; the default) or let each
    /// follow its copy of the clock (best effort: faster across a network, but spikes may arrive late, and are
    /// counted). Runs as fast as possible are always in lockstep. Applies from the next start.
    pub fn set_lockstep(&self, lockstep: bool) {
        self.inner().lockstep = lockstep;
    }

    /// Whether a paced run that can't keep up slows down to the speed it can manage (off at first), and goes back to
    /// the set speed as soon as it can, instead of falling behind its clock and catching up later. What the network
    /// does is the same either way (but for how many spikes are late in a best-effort cluster run, see
    /// [`Self::set_lockstep`]: there the slowest node sets the speed for all). Applies at once, also during a run.
    pub fn set_auto_slowdown(&self, on: bool) {
        let mut inner = self.inner();
        inner.auto_slowdown = on;
        if let Stage::Running { clock, .. } = &inner.phase {
            clock.set_auto_slowdown(on);
            if let Some(cluster) = &inner.cluster {
                cluster.clock_changed(clock);
            }
        }
    }

    /// The node agents this session builds on.
    pub fn nodes(&self) -> Vec<String> {
        self.inner().nodes.clone()
    }

    /// How the cluster is doing, if this session coordinates one.
    pub fn cluster_status(&self) -> Option<crate::cluster::ClusterStatus> {
        let cluster = self.coordinator()?;
        Some(crate::cluster::ClusterStatus {
            nodes: cluster.addresses(),
            link: cluster.traffic(),
            links: cluster.links(),
            activity: cluster.activity(),
            behind: cluster.behind(self.clock().ok().and_then(|clock| clock.headway())),
            lockstep: cluster.lockstep(),
            flat_out: cluster.flat_out(),
            node_delay: cluster.node_delay(),
            partitions: cluster.partitions(),
            pinned: cluster.pinned(),
        })
    }

    /// Builds as node `setup.placement.node` of another session's cluster (for the node agent).
    pub(crate) fn build_member(&self, settings: BuildSettings, setup: NodeSetup) -> Result<(), SessionError> {
        let mut inner = self.inner();
        let (rt, net, network) = self.build_network(&mut inner, settings, Some(&setup))?;
        let weights = WeightWatch::new(&rt, Arc::clone(&network), &net.params);
        let wishes = Arc::new(Wishes::new(weights));
        let here = (0..network.neurons.len() as u32)
            .map(|i| network.id(i).and_then(|id| rt.node_of(id)) == Some(setup.placement.node))
            .collect();
        let clock = Follower::new(rt.clock());
        crate::cluster::follow_coordinator(&setup.link, Arc::clone(&clock), Arc::clone(&wishes));
        let forwarder = Forwarder::start(
            rt.subscribe_lossless(),
            rt.system_events(),
            setup.link.clone(),
            Arc::clone(&wishes),
            NodeViews::new(network, here, wishes),
            rt.activity(),
            clock,
        );
        (setup.connect)(&setup.link)?;
        inner.member = Some(forwarder);
        inner.phase = Stage::Ready(Box::new(Built { rt, net: Some(net) }));
        Ok(())
    }

    /// As a node of a cluster: runs until `end`, in step with the coordinator, and records its neurons' events in the
    /// directory `record`, if any.
    pub(crate) fn run_member(
        &self,
        end: SimTime,
        lockstep: bool,
        order: &ClockOrder,
        wanted: Wanted,
        record: Option<&Path>,
    ) -> Result<(), SessionError> {
        let mut inner = self.inner();
        let built = match std::mem::replace(&mut inner.phase, Stage::Loaded) {
            Stage::Ready(built) => built,
            other => {
                let state = state_of_phase(&other);
                inner.phase = other;
                return Err(SessionError::State { state, action: "start" });
            }
        };
        let Built { rt, net } = *built;
        let recorder = match record.map(|dir| Recorder::start_part(dir, &rt, RecordOptions::default())) {
            Some(Err(e)) => {
                inner.phase = Stage::Ready(Box::new(Built { rt, net }));
                return Err(SessionError::Record(e.to_string()));
            }
            recorder => recorder.transpose().expect("no error"),
        };
        let clock = rt.clock();
        let stop_token = clock.stop_token();
        if let Some(forwarder) = &inner.member {
            forwarder.link().set_lockstep(lockstep);
            forwarder.wishes().set(wanted);
            // Best effort: the coordinator's clock (its changes arrive over the mesh). Lockstep: none, that clock paces
            // the cluster, and this node just follows its windows.
            forwarder.clock().follow(order);
        }
        inner.phase = Stage::Running {
            control: rt.control(),
            clock,
        };
        drop(inner);
        let session = self.clone();
        std::thread::Builder::new()
            .name(format!("node-run-{}", self.shared.id.0))
            .spawn(move || session.run_thread(rt, net, (recorder, None), end, stop_token))
            .map_err(|e| SessionError::Invalid(format!("couldn't start the run thread: {e}")))?;
        Ok(())
    }

    /// As a node of a cluster: fails if the last run's part of a recording did.
    pub(crate) fn recorded_part(&self) -> Result<(), SessionError> {
        match &self.inner().part_failed {
            Some(e) => Err(SessionError::Record(e.clone())),
            None => Ok(()),
        }
    }

    /// Leaves the cluster: a node drops its network; a coordinator releases its nodes.
    pub fn leave_cluster(&self) {
        let (member, cluster) = {
            let mut inner = self.inner();
            (inner.member.take(), inner.cluster.take())
        };
        if let Some(cluster) = cluster {
            cluster.close();
        }
        if let Some(forwarder) = member {
            // Closing the link releases a run waiting for the coordinator; then stop it.
            forwarder.link().close();
            forwarder.stop();
            let _ = self.stop();
            self.inner().phase = Stage::Loaded;
        }
    }

    fn coordinator(&self) -> Option<Arc<Coordinator>> {
        self.inner().cluster.clone()
    }

    /// Starts (or continues) a run on a thread of its own.
    pub fn start(&self, run: RunSettings) -> Result<(), SessionError> {
        let speed = run.speed.check()?;
        let mut inner = self.inner();
        homes(&mut inner);
        let built = match std::mem::replace(&mut inner.phase, Stage::Loaded) {
            Stage::Ready(built) => built,
            other => {
                let state = state_of_phase(&other);
                inner.phase = other;
                return Err(SessionError::State { state, action: "start" });
            }
        };
        let Built { rt, net } = *built;
        let recorder = match (&run.record, &net) {
            (Some(_), None) => {
                inner.phase = Stage::Ready(Box::new(Built { rt, net }));
                return Err(SessionError::Invalid("a replay can't be recorded again".into()));
            }
            (Some(dir), Some(network)) => {
                let info = RunInfo {
                    seed: inner.settings.seed,
                    description: &inner.text,
                };
                let synapses: Result<Vec<spikes_record::SynapseRow>, _> = match &inner.cluster {
                    // Every node's synapses, as learning has left them.
                    Some(cluster) => cluster
                        .synapses()
                        .map(|remote| [spikes_record::synapse_rows(&rt, network), remote].concat()),
                    None => Ok(spikes_record::synapse_rows(&rt, network)),
                };
                let started = synapses
                    .map_err(|e| spikes_record::RecordError::Io(std::io::Error::other(e.to_string())))
                    .and_then(|synapses| {
                        Recorder::start_with(
                            dir,
                            &rt,
                            network,
                            &inner.description,
                            info,
                            RecordOptions::default(),
                            &synapses,
                        )
                    })
                    .and_then(|recorder| {
                        record_trials(&inner, dir)?;
                        Ok((recorder, SensorLog::create(dir, RecordOptions::default().batch_rows)?))
                    });
                match started {
                    Ok((recorder, sensor_log)) => {
                        *lock(&self.shared.sensor_log) = Some(sensor_log);
                        Some(recorder)
                    }
                    Err(e) => {
                        inner.phase = Stage::Ready(Box::new(Built { rt, net }));
                        return Err(SessionError::Record(e.to_string()));
                    }
                }
            }
            (None, _) => None,
        };
        self.shared.hub.set_recording(recorder.is_some());
        let clock = rt.clock();
        // Taken before the run thread exists, so a stop() right after start() returns can't be missed.
        let stop_token = clock.stop_token();
        speed.apply(&clock);
        clock.set_auto_slowdown(inner.auto_slowdown);
        inner.speed = speed;
        let end = run.duration.map_or(SimTime::MAX, |d| rt.now().saturating_add(d));
        // Best effort: every node paces from the same instant, a little in the future.
        let lockstep = inner.lockstep || matches!(speed, Speed::AsFastAsPossible);
        let paced = match speed {
            Speed::Factor(f) if !lockstep && inner.cluster.is_some() => {
                let schedule = tempo_runtime::ClockSchedule::Running {
                    anchor_wall: std::time::SystemTime::now() + Duration::from_millis(100),
                    anchor_sim: rt.now(),
                    time_factor: 1.0 / f,
                };
                clock.follow(schedule);
                Some(&clock)
            }
            _ => {
                clock.unfollow();
                None
            }
        };
        if let Some(cluster) = &inner.cluster {
            cluster.set_flat_out(matches!(speed, Speed::AsFastAsPossible));
        }
        if let Some(cluster) = &inner.cluster
            && let Err(e) = cluster.run(end, lockstep, paced, run.record.as_deref())
        {
            cluster.close();
            inner.cluster = None;
            inner.phase = Stage::Failed(e.to_string());
            drop(inner);
            self.notify(SessionNotice::StateChanged(State::Failed));
            return Err(e);
        }
        inner.phase = Stage::Running {
            control: rt.control(),
            clock,
        };
        drop(inner);

        self.shared.hub.run_started();
        let session = self.clone();
        // (Not a replay.)
        let watcher = net.is_some().then(|| self.watch_run(rt.now()).ok()).flatten();
        std::thread::Builder::new()
            .name(format!("session-{}", self.shared.id.0))
            .spawn(move || session.run_thread(rt, net, (recorder, watcher), end, stop_token))
            .map_err(|e| {
                self.run_is_over(true); // (for the watcher)
                SessionError::Invalid(format!("couldn't start the run thread: {e}"))
            })?;
        self.notify(SessionNotice::StateChanged(State::Running));
        Ok(())
    }

    /// Collects the other nodes' parts of a recording. If it takes a while, says how far it is.
    fn collect(
        &self,
        cluster: &Coordinator,
        recording: &mut spikes_record::Stopped,
        failed: bool,
    ) -> Result<(), String> {
        let collecting = &self.shared.collecting;
        collecting.leave.store(false, Ordering::Release);
        collecting.now.store(true, Ordering::Release);
        drop(self.inner()); // whoever is about to wait for the change waits by now
        self.shared.changed.notify_all();
        let said = Cell::new(Instant::now());
        let result = cluster.collect(recording, failed, &collecting.leave, &|done, total| {
            if said.get().elapsed() >= Duration::from_millis(300) {
                said.set(Instant::now());
                self.notify(SessionNotice::Collecting { done, total });
            }
        });
        collecting.now.store(false, Ordering::Release);
        result
    }

    fn run_thread(
        self,
        mut rt: Runtime,
        net: Option<Network>,
        (recorder, watcher): (Option<Recorder>, Option<Watcher>),
        end: SimTime,
        stop_token: tempo_runtime::StopToken,
    ) {
        let mut outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            rt.run_until_unless_stopped(end, stop_token)
        }));
        // The simulation has stopped (its clock hasn't): frames from now on keep the lag the run had.
        self.shared.hub.run_ended();
        // A cluster's run ends everywhere at once. The coordinator waits until every node has sent the events it
        // emitted (they precede its end report), so views and recordings are complete; a node sends them.
        let (member, cluster) = {
            let inner = self.inner();
            (inner.member.clone(), inner.cluster.clone())
        };
        if outcome.is_ok() {
            self.shared.hub.tell_weights(&mut rt);
            if let Some(forwarder) = member {
                forwarder.wishes().weights().run_ended(&mut rt);
                forwarder.run_ended(rt.now());
            }
            if let Some(cluster) = &cluster
                && let Err(e) = cluster.wait_for_run_end(rt.now())
            {
                outcome = Err(Box::new(e.to_string()));
            }
        }
        if let Some(cluster) = &cluster {
            cluster.run_ended();
        }
        if let Some(watcher) = watcher {
            self.run_is_over(outcome.is_err());
            // (A moment that is saved lists the synapses, for which it asks the network.)
            while !watcher.is_done() {
                if outcome.is_ok() {
                    rt.apply_control();
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let mut incomplete = None;
        let recording = recorder.map(|recorder| {
            let mut recording = recorder.stop()?;
            if let Some(cluster) = &cluster {
                incomplete = self.collect(cluster, &mut recording, outcome.is_err()).err();
            }
            recording.finish()
        });
        self.shared.hub.set_recording(false);
        let sensor_log = lock(&self.shared.sensor_log).take().map(SensorLog::finish);
        let mut inner = self.inner();
        if inner.member.is_some() {
            inner.part_failed = recording
                .as_ref()
                .and_then(|r| r.as_ref().err())
                .map(ToString::to_string);
        }
        let mut notices: Vec<SessionNotice> = incomplete.map(SessionNotice::RecordingFailed).into_iter().collect();
        notices.extend(match outcome {
            Ok(_) => {
                // Commands that arrived as the run ended are answered now, not at the next run.
                rt.apply_control();
                let at = rt.now();
                self.shared.hub.advance(at);
                inner.phase = Stage::Ready(Box::new(Built { rt, net }));
                let mut notices = Vec::new();
                if let Some(Err(e)) = sensor_log {
                    notices.push(SessionNotice::RecordingFailed(format!("sensor data: {e}")));
                }
                let recording = match recording {
                    Some(Ok(summary)) => Some(summary),
                    Some(Err(e)) => {
                        notices.push(SessionNotice::RecordingFailed(e.to_string()));
                        None
                    }
                    None => None,
                };
                notices.push(SessionNotice::RunEnded { at, recording });
                notices.push(SessionNotice::StateChanged(State::Ready));
                notices
            }
            Err(panic) => {
                let message = panic
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "the run panicked".into());
                inner.phase = Stage::Failed(message.clone());
                vec![
                    SessionNotice::Failed(message),
                    SessionNotice::StateChanged(State::Failed),
                ]
            }
        });
        // Notices go out before anyone can see the session as no longer running, so a caller woken by
        // `wait_for_run` (or reading the state) always finds the run's notices already sent.
        for notice in notices {
            self.notify(notice);
        }
        drop(inner);
        self.shared.changed.notify_all();
    }

    fn clock(&self) -> Result<ClockHandle, SessionError> {
        let inner = self.inner();
        match &inner.phase {
            Stage::Running { clock, .. } => Ok(clock.clone()),
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "control the clock of",
            }),
        }
    }

    /// The runtime's counters, its lookahead (the synchronization window length) and the wall time its shards have
    /// spent waiting for each other (summed), when ready (not running).
    pub fn runtime_stats(&self) -> Option<(tempo_runtime::Stats, SimDuration, Duration)> {
        match &self.inner().phase {
            Stage::Ready(built) => Some((built.rt.stats(), built.rt.lookahead(), built.rt.sync_wait())),
            _ => None,
        }
    }

    /// Pauses a run.
    pub fn pause(&self) -> Result<(), SessionError> {
        let clock = self.clock()?;
        clock.pause();
        if let Some(cluster) = self.coordinator() {
            cluster.set_flat_out(false);
            cluster.clock_changed(&clock);
        }
        self.notify(SessionNotice::StateChanged(State::Paused));
        Ok(())
    }

    /// Resumes a paused run at the current speed.
    pub fn resume(&self) -> Result<(), SessionError> {
        let clock = self.clock()?;
        match self.inner().speed {
            Speed::AsFastAsPossible => clock.set_as_fast_as_possible(),
            Speed::Factor(_) => clock.resume(),
        }
        if let Some(cluster) = self.coordinator() {
            cluster.clock_changed(&clock);
        }
        self.notify(SessionNotice::StateChanged(State::Running));
        Ok(())
    }

    /// Advances by `by`: while paused, lets the run go on for that long and pause again; when ready, runs that
    /// long as fast as possible before returning.
    pub fn step(&self, by: SimDuration) -> Result<(), SessionError> {
        let mut inner = self.inner();
        let cluster = inner.cluster.clone();
        match &mut inner.phase {
            Stage::Running { clock, .. } if clock.is_paused() => {
                clock.step(by);
                if let Some(cluster) = &cluster {
                    cluster.clock_changed(clock);
                }
                Ok(())
            }
            Stage::Ready(built) => {
                // As fast as possible, whatever state the last run left the clock in (a paused clock would never
                // get there). The next start sets the speed again.
                built.rt.clock().set_as_fast_as_possible();
                let end = built.rt.now().saturating_add(by);
                let cluster = inner.cluster.clone();
                let Stage::Ready(built) = &mut inner.phase else {
                    unreachable!()
                };
                if let Some(cluster) = &cluster {
                    cluster.set_flat_out(true);
                    cluster.run(end, true, None, None)?;
                }
                built.rt.run_until(end);
                self.shared.hub.tell_weights(&mut built.rt);
                if let Some(cluster) = &cluster {
                    cluster.wait_for_run_end(built.rt.now())?;
                }
                self.shared.hub.advance(built.rt.now());
                Ok(())
            }
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "step",
            }),
        }
    }

    /// Changes the speed; applies to the next run when not running. A paused run stays paused.
    pub fn set_speed(&self, speed: Speed) -> Result<(), SessionError> {
        let speed = speed.check()?;
        let mut inner = self.inner();
        inner.speed = speed;
        if let Stage::Running { clock, .. } = &inner.phase {
            match speed {
                Speed::Factor(f) => clock.set_time_factor(1.0 / f),
                Speed::AsFastAsPossible if !clock.is_paused() => clock.set_as_fast_as_possible(),
                Speed::AsFastAsPossible => {} // applied on resume
            }
            if let Some(cluster) = &inner.cluster {
                if speed != Speed::AsFastAsPossible {
                    cluster.set_flat_out(false);
                }
                cluster.clock_changed(clock);
            }
        }
        Ok(())
    }

    /// The current speed setting.
    pub fn speed(&self) -> Speed {
        self.inner().speed
    }

    /// Stops a run and waits for it to end (recording included). Does nothing unless running.
    pub fn stop(&self) -> Result<(), SessionError> {
        self.stop_until(|| false);
        Ok(())
    }

    /// Stops a run and waits for it to end, but not for its recording to be collected from the cluster's other nodes
    /// (see [`SessionNotice::Collecting`]). If the run has ended and that is going on, what hasn't come yet stays on the
    /// nodes. Does nothing unless running.
    pub fn stop_or_leave(&self) -> Result<(), SessionError> {
        let collecting = &self.shared.collecting;
        if collecting.now.load(Ordering::Acquire) {
            collecting.leave.store(true, Ordering::Release);
            self.stop_until(|| false);
        } else {
            self.stop_until(|| collecting.now.load(Ordering::Acquire));
        }
        Ok(())
    }

    fn stop_until(&self, enough: impl Fn() -> bool) {
        let mut inner = self.inner();
        if let Stage::Running { clock, .. } = &inner.phase {
            clock.stop();
            if let Some(cluster) = &inner.cluster {
                cluster.stop_nodes();
            }
        }
        while matches!(inner.phase, Stage::Running { .. }) && !enough() {
            inner = self.shared.changed.wait(inner).unwrap_or_else(|p| p.into_inner());
        }
    }

    /// Waits until the current run ends (by itself), or `timeout` passes. Returns whether it ended.
    pub fn wait_for_run(&self, timeout: Duration) -> bool {
        let inner = self.inner();
        let (inner, _) = self
            .shared
            .changed
            .wait_timeout_while(inner, timeout, |inner| matches!(inner.phase, Stage::Running { .. }))
            .unwrap_or_else(|p| p.into_inner());
        !matches!(inner.phase, Stage::Running { .. })
    }

    /// Starts a live view. Frames keep coming across runs and rebuilds until the viewer is dropped.
    pub fn attach(&self, settings: ViewSettings) -> Viewer {
        let membrane = settings.membrane.clone();
        let viewer = self.shared.hub.attach(settings, self.network().neurons.len());
        let _ = self.observe(&membrane, true); // fails harmlessly before the network is built
        viewer
    }

    /// What live frames have cost so far.
    pub fn frame_stats(&self) -> crate::FrameStats {
        self.shared.hub.frame_stats()
    }

    /// Changes what a viewer gets.
    pub fn update_view(&self, viewer: &Viewer, settings: ViewSettings) {
        self.update_view_id(viewer.id(), settings);
    }

    /// Like [`Self::update_view`], for the viewer with this id (whichever thread holds it).
    pub(crate) fn update_view_id(&self, viewer: u64, settings: ViewSettings) {
        let membrane = settings.membrane.clone();
        self.shared.hub.update(viewer, settings, self.network().neurons.len());
        let _ = self.observe(&membrane, true);
    }

    /// Adds a synthetic input that runs inside the simulation. Only while ready (actors can't be added during a
    /// run); a rebuild removes it.
    pub fn add_input(&self, input: InputSpec) -> Result<(), SessionError> {
        self.add_input_at(input, None)
    }

    /// Adds a synthetic input starting at `start` (default: now). On a cluster's coordinator, every node adds it.
    pub(crate) fn add_input_at(&self, input: InputSpec, start: Option<SimTime>) -> Result<(), SessionError> {
        self.not_replay("take input")?;
        let network = self.network();
        let input_copy = input.clone();
        let mut guard = self.inner();
        let inner = &mut *guard;
        let state = state_of(inner);
        let Stage::Ready(built) = &mut inner.phase else {
            return Err(SessionError::State {
                state,
                action: "add an input to",
            });
        };
        let start = start.unwrap_or_else(|| built.rt.now());
        spawn_input(built, &network, &inner.description, input, start)?;
        inner.inputs.push((input_copy.clone(), start));
        // Every node spawns it too, and drives its own neurons.
        if let Some(cluster) = inner.cluster.clone() {
            drop(guard);
            cluster.add_input(&input_copy, start)?;
        }
        Ok(())
    }

    /// The part of a snapshot of the run held here (the whole run, unless this is a node of a cluster).
    pub(crate) fn snapshot_here(&self) -> Result<tempo_runtime::Snapshot, SessionError> {
        let mut inner = self.inner();
        let state = state_of(&inner);
        let Stage::Ready(built) = &mut inner.phase else {
            return Err(SessionError::State { state, action: "save" });
        };
        built
            .rt
            .snapshot(&spikes_network::snapshot_codec())
            .map_err(|e| SessionError::Invalid(format!("couldn't save: {e}")))
    }

    /// Restores a run's snapshot into the runtime here (on a node of a cluster: the actors and events it holds).
    pub(crate) fn restore_here(&self, snapshot: &tempo_runtime::Snapshot) -> Result<(), SessionError> {
        let mut inner = self.inner();
        let state = state_of(&inner);
        let Stage::Ready(built) = &mut inner.phase else {
            return Err(SessionError::State {
                state,
                action: "load a saved run into",
            });
        };
        built
            .rt
            .restore(&spikes_network::snapshot_codec(), snapshot)
            .map_err(|e| SessionError::Invalid(format!("couldn't restore the saved run: {e}")))?;
        let now = built.rt.now();
        if let Some(counts) = &inner.counts {
            counts.begin_at(now);
        }
        if let Some(recent) = &inner.recent {
            recent.begin_at(now);
        }
        Ok(())
    }

    /// The whole run at a glance: how many spikes each group of neighboring neurons made in each stretch of time, since
    /// the network was built (or since a saved run went on), or in the whole recording for a replay. They are always
    /// counted, of every neuron, on every node of a cluster. Allowed once built, also while running.
    ///
    /// # Errors
    /// Before a build; for columns that aren't a multiple of 10 ms wide, or too many of them; if a node doesn't answer.
    pub fn overview(&self, query: OverviewQuery) -> Result<Overview, SessionError> {
        let cluster = self.coordinator();
        let mut query = query;
        loop {
            let (counts, here) = self.counted_here(&query)?;
            let mut nodes = vec![here];
            if let Some(cluster) = &cluster {
                nodes.extend(cluster.counted(&query)?);
            }
            match counts.overview(&query, &nodes) {
                Ok(overview) => return Ok(overview),
                Err(wider) => query.bin = wider,
            }
        }
    }

    /// What this process's neurons add to an overview.
    pub(crate) fn counted_here(&self, query: &OverviewQuery) -> Result<(Arc<SpikeCounts>, Counted), SessionError> {
        let (counts, state, end) = {
            let inner = self.inner();
            let end = inner.replay.as_ref().map(|r| r.end);
            (inner.counts.clone(), state_of(&inner), end)
        };
        let Some(counts) = counts.filter(|_| !matches!(state, State::Loaded | State::Failed)) else {
            return Err(SessionError::State {
                state,
                action: "show the activity of",
            });
        };
        let counted = counts.read(query, end.unwrap_or_else(|| self.known_until()))?;
        Ok((counts, counted))
    }

    /// The spikes from `from` until `until` (without it) one by one, of every node of a cluster, if there are no more than
    /// `most`. A run keeps its latest spikes, some 30 million on each node, and its answer says from when on it still has
    /// them; a replay has all of its recording. Allowed once built, also while running.
    ///
    /// # Errors
    /// Before a build; if a node doesn't answer.
    pub fn spikes(&self, from: SimTime, until: SimTime, most: u64) -> Result<SpikeList, SessionError> {
        let mut nodes = vec![self.spikes_here(from, until, most)?];
        if let Some(cluster) = self.coordinator() {
            nodes.extend(cluster.spikes(from, until, most)?);
        }
        Ok(SpikeList::together(nodes, most))
    }

    /// Those of this process's neurons.
    pub(crate) fn spikes_here(&self, from: SimTime, until: SimTime, most: u64) -> Result<SpikeList, SessionError> {
        let (recent, replay, state) = {
            let inner = self.inner();
            (inner.recent.clone(), inner.replay.clone(), state_of(&inner))
        };
        match (recent, replay) {
            _ if matches!(state, State::Loaded | State::Failed) => {}
            (_, Some(replay)) => return Ok(replay.recent(from, until, most)),
            (Some(recent), _) => return Ok(recent.read(from, until, self.known_until(), most)),
            _ => {}
        }
        Err(SessionError::State {
            state,
            action: "show the spikes of",
        })
    }

    /// Each neuron's place in the order that an [overview](Self::overview)'s rows are in, by index; empty before a build.
    pub fn overview_places(&self) -> Vec<u32> {
        let counts = self.inner().counts.clone();
        counts.map_or_else(Vec::new, |counts| counts.places().to_vec())
    }

    pub(crate) fn moments(&self) -> &Moments {
        &self.shared.moments
    }

    /// Starts writing a moment of the run into `dir`.
    pub(crate) fn moment_recorder(&self, dir: &Path) -> Result<MomentRecorder, SessionError> {
        let inner = self.inner();
        let Some(wiring) = &inner.wiring else {
            return Err(SessionError::State {
                state: state_of(&inner),
                action: "save a moment of",
            });
        };
        MomentRecorder::create(dir, wiring, &inner.description).map_err(|e| SessionError::Record(e.to_string()))
    }

    /// Completes it: the moment lasted from the first until the second time of `span`.
    pub(crate) fn finish_moment(
        &self,
        recorder: MomentRecorder,
        dir: &Path,
        span: (SimTime, SimTime),
        synapses: Option<&[spikes_record::SynapseRow]>,
    ) -> Result<Summary, SessionError> {
        let inner = self.inner();
        let run = RunInfo {
            seed: inner.settings.seed,
            description: &inner.text,
        };
        record_trials(&inner, dir)
            .and_then(|()| recorder.finish(run, inner.settings.shards, span, synapses))
            .map_err(|e| SessionError::Record(e.to_string()))
    }

    /// All synapses as they are now, of every node of a cluster; also while running.
    pub(crate) fn synapses_now(&self) -> Result<Vec<spikes_record::SynapseRow>, SessionError> {
        let mut all = self.synapses_here()?;
        if let Some(cluster) = self.coordinator() {
            all.extend(cluster.synapses()?);
        }
        Ok(all)
    }

    /// Every synapse's weight, to carry what a run learned into another run of the network
    /// ([`Self::load_weights`]). Unlike [`Self::save`], it keeps only what was learned (weights, the synapses'
    /// equilibria, and neurons' intrinsic and homeostatic shifts): the other run starts at time zero,
    /// at rest, with inputs of its own, so training and testing can be separate runs. Synapses are saved by their
    /// neurons' names and their connection, so the weights still fit a network with neurons or connections added.
    /// Allowed when ready (built, or stopped), in one process.
    ///
    /// # Errors
    /// While running, before a build, on a cluster, or for a replay.
    pub fn save_weights(&self) -> Result<Vec<u8>, SessionError> {
        self.not_replay("save the weights of")?;
        if self.coordinator().is_some() {
            return Err(SessionError::Invalid(
                "weights can be saved only from a run in one process".into(),
            ));
        }
        let inner = self.inner();
        let state = state_of(&inner);
        let Stage::Ready(built) = &inner.phase else {
            return Err(SessionError::State {
                state,
                action: "save the weights",
            });
        };
        let net = built.net.as_ref().expect("a built network");
        let names: Vec<String> = (0..net.neurons.len() as u32)
            .map(|i| net.name_of(i).map(|n| n.into_owned()).unwrap_or_default())
            .collect();
        let mut rows = Vec::with_capacity(usize::try_from(net.synapse_count).unwrap_or(0));
        let mut connections: Vec<u64> = Vec::new();
        let mut connection_index: HashMap<u64, u32> = HashMap::new();
        let mut intrinsic = Vec::new();
        for (i, neuron) in (0u32..).zip(&net.neurons) {
            let Some(actor) = built.rt.actor::<NeuronActor>(neuron.id()) else {
                continue;
            };
            let keys = net.synapse_connections(i, actor.synapses.len());
            for ((synapse, from), key) in actor.synapses.iter().zip(actor.pre.iter()).zip(keys) {
                let Some(pre) = net.index(from) else { continue };
                let c = *connection_index.entry(key).or_insert_with(|| {
                    connections.push(key);
                    connections.len() as u32 - 1
                });
                rows.push((i, pre, c, synapse.weight, synapse.equilibrium));
            }
            if actor.state.b != 0.0 || actor.state.h != 0.0 {
                intrinsic.push((i, actor.state.b, actor.state.h));
            }
        }
        let saved = SavedWeights {
            seed: inner.settings.seed,
            names,
            connections,
            rows,
            intrinsic,
        };
        drop(inner);
        let mut bytes = WEIGHTS_MAGIC.to_vec();
        bytes.extend(postcard::to_stdvec(&saved).map_err(|e| SessionError::Invalid(e.to_string()))?);
        Ok(bytes)
    }

    /// Sets synapses' weights from [`Self::save_weights`]'s bytes, before a run. Each saved synapse sets the synapse
    /// here with the same receiving neuron, sending neuron and connection (by name, and by the connection's
    /// senders, receivers and pattern: [`spikes_dna::NetworkDescription::connection_keys`]); the rest keep their
    /// initial weights, and the result counts both kinds. The network must be built with the same seed: with
    /// `wiring=by_name`, adding neurons or connections leaves the others' synapses as they were, so all of theirs
    /// match; with `wiring=by_position` (the default) it rewires the rest. Other settings, such as modulators or
    /// learning rules, may differ. Files from before names were saved (`SPKWTS01`) need exactly the same network.
    /// The synapses' equilibria and the neurons' intrinsic and homeostatic shifts come along (files from before
    /// they were saved, `SPKWTS02`, leave them as built). Weights outside this network's limits are counted in
    /// [`WeightsLoaded::clamped`]: they are clamped at their first update.
    ///
    /// # Errors
    /// If the bytes aren't saved weights, were saved with another seed, or none of them fit; unless ready; on a
    /// cluster; for a replay.
    pub fn load_weights(&self, bytes: &[u8]) -> Result<WeightsLoaded, SessionError> {
        self.not_replay("load weights into")?;
        if self.coordinator().is_some() {
            return Err(SessionError::Invalid(
                "weights can be loaded only into a run in one process".into(),
            ));
        }
        let damaged = |e: postcard::Error| SessionError::Invalid(format!("the weights file is damaged: {e}"));
        let saved = if let Some(body) = bytes.strip_prefix(WEIGHTS_MAGIC.as_slice()) {
            Ok(postcard::from_bytes::<SavedWeights>(body).map_err(damaged)?)
        } else if let Some(body) = bytes.strip_prefix(WEIGHTS_MAGIC_V2.as_slice()) {
            Ok(postcard::from_bytes::<SavedWeightsV2>(body).map_err(damaged)?.into())
        } else if let Some(body) = bytes.strip_prefix(WEIGHTS_MAGIC_BY_ID.as_slice()) {
            Err(postcard::from_bytes::<SavedWeightsById>(body).map_err(damaged)?)
        } else {
            return Err(SessionError::Invalid("not a weights file".into()));
        };
        let mut inner = self.inner();
        let state = state_of(&inner);
        let seed = inner.settings.seed;
        let Stage::Ready(built) = &mut inner.phase else {
            return Err(SessionError::State {
                state,
                action: "load weights",
            });
        };
        let saved_seed = match &saved {
            Ok(s) => s.seed,
            Err(s) => s.seed,
        };
        let misfit = |why: String| {
            SessionError::Invalid(format!(
                "these weights don't fit this network ({why}): build it from the same description and seed \
                 (they were saved with seed {saved_seed}, this run has {seed})"
            ))
        };
        let net = built.net.as_ref().expect("a built network");
        let saved = match saved {
            Ok(saved) => saved,
            Err(by_id) => return load_weights_by_id(&mut built.rt, net, &by_id, misfit),
        };
        if saved.seed != seed {
            return Err(misfit("another seed wires another network".into()));
        }
        // Saved weights by (receiver, sender, connection, which of their synapses), in this network's indices.
        let here: Vec<Option<u32>> = saved.names.iter().map(|n| net.names().index(n)).collect();
        let mut weights: HashMap<(u32, u32, u64, u32), (f32, f32)> = HashMap::with_capacity(saved.rows.len());
        let mut nth: HashMap<(u32, u32, u64), u32> = HashMap::new();
        let mut absent = 0;
        for &(post, pre, c, w, eq) in &saved.rows {
            let (Some(Some(post)), Some(Some(pre)), Some(&key)) = (
                here.get(post as usize),
                here.get(pre as usize),
                saved.connections.get(c as usize),
            ) else {
                absent += 1;
                continue;
            };
            let k = nth.entry((*post, *pre, key)).or_insert(0);
            weights.insert((*post, *pre, key, *k), (w, eq));
            *k += 1;
        }
        let intrinsic: HashMap<u32, (f64, f64)> = saved
            .intrinsic
            .iter()
            .filter_map(|&(i, b, h)| Some((here.get(i as usize).copied().flatten()?, (b, h))))
            .collect();
        let mut loaded = WeightsLoaded::default();
        for (i, neuron) in (0u32..).zip(&net.neurons) {
            let Some(actor) = built.rt.actor_mut::<NeuronActor>(neuron.id()) else {
                continue;
            };
            if let Some(&(b, h)) = intrinsic.get(&i) {
                actor.state.b = b;
                actor.state.h = h;
                loaded.intrinsic += 1;
            }
            let keys = net.synapse_connections(i, actor.synapses.len());
            let params = Arc::clone(&actor.params);
            nth.clear();
            for (at, key) in (0u32..).zip(keys) {
                let Some(mut synapse) = actor.synapses.get(at) else {
                    break;
                };
                let Some(pre) = net.index(actor.pre.get(at as usize)) else {
                    loaded.unsaved += 1;
                    continue;
                };
                let k = nth.entry((i, pre, key)).or_insert(0);
                match weights.remove(&(i, pre, key, *k)) {
                    Some((w, eq)) => {
                        // Outside this network's limits, the weight is clamped at its first update: say so.
                        // (Compared as saved, in f32: a weight at a bound of 0.3 is saved as 0.30000001.)
                        let limit = params.synapses[usize::from(synapse.params)].limit;
                        if limit.apply(f64::from(w)) as f32 != w {
                            loaded.clamped += 1;
                        }
                        synapse.weight = w;
                        // (Files from before equilibria were saved keep this network's.)
                        if !eq.is_nan() {
                            synapse.equilibrium = eq;
                        }
                        actor.synapses.set(at, &synapse);
                        loaded.set += 1;
                    }
                    None => loaded.unsaved += 1,
                }
                *k += 1;
            }
        }
        loaded.unmatched = absent + weights.len();
        if loaded.set == 0 && !saved.rows.is_empty() {
            return Err(misfit(format!(
                "none of the {} saved synapses is in this network",
                saved.rows.len()
            )));
        }
        Ok(loaded)
    }

    /// Sets the run's plasticity schedule: from each time on (simulated time from the start), every STDP change is
    /// scaled by its gain (1 before the first; 0 freezes synaptic learning, as with a receptor that gates every
    /// rule). It belongs to the experiment's protocol, not to the network, so the network needs no gate neuron for
    /// it. Replaces any earlier schedule. Allowed when ready, in one process.
    ///
    /// # Errors
    /// Unless ready; on a cluster; for a replay; if a gain is negative or not finite.
    pub fn set_plasticity_schedule(&self, mut schedule: Vec<(SimTime, f64)>) -> Result<(), SessionError> {
        self.not_replay("schedule plasticity in")?;
        if self.coordinator().is_some() {
            return Err(SessionError::Invalid(
                "a plasticity schedule can be set only for a run in one process".into(),
            ));
        }
        if schedule.iter().any(|&(_, g)| !(g.is_finite() && g >= 0.0)) {
            return Err(SessionError::Invalid("plasticity gains must be 0 or more".into()));
        }
        schedule.sort_by_key(|&(t, _)| t);
        let mut inner = self.inner();
        let state = state_of(&inner);
        let Stage::Ready(built) = &mut inner.phase else {
            return Err(SessionError::State {
                state,
                action: "set a plasticity schedule",
            });
        };
        let net = built.net.as_ref().expect("a built network");
        let mut shared: Option<Arc<spikes_network::NetworkParams>> = None;
        for neuron in &net.neurons {
            let Some(actor) = built.rt.actor_mut::<NeuronActor>(neuron.id()) else {
                continue;
            };
            let params = shared.get_or_insert_with(|| {
                let mut p = (*actor.params).clone();
                p.plasticity_schedule.clone_from(&schedule);
                Arc::new(p)
            });
            actor.params = Arc::clone(params);
        }
        Ok(())
    }

    /// Saves the run so far: the description, how it was built, the inputs added and every neuron's, synapse's and
    /// pending event's state (on a cluster, every node's). Allowed when ready (built, or stopped), or paused (in one
    /// process: the run stays paused); [`Self::load_saved`] continues from it, also on another number of shards or
    /// nodes.
    ///
    /// # Errors
    /// While running (pause first), or paused on a cluster (stop first); before a build; for a replay.
    pub fn save(&self) -> Result<Vec<u8>, SessionError> {
        self.save_timed().map(|(bytes, _)| bytes)
    }

    /// Like [`Self::save`], with the simulated time it was saved at.
    pub fn save_timed(&self) -> Result<(Vec<u8>, SimTime), SessionError> {
        self.not_replay("save")?;
        // A paused run (in one process) is saved where it waits; otherwise, between runs.
        let paused = {
            let inner = self.inner();
            match &inner.phase {
                Stage::Running { control, clock } => {
                    if !clock.is_paused() {
                        return Err(SessionError::State {
                            state: State::Running,
                            action: "save (pause it first)",
                        });
                    }
                    if inner.cluster.is_some() {
                        return Err(SessionError::Invalid(
                            "a run on a cluster can't be saved while paused: stop it first".into(),
                        ));
                    }
                    Some(control.clone())
                }
                _ => None,
            }
        };
        if let Some(control) = paused {
            let snapshot = self
                .await_reply(control.snapshot(Arc::new(spikes_network::snapshot_codec())))?
                .map_err(|e| SessionError::Invalid(format!("couldn't save: {e}")))?;
            return self.saved_run(snapshot);
        }
        let here = self.snapshot_here()?;
        let cluster = self.coordinator();
        let snapshot = match &cluster {
            Some(cluster) => {
                let mut parts = vec![here];
                parts.extend(cluster.save_states()?);
                tempo_runtime::Snapshot::merge(parts)
            }
            None => here,
        };
        self.saved_run(snapshot)
    }

    /// A saved run's bytes, with this session's description, settings and inputs.
    fn saved_run(&self, snapshot: tempo_runtime::Snapshot) -> Result<(Vec<u8>, SimTime), SessionError> {
        let at = SimTime::from_nanos(snapshot.now);
        let inner = self.inner();
        let layout = SavedLayout::of(&inner);
        let saved = SavedRun {
            description: inner.text.clone(),
            seed: inner.settings.seed,
            min_delay: inner.settings.min_delay,
            jitter: inner.settings.jitter,
            record_weights: inner.settings.record_weights,
            inputs: inner.inputs.clone(),
            snapshot,
        };
        drop(inner);
        let mut bytes = SAVED_MAGIC.to_vec();
        bytes.extend(postcard::to_stdvec(&saved).map_err(|e| SessionError::Invalid(e.to_string()))?);
        bytes.extend(postcard::to_stdvec(&layout).map_err(|e| SessionError::Invalid(e.to_string()))?);
        Ok((bytes, at))
    }

    /// Continues a saved run (see [`Self::save`]): takes its description, builds it on `shards` shards (on the
    /// session's nodes, if it has any: see [`Self::set_nodes`]), and restores its state. The session is then ready,
    /// at the saved time. Allowed unless running. It can continue on any shards and nodes, however divided, unless the
    /// network pins neurons to nodes: then only on the nodes, and with the division, it was saved with.
    ///
    /// # Errors
    /// If the file isn't a saved run, or is damaged, or can't continue on these nodes; for a replay.
    pub fn load_saved(&self, bytes: &[u8], shards: usize) -> Result<Arc<NetworkInfo>, SessionError> {
        self.not_replay("load a saved run into")?;
        let body = bytes
            .strip_prefix(SAVED_MAGIC.as_slice())
            .ok_or_else(|| SessionError::Invalid("not a saved run".into()))?;
        let damaged = |e: postcard::Error| SessionError::Invalid(format!("the saved run is damaged: {e}"));
        let (saved, rest): (SavedRun, &[u8]) = postcard::take_from_bytes(body).map_err(damaged)?;
        // (Saves of earlier versions end here.)
        let layout: Option<SavedLayout> = match rest {
            [] => None,
            rest => Some(postcard::from_bytes(rest).map_err(damaged)?),
        };
        self.update_description(saved.description.clone())?;
        self.build(BuildSettings {
            seed: saved.seed,
            shards,
            min_delay: saved.min_delay,
            jitter: saved.jitter,
            record_weights: saved.record_weights,
            // A saved run continues as it was described: plastic.
            freeze_plasticity: false,
        })?;
        self.continue_saved(&saved, layout.as_ref()).inspect_err(|_| {
            // Built, but without the state it was saved with: nothing to go on with.
            let mut inner = self.inner();
            if let Some(cluster) = inner.cluster.take() {
                cluster.close();
            }
            inner.phase = Stage::Loaded;
            drop(inner);
            self.notify(SessionNotice::StateChanged(State::Loaded));
        })
    }

    /// Gives the network just built the inputs and the state of `saved`.
    fn continue_saved(&self, saved: &SavedRun, layout: Option<&SavedLayout>) -> Result<Arc<NetworkInfo>, SessionError> {
        SavedLayout::check(layout, &self.inner())?;
        for (spec, start) in &saved.inputs {
            self.add_input_at(spec.clone(), Some(*start))?;
        }
        self.restore_here(&saved.snapshot)?;
        let cluster = self.coordinator();
        if let Some(cluster) = &cluster {
            cluster.restore_state(&saved.snapshot)?;
        }
        // Connections made or pruned before saving are in the neurons now.
        let mut guard = self.inner();
        let inner = &mut *guard;
        let Stage::Ready(built) = &mut inner.phase else {
            unreachable!("restored just now")
        };
        let net = built.net.as_ref().expect("a built network");
        let here = spikes_record::synapse_rows(&built.rt, net);
        let rows = match &cluster {
            Some(cluster) => [here, cluster.synapses()?].concat(),
            None => here,
        };
        let count = rows
            .iter()
            .filter(|r| r.pre != tempo_runtime::ActorId::WORLD.raw())
            .count() as u64;
        let listed = if count <= crate::network::SYNAPSE_LIST_LIMIT {
            rows
        } else {
            Vec::new()
        };
        let mut info = NetworkInfo::new(net, &inner.description, &listed);
        info.synapse_count = count;
        let network = Arc::new(info);
        inner.network = Arc::clone(&network);
        let weights = WeightWatch::new(&built.rt, Arc::clone(&network), &net.params);
        let reports = Reports::new(weights, inner.cluster.as_ref());
        self.shared.hub.connect(&built.rt, Arc::clone(&network), Some(reports));
        let now = built.rt.now();
        drop(guard);
        self.shared.hub.advance(now);
        self.notify(SessionNotice::NetworkChanged);
        Ok(network)
    }

    pub(crate) fn replay_of(id: SessionId, data: crate::replay::ReplayData) -> Self {
        let description = spikes_dna::parse(&data.description).unwrap_or_default();
        let session = Self::described(
            id,
            format!("replay: {}", data.name),
            data.description.clone(),
            description,
        );
        session.inner().replay = Some(Arc::new(data));
        session
    }

    /// Whether this session replays a recording.
    pub fn is_replay(&self) -> bool {
        self.inner().replay.is_some()
    }

    /// For a replay: the recording's last event time.
    pub fn replay_end(&self) -> Option<SimTime> {
        self.inner().replay.as_ref().map(|r| r.end)
    }

    /// For a replay: when the recording begins.
    pub fn replay_start(&self) -> Option<SimTime> {
        self.inner().replay.as_ref().map(|r| r.began)
    }

    fn build_replay(
        &self,
        inner: &mut MutexGuard<'_, Inner>,
        data: &Arc<crate::replay::ReplayData>,
        settings: BuildSettings,
        from: SimTime,
    ) -> Arc<NetworkInfo> {
        let (mut rt, info) = data.runtime(settings.seed, from);
        let network = Arc::new(info);
        // (The same wherever the replay is: it's of the whole recording.)
        inner.counts.get_or_insert_with(|| {
            let counts = SpikeCounts::of_recording(&network, data.spikes());
            counts.begin_at(data.began);
            counts
        });
        self.shared.hub.connect(&rt, Arc::clone(&network), None);
        self.shared.hub.advance(rt.now());
        for i in self.shared.hub.membrane_neurons() {
            if let Some(id) = network.id(i) {
                rt.observe(id, true);
            }
        }
        inner.network = Arc::clone(&network);
        inner.settings = settings;
        inner.built_on = Some(BuiltOn::default());
        inner.homes = None;
        inner.wiring = None;
        inner.release_site = None;
        inner.phase = Stage::Ready(Box::new(Built { rt, net: None }));
        self.notify(SessionNotice::StateChanged(State::Ready));
        network
    }

    /// For a replay: jumps to simulated time `to` (not while running).
    pub fn seek(&self, to: SimTime) -> Result<(), SessionError> {
        let mut inner = self.inner();
        expect_not_running(&inner)?;
        let Some(data) = inner.replay.clone() else {
            return Err(SessionError::Invalid("only a replay can seek".into()));
        };
        let settings = inner.settings;
        self.build_replay(&mut inner, &data, settings, to.max(data.began));
        Ok(())
    }

    pub(crate) fn not_replay(&self, action: &str) -> Result<(), SessionError> {
        if self.is_replay() {
            Err(SessionError::Invalid(format!(
                "a replay plays back what was recorded: it can't {action}"
            )))
        } else {
            Ok(())
        }
    }

    /// Adds a connection from neuron `pre` to neuron `post` (indices), now. Its delay is the sending neuron's
    /// synaptic delay plus conduction time; its sign defaults to the sending neuron's; `learning` names one of the
    /// description's learning rules (`None`: no learning). Works while running.
    pub fn connect(
        &self,
        pre: u32,
        post: u32,
        weight: f32,
        inhibitory: Option<bool>,
        learning: Option<&str>,
    ) -> Result<(), SessionError> {
        self.not_replay("change its connections")?;
        let (network, wiring) = self.wiring()?;
        self.neuron_id(&network, pre)?;
        self.neuron_id(&network, post)?;
        let new = wiring
            .connection(pre as usize, post as usize, learning)
            .ok_or_else(|| SessionError::NotFound(format!("learning rule '{}'", learning.unwrap_or("flat"))))?;
        let sign = sign_of(inhibitory, new.sign);
        let last = self.sim_time();
        // The synapse lives with the receiving neuron, the route with the sending one: each on its own node.
        let cluster = self.coordinator();
        let index = match cluster.as_ref().and_then(|c| c.owner(post)) {
            Some(node) => cluster.as_ref().expect("owner implies cluster").add_synapse(
                node,
                NewSynapse {
                    pre,
                    post,
                    weight,
                    inhibitory,
                    learning,
                    last,
                },
            )?,
            None => self.add_synapse_here(pre, post, weight, inhibitory, learning, last)?,
        };
        let change = RouteChange::Connect {
            post,
            delay_ns: new.delay.as_nanos(),
            edge: index,
        };
        match cluster.as_ref().and_then(|c| c.owner(pre)) {
            Some(node) => {
                let cluster = cluster.as_ref().expect("owner implies cluster");
                cluster.change_route(node, pre, change)?;
                cluster.set_out(node, pre)?;
            }
            None => {
                self.change_route_here(pre, change)?;
                self.set_out_here(pre)?;
            }
        }
        let mut updated = (*network).clone();
        let listed = updated.lists_synapses();
        updated.synapse_count += 1;
        if listed {
            updated.synapses.push(crate::SynapseInfo {
                post,
                synapse: index,
                pre,
                weight,
                inhibitory: sign == spikes_model::Sign::Inhibitory,
            });
        }
        self.inner().network = Arc::new(updated);
        self.notify(SessionNotice::NetworkChanged);
        Ok(())
    }

    /// Removes the connection from `pre` to `post` (indices). Works while running; spikes already on their way
    /// arrive at a synapse of weight zero.
    pub fn prune(&self, pre: u32, post: u32) -> Result<(), SessionError> {
        let (network, _) = self.wiring()?;
        self.neuron_id(&network, pre)?;
        self.neuron_id(&network, post)?;
        let cluster = self.coordinator();
        let index = match cluster.as_ref().and_then(|c| c.owner(post)) {
            Some(node) => cluster
                .as_ref()
                .expect("owner implies cluster")
                .prune_synapse(node, pre, post)?,
            None => self.prune_synapse_here(pre, post)?,
        }
        .ok_or_else(|| SessionError::NotFound(format!("a connection from neuron {pre} to neuron {post}")))?;
        let change = RouteChange::Prune { post, edge: index };
        match cluster.as_ref().and_then(|c| c.owner(pre)) {
            Some(node) => cluster
                .as_ref()
                .expect("owner implies cluster")
                .change_route(node, pre, change)?,
            None => self.change_route_here(pre, change)?,
        }
        let mut updated = (*network).clone();
        updated.synapses.retain(|s| !(s.post == post && s.synapse == index));
        updated.synapse_count = updated.synapse_count.saturating_sub(1);
        self.inner().network = Arc::new(updated);
        self.notify(SessionNotice::NetworkChanged);
        Ok(())
    }

    /// Adds a synapse from `pre` on neuron `post`, which lives here; returns its index there.
    pub(crate) fn add_synapse_here(
        &self,
        pre: u32,
        post: u32,
        weight: f32,
        inhibitory: Option<bool>,
        learning: Option<&str>,
        last: SimTime,
    ) -> Result<u32, SessionError> {
        let (network, wiring) = self.wiring()?;
        let (pre_id, post_id) = (self.neuron_id(&network, pre)?, self.neuron_id(&network, post)?);
        let new = wiring
            .connection(pre as usize, post as usize, learning)
            .ok_or_else(|| SessionError::NotFound(format!("learning rule '{}'", learning.unwrap_or("flat"))))?;
        let sign = sign_of(inhibitory, new.sign);
        let mut synapse = spikes_model::Synapse::new(f64::from(weight), f64::from(weight), sign, new.params);
        synapse.last = last;
        self.on_neuron(post_id, move |actor| actor.add_synapse(pre_id, synapse))
    }

    /// Prunes the synapse from `pre` on neuron `post`, which lives here; returns its index there.
    pub(crate) fn prune_synapse_here(&self, pre: u32, post: u32) -> Result<Option<u32>, SessionError> {
        let (network, _) = self.wiring()?;
        let (pre_id, post_id) = (self.neuron_id(&network, pre)?, self.neuron_id(&network, post)?);
        self.on_neuron(post_id, move |actor| actor.prune_synapse(pre_id))
    }

    /// Changes the route of neuron `pre`, which lives here.
    pub(crate) fn change_route_here(&self, pre: u32, change: RouteChange) -> Result<(), SessionError> {
        let (network, wiring) = self.wiring()?;
        let route = *wiring
            .routes
            .get(pre as usize)
            .ok_or_else(|| SessionError::NotFound(format!("neuron {pre}")))?;
        let op = match change {
            RouteChange::Connect { post, delay_ns, edge } => {
                tempo_runtime::TopologyOp::Connect(tempo_runtime::RouteEdge {
                    target: self.neuron_id(&network, post)?,
                    delay: SimDuration::from_nanos(delay_ns),
                    edge: tempo_runtime::EdgeIdx(edge),
                })
            }
            RouteChange::Prune { post, edge } => tempo_runtime::TopologyOp::Prune {
                target: self.neuron_id(&network, post)?,
                edge: tempo_runtime::EdgeIdx(edge),
            },
        };
        self.change_route(route, op)
    }

    /// On a node of a cluster, once built: how many synapses this node made (the ones onto its neurons), and the
    /// routes owned on other nodes that reach its neurons, by owner node, each with its shortest edge (ns).
    pub(crate) fn reach_here(&self) -> Result<(u64, Vec<(u32, RouteReach)>), SessionError> {
        let inner = self.inner();
        match &inner.phase {
            Stage::Ready(built) => Ok((
                built.net.as_ref().map_or(0, |n| n.synapse_count),
                built
                    .rt
                    .reached_from_elsewhere()
                    .into_iter()
                    .map(|(node, routes)| (node, routes.into_iter().map(|(r, d)| (r.0, d.as_nanos())).collect()))
                    .collect(),
            )),
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "exchange the routes of",
            }),
        }
    }

    /// On a node of a cluster: node `from` holds edges of these routes (owned here).
    pub(crate) fn add_route_nodes_here(&self, from: u32, routes: &[(u32, u64)]) -> Result<(), SessionError> {
        let mut inner = self.inner();
        match &mut inner.phase {
            Stage::Ready(built) => {
                built.rt.add_route_nodes(from, &route_reach(routes));
                Ok(())
            }
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "exchange the routes of",
            }),
        }
    }

    /// The synapses of the neurons stored here (on a node of a cluster: its own).
    pub(crate) fn synapses_here(&self) -> Result<Vec<spikes_record::SynapseRow>, SessionError> {
        let control = {
            let inner = self.inner();
            match &inner.phase {
                Stage::Ready(built) => {
                    let net = built.net.as_ref();
                    return Ok(net.map_or_else(Vec::new, |net| spikes_record::synapse_rows(&built.rt, net)));
                }
                Stage::Running { control, .. } => control.clone(),
                other => {
                    return Err(SessionError::State {
                        state: state_of_phase(other),
                        action: "list the synapses of",
                    });
                }
            }
        };
        let shards = control.visit(|visit: &mut Visit<'_, NeuronActor, SimMsg, Event>| {
            let mut rows = Vec::new();
            visit.each(|neuron, visited| rows.extend(spikes_record::synapse_rows_of(visited.id(), neuron)));
            rows
        });
        let shards: Result<Vec<_>, _> = shards.into_iter().map(|rows| self.await_reply(rows)).collect();
        Ok(shards?.concat())
    }

    /// Neuron `pre` (here) sends along its route: it may have had no outgoing connections, and so not have been
    /// using it.
    pub(crate) fn set_out_here(&self, pre: u32) -> Result<(), SessionError> {
        let (network, wiring) = self.wiring()?;
        let route = wiring.routes[pre as usize];
        let id = self.neuron_id(&network, pre)?;
        self.on_neuron(id, move |actor| actor.out = Some(route))
    }

    /// Waits for a control-plane reply. If the run ends meanwhile, the command is still waiting in the runtime's
    /// inbox: apply it on the idle runtime, so it's answered now (and exactly once).
    fn await_reply<T>(&self, reply: tempo_runtime::Reply<T>) -> Result<T, SessionError> {
        let deadline = std::time::Instant::now() + QUERY_TIMEOUT;
        loop {
            match reply.wait_timeout(Duration::from_millis(10)) {
                Some(Ok(value)) => return Ok(value),
                Some(Err(_)) => {
                    return Err(SessionError::Invalid(
                        "the run ended before the request was handled".into(),
                    ));
                }
                None => {}
            }
            {
                let mut inner = self.inner();
                match &mut inner.phase {
                    Stage::Ready(built) => {
                        built.rt.apply_control();
                    }
                    Stage::Running { .. } => {}
                    other => {
                        return Err(SessionError::State {
                            state: state_of_phase(other),
                            action: "send requests to",
                        });
                    }
                }
            }
            if std::time::Instant::now() >= deadline {
                return Err(SessionError::Timeout);
            }
        }
    }

    fn wiring(&self) -> Result<(Arc<NetworkInfo>, Arc<Network>), SessionError> {
        let inner = self.inner();
        match &inner.wiring {
            Some(wiring) => Ok((Arc::clone(&inner.network), Arc::clone(wiring))),
            None => Err(SessionError::State {
                state: state_of(&inner),
                action: "change the connections of",
            }),
        }
    }

    fn neuron_id(&self, network: &NetworkInfo, index: u32) -> Result<tempo_runtime::ActorId, SessionError> {
        network
            .id(index)
            .ok_or_else(|| SessionError::NotFound(format!("neuron {index}")))
    }

    /// Runs `f` on a neuron: directly when ready, through the control plane while running.
    fn on_neuron<R: Send + 'static>(
        &self,
        id: tempo_runtime::ActorId,
        f: impl FnOnce(&mut NeuronActor) -> R + Send + 'static,
    ) -> Result<R, SessionError> {
        let mut inner = self.inner();
        let control = match &mut inner.phase {
            Stage::Ready(built) => {
                let actor = built
                    .rt
                    .actor_mut::<NeuronActor>(id)
                    .ok_or_else(|| SessionError::NotFound(format!("actor {id}")))?;
                return Ok(f(actor));
            }
            Stage::Running { control, .. } => control.clone(),
            other => {
                return Err(SessionError::State {
                    state: state_of_phase(other),
                    action: "change the connections of",
                });
            }
        };
        drop(inner); // the shards apply it at their next window
        let (tx, rx) = std::sync::mpsc::channel();
        let reply = control.update::<NeuronActor>(id, move |actor| {
            let _ = tx.send(f(actor));
        });
        if self.await_reply(reply)? {
            rx.recv().map_err(|_| SessionError::Timeout)
        } else {
            Err(SessionError::NotFound(format!("actor {id}")))
        }
    }

    fn change_route(&self, route: tempo_runtime::RouteId, op: tempo_runtime::TopologyOp) -> Result<(), SessionError> {
        let mut inner = self.inner();
        let control = match &mut inner.phase {
            Stage::Ready(built) => {
                built.rt.change_route(route, op);
                return Ok(());
            }
            Stage::Running { control, .. } => control.clone(),
            other => {
                return Err(SessionError::State {
                    state: state_of_phase(other),
                    action: "change the connections of",
                });
            }
        };
        drop(inner);
        self.await_reply(control.change_route(route, op)).map(|_| ())
    }

    /// Connects an external sensor. The network must be built.
    pub fn connect_sensor(&self, spec: SensorSpec) -> Result<Sensor, SessionError> {
        self.not_replay("take sensor input")?;
        let network = self.network();
        if network.neurons.is_empty() {
            return Err(SessionError::State {
                state: self.state(),
                action: "connect a sensor to",
            });
        }
        if spec.targets.is_empty() {
            return Err(SessionError::Invalid(format!("sensor '{}' has no channels", spec.name)));
        }
        if let Some(&bad) = spec.targets.iter().flatten().find(|&&n| network.id(n).is_none()) {
            return Err(SessionError::NotFound(format!("neuron {bad} (sensor '{}')", spec.name)));
        }
        let id = self
            .shared
            .next_sensor
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let seed = self.inner().settings.seed;
        Ok(Sensor::new(id, spec, self.clone(), seed))
    }

    /// The sensors connected to this session (through any connection), with their counters.
    pub fn sensors(&self) -> Vec<crate::sensors::SensorInfo> {
        lock(&self.shared.sensors).iter().filter_map(|e| e.info()).collect()
    }

    pub(crate) fn next_sensor_key(&self) -> u64 {
        self.shared
            .next_sensor_key
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    pub(crate) fn register_sensor(
        &self,
        key: u64,
        spec: Arc<SensorSpec>,
        inner: std::sync::Weak<crate::sensors::Inner>,
    ) {
        lock(&self.shared.sensors).push(crate::sensors::SensorEntry::new(key, spec, inner));
        self.notify(SessionNotice::SensorsChanged);
    }

    /// Another handle to the connected sensor called `name` (the newest, if several have it): how a program claims
    /// a sensor that was declared elsewhere, such as by the UI for a source of an input file. The sensor stays
    /// connected while any handle lives.
    pub fn claim_sensor(&self, name: &str) -> Result<Sensor, SessionError> {
        self.not_replay("take sensor input")?;
        lock(&self.shared.sensors)
            .iter()
            .rev()
            .filter(|e| e.spec.name == name)
            .find_map(|e| e.claim())
            .ok_or_else(|| SessionError::NotFound(format!("sensor '{name}'")))
    }

    pub(crate) fn unregister_sensor(&self, key: u64) {
        lock(&self.shared.sensors).retain(|e| e.key != key);
        self.notify(SessionNotice::SensorsChanged);
    }

    /// Where "now" is for a sensor, and how fast simulation time runs. Not running counts as paused.
    pub(crate) fn sensor_moment(&self) -> Result<Moment, SessionError> {
        let inner = self.inner();
        let speed = match inner.speed {
            Speed::Factor(f) => f,
            Speed::AsFastAsPossible => 1.0,
        };
        match &inner.phase {
            Stage::Ready(built) => Ok(Moment {
                now: built.rt.now(),
                paused: true,
                speed,
            }),
            Stage::Running { clock, .. } => Ok(Moment {
                now: clock.horizon().unwrap_or_else(|| clock.sim_time()),
                paused: clock.is_paused(),
                // Slowed down (auto slowdown), a sensor's time slows with the clock's. The pace is a quarter of a
                // second old, so samples land up to that much early or late, but it doesn't add up.
                speed: speed * clock.pace(),
            }),
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "send sensor data to",
            }),
        }
    }

    /// Injects a sensor's inputs `(neuron, time, mV)` and records them (and its samples
    /// `(channel, sensor time, time, value)`) if the run is recorded.
    pub(crate) fn sensor_input(
        &self,
        sensor: u32,
        inputs: &[(u32, SimTime, f32)],
        samples: &[(u32, u64, SimTime, f32)],
    ) -> Result<(), SessionError> {
        let network = self.network();
        let resolved: Vec<(tempo_runtime::ActorId, SimTime, f32)> = inputs
            .iter()
            .filter_map(|&(n, at, mv)| network.id(n).map(|id| (id, at, mv)))
            .collect();
        if let Some(log) = lock(&self.shared.sensor_log).as_mut() {
            let mut record = || -> spikes_record::Result<()> {
                for &(channel, t_sensor, t, v) in samples {
                    log.sample(sensor, channel, t_sensor, t, v)?;
                }
                for &(id, t, mv) in &resolved {
                    log.input(sensor, t, id.raw(), mv)?;
                }
                Ok(())
            };
            if let Err(e) = record() {
                self.notify(SessionNotice::RecordingFailed(format!("sensor data: {e}")));
            }
        }
        self.inject_at(resolved)
    }

    fn inject_at(&self, inputs: Vec<(tempo_runtime::ActorId, SimTime, f32)>) -> Result<(), SessionError> {
        let msg = |mv: f32| SimMsg::Neuron(NeuronMsg::External { mv });
        let mut inner = self.inner();
        match &mut inner.phase {
            Stage::Ready(built) => {
                let now = built.rt.now();
                for (id, at, mv) in inputs {
                    built.rt.inject(id, at.max(now), msg(mv));
                }
                Ok(())
            }
            Stage::Running { control, .. } => {
                drop(control.inject_batch(inputs.into_iter().map(|(id, at, mv)| (id, at, msg(mv))).collect()));
                Ok(())
            }
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "send input to",
            }),
        }
    }

    /// Injects the sensor inputs recorded in run directory `dir`, at their recorded times (neurons are matched by
    /// name, so the network must be built from the same description). Rebuild and replay to reproduce a run.
    /// Returns how many inputs were injected.
    pub fn replay_sensor_inputs(&self, dir: &std::path::Path) -> Result<usize, SessionError> {
        let recorded = crate::sensors::recorded_inputs(dir)?;
        let network = self.network();
        let inputs = recorded
            .into_iter()
            .map(|(name, at, mv)| {
                let id = network.by_name(&name).and_then(|i| network.id(i));
                id.map(|id| (id, at, mv))
                    .ok_or_else(|| SessionError::NotFound(format!("neuron '{name}' from the recording")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let n = inputs.len();
        self.inject_at(inputs)?;
        Ok(n)
    }

    /// Sends `mv` of external input to each of `neurons`, now.
    pub fn stimulate(&self, neurons: &[u32], mv: f32) -> Result<(), SessionError> {
        self.not_replay("take input")?;
        let msg = SimMsg::Neuron(NeuronMsg::External { mv });
        self.send_now(neurons, msg)
    }

    /// Releases `amount` of a modulator (by index) at the network's release site.
    pub fn release_modulator(&self, modulator: u16, amount: f32) -> Result<(), SessionError> {
        self.not_replay("release modulators")?;
        let site = self.inner().release_site;
        let Some(site) = site else {
            return Err(SessionError::Invalid("the network defines no modulators (MOD)".into()));
        };
        if usize::from(modulator) >= self.network().modulators.len() {
            return Err(SessionError::NotFound(format!("modulator {modulator}")));
        }
        let msg = SimMsg::Modulator(ModulatorMsg::Release {
            kind: modulator,
            amount,
        });
        self.send_to(&[site.id()], msg)
    }

    fn send_now(&self, neurons: &[u32], msg: SimMsg) -> Result<(), SessionError> {
        let network = self.network();
        let ids = neurons
            .iter()
            .map(|&i| {
                network
                    .id(i)
                    .ok_or_else(|| SessionError::NotFound(format!("neuron {i}")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.send_to(&ids, msg)
    }

    fn send_to(&self, ids: &[tempo_runtime::ActorId], msg: SimMsg) -> Result<(), SessionError> {
        let mut inner = self.inner();
        match &mut inner.phase {
            Stage::Ready(built) => {
                let now = built.rt.now();
                for &id in ids {
                    built.rt.inject(id, now, msg);
                }
                Ok(())
            }
            Stage::Running { control, .. } => {
                for &id in ids {
                    drop(control.inject_live(id, msg));
                }
                Ok(())
            }
            other => Err(SessionError::State {
                state: state_of_phase(other),
                action: "send input to",
            }),
        }
    }

    /// Turns membrane recording (every update) on or off for these neurons.
    pub fn observe(&self, neurons: &[u32], on: bool) -> Result<(), SessionError> {
        let network = self.network();
        let mut neurons = neurons.to_vec();
        if let Some(cluster) = self.coordinator() {
            let mut remote: std::collections::BTreeMap<usize, Vec<u32>> = Default::default();
            neurons.retain(|&i| match cluster.owner(i) {
                Some(node) => {
                    remote.entry(node).or_default().push(i);
                    false
                }
                None => true,
            });
            for (node, list) in remote {
                cluster.observe(node, list, on)?;
            }
        }
        let mut inner = self.inner();
        for &i in &neurons {
            let id = network
                .id(i)
                .ok_or_else(|| SessionError::NotFound(format!("neuron {i}")))?;
            match &mut inner.phase {
                Stage::Ready(built) => {
                    built.rt.observe(id, on);
                }
                Stage::Running { control, .. } => drop(control.observe(id, on)),
                other => {
                    return Err(SessionError::State {
                        state: state_of_phase(other),
                        action: "observe neurons in",
                    });
                }
            }
        }
        Ok(())
    }

    /// A neuron's current state.
    pub fn query_neuron(&self, neuron: u32) -> Result<NeuronSnapshot, SessionError> {
        self.not_replay("be queried (its neurons were recorded, not simulated)")?;
        if let Some(cluster) = self.coordinator()
            && let Some(node) = cluster.owner(neuron)
        {
            return cluster.query(node, neuron);
        }
        let network = self.network();
        let id = network
            .id(neuron)
            .ok_or_else(|| SessionError::NotFound(format!("neuron {neuron}")))?;
        let inner = self.inner();
        let control = match &inner.phase {
            Stage::Ready(built) => {
                let actor = built
                    .rt
                    .actor::<NeuronActor>(id)
                    .ok_or_else(|| SessionError::NotFound(format!("neuron {neuron}")))?;
                return Ok(snapshot(actor, built.rt.now(), &network));
            }
            Stage::Running { control, .. } => control.clone(),
            other => {
                return Err(SessionError::State {
                    state: state_of_phase(other),
                    action: "query",
                });
            }
        };
        drop(inner); // don't hold the session while the shards answer
        let reply = control.query_at::<NeuronActor, _>(id, {
            let network = Arc::clone(&network);
            move |actor, now| snapshot(actor, now, &network)
        });
        let deadline = std::time::Instant::now() + QUERY_TIMEOUT;
        loop {
            match reply.wait_timeout(Duration::from_millis(10)) {
                Some(Ok(Some(snapshot))) => return Ok(snapshot),
                Some(Ok(None)) => return Err(SessionError::NotFound(format!("neuron {neuron}"))),
                Some(Err(_)) | None => {}
            }
            // A query that arrives as the run ends waits for the next run; if the run is over, read the neuron
            // directly instead. (The stale query runs harmlessly at the next start.)
            let inner = self.inner();
            if let Stage::Ready(built) = &inner.phase {
                let actor = built
                    .rt
                    .actor::<NeuronActor>(id)
                    .ok_or_else(|| SessionError::NotFound(format!("neuron {neuron}")))?;
                return Ok(snapshot(actor, built.rt.now(), &network));
            }
            if !matches!(inner.phase, Stage::Running { .. }) {
                return Err(SessionError::State {
                    state: state_of(&inner),
                    action: "query",
                });
            }
            if std::time::Instant::now() >= deadline {
                return Err(SessionError::Timeout);
            }
        }
    }
}

/// Each neuron's node and shard: remembered, or read from the built runtime (`None` if neither).
fn homes(inner: &mut Inner) -> Option<Arc<Vec<(u32, u16)>>> {
    if inner.homes.is_none()
        && let Stage::Ready(built) = &inner.phase
    {
        let network = &inner.network;
        let homes = (0..network.neurons.len() as u32)
            .map(|i| network.id(i).and_then(|id| built.rt.home_of(id)).unwrap_or((0, 0)))
            .collect();
        inner.homes = Some(Arc::new(homes));
    }
    inner.homes.clone()
}

fn sign_of(inhibitory: Option<bool>, default: spikes_model::Sign) -> spikes_model::Sign {
    match inhibitory {
        Some(true) => spikes_model::Sign::Inhibitory,
        Some(false) => spikes_model::Sign::Excitatory,
        None => default,
    }
}

fn snapshot(actor: &NeuronActor, now: SimTime, network: &NetworkInfo) -> NeuronSnapshot {
    let st = actor.state_at(now);
    NeuronSnapshot {
        membrane_mv: st.u,
        intrinsic_mv: st.b + st.h,
        rate_hz: st.rate_hz,
        last_event: if st.background.is_empty() { st.last_event } else { now },
        last_spike: st.last_fire,
        tonic: st.phase == Phase::Tonic,
        spikes: st.spikes,
        synapses: actor
            .synapses
            .iter()
            .zip(actor.pre.iter())
            .map(|(s, pre)| (network.index(pre).unwrap_or(u32::MAX), s.weight, s.eligibility))
            .collect(),
    }
}

fn state_of_phase(phase: &Stage) -> State {
    match phase {
        Stage::Loaded => State::Loaded,
        Stage::Ready(_) => State::Ready,
        Stage::Running { clock, .. } if clock.is_paused() => State::Paused,
        Stage::Running { .. } => State::Running,
        Stage::Failed(_) => State::Failed,
    }
}

/// A saved run (see [`Session::save`]): what rebuilds the network, and the runtime's state.
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedRun {
    description: String,
    seed: u64,
    min_delay: SimDuration,
    jitter: Jitter,
    record_weights: bool,
    inputs: Vec<(InputSpec, SimTime)>,
    snapshot: tempo_runtime::Snapshot,
}

/// Which neuron is which in a saved run's state, which goes by the neurons' ids: they depend on the network alone, but
/// for neurons pinned to nodes, whose ids are among those of their node's share. It follows the [`SavedRun`] in the
/// file (earlier versions didn't write it, and don't read it).
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedLayout {
    /// A hash of the neurons' ids, in the network's order.
    ids: u64,
    /// The nodes it was built on, the coordinator first: each one's name (or none), and how many partitions it ran.
    nodes: Vec<(String, u32)>,
}

impl SavedLayout {
    fn of(inner: &Inner) -> Self {
        let network = &inner.network;
        // (FNV-1a.)
        let ids = (0..network.neurons.len() as u32)
            .filter_map(|i| network.id(i))
            .flat_map(|id| id.raw().to_le_bytes())
            .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
            });
        let agents = inner.built_on.as_ref().map(|on| node_entries(&on.nodes));
        let names = agents.into_iter().flatten().map(|(name, _)| name.unwrap_or_default());
        let partitions = inner.cluster.as_ref().map(|c| c.partitions()).unwrap_or_default();
        Self {
            ids,
            nodes: std::iter::once("main".to_string())
                .chain(names)
                .zip(partitions)
                .collect(),
        }
    }

    /// Whether a run saved like this can continue on the network as `inner` has it built now.
    fn check(saved: Option<&Self>, inner: &Inner) -> Result<(), SessionError> {
        let now = Self::of(inner);
        let pins = inner.description.pinned_nodes().iter().any(Option::is_some);
        let invalid = |message: String| Err(SessionError::Invalid(message));
        match saved {
            Some(saved) if saved.ids == now.ids => Ok(()),
            Some(_) if !pins => {
                invalid("couldn't restore the saved run: the network's neurons have other ids here".into())
            }
            Some(Self { nodes, .. }) if nodes.is_empty() => invalid(
                "this run was saved on one machine. Its network pins neurons to nodes, so it can continue only on one"
                    .into(),
            ),
            Some(Self { nodes, .. }) => {
                let whole: u32 = nodes.iter().map(|(_, partitions)| partitions).sum();
                let division: Vec<String> = nodes
                    .iter()
                    .enumerate()
                    .map(|(k, (name, partitions))| {
                        let percent = (1000.0 * f64::from(*partitions) / f64::from(whole.max(1))).round() / 10.0;
                        match name.as_str() {
                            "" => format!("node {k} {percent}%"),
                            name => format!("{name} {percent}%"),
                        }
                    })
                    .collect();
                invalid(format!(
                    "this run was saved on {} nodes, with the network divided {}. The network pins neurons to nodes, so \
                     it can continue only on nodes with these names and shares, in this order (Settings › Cluster)",
                    nodes.len(),
                    division.join(", ")
                ))
            }
            // Earlier versions didn't say how a run was divided: nodes had equal shares.
            None if pins && !inner.split.shares.is_empty() && !equal(&now.nodes) => invalid(
                "this run was saved by an earlier version of spikes, on nodes with equal shares. The network pins \
                 neurons to nodes, so it can continue only with equal shares (Settings › Cluster)"
                    .into(),
            ),
            None => Ok(()),
        }
    }
}

/// Whether these nodes have equal shares, as far as whole partitions allow.
fn equal(nodes: &[(String, u32)]) -> bool {
    let partitions = || nodes.iter().map(|(_, partitions)| *partitions);
    partitions().max().unwrap_or(0) - partitions().min().unwrap_or(0) <= 1
}

/// Saved weights (see [`Session::save_weights`]): every neuron's name, by index, the connections' keys,
/// `(post, pre, connection, weight, equilibrium)` per synapse (indices into `names` and `connections`), in the order
/// the network stores them, and `(neuron, b, h)` for neurons whose intrinsic or homeostatic shift isn't zero.
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedWeights {
    seed: u64,
    names: Vec<String>,
    connections: Vec<u64>,
    rows: Vec<(u32, u32, u32, f32, f32)>,
    intrinsic: Vec<(u32, f64, f64)>,
}

/// A weights file's first bytes (with the format's version).
const WEIGHTS_MAGIC: &[u8; 8] = b"SPKWTS03";

/// The second format: weights only (the equilibria stay this network's; NaN below marks them missing).
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedWeightsV2 {
    seed: u64,
    names: Vec<String>,
    connections: Vec<u64>,
    rows: Vec<(u32, u32, u32, f32)>,
}

const WEIGHTS_MAGIC_V2: &[u8; 8] = b"SPKWTS02";

impl From<SavedWeightsV2> for SavedWeights {
    fn from(v2: SavedWeightsV2) -> Self {
        Self {
            seed: v2.seed,
            names: v2.names,
            connections: v2.connections,
            rows: v2
                .rows
                .into_iter()
                .map(|(post, pre, c, w)| (post, pre, c, w, f32::NAN))
                .collect(),
            intrinsic: Vec::new(),
        }
    }
}

/// Writes the run's trials, if it has any, into the recording in `dir`.
fn record_trials(inner: &Inner, dir: &Path) -> spikes_record::Result<()> {
    let Some((_, trials)) = inner.input_set.as_ref().filter(|(_, t)| !t.is_empty()) else {
        return Ok(());
    };
    let rows: Vec<spikes_record::TrialRow> = trials
        .iter()
        .map(|t| spikes_record::TrialRow {
            trial: t.number,
            condition: t.condition.clone(),
            start_ns: t.start.as_nanos(),
            end_ns: t.end.as_nanos(),
        })
        .collect();
    spikes_record::write_trials(dir, &rows)
}

/// Weights saved by actor ID (the first format): `(post, synapse, pre, weight)` per synapse, in the order the
/// network lists them. They fit only exactly the same network.
#[derive(serde::Serialize, serde::Deserialize)]
struct SavedWeightsById {
    seed: u64,
    rows: Vec<(u64, u32, u64, f32)>,
}

/// The first format's first bytes.
const WEIGHTS_MAGIC_BY_ID: &[u8; 8] = b"SPKWTS01";

/// What [`Session::load_weights`] did.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct WeightsLoaded {
    /// Synapses whose weight was set.
    pub set: usize,
    /// Saved synapses with no match here (their neurons or connection are gone, or changed).
    pub unmatched: usize,
    /// Synapses here with no saved weight (new neurons or connections): they keep their initial weights.
    pub unsaved: usize,
    /// Of those set, the ones outside this network's limits: they are clamped at their first update.
    pub clamped: usize,
    /// Neurons whose intrinsic and homeostatic shifts were set.
    pub intrinsic: usize,
}

/// Loads weights saved by actor ID: the same synapses, in the same order, or nothing.
fn load_weights_by_id(
    rt: &mut Runtime,
    net: &Network,
    saved: &SavedWeightsById,
    misfit: impl Fn(String) -> SessionError,
) -> Result<WeightsLoaded, SessionError> {
    let misfit = |why: String| {
        misfit(format!(
            "{why}; an older weights file, by neuron ID, fits only the very same network"
        ))
    };
    let here = spikes_record::synapse_rows(rt, net);
    if here.len() != saved.rows.len() {
        return Err(misfit(format!(
            "{} synapses saved, {} here",
            saved.rows.len(),
            here.len()
        )));
    }
    if let Some(r) = here
        .iter()
        .zip(&saved.rows)
        .find(|(r, s)| (r.post, r.synapse, r.pre) != (s.0, s.1, s.2))
    {
        return Err(misfit(format!(
            "synapse {} of neuron {} differs",
            r.0.synapse, r.0.post
        )));
    }
    let mut set = 0;
    let mut rows = saved.rows.iter().peekable();
    while let Some(&&(post, _, _, _)) = rows.peek() {
        let actor = rt
            .actor_mut::<NeuronActor>(tempo_runtime::ActorId::from_raw(post))
            .ok_or_else(|| misfit(format!("no neuron {post}")))?;
        while let Some(&&(p, i, _, w)) = rows.peek()
            && p == post
        {
            let Some(mut synapse) = actor.synapses.get(i) else {
                return Err(misfit(format!("no synapse {i} on neuron {post}")));
            };
            synapse.weight = w;
            actor.synapses.set(i, &synapse);
            set += 1;
            rows.next();
        }
    }
    Ok(WeightsLoaded {
        set,
        ..WeightsLoaded::default()
    })
}

/// A saved run's first bytes (with the format's version).
const SAVED_MAGIC: &[u8; 8] = b"SPKSAVE1";

/// Spawns a synthetic input that starts at `start`. Every node of a cluster has a copy, driving its own neurons with
/// what a single source would send them: background input to a whole network would otherwise be most of the traffic
/// between nodes.
fn spawn_input(
    built: &mut Built,
    network: &NetworkInfo,
    description: &NetworkDescription,
    input: InputSpec,
    start: SimTime,
) -> Result<(), SessionError> {
    let rt = &mut built.rt;
    input.validate(network)?;
    let resolve =
        |list: &[u32]| -> Vec<NeuronRef> { list.iter().filter_map(|&i| network.id(i).map(NeuronRef::new)).collect() };
    let targets = resolve(&input.targets());
    let delay = spikes_network::INPUT_DELAY;
    match input {
        InputSpec::Poisson {
            rate_hz, mv, duration, ..
        } => {
            if !(rate_hz.is_finite() && rate_hz > 0.0) {
                return Err(SessionError::Invalid(format!("rate must be positive, not {rate_hz}")));
            }
            rt.spawn_replicated(PoissonInput {
                rate_hz,
                targets,
                mv,
                delay,
                start,
                until: duration.map_or(SimTime::MAX, |d| start.saturating_add(d)),
            });
        }
        InputSpec::Background {
            targets,
            rate_hz,
            mv,
            duration,
        } => {
            let hz = rate_hz / targets.len().max(1) as f64;
            let able = hz >= MIN_BACKGROUND_HZ && built.net.as_ref().is_some_and(|n| n.params.may_draw_background());
            let (own, sent): (Vec<u32>, Vec<u32>) = targets.iter().partition(|&&i| {
                let Some(d) = description.neurons.get(i as usize) else {
                    return false;
                };
                able && spikes_model::Model::draws_background(d.params(), d.receptors())
            });
            let until = duration.map_or(SimTime::MAX, |d| start.saturating_add(d));
            if !own.is_empty() {
                rt.spawn_replicated(BackgroundInput {
                    hz: hz as f32,
                    targets: resolve(&own),
                    mv,
                    delay,
                    start,
                    until,
                });
            }
            if !sent.is_empty() {
                rt.spawn_replicated(PoissonInput {
                    rate_hz: hz * sent.len() as f64,
                    targets: resolve(&sent),
                    mv,
                    delay,
                    start,
                    until,
                });
            }
        }
        InputSpec::Periodic {
            period, mv, duration, ..
        } => {
            if period.is_zero() {
                return Err(SessionError::Invalid("the period must be positive".into()));
            }
            rt.spawn_replicated(PeriodicInput {
                period,
                targets,
                mv,
                delay,
                start,
                until: duration.map_or(SimTime::MAX, |d| start.saturating_add(d)),
            });
        }
        InputSpec::Pulses { times, mv, .. } => {
            let mut times: Vec<SimTime> = times.iter().map(|&t| start.saturating_add(t)).collect();
            times.sort_unstable();
            rt.spawn_replicated(PulseInput {
                targets,
                times,
                mv,
                delay,
            });
        }
        InputSpec::Signal {
            channels,
            formula,
            sample,
            encoding,
            key,
            duration,
            data,
        } => {
            let formula = spikes_signal::Formula::compile(&formula)
                .map_err(|e| SessionError::Invalid(format!("formula: {e}")))?;
            let data = spikes_signal::DataSets::load(&data).map_err(|e| SessionError::Invalid(e.to_string()))?;
            rt.spawn_replicated(SignalInput {
                channels: channels.iter().map(|c| resolve(c)).collect(),
                formula,
                encoding,
                sample,
                key,
                delay,
                start,
                until: duration.map_or(SimTime::MAX, |d| start.saturating_add(d)),
                data,
                encoders: Vec::new(),
                next: 0,
            });
        }
    }
    Ok(())
}

fn state_of(inner: &Inner) -> State {
    state_of_phase(&inner.phase)
}

fn expect_not_running(inner: &Inner) -> Result<(), SessionError> {
    match inner.phase {
        Stage::Running { .. } => Err(SessionError::State {
            state: state_of(inner),
            action: "change the network of",
        }),
        _ => Ok(()),
    }
}

/// Routes with their shortest edges, as sent between nodes: (route id, ns).
pub(crate) type RouteReach = Vec<(u32, u64)>;

/// Routes and their shortest edges as sent between nodes (route ids, ns).
pub(crate) fn route_reach(routes: &[(u32, u64)]) -> Vec<(tempo_runtime::RouteId, SimDuration)> {
    routes
        .iter()
        .map(|&(r, d)| (tempo_runtime::RouteId(r), SimDuration::from_nanos(d)))
        .collect()
}
