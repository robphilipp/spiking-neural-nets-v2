//! A replicated actor has a copy on every node, and together they do what one actor does in a single process.

use std::sync::Arc;

use rand::RngExt;
use serde::{Deserialize, Serialize};
use tempo_cluster::{MemoryNetwork, StrictLink};
use tempo_runtime::{Actor, ActorId, Ctx, NodePlacement, Partition, Runtime, RuntimeConfig, SimDuration, SimTime};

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

/// What was emitted (when, by whom, what), and how many events went to other nodes.
type Outcome = (Vec<(SimTime, ActorId, u64)>, u64);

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
    let events = rt.take_events().into_iter().map(|e| (e.at, e.src, e.event)).collect();
    let stats = rt.stats();
    assert_eq!(stats.lookahead_violations + stats.late_remote, 0);
    (events, stats.node_sends)
}

#[test]
fn copies_on_every_node_do_what_one_source_does() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(60),
        "copies_on_every_node_do_what_one_source_does",
        || {
            let (mut alone, _) = run(2, None);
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
            let mut together = Vec::new();
            for (events, node_sends) in outcomes {
                assert_eq!(node_sends, 0, "nothing the sources send crosses between nodes");
                together.extend(events);
            }
            together.sort_unstable();
            assert_eq!(together, alone);
        },
    );
}
