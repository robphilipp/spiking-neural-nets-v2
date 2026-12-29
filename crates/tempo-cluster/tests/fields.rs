//! Field updates and injected input reach actors on other nodes.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tempo_cluster::{MemoryNetwork, StrictLink, field_codec};
use tempo_runtime::{
    Actor, ActorId, Ctx, Field, NodePlacement, Partition, Runtime, RuntimeConfig, SimDuration, SimTime,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Msg {
    Write(u32),
    Read,
}

/// The sum of everything written.
#[derive(Clone, Default)]
struct Total(u32);

impl Field for Total {
    type Update = u32;
    fn apply(&mut self, _: SimTime, v: u32) {
        self.0 += v;
    }
}

struct Writer;
impl Actor<Msg, u32> for Writer {
    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u32>, _: ActorId, msg: Msg) {
        if let Msg::Write(v) = msg {
            ctx.update_field::<Total>(SimDuration::from_millis(1), v);
        }
    }
}

struct Reader;
impl Actor<Msg, u32> for Reader {
    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u32>, _: ActorId, _: Msg) {
        let total = ctx.field::<Total>().map_or(0, |t| t.0);
        ctx.emit(total);
    }
}

fn ms(v: u64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis(v))
}

#[test]
fn field_updates_and_injections_cross_nodes() {
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "field_updates_and_injections_cross_nodes",
        || {
            let net = MemoryNetwork::new(2);
            let results: Vec<Vec<(SimTime, u32)>> = std::thread::scope(|s| {
                let handles: Vec<_> = (0..2u32)
                    .map(|node| {
                        let net = Arc::clone(&net);
                        s.spawn(move || {
                            let mut rt: Runtime<Msg, u32> = Runtime::new(RuntimeConfig {
                                shards: 1,
                                partitions: 4,
                                min_remote_delay: Some(SimDuration::from_millis(1)),
                                cluster: Some(NodePlacement {
                                    node,
                                    shards_per_node: vec![1, 1],
                                    partitions_per_node: Vec::new(),
                                }),
                                ..RuntimeConfig::default()
                            });
                            rt.buffer_events();
                            rt.add_field(Total::default());
                            let writer = rt.spawn_in(Partition(0), Writer); // node 0
                            let reader = rt.spawn_in(Partition(3), Reader); // node 1
                            assert_eq!((rt.node_of(writer), rt.node_of(reader)), (Some(0), Some(1)));
                            let link = StrictLink::new(node, 2, 1, vec![field_codec::<Total>()]);
                            link.attach(net.transport(node, link.sink()));
                            rt.set_link(Arc::new(link));
                            if node == 0 {
                                // Only the coordinator injects; the reader's input crosses to node 1.
                                rt.inject(writer, ms(1), Msg::Write(7));
                                rt.inject(reader, ms(5), Msg::Read);
                            }
                            rt.run_until(ms(10));
                            // And while running: a live injection for an actor on the other node.
                            if node == 0 {
                                let control = rt.control();
                                let clock = rt.clock();
                                // Slow at first: on a busy machine they'd be late otherwise.
                                rt.clock().set_time_factor(100.0);
                                std::thread::spawn(move || {
                                    drop(control.inject(writer, ms(12), Msg::Write(5)));
                                    drop(control.inject(reader, ms(15), Msg::Read));
                                    std::thread::sleep(std::time::Duration::from_millis(100));
                                    clock.set_time_factor(1.0);
                                    std::thread::sleep(std::time::Duration::from_millis(50));
                                    clock.stop();
                                });
                            }
                            rt.run();
                            rt.take_events().into_iter().map(|e| (e.at, e.event)).collect()
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            assert_eq!(results[0], []);
            assert_eq!(results[1], [(ms(5), 7), (ms(15), 12)]);
        },
    )
}

#[test]
fn a_shortest_delay_between_nodes_holds_for_field_updates_and_messages() {
    /// Writes to the field, and tells the reader to read, both 1 ms later.
    struct Teller(ActorId);
    impl Actor<Msg, u32> for Teller {
        fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u32>, _: ActorId, msg: Msg) {
            if let Msg::Write(v) = msg {
                ctx.update_field::<Total>(SimDuration::from_millis(1), v);
                ctx.send_after(self.0, SimDuration::from_millis(1), Msg::Read);
            }
        }
    }
    let run = |node: u32, net: Arc<MemoryNetwork>, node_delay: SimDuration| {
        let mut rt: Runtime<Msg, u32> = Runtime::new(RuntimeConfig {
            shards: 1,
            partitions: 4,
            min_remote_delay: Some(SimDuration::from_millis(1)),
            node_delay,
            cluster: Some(NodePlacement {
                node,
                shards_per_node: vec![1, 1],
                partitions_per_node: Vec::new(),
            }),
            ..RuntimeConfig::default()
        });
        rt.buffer_events();
        rt.add_field(Total::default());
        let here = rt.spawn_in(Partition(0), Reader);
        let there = rt.spawn_in(Partition(3), Reader);
        let teller = rt.spawn_in(Partition(1), Teller(there));
        let link = StrictLink::new(node, 2, 1, vec![field_codec::<Total>()]);
        link.attach(net.transport(node, link.sink()));
        rt.set_link(Arc::new(link));
        if node == 0 {
            rt.inject(teller, ms(1), Msg::Write(7));
            for at in [3, 5] {
                rt.inject(here, ms(at), Msg::Read);
                rt.inject(there, ms(at), Msg::Read);
            }
        }
        rt.run_until(ms(10));
        assert_eq!(rt.stats().lookahead_violations + rt.stats().late_remote, 0);
        rt.take_events()
            .into_iter()
            .map(|e| (e.at, e.event))
            .collect::<Vec<_>>()
    };
    let results = move |node_delay: SimDuration| {
        let net = MemoryNetwork::new(2);
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..2u32)
                .map(|node| {
                    let net = Arc::clone(&net);
                    s.spawn(move || run(node, net, node_delay))
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
        })
    };
    tempo_testkit::with_timeout(
        std::time::Duration::from_secs(120),
        "a_shortest_delay_between_nodes_holds_for_field_updates_and_messages",
        move || {
            let exact = results(SimDuration::ZERO);
            assert_eq!(exact[0], [(ms(3), 7), (ms(5), 7)]);
            assert_eq!(exact[1], [(ms(2), 7), (ms(3), 7), (ms(5), 7)]);
            // 3 ms to the other node, instead of 1; nothing changes within one.
            let longer = results(SimDuration::from_millis(3));
            assert_eq!(longer[0], exact[0]);
            assert_eq!(longer[1], [(ms(3), 0), (ms(4), 7), (ms(5), 7)]);
        },
    );
}
