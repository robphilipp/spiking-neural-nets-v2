//! Running **by actor**: each actor handles all its events of a short stretch of time at once, a *turn*, instead of
//! one event at a time in the order of the whole shard (see [`crate::RuntimeConfig::by_actor`]).
//!
//! No message reaches another actor sooner than the shortest delay. So time is cut into **rounds** no longer than that:
//! at a round's start, everything that arrives in it is known, and what one actor does in it can't reach another before
//! the next. Each actor then goes through its events in the usual `(time, sender, sequence, sub)` order, so the results
//! are the same. But its memory is fetched once per round rather than once per event, and what the next actors need is
//! fetched ahead of time.
//!
//! Events wait in a [`Calendar`]: lists by the *day* (a fixed stretch of time) they arrive in, sorted by actor only when
//! their day comes. What belongs to no single actor, or lies far ahead, waits in the shard's queue. A change to what
//! actors share (a field, a route) cuts a round in two: everything before it in the order of events, then the change,
//! then the rest.

use std::collections::VecDeque;

use tempo_core::{ActorId, OrderKey, SimDuration, SimTime};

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
    /// # Panics
    /// If the shard has more than 2¹⁶ stores (of up to 2¹⁶ actors each).
    pub(crate) fn new(store: u32, index: u32) -> Self {
        debug_assert!(index < 1 << 16);
        assert!(store < 1 << 16, "too many blocks of actors on one shard");
        Self(store << 16 | index)
    }

    pub(crate) fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    pub(crate) fn raw(self) -> u32 {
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
    at: u32,
    to: Place,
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

/// Any other event for one actor.
#[derive(Clone, Debug)]
pub(crate) struct Mail<M> {
    pub(crate) key: OrderKey,
    pub(crate) to: Place,
    pub(crate) edge: Option<EdgeIdx>,
    pub(crate) msg: M,
}

#[derive(Debug)]
struct Day<M> {
    signals: Vec<Signal>,
    mail: Vec<Mail<M>>,
    /// The earliest of them.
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
                    signals: Vec::new(),
                    mail: Vec::new(),
                    first: SimTime::MAX,
                })
                .collect(),
            today: 0,
            sent: VecDeque::new(),
            first_sent: 0,
            len: 0,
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

    /// Notes a send along a route. Its signals refer to it by the number returned.
    pub(crate) fn note_send(&mut self, src: ActorId, seq: u64, msg: M) -> u32 {
        self.sent.push_back(Sent {
            src,
            seq,
            until: SimTime::ZERO,
            msg,
        });
        self.first_sent.wrapping_add(self.sent.len() as u32 - 1)
    }

    /// Adds a signal of the send noted last. Returns whether its day is in the calendar.
    #[inline(always)]
    pub(crate) fn add_signal(&mut self, at: SimTime, to: Place, edge: EdgeIdx, send: u32) -> bool {
        let number = at.as_nanos() / self.day_ns;
        if !self.holds(number) {
            return false;
        }
        let since = (at.as_nanos() - number * self.day_ns) as u32;
        let day = self.day(number);
        day.first = day.first.min(at);
        day.signals.push(Signal {
            at: since,
            to,
            edge: edge.0,
            send,
        });
        if let Some(sent) = self.sent.back_mut() {
            sent.until = sent.until.max(at);
        }
        self.len += 1;
        true
    }

    /// Adds signals of the send noted last that all arrive at `at`. Returns whether that day is in the calendar.
    #[inline]
    pub(crate) fn add_signals(
        &mut self,
        at: SimTime,
        to: impl ExactSizeIterator<Item = (Place, EdgeIdx)>,
        send: u32,
    ) -> bool {
        let number = at.as_nanos() / self.day_ns;
        if !self.holds(number) || to.len() == 0 {
            return false;
        }
        let since = (at.as_nanos() - number * self.day_ns) as u32;
        self.len += to.len();
        let day = self.day(number);
        day.first = day.first.min(at);
        day.signals.extend(to.map(|(to, edge)| Signal {
            at: since,
            to,
            edge: edge.0,
            send,
        }));
        if let Some(sent) = self.sent.back_mut() {
            sent.until = sent.until.max(at);
        }
        true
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

    /// Takes the events before `limit` out of the day `from` is in, in no order, adding them to `signals` and `mail`.
    /// Returns when that day began.
    fn take(&mut self, from: SimTime, limit: OrderKey, signals: &mut Vec<Signal>, mail: &mut Vec<Mail<M>>) -> SimTime {
        let number = from.as_nanos() / self.day_ns;
        let start = SimTime::from_nanos(number * self.day_ns);
        if !self.holds(number) {
            return start;
        }
        let whole = limit.at >= self.day_end(from);
        let i = number as usize & (self.days.len() - 1);
        let before = signals.len() + mail.len();
        let mut all = std::mem::take(&mut self.days[i].signals);
        let mut letters = std::mem::take(&mut self.days[i].mail);
        self.days[i].first = SimTime::MAX;
        if whole {
            if signals.is_empty() {
                std::mem::swap(signals, &mut all);
            } else {
                signals.append(&mut all);
            }
            mail.append(&mut letters);
        } else {
            let mut first = SimTime::MAX;
            all.retain(|s| {
                let at = start + SimDuration::from_nanos(u64::from(s.at));
                let later = at > limit.at || at == limit.at && self.key(start, s) >= limit;
                if later {
                    first = first.min(at);
                } else {
                    signals.push(*s);
                }
                later
            });
            for m in std::mem::take(&mut letters) {
                if m.key < limit {
                    mail.push(m);
                } else {
                    first = first.min(m.key.at);
                    letters.push(m);
                }
            }
            self.days[i].first = first;
        }
        // (Keeps the space of both lists for later.)
        self.days[i].signals = all;
        self.days[i].mail = letters;
        self.len -= signals.len() + mail.len() - before;
        start
    }

    /// Puts back events [taken](Self::take) out of the day that began at `start`.
    fn put_back(&mut self, start: SimTime, mut signals: Vec<Signal>, mut mail: Vec<Mail<M>>) {
        self.len += signals.len() + mail.len();
        let first = signals
            .iter()
            .map(|s| start + SimDuration::from_nanos(u64::from(s.at)))
            .chain(mail.iter().map(|m| m.key.at))
            .min();
        let day = self.day(start.as_nanos() / self.day_ns);
        day.first = first.map_or(day.first, |t| day.first.min(t));
        day.signals.append(&mut signals);
        day.mail.append(&mut mail);
    }

    /// Takes everything out: each event with its key, and where it goes.
    pub(crate) fn drain(&mut self) -> Vec<Mail<M>>
    where
        M: Clone,
    {
        let mut out = Vec::with_capacity(self.len);
        for number in self.today..self.today + self.days.len() as u64 {
            let start = SimTime::from_nanos(number.saturating_mul(self.day_ns));
            let i = number as usize & (self.days.len() - 1);
            let signals = std::mem::take(&mut self.days[i].signals);
            out.extend(signals.iter().map(|s| Mail {
                key: self.key(start, s),
                to: s.to,
                edge: Some(EdgeIdx(s.edge)),
                msg: self.sent(s.send).msg.clone(),
            }));
            out.append(&mut self.days[i].mail);
            self.days[i].first = SimTime::MAX;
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

/// A round's events, sorted by actor, and room for sorting them that is kept for the next round.
#[derive(Debug)]
pub(crate) struct Round<M> {
    /// When its day began.
    day: SimTime,
    signals: Vec<Signal>,
    mail: Vec<Mail<M>>,
    /// The mail's numbers, sorted by actor.
    order: Vec<u32>,
    unsorted: Vec<Signal>,
    counts: Vec<u32>,
    /// See [`Self::split`].
    pieces: VecDeque<(Vec<Signal>, Vec<Mail<M>>)>,
}

impl<M> Default for Round<M> {
    fn default() -> Self {
        Self {
            day: SimTime::ZERO,
            signals: Vec::new(),
            mail: Vec::new(),
            order: Vec::new(),
            unsorted: Vec::new(),
            counts: Vec::new(),
            pieces: VecDeque::new(),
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

    /// Takes the calendar's events before `limit` from the day `from` is in, and sorts them all by actor (there are
    /// `actors`), and each actor's in the order of events.
    pub(crate) fn gather(
        &mut self,
        calendar: &mut Calendar<M>,
        from: SimTime,
        limit: OrderKey,
        homes: &[Home],
        actors: u32,
    ) {
        self.unsorted.clear();
        self.day = calendar.take(from, limit, &mut self.unsorted, &mut self.mail);
        if let Some((mut signals, mut mail)) = self.pieces.pop_front() {
            self.unsorted.append(&mut signals);
            self.mail.append(&mut mail);
        }
        // Counting takes a look at every actor; with few events, comparing them is faster.
        self.signals.clear();
        if self.unsorted.len() * 8 < actors as usize {
            std::mem::swap(&mut self.signals, &mut self.unsorted);
            self.signals
                .sort_unstable_by_key(|s| u64::from(s.to.0) << 32 | u64::from(s.at));
        } else {
            begin_counts(&mut self.counts, homes, actors, self.unsorted.iter().map(|s| s.to));
            self.signals.resize(self.unsorted.len(), Signal::default());
            for s in &self.unsorted {
                let next = &mut self.counts[number(homes, s.to)];
                self.signals[*next as usize] = *s;
                *next += 1;
            }
        }
        for own in self.signals.chunk_by_mut(|a, b| a.to == b.to) {
            if own.len() > 1 {
                own.sort_unstable_by(|a, b| {
                    a.at.cmp(&b.at).then_with(|| {
                        let (x, y) = (calendar.sent(a.send), calendar.sent(b.send));
                        (x.src, x.seq, a.edge).cmp(&(y.src, y.seq, b.edge))
                    })
                });
            }
        }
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
        let day = calendar.take(from, Limit::Time(to).key(), &mut signals, &mut mail);
        self.pieces
            .extend((0..=changes.len()).map(|_| (Vec::new(), Vec::new())));
        for s in signals {
            let at = day + SimDuration::from_nanos(u64::from(s.at));
            let mut piece = changes.partition_point(|c| c.at < at);
            while changes
                .get(piece)
                .is_some_and(|c| c.at == at && *c <= calendar.key(day, &s))
            {
                piece += 1;
            }
            self.pieces[piece].0.push(s);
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
        self.signals.clear();
        self.mail.clear();
    }

    /// The first actor from `cursor` on that has an event.
    #[inline]
    pub(crate) fn next_place(&self, cursor: &Cursor) -> Option<Place> {
        let signal = self.signals.get(cursor.signal).map(|s| s.to);
        let letter = self.order.get(cursor.letter).map(|&i| self.mail[i as usize].to);
        match (signal, letter) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The events for the actor at `place`, if the cursor is there.
    #[inline]
    pub(crate) fn part(&self, cursor: &mut Cursor, place: Place, limit: Limit) -> Part<'_, M> {
        let first = cursor.signal;
        while self.signals.get(cursor.signal).is_some_and(|s| s.to == place) {
            cursor.signal += 1;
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
            signals: &self.signals[first..cursor.signal],
            mail: &self.mail,
            order: &self.order[first_letter..cursor.letter],
            limit,
        }
    }

    /// The next signals to fetch from memory what they need: those of one actor, if they are near enough by now.
    #[inline]
    pub(crate) fn ahead(&self, cursor: &mut Cursor) -> Option<(Place, &[Signal])> {
        let from = cursor.fetched;
        if from >= cursor.signal + AHEAD {
            return None;
        }
        let to = self.signals.get(from)?.to;
        let own = self.signals[from..]
            .iter()
            .take(AHEAD)
            .take_while(|s| s.to == to)
            .count();
        cursor.fetched += own;
        Some((to, &self.signals[from..from + own]))
    }

    /// An actor whose signals are to be fetched soon.
    #[inline]
    pub(crate) fn beyond(&self, cursor: &Cursor) -> Option<Place> {
        self.signals.get(cursor.fetched + AHEAD).map(|s| s.to)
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
    signal: usize,
    letter: usize,
    fetched: usize,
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
    limit: Limit,
}

impl<M> Part<'_, M> {
    pub(crate) fn len(&self) -> usize {
        self.signals.len() + self.order.len()
    }

    pub(crate) fn limit(&self) -> Limit {
        self.limit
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
    limit: Limit,
    delivered: u64,
    routed: u64,
}

impl<'a, M: Clone + 'static, E: 'static> Turn<'a, M, E> {
    #[inline(always)]
    pub(crate) fn new(ctx: Ctx<'a, M, E>, part: Part<'a, M>) -> Self {
        Self {
            ctx,
            limit: part.limit(),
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
                && match (self.next_key(), self.limit) {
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
    pub(crate) fn finish(self) {
        let core = self.ctx.core;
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

/// Has the processor fetch `item` from memory while it goes on: for data that is needed soon, in no order the processor
/// could foresee (see [`Actor::prefetch`]).
#[inline(always)]
pub fn fetch_ahead<T: ?Sized>(item: &T) {
    let start = std::ptr::from_ref(item).cast::<i8>();
    let last = size_of_val(item).saturating_sub(1);
    for line in (0..last).step_by(LINE) {
        fetch_line(start.wrapping_add(line));
    }
    // (It may begin in the middle of a line.)
    fetch_line(start.wrapping_add(last));
}

/// Memory is fetched in pieces of this many bytes (at least).
const LINE: usize = 64;

#[inline(always)]
#[allow(unsafe_code)]
fn fetch_line(start: *const i8) {
    // SAFETY: fetching ahead reads nothing, and any address is allowed.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::{_MM_HINT_T0, _mm_prefetch};
        _mm_prefetch::<_MM_HINT_T0>(start);
    }
    // SAFETY: as above.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!("prfm pldl1keep, [{}]", in(reg) start, options(nostack, preserves_flags));
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    let _ = start;
}
