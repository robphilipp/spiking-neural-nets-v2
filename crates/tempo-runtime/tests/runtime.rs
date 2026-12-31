//! Behavioral tests for the single-threaded runtime.

use std::collections::HashMap;

use rand::{RngExt, SeedableRng};
use tempo_runtime::{
    Actor, ActorId, Ctx, DeliveryKind, EdgeIdx, EdgesOnto, NodePlacement, NumberedEdge, Partition, QueueKind,
    RouteEdge, Runtime, RuntimeConfig, SimDuration, SimTime, Timer, TimerToken,
};

fn config(queue: QueueKind) -> RuntimeConfig {
    RuntimeConfig {
        seed: 7,
        queue,
        trace: true,
        ..RuntimeConfig::default()
    }
}

const QUEUES: [QueueKind; 2] = [
    QueueKind::Heap,
    QueueKind::Wheel {
        bucket: SimDuration::MICROSECOND,
    },
];

/// Records `(now, from, message)` for everything it receives.
#[derive(Default)]
struct Recorder {
    seen: Vec<(SimTime, ActorId, u64)>,
    routed: Vec<(SimTime, EdgeIdx, u64)>,
}

impl Actor<u64, ()> for Recorder {
    fn on_message(&mut self, ctx: &mut Ctx<'_, u64, ()>, from: ActorId, msg: u64) {
        self.seen.push((ctx.now(), from, msg));
    }
    fn on_route_message(&mut self, ctx: &mut Ctx<'_, u64, ()>, _from: ActorId, edge: EdgeIdx, msg: u64) {
        self.routed.push((ctx.now(), edge, msg));
    }
}

/// On receiving a delay in nanoseconds, sends it to `target` after exactly that delay.
struct Delayer {
    target: ActorId,
}

impl Actor<u64, ()> for Delayer {
    fn on_message(&mut self, ctx: &mut Ctx<'_, u64, ()>, _from: ActorId, delay_ns: u64) {
        ctx.send_after(self.target, SimDuration::from_nanos(delay_ns), delay_ns);
    }
}

#[test]
fn delays_are_delivered_exactly() {
    for queue in QUEUES {
        let mut rt = Runtime::new(config(queue));
        let rec = rt.spawn(Recorder::default());
        let delayer = rt.spawn(Delayer { target: rec });
        // Delays from 1 ns to 1 hour, including the 1 µs and 10 µs synaptic delays v1 couldn't represent.
        let delays: Vec<u64> = [1, 999, 1_000, 10_000, 12_345, 1_000_000, 3_600_000_000_000]
            .into_iter()
            .chain((0..200).map(|i| (i * 7_919_u64).pow(2) % 3_600_000_000_000))
            .collect();
        let sent_at = SimTime::from_nanos(5_000);
        for &d in &delays {
            rt.inject(delayer, sent_at, d);
        }
        rt.run();
        let got = &rt.actor::<Recorder>(rec).unwrap().seen;
        assert_eq!(got.len(), delays.len());
        for &(at, from, d) in got {
            assert_eq!(from, delayer);
            assert_eq!(at, sent_at + SimDuration::from_nanos(d), "{queue:?}");
        }
    }
}

/// Sends `count` numbered messages to `target`, all at the same time.
struct Burst {
    target: ActorId,
    count: u64,
}

impl Actor<u64, ()> for Burst {
    fn on_message(&mut self, ctx: &mut Ctx<'_, u64, ()>, _from: ActorId, base: u64) {
        for i in 0..self.count {
            ctx.send_after(self.target, SimDuration::from_micros(1), base + i);
        }
    }
}

#[test]
fn ties_are_broken_by_sender_then_sequence() {
    for queue in QUEUES {
        let mut rt = Runtime::new(config(queue));
        let rec = rt.spawn(Recorder::default());
        let a = rt.spawn(Burst { target: rec, count: 3 });
        let b = rt.spawn(Burst { target: rec, count: 3 });
        // Trigger b before a: the arrival order must not matter.
        rt.inject(b, SimTime::ZERO, 100);
        rt.inject(a, SimTime::ZERO, 0);
        rt.run();
        let got: Vec<_> = rt.actor::<Recorder>(rec).unwrap().seen.iter().map(|s| s.2).collect();
        assert!(a < b);
        assert_eq!(got, [0, 1, 2, 100, 101, 102], "{queue:?}");
    }
}

struct Spiker;

impl Actor<u64, ()> for Spiker {
    fn on_message(&mut self, ctx: &mut Ctx<'_, u64, ()>, _from: ActorId, msg: u64) {
        ctx.fanout(msg);
    }
}

#[test]
fn fanout_delivers_each_edge_after_its_own_delay_in_the_receivers_edge_order() {
    for queue in QUEUES {
        let mut rt = Runtime::new(config(queue));
        let x = rt.spawn(Recorder::default());
        let y = rt.spawn(Recorder::default());
        let spiker = rt.spawn(Spiker);
        let us = SimDuration::from_micros;
        // Two synapses onto x with the same delay: they arrive in the receiver's edge order (whichever order the
        // route lists them in, and wherever its edges are kept).
        let edges = vec![
            RouteEdge {
                target: x,
                delay: us(20),
                edge: EdgeIdx(5),
            },
            RouteEdge {
                target: y,
                delay: us(10),
                edge: EdgeIdx(0),
            },
            RouteEdge {
                target: x,
                delay: us(20),
                edge: EdgeIdx(3),
            },
        ];
        rt.add_route(spiker, edges);
        rt.inject(spiker, SimTime::ZERO, 42);
        rt.run();
        let t = |us| SimTime::from_start(SimDuration::from_micros(us));
        assert_eq!(rt.actor::<Recorder>(y).unwrap().routed, [(t(10), EdgeIdx(0), 42)]);
        assert_eq!(
            rt.actor::<Recorder>(x).unwrap().routed,
            [(t(20), EdgeIdx(3), 42), (t(20), EdgeIdx(5), 42)]
        );
        assert_eq!(rt.stats().routed_sends, 3);
        assert_eq!(rt.stats().routed_delivered, 3);
    }
}

#[test]
fn adding_edges_to_many_routes_at_once_is_the_same_as_one_route_at_a_time() {
    const ACTORS: u32 = 700;
    let mut rng = tempo_runtime::ActorRng::seed_from_u64(5);
    // From, to, delay; the later ones added in a second go. Several have the same delay, and some routes have none.
    let all: Vec<(u32, u32, u32)> = (0..20_000)
        .map(|_| {
            let from = rng.random_range(0..ACTORS / 2) * 2;
            (from, rng.random_range(0..ACTORS), 1_000 * rng.random_range(100..150))
        })
        .collect();
    let mut incoming = [0; ACTORS as usize];
    let all: Vec<(u32, u32, u32, u32)> = (all.into_iter())
        .map(|(from, to, delay_ns)| {
            incoming[to as usize] += 1;
            (from, to, delay_ns, incoming[to as usize] - 1)
        })
        .collect();
    let (early, late) = all.split_at(15_000);

    // `parts`: how many receivers one part of the edges is for; 0: one route at a time. `apart`: the senders' numbers are so far
    // apart (from the middle on much further).
    let run = |shards: usize, parts: u32, threads: usize, apart: u32| {
        let number = |i: u32| i * apart + if i < ACTORS / 2 { 0 } else { (apart - 1) * 3_000_000 };
        let mut rt: Runtime<u64, ()> = Runtime::new(RuntimeConfig {
            shards,
            trace: false,
            ..config(QUEUES[1])
        });
        let ids: Vec<ActorId> = (0..ACTORS)
            .map(|i| {
                if i % 2 == 0 {
                    rt.spawn(Spiker)
                } else {
                    rt.spawn(Recorder::default())
                }
            })
            .collect();
        let edges = |some: &[(u32, u32, u32, u32)], from: u32| -> Vec<RouteEdge> {
            (some.iter().filter(|e| e.0 == from && e.1 % 2 == 1))
                .map(|&(_, to, delay_ns, edge)| RouteEdge {
                    target: ids[to as usize],
                    delay: SimDuration::from_nanos(u64::from(delay_ns)),
                    edge: EdgeIdx(edge),
                })
                .collect()
        };
        if parts == 0 {
            for i in 0..ACTORS {
                rt.add_route(ids[i as usize], edges(&all, i));
            }
        } else {
            for some in [early, late] {
                let parts: Vec<EdgesOnto> = (0..ACTORS.div_ceil(parts))
                    .map(|p| {
                        let own = p * parts..((p + 1) * parts).min(ACTORS);
                        EdgesOnto {
                            targets: ids[own.start as usize..own.end as usize].to_vec(),
                            edges: (some.iter().filter(|e| own.contains(&e.1) && e.1 % 2 == 1))
                                .map(|&(from, to, delay_ns, edge)| NumberedEdge {
                                    from: number(from),
                                    target: to - own.start,
                                    edge: EdgeIdx(edge),
                                    delay_ns,
                                })
                                .collect(),
                        }
                    })
                    .collect();
                let owners: HashMap<u32, ActorId> = (0..ACTORS).map(|i| (number(i), ids[i as usize])).collect();
                let with_edges = rt.add_edges(number(ACTORS - 1) + 1, |n| owners[&n], parts, threads);
                let expected: Vec<u32> = (0..ACTORS)
                    .filter(|&i| !edges(some, i).is_empty())
                    .map(number)
                    .collect();
                assert_eq!(with_edges, expected);
            }
        }
        for i in (0..ACTORS as usize).step_by(2) {
            rt.inject(ids[i], SimTime::from_nanos(i as u64 * 777), i as u64);
        }
        rt.run();
        let seen: Vec<_> = (1..ACTORS as usize)
            .step_by(2)
            .map(|i| rt.actor::<Recorder>(ids[i]).unwrap().routed.clone())
            .collect();
        (seen, rt.lookahead())
    };
    for shards in [1, 3] {
        let expected = run(shards, 0, 0, 1);
        assert!(expected.0.iter().map(Vec::len).sum::<usize>() > 5_000);
        for (parts, threads, apart) in [
            (1, 4, 1),
            (64, 1, 1),
            (64, 3, 1),
            (ACTORS, 4, 1),
            (64, 3, 100),
            (64, 4, 1_000),
        ] {
            assert!(
                run(shards, parts, threads, apart) == expected,
                "{shards} shards, {parts} receivers in a part, senders {apart} apart"
            );
        }
    }
}

#[test]
#[should_panic(expected = "a replicated actor can't own a route")]
fn an_actor_with_a_copy_on_every_node_has_no_route() {
    let mut rt: Runtime<u64, ()> = Runtime::new(config(QUEUES[1]));
    let copies = rt.spawn_replicated(Spiker);
    rt.add_route(copies, vec![]);
}

#[derive(Clone)]
enum TickMsg {
    Arm(u64),
    Cancel,
    Tick(TimerToken),
}

/// A re-armable timer: emits the time each live tick fires.
#[derive(Default)]
struct Ticker {
    timer: Timer,
}

impl Actor<TickMsg, SimTime> for Ticker {
    fn on_message(&mut self, ctx: &mut Ctx<'_, TickMsg, SimTime>, _from: ActorId, msg: TickMsg) {
        match msg {
            TickMsg::Arm(delay_us) => {
                let token = self.timer.arm();
                ctx.schedule_self(SimDuration::from_micros(delay_us), TickMsg::Tick(token));
            }
            TickMsg::Cancel => self.timer.cancel(),
            TickMsg::Tick(token) => {
                if self.timer.fire(token) {
                    ctx.emit(ctx.now());
                }
            }
        }
    }
}

#[test]
fn rearming_and_cancelling_timers_suppresses_stale_ticks() {
    let mut rt = Runtime::new(config(QUEUES[1]));
    rt.buffer_events();
    let t = rt.spawn(Ticker::default());
    let at = |us| SimTime::from_start(SimDuration::from_micros(us));
    rt.inject(t, at(0), TickMsg::Arm(100)); // would fire at 100, but is re-armed...
    rt.inject(t, at(10), TickMsg::Arm(30)); // ...to fire at 40
    rt.inject(t, at(200), TickMsg::Arm(50)); // would fire at 250, but is canceled
    rt.inject(t, at(220), TickMsg::Cancel);
    rt.run();
    let fired: Vec<_> = rt.take_events().into_iter().map(|e| e.event).collect();
    assert_eq!(fired, [at(40)]);
}

/// Emits a few random numbers when poked.
struct Dice;

impl Actor<(), u64> for Dice {
    fn on_message(&mut self, ctx: &mut Ctx<'_, (), u64>, _from: ActorId, _msg: ()) {
        for _ in 0..3 {
            let roll = ctx.rng().random_range(0..1_000_000);
            ctx.emit(roll);
        }
    }
}

fn dice_rolls(seed: u64) -> Vec<(ActorId, u64)> {
    let mut rt = Runtime::new(RuntimeConfig {
        seed,
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let dice: Vec<_> = (0..3).map(|_| rt.spawn(Dice)).collect();
    for &d in &dice {
        rt.inject(d, SimTime::ZERO, ());
    }
    rt.run();
    rt.take_events().into_iter().map(|e| (e.src, e.event)).collect()
}

#[test]
fn random_streams_are_per_actor_and_reproducible() {
    let a = dice_rolls(1);
    assert_eq!(a, dice_rolls(1), "same seed, same numbers");
    assert_ne!(a, dice_rolls(2), "different seed, different numbers");
    // Each actor emits three rolls in a row; compare the first roll of the first two actors.
    assert_ne!(a[0].0, a[3].0);
    assert_ne!(a[0].1, a[3].1, "actors get different streams");
}

/// Sends a greeting to `peer` when it starts.
struct Greeter {
    peer: Option<ActorId>,
}

impl Actor<u64, ()> for Greeter {
    fn on_start(&mut self, ctx: &mut Ctx<'_, u64, ()>) {
        if let Some(peer) = self.peer {
            ctx.send(peer, 1);
        }
    }
    fn on_message(&mut self, _: &mut Ctx<'_, u64, ()>, _: ActorId, _: u64) {}
}

#[test]
fn on_start_runs_before_deliveries_and_after_setup() {
    let mut rt = Runtime::new(config(QUEUES[1]));
    let rec = rt.spawn(Recorder::default());
    let greeter = rt.spawn(Greeter { peer: None });
    // Setup after spawning, before running, is visible to on_start.
    rt.actor_mut::<Greeter>(greeter).unwrap().peer = Some(rec);
    rt.run();
    assert_eq!(rt.actor::<Recorder>(rec).unwrap().seen, [(SimTime::ZERO, greeter, 1)]);
    let trace = rt.take_trace();
    assert_eq!(trace[0].kind, DeliveryKind::Start);
    assert_eq!(trace[1].kind, DeliveryKind::Start);
    assert_eq!(trace[2].kind, DeliveryKind::Message);
    assert_eq!(rt.stats().started, 2);
}

#[test]
fn messages_to_unknown_actors_are_counted_and_dropped() {
    let mut rt: Runtime<u64, ()> = Runtime::new(config(QUEUES[1]));
    rt.spawn(Recorder::default());
    rt.inject(ActorId::from_raw(999), SimTime::ZERO, 1);
    rt.inject(ActorId::from_raw(1 << 40), SimTime::ZERO, 1);
    rt.run();
    assert_eq!(rt.stats().dropped_unknown, 2);
    assert_eq!(rt.stats().delivered, 0);
}

#[test]
fn actor_lookup_checks_the_type() {
    let mut rt: Runtime<u64, ()> = Runtime::new(config(QUEUES[1]));
    let rec = rt.spawn(Recorder::default());
    assert!(rt.actor::<Recorder>(rec).is_some());
    assert!(rt.actor::<Spiker>(rec).is_none());
}

#[test]
fn run_until_stops_at_the_window_end() {
    let mut rt = Runtime::new(config(QUEUES[1]));
    let rec = rt.spawn(Recorder::default());
    let at = |us| SimTime::from_start(SimDuration::from_micros(us));
    rt.inject(rec, at(5), 1);
    rt.inject(rec, at(15), 2);
    assert_eq!(rt.run_until(at(10)), 1);
    assert_eq!(rt.now(), at(10));
    assert_eq!(rt.next_event_time(), Some(at(15)));
    rt.inject(rec, at(10), 3); // still allowed: time 10 hasn't been processed
    assert_eq!(rt.run(), 2);
    let got: Vec<_> = rt.actor::<Recorder>(rec).unwrap().seen.iter().map(|s| s.2).collect();
    assert_eq!(got, [1, 3, 2]);
}

#[test]
#[should_panic(expected = "cannot inject into the past")]
fn injecting_into_processed_time_panics() {
    let mut rt: Runtime<u64, ()> = Runtime::new(config(QUEUES[1]));
    let rec = rt.spawn(Recorder::default());
    rt.run_until(SimTime::from_nanos(100));
    rt.inject(rec, SimTime::from_nanos(50), 1);
}

#[test]
fn actors_that_live_on_another_node_are_only_counted() {
    let node = |node: u32| {
        let mut rt: Runtime<u64, ()> = Runtime::new(RuntimeConfig {
            shards: 1,
            partitions: 4,
            cluster: Some(NodePlacement {
                node,
                shards_per_node: vec![1, 1],
                partitions_per_node: Vec::new(),
            }),
            ..RuntimeConfig::default()
        });
        let mut made = Vec::new();
        let ids: Vec<ActorId> = (0..12)
            .map(|i| {
                rt.spawn_in_with(Partition(i % 4), || {
                    made.push(i);
                    Recorder::default()
                })
            })
            .collect();
        (rt, ids, made)
    };
    let ((one, ids, made), (other, same_ids, others_made)) = (node(0), node(1));
    assert_eq!(ids, same_ids);
    assert_eq!(made, [0, 1, 4, 5, 8, 9], "the first two partitions");
    assert_eq!(others_made, [2, 3, 6, 7, 10, 11]);
    let homes = one.homes();
    for (i, &id) in ids.iter().enumerate() {
        assert_eq!(homes.of(id), Some((i as u32 % 4 / 2, 0)));
        assert_eq!((one.is_local(id), other.is_local(id)), (i % 4 < 2, i % 4 >= 2));
        assert_eq!(homes.node_of(id), Some(i as u32 % 4 / 2));
        assert_eq!(
            [one.partition_of(id), other.partition_of(id)],
            [Some(Partition(i as u32 % 4)); 2]
        );
    }
    assert_eq!((homes.of(ActorId::WORLD), homes.node_of(ActorId::WORLD)), (None, None));
    // One that every node has is on no node, and in no partition, alone.
    let (mut one, mut other) = (one, other);
    let everywhere = one.spawn_replicated(Recorder::default());
    assert_eq!(everywhere, other.spawn_replicated(Recorder::default()));
    for rt in [one, other] {
        let homes = rt.homes();
        assert!(homes.of(everywhere).is_some());
        assert_eq!((homes.node_of(everywhere), rt.partition_of(everywhere)), (None, None));
    }
}

/// Many actors at once get the IDs, random numbers and homes that they get one by one, in more than one block, too.
#[test]
fn many_actors_are_added_at_once() {
    let build = |node: u32, at_once: bool| {
        let mut rt: Runtime<u64, ()> = Runtime::new(RuntimeConfig {
            shards: [2, 1][node as usize],
            partitions: 4,
            cluster: Some(NodePlacement {
                node,
                shards_per_node: vec![2, 1],
                partitions_per_node: vec![3, 1],
            }),
            ..RuntimeConfig::default()
        });
        let mut ids: Vec<ActorId> = Vec::new();
        let mut made = Vec::new();
        for (partition, count) in [(2, 10), (0, 70_000), (3, 140_000), (0, 5), (1, 0), (2, 3)] {
            let mut make = |i: u32| {
                made.push((partition, i));
                Recorder::default()
            };
            if at_once {
                for (first, count) in rt.spawn_many_in(Partition(partition), count, make) {
                    let at =
                        |i: u32| ActorId::from_parts(first.block(), (u32::from(first.index_in_block()) + i) as u16);
                    ids.extend((0..count).map(at));
                }
            } else {
                ids.extend((0..count).map(|i| rt.spawn_in_with(Partition(partition), || make(i))));
            }
        }
        let homes: Vec<_> = ids.iter().map(|&id| rt.home_of(id)).collect();
        (ids, made, homes)
    };
    for node in 0..2 {
        let one_by_one = build(node, false);
        assert_eq!(one_by_one.0.len(), 210_018);
        assert_eq!(one_by_one.1.len(), if node == 0 { 70_018 } else { 140_000 });
        assert!(build(node, true) == one_by_one);
    }
}
