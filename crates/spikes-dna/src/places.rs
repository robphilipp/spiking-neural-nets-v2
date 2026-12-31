//! Where a population's neurons are.
//!
//! A grid and a line are formulas, and so are random places in a network that is [placed by area](crate::Placement): each
//! neuron's place follows from its number, so none has to be kept, whatever the population's size. Any others are listed.
//!
//! All machines have to come to the same places, whatever their processors: so there is nothing here but arithmetic, which
//! is the same everywhere, and no function such as a sine or a logarithm, which isn't.

use std::ops::Range;

use crate::NeuronRuns;

/// The places of a population's neurons, µm, by their number in it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Places {
    /// Each one's.
    Listed(Vec<[f64; 3]>),
    /// So many along each side, the first side's neighbors first.
    Grid {
        origin: [f64; 3],
        spacing: [f64; 3],
        shape: [u32; 3],
    },
    /// Evenly from one end to the other.
    Line { from: [f64; 3], to: [f64; 3], count: u32 },
    /// At random in a box, by number.
    Scattered(Scattered),
    /// Some of a list of `count` ([`Self::keeping`]), of these numbers (ascending). The others are nowhere: NaN.
    Some {
        count: u32,
        numbers: NeuronRuns,
        places: Vec<[f64; 3]>,
    },
}

/// A box with these corners: the lowest coordinates, and the highest.
pub type Corners = ([f64; 3], [f64; 3]);

impl Places {
    /// How many.
    pub fn len(&self) -> usize {
        match self {
            Self::Listed(places) => places.len(),
            Self::Grid { shape, .. } => shape.iter().map(|&n| n as usize).product(),
            Self::Line { count, .. } => *count as usize,
            Self::Scattered(s) => s.count as usize,
            Self::Some { count, .. } => *count as usize,
        }
    }

    /// Whether each one's is listed, so that nothing is known of where the others are.
    pub(crate) fn are_listed(&self) -> bool {
        matches!(self, Self::Listed(_) | Self::Some { .. })
    }

    /// Those of a list with these numbers (ascending), and no others: what a machine needs that has the neurons there. A formula
    /// needs no room, and stays as it is.
    pub fn keeping(&self, numbers: NeuronRuns) -> Self {
        match self {
            Self::Listed(all) => Self::Some {
                count: all.len() as u32,
                places: (numbers.ranges())
                    .flat_map(|r| all[r.start as usize..r.end as usize].iter().copied())
                    .collect(),
                numbers,
            },
            other => other.clone(),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The place of number `k`.
    #[inline]
    pub fn get(&self, k: usize) -> Option<[f64; 3]> {
        if let Self::Listed(places) = self {
            return places.get(k).copied();
        }
        if k >= self.len() {
            return None;
        }
        Some(match self {
            Self::Listed(places) => places[k],
            Self::Grid { origin, spacing, shape } => {
                let [nx, ny] = [shape[0] as usize, shape[1] as usize];
                let at = [k % nx, k / nx % ny, k / nx / ny];
                std::array::from_fn(|d| origin[d] + spacing[d] * at[d] as f64)
            }
            Self::Line { from, to, count } => {
                let at = if *count > 1 {
                    k as f64 / f64::from(count - 1)
                } else {
                    0.0
                };
                std::array::from_fn(|d| from[d] + (to[d] - from[d]) * at)
            }
            Self::Scattered(s) => s.place(k as u32),
            Self::Some { numbers, places, .. } => (numbers.position(k as u32)).map_or([f64::NAN; 3], |at| places[at]),
        })
    }

    /// All of them, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = [f64; 3]> + Clone + '_ {
        (0..self.len()).map(|k| self.get(k).expect("in range"))
    }

    /// Divides the numbers, in order, into patches: at most `most` consecutive numbers each, whose places are close to each
    /// other. Calls `each` with every patch's numbers, and the middle of where they are.
    ///
    /// A grid's patches are pieces of its rows, no longer than twice the side of a square of so many. Listed places may be
    /// anywhere, so each is a patch of its own.
    pub fn patches(&self, most: u32, mut each: impl FnMut(Range<u32>, [f64; 3])) {
        let most = most.max(1);
        let len = self.len() as u32;
        let mut runs = |numbers: Range<u32>, most: u32| {
            let mut first = numbers.start;
            while first < numbers.end {
                let end = numbers.end.min(first.saturating_add(most));
                let ends = [first, end - 1].map(|k| self.get(k as usize).expect("in range"));
                each(first..end, std::array::from_fn(|d| (ends[0][d] + ends[1][d]) / 2.0));
                first = end;
            }
        };
        match self {
            Self::Listed(_) | Self::Some { .. } => runs(0..len, 1),
            Self::Line { .. } => runs(0..len, most),
            Self::Grid { shape, .. } => {
                for row in 0..shape[1] * shape[2] {
                    runs(row * shape[0]..(row + 1) * shape[0], most.min(2 * most.isqrt()));
                }
            }
            Self::Scattered(s) => s.patches(most, each),
        }
    }

    /// Calls `each` with ranges of numbers, ascending, that all neurons in the box are in. (Others may be, too: they are close
    /// to it, or anywhere if the places are listed.)
    pub fn within(&self, area: Corners, each: &mut impl FnMut(Range<u32>)) {
        match self {
            Self::Listed(_) | Self::Some { .. } => each(0..self.len() as u32),
            Self::Grid { origin, spacing, shape } => {
                let sides: [Range<u32>; 3] =
                    std::array::from_fn(|d| between(origin[d], spacing[d], shape[d], (area.0[d], area.1[d])));
                if sides.iter().any(Range::is_empty) {
                    return;
                }
                for z in sides[2].clone() {
                    for y in sides[1].clone() {
                        let row = (z * shape[1] + y) * shape[0];
                        each(row + sides[0].start..row + sides[0].end);
                    }
                }
            }
            Self::Line { from, to, count } => {
                let steps = f64::from(count.saturating_sub(1).max(1));
                let mut numbers = 0..*count;
                for d in 0..3 {
                    let own = between(from[d], (to[d] - from[d]) / steps, *count, (area.0[d], area.1[d]));
                    numbers = numbers.start.max(own.start)..numbers.end.min(own.end);
                }
                if !numbers.is_empty() {
                    each(numbers);
                }
            }
            Self::Scattered(s) => s.within(area, each),
        }
    }

    /// A box that they are all in.
    pub fn corners(&self) -> Option<Corners> {
        if self.is_empty() {
            return None;
        }
        let around = |places: &mut dyn Iterator<Item = [f64; 3]>| {
            places.fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(low, high), p| {
                (
                    std::array::from_fn(|d| low[d].min(p[d])),
                    std::array::from_fn(|d| high[d].max(p[d])),
                )
            })
        };
        Some(match self {
            Self::Listed(places) | Self::Some { places, .. } => around(&mut places.iter().copied()),
            Self::Grid { .. } | Self::Line { .. } => {
                around(&mut [0, self.len() - 1].iter().filter_map(|&k| self.get(k)))
            }
            Self::Scattered(s) => s.cell(0, 0),
        })
    }

    /// Their order along the longest side of the box around them, unless they are listed.
    pub fn along(&self) -> Option<Along> {
        if self.are_listed() || self.is_empty() {
            return None;
        }
        let (low, high) = self.corners()?;
        let axis = longest_side(low, high);
        let order = match self {
            Self::Grid { spacing, shape, .. } if high[axis] > low[axis] => Order::Grid {
                shape: *shape,
                axis,
                backwards: spacing[axis] < 0.0,
            },
            Self::Line { from, to, count } => Order::Listed {
                count: *count,
                backwards: to[axis] < from[axis],
            },
            Self::Scattered(s) => Order::Scattered(s.clone(), axis),
            // (All in one place.)
            _ => Order::Listed {
                count: self.len() as u32,
                backwards: false,
            },
        };
        Some(Along(order))
    }
}

/// The longest side of a box with these corners; the first of equally long ones.
pub fn longest_side(low: [f64; 3], high: [f64; 3]) -> usize {
    let side = |d: usize| high[d] - low[d];
    (1..3).fold(0, |best, d| if side(d) > side(best) { d } else { best })
}

/// The order of neurons along the longest side of the box around them, from the lowest coordinate to the highest
/// ([`Places::along`]); those with the same coordinate by number. It's worked out, not kept.
///
/// Of neurons at random in a box, [`Scattered`]'s tiles are in this order, one row across the box after the other, and the
/// neurons of a tile by number.
#[derive(Clone, Debug)]
pub struct Along(Order);

#[derive(Clone, Debug)]
enum Order {
    /// As they are numbered, or the other way round.
    Listed { count: u32, backwards: bool },
    /// A grid's layers across this side, or the other way round.
    Grid {
        shape: [u32; 3],
        axis: usize,
        backwards: bool,
    },
    /// Along this side.
    Scattered(Scattered, usize),
}

impl Along {
    /// Number `k`'s place in the order, below how many there are. (At random in a box, two can have the same.)
    #[inline]
    pub fn place(&self, k: u32) -> u32 {
        match &self.0 {
            Order::Listed { count, backwards } => {
                if *backwards {
                    count - 1 - k
                } else {
                    k
                }
            }
            Order::Grid { shape, axis, backwards } => {
                let [nx, ny, nz] = *shape;
                let [x, y, z] = [k % nx, k / nx % ny, k / nx / ny];
                let (layer, within, in_one) = match axis {
                    0 => (x, y + ny * z, ny * nz),
                    1 => (y, x + nx * z, nx * nz),
                    _ => (z, x + nx * y, nx * ny),
                };
                let layer = if *backwards { shape[*axis] - 1 - layer } else { layer };
                layer * in_one + within
            }
            Order::Scattered(s, axis) => {
                let tile = s.tile(k);
                let place = s.first(u64::from(s.along(*axis, tile))) + (k - s.first(u64::from(tile)));
                place.min(s.count - 1)
            }
        }
    }

    /// How many have their place in each stretch of `size` places (the last one can be shorter).
    pub fn counts(&self, size: u32) -> Vec<u32> {
        let count = match &self.0 {
            Order::Listed { count, .. } => *count,
            Order::Grid { shape, .. } => shape.iter().product(),
            Order::Scattered(s, _) => s.count,
        };
        let stretches = count.div_ceil(size);
        let Order::Scattered(s, axis) = &self.0 else {
            return (0..stretches).map(|i| size.min(count - i * size)).collect();
        };
        let mut counts = vec![0; stretches as usize];
        for tile in 0..(1u64 << s.cuts) as u32 {
            let first = s.first(u64::from(s.along(*axis, tile)));
            let mut left = s.first(u64::from(tile) + 1) - s.first(u64::from(tile));
            let mut at = first;
            while left > 0 {
                // (What would be beyond the last place is at it.)
                let stretch = (at / size).min(stretches - 1);
                let here = if stretch == stretches - 1 {
                    left
                } else {
                    left.min((stretch + 1) * size - at)
                };
                counts[stretch as usize] += here;
                left -= here;
                at += here;
            }
        }
        counts
    }
}

/// Which of the `count` numbers `i` have `origin + step * i` between these two values, and at most one more on each side.
fn between(origin: f64, step: f64, count: u32, (low, high): (f64, f64)) -> Range<u32> {
    if step == 0.0 {
        return if (low..=high).contains(&origin) { 0..count } else { 0..0 };
    }
    let (a, b) = ((low - origin) / step, (high - origin) / step);
    // (Conversion takes what is below 0 for 0, and what is too large for the largest.)
    let first = (a.min(b) - 1.0).ceil() as u32;
    let last = (a.max(b) + 1.0).floor();
    if last < 0.0 {
        return 0..0;
    }
    let end = (last as u32).saturating_add(1).min(count);
    first.min(end)..end
}

/// Neurons at random in a box, each one's place given by its number.
///
/// The box is cut in halves, always across its longest side, until no part (a tile) has more than [`Self::IN_A_TILE`]
/// neurons. The numbers run through the tiles in order. So a division tells which tile a neuron is in, where it is at random,
/// with random numbers that follow from its number. And the neurons near a place are those of the tiles near it.
///
/// All tiles are of the same size and have the same number of neurons, give or take one: they are spread a little more evenly
/// than if each were anywhere in the box.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Scattered {
    corner: [f64; 3],
    size: [f64; 3],
    count: u32,
    seed: u64,
    /// How often the box is cut: there are 2 to this power tiles.
    cuts: u32,
    /// The bits of a tile's number that tell its place along each side.
    sides: [u32; 3],
}

impl Scattered {
    /// The most neurons in a tile.
    pub const IN_A_TILE: u32 = 64;

    /// `count` neurons in the box from `corner` with the sides `size`; other places with each seed.
    pub fn new(corner: [f64; 3], size: [f64; 3], count: u32, seed: u64) -> Self {
        let cuts = match count.div_ceil(Self::IN_A_TILE) {
            0 | 1 => 0,
            tiles => tiles.next_power_of_two().trailing_zeros(),
        };
        let (mut sides, mut left) = ([0u32; 3], size);
        for bit in (0..cuts).rev() {
            // (Of equally long sides the last.)
            let d = (0..3).fold(0, |best, d| if left[d] >= left[best] { d } else { best });
            sides[d] |= 1 << bit;
            left[d] /= 2.0;
        }
        Self {
            corner,
            size,
            count,
            seed,
            cuts,
            sides,
        }
    }

    /// The first number in tile `tile` (or the number of all neurons, for the one after the last).
    fn first(&self, tile: u64) -> u32 {
        let tiles = 1u64 << self.cuts;
        (tile * u64::from(self.count)).div_ceil(tiles) as u32
    }

    /// The tile that number `k` is in.
    #[inline]
    fn tile(&self, k: u32) -> u32 {
        ((u64::from(k) << self.cuts) / u64::from(self.count)) as u32
    }

    /// Where a tile comes if they are in order along a side: first those at its beginning, by number.
    fn along(&self, axis: usize, tile: u32) -> u32 {
        let side = self.sides[axis];
        let others = ((1u64 << self.cuts) - 1) as u32 & !side;
        let in_a_layer = others.count_ones();
        // (With all bits on this side, or none, there's nothing to move them by.)
        (u64::from(gather(tile, side)) << in_a_layer) as u32 | gather(tile, others)
    }

    fn place(&self, k: u32) -> [f64; 3] {
        let tile = self.tile(k);
        let mut random = mix(self.seed ^ mix(u64::from(k) ^ 0x5CA7_7E2E_D000_0000));
        std::array::from_fn(|d| {
            random = random.wrapping_add(0x9E37_79B9_7F4A_7C15);
            // (53 bits: at least 0 and below 1.)
            let within = (mix(random) >> 11) as f64 / (1u64 << 53) as f64;
            let parts = (1u64 << self.sides[d].count_ones()) as f64;
            self.corner[d] + self.size[d] * ((f64::from(gather(tile, self.sides[d])) + within) / parts)
        })
    }

    /// After so many `cuts`, the corners of part `index`: it has the tiles whose numbers begin with these bits.
    fn cell(&self, cuts: u32, index: u32) -> Corners {
        let below = self.cuts - cuts;
        let at = |d: usize, more: f64| {
            let side = self.sides[d] >> below;
            let parts = (1u64 << side.count_ones()) as f64;
            self.corner[d] + self.size[d] * ((f64::from(gather(index, side)) + more) / parts)
        };
        (std::array::from_fn(|d| at(d, 0.0)), std::array::from_fn(|d| at(d, 1.0)))
    }

    /// The numbers in part `index` after so many `cuts`.
    fn numbers(&self, cuts: u32, index: u32) -> Range<u32> {
        let below = self.cuts - cuts;
        self.first(u64::from(index) << below)..self.first((u64::from(index) + 1) << below)
    }

    fn patches(&self, most: u32, mut each: impl FnMut(Range<u32>, [f64; 3])) {
        if self.count == 0 {
            return;
        }
        // The fewest cuts after which no part has too many. (If even tiles do, each is divided by number.)
        let largest = |cuts: u32| u64::from(self.count).div_ceil(1 << cuts);
        let cuts = (0..self.cuts)
            .find(|&c| largest(c) <= u64::from(most))
            .unwrap_or(self.cuts);
        for index in 0..(1u64 << cuts) as u32 {
            let (low, high) = self.cell(cuts, index);
            let middle = std::array::from_fn(|d| (low[d] + high[d]) / 2.0);
            let numbers = self.numbers(cuts, index);
            let mut first = numbers.start;
            while first < numbers.end {
                let end = numbers.end.min(first.saturating_add(most));
                each(first..end, middle);
                first = end;
            }
        }
    }

    fn within(&self, area: Corners, each: &mut impl FnMut(Range<u32>)) {
        // Parts still to look at, the next one last.
        let mut parts = vec![(0, 0)];
        while let Some((cuts, index)) = parts.pop() {
            let (low, high) = self.cell(cuts, index);
            if (0..3).any(|d| high[d] < area.0[d] || low[d] > area.1[d]) {
                continue;
            }
            let inside = (0..3).all(|d| low[d] >= area.0[d] && high[d] <= area.1[d]);
            if inside || cuts == self.cuts {
                let numbers = self.numbers(cuts, index);
                if !numbers.is_empty() {
                    each(numbers);
                }
            } else {
                parts.push((cuts + 1, 2 * index + 1));
                parts.push((cuts + 1, 2 * index));
            }
        }
    }
}

/// The bits of `x` that are set in `mask`, next to each other.
#[inline]
fn gather(x: u32, mut mask: u32) -> u32 {
    let (mut out, mut place) = (0, 0);
    while mask != 0 {
        out |= (x >> mask.trailing_zeros() & 1) << place;
        place += 1;
        mask &= mask - 1;
    }
    out
}

/// Scrambles a number (SplitMix64's last step).
#[inline]
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<(&'static str, Places)> {
        let scattered = |size, count| {
            Places::Scattered(Scattered::new(
                [-100.0, 20.0, 5.0],
                size,
                count,
                0xAB ^ u64::from(count),
            ))
        };
        vec![
            ("one in a box", scattered([10.0; 3], 1)),
            ("a tile", scattered([10.0, 20.0, 5.0], 64)),
            ("two tiles", scattered([10.0, 20.0, 5.0], 65)),
            ("a sheet", scattered([3000.0, 2000.0, 100.0], 10_007)),
            ("a cube", scattered([300.0; 3], 4_096)),
            ("a flat box", scattered([300.0, 0.0, 700.0], 5_000)),
            ("a point", scattered([0.0; 3], 1_000)),
            (
                "a grid",
                Places::Grid {
                    origin: [-5.0, 0.1, 9.0],
                    spacing: [0.3, 10.0, -7.0],
                    shape: [31, 17, 5],
                },
            ),
            (
                "a flat grid",
                Places::Grid {
                    origin: [0.0; 3],
                    spacing: [0.0, 1.0 / 3.0, 0.7],
                    shape: [3, 40, 1],
                },
            ),
            (
                "a line",
                Places::Line {
                    from: [100.0, -3.0, 7.0],
                    to: [-50.0, 40.0, 7.0],
                    count: 1_234,
                },
            ),
            (
                "a line of one",
                Places::Line {
                    from: [1.0; 3],
                    to: [2.0; 3],
                    count: 1,
                },
            ),
            (
                "a list",
                Places::Listed(vec![[1.0, 2.0, 3.0], [-4.0, 5.0, 6.0], [7.0, 8.0, -9.0]]),
            ),
            ("none", Places::Listed(Vec::new())),
        ]
    }

    #[test]
    fn whoever_is_in_a_box_is_found() {
        for (what, places) in all() {
            let here: Vec<[f64; 3]> = places.iter().collect();
            assert_eq!(here.len(), places.len(), "{what}");
            assert_eq!(places.get(places.len()), None, "{what}");
            let Some((low, high)) = places.corners() else {
                assert!(places.is_empty(), "{what}");
                continue;
            };
            assert!(
                (here.iter()).all(|p| (0..3).all(|d| p[d] >= low[d] && p[d] <= high[d])),
                "{what}"
            );
            // Boxes of several sizes around some of them, and one far away.
            for reach in [0.0, 0.3, 7.0, 90.0, 1e6] {
                for p in here.iter().step_by(here.len() / 7 + 1) {
                    let area = (p.map(|v| v - reach), p.map(|v| v + reach));
                    let mut found = vec![false; here.len()];
                    let mut last = 0;
                    places.within(area, &mut |numbers| {
                        assert!(numbers.start >= last && !numbers.is_empty(), "{what}: ascending");
                        last = numbers.end;
                        found[numbers.start as usize..numbers.end as usize].fill(true);
                    });
                    let inside = |q: &[f64; 3]| (0..3).all(|d| q[d] >= area.0[d] && q[d] <= area.1[d]);
                    for (q, found) in here.iter().zip(&found) {
                        assert!(*found || !inside(q), "{what}: {q:?} is within {reach} of {p:?}");
                    }
                }
            }
            let mut far = 0;
            places.within(([1e7; 3], [1e8; 3]), &mut |numbers| far += numbers.len());
            assert!(
                far == 0 || matches!(places, Places::Listed(_)),
                "{what}: {far} far away"
            );
        }
    }

    #[test]
    fn their_order_along_the_longest_side_is_that_of_their_places() {
        let more = [
            (
                "a grid whose longest side goes back",
                Places::Grid {
                    origin: [5.0, 5.0, 5.0],
                    spacing: [1.0, -7.0, 2.0],
                    shape: [4, 5, 6],
                },
            ),
            (
                "a grid all in one place",
                Places::Grid {
                    origin: [5.0; 3],
                    spacing: [0.0; 3],
                    shape: [4, 5, 1],
                },
            ),
        ];
        for (what, places) in all().into_iter().chain(more) {
            let Some(along) = places.along() else {
                assert!(matches!(places, Places::Listed(_)), "{what}");
                continue;
            };
            let (low, high) = places.corners().unwrap();
            let axis = longest_side(low, high);
            let n = places.len() as u32;
            let order: Vec<u32> = (0..n).map(|k| along.place(k)).collect();
            let at = |k: u32| places.get(k as usize).unwrap()[axis];
            if let Places::Scattered(s) = &places {
                // Those of a tile stay together, so they are at most one tile's length out of order.
                let length = (high[axis] - low[axis]) / f64::from(1u32 << s.sides[axis].count_ones());
                let mut furthest = vec![f64::NEG_INFINITY; n as usize + 1];
                for k in 0..n {
                    let place = order[k as usize] as usize;
                    furthest[place + 1] = furthest[place + 1].max(at(k));
                }
                (1..furthest.len()).for_each(|i| furthest[i] = furthest[i].max(furthest[i - 1]));
                assert!(
                    (0..n).all(|k| furthest[order[k as usize] as usize] <= at(k) + length),
                    "{what}"
                );
            } else {
                let mut sorted: Vec<u32> = (0..n).collect();
                sorted.sort_by(|&a, &b| at(a).total_cmp(&at(b)).then(a.cmp(&b)));
                assert!(
                    (0..).zip(&sorted).all(|(place, &k)| order[k as usize] == place),
                    "{what}"
                );
            }
            for size in [1, 7, 64, 1_000, n, 2 * n] {
                let mut counts = vec![0; n.div_ceil(size) as usize];
                order.iter().for_each(|&place| counts[(place / size) as usize] += 1);
                assert_eq!(along.counts(size), counts, "{what}: by {size}");
            }
        }
    }

    #[test]
    fn patches_are_all_the_neurons_in_order_and_close_together() {
        for (what, places) in all() {
            for most in [1, 10, 64, 700, u32::MAX] {
                let mut next = 0;
                places.patches(most, |numbers, middle| {
                    assert_eq!(numbers.start, next, "{what}");
                    assert!(
                        !numbers.is_empty() && numbers.len() <= most as usize,
                        "{what}: {numbers:?}"
                    );
                    next = numbers.end;
                    // No further than half the box's diagonal, and much closer in a small patch.
                    let (low, high) = places.corners().expect("some");
                    let size: f64 = (0..3).map(|d| (high[d] - low[d]).powi(2)).sum::<f64>().sqrt();
                    for k in numbers {
                        let p = places.get(k as usize).expect("in range");
                        let far = (0..3).map(|d| (p[d] - middle[d]).powi(2)).sum::<f64>().sqrt();
                        assert!(far <= size / 2.0 + 1e-6, "{what}: {far} of {size}");
                        if places.len() > 3_000 && most <= 64 {
                            assert!(far <= size / 7.0, "{what}: {far} of {size}");
                        }
                    }
                });
                assert_eq!(next as usize, places.len(), "{what}");
            }
        }
    }

    /// The places are part of what a network is: they mustn't change, on any machine.
    #[test]
    fn scattered_places_stay_the_same() {
        let sheet = Scattered::new([0.0, -1000.0, 10.0], [3000.0, 3000.0, 100.0], 1_000_000_000, 7);
        assert_eq!(sheet.cuts, 24);
        let at = [0, 340, 999_999_999].map(|k| sheet.place(k).map(|v| (v * 1e6).round() / 1e6));
        // (Worked out by another program, too.)
        let expected = [
            [1.504385, -998.613124, 12.671039],
            [11.697256, -995.381689, 12.48888],
            [2998.031543, 1999.876541, 107.833697],
        ];
        assert_eq!(at, expected);
    }

    #[test]
    fn they_are_spread_evenly_and_at_random() {
        let count = 200_000;
        let sheet = Scattered::new([0.0; 3], [1000.0, 1000.0, 10.0], count, 3);
        // In 100 squares, each with 2,000 on average: purely at random the counts would vary by 45.
        let mut squares = [0u32; 100];
        let mut sums = [0.0; 3];
        for k in 0..count {
            let p = sheet.place(k);
            squares[(p[0] / 100.0) as usize * 10 + (p[1] / 100.0) as usize] += 1;
            for d in 0..3 {
                sums[d] += p[d] / f64::from(count);
            }
        }
        let vary = (squares.iter().map(|&n| (f64::from(n) - 2000.0).powi(2)).sum::<f64>() / 100.0).sqrt();
        assert!((3.0..40.0).contains(&vary), "{vary}");
        assert!((sums[0] - 500.0).abs() < 1.0 && (sums[1] - 500.0).abs() < 1.0 && (sums[2] - 5.0).abs() < 0.05);
        // Within a tile, anywhere: as often in each half of it, along each side, together.
        let mut eighths = [0u32; 8];
        for k in 0..count {
            let tile = (u64::from(k) << sheet.cuts) / u64::from(count);
            let ((low, high), p) = (sheet.cell(sheet.cuts, tile as u32), sheet.place(k));
            eighths[(0..3).fold(0, |i, d| 2 * i + usize::from(p[d] > (low[d] + high[d]) / 2.0))] += 1;
        }
        assert!(eighths.iter().all(|&n| (24_400..25_600).contains(&n)), "{eighths:?}");
        // Another seed, other places.
        let other = Scattered::new([0.0; 3], [1000.0, 1000.0, 10.0], count, 4);
        assert!((0..100).all(|k| other.place(k) != sheet.place(k)));
    }
}
