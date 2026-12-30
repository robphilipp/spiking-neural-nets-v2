//! The whole run at a glance: how many spikes each small group of neurons made, and when.
//!
//! Live frames show the last seconds, and a recording keeps everything. An [`Overview`] is in between: small enough to
//! be kept of every run, from its start. The neurons are divided into tiles, each a few neighbors of one population,
//! and every spike is counted for its neuron's tile and the 10 ms it falls in, on the shard that made it, so none is
//! missed however fast the run is. On a cluster each node counts its own neurons' and keeps the counts; asked for an
//! overview, it answers with as many rows and columns as are to be shown, and the coordinator adds them up. So what
//! crosses the network depends on the size of the picture, not on that of the network or the length of the run.
//!
//! Counts are kept by the second, in three widths: 10 ms and 100 ms (packed: most are small, and silence takes nothing)
//! and the second as a whole. If the narrowest take more than [`NARROW_LIMIT`], the oldest go; then so long ago only
//! 100 ms and more can be told apart.
//!
//! The counts live as long as the built network. A recording has every spike: a replay's overview is made from them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use spikes_network::{Event, Runtime};
use tempo_runtime::{Emitted, SimDuration, SimTime};

use crate::SessionError;
use crate::network::NetworkInfo;
use crate::recent::RecentSpikes;

const MS: u64 = 1_000_000;
/// The widths kept, ns: narrow, middle, and a block of them (which is kept together).
const NARROW: u64 = 10 * MS;
const MIDDLE: u64 = 100 * MS;
const BLOCK: u64 = 1_000 * MS;
const NARROWS: usize = (BLOCK / NARROW) as usize;
const MIDDLES: usize = (BLOCK / MIDDLE) as usize;

/// A network has about so many tiles, unless that makes them larger than [`TILE_NEURONS`].
const TILES: usize = 256;
/// The most neurons in a tile.
const TILE_NEURONS: usize = 1_000;
/// The narrow counts kept, in bytes: hours of a network of thousands of neurons.
const NARROW_LIMIT: usize = 256 << 20;
/// The most columns and rows an overview can have.
const MOST_COLUMNS: u64 = 5_000;
const MOST_ROWS: usize = 2_000;

/// What to show of a run (see [`Session::overview`](crate::Session::overview)).
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OverviewQuery {
    /// From when; a column's start (else the start of the column it is in).
    pub from: SimTime,
    /// Until when at most; all of the run without it.
    pub to: Option<SimTime>,
    /// How much time each column covers: a multiple of 10 ms.
    pub bin: SimDuration,
    /// The most rows, unless there are more populations (each has one at least).
    pub rows: usize,
}

/// One row of an [`Overview`]: neighbors of one population.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverviewRow {
    /// The population's name (empty for neurons listed on their own).
    pub population: String,
    /// How many neurons the row stands for.
    pub neurons: u32,
}

/// How many spikes each group of neurons made in each stretch of time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    /// When the counting began: 0, or where a saved run went on. It can be within the first column.
    pub began: SimTime,
    /// When the first column starts.
    pub from: SimTime,
    /// Until when the spikes are counted: so far, or until the end of what was asked for. It can be within the last
    /// column.
    pub until: SimTime,
    /// How much time each column covers: as asked, or 100 ms if less isn't known any more of all of it.
    pub bin: SimDuration,
    /// Population by population; within one, from one end to the other along its longest side.
    pub rows: Vec<OverviewRow>,
    /// The spikes: all rows of the first column, then of the next.
    pub counts: Vec<u32>,
}

/// What a node adds to an overview: its neurons' spikes, in the same rows and columns.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct Counted {
    from: SimTime,
    until: SimTime,
    bin: SimDuration,
    counts: Vec<u32>,
}

/// The neurons in small groups of neighbors.
struct Tiles {
    count: usize,
    /// The most neurons in one.
    size: usize,
    /// In order: a population's name, and how many neurons each of its tiles has (as many as one can, but for the last).
    populations: Vec<(String, Vec<u32>)>,
    /// Where each population begins: its first neuron's place, and its first tile.
    starts: Vec<(u32, u32)>,
    /// Each neuron's place in the order they are in, tile by tile.
    places: Vec<u32>,
}

impl Tiles {
    /// The network's.
    fn new(network: &NetworkInfo) -> Self {
        let n = network.neurons.len();
        let size = n.div_ceil(TILES).clamp(1, TILE_NEURONS);
        let mut members: Vec<(String, Vec<u32>)> = Vec::new();
        let mut index = std::collections::HashMap::new();
        for neuron in network.neurons.iter() {
            let at = *index.entry(neuron.population).or_insert_with_key(|name| {
                members.push((name.clone(), Vec::new()));
                members.len() - 1
            });
            members[at].1.push(neuron.index);
        }
        let mut tiles = Self {
            count: 0,
            size,
            populations: Vec::with_capacity(members.len()),
            starts: Vec::with_capacity(members.len()),
            places: vec![0; n],
        };
        let mut place = 0;
        for (name, mut neurons) in members {
            along_the_longest_side(network, &mut neurons);
            tiles.starts.push((place, tiles.count as u32));
            for &i in &neurons {
                tiles.places[i as usize] = place;
                place += 1;
            }
            let sizes: Vec<u32> = neurons.chunks(size).map(|tile| tile.len() as u32).collect();
            tiles.count += sizes.len();
            tiles.populations.push((name, sizes));
        }
        tiles
    }

    /// The one that a neuron is in.
    fn of(&self, neuron: u32) -> u32 {
        let place = self.places[neuron as usize];
        let population = self.starts.partition_point(|&(first, _)| first <= place) - 1;
        let (first, tile) = self.starts[population];
        tile + (place - first) / self.size as u32
    }

    /// At most `rows` rows, each of as many tiles of a population as it takes: what they are, and each tile's.
    fn rows(&self, rows: usize) -> (Vec<OverviewRow>, Vec<u32>) {
        let count = |per_row: usize| -> usize { self.populations.iter().map(|p| p.1.len().div_ceil(per_row)).sum() };
        let most = self.populations.iter().map(|p| p.1.len()).max().unwrap_or(1);
        // (The fewest tiles per row that do; with all of them in one, there can't be fewer rows.)
        let (mut low, mut high) = (1, most.max(1));
        while low < high {
            let middle = usize::midpoint(low, high);
            if count(middle) <= rows {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        let mut shown = Vec::with_capacity(count(low));
        let mut row_of = Vec::with_capacity(self.count);
        for (name, sizes) in &self.populations {
            for tiles in sizes.chunks(low) {
                row_of.extend(tiles.iter().map(|_| shown.len() as u32));
                shown.push(OverviewRow {
                    population: name.clone(),
                    neurons: tiles.iter().sum(),
                });
            }
        }
        (shown, row_of)
    }
}

/// Puts neurons in the order of their places along the longest side of the box around them.
fn along_the_longest_side(network: &NetworkInfo, neurons: &mut [u32]) {
    let place = |i: u32| network.neurons.position(i).unwrap_or_default();
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for &i in neurons.iter() {
        for (a, x) in place(i).into_iter().enumerate() {
            low[a] = low[a].min(x);
            high[a] = high[a].max(x);
        }
    }
    let side = |a: usize| high[a] - low[a];
    // (The first of equally long ones.)
    let longest = (1..3).fold(0, |best, a| if side(a) > side(best) { a } else { best });
    neurons.sort_by(|&a, &b| place(a)[longest].total_cmp(&place(b)[longest]).then(a.cmp(&b)));
}

/// Counts in few bytes: small ones take one, and any number of zeros in a row two or three.
fn pack(counts: impl Iterator<Item = u32>) -> Box<[u8]> {
    let mut packed = Vec::new();
    let mut zeros = 0;
    for count in counts {
        if count == 0 {
            zeros += 1;
            continue;
        }
        if zeros > 0 {
            packed.push(0);
            put(&mut packed, zeros);
            zeros = 0;
        }
        put(&mut packed, count);
    }
    packed.into()
}

/// Seven bits to a byte, the lowest first; the highest bit says that more follow.
fn put(packed: &mut Vec<u8>, mut number: u32) {
    while number >= 0x80 {
        packed.push(number as u8 | 0x80);
        number >>= 7;
    }
    packed.push(number as u8);
}

/// Goes through the counts that aren't 0, each with its place.
fn unpack(packed: &[u8], mut each: impl FnMut(usize, u32)) {
    let mut bytes = packed.iter();
    let mut number = || -> Option<u32> {
        let mut number = 0;
        for shift in (0..).step_by(7) {
            let byte = *bytes.next()?;
            number |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                break;
            }
        }
        Some(number)
    };
    let mut place = 0;
    while let Some(count) = number() {
        if count == 0 {
            place += number().unwrap_or(0) as usize;
        } else {
            each(place, count);
            place += 1;
        }
    }
}

/// A second's counts, by tile and then time.
#[derive(Clone)]
struct Block {
    /// Until they are dropped.
    narrow: Option<Box<[u8]>>,
    middle: Box<[u8]>,
    whole: Box<[u32]>,
}

impl Block {
    fn new(narrow: &[u32]) -> Self {
        let sums = |of: usize| narrow.chunks(of).map(|c| c.iter().sum());
        Self {
            narrow: Some(pack(narrow.iter().copied())),
            middle: pack(sums(NARROWS / MIDDLES)),
            whole: sums(NARROWS).collect(),
        }
    }
}

/// A second that is being counted.
#[derive(Clone)]
struct Open {
    second: u64,
    /// Narrow ones, by tile and then time.
    counts: Vec<u32>,
}

/// The counts so far.
struct Store {
    tiles: usize,
    began: SimTime,
    /// At most two, the later one last: the shards aren't all at the same time, but less than a second apart.
    open: Vec<Open>,
    /// The seconds before those, by number; those without a spike are missing.
    done: BTreeMap<u64, Arc<Block>>,
    /// The bytes of the narrow counts, how many they can be, and the first second that still has them.
    narrow_bytes: usize,
    narrow_limit: usize,
    narrow_from: u64,
}

impl Store {
    fn add(&mut self, tile: u32, at: u64) {
        let second = at / BLOCK;
        let place = tile as usize * NARROWS + (at % BLOCK / NARROW) as usize;
        if let Some(open) = self.open.iter_mut().rev().find(|o| o.second == second) {
            open.counts[place] += 1;
            return;
        }
        // Another second begins; or one that was done had a latecomer.
        let mut counts = vec![0; self.tiles * NARROWS];
        if let Some(block) = self.done.remove(&second) {
            let narrow = block.narrow.as_deref().unwrap_or_default();
            self.narrow_bytes -= narrow.len();
            unpack(narrow, |i, count| counts[i] = count);
        }
        counts[place] += 1;
        self.open.push(Open { second, counts });
        self.open.sort_by_key(|o| o.second);
        if self.open.len() > 2 {
            let Open { second, counts } = self.open.remove(0);
            let block = Block::new(&counts);
            self.narrow_bytes += block.narrow.as_ref().map_or(0, |n| n.len());
            self.done.insert(second, Arc::new(block));
            self.keep_within_limit();
        }
    }

    fn keep_within_limit(&mut self) {
        while self.narrow_bytes > self.narrow_limit {
            let Some((&second, block)) = self.done.range_mut(self.narrow_from..).next() else {
                return;
            };
            self.narrow_from = second + 1;
            if let Some(dropped) = Arc::make_mut(block).narrow.take() {
                self.narrow_bytes -= dropped.len();
            }
        }
    }
}

/// The spikes of a run, counted as they are made.
pub(crate) struct SpikeCounts {
    tiles: Tiles,
    store: Mutex<Store>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl SpikeCounts {
    fn new(tiles: Tiles, narrow_limit: usize) -> Self {
        Self {
            store: Mutex::new(Store {
                tiles: tiles.count,
                began: SimTime::ZERO,
                open: Vec::new(),
                done: BTreeMap::new(),
                narrow_bytes: 0,
                narrow_limit,
                narrow_from: 0,
            }),
            tiles,
        }
    }

    /// Counts the spikes that `rt`'s neurons make from now on, and keeps the latest one by one.
    pub(crate) fn of_run(rt: &mut Runtime, network: &NetworkInfo) -> (Arc<Self>, Arc<RecentSpikes>) {
        let counts = Arc::new(Self::new(Tiles::new(network), NARROW_LIMIT));
        let recent = Arc::new(RecentSpikes::new());
        let ids = network.ids().clone();
        let (counting, keeping) = (Arc::clone(&counts), Arc::clone(&recent));
        rt.on_event(move |e: Emitted<Event>| {
            if let Event::Spike { at } = e.event
                && let Some(neuron) = ids.index(e.src)
            {
                lock(&counting.store).add(counting.tiles.of(neuron), at.as_nanos());
                keeping.add(neuron, at);
            }
        });
        (counts, recent)
    }

    /// Each neuron's place in the order that an overview's rows are in: a row's neurons follow those of the rows before
    /// it.
    pub(crate) fn places(&self) -> &[u32] {
        &self.tiles.places
    }

    /// Those of a recording, by neuron (index).
    pub(crate) fn of_recording(network: &NetworkInfo, spikes: impl Iterator<Item = (u32, SimTime)>) -> Arc<Self> {
        let counts = Self::new(Tiles::new(network), NARROW_LIMIT);
        let mut store = lock(&counts.store);
        for (neuron, at) in spikes {
            store.add(counts.tiles.of(neuron), at.as_nanos());
        }
        drop(store);
        Arc::new(counts)
    }

    /// The run goes on from `at` (a saved one).
    pub(crate) fn begin_at(&self, at: SimTime) {
        lock(&self.store).began = at;
    }

    /// The spikes until `now`, in the rows and columns asked for.
    pub(crate) fn read(&self, query: &OverviewQuery, now: SimTime) -> Result<Counted, SessionError> {
        let invalid = |why: String| Err(SessionError::Invalid(why));
        let mut bin = query.bin.as_nanos();
        if bin == 0 || !bin.is_multiple_of(NARROW) {
            return invalid("an overview's columns are a multiple of 10 ms wide".into());
        }
        if !(1..=MOST_ROWS).contains(&query.rows) {
            return invalid(format!("an overview has 1 to {MOST_ROWS} rows"));
        }
        let until = query.to.map_or(now, |to| to.min(now)).as_nanos();
        let store = lock(&self.store);
        let from = query.from.max(store.began).as_nanos();
        let seconds = from / BLOCK..until.div_ceil(BLOCK).max(from / BLOCK);
        if !bin.is_multiple_of(MIDDLE) && store.done.range(seconds.clone()).any(|(_, b)| b.narrow.is_none()) {
            bin = bin.next_multiple_of(MIDDLE);
        }
        let from = from / bin * bin;
        let columns = until.saturating_sub(from).div_ceil(bin);
        if columns > MOST_COLUMNS {
            return invalid(format!(
                "an overview has at most {MOST_COLUMNS} columns: use wider ones"
            ));
        }
        // (With the store locked the shards wait: that is only while this is copied, which is mostly pointers.)
        let done: Vec<(u64, Arc<Block>)> = store.done.range(seconds).map(|(&s, b)| (s, Arc::clone(b))).collect();
        let open = store.open.clone();
        drop(store);

        let (rows, row_of) = self.tiles.rows(query.rows);
        let mut counts = vec![0; columns as usize * rows.len()];
        // Adds what is in the part of a second that is `place` widths from its start, for the tile it's of.
        let mut add = |second: u64, width: u64, place: usize, count: u32| {
            let widths = (BLOCK / width) as usize;
            let at = second * BLOCK + (place % widths) as u64 * width;
            if let Some(column) = at.checked_sub(from).map(|t| t / bin).filter(|&c| c < columns) {
                counts[column as usize * rows.len() + row_of[place / widths] as usize] += count;
            }
        };
        for (second, block) in &done {
            if bin.is_multiple_of(BLOCK) {
                for (tile, &count) in block.whole.iter().enumerate() {
                    add(*second, BLOCK, tile, count);
                }
            } else if bin.is_multiple_of(MIDDLE) {
                unpack(&block.middle, |place, count| add(*second, MIDDLE, place, count));
            } else {
                let narrow = block.narrow.as_deref().unwrap_or_default();
                unpack(narrow, |place, count| add(*second, NARROW, place, count));
            }
        }
        for open in &open {
            for (place, &count) in open.counts.iter().enumerate().filter(|(_, c)| **c > 0) {
                add(open.second, NARROW, place, count);
            }
        }
        Ok(Counted {
            from: SimTime::from_nanos(from),
            until: SimTime::from_nanos(until.max(from)),
            bin: SimDuration::from_nanos(bin),
            counts,
        })
    }

    /// The answer to `query`, from what each node counted (this one first). If a node doesn't know as much as was asked
    /// for: how wide the columns have to be, to ask again.
    pub(crate) fn overview(&self, query: &OverviewQuery, nodes: &[Counted]) -> Result<Overview, SimDuration> {
        let here = &nodes[0];
        let widest = nodes.iter().map(|n| n.bin).max().unwrap_or(here.bin);
        if nodes.iter().any(|n| n.bin != widest) {
            return Err(widest);
        }
        // As far as every node has come.
        let until = nodes.iter().map(|n| n.until).min().unwrap_or(here.until);
        let shortest = nodes.iter().map(|n| n.counts.len()).min().unwrap_or(0);
        let mut counts = here.counts[..shortest].to_vec();
        for node in &nodes[1..] {
            for (sum, count) in counts.iter_mut().zip(&node.counts) {
                *sum += count;
            }
        }
        Ok(Overview {
            began: lock(&self.store).began,
            from: here.from,
            until,
            bin: widest,
            rows: self.tiles.rows(query.rows).0,
            counts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpacked(packed: &[u8], n: usize) -> Vec<u32> {
        let mut counts = vec![0; n];
        unpack(packed, |i, count| counts[i] = count);
        counts
    }

    #[test]
    fn counts_come_out_of_the_pack_as_they_went_in() {
        let mut counts = vec![0; 1_000];
        assert!(pack(counts.iter().copied()).is_empty());
        for (i, count) in [(0, 1), (1, 127), (2, 128), (300, u32::MAX), (301, 16_384), (998, 3)] {
            counts[i] = count;
        }
        let packed = pack(counts.iter().copied());
        assert_eq!(unpacked(&packed, 1_000), counts);
        assert_eq!(packed.len(), 1 + 1 + 2 + 3 + 5 + 3 + 3 + 1);
    }

    /// 600 neurons in a line, except that the last hundred are one by one and all in one place.
    fn network() -> NetworkInfo {
        let neurons: Vec<crate::NeuronInfo> = (0..600)
            .map(|index| crate::NeuronInfo {
                index,
                name: format!("n{index}"),
                population: ["a", "b", ""][index as usize / 250].into(),
                kind: "monostable_integrator",
                // (Within each population the later ones come first, along y.)
                position: if index < 500 {
                    [3.0, -f64::from(index), 0.0]
                } else {
                    [0.0; 3]
                },
                inhibitory: false,
                spike_mv: 1.0,
            })
            .collect();
        let ids = (0..600).map(|i| tempo_runtime::ActorId::from_raw(i + 1)).collect();
        NetworkInfo::replayed(neurons, Vec::new(), ids)
    }

    fn query(from_ms: u64, bin_ms: u64, rows: usize) -> OverviewQuery {
        OverviewQuery {
            from: SimTime::from_nanos(from_ms * MS),
            to: None,
            bin: SimDuration::from_millis(bin_ms),
            rows,
        }
    }

    /// A network's tiles, and which one each neuron is in.
    fn tiles_of(network: &NetworkInfo) -> (Tiles, Vec<u32>) {
        let tiles = Tiles::new(network);
        let of = (0..network.neurons.len() as u32).map(|i| tiles.of(i)).collect();
        (tiles, of)
    }

    #[test]
    fn neurons_are_grouped_by_population_and_place() {
        let (tiles, of) = tiles_of(&network());
        // 600 neurons in at most 256 tiles: 3 each, and what is left of a population is one more.
        assert_eq!(tiles.count, 84 + 84 + 34);
        assert_eq!((of[249], of[248], of[247], of[246], of[0]), (0, 0, 0, 1, 83));
        assert_eq!((of[499], of[250]), (84, 167));
        assert_eq!(
            (of[500], of[503], of[599]),
            (168, 169, 201),
            "in one place: as they are listed"
        );
        let place = |i: usize| tiles.places[i];
        assert_eq!(
            (place(249), place(248), place(0), place(499), place(599)),
            (0, 1, 249, 250, 599)
        );

        let sizes = |rows: usize| -> Vec<(String, u32)> {
            let (rows, _) = tiles.rows(rows);
            rows.into_iter().map(|r| (r.population, r.neurons)).collect()
        };
        assert_eq!(sizes(2_000).len(), 202);
        assert_eq!(sizes(202).len(), 202);
        assert_eq!(sizes(201).len(), 42 + 42 + 17);
        let few = [("a", 126), ("a", 124), ("b", 126), ("b", 124), ("", 100)];
        assert_eq!(sizes(5), few.map(|(name, n)| (name.to_string(), n)));
        // Every population has a row, however few are asked for.
        assert_eq!(sizes(1).len(), 3);
    }

    /// Spikes at random times, some seconds of silence among them.
    fn spikes() -> Vec<(u32, SimTime)> {
        let mut random = 7u64;
        let mut next = |below: u64| {
            random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((u128::from(random) * u128::from(below)) >> 64) as u64
        };
        let mut spikes: Vec<(u32, u64)> = (0..20_000)
            .map(|_| (next(600) as u32, next(12_345 * MS)))
            .filter(|(_, at)| !(3_000 * MS..6_000 * MS).contains(at))
            .collect();
        spikes.sort_by_key(|&(_, at)| at);
        assert!(spikes.first().unwrap().1 < 10 * MS && spikes.last().unwrap().1 > 12_335 * MS);
        spikes.into_iter().map(|(i, at)| (i, SimTime::from_nanos(at))).collect()
    }

    fn now() -> SimTime {
        SimTime::from_nanos(12_345 * MS)
    }

    /// What an overview has to be, counted one by one.
    fn expected(tiles: &Tiles, of: &[u32], query: &OverviewQuery) -> Vec<u32> {
        let (rows, row_of) = tiles.rows(query.rows);
        let bin = query.bin.as_nanos();
        let from = query.from.as_nanos() / bin * bin;
        let to = query.to.map_or(now(), |to| to.min(now())).as_nanos();
        let mut counts = vec![0; ((to - from).div_ceil(bin)) as usize * rows.len()];
        for (neuron, at) in spikes() {
            // (The narrowest that are counted are whole.)
            if (from..to.next_multiple_of(10 * MS)).contains(&at.as_nanos()) {
                let column = ((at.as_nanos() - from) / bin) as usize;
                counts[column * rows.len() + row_of[of[neuron as usize] as usize] as usize] += 1;
            }
        }
        counts
    }

    #[test]
    fn every_spike_is_counted_where_it_belongs_in_any_width() {
        let network = network();
        let (tiles, of) = tiles_of(&network);
        let counts = SpikeCounts::of_recording(&network, spikes().into_iter());
        for (from, bin, rows) in [
            (0, 10, 256),
            (0, 100, 40),
            (0, 1_000, 5),
            (0, 5_000, 5),
            (7_777, 30, 100),
            (2_500, 200, 256),
            (12_340, 10, 5),
        ] {
            let query = query(from, bin, rows);
            let read = counts.read(&query, now()).unwrap();
            assert_eq!(read.counts, expected(&tiles, &of, &query), "{query:?}");
            assert_eq!((read.until, read.bin), (now(), query.bin));
        }
        let part = OverviewQuery {
            to: Some(SimTime::from_nanos(8_100 * MS)),
            ..query(6_900, 100, 20)
        };
        assert_eq!(counts.read(&part, now()).unwrap().counts, expected(&tiles, &of, &part));
        // Nothing yet, or no more.
        assert!(counts.read(&query(0, 10, 5), SimTime::ZERO).unwrap().counts.is_empty());
        assert!(counts.read(&query(99_000, 10, 5), now()).unwrap().counts.is_empty());
    }

    #[test]
    fn spikes_that_come_late_are_counted_too() {
        let network = network();
        let mut late = spikes();
        late.reverse();
        let counts = SpikeCounts::of_recording(&network, late.into_iter());
        let on_time = SpikeCounts::of_recording(&network, spikes().into_iter());
        let query = query(0, 10, 256);
        assert_eq!(
            counts.read(&query, now()).unwrap(),
            on_time.read(&query, now()).unwrap()
        );
    }

    /// When the narrowest counts take too much, those longest ago go. Every spike still counts.
    #[test]
    fn long_ago_only_wider_columns_are_known() {
        let network = network();
        let (tiles, of) = tiles_of(&network);
        let filled = |limit: usize| {
            let counts = SpikeCounts::new(Tiles::new(&network), limit);
            for (neuron, at) in spikes() {
                lock(&counts.store).add(of[neuron as usize], at.as_nanos());
            }
            counts
        };
        let all = lock(&filled(usize::MAX).store).narrow_bytes;
        let counts = filled(all / 2);
        let kept = lock(&counts.store).narrow_bytes;
        assert!((all / 4..=all / 2).contains(&kept), "{kept} of {all} bytes");

        let read = counts.read(&query(0, 10, 30), now()).unwrap();
        assert_eq!(read.bin, SimDuration::from_millis(100));
        assert_eq!(read.counts, expected(&tiles, &of, &query(0, 100, 30)));
        let recent = query(11_000, 10, 30);
        let read = counts.read(&recent, now()).unwrap();
        assert_eq!((read.bin, read.counts), (recent.bin, expected(&tiles, &of, &recent)));

        // Two nodes, one of which knows less: asked again, both have the same columns.
        let (one, other) = (&counts, filled(usize::MAX));
        let ask = |bin: u64| [one, &other].map(|c| c.read(&query(0, bin, 30), now()).unwrap());
        let wider = one.overview(&query(0, 10, 30), &ask(10)).unwrap_err();
        assert_eq!(wider, SimDuration::from_millis(100));
        let both = one.overview(&query(0, 100, 30), &ask(100)).unwrap();
        let twice: Vec<u32> = expected(&tiles, &of, &query(0, 100, 30))
            .iter()
            .map(|c| 2 * c)
            .collect();
        assert_eq!(both.counts, twice);
    }

    #[test]
    fn nodes_add_up_as_far_as_all_have_come() {
        let network = network();
        let counts = SpikeCounts::of_recording(&network, spikes().into_iter());
        let query = query(1_000, 100, 10);
        let ahead = counts.read(&query, now()).unwrap();
        let behind = counts.read(&query, SimTime::from_nanos(2_950 * MS)).unwrap();
        let both = counts.overview(&query, &[ahead, behind.clone()]).unwrap();
        assert_eq!(both.until, SimTime::from_nanos(2_950 * MS));
        assert_eq!(both.from, SimTime::from_nanos(1_000 * MS));
        assert_eq!(both.counts.len(), 20 * both.rows.len());
        assert_eq!(
            both.counts[..19 * both.rows.len()],
            behind.counts.iter().map(|c| 2 * c).collect::<Vec<_>>()[..19 * both.rows.len()]
        );
    }

    #[test]
    fn an_overview_that_cant_be_had_is_refused() {
        let counts = SpikeCounts::of_recording(&network(), spikes().into_iter());
        let why = |query: OverviewQuery, now: u64| {
            counts
                .read(&query, SimTime::from_nanos(now * MS))
                .unwrap_err()
                .to_string()
        };
        assert!(why(query(0, 5, 10), 100).contains("multiple of 10 ms"));
        assert!(why(query(0, 0, 10), 100).contains("multiple of 10 ms"));
        assert!(why(query(0, 10, 0), 100).contains("rows"));
        assert!(why(query(0, 10, 10), 60_000).contains("columns"));
    }
}
