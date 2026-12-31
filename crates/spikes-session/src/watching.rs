//! What viewers want to see of a network's events, and what a cluster's nodes send for it.
//!
//! A large network makes more events than one machine can take in, and far more than a viewer can show. So a node
//! doesn't send its neurons' events to the coordinator. It sorts them by viewer itself ([`NodeViews`]), as the
//! coordinator does with its own, and sends each viewer's [`Part`]: every spike as long as that fits, else counts
//! per neuron or per spatial cell, and of the weights each synapse's latest. A part takes no more than the node's
//! share of the viewer's budget: with more to send, the node sends less often. So what reaches the coordinator
//! depends on what is looked at, not on the network's size.
//!
//! A recording needs every event: each node records its own, and the coordinator collects them after the run
//! ([`Coordinator::collect`](crate::cluster::Coordinator::collect)).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use spikes_dna::NeuronRuns;
use spikes_model::Transition;
use spikes_network::Event;
use tempo_runtime::{Emitted, Homes};

use crate::network::NetworkInfo;
use crate::viewer::{Mask, Selection, ViewSettings};
use crate::weights::WeightWatch;

/// Which neurons a viewer wants events of, by index.
#[derive(Default)]
pub(crate) struct Masks {
    spikes: Option<Mask>,
    membrane: Option<Mask>,
    weights: Option<Mask>,
}

impl Masks {
    /// For a network of `n` neurons.
    pub(crate) fn new(settings: &ViewSettings, n: usize) -> Self {
        Self {
            spikes: settings.spikes.mask(n),
            weights: settings.weights.mask(n),
            membrane: Selection::Neurons(settings.membrane.clone()).mask(n),
        }
    }

    /// The share of what is wanted that comes from `own` neurons (ascending) of the network's `n` (0 to 1): the largest of
    /// spikes, membrane potentials and weights.
    fn share(&self, own: &NeuronRuns, n: usize) -> f64 {
        [&self.spikes, &self.weights, &self.membrane]
            .into_iter()
            .flatten()
            .map(|mask| mask.share(own, n))
            .fold(0.0, f64::max)
    }
}

/// Events waiting for a viewer's next frame. Times are ns.
#[derive(Default)]
pub(crate) struct Pending {
    spikes: Vec<(u32, u64)>,
    /// Spikes that came as counts per neuron, or per cell.
    counts: BTreeMap<u32, u32>,
    cells: BTreeMap<u32, u32>,
    pub(crate) membrane: Vec<(u32, u64, f32)>,
    /// Weight changes `(neuron, synapse, weight)` in arrival order; a frame sends the latest per synapse. (Appending
    /// is cheap: a learning network makes far more weight changes than spikes, a million a second or more.)
    weights: Vec<(u32, u32, f32)>,
    /// So many changes are gone through for the latest ones when there are this many (0: not yet known).
    tidy_at: usize,
    pub(crate) transitions: Vec<(u32, u64, bool)>,
    pub(crate) t_min: Option<u64>,
    pub(crate) t_max: Option<u64>,
}

/// Spikes in as much detail as fits.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) enum Spikes {
    /// Each one: neuron, time.
    Exact(Vec<(u32, u64)>),
    /// How many by neuron.
    Counts(BTreeMap<u32, u32>),
    /// How many by spatial cell ([`NetworkInfo::cell`]).
    Cells(BTreeMap<u32, u32>),
}

/// What a weight takes up in a frame.
pub(crate) const WEIGHT_BYTES: usize = 12;

/// The fewest weight changes that are worth going through before a frame.
const TIDY_WEIGHTS: usize = 1 << 18;

impl Pending {
    fn time(&mut self, t: u64) {
        self.t_min = Some(self.t_min.map_or(t, |m| m.min(t)));
        self.t_max = Some(self.t_max.map_or(t, |m| m.max(t)));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.spikes.is_empty()
            && self.counts.is_empty()
            && self.cells.is_empty()
            && self.membrane.is_empty()
            && self.weights.is_empty()
            && self.transitions.is_empty()
    }

    /// Adds an event of `neuron` at `at`, if the viewer wants it.
    #[inline]
    pub(crate) fn event(&mut self, wanted: &Masks, neuron: u32, at: u64, event: &Event) {
        let wants = |mask: &Option<Mask>| mask.as_ref().is_some_and(|m| m.has(neuron));
        match *event {
            Event::Spike { at: spike } => {
                if wants(&wanted.spikes) {
                    let t = spike.since_start().as_nanos();
                    self.spikes.push((neuron, t));
                    self.time(t);
                }
            }
            Event::Membrane { mv } => {
                if wants(&wanted.membrane) {
                    self.membrane.push((neuron, at, mv));
                    self.time(at);
                }
            }
            Event::Weight { synapse, after, .. } => {
                if wants(&wanted.weights) {
                    self.weights.push((neuron, synapse, after));
                    self.time(at);
                }
            }
            Event::Transition(t) => {
                self.transitions.push((neuron, at, t == Transition::StartedTonic));
                self.time(at);
            }
        }
    }

    /// Adds what a node sent.
    pub(crate) fn part(&mut self, part: Part) {
        if let Some((first, last)) = part.times {
            self.time(first);
            self.time(last);
        }
        match part.spikes {
            Spikes::Exact(mut spikes) => self.spikes.append(&mut spikes),
            Spikes::Counts(counts) => add(&mut self.counts, counts),
            Spikes::Cells(cells) => add(&mut self.cells, cells),
        }
        self.membrane.extend(part.membrane);
        self.weights
            .extend(part.weights.into_iter().map(|((n, s), w)| (n, s, w)));
        self.transitions.extend(part.transitions);
    }

    /// Takes out the spikes, in as much detail as `room` bytes of a frame hold and they came with.
    pub(crate) fn take_spikes(&mut self, room: usize, cell: impl Fn(u32) -> u32) -> Spikes {
        let spikes = std::mem::take(&mut self.spikes);
        let mut counts = std::mem::take(&mut self.counts);
        let mut binned = std::mem::take(&mut self.cells);
        if counts.is_empty() && binned.is_empty() && column_bytes(spikes.len(), 4) * 2 <= room {
            return Spikes::Exact(spikes);
        }
        for (n, _) in spikes {
            *counts.entry(n).or_default() += 1;
        }
        if binned.is_empty() && column_bytes(counts.len(), 4) + column_bytes(counts.len(), 2) <= room {
            return Spikes::Counts(counts);
        }
        for (n, c) in counts {
            *binned.entry(cell(n)).or_default() += c;
        }
        Spikes::Cells(binned)
    }

    /// Takes out each synapse's latest weight, ordered by neuron and synapse.
    pub(crate) fn take_weights(&mut self) -> Vec<((u32, u32), f32)> {
        self.tidy_at = 0;
        latest(std::mem::take(&mut self.weights))
    }

    /// How many changes of weights there are.
    pub(crate) fn weights(&self) -> usize {
        self.weights.len()
    }

    /// Drops all but the weights. Returns whether there was anything else.
    pub(crate) fn keep_weights(&mut self) -> bool {
        let kept = Self {
            weights: std::mem::take(&mut self.weights),
            tidy_at: self.tidy_at,
            ..Self::default()
        };
        let others = !self.is_empty();
        *self = kept;
        self.tidy();
        others
    }

    /// Keeps only the latest weights if many changes have come. (A frame that is long in coming would otherwise need
    /// more and more memory.)
    fn tidy(&mut self) {
        if self.weights.len() >= self.tidy_at.max(TIDY_WEIGHTS) {
            let weights = latest(std::mem::take(&mut self.weights));
            self.weights = weights.into_iter().map(|((n, s), w)| (n, s, w)).collect();
            self.tidy_at = 2 * self.weights.len();
        }
    }
}

fn add(to: &mut BTreeMap<u32, u32>, more: BTreeMap<u32, u32>) {
    if to.is_empty() {
        *to = more;
        return;
    }
    for (key, count) in more {
        *to.entry(key).or_default() += count;
    }
}

/// The latest weight of each synapse among `changes` (in arrival order), ordered by neuron and synapse.
fn latest(mut changes: Vec<(u32, u32, f32)>) -> Vec<((u32, u32), f32)> {
    // A stable sort keeps each synapse's changes in arrival order: the last of each run is the latest.
    changes.sort_by_key(|&(n, s, _)| (n, s));
    let mut out: Vec<((u32, u32), f32)> = Vec::with_capacity(changes.len());
    for (n, s, w) in changes {
        match out.last_mut() {
            Some((key, last)) if *key == (n, s) => *last = w,
            _ => out.push(((n, s), w)),
        }
    }
    out
}

/// A column's size in a frame: `count × width`, padded to 8 bytes.
pub(crate) fn column_bytes(count: usize, width: usize) -> usize {
    (count * width).div_ceil(8) * 8
}

/// What a node's neurons add to one of a viewer's next frames.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct Part {
    /// When the first and the last of it happened, ns.
    times: Option<(u64, u64)>,
    spikes: Spikes,
    membrane: Vec<(u32, u64, f32)>,
    weights: Vec<((u32, u32), f32)>,
    transitions: Vec<(u32, u64, bool)>,
}

impl Part {
    /// Takes what is pending, with the spikes in as much detail as fits in `room` bytes with the rest.
    fn take(pending: &mut Pending, room: usize, cell: impl Fn(u32) -> u32) -> Self {
        let weights = pending.take_weights();
        let mut part = Self {
            times: pending.t_min.zip(pending.t_max),
            spikes: Spikes::Exact(Vec::new()),
            membrane: std::mem::take(&mut pending.membrane),
            weights,
            transitions: std::mem::take(&mut pending.transitions),
        };
        part.spikes = pending.take_spikes(room.saturating_sub(part.bytes()), cell);
        *pending = Pending::default();
        part
    }

    /// About how much it takes in a frame.
    fn bytes(&self) -> usize {
        let spikes = match &self.spikes {
            Spikes::Exact(all) => all.len() * 8,
            Spikes::Counts(counts) => counts.len() * 6,
            Spikes::Cells(cells) => cells.len() * 8,
        };
        spikes + self.membrane.len() * 12 + self.weights.len() * WEIGHT_BYTES + self.transitions.len() * 9
    }
}

/// What the coordinator wants of the nodes' events.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub(crate) struct Wanted {
    /// Goes up with every change. (The coordinator says it both when a run starts and, over the mesh, whenever it
    /// changes, and the two can overtake each other.)
    pub(crate) seq: u64,
    /// The run is recorded: every change of a weight.
    pub(crate) recording: bool,
    /// What each viewer wants.
    pub(crate) views: Vec<(u64, ViewSettings)>,
}

/// What a node's coordinator wants, as it last said.
pub(crate) struct Wishes {
    weights: WeightWatch,
    latest: Mutex<Wanted>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Wishes {
    /// Nothing is wanted yet.
    pub(crate) fn new(weights: WeightWatch) -> Self {
        Self {
            weights,
            latest: Mutex::default(),
        }
    }

    pub(crate) fn weights(&self) -> &WeightWatch {
        &self.weights
    }

    pub(crate) fn set(&self, wanted: Wanted) {
        let mut latest = lock(&self.latest);
        if wanted.seq > latest.seq {
            self.weights.follow(
                wanted.recording,
                wanted.views.iter().map(|(id, settings)| (*id, settings)),
            );
            *latest = wanted;
        }
    }
}

/// What a node may send for a viewer, as a multiple of its neurons' share of the viewer's budget: activity isn't
/// spread evenly, and the coordinator can still leave out details when it knows it all.
const HEADROOM: f64 = 2.0;
/// What a node may send for a viewer at least, in bytes per second.
const LEAST_BYTES_PER_S: f64 = 16_384.0;
/// The most a node sends for a viewer at a run's end, in bytes. A part that is larger goes when its time comes.
const LAST_PART: usize = 16 << 20;

struct NodeView {
    id: u64,
    settings: ViewSettings,
    masks: Masks,
    /// The bytes a part can take.
    room: usize,
    pending: Pending,
    due: Instant,
}

/// A node's side of the coordinator's viewers.
pub(crate) struct NodeViews {
    network: Arc<NetworkInfo>,
    /// The neurons here (ascending).
    own: NeuronRuns,
    wishes: Arc<Wishes>,
    /// The number of the wishes it follows.
    seq: u64,
    views: Vec<NodeView>,
}

impl NodeViews {
    /// Of the neurons that `homes` has on this `node`.
    pub(crate) fn new(network: Arc<NetworkInfo>, homes: &Homes, node: u32, wishes: Arc<Wishes>) -> Self {
        let here = |id| homes.of(id).is_some_and(|home| home.0 == node);
        Self {
            own: network.ids().those(here),
            network,
            wishes,
            seq: 0,
            views: Vec::new(),
        }
    }

    /// Follows the coordinator's latest wishes.
    fn follow(&mut self) {
        let latest = lock(&self.wishes.latest);
        if latest.seq == self.seq {
            return;
        }
        let Wanted { seq, views, .. } = latest.clone();
        drop(latest);
        self.seq = seq;
        let mut old = std::mem::take(&mut self.views);
        for (id, settings) in views {
            // One that stays as it is goes on.
            let same = old.iter().position(|v| v.id == id && v.settings == settings);
            self.views.push(match same {
                Some(i) => old.swap_remove(i),
                None => {
                    let masks = Masks::new(&settings, self.network.neurons.len());
                    let share = masks.share(&self.own, self.network.neurons.len());
                    let rate = HEADROOM * share * settings.budget_bytes_per_s as f64;
                    let pending = old
                        .iter_mut()
                        .find(|v| v.id == id)
                        .map(|v| std::mem::take(&mut v.pending));
                    NodeView {
                        id,
                        masks,
                        room: (rate.max(LEAST_BYTES_PER_S) * settings.frame.as_secs_f64()) as usize,
                        due: Instant::now() + settings.frame,
                        settings,
                        pending: pending.unwrap_or_default(),
                    }
                }
            });
        }
    }

    /// Sorts the node's events into the viewers' next parts.
    pub(crate) fn add(&mut self, batch: &[Emitted<Event>]) {
        self.follow();
        if self.views.is_empty() {
            return;
        }
        for e in batch {
            let Some(neuron) = self.network.index(e.src) else {
                continue;
            };
            let at = e.at.since_start().as_nanos();
            for view in &mut self.views {
                view.pending.event(&view.masks, neuron, at, &e.event);
            }
        }
        for view in &mut self.views {
            view.pending.tidy();
        }
    }

    /// Passes on the parts that are due (at a run's end all of them, unless they're huge), each with its viewer. Then has
    /// the weights looked at for the next ones.
    pub(crate) fn send(&mut self, ended: bool, mut send: impl FnMut(u64, Part)) {
        let now = Instant::now();
        for view in &mut self.views {
            let due = view.due <= now || ended && view.pending.weights.len() * WEIGHT_BYTES <= LAST_PART;
            if view.pending.is_empty() || !due {
                continue;
            }
            let part = Part::take(&mut view.pending, view.room, |i| self.network.cell(i));
            // One that took the place of several (weights have no lower detail) waits as long as they'd have.
            let frames = part.bytes().div_ceil(view.room.max(1)).max(1);
            view.due = now + view.settings.frame * u32::try_from(frames).unwrap_or(u32::MAX);
            self.wishes.weights.shown(view.id, part.weights.len(), view.room);
            send(view.id, part);
        }
        self.wishes.weights.tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_sends_each_synapses_latest_weight_in_order() {
        let changes = vec![
            (2, 0, 0.1),
            (1, 5, 0.2),
            (2, 0, 0.3),
            (1, 1, 0.4),
            (1, 5, 0.5),
            (2, 0, 0.6),
        ];
        assert_eq!(latest(changes), vec![((1, 1), 0.4), ((1, 5), 0.5), ((2, 0), 0.6)]);
        assert!(latest(Vec::new()).is_empty());
    }

    #[test]
    fn a_node_knows_its_share_of_what_is_wanted() {
        let n = 100_000;
        let own: NeuronRuns = (0..1_000).chain(50_000..59_000).collect();
        let settings = |spikes, membrane: &[u32], weights| ViewSettings {
            spikes,
            membrane: membrane.to_vec(),
            weights,
            ..ViewSettings::default()
        };
        let share = |s: &ViewSettings| Masks::new(s, n).share(&own, n);
        assert_eq!(share(&settings(Selection::Nothing, &[], Selection::Nothing)), 0.0);
        assert_eq!(share(&settings(Selection::All, &[], Selection::Nothing)), 0.1);
        let some = Selection::Neurons(vec![999, 1_000, 58_999, 70_000, 58_999, 200_000]);
        assert_eq!(share(&settings(some.clone(), &[], Selection::Nothing)), 0.5);
        assert_eq!(share(&settings(some.clone(), &[50_000], Selection::All)), 1.0);

        let mask = some.mask(n).unwrap();
        for i in (0..n as u32).chain([200_000, u32::MAX]) {
            assert_eq!(mask.has(i), [999, 1_000, 58_999, 70_000].contains(&i), "{i}");
        }
        let mut more = Selection::Neurons(vec![1_001, 90_000]).mask(n).unwrap();
        more.add(&mask);
        let both = Selection::Neurons(vec![999, 1_000, 1_001, 58_999, 70_000, 90_000]);
        assert_eq!(Some(&more), both.mask(n).as_ref());
        more.add(&Mask::All);
        assert_eq!(more, Mask::All);
        more.add(&mask);
        assert!(more == Mask::All && more.has(5));
    }

    /// Spikes that came in different detail are shown in the least, and none is lost.
    #[test]
    fn spikes_of_several_nodes_add_up_in_any_detail() {
        let cells = [0, 0, 7, 7];
        let part = |spikes| Part {
            times: Some((5, 9)),
            spikes,
            membrane: Vec::new(),
            weights: Vec::new(),
            transitions: Vec::new(),
        };
        let exact = || part(Spikes::Exact(vec![(0, 5), (2, 9)]));
        let counts = || part(Spikes::Counts([(1, 3), (2, 1)].into()));
        let binned = || part(Spikes::Cells([(7, 4)].into()));
        let merged = |parts: Vec<Part>, room| {
            let mut p = Pending::default();
            parts.into_iter().for_each(|part| p.part(part));
            assert_eq!((p.t_min, p.t_max), (Some(5), Some(9)));
            p.take_spikes(room, |n| cells[n as usize])
        };
        let all = usize::MAX;
        assert_eq!(merged(vec![exact()], all), Spikes::Exact(vec![(0, 5), (2, 9)]));
        assert_eq!(
            merged(vec![exact(), counts()], all),
            Spikes::Counts([(0, 1), (1, 3), (2, 2)].into())
        );
        assert_eq!(
            merged(vec![counts(), exact(), binned()], all),
            Spikes::Cells([(0, 4), (7, 6)].into())
        );
        assert_eq!(merged(vec![exact()], 0), Spikes::Cells([(0, 1), (7, 1)].into()));
    }

    /// Many weight changes between two parts are cut down to each synapse's latest.
    #[test]
    fn weights_that_wait_dont_pile_up() {
        let mut p = Pending::default();
        for i in 0..3 * TIDY_WEIGHTS as u32 {
            p.weights.push((i % 1000, 0, i as f32));
            p.tidy();
            assert!(p.weights.len() <= TIDY_WEIGHTS);
        }
        let weights = p.take_weights();
        assert_eq!(weights.len(), 1000);
        let n = 3 * TIDY_WEIGHTS as u32;
        assert!(
            weights
                .iter()
                .all(|&((i, _), w)| (w as u32) % 1000 == i && w as u32 >= n - 1000)
        );
    }
}
