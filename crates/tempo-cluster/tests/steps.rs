//! Actors computed together, in equal steps of time, on several nodes ([`Runtime::run_in_steps`]).

use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, SystemTime};

use tempo_cluster::{MemoryNetwork, StrictLink};
use tempo_runtime::{
    ActorId, ClockSchedule, Emitted, NodePlacement, Runtime, RuntimeConfig, SimDuration, SimTime, Stats,
};
use tempo_testkit::models::together::{self, Cell, Event, Msg, STEP};
use tempo_testkit::with_timeout;

const SHARDS: [usize; 3] = [2, 1, 3];
const LIMIT: Duration = Duration::from_secs(120);

fn ms(v: u64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis(v))
}

fn network(shards: usize, cluster: Option<NodePlacement>, node_delay: SimDuration) -> Runtime<Msg, Event> {
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 3,
        shards,
        partitions: 12,
        by_actor: true,
        min_remote_delay: Some(together::INPUT_DELAY),
        // (Every node has its own copy of the sources.)
        min_node_delay: Some(SimDuration::MAX),
        node_delay,
        cluster,
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    rt
}

fn alone(until: SimTime) -> Vec<Emitted<Event>> {
    let mut rt = network(2, None, SimDuration::ZERO);
    together::build(&mut rt);
    rt.run_until(until);
    rt.take_events()
}

/// What `run` does with each of three nodes, and everything they emitted, in order.
fn on_nodes(
    lockstep: bool,
    node_delay: SimDuration,
    run: impl Fn(u32, &mut Runtime<Msg, Event>, &[ActorId]) + Sync,
) -> (Vec<Emitted<Event>>, Vec<Stats>) {
    let nodes = SHARDS.len() as u32;
    let net = MemoryNetwork::new(nodes);
    let links: Vec<StrictLink<Msg>> = (0..nodes)
        .map(|n| {
            let link = StrictLink::new(n, nodes, SHARDS[n as usize], Vec::new());
            link.attach(net.transport(n, link.sink()));
            link.set_lockstep(lockstep);
            link
        })
        .collect();
    let run = &run;
    let (events, stats): (Vec<_>, Vec<_>) = std::thread::scope(|s| {
        let each = |(node, link): (u32, StrictLink<Msg>)| {
            s.spawn(move || {
                let placement = NodePlacement {
                    node,
                    shards_per_node: SHARDS.to_vec(),
                    partitions_per_node: Vec::new(),
                };
                let mut rt = network(SHARDS[node as usize], Some(placement), node_delay);
                let cells = together::build(&mut rt);
                assert!(cells.iter().any(|&c| rt.actor::<Cell>(c).is_some()));
                rt.set_link(Arc::new(link));
                run(node, &mut rt, &cells);
                (rt.take_events(), rt.stats())
            })
        };
        let handles: Vec<_> = (0..).zip(links).map(each).collect();
        handles.into_iter().map(|h| h.join().unwrap()).unzip()
    });
    let mut events = events.concat();
    events.sort_by_key(|e| (e.at, e.src));
    (events, stats)
}

#[test]
fn nodes_do_what_one_process_does() {
    with_timeout(LIMIT, "nodes_do_what_one_process_does", || {
        let one = alone(ms(300));
        assert!(one.len() > 400, "{} events", one.len());
        let (all, stats) = on_nodes(true, SimDuration::ZERO, |_, rt, _| {
            rt.run_until(ms(300));
        });
        assert_eq!(all, one);
        for stats in stats {
            assert!(stats.node_sends > 100, "{stats:?}");
            assert_eq!(stats.lookahead_violations + stats.late_remote, 0, "{stats:?}");
        }
        // Several runs in a row do too, also if they are paced, or end within a step: that is finished then.
        let (all, _) = on_nodes(true, SimDuration::ZERO, |node, rt, _| {
            rt.run_until(ms(70));
            rt.run_until(SimTime::from_nanos(70_123_456));
            assert_eq!(rt.now(), SimTime::from_nanos(70_200_000));
            if node == 0 {
                rt.clock().set_time_factor(0.4);
            }
            rt.run_until(ms(170));
            if node == 0 {
                rt.clock().set_as_fast_as_possible();
            }
            rt.run_until(ms(300));
        });
        assert_eq!(all, one);
    });
}

#[test]
fn a_longer_delay_between_nodes_needs_fewer_check_ins_and_repeats() {
    with_timeout(
        LIMIT,
        "a_longer_delay_between_nodes_needs_fewer_check_ins_and_repeats",
        || {
            // (Not a whole number of steps: the nodes check in every 4.3 ms.)
            let delay = SimDuration::from_micros(4_350);
            let run = || {
                on_nodes(true, delay, |_, rt, _| {
                    rt.run_until(ms(200));
                })
                .0
            };
            let once = run();
            assert!(once.len() > 200, "{} events", once.len());
            assert!(once.iter().all(|e| e.at.as_nanos().is_multiple_of(STEP.as_nanos())));
            assert_eq!(run(), once);
        },
    );
}

#[test]
fn signals_that_come_late_arrive_all_the_same() {
    with_timeout(LIMIT, "signals_that_come_late_arrive_all_the_same", || {
        // Ten times as fast as real time, signals have 70 µs to get to the other nodes: some are late.
        let schedule = ClockSchedule::Running {
            anchor_wall: SystemTime::now() + Duration::from_millis(200),
            anchor_sim: SimTime::ZERO,
            time_factor: 0.1,
        };
        let nodes = SHARDS.len();
        let all_there = Barrier::new(nodes);
        let counts = Mutex::new([(0, 0); 2]);
        let (events, stats) = on_nodes(false, SimDuration::ZERO, |_, rt, cells| {
            rt.clock().follow(schedule);
            for (end, counts_at) in [(300, 0), (320, 1)] {
                rt.run_until(ms(end));
                assert_eq!(rt.now(), ms(end));
                for cell in cells.iter().filter_map(|&c| rt.actor::<Cell>(c)) {
                    let counts = &mut counts.lock().unwrap()[counts_at];
                    counts.0 += cell.fired;
                    counts.1 += cell.signals;
                }
                // (Until the others are done, too, they send this node more.)
                all_there.wait();
            }
        });
        // Each cell has four receivers, and no signal takes 20 ms.
        let [(before, _), (after, arrived)] = *counts.lock().unwrap();
        assert!(before > 500, "{before}");
        assert!(
            (4 * before..=4 * after).contains(&arrived),
            "{arrived} signals of {before} to {after} cells"
        );
        assert!(events.iter().all(|e| e.at.as_nanos().is_multiple_of(STEP.as_nanos())));
        assert!(stats.iter().any(|s| s.late_remote > 0), "{stats:?}");
    });
}
