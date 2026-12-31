//! Which actor each neuron is, and which neuron an actor is.

use std::ops::Range;
use std::sync::Arc;

use spikes_dna::NeuronRuns;
use tempo_runtime::{ActorId, BlockId};

/// The actors behind a network's neurons, both ways. A copy shares them.
///
/// Neurons are numbered densely, in the description's order. Their ids aren't in that order: they come in blocks, one or
/// more for each partition.
#[derive(Clone, Debug)]
pub struct NeuronIds(Tables);

#[derive(Clone, Debug)]
enum Tables {
    Each(Arc<Each>),
    Runs(Arc<Runs>),
}

impl Default for NeuronIds {
    fn default() -> Self {
        Self(Tables::Each(Arc::default()))
    }
}

/// Every neuron for itself, in 8 bytes. The blocks with neurons are numbered, too, so an id takes 4 bytes: its block's number
/// and its place in the block. And for each block, the neurons in it are listed by their place.
#[derive(Debug, Default)]
struct Each {
    /// By neuron: its block's number among [`Self::blocks`] and its place there, 16 bits each.
    ids: Vec<u32>,
    /// The blocks that have neurons, by their number here.
    blocks: Vec<BlockId>,
    /// By block (all there are): where its neurons begin in [`Self::neurons`], and how many places it has there.
    starts: Vec<(u32, u32)>,
    /// Each block's neurons, by place. (`u32::MAX`: not a neuron.)
    neurons: Vec<u32>,
}

impl NeuronIds {
    /// Of these actors: the neurons in order.
    ///
    /// # Panics
    /// If there are 2³² neurons or more, or if they are in more than 2¹⁶ blocks.
    pub fn new(actors: impl Iterator<Item = ActorId> + Clone) -> Self {
        let len = actors.clone().count() as u32;
        Self(Tables::Each(Arc::new(Each::new(
            len,
            (0..).zip(actors).map(|(i, id)| (i, 1, id)),
        ))))
    }

    /// Of `len` neurons in runs: neurons with consecutive numbers whose actors have consecutive places in a block. `runs`: each
    /// one's first neuron, how many there are, and the first one's actor, block by block and by their places there. That takes
    /// about 20 bytes per run, or 8 per neuron if that's less.
    pub(crate) fn in_runs(len: u32, runs: Vec<(u32, u32, ActorId)>) -> Self {
        if runs.len() / 2 > len as usize / 5 {
            return Self(Tables::Each(Arc::new(Each::new(len, runs.iter().copied()))));
        }
        let mut starts: Vec<(u32, u32)> = Vec::new();
        for (&(_, _, id), i) in runs.iter().zip(0..) {
            let block = id.block().raw() as usize;
            if starts.len() <= block {
                starts.resize(block + 1, (i, i));
            }
            starts[block].1 = i + 1;
        }
        let mut order: Vec<u32> = (0..runs.len() as u32).collect();
        order.sort_unstable_by_key(|&i| runs[i as usize].0);
        let mut by_place = vec![0; runs.len()];
        for (&i, run) in order.iter().zip(0..) {
            by_place[i as usize] = run;
        }
        let runs = Runs {
            len,
            ids: order.iter().map(|&i| runs[i as usize].2).collect(),
            numbers: RunIndex::new(order.iter().map(|&i| runs[i as usize].0).collect(), len),
            starts,
            by_place,
        };
        Self(Tables::Runs(Arc::new(runs)))
    }

    /// How many neurons there are.
    pub fn len(&self) -> usize {
        match &self.0 {
            Tables::Each(own) => own.ids.len(),
            Tables::Runs(own) => own.len as usize,
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The actor that neuron `index` is.
    #[inline]
    pub fn get(&self, index: u32) -> Option<ActorId> {
        match &self.0 {
            Tables::Each(own) => {
                let id = *own.ids.get(index as usize)?;
                Some(ActorId::from_parts(own.blocks[(id >> 16) as usize], id as u16))
            }
            Tables::Runs(own) => {
                let (run, further) = (index < own.len).then(|| own.numbers.of(index))?;
                let first = own.ids[run];
                Some(ActorId::from_parts(
                    first.block(),
                    first.index_in_block() + further as u16,
                ))
            }
        }
    }

    /// The actor that neuron `index` is.
    ///
    /// # Panics
    /// If there is no such neuron.
    pub fn at(&self, index: u32) -> ActorId {
        self.get(index).expect("a neuron of the network")
    }

    /// The neuron that this actor is.
    pub fn index(&self, id: ActorId) -> Option<u32> {
        let block = usize::try_from(id.block().raw()).ok()?;
        let place = u32::from(id.index_in_block());
        match &self.0 {
            Tables::Each(own) => {
                let &(start, places) = own.starts.get(block)?;
                if place >= places {
                    return None;
                }
                Some(own.neurons[(start + place) as usize]).filter(|&neuron| neuron != u32::MAX)
            }
            Tables::Runs(own) => {
                let &(first, end) = own.starts.get(block)?;
                let there = &own.by_place[first as usize..end as usize];
                let after = there.partition_point(|&run| u32::from(own.ids[run as usize].index_in_block()) <= place);
                let run = there[after.checked_sub(1)?] as usize;
                let neuron = own.numbers.first(run) + (place - u32::from(own.ids[run].index_in_block()));
                (neuron < own.numbers.first(run + 1)).then_some(neuron)
            }
        }
    }

    /// The neurons, in order, in stretches of consecutive ones whose actors are in the same block, so on the same shard of the
    /// same node: each with the first one's actor. (Neighbors can be in the same block, too.)
    pub fn stretches(&self) -> impl Iterator<Item = (Range<u32>, ActorId)> + '_ {
        self.stretches_from(0)
    }

    /// The same without the neurons before `first`.
    pub fn stretches_from(&self, first: u32) -> impl Iterator<Item = (Range<u32>, ActorId)> + '_ {
        let mut next = first;
        std::iter::from_fn(move || {
            let first = next;
            let actor = self.get(first)?;
            next = match &self.0 {
                Tables::Each(own) => {
                    let block = |id: &u32| id >> 16;
                    let there = &own.ids[first as usize..];
                    first + there.iter().take_while(|id| block(id) == block(&there[0])).count() as u32
                }
                Tables::Runs(own) => own.numbers.first(own.numbers.of(first).0 + 1),
            };
            Some((first..next, actor))
        })
    }

    /// The neurons, ascending, whose actors are `here`, which must hold for all actors of a block or none.
    pub fn those(&self, here: impl Fn(ActorId) -> bool) -> NeuronRuns {
        let mut found = NeuronRuns::new();
        for (neurons, _) in self.stretches().filter(|(_, first)| here(*first)) {
            found.push_range(neurons);
        }
        found
    }

    /// Every neuron's actor, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = ActorId> + Clone + '_ {
        (0..self.len()).map(|i| self.at(i as u32))
    }
}

impl Each {
    /// Of `len` neurons: some with consecutive numbers, how many, and the first one's actor (the others' follow it in its block).
    fn new(len: u32, runs: impl Iterator<Item = (u32, u32, ActorId)> + Clone) -> Self {
        // How many places each block has, and then each one's number and where it starts.
        let mut starts: Vec<(u32, u32)> = Vec::new();
        for (_, count, id) in runs.clone() {
            let block = id.block().raw() as usize;
            if starts.len() <= block {
                starts.resize(block + 1, (0, 0));
            }
            starts[block].1 = starts[block].1.max(u32::from(id.index_in_block()) + count);
        }
        let mut blocks = Vec::new();
        let mut numbers = vec![0; starts.len()];
        let mut places = 0u32;
        for (block, (start, count)) in starts.iter_mut().enumerate().filter(|(_, b)| b.1 > 0) {
            *start = places;
            places = places.checked_add(*count).expect("fewer than 2³² neurons");
            numbers[block] = u32::from(u16::try_from(blocks.len()).expect("at most 2¹⁶ blocks of neurons"));
            blocks.push(BlockId::new(block as u64));
        }
        let mut ids = vec![0; len as usize];
        let mut neurons = vec![u32::MAX; places as usize];
        for (first, count, id) in runs {
            let block = id.block().raw() as usize;
            let place = u32::from(id.index_in_block());
            for i in 0..count {
                ids[(first + i) as usize] = numbers[block] << 16 | (place + i);
                neurons[(starts[block].0 + place + i) as usize] = first + i;
            }
        }
        Self {
            ids,
            blocks,
            starts,
            neurons,
        }
    }
}

/// Neurons in runs (see [`NeuronIds::in_runs`]).
#[derive(Debug)]
struct Runs {
    len: u32,
    /// The runs by their numbers, and the actor that each one's first neuron is.
    numbers: RunIndex,
    ids: Vec<ActorId>,
    /// By block (all there are): which of [`Self::by_place`] are its runs.
    starts: Vec<(u32, u32)>,
    /// The runs, block by block and by their places there.
    by_place: Vec<u32>,
}

/// Runs of consecutive numbers, one after the other, to find the one that a number is in.
#[derive(Debug, Default)]
pub(crate) struct RunIndex {
    /// Each run's first number, and the end of the last.
    firsts: Vec<u32>,
    /// By number divided by 2 to the power of `shift`: the last run that begins there or before. So only the runs between two
    /// of these are searched.
    guide: Vec<u32>,
    shift: u32,
}

impl RunIndex {
    /// Runs that begin with these numbers (ascending, the first is 0), and the end of the last one.
    pub(crate) fn new(mut firsts: Vec<u32>, end: u32) -> Self {
        let shift = (end / firsts.len().max(1) as u32).max(1).ilog2();
        let mut guide = Vec::with_capacity((end >> shift) as usize + 2);
        let mut run = 0;
        for i in 0..=u64::from(end >> shift) + 1 {
            while firsts.get(run + 1).is_some_and(|&first| u64::from(first) <= i << shift) {
                run += 1;
            }
            guide.push(run as u32);
        }
        firsts.push(end);
        Self { firsts, guide, shift }
    }

    /// The run that `number` (below the end) is in, and its place there.
    #[inline]
    pub(crate) fn of(&self, number: u32) -> (usize, u32) {
        let at = (number >> self.shift) as usize;
        let (first, last) = (self.guide[at] as usize, self.guide[at + 1] as usize);
        let run = first + self.firsts[first + 1..=last].partition_point(|&f| f <= number);
        (run, number - self.firsts[run])
    }

    /// The first number of a run, or the end for the one after the last.
    pub(crate) fn first(&self, run: usize) -> u32 {
        self.firsts[run]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neurons_and_actors_are_found_both_ways() {
        let id = |block, place| ActorId::from_parts(BlockId::new(block), place);
        // Two blocks, a gap in one of them, and blocks without neurons before and between.
        let actors = [id(9, 0), id(2, 65_535), id(9, 1), id(2, 0), id(9, 3)];
        let ids = NeuronIds::new(actors.iter().copied());
        assert_eq!(ids.len(), 5);
        assert!(ids.iter().eq(actors.iter().copied()));
        assert!((ids.stretches()).eq(actors.iter().zip(0..).map(|(&id, i)| (i..i + 1, id))));
        assert_eq!(ids.those(|id| id.block() == BlockId::new(9)), vec![0, 2, 4].into());
        for (&actor, i) in actors.iter().zip(0..) {
            assert_eq!((ids.get(i), ids.index(actor)), (Some(actor), Some(i)));
        }
        for other in [id(9, 2), id(9, 4), id(2, 1), id(3, 0), id(10, 0), ActorId::WORLD] {
            assert_eq!(ids.index(other), None, "{other}");
        }
        assert_eq!(ids.get(5), None);
        assert!(NeuronIds::default().is_empty());
        assert!(NeuronIds::in_runs(0, Vec::new()).is_empty());
        assert_eq!(NeuronIds::in_runs(0, Vec::new()).index(id(0, 0)), None);
        assert_eq!(NeuronIds::default().index(id(0, 0)), None);
    }

    #[test]
    fn neurons_in_runs_are_found_both_ways() {
        let id = |block, place| ActorId::from_parts(BlockId::new(block), place);
        // Runs of very different lengths, over three blocks; other actors before, between and after them.
        let runs = [
            (0, 5, id(3, 10)),
            (5, 100_000 - 65_000, id(7, 0)),
            (35_005, 1, id(3, 0)),
            (35_006, 1, id(3, 15)),
            (35_007, 60_000, id(9, 5_536)),
            (95_007, 3, id(9, 0)),
        ];
        let len = 95_010;
        let mut by_place = runs.to_vec();
        by_place.sort_by_key(|run| run.2);
        let ids = NeuronIds::in_runs(len, by_place);
        assert_eq!((ids.len(), ids.is_empty()), (len as usize, false));
        let expected = runs.iter().flat_map(|&(_, count, first)| {
            (0..count).map(move |i| ActorId::from_parts(first.block(), first.index_in_block() + i as u16))
        });
        assert!(ids.iter().eq(expected));
        assert!((ids.stretches()).eq(runs.iter().map(|&(first, count, id)| (first..first + count, id))));
        let in_block = |block| ids.those(|id| id.block() == BlockId::new(block));
        assert_eq!(in_block(3), vec![0, 1, 2, 3, 4, 35_005, 35_006].into());
        assert_eq!(in_block(9), (35_007..95_010).into());
        assert!(in_block(4).is_empty());
        for (id, i) in ids.iter().zip(0..) {
            assert_eq!(ids.index(id), Some(i));
        }
        assert_eq!(ids.get(len), None);
        for other in [
            id(3, 1),
            id(3, 9),
            id(3, 16),
            id(9, 3),
            id(7, 35_000),
            id(4, 0),
            id(10, 0),
            ActorId::WORLD,
        ] {
            assert_eq!(ids.index(other), None, "{other}");
        }
    }

    /// Neurons whose actors are in quite another order are kept one by one.
    #[test]
    fn neurons_in_many_runs_are_found_both_ways() {
        let id = |k: u32| ActorId::from_parts(BlockId::new(u64::from(2 + k / 100)), (k % 100) as u16);
        // (Every number below 1,999 once: that is prime.)
        let runs: Vec<_> = (0..1_999).map(|k| ((7 * k + 3) % 1_999, 1, id(k))).collect();
        let ids = NeuronIds::in_runs(1_999, runs.clone());
        assert!(matches!(ids.0, Tables::Each(_)));
        let mut next = 0;
        for (neurons, first) in ids.stretches() {
            assert_eq!((neurons.start, ids.get(next)), (next, Some(first)));
            assert!(neurons.clone().all(|i| ids.at(i).block() == first.block()));
            next = neurons.end;
        }
        assert_eq!(next, 1_999);
        for (i, _, actor) in runs {
            assert_eq!((ids.get(i), ids.index(actor)), (Some(actor), Some(i)));
        }
        assert_eq!((ids.get(1_999), ids.index(id(1_999))), (None, None));
    }
}
