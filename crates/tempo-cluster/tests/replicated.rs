//! A replicated actor has a copy on every node, and together they do what one actor does in a single process.

use std::sync::Arc;

use rand::RngExt;
use serde::{Deserialize, Serialize};
use tempo_cluster::{MemoryNetwork, StrictLink};
use tempo_runtime::{
    Actor, ActorId, Ctx, GroupId, NodePlacement, Partition, Runtime, RuntimeConfig, SimDuration, SimTime,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Msg {
    Tick,
    Hit(u64),
}

/// Sends a random number to a random target every 100 µs, and emits each.
struct Source {
    targets: Vec<ActorId>,
}

impl Actor<Msg, u64> for Source {
    fn on_start(&mut self, ctx: &mut Ctx<'_, Msg, u64>) {
        ctx.schedule_self(SimDuration::from_micros(100), Msg::Tick);
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, _: ActorId, _: Msg) {
        let target = self.targets[ctx.rng().random_range(0..self.targets.len())];
        let value = ctx.rng().random::<u64>();
        ctx.send_after(target, SimDuration::from_millis(1), Msg::Hit(value));
        ctx.emit(value);
        ctx.schedule_self(SimDuration::from_micros(100), Msg::Tick);
    }
}

/// Emits what it gets.
struct Target;

impl Actor<Msg, u64> for Target {
    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, _: ActorId, msg: Msg) {
        if let Msg::Hit(value) = msg {
            ctx.emit(value);
        }
    }
}

const PARTITIONS: u32 = 12;

/// What was emitted (when, by whom, what), how many events went to other nodes, and how many each partition of the node
/// handled in the last run.
type Outcome = (Vec<(SimTime, ActorId, u64)>, u64, Vec<u64>);

fn run(shards: usize, cluster: Option<(NodePlacement, StrictLink<Msg>)>) -> Outcome {
    let (placement, link) = cluster.unzip();
    let mut rt: Runtime<Msg, u64> = Runtime::new(RuntimeConfig {
        seed: 5,
        shards,
        partitions: PARTITIONS,
        min_remote_delay: Some(SimDuration::from_millis(1)),
        cluster: placement,
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let targets: Vec<ActorId> = (0..PARTITIONS).map(|p| rt.spawn_in(Partition(p), Target)).collect();
    // Two sources, whose partitions belong to different nodes or shards.
    for _ in 0..2 {
        let source = rt.spawn_replicated(Source {
            targets: targets.clone(),
        });
        assert!(rt.is_local(source), "every node has a copy");
    }
    if let Some(link) = link {
        rt.set_link(Arc::new(link));
    }
    // (Two runs: the copies stay the same between them.)
    for end in [20, 50] {
        rt.run_until(SimTime::from_start(SimDuration::from_millis(end)));
    }
    let events: Vec<_> = rt.take_events().into_iter().map(|e| (e.at, e.src, e.event)).collect();
    let stats = rt.stats();
    assert_eq!(stats.lookahead_violations + stats.late_remote, 0);
    let handled = rt.activity().read().events;
    // Each target's own events, in the last run: the sources' aren't any partition's.
    let last = SimTime::from_start(SimDuration::from_millis(20));
    let hits = |&&target: &&ActorId| {
        events
            .iter()
            .filter(|(at, src, _)| *src == target && *at >= last)
            .count() as u64
    };
    let here = targets.iter().filter(|&&t| rt.is_local(t));
    assert_eq!(handled, here.map(|t| hits(&t)).collect::<Vec<_>>());
    (events, stats.node_sends, handled)
}

#[test]
fn copies_on_every_node_do_what_one_source_does() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "copies_on_every_node_do_what_one_source_does",
        || {
            let (mut alone, _, handled) = run(2, None);
            assert!(
                handled.len() == PARTITIONS as usize && !handled.contains(&0),
                "{handled:?}"
            );
            alone.sort_unstable();
            assert!(alone.len() > 1900, "{} events", alone.len());

            let shards = vec![2, 1, 3];
            let net = MemoryNetwork::new(3);
            let outcomes: Vec<Outcome> = std::thread::scope(|s| {
                let handles: Vec<_> = (0..3u32)
                    .map(|node| {
                        let (net, shards) = (Arc::clone(&net), shards.clone());
                        s.spawn(move || {
                            let here = shards[node as usize];
                            let link = StrictLink::new(node, 3, here, Vec::new());
                            link.attach(net.transport(node, link.sink()));
                            let placement = NodePlacement {
                                node,
                                shards_per_node: shards,
                                partitions_per_node: Vec::new(),
                            };
                            run(here, Some((placement, link)))
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let (mut together, mut by_node) = (Vec::new(), Vec::new());
            for (events, node_sends, handled) in outcomes {
                assert_eq!(node_sends, 0, "nothing the sources send crosses between nodes");
                together.extend(events);
                by_node.extend(handled);
            }
            together.sort_unstable();
            assert_eq!(together, alone);
            assert_eq!(
                by_node, handled,
                "the nodes' partitions, one after the other, handled what they do alone"
            );
        },
    );
}

/// Multicasts a random number to the listener's group at random times.
struct Caller {
    group: GroupId,
}

impl Actor<Msg, u64> for Caller {
    fn on_start(&mut self, ctx: &mut Ctx<'_, Msg, u64>) {
        ctx.schedule_self(SimDuration::from_micros(10), Msg::Tick);
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, _: ActorId, msg: Msg) {
        match msg {
            Msg::Tick => {
                let value = ctx.rng().random::<u64>();
                ctx.multicast(self.group, SimDuration::from_millis(2), Msg::Hit(value));
                let next = SimDuration::from_micros(ctx.rng().random_range(50..400));
                ctx.schedule_self(next, Msg::Tick);
            }
            // What the listener makes of it all.
            Msg::Hit(value) => ctx.emit(value),
        }
    }
}

/// Has a copy on every node: keeps a number that depends on everything it got, in order, and tells the callers every ms.
struct Listener {
    heard: u64,
    callers: Vec<ActorId>,
}

impl Actor<Msg, u64> for Listener {
    fn on_start(&mut self, ctx: &mut Ctx<'_, Msg, u64>) {
        ctx.schedule_self(SimDuration::from_millis(1), Msg::Tick);
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, from: ActorId, msg: Msg) {
        match msg {
            Msg::Hit(value) => {
                let at = ctx.now().since_start().as_nanos();
                self.heard = self.heard.wrapping_mul(31).wrapping_add(value ^ at ^ from.raw());
            }
            Msg::Tick => {
                for &caller in &self.callers {
                    ctx.send_after(caller, SimDuration::from_millis(1), Msg::Hit(self.heard));
                }
                ctx.schedule_self(SimDuration::from_millis(1), Msg::Tick);
            }
        }
    }
}

/// What the callers emitted, in a run with a listener.
fn listen(
    shards: usize,
    node_delay_ms: Option<u64>,
    cluster: Option<(NodePlacement, StrictLink<Msg>)>,
) -> Vec<(SimTime, ActorId, u64)> {
    let (placement, link) = cluster.unzip();
    let mut rt: Runtime<Msg, u64> = Runtime::new(RuntimeConfig {
        seed: 9,
        shards,
        partitions: PARTITIONS,
        min_remote_delay: Some(SimDuration::from_millis(1)),
        min_node_delay: node_delay_ms.map(SimDuration::from_millis),
        cluster: placement,
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    // (The group comes after its callers, whose IDs the listener needs; the first is number 0.)
    let group = GroupId(0);
    let callers: Vec<ActorId> = (0..PARTITIONS)
        .map(|p| rt.spawn_in(Partition(p), Caller { group }))
        .collect();
    let listener = rt.spawn_replicated(Listener { heard: 0, callers });
    assert_eq!(rt.add_group(&[listener]), group);
    if let Some(link) = link {
        rt.set_link(Arc::new(link));
    }
    for end in [20, 50] {
        rt.run_until(SimTime::from_start(SimDuration::from_millis(end)));
    }
    let stats = rt.stats();
    assert_eq!(stats.lookahead_violations + stats.late_remote, 0);
    rt.take_events().into_iter().map(|e| (e.at, e.src, e.event)).collect()
}

#[test]
fn a_multicast_reaches_the_copy_on_every_node() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "a_multicast_reaches_the_copy_on_every_node",
        || {
            let mut alone = listen(1, None, None);
            alone.sort_unstable();
            assert!(alone.len() > 500, "{} events", alone.len());
            let mut sharded = listen(3, None, None);
            sharded.sort_unstable();
            assert_eq!(sharded, alone);

            let shards = vec![2, 1, 3];
            let net = MemoryNetwork::new(3);
            let mut together: Vec<_> = std::thread::scope(|s| {
                let handles: Vec<_> = (0..3u32)
                    .map(|node| {
                        let (net, shards) = (Arc::clone(&net), shards.clone());
                        s.spawn(move || {
                            let here = shards[node as usize];
                            let link = StrictLink::new(node, 3, here, Vec::new());
                            link.attach(net.transport(node, link.sink()));
                            let placement = NodePlacement {
                                node,
                                shards_per_node: shards,
                                partitions_per_node: Vec::new(),
                            };
                            listen(here, Some(2), Some((placement, link)))
                        })
                    })
                    .collect();
                handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
            });
            together.sort_unstable();
            assert_eq!(together, alone);
        },
    );
}
