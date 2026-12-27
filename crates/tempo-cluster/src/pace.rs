//! Keeping the nodes of a best-effort run together: slowing the clock they all follow when one of them can't keep up.
//!
//! In best effort nobody waits for anybody. A node that can't keep up with the clock falls further and further behind
//! the others, and its events reach them later and later. To prevent that, each node reports how it is doing
//! ([`Headway`](tempo_runtime::Headway)) every [`PACE_EVERY`], and the coordinator works out from the reports
//! ([`steer`]) how to change the clock ([`ClockHandle::govern`](tempo_runtime::ClockHandle::govern)): back to where the
//! slowest node is if it is too far behind, and at the speed that node can manage. Nodes that are ahead then wait for
//! the clock.

use std::time::Duration;

use tempo_core::SimDuration;

/// How often nodes report, and the clock is adjusted.
pub const PACE_EVERY: Duration = Duration::from_millis(10);

/// How far behind the clock a node gets before the clock is moved back to it, in seconds.
const TOO_FAR: f64 = 0.010;

/// How far behind a slowed clock the slowest node is kept, in seconds: a little, so that it always has work to do.
const KEPT: f64 = 0.003;

/// Over how many seconds a node gets there. Several times longer than the news of a change takes to come back.
const SETTLE: f64 = 0.100;

/// The most the clock speeds up by from one adjustment to the next.
const FASTER: f64 = 2.0;

/// The least it is slowed to, as a share of the set speed.
const SLOWEST: f64 = 0.001;

/// A change of the clock: move it back, then run it at `speed` (simulated seconds per wall second).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Steer {
    /// How far back to move it, in simulated time.
    pub back: SimDuration,
    /// How fast it goes from there.
    pub speed: f64,
}

/// How to change a clock set to the speed `set` that now runs at `now` (at most `set`), given how the nodes are doing.
/// `None`: leave it. Only the speeds count of nodes whose `behind` isn't known (`None`): those whose last report is from
/// before the clock was moved.
///
/// A clock at its set speed is left alone while every node is less than [`TOO_FAR`] behind.
pub fn steer(set: f64, now: f64, nodes: impl Iterator<Item = (Option<Duration>, f64)> + Clone) -> Option<Steer> {
    // (How far behind a node is in simulated time doesn't change with the clock's speed.)
    let behind = nodes
        .clone()
        .filter_map(|(behind, _)| behind)
        .max()
        .unwrap_or_default()
        .as_secs_f64()
        * now;
    if now >= set && behind <= TOO_FAR * now {
        return None;
    }
    let limit = |speed: f64| speed.min(now * FASTER).min(set).max(set * SLOWEST);
    // At the slowest node's speed, or a bit above or below it to bring that node to where it is kept.
    let nudge = |behind: Option<Duration>| {
        let off = behind.map_or(0.0, |b| KEPT - b.as_secs_f64());
        (1.0 + off / SETTLE).max(0.5)
    };
    let speed = limit(nodes.clone().map(|(b, s)| s * nudge(b)).fold(f64::INFINITY, f64::min));
    if behind > TOO_FAR * speed {
        // Too far for that.
        let speed = limit(nodes.map(|(_, s)| s).fold(f64::INFINITY, f64::min));
        return Some(Steer {
            back: SimDuration::from_nanos(((behind - KEPT * speed) * 1e9).max(0.0) as u64),
            speed,
        });
    }
    // (Every change is a message to every node: not for next to nothing.)
    ((speed / now - 1.0).abs() > 0.01 || speed >= set).then_some(Steer {
        back: SimDuration::ZERO,
        speed,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use tempo_runtime::Headway;

    use super::*;

    /// A clock: it was at `at` s of simulated time at `when` s of wall time, and goes at `speed`.
    #[derive(Copy, Clone, Debug)]
    struct Clock {
        when: f64,
        at: f64,
        speed: f64,
        moves: u32,
    }

    impl Clock {
        fn now(&self, t: f64) -> f64 {
            self.at + (t - self.when) * self.speed
        }
    }

    /// How fast a machine can go at each wall time.
    type Can = fn(f64) -> f64;

    /// A simulated machine.
    struct Machine {
        can: Can,
        /// How long messages to and from it take, in seconds.
        delay: f64,
        at: f64,
        clock: Clock,
        orders: VecDeque<(f64, Clock)>,
        reports: VecDeque<(f64, u32, Headway)>,
        latest: Option<(u32, Headway)>,
        /// How far it got, and how long it worked for that, in each step of the last 20 ms.
        done: VecDeque<(f64, f64)>,
    }

    /// The run over time: every 10 ms the wall time, the largest gap between two machines, in ms of simulated time, and
    /// where the slowest one is, in s.
    fn simulate(set: f64, machines: &[(Can, f64)], slowdown: bool, until: f64) -> Vec<(f64, f64, f64)> {
        let mut clock = Clock {
            when: 0.0,
            at: 0.0,
            speed: set,
            moves: 0,
        };
        let mut all: Vec<Machine> = machines
            .iter()
            .map(|&(can, delay)| Machine {
                can,
                delay,
                at: 0.0,
                clock,
                orders: VecDeque::new(),
                reports: VecDeque::new(),
                latest: None,
                done: VecDeque::new(),
            })
            .collect();
        let (step, mut out) = (1e-4, Vec::new());
        for k in 0..(until / step) as u64 {
            let t = k as f64 * step;
            for m in &mut all {
                while m.orders.front().is_some_and(|o| o.0 <= t) {
                    m.clock = m.orders.pop_front().unwrap().1;
                }
                while m.reports.front().is_some_and(|r| r.0 <= t) {
                    m.latest = m.reports.pop_front().map(|r| (r.1, r.2));
                }
                let can = (m.can)(t);
                let moved = (can * step).min((m.clock.now(t) - m.at).max(0.0));
                m.at += moved;
                m.done.push_back((moved, moved / can));
                if m.done.len() > 200 {
                    m.done.pop_front();
                }
                if k % 100 == 0 {
                    let (moved, worked) = m.done.iter().fold((0.0, 0.0), |(a, b), d| (a + d.0, b + d.1));
                    let headway = Headway {
                        behind: Duration::from_secs_f64(((m.clock.now(t) - m.at) / m.clock.speed).max(0.0)),
                        speed: if worked > 0.0 { moved / worked } else { f64::INFINITY },
                    };
                    m.reports.push_back((t + m.delay, m.clock.moves, headway));
                }
            }
            if slowdown && k % 100 == 50 {
                let known = all.iter().filter_map(|m| m.latest);
                let known = known.map(|(moves, h)| ((moves == clock.moves).then_some(h.behind), h.speed));
                if let Some(change) = steer(set, clock.speed, known) {
                    clock = Clock {
                        when: t,
                        at: clock.now(t) - change.back.as_secs_f64(),
                        speed: change.speed,
                        moves: clock.moves + u32::from(change.back > SimDuration::ZERO),
                    };
                    for m in &mut all {
                        m.orders.push_back((t + m.delay, clock));
                    }
                }
            }
            if k % 100 == 0 {
                let (low, high) = all
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, h), m| (l.min(m.at), h.max(m.at)));
                out.push((t, (high - low) * 1e3, low));
            }
        }
        out
    }

    /// The largest gap from `from` to `to` s, and the speed of the slowest machine over that time.
    fn between(run: &[(f64, f64, f64)], from: f64, to: f64) -> (f64, f64) {
        let part: Vec<_> = run.iter().filter(|r| r.0 >= from && r.0 <= to).collect();
        let gap = part.iter().map(|r| r.1).fold(0.0, f64::max);
        let (a, b) = (part[0], part[part.len() - 1]);
        (gap, (b.2 - a.2) / (b.0 - a.0))
    }

    #[test]
    fn a_slow_machine_slows_them_all_to_its_speed() {
        // The second can do 0.15 of real time.
        let machines: [(Can, f64); 2] = [(|_| 2.0, 0.0), (|_| 0.15, 0.001)];
        let (gap, _) = between(&simulate(1.0, &machines, false, 5.0), 4.0, 5.0);
        assert!(gap > 3_000.0, "without it the gap grows: {gap} ms");
        let run = simulate(1.0, &machines, true, 5.0);
        let (gap, _) = between(&run, 0.0, 0.5);
        assert!(gap < 30.0, "at first: {gap} ms");
        let (gap, speed) = between(&run, 0.5, 5.0);
        assert!(gap < 1.5, "{gap} ms");
        assert!(speed > 0.149, "it works all the time: {speed}");
    }

    #[test]
    fn news_over_a_slow_network_is_enough() {
        for delay in [0.005, 0.025, 0.050] {
            let machines: [(Can, f64); 3] = [(|_| 2.0, 0.0), (|_| 0.5, delay), (|_| 0.3, delay)];
            let run = simulate(1.0, &machines, true, 5.0);
            let (gap, speed) = between(&run, 1.0, 5.0);
            assert!(gap < 5.0, "messages take {delay} s: {gap} ms");
            assert!(speed > 0.29, "messages take {delay} s: {speed}");
        }
    }

    #[test]
    fn it_slows_down_for_a_seizure_and_is_back_soon_after() {
        // From 2 s to 4 s everything costs the slower machine 60 times as much.
        let slow = |t: f64| if (2.0..4.0).contains(&t) { 0.02 } else { 1.2 };
        for (machines, name) in [
            ([(slow as Can, 0.0), (|_| 2.0, 0.002)], "the coordinator"),
            ([(|_: f64| 2.0, 0.0), (slow, 0.002)], "another"),
        ] {
            let run = simulate(1.0, &machines, true, 6.0);
            let (gap, speed) = between(&run, 0.0, 2.0);
            assert!(gap < 0.2 && speed > 0.999, "{name}, before: {gap} ms, {speed}");
            // The other gets ahead by what it does before it hears of it, and waits there.
            let (gap, _) = between(&run, 2.0, 2.3);
            assert!(gap < 30.0, "{name}, as it starts: {gap} ms");
            let (gap, speed) = between(&run, 3.5, 4.0);
            assert!(gap < 1.0, "{name}, during it: {gap} ms");
            assert!(speed > 0.0195, "{name}, during it: {speed}");
            let (gap, speed) = between(&run, 4.4, 6.0);
            assert!(gap < 12.0, "{name}, after it: {gap} ms");
            assert!(speed > 0.98, "{name}, after it: {speed}");
        }
    }

    #[test]
    fn a_hiccup_only_costs_its_time() {
        // Stopped for 50 ms, then as before.
        let hiccup = |t: f64| if (1.0..1.05).contains(&t) { 1e-6 } else { 1.5 };
        let run = simulate(1.0, &[(|_| 2.0, 0.0), (hiccup, 0.002)], true, 3.0);
        let end = run[run.len() - 1].2;
        assert!(end > 2.75, "{end} s in 3 s");
        let (gap, speed) = between(&run, 1.6, 3.0);
        assert!(gap < 12.0 && speed > 0.99, "{gap} ms, {speed}");
    }

    #[test]
    fn a_set_speed_everyone_can_keep_is_left_alone() {
        let nodes = |behind| {
            let known = |ms| Some(Duration::from_millis(ms));
            [(known(0), f64::INFINITY), (known(behind), 0.9)].into_iter()
        };
        assert_eq!(steer(1.0, 1.0, nodes(9)), None);
        let slower = steer(1.0, 1.0, nodes(20)).unwrap();
        assert_eq!(slower.speed, 0.9);
        assert_eq!(slower.back, SimDuration::from_micros(17_300));
        // A report from before the last move says nothing about how far behind the node is.
        let old = [(None, 0.9)];
        assert_eq!(steer(1.0, 0.9, old.into_iter()), None);
    }
}
