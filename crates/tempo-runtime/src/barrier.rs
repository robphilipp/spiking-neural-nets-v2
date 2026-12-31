//! The window barrier: all shards meet here at the end of each window. Three values are min-reduced across shards
//! (the earliest pending event time and the proposed lookaheads, between shards and between nodes), and the last shard to arrive turns them into a
//! [`Decision`] about the next window. Every shard receives that same decision, so they all agree on window
//! boundaries even when the decision depends on the wall clock.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// What all shards do next.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decision {
    /// Start of the next window (ns).
    pub(crate) start: u64,
    /// End of the next window (ns, exclusive).
    pub(crate) end: u64,
    /// The agreed lookahead between this node's shards (ns).
    pub(crate) lookahead: u64,
    /// The agreed lookahead between nodes (ns).
    pub(crate) node_lookahead: u64,
    /// How far this node may go before it checks in with the others again (ns; the window's end without a cluster).
    pub(crate) epoch_end: u64,
    /// The nodes checked in: an epoch starts with this window.
    pub(crate) checked_in: bool,
    /// Stop the run.
    pub(crate) stop: bool,
    /// Save the run's state before going on.
    pub(crate) save: bool,
}

/// What a shard brings to a crossing (each is min-reduced).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Proposal {
    /// Its earliest pending event (ns).
    pub(crate) next: u64,
    /// The shortest delay it knows of between shards of this node (ns).
    pub(crate) lookahead: u64,
    /// The shortest delay it knows of between nodes (ns).
    pub(crate) node_lookahead: u64,
}

impl Decision {
    pub(crate) const STOP: Self = Self {
        start: u64::MAX,
        end: u64::MAX,
        lookahead: u64::MAX,
        node_lookahead: u64::MAX,
        epoch_end: u64::MAX,
        checked_in: true,
        stop: true,
        save: false,
    };
}

/// One crossing's reduced inputs and published decision.
#[derive(Debug)]
struct Slot {
    next: AtomicU64,
    lookahead: AtomicU64,
    node_lookahead: AtomicU64,
    start: AtomicU64,
    end: AtomicU64,
    decided_lookahead: AtomicU64,
    decided_node_lookahead: AtomicU64,
    epoch_end: AtomicU64,
    checked_in: AtomicBool,
    stop: AtomicBool,
    save: AtomicBool,
}

impl Slot {
    fn new() -> Self {
        Self {
            next: AtomicU64::new(u64::MAX),
            lookahead: AtomicU64::new(u64::MAX),
            node_lookahead: AtomicU64::new(u64::MAX),
            start: AtomicU64::new(0),
            end: AtomicU64::new(0),
            decided_lookahead: AtomicU64::new(0),
            decided_node_lookahead: AtomicU64::new(0),
            epoch_end: AtomicU64::new(0),
            checked_in: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            save: AtomicBool::new(false),
        }
    }
}

/// A reusable barrier with min-reductions. Each crossing ("generation") uses one of two slots, so a slot is never
/// reset while a slow shard may still be reading it.
#[derive(Debug)]
pub(crate) struct WindowBarrier {
    n: usize,
    arrived: AtomicUsize,
    generation: AtomicU64,
    slots: [Slot; 2],
    poisoned: AtomicBool,
}

impl WindowBarrier {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            n,
            arrived: AtomicUsize::new(0),
            generation: AtomicU64::new(0),
            slots: [Slot::new(), Slot::new()],
            poisoned: AtomicBool::new(false),
        }
    }

    /// Waits for every shard. The last to arrive calls `decide(minimum of each value, idle)`; everyone gets its
    /// result. Shards that wait call `idle` now and then (and `decide` may too, if it waits).
    pub(crate) fn arrive(
        &self,
        proposal: Proposal,
        idle: &mut dyn FnMut(),
        decide: impl FnOnce(Proposal, &mut dyn FnMut()) -> Decision,
    ) -> Decision {
        if self.n == 1 {
            return self.finish(decide(proposal, idle));
        }
        let generation = self.generation.load(Ordering::Acquire);
        let slot = &self.slots[(generation & 1) as usize];
        slot.next.fetch_min(proposal.next, Ordering::AcqRel);
        slot.lookahead.fetch_min(proposal.lookahead, Ordering::AcqRel);
        slot.node_lookahead.fetch_min(proposal.node_lookahead, Ordering::AcqRel);
        if self.arrived.fetch_add(1, Ordering::AcqRel) + 1 == self.n {
            let decision = self.finish(decide(
                Proposal {
                    next: slot.next.load(Ordering::Acquire),
                    lookahead: slot.lookahead.load(Ordering::Acquire),
                    node_lookahead: slot.node_lookahead.load(Ordering::Acquire),
                },
                idle,
            ));
            slot.start.store(decision.start, Ordering::Relaxed);
            slot.end.store(decision.end, Ordering::Relaxed);
            slot.decided_lookahead.store(decision.lookahead, Ordering::Relaxed);
            slot.decided_node_lookahead
                .store(decision.node_lookahead, Ordering::Relaxed);
            slot.epoch_end.store(decision.epoch_end, Ordering::Relaxed);
            slot.checked_in.store(decision.checked_in, Ordering::Relaxed);
            slot.stop.store(decision.stop, Ordering::Relaxed);
            slot.save.store(decision.save, Ordering::Relaxed);
            // Prepare the other slot for the next crossing. Every shard has finished reading it: they all had to
            // arrive here, after reading their previous decision.
            let other = &self.slots[1 - (generation & 1) as usize];
            other.next.store(u64::MAX, Ordering::Relaxed);
            other.lookahead.store(u64::MAX, Ordering::Relaxed);
            other.node_lookahead.store(u64::MAX, Ordering::Relaxed);
            self.arrived.store(0, Ordering::Relaxed);
            self.generation.store(generation + 1, Ordering::Release);
            decision
        } else {
            let mut waiting = Waiting::default();
            while self.generation.load(Ordering::Acquire) == generation {
                if self.is_poisoned() {
                    return Decision::STOP;
                }
                if waiting.goes_on() {
                    idle();
                }
            }
            Decision {
                start: slot.start.load(Ordering::Relaxed),
                end: slot.end.load(Ordering::Relaxed),
                lookahead: slot.decided_lookahead.load(Ordering::Relaxed),
                node_lookahead: slot.decided_node_lookahead.load(Ordering::Relaxed),
                epoch_end: slot.epoch_end.load(Ordering::Relaxed),
                checked_in: slot.checked_in.load(Ordering::Relaxed),
                stop: slot.stop.load(Ordering::Relaxed),
                save: slot.save.load(Ordering::Relaxed),
            }
        }
    }

    fn finish(&self, mut decision: Decision) -> Decision {
        decision.stop |= self.is_poisoned();
        decision
    }

    /// Releases every waiting shard with "stop" (used when a shard panics, so the others don't wait forever).
    pub(crate) fn poison(&self) {
        self.poisoned.store(true, Ordering::Release);
    }

    pub(crate) fn is_poisoned(&self) -> bool {
        self.poisoned.load(Ordering::Acquire)
    }
}

/// How long the shards wait for each other before they sleep in between: longer than windows take.
const PATIENCE: Duration = Duration::from_millis(20);

/// One shard's wait for the others.
#[derive(Default)]
struct Waiting {
    spins: u32,
    since: Option<Instant>,
}

impl Waiting {
    /// Spins briefly, then yields the CPU (so oversubscribed runs, with more shards than cores, still make progress). When
    /// it takes long, as in a paused cluster, sleeps in between. Returns `true` once spinning is over.
    fn goes_on(&mut self) -> bool {
        if self.spins < 128 {
            std::hint::spin_loop();
            self.spins += 1;
            return false;
        }
        if self.since.get_or_insert_with(Instant::now).elapsed() < PATIENCE {
            std::thread::yield_now();
        } else {
            std::thread::sleep(PATIENCE / 100);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decide(p: Proposal, _: &mut dyn FnMut()) -> Decision {
        Decision {
            start: p.next,
            end: p.next + p.lookahead,
            lookahead: p.lookahead,
            node_lookahead: p.node_lookahead,
            epoch_end: p.next + p.node_lookahead,
            checked_in: p.next.is_multiple_of(2_000),
            stop: false,
            save: p.next.is_multiple_of(3_000),
        }
    }

    fn proposal(next: u64, lookahead: u64, node_lookahead: u64) -> Proposal {
        Proposal {
            next,
            lookahead,
            node_lookahead,
        }
    }

    #[test]
    fn every_shard_gets_the_same_decision_every_round() {
        let n = 6;
        let rounds = 2_000u64;
        let barrier = WindowBarrier::new(n);
        std::thread::scope(|s| {
            for shard in 0..n as u64 {
                let barrier = &barrier;
                s.spawn(move || {
                    for round in 0..rounds {
                        // The minima move between shards from round to round.
                        let next = 1_000 * round + (shard + round) % n as u64;
                        let lookahead = 50 + (shard + 2 * round) % n as u64;
                        let between_nodes = 500 + (2 * shard + round) % n as u64;
                        let least = (0..n as u64).map(|s| 500 + (2 * s + round) % n as u64).min().unwrap();
                        let d = barrier.arrive(proposal(next, lookahead, between_nodes), &mut || {}, decide);
                        assert_eq!(d, decide(proposal(1_000 * round, 50, least), &mut || {}));
                    }
                });
            }
        });
    }

    #[test]
    fn poisoning_releases_waiters() {
        let barrier = WindowBarrier::new(2);
        std::thread::scope(|s| {
            let waiter = s.spawn(|| barrier.arrive(proposal(5, 5, 5), &mut || {}, decide));
            std::thread::sleep(std::time::Duration::from_millis(10));
            barrier.poison();
            assert_eq!(waiter.join().unwrap(), Decision::STOP);
        });
    }
}
