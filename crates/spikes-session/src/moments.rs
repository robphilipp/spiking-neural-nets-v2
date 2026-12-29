//! Moments of a run, saved as recordings after they happened.
//!
//! To record a whole run takes gigabytes, and nobody knows beforehand when something happens. So a run that isn't
//! recorded can still have a moment saved from the [spikes that are kept](crate::recent): asked for
//! ([`Session::save_moment`]), or by itself when neurons fire faster than a [`Trigger`] says. It's a recording like any
//! other, with the spikes only, that begins and ends with the moment.
//!
//! What a trigger looks at are the [counts of all spikes](crate::overview), some times a second, on a thread of its own.
//! They miss nothing: however fast the run is, or however long it takes to save a moment, what was in between is looked at
//! later. It costs the simulation nothing, and on a cluster only the coordinator watches.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use spikes_record::Summary;
use tempo_runtime::{SimDuration, SimTime};

use crate::overview::{Overview, OverviewQuery, OverviewRow};
use crate::recent::pieces;
use crate::{Session, SessionError, SessionNotice};

/// The time over which a rate is taken, and the calm that has to come before another moment is saved by itself.
const BIN: SimDuration = SimDuration::from_millis(100);
const CALM: SimDuration = SimDuration::from_secs(1);
/// How often to look, and at how much of the run at once.
const LOOK_EVERY: Duration = Duration::from_millis(200);
const LOOK_AT: u64 = 2_000;
/// The most moments a run saves by itself.
const MOST_SAVED: u32 = 20;
/// The longest stretch of a moment that is fetched at once, and the most spikes.
const PIECE: SimDuration = SimDuration::from_millis(100);
const PIECE_SPIKES: u64 = 1 << 20;
/// A moment of a network with more synapses than this doesn't list them: they would take far more room than its spikes.
const MOST_SYNAPSES: u64 = 5_000_000;

/// When a run is to save a moment by itself (see [`Session::set_trigger`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    /// Once the mean rate, over 100 ms, is at least this high, in Hz per neuron.
    pub above_hz: f64,
    /// Whose rate.
    pub of: TriggerOf,
    /// The moment begins so long before that, and ends so long after it.
    pub before: SimDuration,
    pub after: SimDuration,
    /// Where to save it: in a directory of its own in this one.
    pub into: PathBuf,
}

/// Whose rate a [`Trigger`] looks at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriggerOf {
    /// All neurons'.
    Network,
    /// Each population's: any of them can have a moment saved.
    AnyPopulation,
    /// One population's.
    Population(String),
}

/// A moment of a run that was saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedMoment {
    /// The recording.
    pub recording: Summary,
    /// When it begins: as asked for, or later if older spikes weren't kept any more.
    pub from: SimTime,
    /// When it ends: as asked for, or where the run was.
    pub until: SimTime,
}

impl Trigger {
    fn check(&self) -> Result<(), SessionError> {
        if !(self.above_hz.is_finite() && self.above_hz > 0.0) {
            return Err(SessionError::Invalid("a trigger needs a rate above 0 Hz".into()));
        }
        if self.before == SimDuration::ZERO && self.after == SimDuration::ZERO {
            return Err(SessionError::Invalid("a saved moment needs a length".into()));
        }
        Ok(())
    }

    /// The rate it looks at in the column that is `place` columns from the first, Hz per neuron. None if there's no such
    /// population.
    fn rate(&self, overview: &Overview, place: usize) -> Option<f64> {
        let rows = overview.rows.len();
        let column = &overview.counts[place * rows..][..rows];
        let mut cells = overview.rows.iter().zip(column);
        let per_neuron = |(row, &count): (&OverviewRow, &u32)| f64::from(count) / f64::from(row.neurons.max(1));
        let per_neuron = match &self.of {
            TriggerOf::Network => {
                let neurons: u32 = overview.rows.iter().map(|r| r.neurons).sum();
                column.iter().map(|&c| f64::from(c)).sum::<f64>() / f64::from(neurons.max(1))
            }
            TriggerOf::AnyPopulation => cells.map(per_neuron).fold(0.0, f64::max),
            TriggerOf::Population(name) => cells.find(|(row, _)| row.population == *name).map(per_neuron)?,
        };
        Some(per_neuron / overview.bin.as_secs_f64())
    }
}

/// A moment to save once the run has got to its end.
#[derive(Clone, Debug, PartialEq)]
struct Due {
    /// When the rate was reached.
    at: SimTime,
    from: SimTime,
    until: SimTime,
    into: PathBuf,
}

/// What has been seen of a run.
struct Watch {
    /// What to look for, if anything.
    trigger: Option<Trigger>,
    /// Everything before this.
    seen: SimTime,
    /// How long the rate has been too low without a break.
    calm: SimDuration,
    due: VecDeque<Due>,
    found: u32,
}

impl Watch {
    fn new(trigger: Option<Trigger>, from: SimTime) -> Self {
        Self {
            trigger,
            seen: from,
            calm: CALM,
            due: VecDeque::new(),
            found: 0,
        }
    }

    /// Looks for something else, `from` then on. (What it has found is still saved.)
    fn look_for(&mut self, trigger: Option<Trigger>, from: SimTime) {
        (self.trigger, self.seen, self.calm) = (trigger, from, CALM);
    }

    /// Looks at the next 100 ms, from `at` on. What it found, if anything: one moment for each time that the rate gets so
    /// high, unless that is in the one before, or it has been so high until just before.
    fn next(&mut self, at: SimTime, rate: f64) -> Option<&Due> {
        let trigger = self.trigger.as_ref()?;
        if rate < trigger.above_hz {
            self.calm = self.calm.saturating_add(BIN);
            return None;
        }
        let calm = std::mem::replace(&mut self.calm, SimDuration::ZERO);
        if calm < CALM || self.found == MOST_SAVED || self.due.back().is_some_and(|last| at < last.until) {
            return None;
        }
        self.found += 1;
        let before = trigger.before.min(at.since_start());
        self.due.push_back(Due {
            at,
            from: SimTime::from_start(at.since_start().saturating_sub(before)),
            until: at.saturating_add(trigger.after),
            into: trigger.into.clone(),
        });
        self.due.back()
    }
}

/// What a session's runs are to save by themselves, for the thread that watches them.
#[derive(Default)]
pub(crate) struct Moments {
    order: Mutex<Order>,
    changed: Condvar,
    /// The time in the last recording's name.
    last_name: Mutex<u128>,
}

#[derive(Default)]
struct Order {
    trigger: Option<Trigger>,
    /// Goes up when there's another trigger.
    changes: u64,
    /// The run is over; and has failed.
    over: bool,
    failed: bool,
}

/// The thread that watches a run.
pub(crate) struct Watcher(std::thread::JoinHandle<()>);

impl Watcher {
    /// Whether it's done with the run (see [`Session::run_is_over`]).
    pub(crate) fn is_done(&self) -> bool {
        self.0.is_finished()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Session {
    /// Has every run from now on, and the current one, save a moment by itself when a rate gets as high as `trigger`
    /// says; `None` for no more. Tells of each with [`SessionNotice::MomentDue`] and then [`SessionNotice::MomentSaved`]
    /// (or [`SessionNotice::MomentFailed`]). After one, the rate has to be lower for a second before there's another, and
    /// a run saves 20 at most. (One that is due is saved, whatever the trigger is by then.)
    ///
    /// # Errors
    /// For a rate or a length that isn't above 0, a population that the built network doesn't have, or a replay.
    pub fn set_trigger(&self, trigger: Option<Trigger>) -> Result<(), SessionError> {
        if let Some(trigger) = &trigger {
            self.not_replay("save moments of itself")?;
            trigger.check()?;
            let network = self.network();
            if let TriggerOf::Population(name) = &trigger.of
                && !network.neurons.is_empty()
                && !network.neurons.iter().any(|n| n.population == *name)
            {
                return Err(SessionError::NotFound(format!("population '{name}'")));
            }
        }
        let mut order = lock(&self.moments().order);
        if order.trigger != trigger {
            order.trigger = trigger;
            order.changes += 1;
            self.moments().changed.notify_all();
        }
        Ok(())
    }

    /// When a run saves a moment by itself, if at all.
    pub fn trigger(&self) -> Option<Trigger> {
        lock(&self.moments().order).trigger.clone()
    }

    /// Saves what happened from `from` until `until` as a recording, in a directory of its own in `into`: every spike, of
    /// every node of a cluster, as long as they are kept (see [`Self::spikes`]). Of a network of up to 5 million synapses
    /// it lists these too, with the weights they have now. Allowed once built, also while running.
    ///
    /// # Errors
    /// Before a build and for a replay; if no spikes of that time are kept any more; if it can't be written.
    pub fn save_moment(&self, into: &Path, from: SimTime, until: SimTime) -> Result<SavedMoment, SessionError> {
        self.save_as(into, from, from, until)
    }

    /// Saves a moment, named after the time `at`.
    fn save_as(&self, into: &Path, at: SimTime, from: SimTime, until: SimTime) -> Result<SavedMoment, SessionError> {
        self.not_replay("save moments of itself")?;
        let failed = |e: std::io::Error| SessionError::Record(e.to_string());
        let name = self.recording_name(&format!("-at-{:.1}s", at.since_start().as_secs_f64()));
        let dir = into.join(name);
        std::fs::create_dir_all(into).map_err(failed)?;
        std::fs::create_dir(&dir).map_err(failed)?;
        let saved = self.write_moment(&dir, from, until);
        if saved.is_err() {
            let _ = std::fs::remove_dir_all(&dir); // (made just now)
        }
        saved
    }

    fn write_moment(&self, dir: &Path, from: SimTime, until: SimTime) -> Result<SavedMoment, SessionError> {
        let failed = |e: spikes_record::RecordError| SessionError::Record(e.to_string());
        let kept = self.spikes(from, until, 0)?;
        let (mut from, until) = (kept.from, kept.until);
        if from >= until {
            return Err(SessionError::Invalid(format!(
                "no spikes of that time are kept: only those from {:.2} s on",
                from.since_start().as_secs_f64()
            )));
        }
        let network = self.network();
        let mut recorder = self.moment_recorder(dir)?;
        // The oldest first: they are the next to go.
        let mut left: Vec<_> = pieces(from, until, PIECE).collect();
        left.reverse();
        while let Some((start, end)) = left.pop() {
            let piece = self.spikes(start, end, PIECE_SPIKES)?;
            if piece.count > piece.spikes.len() as u64 {
                let middle = start.as_nanos().midpoint(end.as_nanos());
                let middle = SimTime::from_nanos(middle);
                left.extend([(middle, end), (start, middle)]);
                continue;
            }
            if piece.from > start {
                if start != from {
                    return Err(SessionError::Record(
                        "the run went on too fast: spikes were gone before they were saved".into(),
                    ));
                }
                from = piece.from;
            }
            let spikes = piece
                .spikes
                .iter()
                .filter_map(|&(n, at)| Some((network.id(n)?.raw(), at)));
            recorder.spikes(spikes).map_err(failed)?;
        }
        let synapses = (network.synapse_count <= MOST_SYNAPSES)
            .then(|| self.synapses_now())
            .transpose()?;
        let recording = self.finish_moment(recorder, dir, (from, until), synapses.as_deref())?;
        Ok(SavedMoment { recording, from, until })
    }

    /// A name for a recording made now, that no other has: `<unix ms>-<session's name><what>-s<session's id>`. (Of two in
    /// the same millisecond the second is a little ahead of its time.)
    pub(crate) fn recording_name(&self, what: &str) -> String {
        let plain = |c: char| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        };
        let name: String = self.name().chars().map(plain).collect();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let mut last = lock(&self.moments().last_name);
        *last = now.as_millis().max(*last + 1);
        format!("{}-{name}{what}-s{}", *last, self.id())
    }

    /// Watches the run that begins at `now`, until it [is over](Self::run_is_over).
    pub(crate) fn watch_run(&self, now: SimTime) -> std::io::Result<Watcher> {
        {
            let mut order = lock(&self.moments().order);
            (order.over, order.failed) = (false, false);
        }
        let session = self.clone();
        std::thread::Builder::new()
            .name(format!("moments-{}", self.id()))
            .spawn(move || session.watch(now))
            .map(Watcher)
    }

    /// Tells the thread that watches the run. It then looks at the end of the run, and saves what is still due, as far as
    /// the run went (nothing if it failed). The caller still has to answer requests about the network until it's done.
    pub(crate) fn run_is_over(&self, failed: bool) {
        let mut order = lock(&self.moments().order);
        (order.over, order.failed) = (true, failed);
        self.moments().changed.notify_all();
    }

    fn watch(&self, began: SimTime) {
        let moments = self.moments();
        let (mut watch, mut changes) = {
            let order = lock(&moments.order);
            (Watch::new(order.trigger.clone(), began), order.changes)
        };
        loop {
            let (over, other) = {
                let mut order = lock(&moments.order);
                if !order.over && order.changes == changes {
                    order = if watch.trigger.is_some() || !watch.due.is_empty() {
                        moments
                            .changed
                            .wait_timeout(order, LOOK_EVERY)
                            .unwrap_or_else(|p| p.into_inner())
                            .0
                    } else {
                        moments.changed.wait(order).unwrap_or_else(|p| p.into_inner())
                    };
                }
                if order.failed {
                    return;
                }
                let other = std::mem::replace(&mut changes, order.changes) != order.changes;
                (order.over, other.then(|| order.trigger.clone()))
            };
            // (A trigger set later looks at the run from then on.)
            if let Some(trigger) = other {
                watch.look_for(trigger, self.known_until());
            }
            if let Err(e) = self.look(&mut watch, over) {
                self.notify(SessionNotice::RecordingFailed(format!(
                    "no moments are saved any more in this run: {e}"
                )));
                return;
            }
            if over {
                return;
            }
        }
    }

    /// Looks at what the run has done since the last time, and saves the moments that are complete, or, if the run is
    /// `over`, whatever there is of them.
    fn look(&self, watch: &mut Watch, over: bool) -> Result<(), SessionError> {
        let trigger = watch.trigger.clone();
        let known = loop {
            let overview = self.overview(OverviewQuery {
                from: watch.seen,
                to: Some(watch.seen.saturating_add(BIN * LOOK_AT)),
                bin: BIN,
                rows: 1,
            })?;
            // (The last column is looked at when it's full.)
            let full = overview.until.saturating_duration_since(overview.from).as_nanos() / BIN.as_nanos();
            for column in 0..full {
                let Some(trigger) = &trigger else { break };
                let at = overview.from.saturating_add(BIN * column);
                let rate = trigger.rate(&overview, column as usize);
                let rate = rate.ok_or_else(|| SessionError::NotFound("the population to look at".into()))?;
                if let Some(due) = watch.next(at, rate) {
                    self.notify(SessionNotice::MomentDue {
                        at: due.at,
                        until: due.until,
                    });
                }
            }
            watch.seen = overview.from.saturating_add(BIN * full);
            if full < LOOK_AT {
                break overview.until;
            }
        };
        while let Some(due) = watch.due.pop_front_if(|due| over || due.until <= known) {
            let at = due.at;
            self.notify(match self.save_as(&due.into, at, due.from, due.until) {
                Ok(moment) => SessionNotice::MomentSaved {
                    at,
                    moment,
                    last: watch.found == MOST_SAVED && watch.due.is_empty(),
                },
                Err(e) => SessionNotice::MomentFailed { at, why: e.to_string() },
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> SimTime {
        SimTime::from_nanos(ms * 1_000_000)
    }

    fn trigger(of: TriggerOf) -> Trigger {
        Trigger {
            above_hz: 50.0,
            of,
            before: SimDuration::from_secs(2),
            after: SimDuration::from_secs(1),
            into: PathBuf::new(),
        }
    }

    /// When a moment is due, if the rate is too high in these stretches (in tenths of a second) of 30 s.
    fn due(high: &[(u64, u64)]) -> Vec<Due> {
        let mut watch = Watch::new(Some(trigger(TriggerOf::Network)), SimTime::ZERO);
        (0..300)
            .filter_map(|tenth| {
                let high = high.iter().any(|&(from, to)| (from..to).contains(&tenth));
                let found = watch.next(at(tenth * 100), if high { 50.0 } else { 49.9 }).cloned();
                // As a run does it once it got there.
                watch.due.pop_front_if(|d| d.until <= at(tenth * 100 + 100));
                found
            })
            .collect()
    }

    #[test]
    fn a_moment_is_due_each_time_the_rate_gets_high() {
        let of = |ms: u64| Due {
            at: at(ms),
            from: at(ms.saturating_sub(2_000)),
            until: at(ms + 1_000),
            into: PathBuf::new(),
        };
        assert_eq!(due(&[]), []);
        assert_eq!(due(&[(0, 1)]), [of(0)], "from the start");
        assert_eq!(due(&[(50, 51), (200, 201)]), [of(5_000), of(20_000)]);
        assert_eq!(due(&[(50, 150)]), [of(5_000)], "however long it lasts");
        let on_and_off: Vec<_> = (0..30).map(|i| (50 + 3 * i, 51 + 3 * i)).collect();
        assert_eq!(due(&on_and_off), [of(5_000)], "and if it comes in waves");
        assert_eq!(due(&[(50, 51), (59, 60)]), [of(5_000)], "that is in the first");
        assert_eq!(due(&[(50, 51), (60, 61)]), [of(5_000)], "not a second later");
        assert_eq!(due(&[(50, 51), (61, 62)]), [of(5_000), of(6_100)]);
        let often: Vec<_> = (0..25).map(|i| (12 * i, 12 * i + 1)).collect();
        assert_eq!(due(&often).len(), MOST_SAVED as usize, "but not without end");
    }

    #[test]
    fn a_trigger_looks_at_the_rate_it_is_for() {
        let row = |population: &str, neurons| OverviewRow {
            population: population.into(),
            neurons,
        };
        let overview = Overview {
            began: SimTime::ZERO,
            from: SimTime::ZERO,
            until: at(200),
            bin: BIN,
            rows: vec![row("a", 10), row("b", 30)],
            counts: vec![0, 0, 20, 30],
        };
        let rate = |of: TriggerOf, place| trigger(of).rate(&overview, place);
        assert_eq!(rate(TriggerOf::Network, 0), Some(0.0));
        assert_eq!(rate(TriggerOf::Network, 1), Some(12.5));
        assert_eq!(rate(TriggerOf::AnyPopulation, 1), Some(20.0));
        assert_eq!(rate(TriggerOf::Population("b".into()), 1), Some(10.0));
        assert_eq!(rate(TriggerOf::Population("c".into()), 1), None);
    }
}
