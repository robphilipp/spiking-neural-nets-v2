//! Sessions over several nodes (hosts or processes).
//!
//! A *node agent* ([`serve_node`]) runs on every host that lends its cores. A session given node addresses
//! ([`crate::Session::set_nodes`]) becomes the cluster's coordinator when it builds: it asks each agent to build the
//! same network as one node of the cluster (each keeps only its share of the neurons; see
//! `tempo_runtime::cluster`), and the nodes connect to each other directly for spikes (`tempo_cluster`). The
//! coordinator keeps everything else: the clock (the other nodes follow its windows), viewers, recordings, sensors
//! and the API. Every node's emitted events are forwarded to it, so live views and recordings see the whole network.
//! Requests about one neuron (query, observe, connections) go to the node that has it.
//!
//! The control protocol between coordinator and agents is a request/response exchange of length-prefixed
//! `postcard` frames over TCP, one connection per coordinator session.

use std::cell::Cell;
use std::io::{self, Read, Seek, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use spikes_dna::NetworkDescription;
use spikes_network::{Event, Network, NeuronIds, SimMsg};
use spikes_record::EventTable;
use tempo_cluster::Arrivals;
use tempo_cluster::{LinkStats, PACE_EVERY, Steer, StrictLink, TcpTransport, field_codec, steer};
use tempo_runtime::{
    ActivityReading, ClockHandle, ClockSchedule, EventStream, Headway, Homes, Jitter, Moment, Partition, SimDuration,
    SimTime,
};

use crate::inputs::InputSpec;
use crate::overview::{Counted, OverviewQuery};
use crate::parts::{self, Lengths, Parts};
use crate::pieces::{self, Reader, Writer, not_restored, not_saved};
use crate::recent::SpikeList;
use crate::session::{BuildSettings, JoinedSave, NeuronSnapshot, seconds};
use crate::viewer::Hub;
use crate::watching::{NodeViews, Part, Wanted, Wishes};
use crate::{SessionError, SessionId};

/// How long a node tries to reach another. (It waits for as long as it has to until the others have built their parts, which
/// takes minutes with a large network, and on some machines much longer than on others.)
const MESH_TIMEOUT: Duration = Duration::from_secs(120);
/// How long to wait for a node agent to answer a request, or to show that it's still working on it.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(150);
/// How often a node agent shows that.
const SIGN_OF_LIFE: Duration = Duration::from_secs(5);
/// How long a run's end waits for the other nodes to report theirs.
const RUN_END_TIMEOUT: Duration = Duration::from_secs(30);

// ----- the control protocol -----

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
enum WireJitter {
    None,
    Uniform(u64),
    Normal(u64),
}

impl From<Jitter> for WireJitter {
    fn from(j: Jitter) -> Self {
        match j {
            Jitter::None => Self::None,
            Jitter::Uniform { half_width } => Self::Uniform(half_width.as_nanos()),
            Jitter::Normal { sigma } => Self::Normal(sigma.as_nanos()),
        }
    }
}

impl From<WireJitter> for Jitter {
    fn from(j: WireJitter) -> Self {
        match j {
            WireJitter::None => Self::None,
            WireJitter::Uniform(ns) => Self::Uniform {
                half_width: SimDuration::from_nanos(ns),
            },
            WireJitter::Normal(ns) => Self::Normal {
                sigma: SimDuration::from_nanos(ns),
            },
        }
    }
}

/// A route change, by the sending neuron's index (its route).
#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub(crate) enum RouteChange {
    /// Add an edge to `post`, with this delay and receiver index.
    Connect { post: u32, delay_ns: u64, edge: u32 },
    /// Remove the edge to `post` with this receiver index.
    Prune { post: u32, edge: u32 },
}

/// The version of what the coordinator and the nodes say to each other, and of what each does itself (a node that
/// leaves an input's events to another, which leaves them to it, would run without them): raise it with any change to
/// either. Nodes of different versions refuse to work together.
const PROTOCOL: u32 = 32;

/// The clock the nodes follow: the coordinator's in a best-effort run, none in lockstep.
#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub(crate) struct ClockOrder {
    /// Goes up whenever the clock jumps, or whoever is at the controls changes it: what a node reported before says
    /// nothing about how far behind this clock it is. (And the coordinator says it both when a run starts and, over the
    /// mesh, whenever it changes, and the two can overtake each other: an order from an earlier run doesn't count.)
    moves: u64,
    schedule: ClockSchedule,
    /// The clock is slowed down when a node can't keep up.
    auto_slowdown: bool,
}

/// A node's clock, and the last [`ClockOrder`] it follows.
pub(crate) struct Follower {
    clock: ClockHandle,
    moves: Mutex<u64>,
}

impl Follower {
    pub(crate) fn new(clock: ClockHandle) -> Arc<Self> {
        Arc::new(Self {
            clock,
            moves: Mutex::new(0),
        })
    }

    pub(crate) fn follow(&self, order: &ClockOrder) {
        let mut moves = lock(&self.moves);
        if order.moves < *moves {
            return; // overtaken by a later one
        }
        *moves = order.moves;
        if self.clock.auto_slowdown() != order.auto_slowdown {
            self.clock.set_auto_slowdown(order.auto_slowdown);
        }
        self.clock.follow(order.schedule);
    }

    /// How the node's run is doing, and by which order.
    fn headway(&self) -> (u64, Option<Headway>) {
        let moves = lock(&self.moves);
        (*moves, self.clock.headway())
    }
}

#[derive(Serialize, Deserialize, Debug)]
enum Request {
    /// Open a listener for the node mesh; reply with its address. The coordinator's [`PROTOCOL`].
    Prepare {
        protocol: u32,
    },
    /// Build the network as node `node` and connect to the other nodes.
    Build {
        cluster: u64,
        node: u32,
        mesh: Vec<SocketAddr>,
        /// How many shards and partitions each node runs.
        shards_per_node: Vec<u32>,
        partitions_per_node: Vec<u32>,
        description: Box<NetworkDescription>,
        seed: u64,
        min_delay_ns: u64,
        /// The shortest delay between nodes ([`crate::Session::set_node_delay`]).
        node_delay_ns: u64,
        jitter: WireJitter,
        record_weights: bool,
        /// [`BuildSettings::time_step`].
        time_step_ns: Option<u64>,
        /// The description's node names, and which node each is (`main` is 0).
        node_names: Vec<(String, u32)>,
    },
    /// Add a synthetic input starting at `start_ns` (every node spawns it, and drives its own neurons with it).
    AddInput {
        input: InputSpec,
        start_ns: u64,
    },
    /// Run until `end_ns`, following the coordinator's windows.
    Run {
        end_ns: u64,
        /// Every window waits for every node (exact); otherwise follow `clock` (best effort).
        lockstep: bool,
        clock: ClockOrder,
        wanted: Wanted,
        /// The run is recorded: the node writes its neurons' events to its own disk.
        record: bool,
    },
    Observe {
        neurons: Vec<u32>,
        on: bool,
    },
    Query {
        neuron: u32,
    },
    AddSynapse {
        pre: u32,
        post: u32,
        weight: f32,
        inhibitory: Option<bool>,
        learning: Option<String>,
        last_ns: u64,
    },
    PruneSynapse {
        pre: u32,
        post: u32,
    },
    ChangeRoute {
        pre: u32,
        change: RouteChange,
    },
    /// The neuron now sends along its route (it gained its first connection).
    SetOut {
        pre: u32,
    },
    /// The synapses of those of these neurons that the node has, as they are now.
    Synapses(Range<u32>),
    /// How many synapses the node's neurons have now.
    SynapseCount,
    /// After a recorded run: the size of each table of the node's part of the recording ([`Response::Recorded`]; just
    /// [`Response::Ok`] while the node is still writing them).
    Recorded,
    /// The next bytes of one of them, at most so many.
    Read {
        table: EventTable,
        from: u64,
        most: u32,
    },
    /// The coordinator has the node's part of the recording: delete it.
    Collected,
    /// Save the node's part of the run's state, in a file of its own (see [`crate::pieces`]). Reply with how long it is
    /// ([`Response::Saved`]).
    SaveState,
    /// During a run: have its part saved like that when the coordinator has every node save theirs. Reply once that's
    /// arranged, or with [`Response::NoRun`].
    JoinSave,
    /// They have: reply with how long the file is ([`Response::Saved`]) and how much of the recording was there then, or
    /// [`Response::NoRun`] if the run ended first.
    StateSaved,
    /// The next bytes of that file, at most so many.
    ReadState {
        from: u64,
        most: u32,
    },
    /// The coordinator has it: delete it.
    StateCollected,
    /// The next bytes of the file with the node's part of a saved run's state (or its first).
    WriteState {
        first: bool,
        bytes: Vec<u8>,
    },
    /// That was all of it: restore it, and delete the file.
    RestoreState,
    /// Every node has restored its part: tell the others where their neurons' routes lead, as after a build.
    TellRoutes,
    /// Done: drop the network.
    Close,
    /// What the node's neurons add to an overview of the run.
    Overview(OverviewQuery),
    /// The node's neurons' spikes of a stretch of time one by one, if there are at most so many.
    Spikes {
        from: SimTime,
        until: SimTime,
        most: u64,
    },
    /// Answer at once: measures how long the way there and back takes.
    Ping,
    /// How many shards suit the node's machine (see [`tempo_runtime::fast_cores`]).
    Cores,
}

#[derive(Serialize, Deserialize, Debug)]
enum Response {
    Ok,
    /// The mesh listener's address, and the node's [`PROTOCOL`].
    Prepared(SocketAddr, u32),
    /// The network is built, with so many synapses on this node (those onto its neurons).
    Built {
        synapses: u64,
    },
    /// How many fast cores the node's machine has.
    Cores(u32),
    Snapshot(NeuronSnapshot),
    Counted(Counted),
    Spikes(SpikeList),
    Index(Option<u32>),
    Synapses(Vec<spikes_record::SynapseRow>),
    SynapseCount(u64),
    /// The recorded run started: where the node writes its part.
    Recording(String),
    /// The recorded tables, and their sizes in bytes.
    Recorded(Vec<(EventTable, u64)>),
    Bytes(Vec<u8>),
    /// The node's part of the run's state is in a file.
    Saved {
        /// How long it is.
        bytes: u64,
        /// If the run is recorded: how long the node's tables were at that moment, or why it can't tell.
        recorded: Option<Result<Lengths, String>>,
    },
    /// The node's run is over.
    NoRun,
    Err(String),
}

/// What a node agent says when it can't tell its answer.
const TOO_LONG: &str = "a message of more than 4 GB";

fn write_frame(stream: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    let len = u32::try_from(bytes.len()).map_err(|_| io::Error::other(TOO_LONG))?;
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(bytes)
}

fn read_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len)?;
    let mut buf = vec![0u8; u32::from_le_bytes(len) as usize];
    stream.read_exact(&mut buf)?;
    Ok(buf)
}

/// Reads a node agent's answer. Until it has one, it sends empty messages from time to time ([`AtWork`]).
fn read_answer(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    loop {
        let answer = read_frame(stream)?;
        if !answer.is_empty() {
            return Ok(answer);
        }
    }
}

/// While a node agent works on a request, which may take minutes: shows the coordinator that it's still there, and notices
/// if the coordinator no longer is.
struct AtWork {
    /// How often it shows that ([`SIGN_OF_LIFE`]).
    every: Duration,
    /// Since when, or when it was shown last. Nothing else is written to the coordinator meanwhile.
    since: Mutex<Option<Instant>>,
    hung_up: AtomicBool,
    ended: AtomicBool,
    /// The link to the other nodes, once it's built. It may lose the coordinator when this connection can't tell.
    link: Mutex<Option<StrictLink<SimMsg>>>,
}

impl AtWork {
    fn new(every: Duration) -> Self {
        Self {
            every,
            since: Mutex::default(),
            hung_up: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            link: Mutex::default(),
        }
    }

    fn begin(&self) {
        *lock(&self.since) = Some(Instant::now());
    }

    fn end(&self) {
        *lock(&self.since) = None;
    }

    /// Watches over the connection until it has ended.
    fn watch(&self, mut stream: TcpStream) {
        while !self.ended.load(Ordering::Acquire) {
            std::thread::sleep(self.every / 10);
            if lock(&self.link).as_ref().is_some_and(|link| link.lost() == Some(0)) {
                // (Whoever waits for its next request then knows, too.)
                self.hung_up.store(true, Ordering::Release);
                let _ = stream.shutdown(std::net::Shutdown::Both);
                return;
            }
            let mut since = lock(&self.since);
            let Some(shown) = &mut *since else { continue };
            // (It sends nothing while it waits: only the end of the connection could be read.)
            let gone = stream.set_read_timeout(Some(Duration::from_millis(1))).is_err()
                || matches!(stream.peek(&mut [0]), Ok(0))
                || stream.set_read_timeout(None).is_err();
            if gone || shown.elapsed() >= self.every && write_frame(&mut stream, &[]).is_err() {
                self.hung_up.store(true, Ordering::Release);
                return;
            }
            if shown.elapsed() >= self.every {
                *shown = Instant::now();
            }
        }
    }
}

/// Why a request failed. (The system calls running out of time something else, like "resource temporarily unavailable".)
fn what_happened(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => "it didn't answer in time".into(),
        _ => e.to_string(),
    }
}

/// What nodes send the coordinator over the mesh, after (and in order with) their spikes.
#[derive(Serialize, Deserialize, Debug)]
enum AppMsg {
    /// What the node's neurons add to a viewer's next frame.
    View(u64, Part),
    /// The node's run ended at this time; every event it emitted has been sent before this.
    RunEnded { now_ns: u64 },
    /// A system event (a warning or notice about the runtime) at this simulation time.
    System {
        at_ns: u64,
        event: tempo_runtime::SystemEvent,
    },
    /// How timely the events from each node have been: (events, late, max ns, p99 ns), per sending node.
    Arrivals(Vec<(u64, u64, u64, u64)>),
    /// How the node's shards spend their run: its wall time so far and how much of it each has waited, in ns.
    Activity {
        run_ns: u64,
        waited_ns: Vec<u64>,
        /// How many events each of its partitions had in the run.
        events: Vec<u64>,
        cores: usize,
    },
    /// How the node's best-effort run is doing against the clock ([`ClockOrder::moves`] says which); nothing when it has
    /// ended.
    Headway { moves: u64, headway: Option<Headway> },
    /// See [`ToNode::Made`].
    Made(Made),
}

/// What a node is sent over the mesh, by the coordinator but for the last (the clock and the stop only during a best-effort
/// run).
#[derive(Serialize, Deserialize, Debug)]
enum ToNode {
    /// The coordinator's clock changed (speed, pause, resume, step, or slowed down because a node was behind): follow it.
    Clock(ClockOrder),
    /// The run is stopped.
    Stop,
    /// This is wanted of its events now (in any mode).
    Wanted(Wanted),
    /// Once the sending node has built.
    Made(Made),
}

/// What a node tells another once it has built its part of the network.
#[derive(Serialize, Deserialize, Debug, Default)]
struct Made {
    /// The other node's neurons whose routes lead here, each with its shortest edge here (if none do, that).
    routes: Vec<(tempo_runtime::ActorId, SimDuration)>,
    /// Why this node's neurons can't be computed in steps, if that was asked for ([`Network::agree_on_steps`]).
    not_in_steps: Option<String>,
}

/// What the other nodes made. Each makes the connections onto its own neurons, so it is the others that know where the
/// routes of this node's neurons lead, and once built, each tells each other directly.
#[derive(Default)]
pub(crate) struct Reaches {
    /// From which node, and what it told.
    told: Mutex<Vec<(u32, Made)>>,
    changed: Condvar,
}

impl Reaches {
    fn add(&self, from: u32, made: Made) {
        lock(&self.told).push((from, made));
        self.changed.notify_all();
    }

    /// Tells every other node what this one made: where the routes of that node's neurons lead here. And why this node's
    /// neurons can't be computed in steps, if that was asked for.
    fn tell(link: &StrictLink<SimMsg>, rt: &spikes_network::Runtime, not_in_steps: Option<&String>) {
        for (node, routes) in (0u32..).zip(rt.reached_from_elsewhere()) {
            if node == link.node() {
                continue;
            }
            let made = Made {
                routes,
                not_in_steps: not_in_steps.cloned(),
            };
            let msg = if node == 0 {
                postcard::to_stdvec(&AppMsg::Made(made))
            } else {
                postcard::to_stdvec(&ToNode::Made(made))
            };
            link.send_app(node, msg.expect("encodes"));
        }
    }

    /// What the other nodes told, by node, once all of them have. (They may still be building.)
    fn told(&self, link: &StrictLink<SimMsg>, go_on: &dyn Fn() -> bool) -> Result<Vec<(u32, Made)>, SessionError> {
        let failed = |what: &str| SessionError::Invalid(format!("connecting the nodes: {what}"));
        let others = link.nodes() as usize - 1;
        let mut told = lock(&self.told);
        while told.len() < others {
            if let Some(failure) = link.failure() {
                return Err(failed(&failure));
            }
            if !go_on() {
                return Err(failed("the coordinator has given up"));
            }
            let wait = self.changed.wait_timeout(told, Duration::from_millis(100));
            told = wait.unwrap_or_else(|p| p.into_inner()).0;
        }
        told.sort_unstable_by_key(|&(from, _)| from);
        Ok(std::mem::take(&mut *told))
    }

    /// Notes what the other nodes told, after a build.
    pub(crate) fn note(
        &self,
        link: &StrictLink<SimMsg>,
        go_on: &dyn Fn() -> bool,
        rt: &mut spikes_network::Runtime,
        net: &mut Network,
    ) -> Result<(), SessionError> {
        let mut cant = None;
        for (from, made) in self.told(link, go_on)? {
            rt.add_route_nodes(from, &made.routes);
            cant = cant.or(made.not_in_steps);
        }
        net.agree_on_steps(rt, cant);
        Ok(())
    }

    /// Notes what the other nodes told, after each has restored its part of a saved run.
    fn note_routes(
        &self,
        link: &StrictLink<SimMsg>,
        go_on: &dyn Fn() -> bool,
        rt: &mut spikes_network::Runtime,
    ) -> Result<(), SessionError> {
        for (from, made) in self.told(link, go_on)? {
            rt.add_route_nodes(from, &made.routes);
        }
        Ok(())
    }
}

// ----- the coordinator's side -----

/// How a session's cluster is doing (see [`crate::Session::cluster_status`]).
#[derive(Clone, Debug)]
pub struct ClusterStatus {
    /// The node agents' addresses (nodes 1, 2, …; the coordinator is node 0).
    pub nodes: Vec<String>,
    /// The coordinator's link in the current (or last) run: traffic and waiting; failure.
    pub link: LinkStats,
    /// How timely events are on each link: (from node, to node, arrivals).
    pub links: Vec<(u32, u32, Arrivals)>,
    /// How busy each node's shards are in the current (or last) run, and how many events each of its partitions had,
    /// the coordinator first; the others' as they last reported (every half second, and at the run's end; none yet: no
    /// shards).
    pub activity: Vec<ActivityReading>,
    /// How far each node is behind the clock, in wall time, the coordinator first; the others' as they last reported.
    /// `None` when they don't follow it on their own: in lockstep, or not running.
    pub behind: Vec<Option<Duration>>,
    /// The current (or last) run kept every node in lockstep.
    pub lockstep: bool,
    /// The current (or last) run went as fast as possible from its start to its end, without a pause: its shards
    /// waited only for each other and for other nodes, never for the clock.
    pub flat_out: bool,
    /// The shortest delay between nodes it was built with ([`crate::Session::set_node_delay`]; zero: as described).
    pub node_delay: SimDuration,
    /// How many of the network's partitions (64, each expected to be about equal work) each node runs, the coordinator first.
    pub partitions: Vec<u32>,
    /// How much of the network's expected work is pinned to each node (0 to 1), whatever its share.
    pub pinned: Vec<f64>,
}

/// How a cluster's work is divided between its nodes (see [`crate::Session::set_split`]). By default each node gets an
/// equal share, on as many shards as the coordinator has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeSplit {
    /// Each node agent's shards, in the order the agents were given; empty: as many as the coordinator's.
    pub shards: Vec<usize>,
    /// Each node's share of the network, the coordinator's first: numbers relative to each other (3 and 1, or 75 and
    /// 25). Empty: equal shares.
    pub shares: Vec<f64>,
}

impl NodeSplit {
    /// Without this node agent: the others divide what it had.
    pub(crate) fn leave_out(&mut self, agent: usize) {
        if agent < self.shards.len() {
            self.shards.remove(agent);
        }
        if agent + 1 < self.shares.len() {
            self.shares.remove(agent + 1);
        }
    }

    /// Where node 0 of a cluster with these node agents runs what, with `shards` shards here.
    fn placement(&self, agents: &[NodeEntry], shards: usize) -> Result<tempo_runtime::NodePlacement, SessionError> {
        let invalid = |message: String| Err(SessionError::Invalid(message));
        let nodes = agents.len() + 1;
        if !self.shards.is_empty() && self.shards.len() != agents.len() {
            return invalid(format!(
                "{} shard counts for {} node agents",
                self.shards.len(),
                agents.len()
            ));
        }
        if !self.shares.is_empty() && self.shares.len() != nodes {
            return invalid(format!(
                "{} shares for {nodes} nodes (this machine's comes first)",
                self.shares.len()
            ));
        }
        if self.shares.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
            return invalid("every node's share must be above 0: leave a node out instead".into());
        }
        if !self.shares.iter().sum::<f64>().is_finite() {
            return invalid("the nodes' shares are too large to add up".into());
        }
        let partitions = SHARES;
        let mut shards_per_node = vec![shards];
        if self.shards.is_empty() {
            shards_per_node.resize(nodes, shards);
        } else {
            shards_per_node.extend(&self.shards);
        }
        let placement = tempo_runtime::NodePlacement {
            node: 0,
            shards_per_node,
            partitions_per_node: if self.shares.is_empty() {
                Vec::new()
            } else {
                tempo_runtime::share_out(&self.shares, partitions)
            },
        };
        for (k, &shards) in placement.shards_per_node.iter().enumerate() {
            let (first, end) = placement.partitions_of(k as u32, partitions);
            let count = (end - first) as usize;
            let node = match k {
                0 => "this machine",
                _ => agents[k - 1].0.as_deref().unwrap_or(&agents[k - 1].1),
            };
            if shards == 0 {
                return invalid(format!("{node} needs at least one shard"));
            }
            if count < shards {
                return invalid(format!(
                    "{node} gets {count} of the network's {partitions} partitions, too few for its {shards} shards: \
                     give it a larger share or fewer shards"
                ));
            }
        }
        Ok(placement)
    }
}

/// A network is divided among machines in so many shares, of about the same work: of one [placed by
/// area](spikes_dna::Placement::ByArea), each is several of its partitions.
const SHARES: u32 = spikes_network::LEAST_PARTITIONS;

/// `placement`, which divides [`SHARES`], as one of the network's partitions.
pub(crate) fn in_partitions(
    placement: &tempo_runtime::NodePlacement,
    description: &NetworkDescription,
) -> tempo_runtime::NodePlacement {
    let each = spikes_network::partitions(description) / SHARES;
    let counts = (0..placement.nodes()).map(|k| placement.partitions_of(k, SHARES));
    tempo_runtime::NodePlacement {
        partitions_per_node: counts.map(|(first, end)| each * (end - first)).collect(),
        ..placement.clone()
    }
}

/// How busy this machine's shards are, with the events of each of its [`SHARES`] together.
pub(crate) struct Activity {
    of: tempo_runtime::Activity,
    /// How many partitions make a share.
    each: usize,
}

impl Activity {
    pub(crate) fn of(rt: &spikes_network::Runtime) -> Self {
        Self {
            of: rt.activity(),
            each: (rt.partitions() / SHARES) as usize,
        }
    }

    fn read(&self) -> ActivityReading {
        let mut now = self.of.read();
        now.events = now.events.chunks(self.each).map(|some| some.iter().sum()).collect();
        now
    }
}

/// Whether `placement`, from a build request, is one for a cluster of `nodes` nodes that this node can build.
fn check_placement(placement: &tempo_runtime::NodePlacement, nodes: usize) -> Result<(), SessionError> {
    let partitions = SHARES;
    let counts = &placement.partitions_per_node;
    let total = counts.iter().try_fold(0u32, |sum, &count| sum.checked_add(count));
    let fits = placement.shards_per_node.len() == nodes
        && (1..nodes).contains(&(placement.node as usize))
        && (counts.is_empty() || counts.len() == nodes && total == Some(partitions))
        && placement.shards_per_node.iter().enumerate().all(|(k, &shards)| {
            let (first, end) = placement.partitions_of(k as u32, partitions);
            (1..=crate::session::MAX_SHARDS.min((end - first) as usize)).contains(&shards)
        });
    if fits {
        Ok(())
    } else {
        Err(SessionError::Invalid(format!(
            "a division that can't be built: {placement:?}"
        )))
    }
}

/// A connection to one node agent.
struct NodeClient {
    address: String,
    /// The name it was given, if any.
    name: Option<String>,
    stream: Mutex<TcpStream>,
    /// The same, to hang up while someone waits for an answer.
    line: TcpStream,
}

impl NodeClient {
    fn connect(address: &str) -> Result<Self, SessionError> {
        Self::connect_within(address, Duration::from_secs(5), REQUEST_TIMEOUT)
    }

    /// `connect`: how long that may take; `answer`: how long each answer may.
    fn connect_within(address: &str, connect: Duration, answer: Duration) -> Result<Self, SessionError> {
        let unreachable = |e: &dyn std::fmt::Display| SessionError::Invalid(format!("node {address}: {e}"));
        let addr = address
            .to_socket_addrs()
            .map_err(|e| unreachable(&e))?
            .next()
            .ok_or_else(|| unreachable(&"no address"))?;
        let stream = TcpStream::connect_timeout(&addr, connect).map_err(|e| unreachable(&e))?;
        stream.set_nodelay(true).map_err(|e| unreachable(&e))?;
        stream.set_read_timeout(Some(answer)).map_err(|e| unreachable(&e))?;
        Ok(Self {
            address: address.to_string(),
            name: None,
            line: stream.try_clone().map_err(|e| unreachable(&e))?,
            stream: Mutex::new(stream),
        })
    }

    fn local_ip(&self) -> Option<IpAddr> {
        lock(&self.stream).local_addr().ok().map(|a| a.ip())
    }

    fn call(&self, request: &Request) -> Result<Response, SessionError> {
        self.exchange(&mut lock(&self.stream), request)
    }

    /// Like [`Self::call`], with a time limit of its own for the answer. (After one that didn't come in time, the node
    /// can't be asked anything else.)
    fn call_within(&self, request: &Request, answer: Duration) -> Result<Response, SessionError> {
        let failed = |e: io::Error| SessionError::Invalid(format!("node {}: {e}", self.address));
        let mut stream = lock(&self.stream);
        let usual = stream.read_timeout().map_err(failed)?;
        stream.set_read_timeout(Some(answer)).map_err(failed)?;
        let response = self.exchange(&mut stream, request)?;
        stream.set_read_timeout(usual).map_err(failed)?;
        Ok(response)
    }

    fn exchange(&self, stream: &mut TcpStream, request: &Request) -> Result<Response, SessionError> {
        let failed = |e: &dyn std::fmt::Display| SessionError::Invalid(format!("node {}: {e}", self.address));
        let bytes = postcard::to_stdvec(request).map_err(|e| failed(&e))?;
        write_frame(stream, &bytes).map_err(|e| failed(&e))?;
        let reply = read_answer(stream).map_err(|e| failed(&what_happened(&e)))?;
        match postcard::from_bytes(&reply).map_err(|e| failed(&e))? {
            Response::Err(message) => Err(failed(&message)),
            response => Ok(response),
        }
    }

    /// Asks the node to get ready. (A version that didn't check answers with something unreadable, or hangs up.)
    fn prepare(&self) -> Result<Response, SessionError> {
        let request = postcard::to_stdvec(&Request::Prepare { protocol: PROTOCOL }).expect("encodes");
        let mut stream = lock(&self.stream);
        let reply = write_frame(&mut stream, &request)
            .and_then(|()| read_answer(&mut stream))
            .map_err(|e| SessionError::Invalid(format!("node {}: {}", self.address, what_happened(&e))))?;
        match postcard::from_bytes(&reply) {
            Ok(Response::Err(message)) => Err(SessionError::Invalid(format!("node {}: {message}", self.address))),
            Ok(response) => Ok(response),
            Err(_) => Err(self.other_version()),
        }
    }

    fn other_version(&self) -> SessionError {
        SessionError::Invalid(format!(
            "node {} runs another version of spikes: install the same version on every machine",
            self.address
        ))
    }

    fn ok(&self, request: &Request) -> Result<(), SessionError> {
        self.call(request).map(|_| ())
    }

    /// What to call the machine.
    fn called(&self) -> String {
        match &self.name {
            Some(name) => format!("{name} ({})", self.address),
            None => self.address.clone(),
        }
    }

    /// Ends the session on the node: if it's still busy with something, by hanging up. After a failure it isn't given long to
    /// say goodbye.
    fn leave(&self, failed: bool) {
        if let Ok(mut stream) = self.stream.try_lock() {
            if failed {
                let _ = stream.set_read_timeout(Some(FAILED_RUN_PATIENCE));
            }
            let _ = self.exchange(&mut stream, &Request::Close);
        } else {
            self.hang_up();
        }
    }

    fn hang_up(&self) {
        let _ = self.line.shutdown(std::net::Shutdown::Both);
    }
}

/// What checking a node agent found (see [`check_node`]): how long a message to it and its answer took, and its cores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeCheck {
    /// On average: what each check-in of a run in lockstep takes at least.
    pub average: Duration,
    /// The slowest.
    pub slowest: Duration,
    /// Each one, in order.
    pub times: Vec<Duration>,
    /// How many shards suit its machine: its fast cores (see [`tempo_runtime::fast_cores`]).
    pub cores: u32,
}

/// How long a node agent has to answer when it's only asked whether it's there.
const PATIENCE: Duration = Duration::from_secs(2);

/// A connection to a node agent (`host:port`, or `name=host:port`) that answers and runs this version of spikes.
fn reach(node: &str) -> Result<NodeClient, SessionError> {
    let (_, address) = &node_entries(&[node.to_string()])[0];
    let client = NodeClient::connect_within(address, PATIENCE, PATIENCE)?;
    if !matches!(client.prepare()?, Response::Prepared(_, PROTOCOL)) {
        return Err(client.other_version());
    }
    Ok(client)
}

/// Whether a node agent (`host:port`, or `name=host:port`) answers and runs this version of spikes; if not, why.
pub(crate) fn answers(node: &str) -> Result<(), String> {
    let (_, address) = &node_entries(&[node.to_string()])[0];
    reach(node).map(drop).map_err(|e| {
        let why = e.to_string();
        // (Which node it is, the caller knows.)
        why.strip_prefix(&format!("node {address}: "))
            .unwrap_or(&why)
            .to_string()
    })
}

/// Checks that a node agent (`host:port`, or `name=host:port`) answers and runs this version of spikes, asks how many
/// cores it has, and measures the network to it. Takes up to 2 s (200 messages, if they take less), or a few
/// seconds if there's no answer.
pub fn check_node(node: &str) -> Result<NodeCheck, SessionError> {
    let client = reach(node)?;
    let Response::Cores(cores) = client.call(&Request::Cores)? else {
        return Err(client.other_version());
    };
    let ping = || {
        let started = Instant::now();
        client.ok(&Request::Ping).map(|()| started.elapsed())
    };
    ping()?; // (The first can take longer.)
    // Back to back, as in a run, so that a wireless network doesn't go to sleep in between.
    let started = Instant::now();
    let mut took = Vec::new();
    while took.len() < 5 || (took.len() < 200 && started.elapsed() < Duration::from_secs(2)) {
        took.push(ping()?);
    }
    Ok(NodeCheck {
        average: took.iter().sum::<Duration>() / took.len() as u32,
        slowest: took.iter().copied().max().unwrap_or_default(),
        times: took,
        cores,
    })
}

/// A coordinator's view of its cluster.
pub(crate) struct Coordinator {
    clients: Vec<NodeClient>,
    pub(crate) link: StrictLink<SimMsg>,
    reaches: Arc<Reaches>,
    /// The node of each neuron (by index).
    owners: Mutex<Option<(NeuronIds, Homes)>>,
    /// Each node's last reported run end (index = node; the coordinator's own entry is unused).
    ended: Mutex<Vec<Option<SimTime>>>,
    /// Each node's latest report of how timely the events it receives are, per sending node.
    arrivals: Mutex<Vec<Vec<Arrivals>>>,
    /// The coordinator's own shards' activity (once the runtime exists), and each node's latest report of its own.
    here: OnceLock<Activity>,
    activity: Mutex<Vec<ActivityReading>>,
    /// Best effort: each node's latest report of how it is doing against the clock, and by which order.
    headways: Mutex<Vec<(u64, Option<Headway>)>>,
    /// The number of the latest order to follow the clock ([`ClockOrder::moves`]). Held while sending one, so that the
    /// last one the nodes get is the latest.
    moves: Mutex<u64>,
    /// Changes when a best-effort run starts (its clock is adjusted from then on, see [`Self::keep_together`]) and
    /// whenever a run ends.
    paced: AtomicU64,
    /// The current (or last) run waits for every node at every window.
    lockstep: AtomicBool,
    /// See [`ClusterStatus::flat_out`].
    flat_out: AtomicBool,
    /// The link's traffic and waiting when the current (or last) run started.
    before: Mutex<LinkStats>,
    /// The shortest delay between nodes.
    node_delay: SimDuration,
    /// How many partitions each node runs, and how much of the expected work is pinned to it.
    partitions: Vec<u32>,
    pinned: Vec<f64>,
    /// What is wanted of the nodes' events.
    wanted: Mutex<Wanted>,
    /// What there is of the other nodes' parts of the recording, during a recorded run.
    recording: Mutex<Option<Recording>>,
    ended_changed: Condvar,
    closed: AtomicBool,
}

/// The other nodes' parts of a recording.
struct Recording {
    /// Where each node writes its own.
    places: Vec<String>,
    /// What's here of them.
    copies: Parts,
}

/// A save of the run that goes on, on all nodes.
pub(crate) struct Together {
    pub(crate) at: Moment,
    /// If it's recorded: what is here now of what the other nodes had recorded until then. (None if there's no recording.)
    pub(crate) parts: Result<Vec<parts::Part>, String>,
}

impl std::fmt::Debug for Coordinator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Coordinator")
            .field("nodes", &self.clients.iter().map(|c| &c.address).collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Connects a node's link to the rest of the cluster, and tells the others what this node made (see [`Reaches`]). Blocks until every node has connected; the coordinator's, until every node has built, and returns how many
/// synapses each made, in node order.
pub(crate) type MeshConnect =
    Box<dyn FnOnce(&StrictLink<SimMsg>, &spikes_network::Runtime, &Network) -> Result<Vec<u64>, SessionError> + Send>;

/// A synapse to add on another node (see [`Coordinator::add_synapse`]).
pub(crate) struct NewSynapse<'a> {
    pub(crate) pre: u32,
    pub(crate) post: u32,
    pub(crate) weight: f32,
    pub(crate) inhibitory: Option<bool>,
    pub(crate) learning: Option<&'a str>,
    pub(crate) last: SimTime,
}

/// What a session needs to build as a node of a cluster.
pub(crate) struct NodeSetup {
    pub(crate) placement: tempo_runtime::NodePlacement,
    /// The description's node names, and which node each is (`main`, the coordinator, is 0).
    pub(crate) node_names: std::collections::HashMap<String, u32>,
    pub(crate) node_delay: SimDuration,
    pub(crate) link: StrictLink<SimMsg>,
    pub(crate) reaches: Arc<Reaches>,
    /// Whether it still makes sense to wait for the other nodes.
    pub(crate) go_on: Box<dyn Fn() -> bool>,
    /// Connects the mesh once the runtime is built.
    pub(crate) connect: MeshConnect,
}

/// What runs where on a cluster to be built.
pub(crate) struct ClusterPlan {
    agents: Vec<NodeEntry>,
    placement: tempo_runtime::NodePlacement,
    node_names: std::collections::HashMap<String, u32>,
}

impl ClusterPlan {
    /// The plan for `nodes`, divided by `split`, with `shards` shards here. Refuses what can't be built, before
    /// anything is connected.
    pub(crate) fn new(
        nodes: &[String],
        split: &NodeSplit,
        description: &NetworkDescription,
        shards: usize,
    ) -> Result<Self, SessionError> {
        let entries = node_entries(nodes);
        let placement = split.placement(&entries, shards)?;
        // Node names: `main` is the coordinator, a named entry is its node (in the order given).
        let mut node_names: std::collections::HashMap<String, u32> =
            std::collections::HashMap::from([("main".into(), 0)]);
        for (k, (name, _)) in entries.iter().enumerate() {
            if let Some(name) = name
                && node_names.insert(name.clone(), k as u32 + 1).is_some()
            {
                return Err(SessionError::Invalid(format!("node '{name}' is named twice")));
            }
        }
        // Every node the description pins neurons to must be one of them.
        let mut pinned = Vec::new();
        if description.pins_any() {
            pinned = description.pinned_nodes();
        }
        for name in &description.nodes {
            let pinned = pinned.iter().any(|n| n.as_ref() == Some(name));
            if pinned && !node_names.contains_key(name) {
                return Err(SessionError::Invalid(format!(
                    "the network pins neurons to node '{name}': give one of the node agents that name in \
                     Settings › Cluster ({name}=host:port in the API)"
                )));
            }
        }
        Ok(Self {
            agents: entries,
            placement,
            node_names,
        })
    }
}

impl Coordinator {
    /// Connects to the node agents and asks them to build (in the background; [`NodeSetup::connect`] waits for
    /// them). The coordinator is node 0.
    pub(crate) fn start(
        plan: ClusterPlan,
        node_delay: SimDuration,
        description: &NetworkDescription,
        settings: &BuildSettings,
    ) -> Result<(Arc<Self>, NodeSetup), SessionError> {
        let ClusterPlan {
            agents,
            placement,
            node_names,
        } = plan;
        let clients = agents
            .iter()
            .map(|(name, address)| {
                let name = name.clone();
                NodeClient::connect(address).map(|client| NodeClient { name, ..client })
            })
            .collect::<Result<Vec<_>, _>>()?;
        // The mesh listens on the address the node agents reach us from.
        let ip = clients
            .first()
            .and_then(NodeClient::local_ip)
            .unwrap_or(IpAddr::from([127, 0, 0, 1]));
        let listener = TcpListener::bind((ip, 0)).map_err(|e| SessionError::Invalid(format!("mesh listener: {e}")))?;
        let mut mesh = vec![
            listener
                .local_addr()
                .map_err(|e| SessionError::Invalid(e.to_string()))?,
        ];
        for client in &clients {
            match client.prepare()? {
                Response::Prepared(addr, PROTOCOL) => mesh.push(addr),
                Response::Prepared(..) => return Err(client.other_version()),
                other => return Err(SessionError::Invalid(format!("node {}: {other:?}", client.address))),
            }
        }
        let n = mesh.len() as u32;
        let cluster: u64 = rand::random();
        let link = StrictLink::new(
            0,
            n,
            settings.shards,
            vec![field_codec::<spikes_network::ModulatorField>()],
        );
        let coordinator = Arc::new(Self {
            clients,
            link: link.clone(),
            reaches: Arc::default(),
            owners: Mutex::new(None),
            ended: Mutex::new(vec![None; n as usize]),
            arrivals: Mutex::new(vec![Vec::new(); n as usize]),
            here: OnceLock::new(),
            activity: Mutex::new(vec![ActivityReading::default(); n as usize]),
            headways: Mutex::new(vec![(0, None); n as usize]),
            moves: Mutex::default(),
            paced: AtomicU64::new(0),
            lockstep: AtomicBool::new(true),
            flat_out: AtomicBool::new(false),
            before: Mutex::default(),
            node_delay,
            partitions: (0..n)
                .map(|k| placement.partitions_of(k, SHARES))
                .map(|(first, end)| end - first)
                .collect(),
            pinned: spikes_network::pinned_work(description, &node_names, n as usize),
            wanted: Mutex::default(),
            recording: Mutex::default(),
            ended_changed: Condvar::new(),
            closed: AtomicBool::new(false),
        });

        // Ask every node to build; their replies come once they've connected to the mesh.
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        for (i, _) in coordinator.clients.iter().enumerate() {
            let coordinator = Arc::clone(&coordinator);
            let request = Request::Build {
                cluster,
                node: i as u32 + 1,
                mesh: mesh.clone(),
                shards_per_node: placement.shards_per_node.iter().map(|&s| s as u32).collect(),
                partitions_per_node: placement.partitions_per_node.clone(),
                description: Box::new(description.clone()),
                seed: settings.seed,
                min_delay_ns: settings.min_delay.as_nanos(),
                node_delay_ns: node_delay.as_nanos(),
                jitter: settings.jitter.into(),
                record_weights: settings.record_weights,
                time_step_ns: settings.time_step.map(SimDuration::as_nanos),
                node_names: node_names.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            };
            let done_tx = done_tx.clone();
            std::thread::spawn(move || {
                let _ = done_tx.send((i, coordinator.clients[i].call(&request)));
            });
        }
        drop(done_tx);
        let mesh_for_connect = mesh.clone();
        let setup = NodeSetup {
            placement,
            node_names,
            node_delay,
            link,
            reaches: Arc::clone(&coordinator.reaches),
            // (Once all are connected, it hears of any that fails.)
            go_on: Box::new(|| true),
            connect: Box::new(move |link, rt, net| {
                // A node that failed to build never connects.
                let first_error = std::cell::RefCell::new(None);
                let go_on = || {
                    let failed = done_rx.try_iter().find_map(|(_, result)| result.err());
                    let mut first = first_error.borrow_mut();
                    *first = first.take().or(failed);
                    first.is_none()
                };
                let sink = link.sink();
                let transport =
                    TcpTransport::connect(0, &listener, &mesh_for_connect, cluster, sink, MESH_TIMEOUT, &go_on);
                let transport = match (transport, first_error.into_inner()) {
                    (_, Some(e)) => return Err(e),
                    (Err(e), None) => return Err(SessionError::Invalid(format!("connecting the nodes: {e}"))),
                    (Ok(t), None) => t,
                };
                link.attach(Arc::new(transport));
                Reaches::tell(link, rt, net.not_in_steps.as_ref());
                let mut made = vec![0; link.nodes() as usize - 1];
                for (i, result) in done_rx.iter() {
                    match result? {
                        Response::Built { synapses } => made[i] = synapses,
                        other => return Err(SessionError::Invalid(format!("unexpected reply {other:?}"))),
                    }
                }
                Ok(made)
            }),
        };
        Ok((coordinator, setup))
    }

    /// Takes in the other nodes' events and run ends. Call once the runtime exists.
    pub(crate) fn listen(self: &Arc<Self>, rt: &spikes_network::Runtime, hub: &Arc<Hub>) {
        let system = rt.system_publisher();
        let _ = self.here.set(Activity::of(rt));
        let (weak, hub) = (Arc::downgrade(self), Arc::downgrade(hub));
        self.link.on_app(Arc::new(move |from, bytes| {
            let Some(me) = weak.upgrade() else { return };
            match postcard::from_bytes::<AppMsg>(bytes) {
                Ok(AppMsg::View(viewer, part)) => {
                    if let Some(hub) = hub.upgrade() {
                        hub.part(viewer, part);
                    }
                }
                Ok(AppMsg::System { at_ns, event }) => system.publish(SimTime::from_nanos(at_ns), event),
                Ok(AppMsg::Arrivals(list)) => {
                    if let Some(slot) = lock(&me.arrivals).get_mut(from as usize) {
                        *slot = list
                            .into_iter()
                            .map(|(events, late, max, p99)| Arrivals {
                                events,
                                late,
                                max_late: Duration::from_nanos(max),
                                p99_late: Duration::from_nanos(p99),
                            })
                            .collect();
                    }
                }
                Ok(AppMsg::Activity {
                    run_ns,
                    waited_ns,
                    events,
                    cores,
                }) => {
                    if let Some(slot) = lock(&me.activity).get_mut(from as usize) {
                        *slot = ActivityReading {
                            run: Duration::from_nanos(run_ns),
                            waited: waited_ns.into_iter().map(Duration::from_nanos).collect(),
                            events,
                            cores,
                        };
                    }
                }
                Ok(AppMsg::Headway { moves, headway }) => {
                    if let Some(slot) = lock(&me.headways).get_mut(from as usize) {
                        *slot = (moves, headway);
                    }
                }
                Ok(AppMsg::RunEnded { now_ns }) => {
                    if let Some(slot) = lock(&me.headways).get_mut(from as usize) {
                        slot.1 = None;
                    }
                    if let Some(slot) = lock(&me.ended).get_mut(from as usize) {
                        *slot = Some(SimTime::from_nanos(now_ns));
                    }
                    me.ended_changed.notify_all();
                }
                Ok(AppMsg::Made(made)) => me.reaches.add(from, made),
                Err(_) => {}
            }
        }));
    }

    /// Records which node has each neuron.
    pub(crate) fn set_owners(&self, neurons: NeuronIds, homes: Homes) {
        *lock(&self.owners) = Some((neurons, homes));
    }

    /// The node agent for a neuron, if it lives on another node.
    pub(crate) fn owner(&self, neuron: u32) -> Option<usize> {
        let owners = lock(&self.owners);
        let (neurons, homes) = owners.as_ref()?;
        let (node, _) = homes.of(neurons.get(neuron)?)?;
        (node as usize).checked_sub(1)
    }

    fn each(&self, request: &Request) -> Result<(), SessionError> {
        self.clients.iter().try_for_each(|c| c.ok(request))
    }

    /// Every node runs until `end`: in lockstep with the coordinator's windows, or (best effort) following
    /// `clock`, the coordinator's. If the run is recorded (in the directory `record`, which has some parts from before
    /// already), every node records its part.
    pub(crate) fn run(
        self: &Arc<Self>,
        end: SimTime,
        lockstep: bool,
        clock: Option<&ClockHandle>,
        record: Option<(&Path, Vec<parts::Part>)>,
    ) -> Result<(), SessionError> {
        lock(&self.ended).iter_mut().for_each(|e| *e = None);
        lock(&self.activity).fill(ActivityReading::default());
        lock(&self.headways).fill((0, None));
        *lock(&self.before) = self.link.stats();
        self.lockstep.store(lockstep, Ordering::Release);
        self.link.set_lockstep(lockstep);
        let order = {
            let mut moves = lock(&self.moves);
            *moves += 1;
            ClockOrder {
                moves: *moves,
                schedule: clock.map_or(ClockSchedule::Unpaced, ClockHandle::schedule),
                auto_slowdown: clock.is_some_and(ClockHandle::auto_slowdown),
            }
        };
        let request = Request::Run {
            end_ns: end.as_nanos(),
            lockstep,
            clock: order,
            wanted: lock(&self.wanted).clone(),
            record: record.is_some(),
        };
        let mut places = Vec::new();
        for client in &self.clients {
            if let Response::Recording(place) = client.call(&request)? {
                places.push(format!("{place} on {}", client.address));
            }
        }
        *lock(&self.recording) = match record {
            Some((dir, earlier)) => {
                note_missing(dir, &places).map_err(|e| SessionError::Record(e.to_string()))?;
                let copies = Parts::new(dir, earlier, places.len());
                Some(Recording { places, copies })
            }
            None => None,
        };
        self.watch(true);
        match clock {
            Some(clock) => self.keep_together(clock.clone()),
            None => Ok(()),
        }
    }

    /// During a best-effort run: slows the clock down when a node can't keep up with it, if it has auto slowdown on, and
    /// speeds it up again when they all can.
    fn keep_together(self: &Arc<Self>, clock: ClockHandle) -> Result<(), SessionError> {
        let run = self.paced.fetch_add(1, Ordering::AcqRel) + 1;
        let weak = Arc::downgrade(self);
        std::thread::Builder::new()
            .name("spikes-pace".into())
            .spawn(move || {
                while let Some(me) = weak.upgrade().filter(|me| me.paced.load(Ordering::Acquire) == run) {
                    me.adjust(&clock);
                    drop(me);
                    std::thread::sleep(PACE_EVERY);
                }
            })
            .map(|_| ())
            .map_err(|e| SessionError::Invalid(format!("couldn't start the pace thread: {e}")))
    }

    fn adjust(&self, clock: &ClockHandle) {
        clock.measure_pace();
        let mut moves = lock(&self.moves);
        let Some((set, now)) = clock.speeds() else { return };
        let change = if clock.auto_slowdown() {
            let own = clock.headway().map(|h| (Some(h.behind), h.speed));
            let nodes: Vec<(Option<Duration>, f64)> = own
                .into_iter()
                .chain(
                    lock(&self.headways)
                        .iter()
                        .filter_map(|(by, h)| h.map(|h| ((*by == *moves).then_some(h.behind), h.speed))),
                )
                .collect();
            steer(set, now, nodes.into_iter())
        } else {
            // Switched off while it was slowed down.
            (now < set).then_some(Steer {
                back: SimDuration::ZERO,
                speed: set,
            })
        };
        if let Some(change) = change
            && clock.govern(change.back, change.speed)
        {
            *moves += u64::from(change.back > SimDuration::ZERO);
            self.order(*moves, clock);
        }
    }

    /// The run has ended everywhere.
    pub(crate) fn run_ended(&self) {
        self.paced.fetch_add(1, Ordering::AcqRel);
        self.watch(false);
    }

    /// Whether a node that falls silent is lost, and the run ends: while it goes on, but not while it's paused.
    pub(crate) fn watch(&self, on: bool) {
        self.link.watch(on);
    }

    /// Why the cluster failed, if it did. A machine that is lost isn't asked for anything any more.
    pub(crate) fn failure(&self) -> Option<String> {
        let failure = self.link.failure()?;
        Some(match self.lost() {
            Some(client) => {
                client.hang_up();
                format!("the machine {} is lost: {failure}", client.called())
            }
            None if self.link.lost().is_some() => format!("the other machines have lost this one: {failure}"),
            None => format!("the cluster failed: {failure}"),
        })
    }

    /// Something just went wrong with a node: why the cluster failed, if it did. (Its connections don't all break at the
    /// same instant.)
    pub(crate) fn failure_by_now(&self) -> Option<String> {
        let asked = Instant::now();
        loop {
            let failure = self.failure();
            if failure.is_some() || asked.elapsed() > Duration::from_millis(500) {
                return failure;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The node agent that was lost, if one was.
    fn lost(&self) -> Option<&NodeClient> {
        let node = self.link.lost()? as usize;
        self.clients.get(node.checked_sub(1)?)
    }

    /// How far each node is behind the clock (see [`ClusterStatus::behind`]).
    pub(crate) fn behind(&self, own: Option<Headway>) -> Vec<Option<Duration>> {
        let mut all: Vec<Option<Headway>> = lock(&self.headways).iter().map(|(_, h)| *h).collect();
        if let Some(first) = all.first_mut() {
            *first = own;
        }
        all.into_iter().map(|h| h.map(|h| h.behind)).collect()
    }

    /// Tells every node what is wanted of its events (but for its number), if that has changed.
    pub(crate) fn want(&self, new: Wanted) {
        let mut wanted = lock(&self.wanted);
        let seq = wanted.seq;
        if (Wanted { seq, ..new.clone() }) != *wanted {
            *wanted = Wanted { seq: seq + 1, ..new };
            self.to_nodes(&ToNode::Wanted(wanted.clone()));
        }
    }

    /// The coordinator's clock changed during a best-effort run: the nodes follow.
    pub(crate) fn clock_changed(&self, clock: &ClockHandle) {
        if !self.lockstep.load(Ordering::Acquire) {
            let mut moves = lock(&self.moves);
            *moves += 1;
            self.order(*moves, clock);
        }
    }

    fn order(&self, moves: u64, clock: &ClockHandle) {
        self.to_nodes(&ToNode::Clock(ClockOrder {
            moves,
            schedule: clock.schedule(),
            auto_slowdown: clock.auto_slowdown(),
        }));
    }

    /// A best-effort run is stopped: the nodes stop too (in lockstep they stop with the coordinator's windows).
    pub(crate) fn stop_nodes(&self) {
        if !self.lockstep.load(Ordering::Acquire) {
            self.to_nodes(&ToNode::Stop);
        }
    }

    fn to_nodes(&self, msg: &ToNode) {
        let bytes = postcard::to_stdvec(msg).expect("encodes");
        for node in 1..self.link.nodes() {
            self.link.send_app(node, bytes.clone());
        }
    }

    /// How timely events are on every link: (from, to, arrivals). The coordinator's own, and each node's latest
    /// report.
    pub(crate) fn links(&self) -> Vec<(u32, u32, Arrivals)> {
        let mut links = Vec::new();
        let own = self.link.stats().arrivals;
        let reported = lock(&self.arrivals).clone();
        for (to, arrivals) in std::iter::once(own).chain(reported.into_iter().skip(1)).enumerate() {
            for (from, a) in arrivals.into_iter().enumerate() {
                if from != to {
                    links.push((from as u32, to as u32, a));
                }
            }
        }
        links
    }

    /// How busy every node's shards are, the coordinator first.
    pub(crate) fn activity(&self) -> Vec<ActivityReading> {
        let mut all = lock(&self.activity).clone();
        if let (Some(own), Some(here)) = (all.first_mut(), self.here.get()) {
            *own = here.read();
        }
        all
    }

    /// Whether the current (or last) run is in lockstep.
    pub(crate) fn lockstep(&self) -> bool {
        self.lockstep.load(Ordering::Acquire)
    }

    /// Whether the run goes as fast as possible: said at its start, and no longer once it's paused or paced.
    pub(crate) fn set_flat_out(&self, flat_out: bool) {
        self.flat_out.store(flat_out, Ordering::Release);
    }

    /// See [`ClusterStatus::flat_out`].
    pub(crate) fn flat_out(&self) -> bool {
        self.flat_out.load(Ordering::Acquire)
    }

    /// See [`ClusterStatus::link`].
    pub(crate) fn traffic(&self) -> LinkStats {
        self.link.stats().since(&lock(&self.before))
    }

    /// The shortest delay between nodes it was built with.
    pub(crate) fn node_delay(&self) -> SimDuration {
        self.node_delay
    }

    /// Waits until every other node has reported its run's end (and so sent all its events). Returns the first
    /// node whose time differs from `at`, or a failure.
    pub(crate) fn wait_for_run_end(&self, at: SimTime) -> Result<(), SessionError> {
        let deadline = Instant::now() + RUN_END_TIMEOUT;
        let mut ended = lock(&self.ended);
        loop {
            if let Some(failure) = self.failure() {
                return Err(SessionError::Invalid(failure));
            }
            if ended.iter().skip(1).all(Option::is_some) {
                if !self.lockstep() {
                    return Ok(()); // best effort: each node stopped when its copy of the clock did
                }
                return match ended.iter().enumerate().skip(1).find(|(_, t)| **t != Some(at)) {
                    Some((node, t)) => Err(SessionError::Invalid(format!(
                        "node {node} ended its run at {t:?}, the coordinator at {at}"
                    ))),
                    None => Ok(()),
                };
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(SessionError::Invalid("the other nodes didn't finish the run".into()));
            }
            ended = self
                .ended_changed
                .wait_timeout(ended, (deadline - now).min(Duration::from_millis(50)))
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    /// Adds the nodes' parts to the recording of the run that has just ended (or `failed`), and tells `progress` how many
    /// bytes of how many have come (none of none while the nodes finish writing them). A node whose part doesn't come,
    /// because it's lost or `leave` is set, keeps it: the recording then has it as far as it's here already, and says where
    /// it is ([`note_missing`]).
    pub(crate) fn collect(
        &self,
        recording: &mut spikes_record::Stopped,
        failed: bool,
        leave: &AtomicBool,
        progress: &dyn Fn(u64, u64),
    ) -> Result<(), String> {
        let Some(Recording { places, copies }) = lock(&self.recording).take() else {
            return Ok(());
        };
        let give_up = failed.then(|| Instant::now() + FAILED_RUN_PATIENCE);
        let lost = self.link.lost();
        let sizes: Vec<_> = (1..)
            .zip(&self.clients)
            .map(|(node, client)| {
                if lost == Some(node) {
                    return Err(SessionError::Invalid(format!("{} is lost", client.called())));
                }
                recorded_tables(client, give_up, leave, progress).map(|told| parts::lengths(&told))
            })
            .collect();
        let known: u64 = (copies.now().iter().zip(&sizes))
            .filter(|(_, sizes)| sizes.is_ok())
            .map(|(part, _)| part.bytes())
            .sum();
        let total = sizes.iter().flatten().flatten().sum::<u64>().saturating_sub(known);
        let done = Cell::new(0);
        progress(0, total);
        let (mut missing, mut reasons) = (Vec::new(), Vec::new());
        for (((client, sizes), place), part) in self.clients.iter().zip(sizes).zip(places).zip(copies.now()) {
            let collected = sizes.and_then(|sizes| {
                let more = |bytes| {
                    done.set(done.get() + bytes);
                    progress(done.get(), total);
                };
                let rest = |table| RemoteTable::new(client, table, part.has(table)..sizes[table as usize], leave, more);
                recording
                    .add_part(|table| copies.read(part, table).chain(rest(table)))
                    .map_err(|e| SessionError::Record(e.to_string()))
            });
            let Err(e) = collected else {
                // (If it can't be deleted, it only takes space there.)
                let _ = client.ok(&Request::Collected);
                continue;
            };
            missing.push(place);
            reasons.push(e.to_string());
            if !part.is_empty()
                && let Err(e) = recording.add_part(|table| copies.read(part, table))
            {
                reasons.push(e.to_string());
            }
        }
        note_missing(recording.dir(), &missing).map_err(|e| e.to_string())?;
        if missing.is_empty() {
            return Ok(());
        }
        let after = (copies.until).map_or(String::new(), |until| format!(" after {} s", seconds(until)));
        Err(format!(
            "it lacks what these machines recorded{after}, which is still there: {} ({})",
            missing.join(", "),
            reasons.join("; ")
        ))
    }

    /// Has what the other nodes had recorded when the run was saved here as well: tables of these lengths. All that's here of
    /// their parts then.
    fn copy_recorded(
        &self,
        at: SimTime,
        lengths: Vec<Option<Result<Lengths, String>>>,
    ) -> Result<Vec<parts::Part>, String> {
        let mut recording = lock(&self.recording);
        let Some(Recording { copies, .. }) = &mut *recording else {
            return Ok(Vec::new());
        };
        for (node, (client, lengths)) in self.clients.iter().zip(lengths).enumerate() {
            let lengths = lengths.ok_or("the run ended")??;
            copies
                .add(node, lengths, |table, from| {
                    RemoteTable::new(client, table, from..lengths[table as usize], &self.closed, |_| {})
                })
                .map_err(|e| e.to_string())?;
        }
        copies.until = Some(at);
        Ok(copies.all().to_vec())
    }

    pub(crate) fn add_input(&self, input: &InputSpec, start: SimTime) -> Result<(), SessionError> {
        self.each(&Request::AddInput {
            input: input.clone(),
            start_ns: start.as_nanos(),
        })
    }

    /// Saves the run's state on all nodes at the same time: `here` this one's part, to `all`, and each other node its own, in
    /// a file there. Those are then added to `all`. Returns when it was saved.
    pub(crate) fn save_state<W: Write>(
        &self,
        all: &Writer<W>,
        here: impl FnOnce() -> Result<Moment, SessionError>,
    ) -> Result<Moment, SessionError> {
        let (here, sizes) = std::thread::scope(|scope| {
            let others = scope.spawn(|| {
                self.ask_all(&Request::SaveState, |answer| match answer {
                    Response::Saved { bytes, .. } => Some(bytes),
                    _ => None,
                })
            });
            (here(), others.join().expect("no panic"))
        });
        let collected = here.and_then(|at| self.collect_state(all, at, sizes?));
        self.state_collected();
        collected
    }

    /// Saves the state of the run that goes on, like [`Self::save_state`]: `here` has every node save its part, when they have
    /// all come to the same simulated time, and waits for that. The run goes on while the parts are collected, and what the
    /// other nodes had recorded until then. `None` if it ends first.
    pub(crate) fn save_during_run<W: Write>(
        &self,
        all: &Writer<W>,
        here: impl FnOnce() -> Result<Option<Moment>, SessionError>,
    ) -> Result<Option<Together>, SessionError> {
        let save = || {
            let joined = self.ask_all(&Request::JoinSave, |answer| match answer {
                Response::Ok => Some(true),
                Response::NoRun => Some(false),
                _ => None,
            })?;
            if joined.contains(&false) {
                return Ok(None);
            }
            let Some(at) = here()? else {
                return Ok(None);
            };
            let saved = self.ask_all(&Request::StateSaved, |answer| match answer {
                Response::Saved { bytes, recorded } => Some(Some((bytes, recorded))),
                Response::NoRun => Some(None),
                _ => None,
            })?;
            let Some(saved) = saved.into_iter().collect::<Option<Vec<_>>>() else {
                return Ok(None);
            };
            let (sizes, recorded) = saved.into_iter().unzip();
            self.collect_state(all, at, sizes).map(|at| Some((at, recorded)))
        };
        let saved = save();
        self.state_collected();
        Ok(saved?.map(|(at, recorded)| Together {
            at,
            parts: self.copy_recorded(at.now, recorded),
        }))
    }

    /// Adds what the other nodes saved to `all`: files of these sizes.
    fn collect_state<W: Write>(
        &self,
        all: &Writer<W>,
        mut at: Moment,
        sizes: Vec<u64>,
    ) -> Result<Moment, SessionError> {
        for (client, size) in self.clients.iter().zip(sizes) {
            let file = RemoteState { client, size, at: 0 };
            let (part, ()) = Reader::open(file).map_err(not_saved)?;
            all.add_all_of(&part).map_err(not_saved)?;
            at = at.with(part.at);
        }
        Ok(at)
    }

    /// Whatever became of it: the nodes don't need their files anymore. (One that can't be asked has hung up, and deletes
    /// its own.)
    fn state_collected(&self) {
        let _ = self.ask_all(&Request::StateCollected, |_| Some(()));
    }

    /// Restores a saved run's state on all nodes at the same time: `here` this one's part, and each other node the one it
    /// gets. `node_of` says which node runs a partition.
    pub(crate) fn restore_state(
        &self,
        saved: &Reader<'_>,
        node_of: impl Fn(Partition) -> u32 + Sync,
        here: impl FnOnce() -> Result<(), SessionError>,
    ) -> Result<(), SessionError> {
        let restore = |client: &NodeClient, node: u32| {
            let file = io::BufWriter::with_capacity(pieces::AT_ONCE, SendState { client, first: true });
            let part = Writer::new(file).and_then(|part| {
                part.add_some_of(saved, &saved.pieces_of(|p| node_of(p) == node))?;
                part.finish(saved.at, ())
            });
            part.map_err(not_restored)?;
            client.ok(&Request::RestoreState)
        };
        let restore = &restore;
        std::thread::scope(|scope| {
            let others: Vec<_> = (self.clients.iter().zip(1..))
                .map(|(client, node)| scope.spawn(move || restore(client, node)))
                .collect();
            let here = here();
            let others = others.into_iter().map(|other| other.join().expect("no panic"));
            others.fold(here, Result::and)
        })
    }

    /// Once every node has restored its part: each learns where its neurons' routes lead, as after a build.
    pub(crate) fn exchange_routes(&self, rt: &mut spikes_network::Runtime) -> Result<(), SessionError> {
        std::thread::scope(|scope| {
            let others = scope.spawn(|| self.ask_all(&Request::TellRoutes, |_| Some(())));
            Reaches::tell(&self.link, rt, None);
            // (Each has told all others before it answers.)
            others.join().expect("no panic")?;
            self.reaches.note_routes(&self.link, &|| true, rt)
        })
    }

    pub(crate) fn observe(&self, node: usize, neurons: Vec<u32>, on: bool) -> Result<(), SessionError> {
        self.clients[node].ok(&Request::Observe { neurons, on })
    }

    pub(crate) fn query(&self, node: usize, neuron: u32) -> Result<NeuronSnapshot, SessionError> {
        match self.clients[node].call(&Request::Query { neuron })? {
            Response::Snapshot(s) => Ok(s),
            other => Err(SessionError::Invalid(format!("unexpected reply {other:?}"))),
        }
    }

    /// What every other node adds to an overview of the run, in node order. They are asked at the same time.
    pub(crate) fn counted(&self, query: &OverviewQuery) -> Result<Vec<Counted>, SessionError> {
        self.ask_all(&Request::Overview(*query), |answer| match answer {
            Response::Counted(counted) => Some(counted),
            _ => None,
        })
    }

    /// Every other node's spikes from `from` until `until`, if a node has no more than `most` of them.
    pub(crate) fn spikes(&self, from: SimTime, until: SimTime, most: u64) -> Result<Vec<SpikeList>, SessionError> {
        self.ask_all(&Request::Spikes { from, until, most }, |answer| match answer {
            Response::Spikes(spikes) => Some(spikes),
            _ => None,
        })
    }

    /// Asks every other node the same, all at the same time. Their answers, in node order.
    fn ask_all<T>(&self, request: &Request, answer: impl Fn(Response) -> Option<T>) -> Result<Vec<T>, SessionError> {
        let answers: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = self
                .clients
                .iter()
                .map(|client| scope.spawn(|| client.call(request)))
                .collect();
            asked.into_iter().map(|a| a.join().expect("no panic")).collect()
        });
        self.clients
            .iter()
            .zip(answers)
            .map(|(client, got)| answer(got?).ok_or_else(|| client.other_version()))
            .collect()
    }

    /// Adds a synapse on node agent `node` (which has its receiving neuron); returns its index there.
    pub(crate) fn add_synapse(&self, node: usize, s: NewSynapse<'_>) -> Result<u32, SessionError> {
        match self.clients[node].call(&Request::AddSynapse {
            pre: s.pre,
            post: s.post,
            weight: s.weight,
            inhibitory: s.inhibitory,
            learning: s.learning.map(str::to_string),
            last_ns: s.last.as_nanos(),
        })? {
            Response::Index(Some(i)) => Ok(i),
            other => Err(SessionError::Invalid(format!("unexpected reply {other:?}"))),
        }
    }

    pub(crate) fn prune_synapse(&self, node: usize, pre: u32, post: u32) -> Result<Option<u32>, SessionError> {
        match self.clients[node].call(&Request::PruneSynapse { pre, post })? {
            Response::Index(i) => Ok(i),
            other => Err(SessionError::Invalid(format!("unexpected reply {other:?}"))),
        }
    }

    pub(crate) fn change_route(&self, node: usize, pre: u32, change: RouteChange) -> Result<(), SessionError> {
        self.clients[node].ok(&Request::ChangeRoute { pre, change })
    }

    pub(crate) fn set_out(&self, node: usize, pre: u32) -> Result<(), SessionError> {
        self.clients[node].ok(&Request::SetOut { pre })
    }

    /// Gives `each` every other node's synapses, as they are now, piece by piece. (The network has so many `neurons` and
    /// `synapses`.)
    pub(crate) fn each_synapse(
        &self,
        (neurons, synapses): (u32, u64),
        mut each: impl FnMut(Vec<spikes_record::SynapseRow>) -> Result<(), SessionError>,
    ) -> Result<(), SessionError> {
        for client in &self.clients {
            for some in spikes_record::in_pieces(neurons, synapses) {
                match client.call(&Request::Synapses(some))? {
                    Response::Synapses(rows) => each(rows)?,
                    other => return Err(SessionError::Invalid(format!("unexpected reply {other:?}"))),
                }
            }
        }
        Ok(())
    }

    /// How many synapses the other nodes' neurons have now, together.
    pub(crate) fn synapse_count(&self) -> Result<u64, SessionError> {
        let counts = self.ask_all(&Request::SynapseCount, |answer| match answer {
            Response::SynapseCount(count) => Some(count),
            _ => None,
        })?;
        Ok(counts.iter().sum())
    }

    /// How many partitions each node runs.
    pub(crate) fn partitions(&self) -> Vec<u32> {
        self.partitions.clone()
    }

    /// How much of the network's expected work is pinned to each node.
    pub(crate) fn pinned(&self) -> Vec<f64> {
        self.pinned.clone()
    }

    /// The node agents' addresses.
    pub(crate) fn addresses(&self) -> Vec<String> {
        self.clients.iter().map(|c| c.address.clone()).collect()
    }

    /// Ends the cluster: the nodes drop their networks.
    pub(crate) fn close(&self) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return;
        }
        // (Before it's closed: then it knows of no failure.)
        let failed = self.failure().is_some();
        self.link.close();
        for client in &self.clients {
            client.leave(failed);
        }
    }
}

impl Drop for Coordinator {
    fn drop(&mut self) {
        self.close();
    }
}

/// The most bytes of a recording to ask a node for at once. (Other requests to the node wait that long.)
const READ_AT_ONCE: u32 = 4 << 20;

/// Why a part wasn't collected when it was to be left.
const LEFT: &str = "collecting it was stopped";

/// After a run that failed: how long to wait for a node to end it too, and for its answers.
const FAILED_RUN_PATIENCE: Duration = Duration::from_secs(10);

/// Asks a node for the sizes of the tables it recorded, once it has finished writing them. After a run that failed, it's
/// given until `give_up` to end.
fn recorded_tables(
    client: &NodeClient,
    give_up: Option<Instant>,
    leave: &AtomicBool,
    progress: &dyn Fn(u64, u64),
) -> Result<Vec<(EventTable, u64)>, SessionError> {
    loop {
        match client.call_within(
            &Request::Recorded,
            give_up.map_or(REQUEST_TIMEOUT, |_| FAILED_RUN_PATIENCE),
        )? {
            Response::Recorded(tables) => return Ok(tables),
            Response::Ok if leave.load(Ordering::Acquire) => return Err(SessionError::Invalid(LEFT.into())),
            Response::Ok if give_up.is_some_and(|t| Instant::now() >= t) => {
                return Err(SessionError::Invalid(format!(
                    "node {}: its run hasn't ended",
                    client.address
                )));
            }
            Response::Ok => progress(0, 0), // not yet
            _ => return Err(client.other_version()),
        }
    }
}

/// The file in a recording's directory that says which parts of it are still on other machines.
const MISSING: &str = "incomplete.txt";

/// Says in the recording in `dir` that these parts of it are missing: during the run too, so a recording can tell even if
/// this process doesn't get to collect them. If none are missing, there's no such file.
pub(crate) fn note_missing(dir: &Path, parts: &[String]) -> io::Result<()> {
    let file = dir.join(MISSING);
    if parts.is_empty() {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let text = format!(
        "This recording lacks what other machines of the cluster recorded. Their parts have the same event tables\n\
         (spikes.arrows, weights.arrows, ...), and are collected after the run. If that didn't happen, they are still in:\n\n\
         {}\n\n\
         If the run was saved, what they had recorded until then is here already: in the recording itself if the run\n\
         ended, otherwise in its directory \"parts\".\n",
        parts.join("\n")
    );
    std::fs::write(file, text)
}

/// A table of a node's part of a recording, read over the network.
struct RemoteTable<'a, P> {
    client: &'a NodeClient,
    table: EventTable,
    size: u64,
    /// Breaks off when it's set.
    leave: &'a AtomicBool,
    /// Where the bytes after `buffer` begin.
    from: u64,
    buffer: Vec<u8>,
    /// How much of the buffer has been read.
    read: usize,
    /// Told how many bytes came.
    progress: P,
}

impl<'a, P: Fn(u64)> RemoteTable<'a, P> {
    /// These bytes of it.
    fn new(client: &'a NodeClient, table: EventTable, bytes: Range<u64>, leave: &'a AtomicBool, progress: P) -> Self {
        Self {
            client,
            table,
            size: bytes.end,
            leave,
            from: bytes.start,
            buffer: Vec::new(),
            read: 0,
            progress,
        }
    }
}

impl<P: Fn(u64)> io::Read for RemoteTable<'_, P> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.read == self.buffer.len() && self.from < self.size {
            if self.leave.load(Ordering::Acquire) {
                return Err(io::Error::other(LEFT));
            }
            let request = Request::Read {
                table: self.table,
                from: self.from,
                most: READ_AT_ONCE,
            };
            let Response::Bytes(bytes) = self.client.call(&request).map_err(io::Error::other)? else {
                return Err(io::Error::other(self.client.other_version()));
            };
            if bytes.is_empty() {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.from += bytes.len() as u64;
            (self.progress)(bytes.len() as u64);
            (self.buffer, self.read) = (bytes, 0);
        }
        let n = out.len().min(self.buffer.len() - self.read);
        out[..n].copy_from_slice(&self.buffer[self.read..self.read + n]);
        self.read += n;
        Ok(n)
    }
}

/// A node's file with its part of the run's state, read over the network.
struct RemoteState<'a> {
    client: &'a NodeClient,
    size: u64,
    /// Where the next bytes to read are.
    at: u64,
}

impl io::Read for RemoteState<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let request = Request::ReadState {
            from: self.at,
            most: out.len().min(READ_AT_ONCE as usize) as u32,
        };
        let Response::Bytes(bytes) = self.client.call(&request).map_err(io::Error::other)? else {
            return Err(io::Error::other(self.client.other_version()));
        };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl io::Seek for RemoteState<'_> {
    fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
        let at = match to {
            io::SeekFrom::Start(at) => Some(at),
            io::SeekFrom::End(more) => self.size.checked_add_signed(more),
            io::SeekFrom::Current(more) => self.at.checked_add_signed(more),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// Sends a node the file with its part of a saved run's state.
struct SendState<'a> {
    client: &'a NodeClient,
    /// Nothing has been sent yet.
    first: bool,
}

impl io::Write for SendState<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let request = Request::WriteState {
            first: self.first,
            bytes: bytes.to_vec(),
        };
        self.client.ok(&request).map_err(io::Error::other)?;
        self.first = false;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// ----- a node's side -----

/// Sends the coordinator what it wants of a node's events (see [`crate::watching`]), in order with its run-end reports.
/// Its thread owns the event stream and is the only sender of either, so a run's end always follows the run's events.
pub(crate) struct Forwarder {
    ends: Mutex<std::sync::mpsc::Sender<SimTime>>,
    link: StrictLink<SimMsg>,
    stop: Arc<AtomicBool>,
    wishes: Arc<Wishes>,
    clock: Arc<Follower>,
}

impl Forwarder {
    pub(crate) fn start(
        stream: EventStream<Event>,
        system: tempo_runtime::SystemEvents,
        link: StrictLink<SimMsg>,
        wishes: Arc<Wishes>,
        mut views: NodeViews,
        activity: Activity,
        clock: Arc<Follower>,
    ) -> Arc<Self> {
        let (ends_tx, ends) = std::sync::mpsc::channel::<SimTime>();
        let stop = Arc::new(AtomicBool::new(false));
        let (l, s) = (link.clone(), Arc::clone(&stop));
        let follower = Arc::clone(&clock);
        std::thread::Builder::new()
            .name("spikes-forward".into())
            .spawn(move || {
                let mut reported = Instant::now();
                let (mut told, mut running) = (Instant::now(), false);
                while !s.load(Ordering::Acquire) {
                    match stream.recv_timeout(Duration::from_millis(2)) {
                        Ok(Some(batch)) => views.add(&batch),
                        Ok(None) => {}
                        Err(_) => break,
                    }
                    send_views(&l, &mut views, false);
                    send_system(&l, &system);
                    if told.elapsed() >= PACE_EVERY {
                        told = Instant::now();
                        let (moves, headway) = clock.headway();
                        // (And once more when it has none any longer.)
                        if headway.is_some() || running {
                            let msg = AppMsg::Headway { moves, headway };
                            l.send_app(0, postcard::to_stdvec(&msg).expect("encodes"));
                        }
                        running = headway.is_some();
                    }
                    if reported.elapsed() >= Duration::from_millis(500) {
                        send_arrivals(&l);
                        send_activity(&l, &activity);
                        reported = Instant::now();
                    }
                    while let Ok(now) = ends.try_recv() {
                        // Everything the run emitted is in the stream by now: send it, then the end.
                        views.add(&stream.drain());
                        send_views(&l, &mut views, true);
                        send_system(&l, &system);
                        send_arrivals(&l);
                        send_activity(&l, &activity);
                        let msg = AppMsg::RunEnded { now_ns: now.as_nanos() };
                        l.send_app(0, postcard::to_stdvec(&msg).expect("encodes"));
                    }
                }
            })
            .expect("forwarder thread starts");
        Arc::new(Self {
            ends: Mutex::new(ends_tx),
            link,
            stop,
            wishes,
            clock: follower,
        })
    }

    /// Reports the run's end (after every event it emitted).
    pub(crate) fn run_ended(&self, now: SimTime) {
        let _ = lock(&self.ends).send(now);
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Release);
    }

    pub(crate) fn link(&self) -> &StrictLink<SimMsg> {
        &self.link
    }

    pub(crate) fn wishes(&self) -> &Wishes {
        &self.wishes
    }

    pub(crate) fn clock(&self) -> &Follower {
        &self.clock
    }
}

fn send_arrivals(link: &StrictLink<SimMsg>) {
    let ns = |d: Duration| d.as_nanos() as u64;
    let list = link
        .stats()
        .arrivals
        .iter()
        .map(|a| (a.events, a.late, ns(a.max_late), ns(a.p99_late)))
        .collect();
    link.send_app(0, postcard::to_stdvec(&AppMsg::Arrivals(list)).expect("encodes"));
}

fn send_activity(link: &StrictLink<SimMsg>, activity: &Activity) {
    let now = activity.read();
    let ns = |d: Duration| d.as_nanos() as u64;
    let msg = AppMsg::Activity {
        run_ns: ns(now.run),
        waited_ns: now.waited.into_iter().map(ns).collect(),
        events: now.events,
        cores: now.cores,
    };
    link.send_app(0, postcard::to_stdvec(&msg).expect("encodes"));
}

/// Has a node's clock follow the coordinator's during best-effort runs, and its reports what is wanted.
pub(crate) fn follow_coordinator(
    link: &StrictLink<SimMsg>,
    clock: Arc<Follower>,
    wishes: Arc<Wishes>,
    reaches: Arc<Reaches>,
) {
    link.on_app(Arc::new(move |from, bytes| {
        match postcard::from_bytes::<ToNode>(bytes) {
            Ok(ToNode::Clock(order)) => clock.follow(&order),
            Ok(ToNode::Stop) => clock.clock.stop(),
            Ok(ToNode::Wanted(wanted)) => wishes.set(wanted),
            Ok(ToNode::Made(made)) => reaches.add(from, made),
            Err(_) => {}
        }
    }));
}

fn send_system(link: &StrictLink<SimMsg>, system: &tempo_runtime::SystemEvents) {
    while let Some(notice) = system.try_next() {
        let msg = AppMsg::System {
            at_ns: notice.sim_time.as_nanos(),
            event: notice.event,
        };
        link.send_app(0, postcard::to_stdvec(&msg).expect("encodes"));
    }
}

fn send_views(link: &StrictLink<SimMsg>, views: &mut NodeViews, ended: bool) {
    views.send(ended, |viewer, part| {
        let msg = AppMsg::View(viewer, part);
        link.send_app(0, postcard::to_stdvec(&msg).expect("encodes"));
    });
}

/// Serves as a node agent: each connection is one coordinator session, for which this process builds and runs its
/// share of the network. While a run is recorded, its part of the recording is in a directory of its own in `parts`,
/// until the coordinator has collected it. Runs until the listener fails.
pub fn serve_node(listener: TcpListener, parts: PathBuf) -> io::Result<()> {
    let parts = std::path::absolute(parts)?; // as others are told where they are
    let mut next = 0u32;
    loop {
        let (stream, peer) = listener.accept()?;
        next += 1;
        let agent = NodeAgent {
            id: SessionId(u32::MAX - next),
            mesh: None,
            session: None,
            linked: None,
            state: None,
            joined: None,
            parts: parts.clone(),
            part: None,
            at_work: Arc::new(AtWork::new(SIGN_OF_LIFE)),
        };
        std::thread::Builder::new()
            .name(format!("node-{next}"))
            .spawn(move || {
                if let Err(e) = serve_coordinator(stream, agent) {
                    eprintln!("spikes node: coordinator {peer}: {e}");
                }
            })?;
    }
}

/// What a node agent has for one coordinator.
struct NodeAgent {
    id: SessionId,
    /// The link to the other nodes, once built, and what those told.
    linked: Option<(StrictLink<SimMsg>, Arc<Reaches>)>,
    /// Its part of the run's state, between here and the coordinator.
    state: Option<StateFile>,
    /// What writes that during a run, and says when it's done.
    joined: Option<(Arc<Writer<std::fs::File>>, JoinedSave)>,
    /// Where the other nodes will connect.
    mesh: Option<TcpListener>,
    session: Option<crate::Session>,
    /// Where parts of recordings go, and the last recorded run's until it's collected.
    parts: PathBuf,
    part: Option<PathBuf>,
    at_work: Arc<AtWork>,
}

/// The node's session for one coordinator.
fn serve_coordinator(mut stream: TcpStream, mut agent: NodeAgent) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let at_work = Arc::clone(&agent.at_work);
    let (watching, line) = (Arc::clone(&at_work), stream.try_clone()?);
    std::thread::Builder::new()
        .name("node-at-work".into())
        .spawn(move || watching.watch(line))?;
    let result = loop {
        let bytes = match read_frame(&mut stream) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break Ok(()),
            Err(e) => break Err(e),
        };
        let request: Request = match postcard::from_bytes(&bytes) {
            Ok(r) => r,
            Err(e) => break Err(io::Error::new(io::ErrorKind::InvalidData, e)),
        };
        // (A large network's are many.)
        drop(bytes);
        let close = matches!(request, Request::Close);
        at_work.begin();
        let response = handle(request, &stream, &mut agent).unwrap_or_else(|e| Response::Err(e.to_string()));
        let mut answer = postcard::to_stdvec(&response).expect("encodes");
        if answer.len() > u32::MAX as usize {
            answer = postcard::to_stdvec(&Response::Err(TOO_LONG.into())).expect("encodes");
        }
        at_work.end();
        if let Err(e) = write_frame(&mut stream, &answer) {
            break Err(e);
        }
        if close {
            break Ok(());
        }
    };
    at_work.ended.store(true, Ordering::Release);
    if let Some(session) = agent.session {
        session.leave_cluster();
    }
    result
}

fn handle(request: Request, control: &TcpStream, agent: &mut NodeAgent) -> Result<Response, SessionError> {
    let NodeAgent {
        id,
        mesh,
        session,
        linked,
        state,
        joined,
        parts,
        part,
        at_work,
    } = agent;
    let record_error = |e: io::Error| SessionError::Record(e.to_string());
    let built = |s: &Option<crate::Session>| {
        s.clone()
            .ok_or_else(|| SessionError::Invalid("this node has no network yet".into()))
    };
    Ok(match request {
        Request::Prepare { protocol } => {
            if protocol != PROTOCOL {
                return Err(SessionError::Invalid(
                    "this node runs another version of spikes than the coordinator: install the same version on every \
                     machine"
                        .into(),
                ));
            }
            let ip = control
                .local_addr()
                .map_err(|e| SessionError::Invalid(e.to_string()))?
                .ip();
            let listener = TcpListener::bind((ip, 0)).map_err(|e| SessionError::Invalid(e.to_string()))?;
            let addr = listener
                .local_addr()
                .map_err(|e| SessionError::Invalid(e.to_string()))?;
            *mesh = Some(listener);
            Response::Prepared(addr, PROTOCOL)
        }
        Request::Build {
            cluster,
            node,
            mesh: addresses,
            shards_per_node,
            partitions_per_node,
            description,
            seed,
            min_delay_ns,
            node_delay_ns,
            jitter,
            record_weights,
            time_step_ns,
            node_names,
        } => {
            if let Some(old) = session.take() {
                old.leave_cluster();
            }
            let listener = mesh
                .take()
                .ok_or_else(|| SessionError::Invalid("build before prepare".into()))?;
            let placement = tempo_runtime::NodePlacement {
                node,
                shards_per_node: shards_per_node.iter().map(|&s| s as usize).collect(),
                partitions_per_node,
            };
            check_placement(&placement, addresses.len())?;
            let shards = placement.shards_per_node[node as usize];
            let s = crate::Session::described(*id, format!("node {node}"), String::new(), *description);
            let link = StrictLink::new(
                node,
                addresses.len() as u32,
                shards,
                vec![field_codec::<spikes_network::ModulatorField>()],
            );
            let reaches: Arc<Reaches> = Arc::default();
            *linked = Some((link.clone(), Arc::clone(&reaches)));
            *lock(&at_work.link) = Some(link.clone());
            let (here, there) = (Arc::clone(at_work), Arc::clone(at_work));
            let setup = NodeSetup {
                placement,
                node_names: node_names.into_iter().collect(),
                node_delay: SimDuration::from_nanos(node_delay_ns),
                link,
                reaches,
                go_on: Box::new(move || !there.hung_up.load(Ordering::Acquire)),
                connect: Box::new(move |link, rt, net| {
                    let (sink, go_on) = (link.sink(), || !here.hung_up.load(Ordering::Acquire));
                    let transport =
                        TcpTransport::connect(node, &listener, &addresses, cluster, sink, MESH_TIMEOUT, &go_on)
                            .map_err(|e| SessionError::Invalid(format!("connecting the nodes: {e}")))?;
                    link.attach(Arc::new(transport));
                    Reaches::tell(link, rt, net.not_in_steps.as_ref());
                    Ok(Vec::new())
                }),
            };
            let settings = BuildSettings {
                seed,
                shards,
                min_delay: SimDuration::from_nanos(min_delay_ns),
                jitter: jitter.into(),
                record_weights,
                // Not carried to cluster members (Session::build refuses it on a cluster).
                freeze_plasticity: false,
                time_step: time_step_ns.map(SimDuration::from_nanos),
            };
            let synapses = s.build_member(settings, setup)?;
            *session = Some(s);
            Response::Built { synapses }
        }
        Request::AddInput { input, start_ns } => {
            built(session)?.add_input_at(input, Some(SimTime::from_nanos(start_ns)))?;
            Response::Ok
        }
        Request::Run {
            end_ns,
            lockstep,
            clock,
            wanted,
            record,
        } => {
            let session = built(session)?;
            // (Another recording's part that wasn't collected stays where it is.)
            *part = record.then(|| parts.join(part_name()));
            session.run_member(SimTime::from_nanos(end_ns), lockstep, &clock, wanted, part.as_deref())?;
            match part {
                Some(place) => Response::Recording(place.display().to_string()),
                None => Response::Ok,
            }
        }
        Request::Recorded => {
            // Its files are complete once the run has ended here. If that takes long, as with a slow disk: not yet.
            if !built(session)?.wait_for_run(Duration::from_secs(1)) {
                return Ok(Response::Ok);
            }
            built(session)?.recorded_part()?;
            let place = recorded(part)?;
            let sizes: io::Result<Vec<_>> = EventTable::ALL
                .iter()
                .map(|&table| Ok((table, std::fs::metadata(place.join(table.file()))?.len())))
                .collect();
            Response::Recorded(sizes.map_err(record_error)?)
        }
        Request::Read { table, from, most } => {
            let file = recorded(part)?.join(table.file());
            Response::Bytes(read_part(&file, from, most).map_err(record_error)?)
        }
        Request::Collected => {
            std::fs::remove_dir_all(recorded(part)?).map_err(record_error)?;
            *part = None;
            Response::Ok
        }
        Request::Observe { neurons, on } => {
            built(session)?.observe(&neurons, on)?;
            Response::Ok
        }
        Request::Query { neuron } => Response::Snapshot(built(session)?.query_neuron(neuron)?),
        Request::AddSynapse {
            pre,
            post,
            weight,
            inhibitory,
            learning,
            last_ns,
        } => Response::Index(Some(built(session)?.add_synapse_here(
            pre,
            post,
            weight,
            inhibitory,
            learning.as_deref(),
            SimTime::from_nanos(last_ns),
        )?)),
        Request::PruneSynapse { pre, post } => Response::Index(built(session)?.prune_synapse_here(pre, post)?),
        Request::ChangeRoute { pre, change } => {
            built(session)?.change_route_here(pre, change)?;
            Response::Ok
        }
        Request::SetOut { pre } => {
            built(session)?.set_out_here(pre)?;
            Response::Ok
        }
        Request::Synapses(neurons) => Response::Synapses(built(session)?.synapses_here(neurons)?),
        Request::SynapseCount => Response::SynapseCount(built(session)?.synapse_count_here()?),
        Request::SaveState => {
            // (One that was never collected only takes space.)
            *state = None;
            let (file, out) = StateFile::create(parts).map_err(not_saved)?;
            let at = built(session)?.save_here(&out)?;
            let bytes = finish_state(&out, at)?;
            *state = Some(file);
            Response::Saved { bytes, recorded: None }
        }
        Request::JoinSave => {
            *state = None;
            let (file, out) = StateFile::create(parts).map_err(not_saved)?;
            let out = Arc::new(out);
            let Some(saved) = built(session)?.join_save(&out) else {
                return Ok(Response::NoRun);
            };
            *joined = Some((out, saved));
            *state = Some(file);
            Response::Ok
        }
        Request::StateSaved => match joined.take() {
            Some((out, saved)) => match built(session)?.joined_save(&saved, &*out)? {
                Some((at, recorded)) => Response::Saved {
                    bytes: finish_state(&out, at)?,
                    recorded: recorded.map(|marks| match marks {
                        Ok((marks, _)) => Ok(parts::lengths(&marks.bytes())),
                        Err(e) => Err(e.to_string()),
                    }),
                },
                None => Response::NoRun,
            },
            None => Response::NoRun,
        },
        Request::ReadState { from, most } => {
            Response::Bytes(read_part(&saved_state(state)?.0, from, most).map_err(not_saved)?)
        }
        Request::StateCollected => {
            if joined.take().is_some() {
                built(session)?.leave_save();
            }
            *state = None;
            Response::Ok
        }
        Request::WriteState { first, bytes } => {
            if first {
                *state = Some(StateFile::new(parts).map_err(not_restored)?);
            }
            let mut file = std::fs::OpenOptions::new();
            (file.append(true).create(true).open(&saved_state(state)?.0))
                .and_then(|mut file| file.write_all(&bytes))
                .map_err(not_restored)?;
            Response::Ok
        }
        Request::RestoreState => {
            let (saved, ()) =
                (std::fs::File::open(&saved_state(state)?.0).and_then(Reader::open)).map_err(not_restored)?;
            built(session)?.restore_here(&saved)?;
            *state = None;
            Response::Ok
        }
        Request::TellRoutes => {
            let (link, reaches) = (linked.as_ref()).ok_or_else(|| SessionError::Invalid("no other nodes".into()))?;
            built(session)?.between_runs("connect", |rt| {
                Reaches::tell(link, rt, None);
                reaches.note_routes(link, &|| !at_work.hung_up.load(Ordering::Acquire), rt)
            })?;
            Response::Ok
        }
        Request::Overview(query) => Response::Counted(built(session)?.counted_here(&query)?.1),
        Request::Spikes { from, until, most } => Response::Spikes(built(session)?.spikes_here(from, until, most)?),
        Request::Ping => Response::Ok,
        Request::Cores => Response::Cores(tempo_runtime::fast_cores() as u32),
        Request::Close => {
            if let Some(s) = session.take() {
                s.leave_cluster();
            }
            Response::Ok
        }
    })
}

/// A file with a node's part of the run's state. It's deleted when it's no longer needed.
struct StateFile(PathBuf);

impl StateFile {
    fn new(parts: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(parts)?;
        Ok(Self(parts.join(format!("state-{}", part_name()))))
    }

    /// One to write to now.
    fn create(parts: &Path) -> io::Result<(Self, Writer<std::fs::File>)> {
        let file = Self::new(parts)?;
        let out = Writer::new(std::fs::File::create(&file.0)?)?;
        Ok((file, out))
    }
}

/// Completes a node's part of the run's state, saved at this moment. How long the file is then.
fn finish_state(out: &Writer<std::fs::File>, at: Moment) -> Result<u64, SessionError> {
    let size = out.finish(at, ()).and_then(|file| Ok(file.metadata()?.len()));
    size.map_err(not_saved)
}

impl Drop for StateFile {
    fn drop(&mut self) {
        // (If it can't be, it only takes space.)
        let _ = std::fs::remove_file(&self.0);
    }
}

fn saved_state(state: &Option<StateFile>) -> Result<&StateFile, SessionError> {
    (state.as_ref()).ok_or_else(|| SessionError::Invalid("this node has no saved state".into()))
}

/// The next bytes of a file, at most so many.
fn read_part(file: &Path, from: u64, most: u32) -> io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(file)?;
    file.seek(io::SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(u64::from(most)).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn recorded(part: &Option<PathBuf>) -> Result<&Path, SessionError> {
    part.as_deref()
        .ok_or_else(|| SessionError::Invalid("the last run wasn't recorded".into()))
}

/// A name that no other part of a recording (or of a run's state) has.
fn part_name() -> String {
    // (Several agents can be in one process, and be asked at the same moment.)
    static NAMES: AtomicU64 = AtomicU64::new(0);
    let number = NAMES.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("part-{}-{}-{}", now.as_micros(), std::process::id(), number)
}

/// A node agent: its name, if it has one, and its address.
pub(crate) type NodeEntry = (Option<String>, String);

/// Node agents as given: `host:port`, or `name=host:port` for a node a description can pin neurons to.
pub(crate) fn node_entries(nodes: &[String]) -> Vec<NodeEntry> {
    nodes
        .iter()
        .map(|entry| match entry.split_once('=') {
            Some((name, address)) => (Some(name.trim().to_string()), address.trim().to_string()),
            None => (None, entry.trim().to_string()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Building ends with an error, not never, if a node is gone before it told where its neurons' connections come from.
    #[test]
    fn a_node_that_leaves_ends_the_wait_for_what_it_tells() {
        let mut rt = spikes_network::Runtime::new(tempo_runtime::RuntimeConfig::default());
        let none = spikes_dna::NetworkDescription::default();
        let mut net = spikes_network::build(&mut rt, &none, &spikes_network::BuildOptions::default());
        let link = StrictLink::new(0, 3, 1, Vec::new());
        let reaches = Reaches::default();
        reaches.add(1, Made::default());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                link.close();
            });
            let error = reaches
                .note(&link, &|| true, &mut rt, &mut net)
                .unwrap_err()
                .to_string();
            assert!(error.contains("connecting the nodes: "), "{error}");
        });
        reaches.add(2, Made::default());
        reaches
            .note(&link, &|| true, &mut rt, &mut net)
            .expect("the first's is still there, and now the second's");
    }

    /// Both ends of a connection.
    fn line() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let here = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (here, listener.accept().unwrap().0)
    }

    /// Waits until `done`, but not for ever.
    fn soon(what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(20), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// However long an answer takes, it's waited for while the node shows that it's there.
    #[test]
    fn an_answer_may_take_longer_than_the_time_limit_while_the_node_is_at_work() {
        const LIMIT: Duration = Duration::from_millis(1_000);
        let (mut asking, node) = line();
        asking.set_read_timeout(Some(LIMIT)).unwrap();
        let at_work = AtWork::new(LIMIT / 20);
        std::thread::scope(|scope| {
            let watched = node.try_clone().unwrap();
            scope.spawn(|| at_work.watch(watched));
            for answer in [b"first", b"again"] {
                at_work.begin();
                scope.spawn(|| {
                    std::thread::sleep(LIMIT * 3 / 2);
                    at_work.end();
                    write_frame(&mut node.try_clone().unwrap(), answer).unwrap();
                });
                assert_eq!(read_answer(&mut asking).unwrap(), answer);
            }
            // And it's still an error if nothing comes at all.
            assert!(read_answer(&mut asking).is_err());
            assert!(!at_work.hung_up.load(Ordering::Acquire));
            // A node that waits for the others is told when nobody waits for it any longer.
            at_work.begin();
            asking.shutdown(std::net::Shutdown::Both).unwrap();
            soon("it should notice", || at_work.hung_up.load(Ordering::Acquire));
        });
        drop(node);
    }

    /// The others don't wait for a node that can't build its part, and neither does the session.
    #[test]
    fn a_build_ends_as_soon_as_a_node_fails() {
        let agent = || {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap().to_string();
            (listener, address)
        };
        let (real, first) = agent();
        std::thread::spawn(move || serve_node(real, std::env::temp_dir()));
        // The last one gets ready, and then can't.
        let (failing, last) = agent();
        std::thread::spawn(move || {
            let (mut stream, _) = failing.accept().unwrap();
            let mesh = TcpListener::bind("127.0.0.1:0").unwrap();
            let answers = [
                Response::Prepared(mesh.local_addr().unwrap(), PROTOCOL),
                Response::Err("not today".into()),
            ];
            for answer in answers {
                read_frame(&mut stream).unwrap();
                write_frame(&mut stream, &postcard::to_stdvec(&answer).unwrap()).unwrap();
            }
        });
        let text = "(populations=[(name=a, count=20, random=(box=(corner=[0, 0, 0], size=[9, 9, 9])))])";
        let session = crate::Engine::new().create("fails", text).unwrap();
        session.set_nodes(vec![first, last.clone()]).unwrap();
        let started = Instant::now();
        let error = session.build(BuildSettings::default()).unwrap_err().to_string();
        assert!(error.contains(&last) && error.contains("not today"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());
    }

    /// The other nodes of a cluster that is only thought up: nothing comes from them, and nothing gets there.
    struct Nowhere;

    impl tempo_cluster::Transport for Nowhere {
        fn send(&self, _to: u32, _frame: Vec<u8>) {}
    }

    /// This process's memory now, and the most it had, in MB (on Linux).
    fn memory() -> String {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let of = |key: &str| {
            let line = status.lines().find_map(|line| line.strip_prefix(key))?;
            Some(line.trim().strip_suffix(" kB")?.parse::<f64>().ok()? / 1024.0)
        };
        let (now, most) = (of("VmRSS:"), of("VmHWM:"));
        format!("{:.0} MB (at most {:.0})", now.unwrap_or(0.0), most.unwrap_or(0.0))
    }

    /// One machine's share of a large network, with inputs, viewers and a recording, but without the other machines: how long
    /// it takes, and how much memory.
    ///
    /// ```text
    /// SHARE="<neurons> <machines> <connections of each> <ms to run>" \
    ///     cargo test --release -p spikes-session --lib -- --ignored --nocapture one_share
    /// ```
    #[test]
    #[ignore = "a measurement: it takes a minute and several GB"]
    fn one_share_of_a_large_network() {
        let asked = std::env::var("SHARE").unwrap_or_else(|_| "1e8 64 10 100".into());
        let asked: Vec<f64> = asked.split_whitespace().map(|x| x.parse().expect("numbers")).collect();
        let [neurons, machines, connections, run_ms] = asked[..] else {
            panic!("four numbers")
        };
        let (n, nodes) = (neurons as u32, machines as u32);
        let side = (neurons / 100_000.0).sqrt() * 1_000.0;
        let text = format!(
            "(placement=by_area, neuron_types=[(name=cell, membrane_noise=0 mV)],
              populations=[(name=cells, type=cell, count={n}, random=(box=(corner=[0, 0, 0], size=[{side}, {side}, 100])))],
              connections=[(from=cells, to=cells, pattern=fan_in, count={connections}, within=100, weight=1)])"
        );
        let started = Instant::now();
        let at = |what: &str| println!("{:7.1} s: {what}: {}", started.elapsed().as_secs_f64(), memory());
        let session = crate::Engine::new().create("share", text).unwrap();
        at("read");
        let node = nodes / 3;
        let shards = (SHARES.max(spikes_network::partitions(&session.description())) / nodes).clamp(1, 4) as usize;
        let link = StrictLink::new(node, nodes, shards, Vec::new());
        let reaches = Arc::new(Reaches::default());
        for other in (0..nodes).filter(|&k| k != node) {
            reaches.add(other, Made::default());
        }
        let setup = NodeSetup {
            placement: tempo_runtime::NodePlacement {
                node,
                shards_per_node: vec![shards; nodes as usize],
                partitions_per_node: Vec::new(),
            },
            node_names: std::collections::HashMap::new(),
            node_delay: SimDuration::ZERO,
            link,
            reaches,
            go_on: Box::new(|| true),
            connect: Box::new(|link, _, _| {
                link.attach(Arc::new(Nowhere));
                Ok(Vec::new())
            }),
        };
        let settings = BuildSettings {
            shards,
            ..BuildSettings::default()
        };
        let synapses = session.build_member(settings, setup).unwrap();
        at(&format!("built {synapses} connections"));
        let each = |spikes_a_second: f64| spikes_a_second * neurons;
        let ms = SimDuration::from_millis;
        let inputs = [
            InputSpec::Poisson {
                targets: (0..n).into(),
                rate_hz: each(10.0),
                mv: 20.0,
                duration: None,
            },
            InputSpec::Background {
                targets: (0..n).into(),
                rate_hz: each(500.0),
                mv: 0.5,
                duration: None,
            },
        ];
        for input in inputs {
            session.add_input(input).unwrap();
        }
        at("with inputs");
        let some = crate::Selection::Neurons((0..n).step_by(n as usize / 100_000).collect());
        let views = [(crate::Selection::All, crate::Selection::Nothing), (some.clone(), some)];
        let views = views.into_iter().zip(1..).map(|((spikes, weights), viewer)| {
            let settings = crate::ViewSettings {
                spikes,
                weights,
                ..crate::ViewSettings::default()
            };
            (viewer, settings)
        });
        let wanted = Wanted {
            seq: 1,
            recording: true,
            views: views.collect(),
        };
        let order = ClockOrder {
            moves: 1,
            schedule: ClockSchedule::Unpaced,
            auto_slowdown: false,
        };
        let dir = std::env::temp_dir().join(format!("spikes-share-{}", std::process::id()));
        let end = SimTime::from_start(ms(run_ms as u64));
        session.run_member(end, false, &order, wanted, Some(&dir)).unwrap();
        assert!(session.wait_for_run(Duration::from_secs(3_600)));
        assert_eq!(session.failure(), None);
        session.recorded_part().unwrap();
        at(&format!("run and recorded for {run_ms} ms"));
        let recorded = std::fs::metadata(dir.join(EventTable::Spikes.file())).unwrap().len();
        std::fs::remove_dir_all(&dir).unwrap();
        let query = OverviewQuery {
            from: SimTime::ZERO,
            to: None,
            bin: ms(10),
            rows: 200,
        };
        let (_, counted) = session.counted_here(&query).unwrap();
        let spikes: u64 = counted.counts.iter().map(|&c| u64::from(c)).sum();
        at(&format!(
            "{spikes} spikes in the overview, {recorded} bytes of them recorded"
        ));
        let mut listed = 0;
        for some in spikes_record::in_pieces(n, u64::from(n) * connections as u64) {
            listed += session.synapses_here(some).unwrap().len() as u64;
        }
        assert_eq!(listed, synapses);
        at("every connection listed");
        assert!(spikes > 0);
        let file = std::env::temp_dir().join(format!("spikes-share-{}.saved", std::process::id()));
        let out = Writer::new(std::fs::File::create(&file).unwrap()).unwrap();
        let when = session.save_here(&out).unwrap();
        // (What every node has, the first one saves. Here, that's as in any other network.)
        let other = crate::Engine::new()
            .create("other", "(neurons=[(name=one, position=[0, 0, 0])])")
            .unwrap();
        other.build(BuildSettings::default()).unwrap();
        let other = other.save().unwrap();
        let (other, ()) = Reader::open(io::Cursor::new(&other)).unwrap();
        out.add_some_of(&other, &other.pieces_of(|_| false)).unwrap();
        out.finish(when, ()).unwrap();
        at(&format!("saved {} bytes", std::fs::metadata(&file).unwrap().len()));
        let (saved, ()) = Reader::open(std::fs::File::open(&file).unwrap()).unwrap();
        session.restore_here(&saved).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(session.sim_time(), end);
        at("restored");
    }

    #[test]
    fn no_two_parts_have_the_same_name() {
        let names: std::collections::HashSet<_> = (0..1_000).map(|_| part_name()).collect();
        assert_eq!(names.len(), 1_000);
    }

    /// A node takes only a division it can build, whatever it's sent.
    #[test]
    fn a_node_refuses_a_division_that_cant_be_built() {
        let check = |node: u32, shards: &[usize], partitions: &[u32], nodes: usize| {
            let placement = tempo_runtime::NodePlacement {
                node,
                shards_per_node: shards.to_vec(),
                partitions_per_node: partitions.to_vec(),
            };
            check_placement(&placement, nodes).is_ok()
        };
        assert!(check(1, &[8, 4], &[48, 16], 2));
        assert!(check(1, &[8, 4], &[], 2));
        assert!(!check(1, &[1, 4], &[], 1), "more nodes than addresses");
        assert!(!check(0, &[8, 4], &[48, 16], 2), "the coordinator's own number");
        assert!(!check(2, &[8, 4], &[48, 16], 2));
        assert!(!check(1, &[8, 0], &[48, 16], 2));
        assert!(!check(1, &[8, 65], &[], 2));
        assert!(!check(1, &[8, 17], &[48, 16], 2), "a shard without a partition");
        assert!(!check(1, &[8, 4], &[48, 15], 2));
        assert!(!check(1, &[8, 4], &[u32::MAX, 65], 2));
        assert!(!check(1, &[8, 4], &[64], 2));
        assert!(!check(1, &[8], &[], 2));
    }
}
