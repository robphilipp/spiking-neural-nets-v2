//! The simulation clock: how simulation time maps to wall-clock time, controllable while a run is in progress.
//!
//! In real-time mode the mapping is `sim(w) = anchor_sim + (w − anchor_wall) / time_factor`, where `time_factor` is
//! wall seconds per simulated second. Changing the factor re-anchors the mapping at the current instant, so
//! simulation time never jumps. Pausing freezes it; stepping (while paused) moves it forward by a set amount.
//!
//! A run that can't keep up normally falls behind its clock and catches up later. With auto slowdown on
//! ([`ClockHandle::set_auto_slowdown`]) the clock gives way instead: it moves back to where the run is, so the run goes
//! at the speed it can manage, and at the set speed again as soon as it can.
//!
//! The nodes of a best-effort cluster run each follow a copy of one clock. There one node being behind isn't for that
//! node's clock to give way to, but for the clock they all follow: each node tells how it is doing
//! ([`ClockHandle::headway`]), and whoever leads them slows that clock ([`ClockHandle::govern`]).
//!
//! The clock only limits *how far* shards may run. The simulation time each actor sees always comes from its
//! message, never from the wall clock.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use tempo_core::{SimDuration, SimTime};

/// How a run is paced against the wall clock.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Pacing {
    /// Run as fast as possible.
    AsFastAsPossible,
    /// Track the wall clock: one simulated second takes `time_factor` wall seconds (1.0 is real time, 10.0 is ten
    /// times slower, 0.5 twice as fast).
    RealTime {
        /// Wall seconds per simulated second.
        time_factor: f64,
    },
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) enum ClockState {
    Unpaced,
    Running {
        anchor_wall: Instant,
        anchor_sim: SimTime,
        /// Wall seconds per simulated second at the set speed.
        time_factor: f64,
        /// The share of the set speed it runs at: 1 unless governed ([`ClockHandle::govern`]).
        share: f64,
    },
    Paused {
        at: SimTime,
        time_factor: f64,
        share: f64,
    },
    /// Stands still for as long as the run does ([`ClockHandle::hold`]).
    Held {
        at: SimTime,
        time_factor: f64,
        share: f64,
    },
}

impl ClockState {
    /// The latest simulation time the clock allows at wall time `now`; `None` means unlimited.
    pub(crate) fn horizon(&self, now: Instant) -> Option<SimTime> {
        match *self {
            Self::Unpaced => None,
            Self::Running {
                anchor_wall,
                anchor_sim,
                time_factor,
                share,
            } => {
                let wall_ns = now.saturating_duration_since(anchor_wall).as_nanos() as f64;
                Some(anchor_sim.saturating_add(SimDuration::from_nanos((wall_ns / (time_factor / share)) as u64)))
            }
            Self::Paused { at, .. } | Self::Held { at, .. } => Some(at),
        }
    }

    /// The wall time at which simulation time `t` is reached, if the clock is running.
    pub(crate) fn wall_for(&self, t: SimTime) -> Option<Instant> {
        match *self {
            Self::Running {
                anchor_wall,
                anchor_sim,
                time_factor,
                share,
            } => {
                let sim_ns = t.saturating_duration_since(anchor_sim).as_nanos() as f64;
                anchor_wall.checked_add(Duration::from_nanos((sim_ns * (time_factor / share)) as u64))
            }
            _ => None,
        }
    }

    /// How long before the wall time `when` simulation time `t` was due, by the clock as it runs now (also for a `t`
    /// before its anchor). Zero if it wasn't due yet, or the clock isn't running.
    fn overdue(&self, t: SimTime, when: Instant) -> Duration {
        match *self {
            Self::Running {
                anchor_wall,
                anchor_sim,
                time_factor,
                share,
            } => {
                let wall = match when.checked_duration_since(anchor_wall) {
                    Some(after) => after.as_secs_f64(),
                    None => -(anchor_wall - when).as_secs_f64(),
                };
                let sim = (t.as_nanos() as f64 - anchor_sim.as_nanos() as f64) / 1e9;
                Duration::try_from_secs_f64((wall - sim * (time_factor / share)).max(0.0)).unwrap_or(Duration::MAX)
            }
            _ => Duration::ZERO,
        }
    }

    fn time_factor(&self) -> Option<f64> {
        match *self {
            Self::Unpaced => None,
            Self::Running { time_factor, .. } | Self::Paused { time_factor, .. } | Self::Held { time_factor, .. } => {
                Some(time_factor)
            }
        }
    }
}

/// A clock's mapping from wall time to simulation time, in a form another process (another node of a cluster) can
/// follow: wall times are system (calendar) times, which every process on synchronized machines agrees on.
#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ClockSchedule {
    /// As fast as possible.
    Unpaced,
    /// Simulation time `anchor_sim` at wall time `anchor_wall`, then `time_factor` wall seconds per simulated second.
    Running {
        /// When.
        anchor_wall: SystemTime,
        /// Where.
        anchor_sim: SimTime,
        /// Wall seconds per simulated second.
        time_factor: f64,
    },
    /// Stopped at `at`.
    Paused {
        /// Where.
        at: SimTime,
        /// The factor to resume with.
        time_factor: f64,
    },
}

#[derive(Debug)]
struct ClockShared {
    state: Mutex<ClockState>,
    /// The schedule was set from outside ([`ClockHandle::follow`]): a run's start keeps its anchor.
    following: AtomicBool,
    /// The clock gives way to a run that can't keep up.
    auto_slowdown: AtomicBool,
    /// How much it gave way lately. Locked after `state`, when both are.
    given: Mutex<Given>,
    /// Where the run is (a node of a best-effort run). Locked after `state`, when both are.
    course: Mutex<Course>,
    version: AtomicU64,
    stop_epoch: AtomicU64,
    progress: AtomicU64,
}

/// How far behind the clock a run gets before the clock gives way: enough to ride out short bursts at the set speed.
const GIVE_WAY_AT: Duration = Duration::from_millis(10);

/// How long the achieved speed is measured over.
const PACE_PERIOD: Duration = Duration::from_millis(250);

/// A measurement older than this says nothing about now (nothing has happened in the simulation since).
const PACE_STALE: Duration = Duration::from_secs(2);

/// The wall time the clock gave up, over one measuring period after another.
#[derive(Copy, Clone, Debug, Default)]
struct Given {
    /// The current period: its start, and the time given up since.
    period: Option<(Instant, Duration)>,
    /// The last whole period: its end, and the share of its time the clock did run.
    share: Option<(Instant, f64)>,
    /// A governed clock: when it was last looked at, and where it was.
    seen: Option<(Instant, SimTime)>,
}

impl Given {
    fn add(&mut self, now: Instant, given: Duration) {
        let (start, so_far) = self.period.get_or_insert((now, Duration::ZERO));
        *so_far += given;
        let length = now.saturating_duration_since(*start);
        if length >= PACE_PERIOD {
            let share = 1.0 - so_far.as_secs_f64() / length.as_secs_f64();
            // Time given up at the period's start can have passed before it.
            self.share = Some((now, share.clamp(0.001, 1.0)));
            self.period = Some((now, Duration::ZERO));
        }
    }
}

/// How a node of a best-effort cluster run is doing against its clock (see [`ClockHandle::headway`]).
#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Headway {
    /// How far behind its clock it is, in wall time (zero: on time).
    pub behind: Duration,
    /// The speed it could go at, in simulated seconds per wall second, judging by the work it had lately. Infinite with
    /// nothing to do.
    pub speed: f64,
}

/// What a run is doing.
#[derive(Copy, Clone, Debug)]
enum Doing {
    /// Waiting for the clock to reach the next window's start.
    Waiting { start: SimTime },
    /// Working on a window since some time (up to where it waits for the next one).
    Working { end: SimTime, since: Instant },
}

/// Where a run is, and how fast it got there.
#[derive(Debug, Default)]
struct Course {
    /// `None`: not running.
    doing: Option<Doing>,
    /// The time spent working, all told.
    worked: Duration,
    /// The latest windows, oldest first: when each started, at what simulation time, and `worked` then.
    windows: VecDeque<(Instant, SimTime, Duration)>,
}

/// How far back a run's speed is measured. Short: a burst of activity can make a few simulated milliseconds take a
/// hundred times longer than those around them, and be over as suddenly.
const SPEED_OVER: Duration = Duration::from_millis(20);

impl Course {
    fn waits(&mut self, now: Instant, start: SimTime) {
        if let Some(Doing::Working { since, .. }) = self.doing {
            self.worked += now.saturating_duration_since(since);
        }
        self.doing = Some(Doing::Waiting { start });
    }

    fn works(&mut self, now: Instant, start: SimTime, end: SimTime) {
        self.waits(now, start);
        self.doing = Some(Doing::Working { end, since: now });
        self.windows.push_back((now, start, self.worked));
        // The oldest one kept is the last that is old enough (and two are kept, however old).
        while self.windows.len() > 2 && now.saturating_duration_since(self.windows[1].0) >= SPEED_OVER {
            self.windows.pop_front();
        }
    }

    /// Simulated seconds per wall second worked, lately.
    fn speed(&self, now: Instant) -> f64 {
        let Some(&(_, from, before)) = self.windows.front() else {
            return f64::INFINITY;
        };
        let speed = |to: SimTime, worked: Duration| {
            to.saturating_duration_since(from).as_nanos() as f64 / (worked - before).as_nanos().max(1) as f64
        };
        match self.doing {
            Some(Doing::Working { end, since }) => {
                // Going by the windows done; less if this one is already taking longer than that.
                let whole = speed(end, self.worked + now.saturating_duration_since(since));
                match self.windows.back() {
                    Some(&(_, start, worked)) if self.windows.len() > 1 => whole.min(speed(start, worked)),
                    _ => whole,
                }
            }
            Some(Doing::Waiting { start }) => speed(start, self.worked),
            None => f64::INFINITY,
        }
    }
}

/// Marks a moment in a clock's stop history (see [`ClockHandle::stop_token`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StopToken(pub(crate) u64);

/// A handle to a runtime's clock. Cheap to clone and safe to use from any thread (for example a UI thread) while
/// the runtime is running.
#[derive(Clone, Debug)]
pub struct ClockHandle {
    shared: Arc<ClockShared>,
}

impl ClockHandle {
    pub(crate) fn new(pacing: Pacing) -> Self {
        let state = match pacing {
            Pacing::AsFastAsPossible => ClockState::Unpaced,
            Pacing::RealTime { time_factor } => {
                check_factor(time_factor);
                ClockState::Running {
                    anchor_wall: Instant::now(),
                    anchor_sim: SimTime::ZERO,
                    time_factor,
                    share: 1.0,
                }
            }
        };
        Self {
            shared: Arc::new(ClockShared {
                state: Mutex::new(state),
                following: AtomicBool::new(false),
                auto_slowdown: AtomicBool::new(false),
                given: Mutex::new(Given::default()),
                course: Mutex::new(Course::default()),
                version: AtomicU64::new(0),
                stop_epoch: AtomicU64::new(0),
                progress: AtomicU64::new(0),
            }),
        }
    }

    /// Runs in real time at `time_factor` wall seconds per simulated second, continuing from the current
    /// simulation time. Works whether the clock was running, paused (stays paused, with the new factor for
    /// resuming) or unpaced.
    ///
    /// # Panics
    /// If `time_factor` isn't a positive, finite number.
    pub fn set_time_factor(&self, time_factor: f64) {
        check_factor(time_factor);
        let progress = self.sim_time();
        self.update(|state, now| {
            // A governed clock keeps going at the speed it goes, if that isn't above the new one.
            let kept = |share: f64, before: f64| {
                if share < 1.0 {
                    (share / before * time_factor).min(1.0)
                } else {
                    1.0
                }
            };
            *state = match *state {
                ClockState::Running {
                    time_factor: before,
                    share,
                    ..
                } => ClockState::Running {
                    anchor_wall: now,
                    anchor_sim: state.horizon(now).expect("running clock has a horizon"),
                    time_factor,
                    share: kept(share, before),
                },
                ClockState::Paused {
                    at,
                    time_factor: before,
                    share,
                } => ClockState::Paused {
                    at,
                    time_factor,
                    share: kept(share, before),
                },
                ClockState::Held {
                    at,
                    time_factor: before,
                    share,
                } => ClockState::Held {
                    at,
                    time_factor,
                    share: kept(share, before),
                },
                ClockState::Unpaced => ClockState::Running {
                    anchor_wall: now,
                    anchor_sim: progress,
                    time_factor,
                    share: 1.0,
                },
            }
        });
    }

    /// Stops pacing: run as fast as possible.
    pub fn set_as_fast_as_possible(&self) {
        self.update(|state, _| *state = ClockState::Unpaced);
    }

    /// Freezes simulation time at its current value. Shards finish their current window and wait.
    pub fn pause(&self) {
        let progress = self.sim_time();
        self.update(|state, now| {
            *state = match *state {
                ClockState::Running { time_factor, share, .. } => ClockState::Paused {
                    // (A governed clock can have been moved back to before where this run is.)
                    at: state.horizon(now).expect("running clock has a horizon").max(progress),
                    time_factor,
                    share,
                },
                ClockState::Unpaced => ClockState::Paused {
                    at: progress,
                    time_factor: 1.0,
                    share: 1.0,
                },
                ClockState::Held { at, time_factor, share } => ClockState::Paused { at, time_factor, share },
                paused @ ClockState::Paused { .. } => paused,
            }
        });
    }

    /// Resumes real-time pacing from where the clock was paused. Does nothing unless paused.
    pub fn resume(&self) {
        self.update(|state, now| {
            if let ClockState::Paused { at, time_factor, share } = *state {
                *state = ClockState::Running {
                    anchor_wall: now,
                    anchor_sim: at,
                    time_factor,
                    share,
                };
            }
        });
    }

    /// Has a running clock stand still while the run does, as when its state is saved: that time doesn't count as falling
    /// behind. Until [`Self::release`].
    pub(crate) fn hold(&self) {
        if !matches!(*self.lock(), ClockState::Running { .. }) {
            return;
        }
        self.update(|state, now| {
            if let ClockState::Running { time_factor, share, .. } = *state {
                *state = ClockState::Held {
                    at: state.horizon(now).expect("running clock has a horizon"),
                    time_factor,
                    share,
                };
            }
        });
    }

    /// The run goes on: so does the clock, if it's held.
    pub(crate) fn release(&self) {
        if !matches!(*self.lock(), ClockState::Held { .. }) {
            return;
        }
        self.update(|state, now| {
            if let ClockState::Held { at, time_factor, share } = *state {
                *state = ClockState::Running {
                    anchor_wall: now,
                    anchor_sim: at,
                    time_factor,
                    share,
                };
            }
        });
    }

    /// While paused, lets the simulation advance by `by` and pause again. Does nothing unless paused.
    pub fn step(&self, by: SimDuration) {
        self.update(|state, _| {
            if let ClockState::Paused { at, time_factor, share } = *state {
                *state = ClockState::Paused {
                    at: at.saturating_add(by),
                    time_factor,
                    share,
                };
            }
        });
    }

    /// Whether the clock gives way to a run that can't keep up (off at first), instead of getting ahead of it: the run
    /// then goes at the speed it can manage, with nothing to catch up on, and at the set speed again as soon as it
    /// can. Has no effect as fast as possible, or while following a schedule ([`Self::follow`]): whoever leads the nodes
    /// that follow it slows them down together ([`Self::govern`]).
    pub fn set_auto_slowdown(&self, on: bool) {
        self.shared.auto_slowdown.store(on, Ordering::Release);
        *self.given() = Given::default();
    }

    /// Whether the clock gives way to a run that can't keep up.
    pub fn auto_slowdown(&self) -> bool {
        self.shared.auto_slowdown.load(Ordering::Acquire)
    }

    /// The share of the set speed the clock has lately run at: 1 unless it had to give way (see
    /// [`Self::set_auto_slowdown`]). Measured over a quarter of a second at a time.
    pub fn pace(&self) -> f64 {
        match self.given().share {
            Some((at, share)) if at.elapsed() < PACE_STALE => share,
            _ => 1.0,
        }
    }

    /// With auto slowdown on, called at each window's start: if simulation time `t` was due too long ago, moves the clock
    /// back to it. Returns whether it did.
    pub(crate) fn give_way(&self, t: SimTime) -> bool {
        if !self.auto_slowdown() || self.shared.following.load(Ordering::Acquire) {
            return false;
        }
        let mut state = self.lock();
        let ClockState::Running { time_factor, .. } = *state else {
            return false;
        };
        let now = Instant::now();
        let behind = state
            .wall_for(t)
            .map_or(Duration::ZERO, |due| now.saturating_duration_since(due));
        let gives = behind > GIVE_WAY_AT;
        self.given().add(now, if gives { behind } else { Duration::ZERO });
        if gives {
            *state = ClockState::Running {
                anchor_wall: now,
                anchor_sim: t,
                time_factor,
                share: 1.0,
            };
            self.shared.version.fetch_add(1, Ordering::AcqRel);
        }
        gives
    }

    /// The set speed and the speed the clock runs at (less, if governed), in simulated seconds per wall second. `None`
    /// while paused or running as fast as possible.
    pub fn speeds(&self) -> Option<(f64, f64)> {
        match *self.lock() {
            ClockState::Running { time_factor, share, .. } => Some((1.0 / time_factor, share / time_factor)),
            _ => None,
        }
    }

    /// Slows a clock down for all who follow its schedule ([`Self::schedule`]), or speeds it up again: moves it back by
    /// `back`, and runs it at `speed` (simulated seconds per wall second) from there, but never above the set speed.
    /// Whoever is ahead of it then waits for it. Returns `false` if the clock isn't running (paused, or as fast as
    /// possible).
    pub fn govern(&self, back: SimDuration, speed: f64) -> bool {
        let mut state = self.lock();
        let now = Instant::now();
        let ClockState::Running {
            anchor_wall,
            time_factor,
            ..
        } = *state
        else {
            return false;
        };
        let at = state.horizon(now).expect("running clock has a horizon");
        let share = speed * time_factor;
        *state = ClockState::Running {
            // (A clock that starts later still does.)
            anchor_wall: anchor_wall.max(now),
            anchor_sim: SimTime::from_nanos(at.as_nanos().saturating_sub(back.as_nanos())),
            time_factor,
            // (The set speed is all of it, whatever rounding makes of it.)
            share: if share > 1.0 - 1e-9 { 1.0 } else { share.max(1e-6) },
        };
        self.shared.version.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Notes how far a governed clock got, for [`Self::pace`]. Call it regularly, several times a quarter of a second.
    pub fn measure_pace(&self) {
        let state = self.lock();
        let ClockState::Running {
            anchor_wall,
            time_factor,
            ..
        } = *state
        else {
            return;
        };
        let now = Instant::now();
        if anchor_wall > now {
            return; // it hasn't started
        }
        let at = state.horizon(now).expect("running clock has a horizon");
        let mut given = self.given();
        let lost = given.seen.map_or(0.0, |(then, was)| {
            let moved = (at.as_nanos() as f64 - was.as_nanos() as f64) / 1e9;
            now.saturating_duration_since(then).as_secs_f64() - moved * time_factor
        });
        given.seen = Some((now, at));
        given.add(now, Duration::from_secs_f64(lost.max(0.0)));
    }

    /// How a node's best-effort run is doing against its clock. `None` when there is no such run.
    pub fn headway(&self) -> Option<Headway> {
        let state = *self.lock();
        let course = self.course();
        let now = Instant::now();
        let behind = match course.doing? {
            Doing::Waiting { start } => state.overdue(start, now),
            // It started late, or it won't be done by the time the next window is due.
            Doing::Working { end, since } => {
                let start = course.windows.back().map_or(end, |&(_, start, _)| start);
                state.overdue(start, since).max(state.overdue(end, now))
            }
        };
        Some(Headway {
            behind,
            speed: course.speed(now),
        })
    }

    /// The run waits for the clock to reach `start` (see [`Self::headway`]).
    pub(crate) fn waits_for(&self, start: SimTime) {
        self.course().waits(Instant::now(), start);
    }

    /// The run works on the window from `start` to `end`.
    pub(crate) fn works_on(&self, start: SimTime, end: SimTime) {
        self.course().works(Instant::now(), start, end);
    }

    /// The run is over.
    pub(crate) fn arrived(&self) {
        *self.course() = Course::default();
    }

    /// Ends the current run at the next window boundary. The runtime's `run…` call then returns, and a later call
    /// continues from where it stopped.
    pub fn stop(&self) {
        self.shared.stop_epoch.fetch_add(1, Ordering::AcqRel);
        self.shared.version.fetch_add(1, Ordering::AcqRel);
    }

    /// A marker for "now", for [`crate::Runtime::run_until_unless_stopped`]: stops issued after it end that run.
    pub fn stop_token(&self) -> StopToken {
        StopToken(self.stop_epoch())
    }

    /// Whether it's paused, before it has reached simulation time `t`.
    pub(crate) fn is_paused_before(&self, t: SimTime) -> bool {
        matches!(*self.lock(), ClockState::Paused { at, .. } if at < t)
    }

    /// `true` while paused.
    pub fn is_paused(&self) -> bool {
        matches!(*self.lock(), ClockState::Paused { .. })
    }

    /// The current time factor, or `None` when running as fast as possible.
    pub fn time_factor(&self) -> Option<f64> {
        self.lock().time_factor()
    }

    /// How far the simulation has progressed: the start of the most recent window, or where the run ended. All that
    /// happened before is done, on every shard.
    pub fn sim_time(&self) -> SimTime {
        SimTime::from_nanos(self.shared.progress.load(Ordering::Acquire))
    }

    /// The latest simulation time the clock currently allows (`None` when running as fast as possible), or where the run
    /// is if that is later (a governed clock can have been moved back, see [`Self::govern`]).
    pub fn horizon(&self) -> Option<SimTime> {
        let horizon = self.lock().horizon(Instant::now());
        horizon.map(|h| h.max(self.sim_time()))
    }

    /// The clock's schedule, for another node to follow.
    pub fn schedule(&self) -> ClockSchedule {
        match *self.lock() {
            ClockState::Unpaced => ClockSchedule::Unpaced,
            ClockState::Running {
                anchor_wall,
                anchor_sim,
                time_factor,
                share,
            } => {
                // An Instant means nothing to another process: express the anchor as a system time.
                let (now_i, now_s) = (Instant::now(), SystemTime::now());
                let anchor_wall = if anchor_wall <= now_i {
                    now_s - (now_i - anchor_wall)
                } else {
                    now_s + (anchor_wall - now_i)
                };
                ClockSchedule::Running {
                    anchor_wall,
                    anchor_sim,
                    time_factor: time_factor / share,
                }
            }
            // (Whoever follows it is told again once it goes on.)
            ClockState::Paused { at, time_factor, share } | ClockState::Held { at, time_factor, share } => {
                ClockSchedule::Paused {
                    at,
                    time_factor: time_factor / share,
                }
            }
        }
    }

    /// Follows a schedule (another node's, see [`Self::schedule`]): from now on a run's start keeps the schedule's
    /// anchor instead of anchoring at its own start, so every node paces from the same instant.
    pub fn follow(&self, schedule: ClockSchedule) {
        self.shared.following.store(true, Ordering::Release);
        self.update(|state, now_i| {
            *state = match schedule {
                ClockSchedule::Unpaced => ClockState::Unpaced,
                ClockSchedule::Running {
                    anchor_wall,
                    anchor_sim,
                    time_factor,
                } => {
                    let now_s = SystemTime::now();
                    let anchor_wall = match now_s.duration_since(anchor_wall) {
                        Ok(ago) => now_i.checked_sub(ago).unwrap_or(now_i),
                        Err(ahead) => now_i + ahead.duration(),
                    };
                    ClockState::Running {
                        anchor_wall,
                        anchor_sim,
                        time_factor,
                        share: 1.0,
                    }
                }
                ClockSchedule::Paused { at, time_factor } => ClockState::Paused {
                    at,
                    time_factor,
                    share: 1.0,
                },
            };
        });
    }

    /// Stops following: a run's start anchors the clock again.
    pub fn unfollow(&self) {
        self.shared.following.store(false, Ordering::Release);
    }

    pub(crate) fn snapshot(&self) -> (u64, ClockState) {
        let version = self.shared.version.load(Ordering::Acquire);
        (version, *self.lock())
    }

    pub(crate) fn version(&self) -> u64 {
        self.shared.version.load(Ordering::Acquire)
    }

    pub(crate) fn stop_epoch(&self) -> u64 {
        self.shared.stop_epoch.load(Ordering::Acquire)
    }

    pub(crate) fn publish_progress(&self, t: SimTime) {
        self.shared.progress.fetch_max(t.as_nanos(), Ordering::AcqRel);
    }

    /// Called when a run starts at simulation time `at`: a running clock is re-anchored so time spent between runs
    /// doesn't count as falling behind.
    pub(crate) fn start_run(&self, at: SimTime) {
        self.shared.progress.fetch_max(at.as_nanos(), Ordering::AcqRel);
        let following = self.shared.following.load(Ordering::Acquire);
        self.update(|state, now| match *state {
            ClockState::Running { .. } if following => {}
            ClockState::Running { time_factor, .. } | ClockState::Held { time_factor, .. } => {
                *state = ClockState::Running {
                    anchor_wall: now,
                    anchor_sim: at,
                    time_factor,
                    share: 1.0,
                };
            }
            ClockState::Paused {
                at: paused,
                time_factor,
                share,
            } => {
                *state = ClockState::Paused {
                    at: paused.max(at),
                    time_factor,
                    share: if following { share } else { 1.0 },
                };
            }
            ClockState::Unpaced => {}
        });
    }

    fn update(&self, f: impl FnOnce(&mut ClockState, Instant)) {
        let mut state = self.lock();
        f(&mut state, Instant::now());
        // The speed changed, or time stood still: measure anew.
        *self.given() = Given::default();
        self.shared.version.fetch_add(1, Ordering::AcqRel);
    }

    fn given(&self) -> MutexGuard<'_, Given> {
        self.shared
            .given
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn course(&self) -> MutexGuard<'_, Course> {
        self.shared
            .course
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock(&self) -> MutexGuard<'_, ClockState> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn check_factor(time_factor: f64) {
    assert!(
        time_factor.is_finite() && time_factor > 0.0,
        "time_factor must be a positive, finite number, got {time_factor}"
    );
}

/// A shard's cached copy of the clock state, refreshed only when the clock changes.
pub(crate) struct ClockView<'a> {
    handle: &'a ClockHandle,
    version: u64,
    pub(crate) state: ClockState,
}

impl<'a> ClockView<'a> {
    pub(crate) fn new(handle: &'a ClockHandle) -> Self {
        let (version, state) = handle.snapshot();
        Self { handle, version, state }
    }

    pub(crate) fn refresh(&mut self) {
        if self.handle.version() != self.version {
            (self.version, self.state) = self.handle.snapshot();
        }
    }

    /// Whether events at simulation time `t` may be processed now.
    pub(crate) fn allows(&mut self, t: SimTime) -> bool {
        self.refresh();
        self.state.horizon(Instant::now()).is_none_or(|h| h >= t)
    }
}

/// Longest single sleep while waiting, so clock changes (speed, pause, stop) take effect promptly.
pub(crate) const MAX_SLEEP: Duration = Duration::from_millis(2);

/// Waits until the clock allows processing events at simulation time `t`. Sleeps while far away and spins for the
/// last `spin_threshold`. Returns `false` if `abort` becomes true first.
pub(crate) fn wait_for(
    view: &mut ClockView<'_>,
    t: SimTime,
    spin_threshold: Duration,
    abort: impl Fn() -> bool,
) -> bool {
    loop {
        if abort() {
            return false;
        }
        if view.allows(t) {
            return true;
        }
        match view
            .state
            .wall_for(t)
            .map(|w| w.saturating_duration_since(Instant::now()))
        {
            Some(remaining) if remaining > spin_threshold => {
                std::thread::sleep((remaining - spin_threshold).min(MAX_SLEEP))
            }
            Some(_) => std::hint::spin_loop(),
            None => std::thread::sleep(MAX_SLEEP),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> SimTime {
        SimTime::from_start(SimDuration::from_millis(v))
    }

    #[test]
    fn horizon_follows_the_time_factor() {
        let t0 = Instant::now();
        let state = ClockState::Running {
            anchor_wall: t0,
            anchor_sim: ms(10),
            time_factor: 2.0,
            share: 1.0,
        };
        assert_eq!(state.horizon(t0 + Duration::from_millis(100)), Some(ms(60)));
        assert_eq!(state.wall_for(ms(60)), Some(t0 + Duration::from_millis(100)));
        assert_eq!(ClockState::Unpaced.horizon(t0), None);
        // Early, on time, late; and as late if the clock was anchored after it.
        let wall = |ms| t0 + Duration::from_millis(ms);
        assert_eq!(state.overdue(ms(60), wall(90)), Duration::ZERO);
        assert_eq!(state.overdue(ms(60), wall(100)), Duration::ZERO);
        assert_eq!(state.overdue(ms(60), wall(130)), Duration::from_millis(30));
        assert_eq!(state.overdue(ms(5), wall(0)), Duration::from_millis(10));
    }

    #[test]
    fn a_run_tells_how_far_behind_it_is_and_how_fast_it_could_go() {
        let t0 = Instant::now();
        let wall = |v| t0 + Duration::from_millis(v);
        let mut course = Course::default();
        assert_eq!(course.speed(t0), f64::INFINITY);
        // 1 ms windows that take 4 ms of work each and are due every 10.
        for k in 0..30 {
            course.waits(wall(10 * k), ms(k));
            course.works(wall(10 * k + 6), ms(k), ms(k + 1));
        }
        assert!(course.windows.len() <= 4, "only the latest are kept");
        course.waits(wall(300), ms(30));
        assert!((course.speed(wall(309)) - 0.25).abs() < 1e-3, "waiting isn't working");
        // A window that takes far longer slows it down before it is done...
        course.works(wall(310), ms(30), ms(31));
        let before = course.speed(wall(311));
        assert!((before - 0.25).abs() < 0.03, "{before}");
        assert!(course.speed(wall(410)) < 0.1);
        // ...and once there are only such windows, that is its speed.
        for k in 1..4 {
            course.works(wall(310 + 100 * k), ms(30 + k), ms(31 + k));
        }
        let after = course.speed(wall(611));
        assert!((after - 0.01).abs() < 1e-3, "{after}");
    }

    #[test]
    fn a_governed_clock_moves_back_and_runs_slower_up_to_the_set_speed() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 0.5 });
        clock.start_run(ms(1_000));
        assert_eq!(clock.speeds(), Some((2.0, 2.0)));
        assert!(clock.govern(SimDuration::from_millis(100), 0.5));
        assert_eq!(clock.speeds(), Some((2.0, 0.5)));
        assert_eq!(clock.time_factor(), Some(0.5), "the set speed is the same");
        let raw = clock.lock().horizon(Instant::now()).unwrap();
        assert!(raw >= ms(900) && raw < ms(950), "{raw}");
        assert!(clock.horizon().unwrap() >= ms(1_000), "never before where the run is");
        // Who follows it runs at its speed.
        let follower = ClockHandle::new(Pacing::AsFastAsPossible);
        follower.follow(clock.schedule());
        assert_eq!(follower.speeds(), Some((0.5, 0.5)));

        // Paused and resumed it is as slow; a higher speed doesn't make it faster, one below its own does count.
        clock.pause();
        assert_eq!(clock.speeds(), None);
        assert!(!clock.govern(SimDuration::ZERO, 1.0));
        clock.resume();
        assert_eq!(clock.speeds(), Some((2.0, 0.5)));
        clock.set_time_factor(0.25);
        assert_eq!(clock.speeds(), Some((4.0, 0.5)));
        clock.set_time_factor(10.0);
        assert_eq!(clock.speeds(), Some((0.1, 0.1)));
        assert!(clock.govern(SimDuration::ZERO, 1.0));
        assert_eq!(clock.speeds(), Some((0.1, 0.1)), "never above the set speed");
        for time_factor in 1..100 {
            clock.set_time_factor(f64::from(time_factor));
            clock.govern(SimDuration::ZERO, 1e-3);
            let (set, now) = clock.speeds().unwrap();
            assert!(now < set);
            clock.govern(SimDuration::ZERO, set);
            assert_eq!(clock.speeds(), Some((set, set)), "all of it");
        }
        // A new run starts at the set speed.
        clock.set_time_factor(1.0);
        clock.govern(SimDuration::ZERO, 0.1);
        clock.start_run(ms(2_000));
        assert_eq!(clock.speeds(), Some((1.0, 1.0)));
    }

    #[test]
    fn a_governed_clocks_pace_is_what_it_achieves() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        clock.start_run(ms(0));
        clock.govern(SimDuration::ZERO, 0.2);
        for _ in 0..30 {
            clock.measure_pace();
            std::thread::sleep(Duration::from_millis(10));
        }
        let pace = clock.pace();
        assert!((pace - 0.2).abs() < 0.01, "{pace}");
    }

    #[test]
    fn changing_speed_is_continuous() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        clock.start_run(ms(1_000));
        std::thread::sleep(Duration::from_millis(5));
        let before = clock.horizon().unwrap();
        clock.set_time_factor(100.0);
        let after = clock.horizon().unwrap();
        // The horizon carries on from where it was (allowing for the instant between the two reads).
        assert!(after >= before);
        assert!(after - before < SimDuration::from_millis(2), "{before} -> {after}");
        assert_eq!(clock.time_factor(), Some(100.0));
    }

    #[test]
    fn with_auto_slowdown_the_clock_gives_way_to_a_run_that_is_behind() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        clock.start_run(ms(0));
        std::thread::sleep(Duration::from_millis(30));
        assert!(!clock.give_way(ms(1)), "off unless asked for");
        assert!(clock.horizon().unwrap() >= ms(30));

        clock.set_auto_slowdown(true);
        assert!(clock.give_way(ms(1)));
        let after = clock.horizon().unwrap();
        assert!(after >= ms(1) && after < ms(25), "{after}");
        assert!(!clock.give_way(after), "a run that keeps up is left alone");

        // Paused, it stays where it is.
        clock.pause();
        let frozen = clock.horizon();
        std::thread::sleep(Duration::from_millis(15));
        assert!(!clock.give_way(ms(1)));
        assert_eq!(clock.horizon(), frozen);
    }

    #[test]
    fn the_pace_is_the_share_of_time_not_given_up() {
        let (t, ms) = (Instant::now(), Duration::from_millis);
        let mut given = Given::default();
        given.add(t, ms(0));
        given.add(t + ms(100), ms(75));
        assert!(given.share.is_none(), "not a whole period yet");
        given.add(t + ms(250), ms(125));
        assert!((given.share.unwrap().1 - 0.2).abs() < 1e-9);
        given.add(t + ms(500), ms(0));
        assert_eq!(given.share.unwrap().1, 1.0);
    }

    #[test]
    fn pause_step_resume() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        clock.start_run(ms(0));
        clock.pause();
        assert!(clock.is_paused());
        let frozen = clock.horizon().unwrap();
        std::thread::sleep(Duration::from_millis(3));
        assert_eq!(clock.horizon(), Some(frozen));
        clock.step(SimDuration::from_millis(10));
        assert_eq!(clock.horizon(), Some(frozen + SimDuration::from_millis(10)));
        clock.resume();
        assert!(!clock.is_paused());
        assert!(clock.horizon().unwrap() >= frozen + SimDuration::from_millis(10));
    }

    #[test]
    fn wait_for_returns_when_the_clock_reaches_the_time() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        clock.start_run(SimTime::ZERO);
        let mut view = ClockView::new(&clock);
        let start = Instant::now();
        assert!(wait_for(&mut view, ms(5), Duration::from_micros(200), || false));
        let waited = start.elapsed();
        assert!(
            waited >= Duration::from_millis(5) - Duration::from_micros(50),
            "{waited:?}"
        );
        assert!(waited < Duration::from_millis(50), "{waited:?}");
    }

    #[test]
    fn a_followed_schedule_paces_from_its_anchor() {
        let leader = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        leader.start_run(ms(100));
        std::thread::sleep(Duration::from_millis(5));
        let follower = ClockHandle::new(Pacing::AsFastAsPossible);
        follower.follow(leader.schedule());
        // A run starting later keeps the leader's anchor.
        follower.start_run(ms(100));
        let (a, b) = (leader.horizon().unwrap(), follower.horizon().unwrap());
        let gap = if a > b { a - b } else { b - a };
        assert!(gap < SimDuration::from_micros(500), "{a} vs {b}");
        assert!(b >= ms(105));
        leader.pause();
        follower.follow(leader.schedule());
        assert_eq!(follower.horizon(), leader.horizon());
    }

    #[test]
    fn wait_for_aborts() {
        let clock = ClockHandle::new(Pacing::RealTime { time_factor: 1.0 });
        clock.pause();
        let mut view = ClockView::new(&clock);
        assert!(!wait_for(&mut view, ms(5), Duration::from_micros(200), || true));
    }
}
