//! Running **by actor**: each actor handles all its events of a short stretch of time at once, a *turn*, instead of
//! one event at a time in the order of the whole shard (see [`crate::RuntimeConfig::by_actor`]).
//!
//! No message reaches another actor sooner than the shortest delay. So time is cut into **rounds** no longer than that:
//! at a round's start, everything that arrives in it is known, and what one actor does in it can't reach another before
//! the next. Each actor then goes through its events in the usual `(time, sender, sequence, sub)` order, so the results
//! are the same. But its memory is fetched once per round rather than once per event, and what the next actors need is
//! fetched ahead of time.
//!
//! Events wait in a [`Calendar`]: lists by the *day* (a fixed stretch of time) they arrive in, sorted by actor only
//! when their day comes. What went out along a route waits there as one entry, however many receivers it has: it goes
//! along the route day by day. What belongs to no single actor, or lies far ahead, waits in the shard's queue. A
//! change to what actors share (a field, a route) cuts a round in two: everything before it in the order of events,
//! then the change, then the rest.
//!
//! A [`Round`] sorts its signals (events that came along routes) a group of actors at a time, just before their turns,
//! so that they are still in the processor's nearest memory then.

use std::collections::VecDeque;
use std::ops::Range;

use tempo_core::{ActorId, OrderKey, SimDuration, SimTime};
use tempo_queue::{Room, trim};

use crate::route::{Edges, ToPass};
use crate::shard::DeliveryKind;
use crate::{Actor, Ctx, EdgeIdx, Reserved, TraceEntry};

/// A shorter shortest delay than this isn't worth it: rounds would be so short that each actor has one event at most.
pub(crate) const SHORTEST_ROUND: SimDuration = SimDuration::from_micros(20);

/// The calendar reaches at most this many days ahead.
const MOST_DAYS: u64 = 1 << 14;

/// So many events ahead, what they need is fetched from memory.
const AHEAD: usize = 24;

/// Where an actor is on its shard: which store, and its index there. Actors are in memory in this order.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place(u32);

impl Place {
    /// After all others: no actor is there.
    pub(crate) const END: Self = Self(u32::MAX);

    /// # Panics
    /// If the shard has 2¹⁶ stores or more (of up to 2¹⁶ actors each).
    pub(crate) fn new(store: u32, index: u32) -> Self {
        debug_assert!(index < 1 << 16);
        assert!(store < (1 << 16) - 1, "too many blocks of actors on one shard");
        Self(store << 16 | index)
    }

    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    pub(crate) const fn raw(self) -> u32 {
        self.0
    }

    pub(crate) fn store(self) -> usize {
        (self.0 >> 16) as usize
    }

    pub(crate) fn index(self) -> u32 {
        self.0 & 0xffff
    }
}

/// An event that came along a route.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Signal {
    /// When it arrives, in ns since its day began.
    pub(crate) at: u32,
    pub(crate) edge: u32,
    /// Which send it is part of (see [`Calendar::sent`]).
    send: u32,
}

/// One send along a route, as long as signals of it are on their way.
#[derive(Clone, Debug)]
struct Sent<M> {
    src: ActorId,
    seq: u64,
    /// When the last of its signals arrives.
    until: SimTime,
    msg: M,
}

/// Where a send has got to on its way along a route. It waits in the day it reaches the next receiver.
#[derive(Clone, Debug)]
struct Going {
    send: u32,
    /// The time the edges' delays count from.
    base: SimTime,
    edges: ToPass,
}

/// Any other event for one actor.
#[derive(Clone, Debug)]
pub(crate) struct Mail<M> {
    pub(crate) key: OrderKey,
    pub(crate) to: Place,
    pub(crate) edge: Option<EdgeIdx>,
    pub(crate) msg: M,
}

/// Takes some of a shard's events before they are sorted for its actors' turns (see [`crate::steps`]).
pub(crate) trait Apart<M> {
    /// Whether it ever does.
    const ANY: bool;
    /// The signals after this are of a send of `msg`.
    fn send(&mut self, msg: &M);
    /// Whether it takes this one.
    fn signal(&mut self, to: Place, signal: &Signal) -> bool;
    /// Any other event: gives it back if it doesn't take it.
    fn mail(&mut self, mail: Mail<M>) -> Option<Mail<M>>;
}

/// Takes none.
impl<M> Apart<M> for () {
    const ANY: bool = false;

    fn send(&mut self, _: &M) {}

    #[inline(always)]
    fn signal(&mut self, _: Place, _: &Signal) -> bool {
        false
    }

    fn mail(&mut self, mail: Mail<M>) -> Option<Mail<M>> {
        Some(mail)
    }
}

#[derive(Debug)]
struct Day<M> {
    going: Vec<Going>,
    mail: Vec<Mail<M>>,
    /// Signals that were taken out too soon (see [`Round::unsplit`]).
    signals: Vec<(Place, Signal)>,
    /// The earliest of them all.
    first: SimTime,
}

/// The events on their way to a shard's actors, by the day they arrive in.
#[derive(Debug)]
pub(crate) struct Calendar<M> {
    /// The length of a day in ns.
    day_ns: u64,
    /// The days from `today` on, each at its number modulo the length.
    days: Vec<Day<M>>,
    /// No event is before this day.
    today: u64,
    sent: VecDeque<Sent<M>>,
    /// The number of the first of them.
    first_sent: u32,
    len: usize,
    /// An empty list, kept for its space.
    spare: Vec<Going>,
    /// How much space a day's lists need.
    going_room: Room,
    mail_room: Room,
}

impl<M> Calendar<M> {
    /// An empty calendar with days of this length, that reaches at least `ahead`.
    pub(crate) fn new(day: SimDuration, ahead: SimDuration) -> Self {
        let day_ns = day.as_nanos().clamp(1, u64::from(u32::MAX));
        let days = (ahead.as_nanos() / day_ns + 3).next_power_of_two().clamp(8, MOST_DAYS);
        Self {
            day_ns,
            days: (0..days)
                .map(|_| Day {
                    going: Vec::new(),
                    mail: Vec::new(),
                    signals: Vec::new(),
                    first: SimTime::MAX,
                })
                .collect(),
            today: 0,
            sent: VecDeque::new(),
            first_sent: 0,
            len: 0,
            spare: Vec::new(),
            going_room: Room::default(),
            mail_room: Room::default(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Whether it has days of this length and reaches this far.
    pub(crate) fn fits(&self, day: SimDuration, ahead: SimDuration) -> bool {
        self.day_ns == day.as_nanos()
            && (self.days.len() as u64 == MOST_DAYS || ahead.as_nanos() / self.day_ns + 3 <= self.days.len() as u64)
    }

    /// The beginning of the day that `t` is in.
    pub(crate) fn day_start(&self, t: SimTime) -> SimTime {
        SimTime::from_nanos(t.as_nanos() / self.day_ns * self.day_ns)
    }

    /// The end of the day that `t` is in.
    pub(crate) fn day_end(&self, t: SimTime) -> SimTime {
        SimTime::from_nanos((t.as_nanos() / self.day_ns + 1).saturating_mul(self.day_ns))
    }

    #[inline(always)]
    fn day(&mut self, number: u64) -> &mut Day<M> {
        let i = number as usize & (self.days.len() - 1);
        &mut self.days[i]
    }

    /// Whether the day with this number is in the calendar now.
    #[inline(always)]
    fn holds(&self, number: u64) -> bool {
        number.wrapping_sub(self.today) < self.days.len() as u64
    }

    /// The times in it now.
    #[inline]
    pub(crate) fn reach(&self) -> Range<SimTime> {
        let start = |day: u64| SimTime::from_nanos(day.saturating_mul(self.day_ns));
        start(self.today)..start(self.today + self.days.len() as u64)
    }

    /// Adds a send along `edges`: each receiver gets it at `base` plus the edge's delay, which has to be within
    /// [`Self::reach`].
    pub(crate) fn add_send(&mut self, (src, seq): (ActorId, u64), base: SimTime, edges: Edges, msg: M) {
        let Some((shortest, longest)) = edges.delays() else {
            return;
        };
        self.len += edges.len();
        self.sent.push_back(Sent {
            src,
            seq,
            until: base + longest,
            msg,
        });
        let going = Going {
            send: self.first_sent.wrapping_add(self.sent.len() as u32 - 1),
            base,
            edges: edges.begin(),
        };
        self.wait(going, base + shortest);
    }

    /// Has a send wait for the day it reaches its next receiver, `at` this time.
    fn wait(&mut self, going: Going, at: SimTime) {
        let number = at.as_nanos() / self.day_ns;
        debug_assert!(self.holds(number), "{at} is not in the calendar");
        let day = self.day(number);
        day.first = day.first.min(at);
        day.going.push(going);
    }

    /// Adds any other event. Gives it back if its day isn't in the calendar.
    #[inline]
    pub(crate) fn add_mail(&mut self, mail: Mail<M>) -> Result<(), Mail<M>> {
        let number = mail.key.at.as_nanos() / self.day_ns;
        if !self.holds(number) {
            return Err(mail);
        }
        let day = self.day(number);
        day.first = day.first.min(mail.key.at);
        day.mail.push(mail);
        self.len += 1;
        Ok(())
    }

    /// When the next event arrives.
    pub(crate) fn next_at(&self) -> SimTime {
        if self.len == 0 {
            return SimTime::MAX;
        }
        let mask = self.days.len() - 1;
        (0..self.days.len())
            .map(|k| self.days[(self.today as usize + k) & mask].first)
            .find(|&t| t < SimTime::MAX)
            .unwrap_or(SimTime::MAX)
    }

    /// Everything before `t` is done.
    pub(crate) fn go_to(&mut self, t: SimTime) {
        let today = t.as_nanos() / self.day_ns;
        debug_assert!(
            self.next_at() >= t,
            "an event at {} is left behind at {t}",
            self.next_at()
        );
        self.today = self.today.max(today);
        while self.sent.front().is_some_and(|s| s.until < t) {
            self.sent.pop_front();
            self.first_sent = self.first_sent.wrapping_add(1);
        }
        trim(&mut self.sent);
    }

    fn sent(&self, number: u32) -> &Sent<M> {
        &self.sent[number.wrapping_sub(self.first_sent) as usize]
    }

    /// Where a signal of the day beginning at `day` comes in the order of events.
    #[inline(always)]
    fn key(&self, day: SimTime, s: &Signal) -> OrderKey {
        let sent = self.sent(s.send);
        OrderKey {
            at: day + SimDuration::from_nanos(u64::from(s.at)),
            src: sent.src,
            seq: sent.seq,
            sub: s.edge,
        }
    }

    /// Takes the events before `limit` out of the day `from` is in, in no order: passes the signals to `put`, and adds
    /// the others to `mail`, except for those that `apart` takes. Returns when that day began.
    #[inline(never)] // (The loop over the edges needs the registers.)
    fn take<A: Apart<M>>(
        &mut self,
        from: SimTime,
        limit: OrderKey,
        mut put: impl FnMut(Place, Signal),
        mail: &mut Vec<Mail<M>>,
        apart: &mut A,
    ) -> SimTime {
        let number = from.as_nanos() / self.day_ns;
        let start = SimTime::from_nanos(number * self.day_ns);
        if !self.holds(number) {
            return start;
        }
        let i = number as usize & (self.days.len() - 1);
        let day = &mut self.days[i];
        day.first = SimTime::MAX;
        let mut going = std::mem::replace(&mut day.going, std::mem::take(&mut self.spare));
        let mut taken = 0;
        if !day.mail.is_empty() {
            let mut first = SimTime::MAX;
            let now = day.mail.extract_if(.., |m| {
                let now = m.key < limit;
                if !now {
                    first = first.min(m.key.at);
                }
                now
            });
            mail.extend(now.inspect(|_| taken += 1).filter_map(|m| apart.mail(m)));
            day.first = first;
            if day.mail.is_empty() {
                self.mail_room.emptied(&mut day.mail, taken);
            }
        }
        if !day.signals.is_empty() {
            let mut signals = std::mem::take(&mut day.signals);
            let mut first = SimTime::MAX;
            signals.retain(|&(to, s)| {
                let key = self.key(start, &s);
                if key < limit {
                    if A::ANY {
                        apart.send(&self.sent(s.send).msg);
                    }
                    if !apart.signal(to, &s) {
                        put(to, s);
                    }
                    taken += 1;
                } else {
                    first = first.min(key.at);
                }
                key >= limit
            });
            let day = &mut self.days[i];
            day.first = day.first.min(first);
            day.signals = signals;
        }
        let day_end = self.day_end(from);
        let held = going.len();
        let mut all = going.drain(..);
        while let Some(mut g) = all.next() {
            if let Some(later) = all.as_slice().get(2) {
                later.edges.fetch();
            }
            let sent = self.sent(g.send);
            // (No signal has the limit's own number.)
            let end = if (sent.src, sent.seq) < (limit.src, limit.seq) {
                limit.at.saturating_add(SimDuration::NANOSECOND)
            } else {
                limit.at
            };
            let before = end.min(day_end).as_nanos().saturating_sub(g.base.as_nanos());
            // (May be less than 0, but not with the delay added.)
            let since = g.base.as_nanos().wrapping_sub(start.as_nanos()) as u32;
            let send = g.send;
            if A::ANY {
                apart.send(&sent.msg);
            }
            let (number, next) = g.edges.pass(before, |e| {
                let at = since.wrapping_add(e.delay().as_nanos() as u32);
                let edge = e.edge.0;
                let signal = Signal { at, edge, send };
                if !apart.signal(e.to, &signal) {
                    put(e.to, signal);
                }
            });
            taken += number;
            if let Some(delay) = next {
                let at = g.base + delay;
                self.wait(g, at);
            }
        }
        drop(all);
        self.going_room.emptied(&mut going, held);
        self.spare = going;
        self.len -= taken;
        start
    }

    /// Puts back events [taken](Self::take) out of the day that began at `start`.
    fn put_back(&mut self, start: SimTime, mut signals: Vec<(Place, Signal)>, mut mail: Vec<Mail<M>>) {
        self.len += signals.len() + mail.len();
        let first = signals
            .iter()
            .map(|(_, s)| start + SimDuration::from_nanos(u64::from(s.at)))
            .chain(mail.iter().map(|m| m.key.at))
            .min();
        let day = self.day(start.as_nanos() / self.day_ns);
        day.first = first.map_or(day.first, |t| day.first.min(t));
        day.signals.append(&mut signals);
        day.mail.append(&mut mail);
    }

    /// Shows `see` every event in it, in no particular order: its key, whom it is for, the edge it came along, if any, and
    /// what it says.
    pub(crate) fn each(&self, mut see: impl FnMut(OrderKey, Place, Option<EdgeIdx>, &M)) {
        for number in self.today..self.today + self.days.len() as u64 {
            let start = SimTime::from_nanos(number.saturating_mul(self.day_ns));
            let day = &self.days[number as usize & (self.days.len() - 1)];
            for g in &day.going {
                let sent = self.sent(g.send);
                for e in g.edges.iter() {
                    let key = OrderKey {
                        at: g.base + e.delay(),
                        src: sent.src,
                        seq: sent.seq,
                        sub: e.edge.0,
                    };
                    see(key, e.to, Some(e.edge), &sent.msg);
                }
            }
            for (to, s) in &day.signals {
                see(self.key(start, s), *to, Some(EdgeIdx(s.edge)), &self.sent(s.send).msg);
            }
            for m in &day.mail {
                see(m.key, m.to, m.edge, &m.msg);
            }
        }
    }

    /// Takes everything out: each event with its key, and where it goes.
    pub(crate) fn drain(&mut self) -> Vec<Mail<M>>
    where
        M: Clone,
    {
        let mut out = Vec::with_capacity(self.len);
        self.each(|key, to, edge, msg| {
            let msg = msg.clone();
            out.push(Mail { key, to, edge, msg });
        });
        for day in &mut self.days {
            (day.going, day.signals, day.mail) = Default::default();
            day.first = SimTime::MAX;
        }
        self.sent.clear();
        self.len = 0;
        self.today = 0;
        out
    }
}

/// A store of actors on this shard: where its events are counted.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Home {
    pub(crate) counted: u32,
    /// How many actors the shard has in the stores before it.
    pub(crate) before: u32,
}

/// The signals for one actor in a [`Round`].
#[derive(Copy, Clone, Debug)]
struct Run {
    to: Place,
    /// The number of the first of them.
    first: u32,
}

/// The signals of a round are first put in groups by actor, about so many, each for so many actors or more: few enough
/// to be filled side by side, and small enough for the processor's nearest memory while they are sorted.
const GROUPS: u32 = 256;
const GROUP: u32 = 64;

/// How many bits an actor's number in its group takes, with so many actors.
fn group_bits(actors: u32) -> u32 {
    actors.div_ceil(GROUPS).max(GROUP).next_power_of_two().ilog2()
}

/// The events between two changes to what the actors share: signals, with whom they are for, and mail.
type Piece<M> = (Vec<(Place, Signal)>, Vec<Mail<M>>);

/// A round's events, sorted by actor, and room for sorting them that is kept for the next round.
#[derive(Debug)]
pub(crate) struct Round<M> {
    /// When its day began.
    day: SimTime,
    /// The next signals, as far as they are sorted, and whom they are for.
    signals: Vec<Signal>,
    runs: Vec<Run>,
    mail: Vec<Mail<M>>,
    /// The mail's numbers, sorted by actor.
    order: Vec<u32>,
    /// The signals of the actors in each group, with their numbers.
    groups: Vec<Vec<(u32, Signal)>>,
    /// So many groups are sorted.
    sorted: usize,
    /// The store that the last actor of those is in.
    store: usize,
    counts: Vec<u32>,
    keys: Vec<u64>,
    /// See [`Self::split`].
    pieces: VecDeque<Piece<M>>,
    /// How much space the lists of signals, mail and a group need.
    signals_room: Room,
    mail_room: Room,
    group_room: Room,
}

impl<M> Default for Round<M> {
    fn default() -> Self {
        Self {
            day: SimTime::ZERO,
            signals: Vec::new(),
            runs: Vec::new(),
            mail: Vec::new(),
            order: Vec::new(),
            groups: Vec::new(),
            sorted: 0,
            store: 0,
            counts: Vec::new(),
            keys: Vec::new(),
            pieces: VecDeque::new(),
            signals_room: Room::default(),
            mail_room: Room::default(),
            group_room: Room::default(),
        }
    }
}

/// Counts how many of `places` each actor has, and turns that into where each actor's begin.
fn begin_counts(counts: &mut Vec<u32>, homes: &[Home], actors: u32, places: impl Iterator<Item = Place>) {
    counts.clear();
    counts.resize(actors as usize + 1, 0);
    for place in places {
        counts[number(homes, place) + 1] += 1;
    }
    let mut sum = 0;
    for c in counts {
        sum += *c;
        *c = sum;
    }
}

/// Puts the signals in `group` with these at most `N` keys (see [`Round::sort_group`]) into `sorted`, in the order of
/// their times. Returns whether that is an order, with no two at the same time.
///
/// It counts for each how many come before it. That takes more comparisons than sorting them, but the processor makes
/// several at once and none sends it the wrong way, as half of them would do otherwise.
#[inline(always)]
fn put_in_order<const N: usize>(keys: &[u64], group: &[(u32, Signal)], sorted: &mut [Signal]) -> bool {
    let mut at = [0; N];
    for (at, key) in at.iter_mut().zip(keys) {
        *at = (key >> 32) as u32;
    }
    let mut before = [0u32; N];
    for &other in &at[..keys.len()] {
        for (n, &at) in before.iter_mut().zip(&at) {
            *n += u32::from(other < at);
        }
    }
    let mut sum = 0;
    for (&key, n) in keys.iter().zip(before) {
        sorted[n as usize] = group[key as u32 as usize].1;
        sum += n as usize;
    }
    sum == keys.len() * (keys.len() - 1) / 2
}

/// An actor's number among all of the shard's.
#[inline(always)]
fn number(homes: &[Home], place: Place) -> usize {
    (homes[place.store()].before + place.index()) as usize
}

impl<M: Clone> Round<M> {
    /// Adds an event that wasn't in the calendar.
    pub(crate) fn add(&mut self, mail: Mail<M>) {
        self.mail.push(mail);
    }

    /// Takes the calendar's events before `limit` from the day `from` is in, and sorts them by actor (there are
    /// `actors`): the signals only roughly, for [`Self::sort_more`]. Some go to `apart` instead.
    pub(crate) fn gather<A: Apart<M>>(
        &mut self,
        calendar: &mut Calendar<M>,
        from: SimTime,
        limit: OrderKey,
        homes: &[Home],
        actors: u32,
        apart: &mut A,
    ) {
        let bits = group_bits(actors);
        self.groups.resize_with((actors >> bits) as usize + 1, Vec::new);
        let groups = &mut self.groups[..];
        let mut mail = std::mem::take(&mut self.mail);
        if A::ANY {
            mail = mail.into_iter().filter_map(|m| apart.mail(m)).collect();
        }
        self.day = calendar.take(
            from,
            limit,
            move |to, s| {
                let number = number(homes, to);
                groups[number >> bits].push((number as u32, s));
            },
            &mut mail,
            apart,
        );
        self.mail = mail;
        if let Some((signals, mut mail)) = self.pieces.pop_front() {
            for (to, s) in signals {
                let number = number(homes, to);
                self.groups[number >> bits].push((number as u32, s));
            }
            self.mail.append(&mut mail);
        }
        self.empty_signals();
        (self.sorted, self.store) = (0, 0);
        self.sort_mail(homes, actors);
    }

    /// Sorts the next group of signals, if the others' receivers are all fetched. Returns whether it did. (So what is
    /// sorted is still in the processor's nearest memory when its turn comes.)
    #[inline]
    pub(crate) fn sort_more(
        &mut self,
        cursor: &mut Cursor,
        calendar: &Calendar<M>,
        homes: &[Home],
        actors: u32,
    ) -> bool {
        if cursor.beyond < self.runs.len() || self.sorted == self.groups.len() {
            return false;
        }
        self.sort_group(cursor, calendar, homes, 1 << group_bits(actors));
        true
    }

    /// Adds the signals of the next group, of `actors`, to those sorted: by actor, and each actor's in the order of
    /// events.
    #[inline(never)]
    fn sort_group(&mut self, cursor: &mut Cursor, calendar: &Calendar<M>, homes: &[Home], actors: usize) {
        let group = &mut self.groups[self.sorted];
        self.sorted += 1;
        if group.is_empty() {
            return;
        }
        // Those whose turns are over make room.
        let over = self
            .runs
            .get(cursor.run)
            .map_or(self.signals.len(), |r| r.first as usize);
        if 2 * over > self.signals.len() {
            self.signals.drain(..over);
            self.runs.drain(..cursor.run);
            self.runs.iter_mut().for_each(|r| r.first -= over as u32);
            cursor.fetched -= over;
            cursor.fetching -= cursor.run;
            cursor.beyond -= cursor.run;
            cursor.run = 0;
        }
        let first = self.signals.len();
        self.signals.resize(first + group.len(), Signal::default());
        let sorted = &mut self.signals[first..];
        let mut add_run = |number: u32, start: usize| {
            while homes.get(self.store + 1).is_some_and(|h| h.before <= number) {
                self.store += 1;
            }
            self.runs.push(Run {
                to: Place::new(self.store as u32, number - homes[self.store].before),
                first: (first + start) as u32,
            });
        };
        let place = |s: &Signal| {
            let sent = calendar.sent(s.send);
            (s.at, sent.src, sent.seq, s.edge)
        };
        // Counting takes a look at every actor; with few signals, comparing them is faster.
        let held = group.len();
        if held * 8 < actors {
            group.sort_unstable_by(|(a, s), (b, t)| a.cmp(b).then_with(|| place(s).cmp(&place(t))));
            let mut last = None;
            for (i, (actor, s)) in group.drain(..).enumerate() {
                if last != Some(actor) {
                    add_run(actor, i);
                    last = Some(actor);
                }
                sorted[i] = s;
            }
            self.group_room.emptied(group, held);
            return;
        }
        let mask = actors - 1;
        self.counts.clear();
        self.counts.resize(actors, 0);
        let counts = &mut self.counts[..=mask];
        for (actor, _) in group.iter() {
            counts[*actor as usize & mask] += 1;
        }
        let mut sum = 0;
        for c in counts.iter_mut() {
            sum += std::mem::replace(c, sum);
        }
        // Of each signal its time and its number in the group.
        self.keys.resize(group.len(), 0);
        let keys = &mut self.keys[..group.len()];
        for (i, (actor, s)) in group.iter().enumerate() {
            let next = &mut counts[*actor as usize & mask];
            keys[*next as usize] = u64::from(s.at) << 32 | i as u64;
            *next += 1;
        }
        let mut start = 0;
        for &mut end in counts {
            let range = start..end as usize;
            let own = &mut keys[range.clone()];
            let Some(&one) = own.first() else { continue };
            let one = group[one as u32 as usize];
            add_run(one.0, start);
            start = end as usize;
            let sorted = &mut sorted[range];
            let done = match own.len() {
                1 => {
                    sorted[0] = one.1;
                    true
                }
                2..=8 => put_in_order::<8>(own, group, sorted),
                9..=16 => put_in_order::<16>(own, group, sorted),
                17..=32 => put_in_order::<32>(own, group, sorted),
                _ => false,
            };
            if !done {
                own.sort_unstable();
                let signal = |key: u64| group[key as u32 as usize].1;
                if own.windows(2).any(|w| w[0] >> 32 == w[1] >> 32) {
                    own.sort_unstable_by_key(|&key| place(&signal(key)));
                }
                for (s, &key) in sorted.iter_mut().zip(&*own) {
                    *s = signal(key);
                }
            }
        }
        self.group_room.empty(group);
    }

    fn sort_mail(&mut self, homes: &[Home], actors: u32) {
        let mail = &self.mail;
        self.order.clear();
        if mail.len() * 8 < actors as usize {
            self.order.extend(0..mail.len() as u32);
            self.order.sort_unstable_by_key(|&i| {
                let m = &mail[i as usize];
                (m.to, m.key)
            });
        } else {
            begin_counts(&mut self.counts, homes, actors, mail.iter().map(|m| m.to));
            self.order.resize(mail.len(), 0);
            for (i, m) in mail.iter().enumerate() {
                let next = &mut self.counts[number(homes, m.to)];
                self.order[*next as usize] = i as u32;
                *next += 1;
            }
            for own in self
                .order
                .chunk_by_mut(|&a, &b| mail[a as usize].to == mail[b as usize].to)
            {
                if own.len() > 1 {
                    own.sort_unstable_by_key(|&i| mail[i as usize].key);
                }
            }
        }
    }

    /// For a round from `from` on, before `to`, with `changes` to what the actors share: takes its events out of the
    /// calendar now, sorted by the changes they lie between, for [`Self::gather`]. (Which would else look at all of them
    /// for each change.)
    pub(crate) fn split(&mut self, calendar: &mut Calendar<M>, from: SimTime, to: SimTime, changes: &[OrderKey]) {
        if changes.len() < 2 {
            return;
        }
        let (mut signals, mut mail) = (Vec::new(), Vec::new());
        let put = |to, s| signals.push((to, s));
        let day = calendar.take(from, Limit::Time(to).key(), put, &mut mail, &mut ());
        self.pieces
            .extend((0..=changes.len()).map(|_| (Vec::new(), Vec::new())));
        for (to, s) in signals {
            let at = day + SimDuration::from_nanos(u64::from(s.at));
            let mut piece = changes.partition_point(|c| c.at < at);
            while changes
                .get(piece)
                .is_some_and(|c| c.at == at && *c <= calendar.key(day, &s))
            {
                piece += 1;
            }
            self.pieces[piece].0.push((to, s));
        }
        for m in mail {
            self.pieces[changes.partition_point(|c| *c <= m.key)].1.push(m);
        }
    }

    /// Puts what is left of them back.
    pub(crate) fn unsplit(&mut self, calendar: &mut Calendar<M>) {
        for (signals, mail) in self.pieces.drain(..) {
            calendar.put_back(self.day, signals, mail);
        }
    }

    /// Its events are done.
    pub(crate) fn clear(&mut self) {
        self.empty_signals();
        if let Some(enough) = self.mail_room.after(self.mail.len(), self.mail.capacity()) {
            (self.mail, self.order) = (Vec::with_capacity(enough), Vec::with_capacity(enough));
        }
        self.mail.clear();
    }

    fn empty_signals(&mut self) {
        if let Some(enough) = self.signals_room.after(self.signals.len(), self.signals.capacity()) {
            (self.signals, self.runs) = (Vec::with_capacity(enough), Vec::with_capacity(enough));
        }
        self.signals.clear();
        self.runs.clear();
    }

    /// The first actor from `cursor` on that has an event. (Call [`Self::sort_more`] first, until it has nothing to do.)
    #[inline]
    pub(crate) fn next_place(&self, cursor: &Cursor) -> Option<Place> {
        let signal = self.runs.get(cursor.run).map(|r| r.to);
        let letter = self.order.get(cursor.letter).map(|&i| self.mail[i as usize].to);
        match (signal, letter) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The events for the actor at `place`, if the cursor is there.
    #[inline]
    pub(crate) fn part(&self, cursor: &mut Cursor, place: Place) -> Part<'_, M> {
        let first = self.first(cursor.run);
        if self.runs.get(cursor.run).is_some_and(|r| r.to == place) {
            cursor.run += 1;
        }
        let first_letter = cursor.letter;
        while self
            .order
            .get(cursor.letter)
            .is_some_and(|&i| self.mail[i as usize].to == place)
        {
            cursor.letter += 1;
        }
        Part {
            day: self.day,
            signals: &self.signals[first..self.first(cursor.run)],
            mail: &self.mail,
            order: &self.order[first_letter..cursor.letter],
        }
    }

    /// The number of a run's first signal; after the last run, that of all signals.
    #[inline(always)]
    fn first(&self, run: usize) -> usize {
        self.runs.get(run).map_or(self.signals.len(), |r| r.first as usize)
    }

    /// The next signals to fetch from memory what they need: those of one actor, if they are near enough by now.
    #[inline]
    pub(crate) fn ahead(&self, cursor: &mut Cursor) -> Option<(Place, &[Signal])> {
        let next = self.first(cursor.run);
        let from = cursor.fetched;
        // (All of the next turn's, however many.)
        if from >= (next + AHEAD).max(self.first(cursor.run + 1)) {
            return None;
        }
        let to = self.runs.get(cursor.fetching)?.to;
        let end = self.first(cursor.fetching + 1);
        cursor.fetched = end.min(from + AHEAD);
        cursor.fetching += usize::from(cursor.fetched == end);
        Some((to, &self.signals[from..cursor.fetched]))
    }

    /// The next actor whose signals are to be fetched soon, to be fetched itself.
    #[inline]
    pub(crate) fn beyond(&self, cursor: &mut Cursor) -> Option<Place> {
        let run = self.runs.get(cursor.beyond)?;
        if run.first as usize > cursor.fetched + AHEAD {
            return None;
        }
        cursor.beyond += 1;
        Some(run.to)
    }
}

/// The actors that do things by themselves (see [`Actor::restless`]), sorted by place, and when each does so next.
#[derive(Debug, Default)]
pub(crate) struct Restless {
    places: Vec<Place>,
    times: Vec<SimTime>,
    /// In a round, the numbers (in the lists above) of those whose time has come, and how many have had their turn.
    due: Vec<u32>,
    done: usize,
    /// The first number at or after the place of the last turn.
    at: usize,
    /// Those that have become restless in the round, and whether any no longer is.
    new: Vec<(Place, SimTime)>,
    fewer: bool,
}

impl Restless {
    pub(crate) fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// Adds an actor at a later place than all others.
    pub(crate) fn push(&mut self, place: Place, time: SimTime) {
        self.places.push(place);
        self.times.push(time);
    }

    /// All of them. None are left.
    pub(crate) fn take(&mut self) -> Vec<Place> {
        self.times.clear();
        std::mem::take(&mut self.places)
    }

    /// Begins a round up to `limit`.
    pub(crate) fn begin(&mut self, limit: Limit) {
        // (What comes at the very time of an event may come before it: the actor sees.)
        let before = match limit {
            Limit::Time(end) => end.as_nanos(),
            Limit::Event(key) => key.at.as_nanos().saturating_add(1),
        };
        // (Without a branch: which are due is anyone's guess.)
        self.due.resize(self.times.len(), 0);
        let mut n = 0;
        for (i, t) in self.times.iter().enumerate() {
            self.due[n] = i as u32;
            n += usize::from(t.as_nanos() < before);
        }
        self.due.truncate(n);
        (self.done, self.at) = (0, 0);
    }

    /// The place of the next one that is due, `ahead` of them later.
    #[inline]
    pub(crate) fn next(&self, ahead: usize) -> Option<Place> {
        self.due.get(self.done + ahead).map(|&i| self.places[i as usize])
    }

    /// The actor at `place` has had its turn, and does something by itself next at `next`.
    #[inline]
    pub(crate) fn went(&mut self, place: Place, next: Option<SimTime>) {
        if self.next(0) == Some(place) {
            self.at = self.due[self.done] as usize;
            self.done += 1;
        }
        while self.places.get(self.at).is_some_and(|&p| p < place) {
            self.at += 1;
        }
        if self.places.get(self.at) == Some(&place) {
            self.times[self.at] = next.unwrap_or(SimTime::MAX);
            self.fewer |= next.is_none();
        } else if let Some(next) = next {
            self.new.push((place, next));
        }
    }

    /// Ends the round.
    pub(crate) fn end(&mut self) {
        if self.fewer || !self.new.is_empty() {
            let old = self.places.iter().copied().zip(self.times.iter().copied());
            self.new.extend(old.filter(|r| r.1 < SimTime::MAX));
            self.new.sort_unstable();
            (self.places, self.times) = self.new.drain(..).unzip();
            self.fewer = false;
        }
    }
}

/// How far a shard has got in a [`Round`].
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Cursor {
    /// The next turn's signals.
    run: usize,
    letter: usize,
    /// So many signals are fetched, up to one in this run.
    fetched: usize,
    fetching: usize,
    /// So many of the actors that have signals are.
    beyond: usize,
}

/// Up to where a round goes.
#[derive(Copy, Clone, Debug)]
pub(crate) enum Limit {
    /// Everything before this time.
    Time(SimTime),
    /// Everything before this place in the order of events (where something all actors share changes).
    Event(OrderKey),
}

impl Limit {
    pub(crate) fn at(self) -> SimTime {
        match self {
            Self::Time(t) => t,
            Self::Event(key) => key.at,
        }
    }

    /// The events before it have keys before this.
    pub(crate) fn key(self) -> OrderKey {
        match self {
            Self::Time(at) => OrderKey {
                at,
                src: ActorId::from_raw(0),
                seq: 0,
                sub: 0,
            },
            Self::Event(key) => key,
        }
    }
}

/// One actor's events of a round.
#[derive(Debug)]
pub(crate) struct Part<'a, M> {
    day: SimTime,
    signals: &'a [Signal],
    mail: &'a [Mail<M>],
    order: &'a [u32],
}

impl<M> Part<'_, M> {
    pub(crate) fn len(&self) -> usize {
        self.signals.len() + self.order.len()
    }
}

/// What an actor sends itself within its turn.
#[derive(Debug)]
pub(crate) struct ToSelf<M> {
    /// Up to where turns go now; `None` outside turns.
    pub(crate) limit: Option<OrderKey>,
    /// Sorted, the earliest last.
    waiting: Vec<(OrderKey, M)>,
}

impl<M> Default for ToSelf<M> {
    fn default() -> Self {
        Self {
            limit: None,
            waiting: Vec::new(),
        }
    }
}

impl<M> ToSelf<M> {
    pub(crate) fn add(&mut self, key: OrderKey, msg: M) {
        let i = self.waiting.partition_point(|w| w.0 > key);
        self.waiting.insert(i, (key, msg));
    }

    /// Forgets what is left: only after a turn that failed.
    #[inline(always)]
    pub(crate) fn clear(&mut self) {
        if !self.waiting.is_empty() {
            self.waiting.clear();
        }
    }
}

/// An event a [`Turn`] delivers.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrival<M> {
    /// The sender.
    pub from: ActorId,
    /// For a message that came along a route, the receiver's index for the connection.
    pub edge: Option<EdgeIdx>,
    /// The message.
    pub msg: M,
}

/// The events left in a turn, apart from what the actor sends itself.
#[derive(Debug)]
pub(crate) struct Events<'a, M> {
    part: Part<'a, M>,
    /// When the first signal and the first letter come.
    signal_at: SimTime,
    letter_at: SimTime,
}

impl<'a, M: Clone> Events<'a, M> {
    #[inline(always)]
    pub(crate) fn new(part: Part<'a, M>) -> Self {
        let mut events = Self {
            part,
            signal_at: SimTime::MAX,
            letter_at: SimTime::MAX,
        };
        events.look();
        events
    }

    #[inline(always)]
    fn look(&mut self) {
        let part = &self.part;
        self.signal_at = part
            .signals
            .first()
            .map_or(SimTime::MAX, |s| part.day + SimDuration::from_nanos(u64::from(s.at)));
        self.letter_at = part
            .order
            .first()
            .map_or(SimTime::MAX, |&i| part.mail[i as usize].key.at);
    }

    /// When the next event comes; `SimTime::MAX` if there is none.
    #[inline(always)]
    pub(crate) fn next_at(&self, own: &ToSelf<M>) -> SimTime {
        let at = self.signal_at.min(self.letter_at);
        own.waiting.last().map_or(at, |w| at.min(w.0.at))
    }

    /// Where the next event comes in the order of events.
    pub(crate) fn next_key(&self, calendar: &Calendar<M>, own: &ToSelf<M>) -> Option<OrderKey> {
        let Part {
            day,
            signals,
            mail,
            order,
            ..
        } = self.part;
        [
            signals.first().map(|s| calendar.key(day, s)),
            order.first().map(|&i| mail[i as usize].key),
            own.waiting.last().map(|w| w.0),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Whether the next event is a signal, and nothing else comes at the same time.
    #[inline(always)]
    fn signal_is_first(&self, own: &ToSelf<M>) -> bool {
        self.signal_at < self.letter_at && own.waiting.last().is_none_or(|w| self.signal_at < w.0.at)
    }

    /// Takes the next event.
    #[inline(always)]
    pub(crate) fn take(&mut self, calendar: &Calendar<M>, own: &mut ToSelf<M>) -> Option<(OrderKey, Arrival<M>)> {
        if self.signal_is_first(own) {
            // (By far the most common.)
            return self.next_signal(calendar);
        }
        if self.next_at(own) == SimTime::MAX {
            return None;
        }
        let first = self.next_key(calendar, own)?;
        if own.waiting.last().is_some_and(|w| w.0 == first) {
            let (key, msg) = own.waiting.pop()?;
            let arrival = Arrival {
                from: key.src,
                edge: None,
                msg,
            };
            return Some((key, arrival));
        }
        if self.letter_at == first.at
            && let Some(&i) = self.part.order.first()
            && let m = &self.part.mail[i as usize]
            && m.key == first
        {
            self.part.order = &self.part.order[1..];
            self.look();
            let arrival = Arrival {
                from: m.key.src,
                edge: m.edge,
                msg: m.msg.clone(),
            };
            return Some((m.key, arrival));
        }
        self.next_signal(calendar)
    }

    #[inline(always)]
    fn next_signal(&mut self, calendar: &Calendar<M>) -> Option<(OrderKey, Arrival<M>)> {
        let (s, rest) = self.part.signals.split_first()?;
        let sent = calendar.sent(s.send);
        let key = OrderKey {
            at: self.signal_at,
            src: sent.src,
            seq: sent.seq,
            sub: s.edge,
        };
        let arrival = Arrival {
            from: sent.src,
            edge: Some(EdgeIdx(s.edge)),
            msg: sent.msg.clone(),
        };
        self.part.signals = rest;
        self.signal_at = rest.first().map_or(SimTime::MAX, |s| {
            self.part.day + SimDuration::from_nanos(u64::from(s.at))
        });
        Some((key, arrival))
    }
}

/// All of an actor's events of a short stretch of time (see [`Actor::on_turn`]).
pub struct Turn<'a, M, E> {
    ctx: Ctx<'a, M, E>,
    events: Events<'a, M>,
    limit: &'a Limit,
    delivered: u64,
    routed: u64,
}

impl<'a, M: Clone + 'static, E: 'static> Turn<'a, M, E> {
    #[inline(always)]
    pub(crate) fn new(ctx: Ctx<'a, M, E>, part: Part<'a, M>, limit: &'a Limit) -> Self {
        Self {
            ctx,
            limit,
            events: Events::new(part),
            delivered: 0,
            routed: 0,
        }
    }

    /// The context, at the time the turn has got to.
    #[inline(always)]
    pub fn ctx(&mut self) -> &mut Ctx<'a, M, E> {
        &mut self.ctx
    }

    /// The next event, and goes to its time; `None` at the end of the turn.
    #[inline(always)]
    pub fn arrive(&mut self) -> Option<Arrival<M>> {
        let core = &mut *self.ctx.core;
        let (key, arrival) = self.events.take(&core.calendar, &mut core.to_self)?;
        self.ctx.now = key.at;
        self.delivered += 1;
        self.routed += u64::from(arrival.edge.is_some());
        if let Some(trace) = &mut core.trace {
            trace.push(TraceEntry {
                dst: self.ctx.me,
                key,
                kind: arrival.edge.map_or(DeliveryKind::Message, DeliveryKind::Routed),
            });
        }
        Some(arrival)
    }

    /// When the next event comes, if it is a message that came along a route and nothing else comes at the same time: for
    /// an actor that handles many of them one after the other ([`Self::arrive_routed`]). (`None` may also mean that this
    /// isn't possible now.)
    #[inline(always)]
    pub fn routed_at(&self) -> Option<SimTime> {
        let core = &*self.ctx.core;
        (self.events.signal_is_first(&core.to_self) && core.trace.is_none()).then_some(self.events.signal_at)
    }

    /// The next event as [`Self::arrive`] gives it, just after [`Self::routed_at`] has said when: the receiver's index for
    /// the connection, and the message.
    #[inline(always)]
    pub fn arrive_routed(&mut self) -> Option<(EdgeIdx, M)> {
        let (key, arrival) = self.events.next_signal(&self.ctx.core.calendar)?;
        self.ctx.now = key.at;
        self.delivered += 1;
        self.routed += 1;
        Some((arrival.edge?, arrival.msg))
    }

    /// When the next event comes, or the turn ends.
    #[inline(always)]
    pub fn next_at(&self) -> SimTime {
        self.events.next_at(&self.ctx.core.to_self).min(self.limit.at())
    }

    /// Whether something the actor does by itself at `at` comes before the next event, or the end of the turn. At the
    /// same instant, the event of the sender with the lower ID comes first.
    pub fn comes_first(&self, at: SimTime) -> bool {
        let next = self.next_at();
        at < next
            || at == next
                && match (self.next_key(), *self.limit) {
                    (Some(key), _) | (None, Limit::Event(key)) => self.ctx.me <= key.src,
                    (None, Limit::Time(_)) => false,
                }
    }

    /// Whether a place in the order of events comes before the next event and the end of the turn: then it is the
    /// actor's own to go to ([`Self::go_to`]).
    #[inline]
    pub fn is_next(&self, reserved: Reserved) -> bool {
        let next = self.next_at();
        let key = reserved.0;
        key.at < next || key.at == next && key < self.next_key().unwrap_or(self.limit.key())
    }

    fn next_key(&self) -> Option<OrderKey> {
        let core = &*self.ctx.core;
        self.events.next_key(&core.calendar, &core.to_self)
    }

    /// Goes to `at`, when the actor does something by itself. Not past the next event.
    #[inline(always)]
    pub fn go_to(&mut self, at: SimTime) {
        debug_assert!(at >= self.ctx.now && at <= self.next_at(), "{at} is not the actor's");
        self.ctx.now = at;
    }

    /// Passes the events left to the actor's handlers, one by one.
    pub fn deliver_rest<A: Actor<M, E>>(&mut self, actor: &mut A) {
        while let Some(Arrival { from, edge, msg }) = self.arrive() {
            match edge {
                Some(edge) => actor.on_route_message(&mut self.ctx, from, edge, msg),
                None => actor.on_message(&mut self.ctx, from, msg),
            }
        }
    }

    #[inline(always)]
    pub(crate) fn finish(&mut self) {
        let core = &mut *self.ctx.core;
        core.stats.delivered += self.delivered;
        core.stats.routed_delivered += self.routed;
        core.last_event = core.last_event.max(self.ctx.now);
    }
}

impl<M, E> std::fmt::Debug for Turn<'_, M, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Turn")
            .field("ctx", &self.ctx)
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use rand_core::{Rng, SeedableRng};

    use super::*;
    use crate::ActorRng;
    use crate::route::{Edge, RouteEdge};

    /// So many actors in each store.
    const ACTORS: [u32; 5] = [40, 0, 1, 300, 90];
    const DAY: u64 = 1_000;

    fn homes() -> (Vec<Home>, u32) {
        let (mut homes, mut before) = (Vec::new(), 0);
        for actors in ACTORS {
            homes.push(Home { counted: 0, before });
            before += actors;
        }
        (homes, before)
    }

    /// Everything there is before `end`, as it comes in turns up to each of the `limits`.
    fn go_through(calendar: &mut Calendar<u32>, limits: &[Limit]) -> Vec<(Place, OrderKey, Option<EdgeIdx>, u32)> {
        let (homes, actors) = homes();
        let (mut round, mut from, mut seen) = (Round::default(), SimTime::ZERO, Vec::new());
        for limit in limits {
            calendar.go_to(from);
            round.gather(calendar, from, limit.key(), &homes, actors, &mut ());
            let (mut cursor, mut fetched, mut last) = (Cursor::default(), 0, None);
            loop {
                loop {
                    while let Some((_, signals)) = round.ahead(&mut cursor) {
                        fetched += signals.len();
                        while round.beyond(&mut cursor).is_some() {}
                    }
                    if !round.sort_more(&mut cursor, calendar, &homes, actors) {
                        break;
                    }
                }
                let Some(place) = round.next_place(&cursor) else { break };
                assert!(
                    last.is_none_or(|last| last < place),
                    "one turn each, in the order of places"
                );
                last = Some(place);
                let part = round.part(&mut cursor, place);
                assert!(part.len() > 0);
                fetched -= part.signals.len();
                let (mut events, mut own) = (Events::new(part), ToSelf::default());
                while let Some((key, arrival)) = events.take(calendar, &mut own) {
                    assert_eq!(key.src, arrival.from);
                    assert!(key < limit.key() && key.at >= from);
                    seen.push((place, key, arrival.edge, arrival.msg));
                }
            }
            assert_eq!(fetched, 0, "each signal is fetched once");
            round.clear();
            from = limit.at();
        }
        seen
    }

    /// Sends along routes and other events, at random: few or many, at any time or many at once.
    #[test]
    fn events_come_by_actor_and_in_order() {
        for seed in 0..60 {
            let mut rng = ActorRng::seed_from_u64(seed);
            let mut random = move |below: u64| rng.next_u64() % below;
            let step = [1, 1, 100][seed as usize % 3];
            let sends = [3, 30, 300][seed as usize / 3 % 3];
            let mut calendar = Calendar::new(SimDuration::from_nanos(DAY), SimDuration::from_nanos(20 * DAY));
            let mut all = Vec::new();
            let place = |mut n: u64| {
                let mut store = 0;
                while n >= u64::from(ACTORS[store]) {
                    n -= u64::from(ACTORS[store]);
                    store += 1;
                }
                Place::new(store as u32, n as u32)
            };
            let actors = u64::from(ACTORS.iter().sum::<u32>());
            for i in 0..sends {
                let base = SimTime::from_nanos(random(5 * DAY) / step * step);
                let (src, msg) = (ActorId::from_raw(random(20)), i as u32);
                // (All to the same few now and then, more than are sorted by counting.)
                let reach = if i % 4 == 0 { 3 } else { actors };
                let edges: Vec<Edge> = (0..random(100))
                    .map(|k| {
                        let e = RouteEdge {
                            target: src,
                            delay: SimDuration::from_nanos(random(18 * DAY) / step * step),
                            edge: EdgeIdx(k as u32),
                        };
                        Edge::new(e, place(random(reach)))
                    })
                    .collect();
                for e in &edges {
                    let (at, sub) = (base + e.delay(), e.edge.0);
                    let key = OrderKey { at, src, seq: i, sub };
                    all.push((e.to, key, Some(e.edge), msg));
                }
                calendar.add_send((src, i), base, Edges::new(&edges), msg);
                let (at, to) = (
                    base + SimDuration::from_nanos(random(9 * DAY) / step * step),
                    place(random(actors)),
                );
                let (seq, sub) = (sends + i, 0);
                let key = OrderKey { at, src, seq, sub };
                let mail = Mail {
                    key,
                    to,
                    edge: None,
                    msg,
                };
                calendar.add_mail(mail).expect("within reach");
                all.push((to, key, None, msg));
            }
            assert_eq!(calendar.len(), all.len());
            assert_eq!(calendar.next_at(), all.iter().map(|e| e.1.at).min().expect("some"));
            // By rounds of a day, some of them cut in two at one of the events.
            let mut limits = Vec::new();
            for day in 1..=24 {
                let end = SimTime::from_nanos(day * DAY);
                let start = SimTime::from_nanos((day - 1) * DAY);
                if random(2) == 0
                    && let Some(e) = all.iter().find(|e| (start..end).contains(&e.1.at) && e.1.at > start)
                {
                    let key = OrderKey {
                        seq: 2 * sends,
                        sub: 0,
                        ..e.1
                    };
                    limits.push(Limit::Event(key));
                }
                limits.push(Limit::Time(end));
            }
            // Half of them are taken out by turns, the others at once.
            let turns = limits.len() / 2;
            let end = limits[turns - 1].key();
            let seen = go_through(&mut calendar, &limits[..turns]);
            let rest = calendar.drain();
            assert_eq!(calendar.len(), 0);
            let round = |key: &OrderKey| limits.partition_point(|l| l.key() <= *key);
            all.sort_by_key(|(to, key, ..)| (round(key), *to, *key));
            let split = all.partition_point(|e| e.1 < end);
            assert_eq!(seen, all[..split]);
            let mut rest: Vec<_> = rest.into_iter().map(|m| (m.to, m.key, m.edge, m.msg)).collect();
            rest.sort_by_key(|(to, key, ..)| (round(key), *to, *key));
            assert_eq!(rest, all[split..]);
        }
    }
}
