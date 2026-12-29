//! The spikes of the last while, each with its exact time.
//!
//! An [overview](crate::Overview) counts all of a run's spikes, but not one by one. So each process (on a cluster: each
//! node) also keeps its own neurons' latest spikes, in memory, up to [`LIMIT`]: then the oldest go. Whoever looks
//! closely at a moment gets every spike of it ([`Session::spikes`](crate::Session::spikes)), and a moment can be saved as
//! a recording after it happened ([`Session::save_moment`](crate::Session::save_moment)). They stay where they were made
//! until somebody asks.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tempo_runtime::{SimDuration, SimTime};

/// Spikes are kept, and go, by slices of so much time, ns.
const SLICE: u64 = 100_000_000;

/// The most memory they take, in bytes: some 30 million spikes, or two minutes of 50,000 neurons at 5 Hz.
const LIMIT: usize = 256 << 20;

/// What a slice takes besides its spikes, about.
const SLICE_BYTES: usize = 64;

/// A spike: which neuron, and when from the start of its slice, ns.
type Spike = (u32, u32);

/// The spikes of a stretch of time, one by one (see [`Session::spikes`](crate::Session::spikes)).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpikeList {
    /// All of them are known from here on: as asked, or later if older ones aren't kept any more.
    pub from: SimTime,
    /// And until here (without it): as asked, or as far as the run has come.
    pub until: SimTime,
    /// How many there are.
    pub count: u64,
    /// Which neuron (index), and when, in the order of time. Empty if there are more than were asked for.
    pub spikes: Vec<(u32, SimTime)>,
}

/// The latest spikes of a run, kept as they are made.
pub(crate) struct RecentSpikes {
    store: Mutex<Store>,
}

struct Store {
    /// All spikes from here on are kept, ns.
    from: u64,
    /// By time, the latest last; without those in which nothing happened.
    slices: VecDeque<(u64, Arc<Vec<Spike>>)>,
    bytes: usize,
    limit: usize,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Store {
    fn add(&mut self, neuron: u32, at: u64) {
        if at < self.from {
            return;
        }
        let number = at / SLICE;
        // (Mostly the last one, or the one before it: the shards aren't all at the same time, but close.)
        let slice = match self.slices.iter().rposition(|s| s.0 <= number) {
            Some(place) if self.slices[place].0 == number => place,
            before => {
                let place = before.map_or(0, |b| b + 1);
                self.slices.insert(place, (number, Arc::default()));
                self.bytes += SLICE_BYTES;
                place
            }
        };
        // (While somebody reads it, this goes on with a copy.)
        let spikes = Arc::make_mut(&mut self.slices[slice].1);
        spikes.push((neuron, (at % SLICE) as u32));
        self.bytes += size_of::<Spike>();
        if spikes.len() == 1 {
            self.make_room();
        }
    }

    /// With a new slice: lets go of the oldest while there are too many, and of the room that finished ones have to spare.
    fn make_room(&mut self) {
        while self.bytes > self.limit
            && let Some((number, spikes)) = self.slices.pop_front()
        {
            self.bytes -= SLICE_BYTES + spikes.len() * size_of::<Spike>();
            self.from = (number + 1) * SLICE;
        }
        if let Some(finished) = self.slices.len().checked_sub(3)
            && let Some(spikes) = Arc::get_mut(&mut self.slices[finished].1)
        {
            spikes.shrink_to_fit();
        }
    }
}

impl RecentSpikes {
    pub(crate) fn new() -> Self {
        Self::with_limit(LIMIT)
    }

    fn with_limit(limit: usize) -> Self {
        Self {
            store: Mutex::new(Store {
                from: 0,
                slices: VecDeque::new(),
                bytes: 0,
                limit,
            }),
        }
    }

    pub(crate) fn add(&self, neuron: u32, at: SimTime) {
        lock(&self.store).add(neuron, at.as_nanos());
    }

    /// The run goes on from `at` (a saved one).
    pub(crate) fn begin_at(&self, at: SimTime) {
        lock(&self.store).from = at.as_nanos();
    }

    /// The spikes from `from` until `until` (without it, and at most `now`), if there are no more than `most`; in no
    /// particular order.
    pub(crate) fn read(&self, from: SimTime, until: SimTime, now: SimTime, most: u64) -> SpikeList {
        let until = until.min(now).as_nanos();
        let store = lock(&self.store);
        let from = from.as_nanos().max(store.from).min(until);
        // (With the store locked the shards wait, so only pointers are copied meanwhile.)
        let slices: Vec<_> = store
            .slices
            .iter()
            .filter(|(number, _)| (number + 1) * SLICE > from && number * SLICE < until)
            .cloned()
            .collect();
        drop(store);
        let asked = || {
            slices.iter().flat_map(|(number, spikes)| {
                let start = number * SLICE;
                spikes
                    .iter()
                    .map(move |&(neuron, after)| (neuron, start + u64::from(after)))
                    .filter(|&(_, at)| at >= from && at < until)
            })
        };
        let count = asked().count() as u64;
        SpikeList {
            from: SimTime::from_nanos(from),
            until: SimTime::from_nanos(until),
            count,
            spikes: if count > most {
                Vec::new()
            } else {
                asked().map(|(neuron, at)| (neuron, SimTime::from_nanos(at))).collect()
            },
        }
    }
}

impl SpikeList {
    /// What several processes know of the same stretch, together: as far as all of them know it. In the order of the
    /// spikes' times, and then of the neurons.
    pub(crate) fn together(parts: Vec<Self>, most: u64) -> Self {
        let from = parts.iter().map(|p| p.from).max().unwrap_or(SimTime::ZERO);
        let until = parts.iter().map(|p| p.until).min().unwrap_or(SimTime::ZERO);
        let whole = parts.iter().all(|p| p.count == p.spikes.len() as u64);
        let mut together = Self {
            from: from.min(until),
            until,
            count: parts.iter().map(|p| p.count).sum(),
            spikes: Vec::new(),
        };
        if !whole {
            return together;
        }
        together.spikes = parts.into_iter().flat_map(|p| p.spikes).collect();
        together.spikes.retain(|&(_, at)| at >= from && at < until);
        together.count = together.spikes.len() as u64;
        if together.count > most {
            together.spikes = Vec::new();
        }
        together.spikes.sort_unstable_by_key(|&(neuron, at)| (at, neuron));
        together
    }
}

/// A stretch from `from` until `until` in pieces of at most `piece`.
pub(crate) fn pieces(from: SimTime, until: SimTime, piece: SimDuration) -> impl Iterator<Item = (SimTime, SimTime)> {
    std::iter::successors(Some(from), move |&at| Some(at.saturating_add(piece)))
        .take_while(move |&at| at < until)
        .map(move |at| (at, at.saturating_add(piece).min(until)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    fn at(ms: u64) -> SimTime {
        SimTime::from_nanos(ms * MS)
    }

    fn times(list: &SpikeList) -> Vec<(u32, u64)> {
        let mut spikes: Vec<_> = list.spikes.iter().map(|&(n, t)| (n, t.as_nanos() / MS)).collect();
        spikes.sort_unstable();
        spikes
    }

    #[test]
    fn what_was_kept_is_read_to_the_nanosecond() {
        let recent = RecentSpikes::new();
        for (neuron, ns) in [
            (0, 0),
            (1, 99_999_999),
            (2, 100_000_000),
            (3, 250 * MS + 7),
            (4, 250 * MS + 8),
        ] {
            recent.add(neuron, SimTime::from_nanos(ns));
        }
        // (One that comes a little late.)
        recent.add(5, at(120));
        let all = recent.read(SimTime::ZERO, at(1_000), at(1_000), 100);
        assert_eq!((all.from, all.until, all.count), (SimTime::ZERO, at(1_000), 6));
        assert_eq!(times(&all), [(0, 0), (1, 99), (2, 100), (3, 250), (4, 250), (5, 120)]);
        let some = recent.read(at(100), SimTime::from_nanos(250 * MS + 8), at(1_000), 100);
        assert_eq!(
            times(&some),
            [(2, 100), (3, 250), (5, 120)],
            "from the first until the last, without it"
        );
        let so_far = recent.read(at(100), at(1_000), at(200), 100);
        assert_eq!((so_far.until, times(&so_far)), (at(200), vec![(2, 100), (5, 120)]));
        let many = recent.read(SimTime::ZERO, at(1_000), at(1_000), 5);
        assert_eq!((many.count, many.spikes.len()), (6, 0), "too many: only how many");
        let later = recent.read(at(2_000), at(3_000), at(1_000), 100);
        assert_eq!((later.from, later.until, later.count), (at(1_000), at(1_000), 0));
    }

    #[test]
    fn the_oldest_go_when_there_are_too_many() {
        let recent = RecentSpikes::with_limit(10 * SLICE_BYTES + 1_000 * size_of::<Spike>());
        for ms in 0..10_000 {
            recent.add((ms % 7) as u32, at(ms));
        }
        let kept = recent.read(SimTime::ZERO, at(10_000), at(10_000), u64::MAX);
        assert!((1_000..=1_100).contains(&kept.count), "{}", kept.count);
        assert_eq!(kept.from, at(10_000 - kept.count), "it says since when they are kept");
        assert_eq!(kept.count, kept.spikes.len() as u64);
        let bytes = lock(&recent.store).bytes;
        let slices = kept.count as usize / 100;
        assert_eq!(bytes, slices * SLICE_BYTES + 100 * slices * size_of::<Spike>());
        // One from a time that's gone doesn't come back.
        recent.add(0, at(10));
        assert_eq!(recent.read(SimTime::ZERO, at(10_000), at(10_000), 0).count, kept.count);
    }

    #[test]
    fn a_reader_doesnt_see_what_comes_after() {
        let recent = RecentSpikes::new();
        recent.add(0, at(10));
        let slice = Arc::clone(&lock(&recent.store).slices[0].1);
        recent.add(1, at(20));
        assert_eq!(slice.len(), 1);
        assert_eq!(recent.read(SimTime::ZERO, at(100), at(100), 9).count, 2);
    }

    #[test]
    fn what_nodes_know_goes_together_as_far_as_all_know_it() {
        let part = |from: u64, until: u64, spikes: &[(u32, u64)]| SpikeList {
            from: at(from),
            until: at(until),
            count: spikes.len() as u64,
            spikes: spikes.iter().map(|&(n, t)| (n, at(t))).collect(),
        };
        let parts = || {
            vec![
                part(0, 90, &[(0, 50), (0, 5), (0, 85)]),
                part(20, 80, &[(1, 60), (1, 50), (1, 21)]),
            ]
        };
        let together = SpikeList::together(parts(), 10);
        assert_eq!((together.from, together.until, together.count), (at(20), at(80), 4));
        assert_eq!(together.spikes, [(1, at(21)), (0, at(50)), (1, at(50)), (1, at(60))]);
        let many = SpikeList::together(parts(), 3);
        assert_eq!((many.count, many.spikes.len()), (4, 0));
        let mut missing = parts();
        missing[0].spikes.clear();
        assert_eq!(SpikeList::together(missing, 10).spikes, []);
    }

    #[test]
    fn a_stretch_in_pieces() {
        let of = |from, until| pieces(at(from), at(until), SimDuration::from_millis(100)).collect::<Vec<_>>();
        assert_eq!(of(50, 220), [(at(50), at(150)), (at(150), at(220))]);
        assert_eq!(of(50, 50), []);
    }
}
