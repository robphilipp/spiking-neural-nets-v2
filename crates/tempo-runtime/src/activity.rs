//! How busy each shard is and where the work is, readable while a run goes.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// How many of this machine's cores are fast: on a Mac with performance and efficiency cores, the performance cores;
/// elsewhere all it can use at once. As many shards suit it: every shard waits for the busiest one, so one on a slow core
/// would hold the others back.
pub fn fast_cores() -> usize {
    let all = std::thread::available_parallelism().map_or(1, |n| n.get());
    #[cfg(target_os = "macos")]
    {
        // (Asked of the program rather than the system call, which would need unsafe code. An Intel Mac has no such
        // entry.)
        let asked = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.perflevel0.logicalcpu"])
            .output();
        let fast = asked
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok()?.trim().parse::<usize>().ok());
        fast.filter(|n| (1..=all).contains(n)).unwrap_or(all)
    }
    #[cfg(not(target_os = "macos"))]
    all
}

/// How a runtime's shards spend the wall time of the current (or last) run: working, or waiting for each other, for
/// other nodes, or for the clock; and how many events each partition's actors handled. Clones read the same runtime;
/// reading never holds a run up.
#[derive(Clone, Debug)]
pub struct Activity(Arc<Meters>);

#[derive(Debug)]
struct Meters {
    epoch: Instant,
    /// When the run started, and ended (0: it goes on), in ns since `epoch`; never 0 once a run has started.
    started: AtomicU64,
    ended: AtomicU64,
    shards: Vec<Meter>,
    /// The partitions this node runs.
    partitions: Range<usize>,
    cores: usize,
}

/// Events handled in a run, by partition. The last count is of replicated actors' events: every node handles those,
/// whichever partitions it runs.
pub(crate) type EventCounts = Arc<[AtomicU64]>;

/// One shard's waiting, and the events it handled. Only the shard writes it. (On cache lines of its own: shards write
/// theirs all the time.)
#[derive(Debug)]
#[repr(align(128))]
struct Meter {
    /// Waits that are over, in ns.
    waited: AtomicU64,
    /// Since when it has been waiting, in ns since the epoch; 0 while it works.
    since: AtomicU64,
    events: EventCounts,
}

/// What [`Activity::read`] saw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActivityReading {
    /// Wall time since the run started (the whole run's, once it has ended).
    pub run: Duration,
    /// How much of that each shard has spent waiting, by shard.
    pub waited: Vec<Duration>,
    /// How many events the actors of each partition this node runs handled in the run, in order: where the work is.
    pub events: Vec<u64>,
    /// How many shards this machine can run at once.
    pub cores: usize,
}

impl Activity {
    /// For a node with this many shards that runs `own` of the network's `partitions` partitions.
    pub(crate) fn new(shards: usize, own: Range<u32>, partitions: u32) -> Self {
        let meter = || Meter {
            waited: AtomicU64::new(0),
            since: AtomicU64::new(0),
            events: (0..=partitions).map(|_| AtomicU64::new(0)).collect(),
        };
        Self(Arc::new(Meters {
            epoch: Instant::now(),
            started: AtomicU64::new(0),
            ended: AtomicU64::new(0),
            shards: (0..shards).map(|_| meter()).collect(),
            partitions: own.start as usize..own.end as usize,
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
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
            events: m
                .partitions
                .clone()
                .map(|p| m.shards.iter().map(|s| s.events[p].load(Relaxed)).sum())
                .collect(),
            cores: m.cores,
        }
    }

    /// Where shard `shard` counts the events it handles.
    pub(crate) fn events(&self, shard: usize) -> EventCounts {
        Arc::clone(&self.0.shards[shard].events)
    }

    /// Starts measuring a run, which ends when the guard is dropped.
    pub(crate) fn run(&self) -> RunGuard {
        for s in &self.0.shards {
            s.waited.store(0, Relaxed);
            s.since.store(0, Relaxed);
            s.events.iter().for_each(|n| n.store(0, Relaxed));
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
        let activity = Activity::new(2, 0..8, 8);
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
