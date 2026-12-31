//! Computing many actors **together**, in equal steps of time, instead of one actor and one event at a time (see
//! [`crate::Runtime::run_in_steps`]).
//!
//! A processor does the same thing to many numbers next to each other much faster than one thing after another to
//! numbers that lie far apart. So where many actors of one type do the same, a [`Stepper`] can take over their states,
//! keep them in rows, and compute them all at each step of a time grid. That changes when things happen: an event
//! counts from the step it comes in.
//!
//! The rest of the runtime stays as it is. Actors keep their IDs, routes and observers, other actors have their
//! [turns](crate::turns) as before, and the calendar brings the steppers what comes for their actors. The actors
//! themselves are out of date as long as a stepper has their states. It gives them back at the end of a run, and before
//! a [control](crate::Control) command that changes an actor. It brings those up to date that one looks at. So nobody
//! else sees them out of date. (Other commands, such as sending something to an actor, don't disturb it.)
//!
//! Rounds are whole steps here, and as long as the shortest delay allows. So nothing that happens in a round reaches an
//! actor in the same round, just as when each has its turn.

use std::marker::PhantomData;
use std::ops::Range;

use tempo_core::{ActorId, BlockId, OrderKey, SimDuration, SimTime};

use crate::shard::{Arena, Core, KindStore, Routes, World};
use crate::turns::{Apart, Calendar, Home, Mail, Place, Round, SHORTEST_ROUND, Signal};
use crate::{Actor, Ctx, EdgeIdx};

/// Computes all actors of one type on a shard together, in equal steps of time. Step `k` is the time from `k` times the
/// step's length to the next one's beginning.
///
/// The actors are known by their numbers on the shard, from 0.
pub trait Stepper<M, E>: Send + 'static {
    /// The actors' type.
    type Actor: Actor<M, E>;

    /// Takes over the actors' states, to go on with step `next`.
    fn begin(&mut self, members: &mut Members<'_, Self::Actor, M, E>, next: u64);

    /// What the [signals](Self::signal) after this carry.
    fn send(&mut self, msg: &M);

    /// Actor `member` gets a signal along a route, by its edge with this index, in step `step` of the coming round
    /// (counted from the round's first). In no order.
    fn signal(&mut self, member: u32, edge: EdgeIdx, step: u32);

    /// Actor `member` gets any other message, in step `step` of the coming round. In no order.
    fn message(&mut self, member: u32, step: u32, msg: M);

    /// Computes a round.
    fn run(&mut self, steps: &mut Steps<'_, Self::Actor, M, E>);

    /// Brings actor `member` up to date, for a look at it. The stepper goes on with it. All that has come was for steps that
    /// are done.
    fn show(&mut self, member: u32, actor: &mut Self::Actor);

    /// Gives the states back. All that has come was for steps that are done.
    fn end(&mut self, members: &mut Members<'_, Self::Actor, M, E>);

    /// It has to begin afresh before this step, whatever happens (say because it counts steps in few bits).
    fn lasts_until(&self) -> u64 {
        u64::MAX
    }

    /// The memory it takes, in bytes.
    fn memory_bytes(&self) -> usize;
}

/// The actors of a [`Stepper`].
pub struct Members<'a, A, M, E> {
    stores: &'a mut [Box<dyn KindStore<M, E>>],
    blocks: &'a [BlockId],
    kind: PhantomData<fn() -> A>,
}

impl<A, M, E> std::fmt::Debug for Members<'_, A, M, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Members").finish_non_exhaustive()
    }
}

/// One of them.
#[derive(Debug)]
pub struct Member<'a, A> {
    /// Its ID.
    pub id: ActorId,
    /// The actor itself.
    pub actor: &'a mut A,
    /// Whether it is [observed](crate::Control::observe).
    pub observed: bool,
}

impl<A: Actor<M, E>, M: 'static, E: 'static> Members<'_, A, M, E> {
    /// Goes through the actors, in the order of their numbers.
    pub fn each(&mut self, mut f: impl FnMut(u32, Member<'_, A>)) {
        let mut number = 0;
        for (store, block) in self.stores.iter_mut().zip(self.blocks) {
            let Some(arena) = store.as_any_mut().downcast_mut::<Arena<A>>() else {
                continue;
            };
            for ((index, actor), meta) in (0..).zip(&mut arena.actors).zip(&arena.meta) {
                let member = Member {
                    id: ActorId::from_parts(*block, index),
                    actor,
                    observed: meta.observed,
                };
                f(number, member);
                number += 1;
            }
        }
    }
}

/// A round of whole steps, and a way for its [`Stepper`] to act as its actors.
pub struct Steps<'a, A, M, E> {
    core: &'a mut Core<M, E>,
    routes: &'a Routes,
    world: &'a World,
    stores: &'a mut [Box<dyn KindStore<M, E>>],
    firsts: &'a [u32],
    round: Range<u64>,
    kind: PhantomData<fn() -> A>,
}

impl<A, M, E> std::fmt::Debug for Steps<'_, A, M, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Steps")
            .field("round", &self.round)
            .finish_non_exhaustive()
    }
}

impl<A: Actor<M, E>, M: 'static, E: 'static> Steps<'_, A, M, E> {
    /// The steps to compute.
    pub fn round(&self) -> Range<u64> {
        self.round.clone()
    }

    /// Has actor `member` do something at time `at`, within the round: send messages, emit events and so on. Its own
    /// state is out of date.
    pub fn act<R>(&mut self, member: u32, at: SimTime, f: impl FnOnce(&mut A, &mut Ctx<'_, M, E>) -> R) -> R {
        // (Stores that aren't theirs have no number: `NOT_THEIRS` is above all.)
        let before = self.firsts.iter().enumerate().filter(|(_, first)| **first <= member);
        let (store, first) = before.max_by_key(|own| own.1).expect("the actor is on this shard");
        let index = member - first;
        let me = self.core.actor_at(Place::new(store as u32, index));
        let arena = self.stores[store].as_any_mut().downcast_mut::<Arena<A>>();
        let arena = arena.expect("the actor is of this type");
        let mut ctx = Ctx {
            now: at,
            me,
            meta: &mut arena.meta[index as usize],
            core: self.core,
            routes: self.routes,
            world: self.world,
        };
        f(&mut arena.actors[index as usize], &mut ctx)
    }
}

/// In place of the number of a store's first actor, if its actors aren't the stepper's.
const NOT_THEIRS: u32 = u32::MAX;

/// A shard's stepper, whatever its type.
trait AnyStepper<M, E>: Send {
    /// How many actors of its type are in this store: `None` if they are of another.
    fn count(&self, store: &dyn KindStore<M, E>) -> Option<u32>;
    fn begin(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], blocks: &[BlockId], next: u64);
    /// Brings the actor with this number, which is in `store` at `index`, up to date.
    fn show(&mut self, member: u32, store: &mut dyn KindStore<M, E>, index: u32);
    fn end(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], blocks: &[BlockId]);
    fn gather(&mut self, round: &mut Round<M>, from: &mut Gathering<'_, M>);
    #[allow(clippy::too_many_arguments)]
    fn run(
        &mut self,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        stores: &mut [Box<dyn KindStore<M, E>>],
        firsts: &[u32],
        round: Range<u64>,
    );
    fn lasts_until(&self) -> u64;
    fn memory_bytes(&self) -> usize;
}

/// What a shard's events of a round are gathered from.
struct Gathering<'a, M> {
    calendar: &'a mut Calendar<M>,
    from: SimTime,
    limit: OrderKey,
    homes: &'a [Home],
    actors: u32,
    firsts: &'a [u32],
    /// How many events there were for each store.
    counts: &'a mut [u64],
    clock: StepClock,
}

impl<M: Clone + 'static, E: 'static, S: Stepper<M, E>> AnyStepper<M, E> for S {
    fn count(&self, store: &dyn KindStore<M, E>) -> Option<u32> {
        let arena = store.as_any().downcast_ref::<Arena<S::Actor>>()?;
        Some(arena.actors.len() as u32)
    }

    fn begin(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], blocks: &[BlockId], next: u64) {
        let kind = PhantomData;
        Stepper::begin(self, &mut Members { stores, blocks, kind }, next);
    }

    fn show(&mut self, member: u32, store: &mut dyn KindStore<M, E>, index: u32) {
        let arena = store.as_any_mut().downcast_mut::<Arena<S::Actor>>();
        if let Some(actor) = arena.and_then(|a| a.actors.get_mut(index as usize)) {
            Stepper::show(self, member, actor);
        }
    }

    fn end(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], blocks: &[BlockId]) {
        let kind = PhantomData;
        Stepper::end(self, &mut Members { stores, blocks, kind });
    }

    fn gather(&mut self, round: &mut Round<M>, from: &mut Gathering<'_, M>) {
        let day = from.calendar.day_start(from.from);
        let mut theirs = Theirs {
            stepper: self,
            firsts: from.firsts,
            counts: from.counts,
            clock: from.clock,
            day,
            skipped: (from.clock.of(from.from) - from.clock.of(day)) as u32,
            kind: PhantomData,
        };
        round.gather(
            from.calendar,
            from.from,
            from.limit,
            from.homes,
            from.actors,
            &mut theirs,
        );
    }

    fn run(
        &mut self,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        stores: &mut [Box<dyn KindStore<M, E>>],
        firsts: &[u32],
        round: Range<u64>,
    ) {
        Stepper::run(
            self,
            &mut Steps {
                core,
                routes,
                world,
                stores,
                firsts,
                round,
                kind: PhantomData,
            },
        );
    }

    fn lasts_until(&self) -> u64 {
        Stepper::lasts_until(self)
    }

    fn memory_bytes(&self) -> usize {
        Stepper::memory_bytes(self)
    }
}

/// Takes the events of a stepper's actors out of a round, and hands them to it.
struct Theirs<'a, S, E> {
    stepper: &'a mut S,
    firsts: &'a [u32],
    counts: &'a mut [u64],
    clock: StepClock,
    /// When the round's day began.
    day: SimTime,
    /// So many steps of the day are before the round.
    skipped: u32,
    kind: PhantomData<fn() -> E>,
}

impl<M, E, S: Stepper<M, E>> Apart<M> for Theirs<'_, S, E> {
    const ANY: bool = true;

    #[inline(always)]
    fn send(&mut self, msg: &M) {
        self.stepper.send(msg);
    }

    #[inline(always)]
    fn signal(&mut self, to: Place, signal: &Signal) -> bool {
        let store = to.store();
        let first = self.firsts[store];
        if first == NOT_THEIRS {
            return false;
        }
        self.counts[store] += 1;
        let step = self.clock.since_day(signal.at) - self.skipped;
        self.stepper.signal(first + to.index(), EdgeIdx(signal.edge), step);
        true
    }

    fn mail(&mut self, mail: Mail<M>) -> Option<Mail<M>> {
        let store = mail.to.store();
        let first = self.firsts[store];
        if first == NOT_THEIRS {
            return Some(mail);
        }
        self.counts[store] += 1;
        let step = self.clock.since_day((mail.key.at - self.day).as_nanos() as u32) - self.skipped;
        let member = first + mail.to.index();
        match mail.edge {
            Some(edge) => {
                self.stepper.send(&mail.msg);
                self.stepper.signal(member, edge, step);
            }
            None => self.stepper.message(member, step, mail.msg),
        }
        None
    }
}

/// Which step a time is in.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct StepClock {
    step_ns: u64,
    /// 2^48 / `step_ns`, rounded up.
    inverse: u64,
}

impl StepClock {
    /// Times since a day began are at most this long (in ns), so that [`Self::since_day`] is exact and fits.
    const LONGEST_DAY: u64 = 1 << 26;

    /// # Panics
    /// If the step isn't at least 20 µs and at most 1 ms long.
    pub(crate) fn new(step: SimDuration) -> Self {
        assert!(
            (SHORTEST_ROUND..=SimDuration::from_millis(1)).contains(&step),
            "steps can't be {step} long"
        );
        let step_ns = step.as_nanos();
        Self {
            step_ns,
            inverse: (1u64 << 48).div_ceil(step_ns),
        }
    }

    pub(crate) fn step(self) -> SimDuration {
        SimDuration::from_nanos(self.step_ns)
    }

    /// The step `at` is in.
    pub(crate) fn of(self, at: SimTime) -> u64 {
        at.as_nanos() / self.step_ns
    }

    /// The beginning of that step.
    pub(crate) fn floor(self, at: SimTime) -> SimTime {
        SimTime::from_nanos(self.of(at) * self.step_ns)
    }

    /// The first beginning of a step that isn't before `at`.
    pub(crate) fn ceil(self, at: SimTime) -> SimTime {
        SimTime::from_nanos(at.as_nanos().div_ceil(self.step_ns).saturating_mul(self.step_ns))
    }

    /// The longest whole number of steps that `span` has room for, and at least one.
    pub(crate) fn whole(self, span: SimDuration) -> SimDuration {
        let steps = (span.as_nanos().min(Self::LONGEST_DAY) / self.step_ns).max(1);
        SimDuration::from_nanos(steps * self.step_ns)
    }

    /// The step of its day that a time is in, `ns` after the day's beginning. (Without a division: it is asked for every
    /// signal.)
    #[inline(always)]
    fn since_day(self, ns: u32) -> u32 {
        debug_assert!(u64::from(ns) < Self::LONGEST_DAY);
        ((u64::from(ns) * self.inverse) >> 48) as u32
    }
}

/// A shard's [`Stepper`], and what the shard needs to know of it.
pub(crate) struct Stepping<M, E> {
    pub(crate) clock: StepClock,
    /// The number of the first actor in each store, or [`NOT_THEIRS`].
    firsts: Vec<u32>,
    /// How many events came for each store in this round.
    counts: Vec<u64>,
    /// Whether the stepper has the actors' states now.
    holds: bool,
    stepper: Box<dyn AnyStepper<M, E>>,
}

impl<M: Clone + 'static, E: 'static> Stepping<M, E> {
    pub(crate) fn new(clock: StepClock, stepper: impl Stepper<M, E>) -> Self {
        Self {
            clock,
            firsts: Vec::new(),
            counts: Vec::new(),
            holds: false,
            stepper: Box::new(stepper),
        }
    }

    /// Notes which of the shard's actors are the stepper's.
    pub(crate) fn look(&mut self, stores: &[Box<dyn KindStore<M, E>>]) {
        let mut next = 0;
        self.firsts.clear();
        for store in stores {
            let count = self.stepper.count(&**store);
            self.firsts.push(count.map_or(NOT_THEIRS, |_| next));
            next += count.unwrap_or(0);
        }
        self.counts = vec![0; stores.len()];
    }

    pub(crate) fn is_theirs(&self, store: usize) -> bool {
        self.firsts.get(store).is_some_and(|&first| first != NOT_THEIRS)
    }

    /// Has the stepper take over the actors' states, if it hasn't: everything before `now` is done.
    pub(crate) fn hold(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], blocks: &[BlockId], now: SimTime) {
        let next = self.clock.of(now);
        // (No window is nearly as long as a second.)
        let soon = next.saturating_add(1_000_000);
        if self.holds && self.stepper.lasts_until() <= soon {
            self.release(stores, blocks);
        }
        if !self.holds {
            self.stepper.begin(stores, blocks, next);
            self.holds = true;
        }
    }

    /// Has an actor, which is in this store at `index`, brought up to date if the stepper has its state.
    pub(crate) fn show(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], store: usize, index: u32) {
        if self.holds && self.is_theirs(store) {
            self.stepper
                .show(self.firsts[store] + index, &mut *stores[store], index);
        }
    }

    /// Has the actors' states given back to them.
    pub(crate) fn release(&mut self, stores: &mut [Box<dyn KindStore<M, E>>], blocks: &[BlockId]) {
        if std::mem::take(&mut self.holds) {
            self.stepper.end(stores, blocks);
        }
    }

    /// As [`Round::gather`], but what is for the stepper's actors goes to it.
    pub(crate) fn gather(
        &mut self,
        round: &mut Round<M>,
        calendar: &mut Calendar<M>,
        from: SimTime,
        limit: OrderKey,
        homes: &[Home],
        actors: u32,
    ) {
        let mut gathering = Gathering {
            calendar,
            from,
            limit,
            homes,
            actors,
            firsts: &self.firsts,
            counts: &mut self.counts,
            clock: self.clock,
        };
        self.stepper.gather(round, &mut gathering);
    }

    /// Has the stepper compute the round from `from` to `to`.
    pub(crate) fn run(
        &mut self,
        core: &mut Core<M, E>,
        routes: &Routes,
        world: &World,
        stores: &mut [Box<dyn KindStore<M, E>>],
        times: Range<SimTime>,
    ) {
        let round = self.clock.of(times.start)..self.clock.of(times.end);
        self.stepper.run(core, routes, world, stores, &self.firsts, round);
    }

    /// How many events came for each store since the last time.
    pub(crate) fn take_counts(&mut self) -> impl Iterator<Item = (usize, u64)> + '_ {
        let counts = self.counts.iter_mut().enumerate();
        counts
            .map(|(store, n)| (store, std::mem::take(n)))
            .filter(|(_, n)| *n > 0)
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        self.stepper.memory_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_found_without_dividing() {
        for step in [20_000, 33_333, 100_000, 125_000, 999_999, 1_000_000] {
            let clock = StepClock::new(SimDuration::from_nanos(step));
            let last = StepClock::LONGEST_DAY - 1;
            for k in 0..last / step {
                for ns in [k * step, k * step + 1, (k + 1) * step - 1] {
                    assert_eq!(u64::from(clock.since_day(ns as u32)), k, "{ns} ns, steps of {step} ns");
                }
            }
            assert_eq!(u64::from(clock.since_day(last as u32)), last / step);
        }
    }
}
