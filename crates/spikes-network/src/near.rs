//! Finding the neurons near a place: what takes the most time when a network is built with `within`.

use spikes_dna::{Corners, NeuronRuns};

/// Some neurons, sorted by where they are, to find those within a radius.
///
/// They stand in columns: narrow squares across the two longer sides of the space they take up, and within a column in order
/// along the third. A search goes over the columns that the ball touches, and neighbors in space are neighbors in memory.
/// (Looking each neuron's place up in the list of all of them took most of the time.)
#[derive(Debug)]
pub(crate) struct Near {
    radius: f64,
    /// The sides (0 to 2) that the columns stand across, and the one along them.
    across: [usize; 2],
    along: usize,
    /// Where the first column begins, and how wide they are.
    low: [f64; 2],
    width: f64,
    /// The last column across each side.
    last: [u32; 2],
    /// The columns with any neurons, in order: which it is, and where its neurons begin.
    columns: Vec<(u64, u32)>,
    neurons: Vec<u32>,
    places: Vec<[f64; 3]>,
    /// What rounding may add to a distance along a side, at most.
    slack: f64,
}

/// Where anything within a radius of some places can be: in some of the cells that space is divided into.
///
/// On a node of a large cluster, only neurons near its own can be their senders. (A box around its own neurons could be most of
/// the network, if they are in several areas.)
#[derive(Debug)]
pub(crate) struct Reach {
    low: [f64; 3],
    /// The sides of a cell, and how many there are along each side.
    cell: f64,
    cells: [usize; 3],
    /// Which cells count, those along the first side next to each other.
    marked: Vec<u64>,
    /// What rounding may add to a coordinate, at most.
    slack: f64,
}

impl Reach {
    /// Of these places; `None` if that can be anywhere.
    pub(crate) fn new(places: impl Iterator<Item = [f64; 3]> + Clone, radius: f64) -> Option<Self> {
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in places.clone() {
            low = std::array::from_fn(|d| low[d].min(p[d]));
            high = std::array::from_fn(|d| high[d].max(p[d]));
        }
        if low[0] > high[0] {
            (low, high) = ([0.0; 3], [0.0; 3]);
        }
        let radius = radius.abs();
        if !(radius.is_finite() && low.iter().chain(&high).all(|v| v.is_finite())) {
            return None;
        }
        let far = low.iter().chain(&high).fold(radius, |far, v| far.max(v.abs()));
        let slack = far * 1e-9 + f64::MIN_POSITIVE;
        // Cells no smaller than the radius: what is within it is in the same cell, or one next to it. And not too many.
        let longest = (0..3).fold(0.0, |most: f64, d| most.max(high[d] - low[d]));
        let mut cell = (radius * (1.0 + 1e-9) + 2.0 * slack).max(longest / 256.0);
        // (One more on each side.)
        let count = |cell: f64| -> [usize; 3] { std::array::from_fn(|d| ((high[d] - low[d]) / cell) as usize + 3) };
        while count(cell)[1] * count(cell)[2] > 5_000 {
            cell *= 1.5;
        }
        let cells = count(cell);
        let mut reach = Self {
            low: low.map(|v| v - cell),
            cell,
            cells,
            marked: vec![0; (cells.iter().product::<usize>()).div_ceil(64)],
            slack,
        };
        let mut last = [usize::MAX; 3];
        for p in places {
            let at: [usize; 3] = std::array::from_fn(|d| (reach.along(d, p) as usize).clamp(1, cells[d] - 2));
            if at == last {
                continue;
            }
            last = at;
            for near in 0..27 {
                let i = reach.number([at[0] + near % 3 - 1, at[1] + near / 3 % 3 - 1, at[2] + near / 9 - 1]);
                reach.marked[i / 64] |= 1 << (i % 64);
            }
        }
        Some(reach)
    }

    /// Which cell along side `d` something at `p` is in, if there are so many.
    fn along(&self, d: usize, p: [f64; 3]) -> f64 {
        ((p[d] - self.low[d]) / self.cell).floor()
    }

    fn number(&self, at: [usize; 3]) -> usize {
        at[0] + self.cells[0] * (at[1] + self.cells[1] * at[2])
    }

    fn is_marked(&self, i: usize) -> bool {
        self.marked[i / 64] >> (i % 64) & 1 == 1
    }

    /// Whether something at `p` can be within the radius of one of the places.
    fn has(&self, p: [f64; 3]) -> bool {
        let at: [f64; 3] = std::array::from_fn(|d| self.along(d, p));
        (0..3).all(|d| at[d] >= 0.0 && at[d] < self.cells[d] as f64)
            && self.is_marked(self.number(at.map(|v| v as usize)))
    }

    /// The marked cells, as boxes.
    pub(crate) fn boxes(&self) -> Vec<Corners> {
        let mut boxes = Vec::new();
        for (z, y) in (0..self.cells[2]).flat_map(|z| (0..self.cells[1]).map(move |y| (z, y))) {
            let row = self.number([0, y, z]);
            let mut x = 0;
            while x < self.cells[0] {
                let count = (x..self.cells[0]).take_while(|x| self.is_marked(row + x)).count();
                if count > 0 {
                    let corner = |at: [usize; 3], slack: f64| {
                        std::array::from_fn(|d| self.low[d] + at[d] as f64 * self.cell + slack)
                    };
                    let (low, high) = ([x, y, z], [x + count, y + 1, z + 1]);
                    boxes.push((corner(low, -self.slack), corner(high, self.slack)));
                }
                x += count + 1;
            }
        }
        boxes
    }
}

/// Columns are this part of the radius wide, unless they'd be nearly empty.
const NARROW: f64 = 0.25;
/// A column has this many neurons on average, if it is narrower than the radius.
const ENOUGH: usize = 4;

fn key(at: [u32; 2]) -> u64 {
    u64::from(at[0]) << 32 | u64::from(at[1])
}

impl Near {
    /// These neurons (each once), which are at these places: those in `reach`, if it is given.
    pub(crate) fn new(
        neurons: &NeuronRuns,
        place: impl Fn(u32) -> [f64; 3],
        radius: f64,
        reach: Option<&Reach>,
    ) -> Self {
        let neurons: Vec<u32> = match reach {
            Some(reach) => neurons.iter().filter(|&i| reach.has(place(i))).collect(),
            None => neurons.iter().collect(),
        };
        let neurons = neurons.iter().copied();
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in neurons.clone().map(&place) {
            for d in 0..3 {
                low[d] = low[d].min(p[d]);
                high[d] = high[d].max(p[d]);
            }
        }
        let size: [f64; 3] = std::array::from_fn(|d| (high[d] - low[d]).max(0.0));
        let along = (0..3).fold(2, |best, d| if size[d] < size[best] { d } else { best });
        let across = [(along + 1) % 3, (along + 2) % 3];
        let long = size[across[0]].max(size[across[1]]);
        let reach = if radius.is_finite() { radius.abs() } else { long };
        let far = (0..3).fold(0.0, |far: f64, d| far.max(low[d].abs()).max(high[d].abs()));
        let mut near = Self {
            radius,
            across,
            along,
            low: across.map(|d| low[d]),
            width: 0.0,
            last: [0; 2],
            columns: Vec::new(),
            neurons: Vec::new(),
            places: Vec::new(),
            slack: (far + reach) * 1e-9,
        };
        let mut sorted: Vec<(u64, f64, u32)> = Vec::with_capacity(neurons.len());
        let mut part = NARROW;
        loop {
            // (Their numbers have to fit.)
            near.width = (reach * part).max(long / 1e9).max(f64::MIN_POSITIVE);
            near.last = [u32::MAX; 2];
            near.last = [0, 1].map(|s| near.column(s, high[across[s]]));
            sorted.clear();
            sorted.extend(neurons.clone().map(|i| {
                let p = place(i);
                (key([0, 1].map(|s| near.column(s, p[across[s]]))), p[along], i)
            }));
            sorted.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
            let columns = sorted.chunk_by(|a, b| a.0 == b.0).count();
            if part >= 1.0 || sorted.len() >= ENOUGH * columns {
                break;
            }
            part *= 2.0;
        }
        for (i, (column, _, _)) in sorted.iter().enumerate() {
            if near.columns.last().is_none_or(|last| last.0 != *column) {
                near.columns.push((*column, i as u32));
            }
        }
        near.neurons = sorted.iter().map(|&(_, _, i)| i).collect();
        near.places = sorted.iter().map(|&(_, _, i)| place(i)).collect();
        near
    }

    /// Which column across side `s` (0 or 1) something at `v` is in, or the nearest.
    fn column(&self, s: usize, v: f64) -> u32 {
        // (Conversion takes what is below 0 for 0.)
        (((v - self.low[s]) / self.width) as u32).min(self.last[s])
    }

    /// How far `v` is from the column `c` across side `s`, at least.
    fn gap(&self, s: usize, c: u32, v: f64) -> f64 {
        let from = self.low[s] + f64::from(c) * self.width;
        ((from - v).max(v - from - self.width) - self.slack).max(0.0)
    }

    /// Puts the neurons within the radius of `p` into `out`, in no particular order, but not `except`.
    pub(crate) fn within(&self, p: [f64; 3], except: Option<u32>, out: &mut Vec<u32>) {
        // (No list of neurons has room for the last number.)
        let except = except.unwrap_or(u32::MAX);
        out.clear();
        let limit = self.radius * self.radius;
        let r = self.radius.abs() * (1.0 + 1e-9) + self.slack;
        let (x, y, z) = (p[self.across[0]], p[self.across[1]], p[self.along]);
        for a in self.column(0, x - r)..=self.column(0, x + r) {
            // What's left of the radius for the other sides.
            let left = r * r - self.gap(0, a, x).powi(2);
            if left < 0.0 {
                continue;
            }
            let half = left.sqrt() + self.slack;
            let end = key([a, self.column(1, y + half)]);
            let first = key([a, self.column(1, y - half)]);
            let mut c = self.columns.partition_point(|column| column.0 < first);
            while let Some(&(at, start)) = self.columns.get(c).filter(|column| column.0 <= end) {
                c += 1;
                let left = left - self.gap(1, at as u32, y).powi(2);
                if left < 0.0 {
                    continue;
                }
                let stop = self.columns.get(c).map_or(self.neurons.len(), |next| next.1 as usize);
                let mut range = start as usize..stop;
                // Of a long column only a part.
                if range.len() > 8 {
                    let half = left.sqrt() + self.slack;
                    let places = &self.places[range.clone()];
                    let from = places.partition_point(|q| q[self.along] < z - half);
                    let to = from + places[from..].partition_point(|q| q[self.along] <= z + half);
                    range = range.start + from..range.start + to;
                }
                // (Each is written, and stays if it counts: whether it does can't be predicted, so no jump depends on it.)
                let mut n = out.len();
                out.resize(n + range.len(), 0);
                for (q, &i) in self.places[range.clone()].iter().zip(&self.neurons[range]) {
                    out[n] = i;
                    let near = (0..3).map(|d| (q[d] - p[d]).powi(2)).sum::<f64>() <= limit;
                    n += usize::from(near & (i != except));
                }
                out.truncate(n);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{RngExt, SeedableRng};
    use rand_xoshiro::Xoshiro256PlusPlus;

    /// Compares with looking at every neuron, for some places in and around.
    fn check(what: &str, places: &[[f64; 3]], neurons: &NeuronRuns, radius: f64) {
        let near = Near::new(neurons, |i| places[i as usize], radius, None);
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(3);
        let mut found = Vec::new();
        let mut total = 0;
        for k in 0..60 {
            let own = rng.random_range(0..places.len());
            let mut p = places[own];
            if k % 3 == 1 {
                p = p.map(|v| v + rng.random_range(-1.5..1.5) * radius.clamp(-1e3, 1e3).abs());
            }
            let except = (k % 3 == 2).then_some(own as u32);
            let all: Vec<u32> = neurons
                .iter()
                .filter(|&i| {
                    let q = places[i as usize];
                    (0..3).map(|d| (q[d] - p[d]).powi(2)).sum::<f64>() <= radius * radius && Some(i) != except
                })
                .collect();
            // Of those far from here only the ones needed may be left out.
            let reach = Reach::new([p].into_iter(), radius);
            assert_eq!(reach.is_none(), radius.is_infinite());
            let here = Near::new(neurons, |i| places[i as usize], radius, reach.as_ref());
            assert!(here.neurons.len() >= all.len() && here.neurons.len() <= near.neurons.len());
            for near in [&near, &here] {
                near.within(p, except, &mut found);
                found.sort_unstable();
                assert_eq!(found, all, "{what}, radius {radius}, at {p:?}");
            }
            total += all.len();
        }
        assert!(total > 0, "{what}, radius {radius}: something is near");
    }

    #[test]
    fn it_finds_exactly_the_neurons_within_the_radius() {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(1);
        let mut random = |n: usize, size: [f64; 3], from: f64| -> Vec<[f64; 3]> {
            (0..n).map(|_| size.map(|s| from + s * rng.random::<f64>())).collect()
        };
        let mut islands = random(1_000, [50.0; 3], 0.0);
        islands.extend(random(1_000, [50.0; 3], 1e7));
        let grid: Vec<[f64; 3]> = (0..2_000)
            .map(|i| {
                [
                    f64::from(i % 20) * 10.0,
                    f64::from(i / 20 % 20) * 10.0,
                    f64::from(i / 400) * 10.0,
                ]
            })
            .collect();
        let cases = [
            ("a sheet", random(3_000, [900.0, 700.0, 40.0], -200.0)),
            ("a sheet on its side", random(3_000, [30.0, 900.0, 900.0], 0.0)),
            ("a cube", random(3_000, [500.0; 3], 0.0)),
            ("a rod", random(500, [1.0, 1.0, 5_000.0], 10.0)),
            ("a line", random(500, [0.0, 5_000.0, 0.0], 0.0)),
            ("a point", vec![[5.0, 6.0, 7.0]; 30]),
            ("two islands", islands),
            // (Many are exactly as far away as the radius.)
            ("a grid", grid),
        ];
        for (what, places) in &cases {
            let n = places.len() as u32;
            for radius in [0.0, 0.7, 10.0, 30.0, 100.0, 450.0, 1e5, 1e9, f64::INFINITY] {
                check(what, places, &NeuronRuns::from(0..n), radius);
            }
            let some: NeuronRuns = (0..n).filter(|i| i % 3 != 1).collect();
            check(what, places, &some, 100.0);
        }
        let near = Near::new(&NeuronRuns::new(), |_| [0.0; 3], 10.0, None);
        let mut found = vec![1];
        near.within([0.0; 3], None, &mut found);
        assert_eq!(found, []);
    }

    /// Whatever is within the radius of some of the places is in reach, and in one of its boxes; and not much more is.
    #[test]
    fn what_can_be_near_is_in_reach() {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(2);
        for size in [[1000.0, 1000.0, 10.0], [300.0; 3], [5000.0, 0.0, 0.0], [0.0; 3]] {
            let mut anywhere =
                || -> [f64; 3] { std::array::from_fn(|d| rng.random_range(-0.5..=1.5) * size[d] - 100.0) };
            let all: Vec<[f64; 3]> = (0..3_000).map(|_| anywhere()).collect();
            // Two areas, far from each other.
            let own: Vec<[f64; 3]> = (all.iter().copied())
                .filter(|p| p[0] < 0.1 * size[0] - 100.0 || p[0] > 1.3 * size[0] - 100.0)
                .chain([[-100.0; 3]])
                .collect();
            for radius in [0.0, 1.0, 40.0, 1e4] {
                let reach = Reach::new(own.iter().copied(), radius).expect("not everywhere");
                let boxes = reach.boxes();
                let mut found = 0;
                for &p in &all {
                    let far = |q: &[f64; 3]| (0..3).map(|d| (p[d] - q[d]).powi(2)).sum::<f64>().sqrt();
                    let near = own.iter().any(|q| far(q) <= radius);
                    let inside = |(low, high): &Corners| (0..3).all(|d| p[d] >= low[d] && p[d] <= high[d]);
                    let there = boxes.iter().any(inside);
                    assert!(there || !near, "{p:?} is within {radius}");
                    assert!(reach.has(p) || !near, "{p:?} is within {radius}");
                    found += usize::from(there);
                }
                if size[0] > 0.0 && radius < 100.0 {
                    assert!(found < own.len() + all.len() / 2, "{found} of {size:?} within {radius}");
                }
            }
        }
        let nothing = Reach::new(std::iter::empty(), 10.0).expect("a reach");
        assert!(!nothing.has([0.0; 3]) && nothing.boxes().is_empty());
    }
}
