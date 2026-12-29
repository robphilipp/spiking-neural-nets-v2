//! What viewers see of the weights.
//!
//! In a network that learns, weights change a million times a second, or far more. To tell of each change takes
//! longer than to make it, and no viewer can show them all. So the neurons tell of each only for a recording. For
//! viewers a [`WeightWatch`] has the weights themselves looked at, as often as the viewers take them: each shard
//! compares its neurons' with a copy of what was last told, and tells of those that are different, as one change
//! each. The changes then go the way of all events.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use spikes_network::{Event, NetworkParams, NeuronActor, Runtime, SimMsg};
use tempo_runtime::{ActorId, Control, Reply, SimTime, Visit};

use crate::network::NetworkInfo;
use crate::viewer::{Selection, ViewSettings};
use crate::watching::WEIGHT_BYTES;

/// Looking at the weights takes the shards at most one in so many parts of their time.
const SHARE_OF_TIME: u32 = 20;

/// Which neurons, by index.
type Mask = Arc<Vec<bool>>;

/// Tells viewers how the weights change, without having the neurons tell of every change.
pub(crate) struct WeightWatch {
    network: Arc<NetworkInfo>,
    control: Control<SimMsg, Event>,
    /// The neurons' switch for telling of every change.
    every_change: Arc<AtomicBool>,
    /// Whether the network is to tell of its weights at all.
    tells: bool,
    /// By shard.
    told: Arc<Vec<Mutex<Told>>>,
    state: Mutex<State>,
}

/// What was last told of the weights of a shard's neurons.
#[derive(Default)]
struct Told {
    neurons: Vec<Kept>,
}

struct Kept {
    id: ActorId,
    /// Its index in the network.
    index: usize,
    /// Its synapses' weights, if a viewer watches it.
    weights: Option<Vec<f32>>,
}

struct State {
    viewers: Vec<Watcher>,
    /// The neurons that any viewer watches, if any does.
    watched: Option<Mask>,
    /// The shards that are still to answer about the current look, and for which viewers it is.
    asked: Vec<Reply<Look>>,
    asked_for: Vec<u64>,
    /// What the others said.
    so_far: Look,
    /// Not to look again before.
    not_before: Instant,
}

/// A viewer that shows weights.
struct Watcher {
    id: u64,
    selection: Selection,
    mask: Mask,
    frame: Duration,
    /// When it was last looked for it, and is to be next.
    asked: Instant,
    due: Instant,
    /// Where the simulation was then, and how many looks in a row have found nothing new there. (After two there is
    /// nothing more: the first may have come before what was then going on, but not the second.)
    at: SimTime,
    nothing_new: u32,
}

/// What a shard found.
#[derive(Copy, Clone, Default)]
struct Look {
    changes: usize,
    took: Duration,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl WeightWatch {
    /// For the network that `rt` runs. Nobody watches yet.
    pub(crate) fn new(rt: &Runtime, network: Arc<NetworkInfo>, params: &NetworkParams) -> Self {
        params.weight_events.store(false, Ordering::Relaxed);
        Self {
            network,
            control: rt.control(),
            every_change: Arc::clone(&params.weight_events),
            tells: params.record_weights,
            told: Arc::new((0..rt.shards()).map(|_| Mutex::default()).collect()),
            state: Mutex::new(State {
                viewers: Vec::new(),
                watched: None,
                asked: Vec::new(),
                asked_for: Vec::new(),
                so_far: Look::default(),
                not_before: Instant::now(),
            }),
        }
    }

    /// Who wants what from now on. A recording gets every change, and the viewers with it.
    pub(crate) fn follow<'a>(&self, recording: bool, views: impl Iterator<Item = (u64, &'a ViewSettings)>) {
        self.every_change.store(recording, Ordering::Relaxed);
        let mut state = lock(&self.state);
        let State { viewers, watched, .. } = &mut *state;
        let mut before = std::mem::take(viewers);
        if self.tells && !recording {
            let now = Instant::now();
            for (id, settings) in views {
                let Some(mask) = settings.weights.mask(self.network.neurons.len()) else {
                    continue;
                };
                let same = before
                    .iter()
                    .position(|w| w.id == id && w.selection == settings.weights && w.frame == settings.frame);
                viewers.push(match same {
                    Some(i) => before.swap_remove(i),
                    None => Watcher {
                        id,
                        selection: settings.weights.clone(),
                        mask: Arc::new(mask),
                        frame: settings.frame,
                        asked: now,
                        due: now,
                        at: SimTime::ZERO,
                        nothing_new: 0,
                    },
                });
            }
        }
        let all = viewers.iter().map(|w| &w.mask).fold(None, |all: Option<Mask>, mask| {
            Some(match all {
                None => Arc::clone(mask),
                Some(mut all) => {
                    for (a, &m) in Arc::make_mut(&mut all).iter_mut().zip(&**mask) {
                        *a |= m;
                    }
                    all
                }
            })
        });
        if all == *watched {
            return;
        }
        watched.clone_from(&all);
        // What the weights are now is known: what counts are the changes from here.
        let (told, network) = (Arc::clone(&self.told), Arc::clone(&self.network));
        drop(self.control.visit(move |visit| {
            let mut told = lock(&told[visit.shard()]);
            told.watch(visit, &network, all.as_deref());
        }));
    }

    /// Has the weights looked at for the viewers that are due, unless that is still going on.
    pub(crate) fn tick(&self) {
        let mut state = lock(&self.state);
        if state.viewers.is_empty() || !state.answered() {
            return;
        }
        let now = Instant::now();
        if now < state.not_before {
            return;
        }
        let at = self.control.clock().sim_time();
        let mut due = Vec::new();
        for viewer in state.viewers.iter_mut().filter(|w| w.due <= now) {
            if viewer.at != at {
                viewer.at = at;
                viewer.nothing_new = 0;
            }
            if viewer.nothing_new < 2 {
                viewer.asked = now;
                viewer.due = now + viewer.frame;
                due.push((viewer.id, Arc::clone(&viewer.mask)));
            }
        }
        if due.is_empty() {
            return;
        }
        let masks: Vec<Mask>;
        (state.asked_for, masks) = due.into_iter().unzip();
        let (told, recording) = (Arc::clone(&self.told), Arc::clone(&self.every_change));
        state.asked = self.control.visit(move |visit| {
            // (Asked before a recording that has started since: it has every change already.)
            if recording.load(Ordering::Relaxed) {
                return Look::default();
            }
            lock(&told[visit.shard()]).look(visit, &masks)
        });
    }

    /// A frame of `viewer`, or a node's part of one, had so many weights, and is to take `room` bytes. With more, it gets
    /// them less often.
    pub(crate) fn shown(&self, viewer: u64, weights: usize, room: usize) {
        let bytes = weights * WEIGHT_BYTES;
        if bytes <= room {
            return;
        }
        if let Some(w) = lock(&self.state).viewers.iter_mut().find(|w| w.id == viewer) {
            let frames = u32::try_from(bytes.div_ceil(room.max(1))).unwrap_or(u32::MAX);
            w.due = w.due.max(w.asked + w.frame.saturating_mul(frames));
        }
    }

    /// Looks at all that is watched, once a run has ended: viewers are to have the weights it ended with.
    pub(crate) fn run_ended(&self, rt: &mut Runtime) {
        let Some(watched) = lock(&self.state).watched.clone() else {
            return;
        };
        let masks = [watched];
        rt.visit(|visit| lock(&self.told[visit.shard()]).look(visit, &masks));
    }
}

impl State {
    /// Whether the shards have all answered about the last look; takes note of what they said.
    fn answered(&mut self) -> bool {
        if self.asked.is_empty() {
            return true;
        }
        let so_far = &mut self.so_far;
        self.asked.retain(|reply| match reply.try_take() {
            Some(answer) => {
                let look = answer.unwrap_or_default();
                so_far.changes += look.changes;
                so_far.took = so_far.took.max(look.took);
                false
            }
            None => true,
        });
        if !self.asked.is_empty() {
            return false;
        }
        let look = std::mem::take(so_far);
        self.not_before = Instant::now() + look.took * SHARE_OF_TIME;
        for viewer in self.viewers.iter_mut().filter(|w| self.asked_for.contains(&w.id)) {
            viewer.nothing_new = if look.changes == 0 { viewer.nothing_new + 1 } else { 0 };
        }
        true
    }
}

impl Told {
    /// Keeps the weights of the neurons in `watched` from now on, and no others'.
    fn watch(
        &mut self,
        visit: &mut Visit<'_, NeuronActor, SimMsg, Event>,
        network: &NetworkInfo,
        watched: Option<&Vec<bool>>,
    ) {
        let Some(watched) = watched else {
            self.neurons = Vec::new();
            return;
        };
        let mut place = 0;
        visit.each(|neuron, visited| {
            if place == self.neurons.len() {
                self.neurons.push(Kept {
                    id: visited.id(),
                    index: network.index(visited.id()).map_or(usize::MAX, |i| i as usize),
                    weights: None,
                });
            }
            let kept = &mut self.neurons[place];
            place += 1;
            debug_assert_eq!(kept.id, visited.id(), "neurons stay where they are");
            if !watched.get(kept.index).is_some_and(|&w| w) {
                kept.weights = None;
            } else if kept.weights.is_none() {
                let mut weights = Vec::with_capacity(neuron.synapses.len());
                weights.extend(neuron.synapses.weights());
                kept.weights = Some(weights);
            }
        });
    }

    /// Tells of the weights that aren't what was last told, of the neurons in any of `masks`.
    fn look(&mut self, visit: &mut Visit<'_, NeuronActor, SimMsg, Event>, masks: &[Mask]) -> Look {
        let start = Instant::now();
        let mut changes = 0;
        let mut neurons = self.neurons.iter_mut();
        visit.each(|neuron, visited| {
            let Some(Kept { index, weights, .. }) = neurons.next() else {
                return;
            };
            let Some(weights) = weights else { return };
            if !masks.iter().any(|m| m[*index]) {
                return;
            }
            let mut tell = |synapse: usize, before: f32, after: f32| {
                let pre = neuron.pre.get(synapse);
                // (A pruned one has no sender any more.)
                if pre != ActorId::WORLD {
                    changes += 1;
                    visited.emit(Event::Weight {
                        synapse: synapse as u32,
                        pre,
                        before,
                        after,
                    });
                }
            };
            let mut now = neuron.synapses.weights().enumerate();
            for (told, (synapse, weight)) in weights.iter_mut().zip(&mut now) {
                if told.to_bits() != weight.to_bits() {
                    tell(synapse, *told, weight);
                    *told = weight;
                }
            }
            // Connections made since.
            for (synapse, weight) in now {
                tell(synapse, weight, weight);
                weights.push(weight);
            }
        });
        Look {
            changes,
            took: start.elapsed(),
        }
    }
}
