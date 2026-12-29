//! Which neuron each of a neuron's synapses comes from.

use tempo_runtime::ActorId;

/// The senders of a neuron's incoming synapses, in the synapses' order: 4 bytes each, unless the network has more than 65,534
/// blocks of neurons.
#[derive(Clone, Debug)]
pub enum Senders {
    /// IDs below 2³² − 1, and [`NONE`] for none ([`ActorId::WORLD`]).
    Small(Vec<u32>),
    /// Any IDs.
    Any(Vec<ActorId>),
}

const NONE: u32 = u32::MAX;

fn small(id: ActorId) -> Option<u32> {
    if id == ActorId::WORLD {
        return Some(NONE);
    }
    u32::try_from(id.raw()).ok().filter(|&raw| raw != NONE)
}

impl Default for Senders {
    fn default() -> Self {
        Self::Small(Vec::new())
    }
}

impl Senders {
    /// How many there are: as many as synapses.
    pub fn len(&self) -> usize {
        match self {
            Self::Small(ids) => ids.len(),
            Self::Any(ids) => ids.len(),
        }
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The sender of a synapse ([`ActorId::WORLD`] for a pruned one).
    ///
    /// # Panics
    /// If there is no such synapse.
    pub fn get(&self, synapse: usize) -> ActorId {
        match self {
            Self::Small(ids) => match ids[synapse] {
                NONE => ActorId::WORLD,
                raw => ActorId::from_raw(u64::from(raw)),
            },
            Self::Any(ids) => ids[synapse],
        }
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = ActorId> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }

    /// Adds the next synapse's sender.
    pub fn push(&mut self, id: ActorId) {
        match (self.fitting(id), small(id)) {
            (Self::Small(ids), Some(id)) => ids.push(id),
            (Self::Any(ids), _) => ids.push(id),
            (Self::Small(_), None) => unreachable!("made to fit"),
        }
    }

    /// Changes a synapse's sender.
    ///
    /// # Panics
    /// If there is no such synapse.
    pub fn set(&mut self, synapse: usize, id: ActorId) {
        match (self.fitting(id), small(id)) {
            (Self::Small(ids), Some(id)) => ids[synapse] = id,
            (Self::Any(ids), _) => ids[synapse] = id,
            (Self::Small(_), None) => unreachable!("made to fit"),
        }
    }

    /// Gives back unused memory.
    pub fn shrink_to_fit(&mut self) {
        match self {
            Self::Small(ids) => ids.shrink_to_fit(),
            Self::Any(ids) => ids.shrink_to_fit(),
        }
    }

    /// Itself, with room for this ID.
    fn fitting(&mut self, id: ActorId) -> &mut Self {
        if matches!(self, Self::Small(_)) && small(id).is_none() {
            *self = Self::Any(self.iter().collect());
        }
        self
    }
}

impl FromIterator<ActorId> for Senders {
    fn from_iter<I: IntoIterator<Item = ActorId>>(ids: I) -> Self {
        let mut all = Self::default();
        for id in ids {
            all.push(id);
        }
        all.shrink_to_fit();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn senders_come_back_as_they_were_small_or_not() {
        let mut ids: Vec<ActorId> = [0, 7, u64::from(u32::MAX) - 1].map(ActorId::from_raw).to_vec();
        ids.push(ActorId::WORLD);
        let mut senders: Senders = ids.iter().copied().collect();
        assert!(matches!(senders, Senders::Small(_)));
        assert_eq!(senders.iter().collect::<Vec<_>>(), ids);
        for big in [u64::from(u32::MAX), 1 << 40] {
            ids.push(ActorId::from_raw(big));
            senders.push(ActorId::from_raw(big));
            assert!(matches!(senders, Senders::Any(_)));
            assert_eq!(senders.iter().collect::<Vec<_>>(), ids);
        }
        senders.set(1, ActorId::WORLD);
        assert_eq!((senders.get(1), senders.len()), (ActorId::WORLD, 6));
    }
}
