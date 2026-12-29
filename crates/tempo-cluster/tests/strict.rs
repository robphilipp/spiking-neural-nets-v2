//! A strict cluster run gives exactly the results of a single process.

use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use tempo_cluster::{MemoryNetwork, StrictLink, TcpTransport};
use tempo_runtime::{ActorId, NodePlacement, Runtime, RuntimeConfig, SimDuration, SimTime, TraceEntry};
use tempo_testkit::models::lif::{self, LifEvent, LifMsg};
use tempo_testkit::trace_hash;

fn ms(v: u64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis(v))
}

fn network() -> lif::LifConfig {
    lif::LifConfig {
        neurons: 400,
        synapses_per_neuron: 30,
        input_until: ms(40),
        ..lif::LifConfig::default()
    }
}

fn config(shards: usize, cluster: Option<NodePlacement>) -> RuntimeConfig {
    RuntimeConfig {
        seed: 11,
        trace: true,
        shards,
        min_remote_delay: Some(network().input_delay),
        // (Nodes can differ in this, as in the number of their shards.)
        by_actor: cluster.is_some() && shards != 1,
        cluster,
        ..RuntimeConfig::default()
    }
}

type Outcome = (Vec<TraceEntry>, Vec<(SimTime, ActorId)>, u64);

fn finish(mut rt: Runtime<LifMsg, LifEvent>) -> Outcome {
    let spikes = rt.take_events().into_iter().map(|e| (e.at, e.src)).collect();
    let stats = rt.stats();
    if rt.placement().nodes() > 1 {
        // (A spike crosses to a node once, however many of its synapses are there.)
        assert!(
            stats.node_sends > 300 && stats.node_receives > 300,
            "events should cross nodes: {stats:?}"
        );
    }
    (rt.take_trace(), spikes, stats.lookahead_violations + stats.late_remote)
}

fn single() -> (u64, Vec<(SimTime, ActorId)>) {
    let mut rt = Runtime::new(config(2, None));
    rt.buffer_events();
    lif::build(&mut rt, &network());
    rt.run_until(ms(50));
    let (trace, spikes, violations) = finish(rt);
    assert_eq!(violations, 0);
    (trace_hash(&trace), spikes)
}

/// Every node's trace and spikes, merged.
fn merge(outcomes: Vec<Outcome>) -> (u64, Vec<(SimTime, ActorId)>) {
    let mut trace = Vec::new();
    let mut spikes = Vec::new();
    for (t, s, violations) in outcomes {
        assert_eq!(violations, 0, "late or early events");
        trace.extend(t);
        spikes.extend(s);
    }
    spikes.sort();
    (trace_hash(&trace), spikes)
}

const SHARDS: [usize; 3] = [2, 1, 3];

fn placement(node: u32) -> NodePlacement {
    NodePlacement {
        node,
        shards_per_node: SHARDS.to_vec(),
        partitions_per_node: Vec::new(),
    }
}

/// One node: builds the whole network, keeps its share, runs in step with the others.
fn node(node: u32, link: StrictLink<LifMsg>, steps: &[u64]) -> Outcome {
    node_with(node, link, |rt| {
        for &end in steps {
            rt.run_until(ms(end));
        }
    })
}

fn node_with(node: u32, link: StrictLink<LifMsg>, run: impl FnOnce(&mut Runtime<LifMsg, LifEvent>)) -> Outcome {
    let mut rt = Runtime::new(config(SHARDS[node as usize], Some(placement(node))));
    rt.buffer_events();
    lif::build(&mut rt, &network());
    rt.set_link(Arc::new(link));
    run(&mut rt);
    finish(rt)
}

fn memory_links() -> Vec<StrictLink<LifMsg>> {
    let net = MemoryNetwork::new(SHARDS.len() as u32);
    (0..SHARDS.len() as u32)
        .map(|n| {
            let link = StrictLink::new(n, SHARDS.len() as u32, SHARDS[n as usize], Vec::new());
            link.attach(net.transport(n, link.sink()));
            link
        })
        .collect()
}

fn run_cluster(links: Vec<StrictLink<LifMsg>>, steps: &[u64]) -> (u64, Vec<(SimTime, ActorId)>) {
    let outcomes = std::thread::scope(|s| {
        let handles: Vec<_> = links
            .into_iter()
            .enumerate()
            .map(|(n, link)| s.spawn(move || node(n as u32, link, steps)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    merge(outcomes)
}

#[test]
fn three_nodes_in_memory_match_one_process() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "three_nodes_in_memory_match_one_process",
        || {
            let (hash, spikes) = single();
            assert!(spikes.len() > 100, "the network should be active");
            assert_eq!(run_cluster(memory_links(), &[50]), (hash, spikes.clone()));
            // Several runs in a row (start, stop, start) agree too.
            assert_eq!(run_cluster(memory_links(), &[10, 11, 30, 50]), (hash, spikes));
        },
    )
}

#[test]
fn three_nodes_over_tcp_match_one_process() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "three_nodes_over_tcp_match_one_process",
        || {
            let (hash, spikes) = single();
            let listeners: Vec<TcpListener> = (0..SHARDS.len())
                .map(|_| TcpListener::bind("127.0.0.1:0").unwrap())
                .collect();
            let addresses: Vec<_> = listeners.iter().map(|l| l.local_addr().unwrap()).collect();
            let links: Vec<StrictLink<LifMsg>> = std::thread::scope(|s| {
                let handles: Vec<_> = listeners
                    .iter()
                    .enumerate()
                    .map(|(n, listener)| {
                        let addresses = &addresses;
                        s.spawn(move || {
                            let link = StrictLink::new(n as u32, SHARDS.len() as u32, SHARDS[n], Vec::new());
                            let transport = TcpTransport::connect(
                                n as u32,
                                listener,
                                addresses,
                                42,
                                link.sink(),
                                Duration::from_secs(10),
                            )
                            .unwrap();
                            link.attach(Arc::new(transport));
                            link
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            assert_eq!(run_cluster(links, &[50]), (hash, spikes));
        },
    )
}

#[test]
fn the_coordinators_clock_paces_and_stops_the_whole_cluster() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "the_coordinators_clock_paces_and_stops_the_whole_cluster",
        || {
            let (hash, spikes) = single();
            // The coordinator runs at a quarter of real time; the other nodes are unpaced and follow its decisions.
            let links = memory_links();
            let started = std::time::Instant::now();
            let outcomes: Vec<Outcome> = std::thread::scope(|s| {
                let handles: Vec<_> = links
                    .into_iter()
                    .enumerate()
                    .map(|(n, link)| {
                        s.spawn(move || {
                            node_with(n as u32, link, |rt| {
                                if n == 0 {
                                    rt.clock().set_time_factor(0.25);
                                }
                                rt.run_until(ms(50));
                            })
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let wall = started.elapsed();
            assert!(
                wall >= Duration::from_micros(12_000),
                "paced by the coordinator: {wall:?}"
            );
            assert_eq!(merge(outcomes), (hash, spikes));

            // Stopping the coordinator's clock ends every node's run, at the same simulation time.
            let links = memory_links();
            let nows: Vec<SimTime> = std::thread::scope(|s| {
                let handles: Vec<_> = links
                    .into_iter()
                    .enumerate()
                    .map(|(n, link)| {
                        s.spawn(move || {
                            let mut rt = Runtime::new(config(SHARDS[n], Some(placement(n as u32))));
                            lif::build(&mut rt, &network());
                            rt.set_link(Arc::new(link));
                            if n == 0 {
                                rt.clock().set_time_factor(1.0);
                                let clock = rt.clock();
                                std::thread::spawn(move || {
                                    std::thread::sleep(Duration::from_millis(30));
                                    clock.stop();
                                });
                            }
                            rt.run(); // until stopped
                            rt.now()
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            // (Paced at real time for 30 ms: on a loaded machine the cluster may get through much less than that.)
            assert!(
                nows[0] > SimTime::ZERO && nows[0] < ms(200),
                "stopped after about 30 ms: {:?}",
                nows[0]
            );
            assert!(
                nows.iter().all(|&t| t == nows[0]),
                "every node stopped at the same time: {nows:?}"
            );
        },
    )
}

// ---------- how often the nodes check in with each other ----------

/// Each actor passes what it gets on along its route, a few times.
#[derive(Default)]
struct Relay {
    out: Option<tempo_runtime::RouteId>,
    seen: Vec<(SimTime, u32)>,
}

impl tempo_runtime::Actor<u32, u32> for Relay {
    fn on_message(&mut self, ctx: &mut tempo_runtime::Ctx<'_, u32, u32>, _: ActorId, hops: u32) {
        self.seen.push((ctx.now(), hops));
        if let (Some(route), Some(left)) = (self.out, hops.checked_sub(1)) {
            ctx.fanout(route, left);
        }
    }

    fn on_route_message(
        &mut self,
        ctx: &mut tempo_runtime::Ctx<'_, u32, u32>,
        from: ActorId,
        _: tempo_runtime::EdgeIdx,
        hops: u32,
    ) {
        self.on_message(ctx, from, hops);
    }
}

const RELAYS: u32 = 8;

/// Eight actors, one per partition: each passes messages to the next in 100 µs, and to the one half way around in
/// `far`. On two nodes of two shards the first are mostly within a node (the ring's two ends aren't), the second all
/// between nodes; and, with `added`, from the start of the run one more from the second node to the first, with that
/// delay. Returns what each actor here got, with the check-ins, and early or late messages.
fn relays(
    node: Option<(u32, StrictLink<u32>)>,
    node_delay: SimDuration,
    far: SimDuration,
    added: Option<SimDuration>,
) -> Relayed {
    use tempo_runtime::{EdgeIdx, Jitter, Partition, RouteEdge};
    let link = node.as_ref().map(|(_, link)| link.clone());
    let mut rt: Runtime<u32, u32> = Runtime::new(RuntimeConfig {
        shards: 2,
        partitions: RELAYS,
        min_node_delay: Some(SimDuration::MAX), // (none are sent)
        node_delay,
        cluster: node.as_ref().map(|(node, _)| NodePlacement {
            node: *node,
            shards_per_node: vec![2, 2],
            partitions_per_node: Vec::new(),
        }),
        ..RuntimeConfig::default()
    });
    let ids: Vec<ActorId> = (0..RELAYS)
        .map(|i| rt.spawn_in(Partition(i), Relay::default()))
        .collect();
    let half = RELAYS / 2;
    for i in 0..RELAYS {
        // (Around each half, so nothing short crosses between the nodes.)
        let next = i / half * half + (i + 1) % half;
        let edge = |to: u32, delay| RouteEdge {
            target: ids[to as usize],
            delay,
            edge: EdgeIdx(i),
        };
        let edges = vec![
            edge(next, SimDuration::from_micros(100)),
            edge((i + half) % RELAYS, far),
        ];
        let route = rt.add_route(ids[i as usize], edges, Jitter::None);
        if let Some(actor) = rt.actor_mut::<Relay>(ids[i as usize]) {
            actor.out = Some(route);
        }
    }
    if let Some((_, link)) = node {
        rt.set_link(Arc::new(link));
    }
    if let Some(delay) = added
        && rt.is_local(ids[5])
    {
        // (A command: the run makes the connection.)
        drop(rt.control().change_route(
            tempo_runtime::RouteId(5),
            tempo_runtime::TopologyOp::Connect(RouteEdge {
                target: ids[0],
                delay,
                edge: EdgeIdx(99),
            }),
        ));
    }
    if rt.placement().node == 0 {
        rt.inject(ids[0], ms(1), 9);
        rt.inject(ids[6], ms(2), 9);
    }
    rt.run_until(ms(20));
    let stats = rt.stats();
    Relayed {
        seen: ids
            .iter()
            .map(|&id| rt.actor::<Relay>(id).map(|a| a.seen.clone()).unwrap_or_default())
            .collect(),
        check_ins: link.map_or(0, |l| l.stats().rounds),
        early_or_late: stats.lookahead_violations + stats.late_remote,
        lookahead: (rt.lookahead(), rt.node_lookahead()),
    }
}

struct Relayed {
    seen: Vec<Vec<(SimTime, u32)>>,
    check_ins: u64,
    early_or_late: u64,
    lookahead: (SimDuration, SimDuration),
}

/// The same on two nodes: what every actor got, and how often the nodes checked in.
fn relays_on_two_nodes(
    node_delay: SimDuration,
    far: SimDuration,
    added: Option<SimDuration>,
) -> (Vec<Vec<(SimTime, u32)>>, u64) {
    let net = MemoryNetwork::new(2);
    let outcomes: Vec<Relayed> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..2u32)
            .map(|n| {
                let link = StrictLink::new(n, 2, 2, Vec::new());
                link.attach(net.transport(n, link.sink()));
                s.spawn(move || relays(Some((n, link)), node_delay, far, added))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for o in &outcomes {
        assert_eq!(o.early_or_late, 0);
        assert_eq!(o.lookahead.0, SimDuration::from_micros(100));
    }
    // (Each node knows the edges that come to it.)
    let between = added.map_or(far, |a| a.min(far)).max(node_delay);
    assert_eq!(outcomes.iter().map(|o| o.lookahead.1).min(), Some(between));
    let mut seen = vec![Vec::new(); RELAYS as usize];
    for o in &outcomes {
        for (all, here) in seen.iter_mut().zip(&o.seen) {
            all.extend(here.iter().copied());
        }
    }
    (seen, outcomes[0].check_ins)
}

#[test]
fn nodes_check_in_only_as_often_as_delays_between_them_need() {
    tempo_testkit::with_timeout(
        Duration::from_secs(60),
        "nodes_check_in_only_as_often_as_delays_between_them_need",
        || {
            for (far_us, most) in [(100, 200), (1_000, 25), (2_500, 12)] {
                let far = SimDuration::from_micros(far_us);
                let alone = relays(None, SimDuration::ZERO, far, None);
                assert!(alone.seen.iter().all(|s| s.len() > 20), "every actor gets messages");
                let (seen, check_ins) = relays_on_two_nodes(SimDuration::ZERO, far, None);
                assert_eq!(seen, alone.seen, "{far_us} µs between nodes");
                assert!(check_ins <= most, "{far_us} µs between nodes: {check_ins} check-ins");
            }
        },
    )
}

#[test]
fn a_shortest_delay_between_nodes_lengthens_only_what_crosses() {
    tempo_testkit::with_timeout(
        Duration::from_secs(60),
        "a_shortest_delay_between_nodes_lengthens_only_what_crosses",
        || {
            // Everything half way around crosses: as if those delays had been 2.5 ms all along.
            let floor = SimDuration::from_micros(2_500);
            let alone = relays(None, floor, floor, None);
            let (seen, check_ins) = relays_on_two_nodes(floor, SimDuration::from_micros(300), None);
            assert_eq!(seen, alone.seen);
            assert!(check_ins <= 12, "{check_ins} check-ins");
            // One process has nothing to lengthen; and one shorter than every delay changes nothing.
            let short = SimDuration::from_micros(300);
            assert_ne!(relays(None, floor, short, None).seen, alone.seen);
            assert_eq!(relays_on_two_nodes(short, floor, None).0, alone.seen);
        },
    )
}

#[test]
fn a_connection_made_during_a_run_makes_the_nodes_check_in_more_often() {
    tempo_testkit::with_timeout(
        Duration::from_secs(60),
        "a_connection_made_during_a_run_makes_the_nodes_check_in_more_often",
        || {
            let us = SimDuration::from_micros;
            let (floor, far) = (us(2_500), us(2_500));
            let without = relays(None, SimDuration::ZERO, far, None);
            let alone = relays(None, SimDuration::ZERO, far, Some(us(200)));
            assert_ne!(alone.seen, without.seen);
            let (seen, check_ins) = relays_on_two_nodes(SimDuration::ZERO, far, Some(us(200)));
            assert_eq!(seen, alone.seen);
            assert!(check_ins > 40, "{check_ins} check-ins");
            // With a shortest delay between nodes, it has that one too, and they needn't.
            let alone = relays(None, SimDuration::ZERO, far, Some(floor));
            let (seen, check_ins) = relays_on_two_nodes(floor, far, Some(us(200)));
            assert_eq!(seen, alone.seen);
            assert!(check_ins <= 12, "{check_ins} check-ins");
        },
    )
}
