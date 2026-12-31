//! The strict (exact) cross-node window protocol.
//!
//! Each window, every node's last shard to reach its barrier calls [`Link::decide`]. A node sends the coordinator
//! (node 0) its report (earliest pending event, proposed lookahead, stop) together with how many events it has sent
//! to each node so far. The coordinator reduces the reports, decides the next window with its own clock, and tells
//! every node the decision and how many events it should have received from each node by then. A node starts the
//! window only once they have all arrived. So every node processes the same windows, no event is ever late, and a run gives exactly
//! the results of a single process.
//!
//! A node whose process ends closes its connections: the others know at once. One whose machine has lost its power, or its
//! network, just falls silent. So while they [watch](StrictLink::watch), the nodes tell each other every few seconds that they
//! are there, on a thread that does nothing else, however busy they are. One that nothing is heard of for [`SILENCE`] counts
//! as lost.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempo_core::{OrderKey, SimDuration, SimTime};
use tempo_runtime::Link;
use tempo_runtime::cluster::{ALL_SHARDS, Remote, RemoteItem, WindowDecision, WindowReport};

use crate::transport::{FrameSink, Transport};
use crate::wire::{FieldCodec, Frame, decode_item, encode_event};

/// Called with application frames ([`StrictLink::send_app`]) from another node: `(from, bytes)`.
pub type AppHandler = Arc<dyn Fn(u32, &[u8]) + Send + Sync>;

/// A node that nothing is heard of for so long has been lost (see [`StrictLink::watch`]).
pub const SILENCE: Duration = Duration::from_secs(30);
/// So many times in that time, each node says that it's there.
const SIGNS: u32 = 6;

/// A node's connection to its cluster, for [`tempo_runtime::Runtime::set_link`]. See the module documentation.
pub struct StrictLink<M> {
    inner: Arc<Inner<M>>,
}

impl<M> Clone for StrictLink<M> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<M> std::fmt::Debug for StrictLink<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StrictLink")
            .field("node", &self.inner.node)
            .field("nodes", &self.inner.nodes)
            .finish_non_exhaustive()
    }
}

/// Timeliness of the events from one other node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrivals {
    /// Events received from it.
    pub events: u64,
    /// Of those, events that arrived after their time and were delivered late.
    pub late: u64,
    /// The largest lateness (simulation time).
    pub max_late: Duration,
    /// The 99th percentile of lateness over late events.
    pub p99_late: Duration,
}

/// How a link is doing: traffic and waiting, for a timing panel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkStats {
    /// Events sent to each node (this node's entry is 0).
    pub sent: Vec<u64>,
    /// Events received from all nodes.
    pub received: u64,
    /// Bytes sent to each node.
    pub bytes_sent: Vec<u64>,
    /// Bytes of application data ([`StrictLink::send_app`]) received from all nodes.
    pub app_received: u64,
    /// Windows agreed with the cluster.
    pub rounds: u64,
    /// Total wall time spent waiting at the cluster barrier (for the other nodes, and for events in flight).
    pub waited: Duration,
    /// How much of the time every node was waiting, so none was working: for the network between them. Only the
    /// coordinator knows (0 elsewhere).
    pub network: Duration,
    /// Why the cluster failed, if it did.
    pub failure: Option<String>,
    /// How timely the events from each node were (this node's entry is empty).
    pub arrivals: Vec<Arrivals>,
    /// Windows wait for every node (exact), rather than following the clock (best effort).
    pub lockstep: bool,
}

impl LinkStats {
    /// The traffic and waiting since `before`, an earlier reading of the same link. (Arrivals are still all of them.)
    pub fn since(mut self, before: &Self) -> Self {
        let less = |now: &mut Vec<u64>, before: &[u64]| {
            now.iter_mut().zip(before).for_each(|(n, b)| *n = n.saturating_sub(*b));
        };
        less(&mut self.sent, &before.sent);
        less(&mut self.bytes_sent, &before.bytes_sent);
        self.received = self.received.saturating_sub(before.received);
        self.app_received = self.app_received.saturating_sub(before.app_received);
        self.rounds = self.rounds.saturating_sub(before.rounds);
        self.waited = self.waited.saturating_sub(before.waited);
        self.network = self.network.saturating_sub(before.network);
        self
    }
}

/// Lateness of one node's events.
#[derive(Default)]
struct Timeliness {
    events: u64,
    late: u64,
    lateness: tempo_runtime::LatencyHistogram,
}

/// Events waiting for one shard, with the node each came from.
type Inbound<M> = Mutex<Vec<(u32, OrderKey, RemoteItem<M>)>>;
/// A round's reports, per node.
type Reports = Vec<Option<NodeReport>>;

#[derive(Clone)]
struct NodeReport {
    window: WindowReport,
    /// How many events it has sent to each node.
    sent: Vec<u64>,
    /// How long it waited in the round before, in ns.
    waited: u64,
}

struct Inner<M> {
    node: u32,
    nodes: u32,
    shards: usize,
    fields: Vec<FieldCodec>,
    transport: OnceLock<Arc<dyn Transport>>,
    app: OnceLock<AppHandler>,
    /// Events that arrived for each local shard.
    inbound: Vec<Inbound<M>>,
    sent: Vec<AtomicU64>,
    bytes_sent: Vec<AtomicU64>,
    app_received: AtomicU64,
    /// Events received from each node.
    received: Vec<AtomicU64>,
    round: AtomicU64,
    waited_ns: AtomicU64,
    /// Of that, in this round.
    round_waited_ns: AtomicU64,
    /// Coordinator: see [`LinkStats::network`].
    network_ns: AtomicU64,
    closing: AtomicBool,
    /// Best effort: windows follow this node's clock and don't wait for the others.
    best_effort: AtomicBool,
    /// Another node waits for this one at the next meeting ([`Link::is_called`]).
    called: AtomicBool,
    timeliness: Mutex<Vec<Timeliness>>,
    state: Mutex<State>,
    changed: Condvar,
    watch: Watch,
}

/// Whether the other nodes are still there.
struct Watch {
    /// Those that fall silent count as lost.
    on: AtomicBool,
    /// How long that takes.
    silence: Mutex<Duration>,
    /// The thread that watches has been started.
    started: AtomicBool,
    began: Instant,
    /// When something was last heard of each node, in ms since `began`.
    heard: Vec<AtomicU64>,
}

impl Watch {
    fn now(&self) -> u64 {
        self.began.elapsed().as_millis() as u64
    }

    fn heard_of(&self, node: u32) {
        if let Some(heard) = self.heard.get(node as usize) {
            heard.store(self.now(), Ordering::Relaxed);
        }
    }

    /// From now on, all of them have time to say something.
    fn begin(&self) {
        let now = self.now();
        self.heard.iter().for_each(|heard| heard.store(now, Ordering::Relaxed));
    }

    fn silence(&self) -> Duration {
        *self.silence.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// A node has come to a meeting: which one, with what time, and how many events it had sent here.
type Arrival = (u32, SimTime, u64);

#[derive(Default)]
struct State {
    /// Coordinator: reports per round, per node (with each node's sent counts).
    reports: HashMap<u64, Reports>,
    /// Other nodes: the coordinator's decision per round, with the events expected by then.
    gos: HashMap<u64, (WindowDecision, Vec<u64>)>,
    /// How many runs there have been, and how many meetings in this one.
    run: u64,
    point: u64,
    /// Who has come to which meeting (by run, and number).
    here: HashMap<(u64, u64), Vec<Arrival>>,
    /// The last run that each node is done with.
    over: HashMap<u32, u64>,
    failure: Option<String>,
    /// The node whose loss that was, if it was one's.
    lost: Option<u32>,
}

impl State {
    fn is_called(&self) -> bool {
        self.here.contains_key(&(self.run, self.point))
    }
}

impl<M> Inner<M> {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Notes that the cluster has failed, if that's news. Returns whether it is.
    fn note_failure(&self, lost: Option<u32>, error: String) -> bool {
        let mut state = self.lock();
        let news = state.failure.is_none() && !self.closing.load(Ordering::Acquire);
        if news {
            state.failure = Some(error);
            state.lost = lost;
        }
        drop(state);
        self.changed.notify_all();
        news
    }

    fn others(&self) -> impl Iterator<Item = u32> + use<M> {
        let node = self.node;
        (0..self.nodes).filter(move |&n| n != node)
    }
}

impl<M: Serialize> Inner<M> {
    fn fail(&self, error: String) {
        self.failed(None, error);
    }

    /// The cluster has failed, maybe because a node was `lost`. The others are told: they may not know yet, or who it was.
    fn failed(&self, lost: Option<u32>, why: String) {
        if self.note_failure(lost, why.clone()) {
            for node in self.others().filter(|&node| Some(node) != lost) {
                self.send_frame(node, &Frame::Failed { lost, why: why.clone() });
            }
        }
    }

    fn send_frame(&self, to: u32, frame: &Frame<M>) {
        let bytes = postcard::to_stdvec(frame).expect("frame encodes");
        self.bytes_sent[to as usize].fetch_add(bytes.len() as u64, Ordering::Relaxed);
        match self.transport.get() {
            Some(t) => t.send(to, bytes),
            None => drop(self.note_failure(None, "the link has no transport".into())),
        }
    }
}

impl<M: Send + Serialize + 'static> Inner<M> {
    /// Watches the others from now on, or stops it.
    fn set_watching(self: &Arc<Self>, on: bool) {
        if on {
            self.watch.begin();
        }
        self.watch.on.store(on, Ordering::Release);
        if on && !self.watch.started.swap(true, Ordering::AcqRel) {
            let link = Arc::downgrade(self);
            let watch = std::thread::Builder::new()
                .name(format!("tempo-watch-{}", self.node))
                .spawn(move || watch_the_others(&link));
            if let Err(e) = watch {
                self.fail(format!("node {} can't watch the others: {e}", self.node));
            }
        }
    }
}

/// Says that this node is there, and notices if another one isn't any more, as long as there is the link.
fn watch_the_others<M: Serialize>(link: &Weak<Inner<M>>) {
    let mut looked = Instant::now();
    let mut told = None;
    while let Some(inner) = link.upgrade() {
        let silence = inner.watch.silence();
        // (If this process stood still for a while itself, it has to listen first.)
        if looked.elapsed() > silence / 2 {
            inner.watch.begin();
        }
        looked = Instant::now();
        if inner.closing.load(Ordering::Acquire) || inner.lock().failure.is_some() {
            return;
        }
        if told.is_none_or(|told: Instant| told.elapsed() >= silence / SIGNS) {
            inner.others().for_each(|node| inner.send_frame(node, &Frame::Alive));
            told = Some(looked);
        }
        if inner.watch.on.load(Ordering::Acquire) {
            let now = inner.watch.now();
            let since = |&node: &u32| now.saturating_sub(inner.watch.heard[node as usize].load(Ordering::Relaxed));
            // (Nobody goes on without the coordinator, so its silence is no reason to end the run: it may be a laptop that was
            // put to sleep. If its machine is gone, the connection to it breaks at some point.)
            let silent = inner
                .others()
                .filter(|&node| node != 0)
                .find(|node| u128::from(since(node)) > silence.as_millis());
            // (Somebody may just have said that they aren't to be watched.)
            if let Some(node) = silent.filter(|_| inner.watch.on.load(Ordering::Acquire)) {
                let said_nothing = format!("nothing has been heard of node {node} for {} s", silence.as_secs_f64());
                inner.failed(Some(node), said_nothing);
            }
        }
        drop(inner);
        std::thread::sleep((silence / SIGNS / 5).min(Duration::from_secs(1)));
    }
}

impl<M: Clone + Send + Serialize + DeserializeOwned + 'static> StrictLink<M> {
    /// The link for node `node` of `nodes`, which runs `shards` shards. `fields` has a codec for every field the
    /// runtime has, in the order they were added (see [`crate::field_codec`]). Connect it to a transport (built
    /// with [`Self::sink`]) with [`Self::attach`].
    pub fn new(node: u32, nodes: u32, shards: usize, fields: Vec<FieldCodec>) -> Self {
        Self {
            inner: Arc::new(Inner {
                node,
                nodes,
                shards,
                fields,
                transport: OnceLock::new(),
                app: OnceLock::new(),
                inbound: (0..shards).map(|_| Mutex::new(Vec::new())).collect(),
                sent: (0..nodes).map(|_| AtomicU64::new(0)).collect(),
                bytes_sent: (0..nodes).map(|_| AtomicU64::new(0)).collect(),
                app_received: AtomicU64::new(0),
                received: (0..nodes).map(|_| AtomicU64::new(0)).collect(),
                round: AtomicU64::new(0),
                waited_ns: AtomicU64::new(0),
                round_waited_ns: AtomicU64::new(0),
                network_ns: AtomicU64::new(0),
                closing: AtomicBool::new(false),
                best_effort: AtomicBool::new(false),
                called: AtomicBool::new(false),
                timeliness: Mutex::new((0..nodes).map(|_| Timeliness::default()).collect()),
                state: Mutex::new(State::default()),
                changed: Condvar::new(),
                watch: Watch {
                    on: AtomicBool::new(false),
                    silence: Mutex::new(SILENCE),
                    started: AtomicBool::new(false),
                    began: Instant::now(),
                    heard: (0..nodes).map(|_| AtomicU64::new(0)).collect(),
                },
            }),
        }
    }

    /// Where the transport should deliver this node's frames.
    pub fn sink(&self) -> Arc<dyn FrameSink> {
        Arc::new(Sink {
            inner: Arc::clone(&self.inner),
        })
    }

    /// Connects the link to its transport.
    ///
    /// # Panics
    /// If it already has one.
    pub fn attach(&self, transport: Arc<dyn Transport>) {
        assert!(self.inner.transport.set(transport).is_ok(), "link already attached");
    }

    /// Handles application frames from other nodes (see [`Self::send_app`]). Set it before frames arrive.
    pub fn on_app(&self, handler: AppHandler) {
        let _ = self.inner.app.set(handler);
    }

    /// Sends application data (emitted events, control) to node `to`, in order with this node's other frames to it.
    pub fn send_app(&self, to: u32, bytes: Vec<u8>) {
        self.send_frame(to, &Frame::<M>::App(bytes));
    }

    /// This node.
    pub fn node(&self) -> u32 {
        self.inner.node
    }

    /// Number of nodes.
    pub fn nodes(&self) -> u32 {
        self.inner.nodes
    }

    /// Traffic and waiting so far.
    pub fn stats(&self) -> LinkStats {
        let i = &self.inner;
        LinkStats {
            sent: i.sent.iter().map(|c| c.load(Ordering::Relaxed)).collect(),
            received: i.received.iter().map(|r| r.load(Ordering::Relaxed)).sum(),
            bytes_sent: i.bytes_sent.iter().map(|c| c.load(Ordering::Relaxed)).collect(),
            app_received: i.app_received.load(Ordering::Relaxed),
            rounds: i.round.load(Ordering::Relaxed),
            waited: Duration::from_nanos(i.waited_ns.load(Ordering::Relaxed)),
            network: Duration::from_nanos(i.network_ns.load(Ordering::Relaxed)),
            failure: i.lock().failure.clone(),
            arrivals: i
                .timeliness
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .map(|t| Arrivals {
                    events: t.events,
                    late: t.late,
                    max_late: t.lateness.max(),
                    p99_late: if t.late > 0 {
                        t.lateness.quantile(0.99)
                    } else {
                        Duration::ZERO
                    },
                })
                .collect(),
            lockstep: !i.best_effort.load(Ordering::Relaxed),
        }
    }

    /// Chooses how windows are agreed, for the runs from now on (every node must choose the same, between runs):
    /// lockstep (exact: every window waits for every node) or best effort (each node follows its own copy of the
    /// coordinator's clock; events that arrive too late are delivered late and counted).
    pub fn set_lockstep(&self, lockstep: bool) {
        self.inner.best_effort.store(!lockstep, Ordering::Release);
    }

    /// The cluster has failed (a connection broke): why.
    pub fn failure(&self) -> Option<String> {
        self.inner.lock().failure.clone()
    }

    /// The cluster has failed because this node was lost.
    pub fn lost(&self) -> Option<u32> {
        self.inner.lock().lost
    }

    /// From now on, or no longer: a node other than 0 that nothing has been heard of for a while ([`SILENCE`]) counts as lost,
    /// here and on every other node. The coordinator says so: when a run begins, for example, and no longer when it's paused (a laptop
    /// that is put to sleep then doesn't end it).
    pub fn watch(&self, on: bool) {
        self.inner.set_watching(on);
        self.inner
            .others()
            .for_each(|node| self.send_frame(node, &Frame::Watch(on)));
    }

    /// How long that takes on this node (for tests: otherwise [`SILENCE`]). Set it before it's watching.
    pub fn set_silence(&self, silence: Duration) {
        *self.inner.watch.silence.lock().unwrap_or_else(|p| p.into_inner()) = silence;
    }

    /// This node can't go on: ends the run everywhere, for this reason.
    pub fn give_up(&self, why: String) {
        self.inner.fail(why);
    }

    /// The node is leaving the cluster: a run waiting for the others ends, and connections closing from now on
    /// aren't reported as failures.
    pub fn close(&self) {
        self.inner.closing.store(true, Ordering::Release);
        self.inner
            .lock()
            .failure
            .get_or_insert_with(|| "this node left the cluster".into());
        self.inner.changed.notify_all();
    }

    fn send_frame(&self, to: u32, frame: &Frame<M>) {
        self.inner.send_frame(to, frame);
    }

    /// Waits for the other nodes (calling `idle`) until `ready` holds or the cluster fails. Returns `false` on failure.
    fn wait(&self, idle: &mut dyn FnMut(), ready: impl FnMut(&mut State) -> bool) -> bool {
        let started = std::time::Instant::now();
        let ok = self.wait_until(idle, ready);
        let waited = started.elapsed().as_nanos() as u64;
        self.inner.waited_ns.fetch_add(waited, Ordering::Relaxed);
        self.inner.round_waited_ns.fetch_add(waited, Ordering::Relaxed);
        ok
    }

    fn wait_until(&self, idle: &mut dyn FnMut(), mut ready: impl FnMut(&mut State) -> bool) -> bool {
        let mut state = self.inner.lock();
        loop {
            if ready(&mut state) {
                return true;
            }
            if state.failure.is_some() {
                return false;
            }
            let (s, _) = self
                .inner
                .changed
                .wait_timeout(state, Duration::from_millis(1))
                .unwrap_or_else(|p| p.into_inner());
            drop(s);
            idle();
            state = self.inner.lock();
        }
    }

    /// Waits until every event this node should have by now has arrived: from each node, as many as it has sent.
    fn wait_for_events(&self, expected: &[u64], idle: &mut dyn FnMut()) -> bool {
        let received = &self.inner.received;
        self.wait(idle, |_| {
            expected
                .iter()
                .zip(received)
                .all(|(&e, r)| r.load(Ordering::Acquire) >= e)
        })
    }
}

impl<M: Clone + Send + Serialize + DeserializeOwned + 'static> Link<M> for StrictLink<M> {
    fn send(&self, node: u32, events: Vec<Remote<M>>) {
        if events.is_empty() {
            return;
        }
        let count = events.len() as u64;
        let wire = events
            .into_iter()
            .map(|e| encode_event(e, &self.inner.fields))
            .collect();
        // Count before sending, so a report never claims fewer events than are on their way.
        self.inner.sent[node as usize].fetch_add(count, Ordering::AcqRel);
        self.send_frame(node, &Frame::Events(wire));
    }

    fn receive(&self, shard: u16, sink: &mut dyn FnMut(OrderKey, RemoteItem<M>) -> SimDuration) {
        let events = std::mem::take(
            &mut *self.inner.inbound[usize::from(shard)]
                .lock()
                .unwrap_or_else(|p| p.into_inner()),
        );
        if events.is_empty() {
            return;
        }
        let mut timeliness = self.inner.timeliness.lock().unwrap_or_else(|p| p.into_inner());
        for (from, key, item) in events {
            let late = sink(key, item);
            if let Some(t) = timeliness.get_mut(from as usize) {
                t.events += 1;
                if !late.is_zero() {
                    t.late += 1;
                    t.lateness.record(Duration::from_nanos(late.as_nanos()));
                }
            }
        }
    }

    fn is_lockstep(&self) -> bool {
        !self.inner.best_effort.load(Ordering::Acquire)
    }

    fn decide(
        &self,
        report: WindowReport,
        decide: &dyn Fn(WindowReport, &mut dyn FnMut()) -> WindowDecision,
        idle: &mut dyn FnMut(),
    ) -> WindowDecision {
        let inner = &self.inner;
        if inner.best_effort.load(Ordering::Acquire) {
            // Each node follows its own copy of the clock; nothing to agree.
            return if inner.lock().failure.is_some() {
                WindowDecision::STOP
            } else {
                decide(report, idle)
            };
        }
        let round = inner.round.fetch_add(1, Ordering::AcqRel);
        let sent: Vec<u64> = inner.sent.iter().map(|c| c.load(Ordering::Acquire)).collect();
        let nodes = inner.nodes as usize;
        let waited = inner.round_waited_ns.swap(0, Ordering::Relaxed);

        if inner.node != 0 {
            self.send_frame(0, &Frame::report(round, report, sent, waited));
            let mut go = None;
            if !self.wait(idle, |state| {
                go = state.gos.remove(&round);
                go.is_some()
            }) {
                return WindowDecision::STOP;
            }
            let (decision, expected) = go.expect("waited for it");
            if !self.wait_for_events(&expected, idle) {
                return WindowDecision::STOP;
            }
            return decision;
        }

        // The coordinator: gather every node's report for this round.
        inner.lock().reports.entry(round).or_insert_with(|| vec![None; nodes])[0] = Some(NodeReport {
            window: report,
            sent,
            waited,
        });
        let mut all = Vec::new();
        if !self.wait(idle, |state| {
            let ready = state.reports.get(&round).is_some_and(|r| r.iter().all(Option::is_some));
            if ready {
                all = state
                    .reports
                    .remove(&round)
                    .expect("present")
                    .into_iter()
                    .flatten()
                    .collect();
            }
            ready
        }) {
            // Tell whoever is still there to stop too.
            for node in 1..inner.nodes {
                self.send_frame(node, &Frame::go(round, WindowDecision::STOP, Vec::new()));
            }
            return WindowDecision::STOP;
        }
        // The node that was busy for longest waited only for the network.
        let network = all.iter().map(|r| r.waited).min().unwrap_or(0);
        inner.network_ns.fetch_add(network, Ordering::Relaxed);
        let reduced = all.iter().fold(
            WindowReport {
                next: SimTime::MAX,
                lookahead: SimDuration::MAX,
                stop: false,
            },
            |acc, r| WindowReport {
                next: acc.next.min(r.window.next),
                lookahead: acc.lookahead.min(r.window.lookahead),
                stop: acc.stop || r.window.stop,
            },
        );
        let decision = decide(reduced, idle);
        // (`all` is in node order.)
        let expected = |to: usize| all.iter().map(|r| r.sent[to]).collect::<Vec<u64>>();
        for node in 1..nodes {
            self.send_frame(node as u32, &Frame::go(round, decision, expected(node)));
        }
        if !self.wait_for_events(&expected(0), idle) {
            return WindowDecision::STOP;
        }
        decision
    }

    fn meet(&self, at: SimTime) -> Option<(SimTime, SimTime)> {
        let inner = &self.inner;
        let others = inner.nodes as usize - 1;
        let here = {
            let state = inner.lock();
            (state.run, state.point)
        };
        for node in (0..inner.nodes).filter(|&n| n != inner.node) {
            let sent = inner.sent[node as usize].load(Ordering::Acquire);
            self.send_frame(
                node,
                &Frame::Here {
                    run: here.0,
                    point: here.1,
                    at: at.as_nanos(),
                    sent,
                },
            );
        }
        // (Everyone comes, or for all who do, someone is missing: a node that leaves a run doesn't come to later meetings.)
        let mut all = None;
        let mut idle = || {};
        self.wait_until(&mut idle, |state| {
            let came: &[_] = state.here.get(&here).map_or(&[], Vec::as_slice);
            if came.len() == others {
                all = Some(came.to_vec());
                return true;
            }
            let missing = |node: &u32| !came.iter().any(|(from, ..)| from == node);
            let left = state.over.iter().filter(|&(_, &run)| run >= here.0);
            left.map(|(node, _)| node).any(missing)
        });
        {
            let mut state = inner.lock();
            state.here.remove(&here);
            state.point += 1;
            inner.called.store(state.is_called(), Ordering::Release);
        }
        let all = all?;
        let received = |from: u32| inner.received[from as usize].load(Ordering::Acquire);
        let complete = self.wait_until(&mut idle, |_| all.iter().all(|&(from, _, sent)| received(from) >= sent));
        let times = all.iter().map(|&(_, at, _)| at);
        complete.then(|| times.fold((at, at), |(first, last), at| (first.min(at), last.max(at))))
    }

    fn is_called(&self) -> bool {
        self.inner.called.load(Ordering::Acquire)
    }

    fn begins(&self) {
        let mut state = self.inner.lock();
        state.run += 1;
        state.point = 0;
        let run = state.run;
        state.here.retain(|&(of, _), _| of >= run);
        self.inner.called.store(state.is_called(), Ordering::Release);
    }

    fn ends(&self) {
        let run = self.inner.lock().run;
        for node in (0..self.inner.nodes).filter(|&n| n != self.inner.node) {
            self.send_frame(node, &Frame::Over { run });
        }
    }
}

struct Sink<M> {
    inner: Arc<Inner<M>>,
}

impl<M: Clone + Send + Serialize + DeserializeOwned + 'static> FrameSink for Sink<M> {
    fn on_frame(&self, from: u32, bytes: &[u8]) {
        let inner = &self.inner;
        inner.watch.heard_of(from);
        let frame: Frame<M> = match postcard::from_bytes(bytes) {
            Ok(f) => f,
            Err(e) => return inner.fail(format!("undecodable frame from node {from}: {e}")),
        };
        match frame {
            Frame::Events(events) => {
                let count = events.len() as u64;
                let mut per_shard: Vec<Vec<(u32, OrderKey, RemoteItem<M>)>> =
                    (0..inner.shards).map(|_| Vec::new()).collect();
                for event in &events {
                    let key = OrderKey::from(&event.key);
                    let shards = if event.shard == ALL_SHARDS {
                        0..inner.shards
                    } else {
                        let s = usize::from(event.shard);
                        s..s + 1
                    };
                    for shard in shards {
                        match (decode_item(&event.item, &inner.fields), per_shard.get_mut(shard)) {
                            (Some(item), Some(list)) => list.push((from, key, item)),
                            _ => return inner.fail(format!("bad event from node {from} for shard {shard}")),
                        }
                    }
                }
                for (shard, list) in per_shard.into_iter().enumerate() {
                    if !list.is_empty() {
                        inner.inbound[shard]
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .extend(list);
                    }
                }
                // Under the lock, so a waiter can't miss the change between checking the count and waiting.
                let state = inner.lock();
                if let Some(r) = inner.received.get(from as usize) {
                    r.fetch_add(count, Ordering::AcqRel);
                }
                drop(state);
                inner.changed.notify_all();
            }
            Frame::Report {
                round,
                next,
                lookahead,
                stop,
                sent,
                waited,
            } => {
                let nodes = inner.nodes as usize;
                if sent.len() != nodes || from as usize >= nodes {
                    return inner.fail(format!("bad report from node {from}"));
                }
                let window = WindowReport {
                    next: SimTime::from_nanos(next),
                    lookahead: SimDuration::from_nanos(lookahead),
                    stop,
                };
                inner.lock().reports.entry(round).or_insert_with(|| vec![None; nodes])[from as usize] =
                    Some(NodeReport { window, sent, waited });
                inner.changed.notify_all();
            }
            Frame::Go {
                round,
                start,
                end,
                lookahead,
                stop,
                save,
                expected,
            } => {
                let decision = WindowDecision {
                    start: SimTime::from_nanos(start),
                    end: SimTime::from_nanos(end),
                    lookahead: SimDuration::from_nanos(lookahead),
                    stop,
                    save,
                };
                inner.lock().gos.insert(round, (decision, expected));
                inner.changed.notify_all();
            }
            Frame::Here { run, point, at, sent } => {
                let mut state = inner.lock();
                if (run, point) >= (state.run, state.point) {
                    let came = state.here.entry((run, point)).or_default();
                    came.push((from, SimTime::from_nanos(at), sent));
                }
                inner.called.store(state.is_called(), Ordering::Release);
                drop(state);
                inner.changed.notify_all();
            }
            Frame::Over { run } => {
                inner.lock().over.insert(from, run);
                inner.changed.notify_all();
            }
            Frame::Alive => {}
            Frame::Watch(on) => inner.set_watching(on),
            // (The sender has told everyone.)
            Frame::Failed { lost, why } => drop(inner.note_failure(lost, why)),
            Frame::App(bytes) => {
                inner.app_received.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                if let Some(app) = inner.app.get() {
                    app(from, &bytes);
                }
            }
        }
    }

    fn on_failure(&self, peer: u32, error: String) {
        self.inner.failed(Some(peer), error);
    }
}
