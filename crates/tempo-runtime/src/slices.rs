//! What a shard keeps of routes: for each sender, the edges to the shard's own actors.

use std::collections::HashMap;
use std::collections::hash_map::Entry::{Occupied, Vacant};
use std::sync::Arc;

use tempo_core::{ActorId, BlockId};

use crate::EdgeIdx;
use crate::route::{Edge, Edges, Pair, Shape};
use crate::turns::Place;

/// The edges of many routes to a shard's actors, by sender.
///
/// In a large network most senders can have just an edge or two here, and there are millions of them. An entry in a table,
/// with a list of its own, takes many times the space of such an edge. So these senders are in one sorted list, until their
/// route changes.
#[derive(Debug, Default)]
pub(crate) struct Slices {
    few: Few,
    /// All others.
    table: HashMap<ActorId, Edges>,
}

/// So many edges are few.
const FEW: usize = 16;

/// The senders with few edges, in order of their ids. Each takes about 11 bytes, and 8 more for each edge.
#[derive(Debug, Default)]
struct Few {
    /// The first block with ids of senders, and it and those after it up to the last such.
    first_block: u64,
    blocks: Vec<Block>,
    /// The ids of a block are divided into ranges, for finding one: the first entry of each range, and the end of the last.
    ranges: Vec<u32>,
    /// One for each sender, and another for where the last one's edges end.
    entries: Vec<Entry>,
    /// The edges, one after another.
    pairs: Arc<[Pair]>,
}

#[derive(Copy, Clone, Debug)]
struct Block {
    /// The first of its ranges.
    range: u32,
    /// Each range is of 2 to the power of this many ids.
    shift: u32,
}

/// About so many senders are in a range.
const IN_A_RANGE: usize = 4;

/// A sender: its index in its block, the first of its pairs, and [`Packed`]. In pieces of two bytes, as it takes 12 bytes
/// otherwise.
#[derive(Copy, Clone, Debug)]
struct Entry([u16; 5]);

impl Entry {
    fn new(index: u16, first: u32, packed: Packed) -> Self {
        let halves = |n: u32| [n as u16, (n >> 16) as u16];
        let ([a, b], [c, d]) = (halves(first), halves(packed.0));
        Self([index, a, b, c, d])
    }

    fn index(self) -> u16 {
        self.0[0]
    }

    fn first(self) -> u32 {
        u32::from(self.0[1]) | u32::from(self.0[2]) << 16
    }

    fn packed(self) -> Packed {
        Packed(u32::from(self.0[3]) | u32::from(self.0[4]) << 16)
    }
}

/// The shortest delay of a sender's edges in ns, and in the lower [`Self::BITS`] their [`Shape::bits`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Packed(u32);

impl Packed {
    const BITS: u32 = 5;
    /// The sender is in the table now.
    const MOVED: Self = Self(u32::MAX);

    /// If they fit (a delay of up to 134 ms does).
    fn new(shape: Shape) -> Option<Self> {
        let [shortest_ns, _] = shape.delays;
        let packed = Self(shortest_ns << Self::BITS | shape.bits);
        let fits = shape.bits < 1 << Self::BITS && shortest_ns < 1 << (u32::BITS - Self::BITS);
        (fits && packed != Self::MOVED).then_some(packed)
    }

    fn shortest_ns(self) -> u32 {
        self.0 >> Self::BITS
    }

    fn bits(self) -> u32 {
        self.0 & ((1 << Self::BITS) - 1)
    }
}

impl Few {
    /// The place of `owner`, if it's here.
    #[inline]
    fn find(&self, owner: ActorId) -> Option<usize> {
        let block = owner.block().raw().wrapping_sub(self.first_block);
        let Block { range, shift } = *self.blocks.get(usize::try_from(block).ok()?)?;
        let index = owner.index_in_block();
        let range = range as usize + (usize::from(index) >> shift);
        let (from, end) = (self.ranges[range] as usize, self.ranges[range + 1] as usize);
        let i = from + self.entries[from..end].iter().position(|e| e.index() >= index)?;
        (self.entries[i].index() == index && self.entries[i].packed() != Packed::MOVED).then_some(i)
    }

    #[inline]
    fn edges(&self, i: usize) -> Edges {
        let (entry, next) = (self.entries[i], self.entries[i + 1]);
        let packed = entry.packed();
        Edges::part(
            &self.pairs,
            entry.first()..next.first(),
            packed.shortest_ns(),
            packed.bits(),
        )
    }

    /// Everyone who is here, with their place.
    fn iter(&self) -> impl Iterator<Item = (ActorId, usize)> + '_ {
        let first_ranges = self.blocks.iter().map(|b| b.range as usize);
        let ends = first_ranges
            .clone()
            .skip(1)
            .chain([self.ranges.len().saturating_sub(1)]);
        (self.first_block..)
            .zip(first_ranges.zip(ends))
            .flat_map(move |(block, (range, end))| {
                let entries = self.ranges[range] as usize..self.ranges[end] as usize;
                entries
                    .filter(|&i| self.entries[i].packed() != Packed::MOVED)
                    .map(move |i| (ActorId::from_parts(BlockId::new(block), self.entries[i].index()), i))
            })
    }

    /// These senders of `new`, in order: each with whose they are and their place there.
    fn new(order: &[InOrder], new: &[NewSlices]) -> Self {
        let pairs_of = |s: &InOrder| new[s.of as usize].pairs_of(s.i as usize);
        let mut entries = Vec::with_capacity(order.len() + 1);
        let mut pairs = Vec::with_capacity(order.iter().map(|s| pairs_of(s).len()).sum());
        for s in order {
            let (.., packed) = new[s.of as usize].few[s.i as usize];
            let first = u32::try_from(pairs.len()).expect("a shard has fewer edges than that");
            entries.push(Entry::new(s.owner.index_in_block(), first, packed));
            pairs.extend_from_slice(pairs_of(s));
        }
        let end = u32::try_from(pairs.len()).expect("a shard has fewer edges than that");
        entries.push(Entry::new(0, end, Packed::MOVED));
        let block_of = |s: &InOrder| s.owner.block().raw();
        let first_block = order.first().map_or(0, block_of);
        let (mut blocks, mut ranges, mut next) = (Vec::new(), Vec::new(), 0);
        for block in first_block..order.last().map_or(0, |s| block_of(s) + 1) {
            // (Maybe none.)
            let own = &order[next..];
            let own = &own[..own.partition_point(|s| block_of(s) == block)];
            let number = (own.len().div_ceil(IN_A_RANGE).next_power_of_two()).min(ActorId::BLOCK_SIZE as usize);
            let shift = ActorId::BLOCK_BITS - number.trailing_zeros();
            blocks.push(Block {
                range: ranges.len() as u32,
                shift,
            });
            let first = |range: usize| own.partition_point(|s| usize::from(s.owner.index_in_block()) >> shift < range);
            ranges.extend((0..number).map(|range| (next + first(range)) as u32));
            next += own.len();
        }
        ranges.push(next as u32);
        Self {
            first_block,
            blocks,
            ranges,
            entries,
            pairs: pairs.into(),
        }
    }

    fn memory_bytes(&self) -> usize {
        self.blocks.len() * size_of::<Block>()
            + self.ranges.len() * size_of::<u32>()
            + self.entries.len() * size_of::<Entry>()
            + size_of_val(&*self.pairs)
    }
}

impl Slices {
    /// The edges of `owner`'s route, if there are any.
    #[inline]
    pub(crate) fn get(&self, owner: ActorId) -> Option<Edges> {
        match self.few.find(owner) {
            Some(i) => Some(self.few.edges(i)),
            None => self.table.get(&owner).cloned(),
        }
    }

    /// Everyone's.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (ActorId, Edges)> + '_ {
        let few = self.few.iter().map(|(owner, i)| (owner, self.few.edges(i)));
        few.chain(self.table.iter().map(|(&owner, edges)| (owner, edges.clone())))
    }

    /// Adds edges to `owner`'s route.
    pub(crate) fn add(&mut self, owner: ActorId, more: impl IntoIterator<Item = Edge>) {
        self.take_out(owner);
        self.table.entry(owner).or_default().add(more);
    }

    /// Removes the edge of `owner`'s route to `to` with this index there. Returns whether there was one.
    pub(crate) fn remove(&mut self, owner: ActorId, to: Place, edge: EdgeIdx) -> bool {
        self.take_out(owner);
        self.table.get_mut(&owner).is_some_and(|edges| edges.remove(to, edge))
    }

    /// Moves `owner`'s from the list to the table, if they're there.
    fn take_out(&mut self, owner: ActorId) {
        if let Some(i) = self.few.find(owner) {
            self.table.insert(owner, self.few.edges(i));
            let entry = &mut self.few.entries[i];
            *entry = Entry::new(entry.index(), entry.first(), Packed::MOVED);
        }
    }

    /// Adds these, all at once. (Only a sender whose edges come together gets into the list.)
    pub(crate) fn add_all(&mut self, mut new: Vec<NewSlices>) {
        for (owner, edges) in new.iter_mut().flat_map(|n| std::mem::take(&mut n.many)) {
            self.take_out(owner);
            match self.table.entry(owner) {
                Vacant(empty) => _ = empty.insert(edges),
                Occupied(mut own) => own.get_mut().add(edges.iter()),
            }
        }
        // Those in the list go into a new one, with the others.
        new.insert(
            0,
            self.few.iter().map(|(owner, i)| (owner, self.few.edges(i))).collect(),
        );
        self.few = Few::default();
        let mut order: Vec<InOrder> = (0..)
            .zip(&new)
            .flat_map(|(of, n)| (0..).zip(&n.few).map(move |(i, &(owner, ..))| InOrder { owner, of, i }))
            .collect();
        order.sort_unstable();
        // (But for those that are in the table, or here twice.)
        let mut others = Vec::new();
        let mut before = None;
        order.retain(|s| {
            let alone = before.replace(s.owner) != Some(s.owner) && !self.table.contains_key(&s.owner);
            if !alone {
                others.push(*s);
            }
            alone
        });
        self.few = Few::new(&order, &new);
        for s in others {
            self.add(s.owner, new[s.of as usize].edges(s.i as usize).iter());
        }
    }

    /// Moves everyone with few edges to the list.
    #[cfg(feature = "serde")]
    pub(crate) fn tidy(&mut self) {
        let all = std::mem::take(&mut self.table);
        self.add_all(vec![all.into_iter().collect()]);
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        let lists: usize = self.table.values().map(Edges::memory_bytes).sum();
        self.few.memory_bytes() + self.table.len() * size_of::<(ActorId, Edges)>() + lists
    }
}

/// Slices to add at once (see [`Slices::add_all`]).
#[derive(Debug, Default)]
pub(crate) struct NewSlices {
    /// Senders with few edges, the first of their pairs, and the rest of an entry.
    few: Vec<(ActorId, u32, Packed)>,
    pairs: Vec<Pair>,
    /// All others.
    many: Vec<(ActorId, Edges)>,
}

/// One of `few` in some [`NewSlices`], to be put in order.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InOrder {
    owner: ActorId,
    /// Which of them.
    of: u32,
    /// Its place there.
    i: u32,
}

impl NewSlices {
    /// Adds `owner`'s: these edges, those with the shortest delays first. (`pairs` is for using memory again.)
    pub(crate) fn add(
        &mut self,
        owner: ActorId,
        edges: impl ExactSizeIterator<Item = Edge> + Clone,
        pairs: &mut Vec<Pair>,
    ) {
        let shape = Shape::write(edges, pairs);
        if pairs.is_empty() {
            return;
        }
        // (In the list, every pair is an edge.)
        let few = pairs.len() <= FEW && pairs.len() == shape.len as usize;
        match (Packed::new(shape), u32::try_from(self.pairs.len())) {
            (Some(packed), Ok(first)) if few => {
                self.few.push((owner, first, packed));
                self.pairs.extend_from_slice(pairs);
            }
            _ => self.many.push((owner, Edges::of(pairs, shape))),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.few.is_empty() && self.many.is_empty()
    }

    fn pairs_of(&self, i: usize) -> &[Pair] {
        let end = self.few.get(i + 1).map_or(self.pairs.len(), |next| next.1 as usize);
        &self.pairs[self.few[i].1 as usize..end]
    }

    fn edges(&self, i: usize) -> Edges {
        let (.., packed) = self.few[i];
        let pairs: Arc<[Pair]> = self.pairs_of(i).into();
        Edges::part(&pairs, 0..pairs.len() as u32, packed.shortest_ns(), packed.bits())
    }
}

impl FromIterator<(ActorId, Edges)> for NewSlices {
    fn from_iter<T: IntoIterator<Item = (ActorId, Edges)>>(all: T) -> Self {
        let mut new = Self::default();
        let (mut edges, mut pairs) = (Vec::new(), Vec::new());
        for (owner, own) in all {
            edges.clear();
            edges.extend(own.iter());
            new.add(owner, edges.iter().copied(), &mut pairs);
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::route::splitmix;

    /// Random numbers below what is asked.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, n: u64) -> u64 {
            self.0 += 1;
            splitmix(self.0) % n
        }

        /// Up to 40 edges, but mostly few; most with delays and indices as in a network, some with any.
        fn edges(&mut self) -> Vec<Edge> {
            let most = [2, 5, 18, 41][self.below(4) as usize];
            let (index, delay) =
                [(1 << 10, 5_000_000), (1 << 10, 5_000_000), (1 << 32, 1 << 32)][self.below(3) as usize];
            let mut edges: Vec<Edge> = (0..self.below(most))
                .map(|_| {
                    let to = Place::new(self.below(3) as u32, self.below(100) as u32);
                    Edge::from_parts(to, EdgeIdx(self.below(index) as u32), self.below(delay) as u32)
                })
                .collect();
            edges.sort_by_key(|e| e.delay());
            edges
        }

        /// In one of a few blocks, two of them next to each other, or one that nobody else is in.
        fn owner(&mut self) -> ActorId {
            let block = [0, 7, 8, 500, 3][self.below(5) as usize];
            let index = [self.below(1 << 16), self.below(300), 0, u64::from(u16::MAX)][self.below(4) as usize];
            ActorId::from_raw(block << ActorId::BLOCK_BITS | index)
        }
    }

    type Plain = BTreeMap<ActorId, Vec<Edge>>;

    fn add(plain: &mut Plain, owner: ActorId, more: &[Edge]) {
        let edges = plain.entry(owner).or_default();
        edges.extend(more);
        edges.sort_by_key(|e| e.delay());
    }

    fn check(slices: &Slices, plain: &Plain, dice: &mut Dice) {
        let mut all: Vec<_> = (slices.iter())
            .map(|(owner, edges)| (owner, edges.iter().collect::<Vec<_>>()))
            .filter(|(_, edges)| !edges.is_empty())
            .collect();
        all.sort_by_key(|&(owner, _)| owner);
        let wanted: Vec<_> = (plain.iter())
            .filter(|(_, edges)| !edges.is_empty())
            .map(|(&owner, edges)| (owner, edges.clone()))
            .collect();
        assert_eq!(all, wanted);
        let others: Vec<ActorId> = (0..100).map(|_| dice.owner()).collect();
        for &owner in plain.keys().chain(&others) {
            let edges = slices.get(owner).unwrap_or_default();
            let wanted = plain.get(&owner).cloned().unwrap_or_default();
            assert_eq!(edges.iter().collect::<Vec<_>>(), wanted);
            assert_eq!(edges.len(), wanted.len());
            let delays = wanted.first().zip(wanted.last()).map(|(a, b)| (a.delay(), b.delay()));
            assert_eq!(edges.delays(), delays);
        }
    }

    #[test]
    fn slices_are_the_same_in_the_list_and_in_the_table() {
        for seed in 0..60 {
            let mut dice = Dice(seed << 32);
            let (mut slices, mut plain) = (Slices::default(), Plain::new());
            check(&slices, &plain, &mut dice);
            for _ in 0..4 {
                // Many at once, in several parts,
                let mut parts = Vec::new();
                let mut pairs = Vec::new();
                for _ in 0..dice.below(4) {
                    let mut part = NewSlices::default();
                    for _ in 0..dice.below(200) {
                        let (owner, edges) = (dice.owner(), dice.edges());
                        if plain.get(&owner).is_none_or(Vec::is_empty) {
                            part.add(owner, edges.iter().copied(), &mut pairs);
                            add(&mut plain, owner, &edges);
                        }
                    }
                    parts.push(part);
                }
                slices.add_all(parts);
                check(&slices, &plain, &mut dice);
                // then one by one.
                for _ in 0..dice.below(100) {
                    let owner = dice.owner();
                    let edges = dice.edges();
                    slices.add(owner, edges.iter().copied());
                    add(&mut plain, owner, &edges);
                }
                for owner in plain.keys().copied().collect::<Vec<_>>() {
                    let edges = plain.get_mut(&owner).expect("it is there");
                    if dice.below(3) == 0 && !edges.is_empty() {
                        let gone = edges[dice.below(edges.len() as u64) as usize];
                        let first = edges.iter().position(|e| (e.to, e.edge) == (gone.to, gone.edge));
                        edges.remove(first.expect("it is there"));
                        assert!(slices.remove(owner, gone.to, gone.edge));
                    }
                    assert!(!slices.remove(owner, Place::new(9, 0), EdgeIdx(0)));
                }
                check(&slices, &plain, &mut dice);
                #[cfg(feature = "serde")]
                {
                    slices.tidy();
                    check(&slices, &plain, &mut dice);
                }
            }
        }
    }

    #[test]
    fn a_slice_added_twice_has_the_edges_of_both() {
        let edge = |i: u32| Edge::from_parts(Place::new(0, i), EdgeIdx(i), 1_000);
        let owner = ActorId::from_raw(5);
        let part = |own: std::ops::Range<u32>| {
            let mut part = NewSlices::default();
            part.add(owner, own.map(edge), &mut Vec::new());
            part
        };
        // In one go and one after the other, a few edges and many.
        for (a, b) in [(2, 5), (2, 50), (48, 50)] {
            for together in [true, false] {
                let mut slices = Slices::default();
                if together {
                    slices.add_all(vec![part(0..a), part(a..b)]);
                } else {
                    slices.add_all(vec![part(0..a)]);
                    slices.add_all(vec![part(a..b)]);
                }
                let mut edges: Vec<Edge> = slices.get(owner).expect("it is there").iter().collect();
                edges.sort_by_key(|e| e.edge.0);
                assert_eq!(edges, (0..b).map(edge).collect::<Vec<_>>());
                assert_eq!(slices.iter().count(), 1);
            }
        }
    }

    #[test]
    fn a_sender_with_one_edge_takes_little_memory() {
        let mut part = NewSlices::default();
        for i in 0..100_000 {
            let edge = Edge::from_parts(Place::new(0, i % 1_000), EdgeIdx(i % 100), 3_000_000);
            part.add(ActorId::from_raw(u64::from(i) * 7), [edge].into_iter(), &mut Vec::new());
        }
        let mut slices = Slices::default();
        slices.add_all(vec![part]);
        assert!(slices.table.is_empty());
        let each = slices.memory_bytes() as f64 / 100_000.0;
        assert!(each < 21.0, "{each} bytes");
    }
}
