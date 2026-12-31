//! Live frames for viewers (app plan 01 §3).
//!
//! Each session has a [`Hub`] and one aggregator thread. The thread reads the runtime's bounded (lossy)
//! subscription, sorts each event into the pending frame of every viewer that wants it, and at each viewer's
//! frame deadline encodes the frame within the viewer's byte budget: exact spikes if they fit, else spike counts
//! per neuron, else per spatial cell. A viewer that reads too slowly loses frames (counted in the next one it
//! gets), but no weights: those wait for the next one. The simulation never waits. Viewers survive rebuilds: the hub
//! just switches to the new runtime's events. The weights that change aren't among the events unless the run is
//! recorded: the hub has them looked at for the viewers (see [`crate::weights`]). On a cluster the other nodes sort
//! their events themselves (see [`crate::watching`]), and the hub adds their parts.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use spikes_api::frame::{FrameBuilder, FrameHeader, Lod};
use spikes_network::{Event, Runtime};
use tempo_runtime::{ClockHandle, Emitted, EventStream, SimTime};

use crate::cluster::Coordinator;
use crate::network::NetworkInfo;
use crate::watching::{Masks, Part, Pending, Spikes, WEIGHT_BYTES, Wanted};
use crate::weights::WeightWatch;

/// Frames a viewer may have waiting before newer ones are dropped.
const VIEWER_QUEUE: usize = 3;
/// Batches the engine's subscription may hold before it drops events.
const SUBSCRIPTION_BATCHES: usize = 4096;
/// The longest the aggregator waits for events before checking deadlines.
const TICK: Duration = Duration::from_millis(2);

/// Which neurons a viewer wants data for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    /// Every neuron.
    All,
    /// These neurons (by index).
    Neurons(Vec<u32>),
    /// None.
    Nothing,
}

impl Selection {
    /// The neurons, to ask about each: of a network of `n`. `None` for none.
    pub(crate) fn mask(&self, n: usize) -> Option<Mask> {
        match self {
            Self::All => Some(Mask::All),
            Self::Nothing => None,
            Self::Neurons(list) => {
                let mut pages = Vec::new();
                for &i in list.iter().filter(|&&i| (i as usize) < n) {
                    let page = (i / PAGE) as usize;
                    if pages.len() <= page {
                        pages.resize(page + 1, None);
                    }
                    let bits = pages[page].get_or_insert_with(|| Box::new([0u64; PAGE as usize / 64]));
                    bits[(i % PAGE / 64) as usize] |= 1 << (i % 64);
                }
                Some(Mask::Some(pages))
            }
        }
    }
}

/// How many neurons a [`Mask`] keeps together.
const PAGE: u32 = 4_096;

/// Some of a network's neurons: quick to ask about each, and small however large the network is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Mask {
    All,
    /// A bit for each neuron, where there are any.
    Some(Vec<Option<Box<[u64; PAGE as usize / 64]>>>),
}

impl Mask {
    #[inline]
    pub(crate) fn has(&self, neuron: u32) -> bool {
        match self {
            Self::All => true,
            Self::Some(pages) => (pages.get((neuron / PAGE) as usize))
                .and_then(|page| page.as_ref())
                .is_some_and(|bits| bits[(neuron % PAGE / 64) as usize] >> (neuron % 64) & 1 != 0),
        }
    }

    /// Adds another's.
    pub(crate) fn add(&mut self, other: &Self) {
        let (Self::Some(pages), Self::Some(others)) = (&mut *self, other) else {
            *self = Self::All; // (One of them is.)
            return;
        };
        pages.resize(pages.len().max(others.len()), None);
        for (page, other) in pages.iter_mut().zip(others) {
            let Some(other) = other else { continue };
            match page {
                Some(bits) => bits.iter_mut().zip(&**other).for_each(|(b, o)| *b |= o),
                None => *page = Some(other.clone()),
            }
        }
    }

    /// The share of them that are `own` neurons (ascending) of the network's `n` (0 to 1).
    pub(crate) fn share(&self, own: &spikes_dna::NeuronRuns, n: usize) -> f64 {
        let (ours, all) = match self {
            Self::All => (own.len(), n),
            Self::Some(pages) => {
                let bits = (pages.iter().zip(0..)).flat_map(|(page, p)| {
                    let words = page.iter().flat_map(|bits| bits.iter().zip(0..));
                    words.flat_map(move |(&word, w)| {
                        (0..64)
                            .filter(move |b| word >> b & 1 != 0)
                            .map(move |b| p * PAGE + w * 64 + b)
                    })
                });
                bits.fold((0, 0), |(ours, all), i| {
                    (ours + usize::from(own.position(i).is_some()), all + 1)
                })
            }
        };
        ours as f64 / all.max(1) as f64
    }
}

/// What a viewer wants, and how much.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewSettings {
    /// Wall-clock time between frames.
    pub frame: Duration,
    /// Bytes per second the viewer can take; spikes switch to counts or cells to stay under it.
    pub budget_bytes_per_s: usize,
    /// Spikes from these neurons.
    pub spikes: Selection,
    /// Membrane potential, on every update, of these neurons (they are observed for as long as the session lives).
    pub membrane: Vec<u32>,
    /// Weight changes of synapses onto these neurons: the latest value per synapse, every frame or as often as the bytes
    /// per second allow.
    pub weights: Selection,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            frame: Duration::from_millis(16),
            budget_bytes_per_s: 4 << 20,
            spikes: Selection::All,
            membrane: Vec::new(),
            weights: Selection::All,
        }
    }
}

struct Slot {
    id: u64,
    settings: ViewSettings,
    masks: Masks,
    tx: SyncSender<Vec<u8>>,
    /// How many frames the viewer has waiting.
    waiting: Arc<AtomicUsize>,
    seq: u32,
    dropped_frames: u32,
    deadline: Instant,
    pending: Pending,
    last_t1: u64,
    /// There was no room for the latest frame in the viewer's queue: until there is, it doesn't know the present time.
    missed: bool,
}

impl Slot {
    fn configure(&mut self, settings: ViewSettings, n: usize) {
        self.masks = Masks::new(&settings, n);
        self.settings = settings;
    }

    /// The bytes a frame can take.
    fn room(&self) -> usize {
        (self.settings.budget_bytes_per_s as f64 * self.settings.frame.as_secs_f64()) as usize
    }
}

struct Source {
    stream: EventStream<Event>,
    clock: ClockHandle,
    network: Arc<NetworkInfo>,
}

/// A session's viewers and their aggregator.
pub(crate) struct Hub {
    session: u32,
    slots: Mutex<Vec<Slot>>,
    source: Mutex<Option<Source>>,
    /// How many threads wait to replace `source`. The aggregator holds its lock nearly all the time, and a lock goes to
    /// whoever asks first when it is free, not to whoever waited longest: it lets these go first.
    connecting: AtomicU32,
    next_id: AtomicU64,
    /// Time spent sorting events into viewers' pending frames and encoding frames.
    stats: FrameStatsCell,
    /// The latest simulation time the session reported (ns): the clock's progress doesn't cover a run that ends
    /// as fast as possible after its last event, or steps taken while not running.
    known_ns: AtomicU64,
    /// Whether a run is going: "behind the clock" is measured only then. Once a run ends its clock keeps going while
    /// the simulation doesn't, so a frame made after the end would show the time since the end as lag.
    running: AtomicBool,
    /// The lag of the latest frame made while running (f32 bits, ms): what frames show once the run has ended.
    lag_bits: AtomicU32,
    /// What the built network is told to report. (Taken after `slots`.)
    reports: Mutex<Option<Reports>>,
    recording: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Has a network report only what is used: weight changes for a recording or a viewer that shows weights (see
/// [`crate::weights`]), and on a cluster, of the other nodes' events what the viewers show (see [`crate::watching`]).
pub(crate) struct Reports {
    weights: Arc<WeightWatch>,
    cluster: Weak<Coordinator>,
}

impl Reports {
    pub(crate) fn new(weights: WeightWatch, cluster: Option<&Arc<Coordinator>>) -> Self {
        Self {
            weights: Arc::new(weights),
            cluster: cluster.map_or_else(Weak::new, Arc::downgrade),
        }
    }
}

impl Hub {
    /// A hub with its aggregator thread, which ends when the hub is dropped.
    pub(crate) fn start(session: u32) -> Arc<Self> {
        let hub = Arc::new(Self {
            session,
            slots: Mutex::new(Vec::new()),
            source: Mutex::new(None),
            connecting: AtomicU32::new(0),
            next_id: AtomicU64::new(0),
            known_ns: AtomicU64::new(0),
            running: AtomicBool::new(false),
            lag_bits: AtomicU32::new(0f32.to_bits()),
            stats: FrameStatsCell::default(),
            reports: Mutex::new(None),
            recording: AtomicBool::new(false),
        });
        let weak = Arc::downgrade(&hub);
        // If the thread can't start, viewers just get no frames.
        let _ = std::thread::Builder::new()
            .name(format!("session-{session}-frames"))
            .spawn(move || aggregate(&weak));
        hub
    }

    /// Tells the network what is wanted of it. Call with the slots locked, after changing them.
    fn tell_network(&self, slots: &[Slot]) {
        if let Some(reports) = &*lock(&self.reports) {
            let recording = self.recording.load(Ordering::Relaxed);
            reports
                .weights
                .follow(recording, slots.iter().map(|s| (s.id, &s.settings)));
            if let Some(cluster) = reports.cluster.upgrade() {
                cluster.want(Wanted {
                    recording,
                    views: slots.iter().map(|s| (s.id, s.settings.clone())).collect(),
                    seq: 0, // the coordinator's to give
                });
            }
        }
    }

    /// Whether the run is being recorded: a recording gets every event.
    pub(crate) fn set_recording(&self, on: bool) {
        let slots = lock(&self.slots);
        self.recording.store(on, Ordering::Relaxed);
        self.tell_network(&slots);
    }

    /// `rt`'s run has ended: tells the viewers what weights it ended with.
    pub(crate) fn tell_weights(&self, rt: &mut Runtime) {
        let weights = lock(&self.reports).as_ref().map(|r| Arc::clone(&r.weights));
        if let Some(weights) = weights {
            weights.run_ended(rt);
        }
    }

    /// Switches to a newly built runtime's events. `reports` is where to say what is wanted (nowhere for a replay).
    pub(crate) fn connect(&self, rt: &Runtime, network: Arc<NetworkInfo>, reports: Option<Reports>) {
        let n = network.neurons.len();
        // Swap the source and reset the viewers together, holding both locks in the aggregator's order (source,
        // then slots), so it never makes a frame from the old run's clock with the new run's bookkeeping.
        self.connecting.fetch_add(1, Ordering::AcqRel);
        let mut source = lock(&self.source);
        self.connecting.fetch_sub(1, Ordering::AcqRel);
        let mut slots = lock(&self.slots);
        for slot in slots.iter_mut() {
            let settings = slot.settings.clone();
            slot.configure(settings, n);
            slot.pending = Pending::default();
            // No frame has this end: the next frame goes out even if nothing happens, so viewers learn the new
            // time (a rebuilt network starts at 0; a replay can start anywhere).
            slot.last_t1 = u64::MAX;
        }
        *lock(&self.reports) = reports;
        self.tell_network(&slots);
        self.known_ns.store(0, Ordering::Relaxed);
        self.lag_bits.store(0f32.to_bits(), Ordering::Relaxed);
        *source = Some(Source {
            stream: rt.subscribe(SUBSCRIPTION_BATCHES),
            clock: rt.clock(),
            network,
        });
    }

    /// A node of the cluster sent what its neurons add to a viewer's next frame.
    pub(crate) fn part(&self, viewer: u64, part: Part) {
        // (The viewer may be gone by now.)
        if let Some(slot) = lock(&self.slots).iter_mut().find(|s| s.id == viewer) {
            slot.pending.part(part);
        }
    }

    /// The aggregator's timing so far.
    pub(crate) fn frame_stats(&self) -> FrameStats {
        let s = &self.stats;
        FrameStats {
            frames: s.frames.load(Ordering::Relaxed),
            events: s.events.load(Ordering::Relaxed),
            routing: Duration::from_nanos(s.route_ns.load(Ordering::Relaxed)),
            encoding: Duration::from_nanos(s.encode_ns.load(Ordering::Relaxed)),
            slowest_frame: Duration::from_nanos(s.max_encode_ns.load(Ordering::Relaxed)),
        }
    }

    /// A run started: frames measure how far it is behind the clock.
    pub(crate) fn run_started(&self) {
        self.running.store(true, Ordering::Release);
    }

    /// The run's simulation stopped (by itself or stopped): frames keep the lag it had while it went.
    pub(crate) fn run_ended(&self) {
        self.running.store(false, Ordering::Release);
    }

    /// How far the simulation (at `sim` ns) is behind `clock`, ms: measured while a run goes, else as it last was.
    fn lag_ms(&self, clock: &ClockHandle, sim: u64) -> f32 {
        if !self.running.load(Ordering::Acquire) {
            return f32::from_bits(self.lag_bits.load(Ordering::Relaxed));
        }
        let lag = clock.horizon().map_or(0.0, |h: SimTime| {
            h.since_start().as_nanos().saturating_sub(sim) as f32 / 1e6
        });
        self.lag_bits.store(lag.to_bits(), Ordering::Relaxed);
        lag
    }

    /// Records that simulation time has reached `t`.
    pub(crate) fn advance(&self, t: SimTime) {
        self.known_ns.fetch_max(t.since_start().as_nanos(), Ordering::Relaxed);
    }

    /// Every neuron some viewer wants membrane data for.
    pub(crate) fn membrane_neurons(&self) -> Vec<u32> {
        let set: HashSet<u32> = lock(&self.slots)
            .iter()
            .flat_map(|s| s.settings.membrane.iter().copied())
            .collect();
        set.into_iter().collect()
    }

    pub(crate) fn attach(self: &Arc<Self>, settings: ViewSettings, n: usize) -> Viewer {
        let (tx, rx) = sync_channel(VIEWER_QUEUE);
        let waiting = Arc::new(AtomicUsize::new(0));
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut slot = Slot {
            id,
            settings: settings.clone(),
            masks: Masks::default(),
            tx,
            waiting: Arc::clone(&waiting),
            seq: 0,
            dropped_frames: 0,
            deadline: Instant::now() + settings.frame,
            pending: Pending::default(),
            last_t1: 0,
            missed: false,
        };
        slot.configure(settings, n);
        let mut slots = lock(&self.slots);
        slots.push(slot);
        self.tell_network(&slots);
        drop(slots);
        Viewer {
            id,
            frames: rx,
            waiting,
            hub: Arc::downgrade(self),
        }
    }

    pub(crate) fn update(&self, id: u64, settings: ViewSettings, n: usize) {
        let mut slots = lock(&self.slots);
        if let Some(slot) = slots.iter_mut().find(|s| s.id == id) {
            slot.configure(settings, n);
        }
        self.tell_network(&slots);
    }

    fn detach(&self, id: u64) {
        let mut slots = lock(&self.slots);
        slots.retain(|s| s.id != id);
        self.tell_network(&slots);
    }
}

/// A live view of a session: frames arrive as encoded bytes (see `spikes_api::frame`). Dropping it detaches.
#[derive(Debug)]
pub struct Viewer {
    id: u64,
    frames: Receiver<Vec<u8>>,
    waiting: Arc<AtomicUsize>,
    hub: Weak<Hub>,
}

impl Viewer {
    /// The viewer's id within its session.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The next frame, waiting up to `timeout`.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<Vec<u8>> {
        self.taken(self.frames.recv_timeout(timeout).ok())
    }

    /// A frame if one is waiting.
    pub fn try_recv(&self) -> Option<Vec<u8>> {
        self.taken(self.frames.try_recv().ok())
    }

    fn taken(&self, frame: Option<Vec<u8>>) -> Option<Vec<u8>> {
        if frame.is_some() {
            self.waiting.fetch_sub(1, Ordering::AcqRel);
        }
        frame
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        if let Some(hub) = self.hub.upgrade() {
            hub.detach(self.id);
        }
    }
}

impl std::fmt::Debug for Hub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hub")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

fn aggregate(hub: &Weak<Hub>) {
    loop {
        let Some(hub) = hub.upgrade() else { return };
        while hub.connecting.load(Ordering::Acquire) > 0 {
            std::thread::sleep(Duration::from_micros(50));
        }
        let mut source = lock(&hub.source);
        // The lock is kept until the events are sorted: they belong to this source's network.
        let batch = match source.as_ref().map(|s| s.stream.recv_timeout(TICK)) {
            Some(Ok(batch)) => batch,
            Some(Err(_)) | None => {
                drop(source);
                std::thread::sleep(TICK); // no runtime (yet, or any more)
                source = lock(&hub.source);
                None
            }
        };
        let Some(source) = source.as_ref() else { continue };
        let mut slots = lock(&hub.slots);
        if let Some(batch) = batch {
            let t = Instant::now();
            for e in &batch {
                route(e, &source.network, &mut slots);
            }
            hub.stats.events.fetch_add(batch.len() as u64, Ordering::Relaxed);
            hub.stats
                .route_ns
                .fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
        let now = Instant::now();
        let dropped_events = u32::try_from(source.stream.dropped()).unwrap_or(u32::MAX);
        for slot in slots.iter_mut().filter(|s| s.deadline <= now) {
            slot.deadline = now + slot.settings.frame;
            let t = Instant::now();
            let known = hub.known_ns.load(Ordering::Relaxed);
            let sim = source.clock.sim_time().since_start().as_nanos().max(known);
            let lag_ms = hub.lag_ms(&source.clock, sim);
            // A bug in one frame must not end the session's frames for good: drop that frame and go on.
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                emit(hub.session, slot, source, dropped_events, known, lag_ms)
            }))
            .unwrap_or_else(|_| {
                eprintln!("spikes: a frame for session {} failed; it was dropped", hub.session);
                slot.pending = Pending::default();
                None
            });
            // (Weights that wait for room count as well.)
            let weights = made.as_ref().map_or(slot.pending.weights(), |made| made.weights);
            if let Some(reports) = &*lock(&hub.reports) {
                reports.weights.shown(slot.id, weights, slot.room());
            }
            if made.is_some() {
                let ns = t.elapsed().as_nanos() as u64;
                hub.stats.frames.fetch_add(1, Ordering::Relaxed);
                hub.stats.encode_ns.fetch_add(ns, Ordering::Relaxed);
                hub.stats.max_encode_ns.fetch_max(ns, Ordering::Relaxed);
            }
        }
        if let Some(reports) = &*lock(&hub.reports) {
            reports.weights.tick();
        }
    }
}

fn route(e: &Emitted<Event>, network: &NetworkInfo, slots: &mut [Slot]) {
    let Some(neuron) = network.index(e.src) else { return };
    let at = e.at.since_start().as_nanos();
    for slot in slots.iter_mut() {
        slot.pending.event(&slot.masks, neuron, at, &e.event);
    }
}

/// A frame that was made.
struct Made {
    /// How many weights are in it.
    weights: usize,
}

/// Encodes and sends a slot's frame, if there is one.
fn emit(
    session: u32,
    slot: &mut Slot,
    source: &Source,
    dropped_events: u32,
    known_ns: u64,
    lag_ms: f32,
) -> Option<Made> {
    let clock = &source.clock;
    let sim = clock.sim_time().since_start().as_nanos().max(known_ns);
    if slot.waiting.load(Ordering::Acquire) >= VIEWER_QUEUE {
        // No room for a frame: what would be in it is lost, except for the weights.
        if slot.pending.keep_weights() || sim != slot.last_t1 {
            slot.last_t1 = sim;
            slot.missed = true;
            slot.dropped_frames = slot.dropped_frames.saturating_add(1);
            slot.seq = slot.seq.wrapping_add(1);
        }
        return None;
    }
    if slot.pending.is_empty() && sim == slot.last_t1 && !slot.missed {
        return None;
    }
    slot.missed = false;
    let mut p = std::mem::take(&mut slot.pending);
    let weights = p.take_weights();
    // Simulation time can go back to zero (a rebuilt network): then the previous frame's end doesn't count.
    let previous = if sim < slot.last_t1 { sim } else { slot.last_t1 };
    let t0 = p.t_min.unwrap_or(previous).min(previous);
    let t1 = p.t_max.unwrap_or(0).max(sim).max(t0);
    slot.last_t1 = sim;
    let unit = (t1 - t0).div_ceil(u64::from(u32::MAX)).max(1);
    let offset = |t: u64| (t.saturating_sub(t0) / unit) as u32;

    // Spikes: exact if they fit the budget, else counts per neuron, else per cell. The budget is for section
    // payloads; the 64-byte header and 16-byte section headers are on top.
    let made = Made { weights: weights.len() };
    let fixed = p.membrane.len() * 12 + weights.len() * WEIGHT_BYTES + p.transitions.len() * 9;
    let room = slot.room().saturating_sub(fixed);
    let spikes = p.take_spikes(room, |i| source.network.cell(i));
    let lod = match spikes {
        Spikes::Exact(_) => Lod::Exact,
        Spikes::Counts(_) => Lod::Counts,
        Spikes::Cells(_) => Lod::Binned,
    };

    let speed = match clock.time_factor() {
        _ if clock.is_paused() => 0.0,
        None => f32::INFINITY,
        // What it achieves, if the clock gives way (auto slowdown).
        Some(f) => (clock.pace() / f) as f32,
    };
    let header = FrameHeader {
        session,
        seq: slot.seq,
        viewer: slot.id as u16,
        t0_ns: t0,
        t1_ns: t1,
        wall_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64),
        speed,
        lag_ms,
        lod,
        dropped_events,
        dropped_frames: slot.dropped_frames,
        time_unit_ns: u32::try_from(unit).unwrap_or(u32::MAX),
        ..FrameHeader::default()
    };
    let mut b = FrameBuilder::new(&header);
    match spikes {
        Spikes::Exact(spikes) => {
            if !spikes.is_empty() {
                let (n, t): (Vec<u32>, Vec<u32>) = spikes.iter().map(|&(n, t)| (n, offset(t))).unzip();
                b.spikes(&n, &t);
            }
        }
        Spikes::Counts(counts) => {
            let (n, c): (Vec<u32>, Vec<u16>) = counts
                .iter()
                .map(|(&n, &c)| (n, u16::try_from(c).unwrap_or(u16::MAX)))
                .unzip();
            b.spike_counts(&n, &c);
        }
        Spikes::Cells(cells) => {
            let (cell, c): (Vec<u32>, Vec<u32>) = cells.into_iter().unzip();
            b.spike_bins(&cell, &c);
        }
    }
    if !p.membrane.is_empty() {
        let n: Vec<u32> = p.membrane.iter().map(|m| m.0).collect();
        let t: Vec<u32> = p.membrane.iter().map(|m| offset(m.1)).collect();
        let v: Vec<f32> = p.membrane.iter().map(|m| m.2).collect();
        b.membrane(&n, &t, &v);
    }
    if !weights.is_empty() {
        let (keys, w): (Vec<(u32, u32)>, Vec<f32>) = weights.into_iter().unzip();
        let (post, syn): (Vec<u32>, Vec<u32>) = keys.into_iter().unzip();
        b.weights(&post, &syn, &w);
    }
    if !p.transitions.is_empty() {
        let n: Vec<u32> = p.transitions.iter().map(|x| x.0).collect();
        let t: Vec<u32> = p.transitions.iter().map(|x| offset(x.1)).collect();
        let tonic: Vec<bool> = p.transitions.iter().map(|x| x.2).collect();
        b.transitions(&n, &t, &tonic);
    }
    slot.waiting.fetch_add(1, Ordering::AcqRel);
    let _ = slot.tx.try_send(b.finish()); // (fails only if the viewer is going)
    slot.seq = slot.seq.wrapping_add(1);
    Some(made)
}

#[derive(Debug, Default)]
struct FrameStatsCell {
    frames: AtomicU64,
    events: AtomicU64,
    route_ns: AtomicU64,
    encode_ns: AtomicU64,
    max_encode_ns: AtomicU64,
}

/// How much work live frames cost (summed over all viewers of a session).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FrameStats {
    /// Frames encoded.
    pub frames: u64,
    /// Events taken from the runtime.
    pub events: u64,
    /// Time spent sorting events into viewers' pending frames.
    pub routing: Duration,
    /// Time spent encoding frames.
    pub encoding: Duration,
    /// The longest a single frame took to encode.
    pub slowest_frame: Duration,
}
