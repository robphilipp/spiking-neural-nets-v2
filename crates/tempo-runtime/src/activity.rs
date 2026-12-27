//! How busy each shard is, readable while a run goes.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How a runtime's shards spend the wall time of the current (or last) run: working, or waiting for each other, for
/// other nodes, or for the clock. Clones read the same runtime; reading never holds a run up.
#[derive(Clone, Debug)]
pub struct Activity(Arc<Meters>);

#[derive(Debug)]
struct Meters {
    epoch: Instant,
    /// When the run started, and ended (0: it goes on), in ns since `epoch`; never 0 once a run has started.
    started: AtomicU64,
    ended: AtomicU64,
    shards: Vec<Meter>,
}

/// One shard's waiting. Only the shard writes it. (On cache lines of its own: shards write theirs all the time.)
#[derive(Debug, Default)]
#[repr(align(128))]
struct Meter {
    /// Waits that are over, in ns.
    waited: AtomicU64,
    /// Since when it has been waiting, in ns since the epoch; 0 while it works.
    since: AtomicU64,
}

/// What [`Activity::read`] saw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActivityReading {
    /// Wall time since the run started (the whole run's, once it has ended).
    pub run: Duration,
    /// How much of that each shard has spent waiting, by shard.
    pub waited: Vec<Duration>,
}

impl Activity {
    pub(crate) fn new(shards: usize) -> Self {
        Self(Arc::new(Meters {
            epoch: Instant::now(),
            started: AtomicU64::new(0),
            ended: AtomicU64::new(0),
            shards: (0..shards).map(|_| Meter::default()).collect(),
        }))
    }

    /// The current run so far, or the last run (zero before the first).
    pub fn read(&self) -> ActivityReading {
        let m = &*self.0;
        let started = m.started.load(Relaxed);
        let until = match m.ended.load(Relaxed) {
            0 if started == 0 => 0,
            0 => m.now(),
            ended => ended,
        };
        let run = until.saturating_sub(started);
        let waited = m.shards.iter().map(|s| {
            // (A wait that ends between these two reads is missed until the next reading.)
            let over = s.waited.load(Relaxed);
            let current = match s.since.load(Relaxed) {
                0 => 0,
                since => until.saturating_sub(since),
            };
            Duration::from_nanos((over + current).min(run))
        });
        ActivityReading {
            waited: waited.collect(),
            run: Duration::from_nanos(run),
        }
    }

    /// Starts measuring a run, which ends when the guard is dropped.
    pub(crate) fn run(&self) -> RunGuard {
        for s in &self.0.shards {
            s.waited.store(0, Relaxed);
            s.since.store(0, Relaxed);
        }
        self.0.ended.store(0, Relaxed);
        self.0.started.store(self.0.now(), Relaxed);
        RunGuard(self.clone())
    }

    /// Shard `shard` waits until the guard is dropped.
    #[inline]
    pub(crate) fn wait(&self, shard: u16) -> WaitGuard<'_> {
        let since = self.0.now();
        let meter = &self.0.shards[usize::from(shard)];
        meter.since.store(since, Relaxed);
        WaitGuard {
            meters: &self.0,
            meter,
            since,
        }
    }
}

impl Meters {
    fn now(&self) -> u64 {
        (self.epoch.elapsed().as_nanos() as u64).max(1)
    }
}

pub(crate) struct RunGuard(Activity);

impl Drop for RunGuard {
    fn drop(&mut self) {
        self.0.0.ended.store(self.0.0.now(), Relaxed);
    }
}

pub(crate) struct WaitGuard<'a> {
    meters: &'a Meters,
    meter: &'a Meter,
    since: u64,
}

impl Drop for WaitGuard<'_> {
    #[inline]
    fn drop(&mut self) {
        let waited = self.meters.now().saturating_sub(self.since);
        self.meter.since.store(0, Relaxed);
        self.meter.waited.fetch_add(waited, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_counts_while_it_lasts_and_a_run_ends() {
        let activity = Activity::new(2);
        assert_eq!(activity.read().run, Duration::ZERO);
        let run = activity.run();
        let wait = activity.wait(1);
        std::thread::sleep(Duration::from_millis(20));
        let during = activity.read();
        assert!(during.waited[1] >= Duration::from_millis(20), "{during:?}");
        assert_eq!(during.waited[0], Duration::ZERO);
        drop(wait);
        std::thread::sleep(Duration::from_millis(5));
        drop(run);
        let ended = activity.read();
        assert!(ended.run >= ended.waited[1] + Duration::from_millis(5), "{ended:?}");
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(activity.read(), ended, "nothing counts after the run");
        // The next run starts over.
        let _run = activity.run();
        assert_eq!(activity.read().waited, [Duration::ZERO; 2]);
    }
}
