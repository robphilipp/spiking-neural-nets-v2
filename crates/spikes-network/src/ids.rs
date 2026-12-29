//! Which actor each neuron is, and which neuron an actor is.

use std::sync::Arc;

use tempo_runtime::{ActorId, BlockId};

/// The actors behind a network's neurons, both ways, in 8 bytes per neuron. A copy shares them.
///
/// Neurons are numbered densely, in the description's order. Their ids aren't in that order: they come in blocks, one or
/// more for each partition. Here the blocks with neurons are numbered, too, so an id takes 4 bytes: its block's number and its
/// place in the block. And for each block, the neurons in it are listed by their place.
#[derive(Clone, Debug, Default)]
pub struct NeuronIds(Arc<Tables>);

#[derive(Debug, Default)]
struct Tables {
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
        // How many places each block has, and then each one's number and where it starts.
        let mut starts: Vec<(u32, u32)> = Vec::new();
        for id in actors.clone() {
            let block = id.block().raw() as usize;
            if starts.len() <= block {
                starts.resize(block + 1, (0, 0));
            }
            starts[block].1 = starts[block].1.max(u32::from(id.index_in_block()) + 1);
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
        let mut ids = Vec::with_capacity(actors.size_hint().0);
        let mut neurons = vec![u32::MAX; places as usize];
        for (id, neuron) in actors.zip(0u32..) {
            let block = id.block().raw() as usize;
            let place = u32::from(id.index_in_block());
            ids.push(numbers[block] << 16 | place);
            neurons[(starts[block].0 + place) as usize] = neuron;
        }
        ids.shrink_to_fit();
        Self(Arc::new(Tables {
            ids,
            blocks,
            starts,
            neurons,
        }))
    }

    /// How many neurons there are.
    pub fn len(&self) -> usize {
        self.0.ids.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.ids.is_empty()
    }

    /// The actor that neuron `index` is.
    pub fn get(&self, index: u32) -> Option<ActorId> {
        let id = *self.0.ids.get(index as usize)?;
        Some(ActorId::from_parts(self.0.blocks[(id >> 16) as usize], id as u16))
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
        let &(start, places) = self.0.starts.get(usize::try_from(id.block().raw()).ok()?)?;
        let place = u32::from(id.index_in_block());
        if place >= places {
            return None;
        }
        Some(self.0.neurons[(start + place) as usize]).filter(|&neuron| neuron != u32::MAX)
    }

    /// Every neuron's actor, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = ActorId> + Clone + '_ {
        (0..self.0.ids.len()).map(|i| self.at(i as u32))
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
        for (&actor, i) in actors.iter().zip(0..) {
            assert_eq!((ids.get(i), ids.index(actor)), (Some(actor), Some(i)));
        }
        for other in [id(9, 2), id(9, 4), id(2, 1), id(3, 0), id(10, 0), ActorId::WORLD] {
            assert_eq!(ids.index(other), None, "{other}");
        }
        assert_eq!(ids.get(5), None);
        assert!(NeuronIds::default().is_empty());
        assert_eq!(NeuronIds::default().index(id(0, 0)), None);
    }
}
