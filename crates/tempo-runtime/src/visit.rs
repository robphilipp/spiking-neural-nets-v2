//! Going through all actors of a type, between events: for looking at the state of many at once.

use std::marker::PhantomData;

use tempo_core::{ActorId, BlockId, SimTime};

use crate::Actor;
use crate::events::{Emitted, EventOut};
use crate::shard::{Arena, KindStore, Shard};
use crate::steps::Stepping;

/// The actors of type `A` on one shard, for [`Control::visit`](crate::Control::visit) and
/// [`Runtime::visit`](crate::Runtime::visit).
pub struct Visit<'a, A, M, E> {
    shard: u16,
    at: SimTime,
    stores: &'a mut [Box<dyn KindStore<M, E>>],
    stepping: Option<&'a mut Stepping<M, E>>,
    blocks: &'a [BlockId],
    events: &'a mut EventOut<E>,
    kind: PhantomData<fn() -> A>,
}

impl<A, M, E> std::fmt::Debug for Visit<'_, A, M, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visit")
            .field("shard", &self.shard)
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl<A: Actor<M, E>, M: Clone + 'static, E: Clone + 'static> Visit<'_, A, M, E> {
    /// The shard's number on this node, from 0.
    pub fn shard(&self) -> usize {
        usize::from(self.shard)
    }

    /// The time the actors have come to: everything before it has reached them, and nothing after.
    pub fn at(&self) -> SimTime {
        self.at
    }

    /// Goes through the actors, in the order of their IDs.
    pub fn each(&mut self, mut f: impl FnMut(&A, &mut Visited<'_, E>)) {
        for (store, block) in self.blocks.iter().enumerate() {
            let arena = self.stores[store].as_any().downcast_ref::<Arena<A>>();
            for index in 0..arena.map_or(0, |a| a.actors.len()) {
                if let Some(stepping) = &mut self.stepping {
                    stepping.show(self.stores, store, index as u32);
                }
                let arena = self.stores[store].as_any().downcast_ref::<Arena<A>>();
                let Some(actor) = arena.and_then(|a| a.actors.get(index)) else {
                    break;
                };
                let mut visited = Visited {
                    id: ActorId::from_parts(*block, index as u16),
                    at: self.at,
                    events: self.events,
                };
                f(actor, &mut visited);
            }
        }
    }
}

/// An actor that is being visited.
pub struct Visited<'a, E> {
    id: ActorId,
    at: SimTime,
    events: &'a mut EventOut<E>,
}

impl<E> std::fmt::Debug for Visited<'_, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visited")
            .field("id", &self.id)
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl<E: Clone> Visited<'_, E> {
    /// The actor's ID.
    pub fn id(&self) -> ActorId {
        self.id
    }

    /// Emits an event as if the actor had, at [`Visit::at`].
    pub fn emit(&mut self, event: E) {
        self.events.emit(Emitted {
            at: self.at,
            src: self.id,
            event,
        });
    }
}

impl<M: Clone + 'static, E: Clone + 'static> Shard<M, E> {
    /// Has `f` go through the actors of type `A`, and hands on what it emits. Only between windows.
    pub(crate) fn visit<A: Actor<M, E>, R>(&mut self, f: impl FnOnce(&mut Visit<'_, A, M, E>) -> R) -> R {
        let core = &mut self.core;
        let result = f(&mut Visit {
            shard: core.shard,
            at: core.window_end,
            stores: &mut self.stores,
            stepping: self.stepping.as_mut(),
            blocks: &core.blocks,
            events: &mut core.events,
            kind: PhantomData,
        });
        core.events.flush(false);
        result
    }
}
