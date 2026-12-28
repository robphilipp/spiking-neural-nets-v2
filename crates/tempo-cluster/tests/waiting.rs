//! How long the nodes wait for the network between them, apart from waiting for each other.

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use tempo_cluster::{MemoryNetwork, StrictLink, Transport};
use tempo_runtime::cluster::{Link, WindowDecision, WindowReport};
use tempo_runtime::{SimDuration, SimTime};
use tempo_testkit::models::lif::LifMsg;

const ROUNDS: u32 = 20;

/// Hands frames on `delay` after they were sent.
struct Slow(std::sync::mpsc::Sender<(Instant, u32, Vec<u8>)>);

impl Slow {
    fn new(inner: Arc<dyn Transport>, delay: Duration) -> Arc<Self> {
        let (tx, rx) = channel::<(Instant, u32, Vec<u8>)>();
        std::thread::spawn(move || {
            for (sent, to, frame) in rx {
                std::thread::sleep((sent + delay).saturating_duration_since(Instant::now()));
                inner.send(to, frame);
            }
        });
        Arc::new(Self(tx))
    }
}

impl Transport for Slow {
    fn send(&self, to: u32, frame: Vec<u8>) {
        let _ = self.0.send((Instant::now(), to, frame));
    }
}

/// Two nodes that work this long in each round, over a network that takes `delay` each way: how long the coordinator
/// says they waited for the network, per round.
fn network(work: [Duration; 2], delay: Duration) -> Duration {
    let memory = MemoryNetwork::new(2);
    let links: Vec<StrictLink<LifMsg>> = (0..2).map(|n| StrictLink::new(n, 2, 1, Vec::new())).collect();
    for (n, link) in links.iter().enumerate() {
        link.attach(Slow::new(memory.transport(n as u32, link.sink()), delay));
    }
    std::thread::scope(|s| {
        for (link, work) in links.iter().zip(work) {
            s.spawn(move || {
                let report = WindowReport {
                    next: SimTime::ZERO,
                    lookahead: SimDuration::from_millis(1),
                    stop: false,
                };
                let go = |r: WindowReport| WindowDecision {
                    start: r.next,
                    end: r.next + r.lookahead,
                    lookahead: r.lookahead,
                    stop: false,
                };
                for _ in 0..=ROUNDS {
                    std::thread::sleep(work);
                    link.decide(report, &go, &mut || {});
                }
            });
        }
    });
    assert_eq!(links[1].stats().network, Duration::ZERO, "only the coordinator knows");
    links[0].stats().network / ROUNDS
}

#[test]
fn waiting_for_the_network_is_told_from_waiting_for_a_slower_node() {
    let ms = Duration::from_millis;
    // Whichever node is slower: the other waits for it, and only a little of that is the network.
    for work in [[ms(0), ms(20)], [ms(20), ms(0)]] {
        let waited = network(work, Duration::ZERO);
        assert!(waited < ms(5), "{work:?}: {waited:?}");
    }
    // The slower node's report takes 5 ms to get there, and the reply as long.
    for (work, least) in [
        ([ms(0), ms(20)], ms(10)),
        ([ms(5), ms(5)], ms(10)),
        ([ms(20), ms(0)], ms(0)),
    ] {
        let waited = network(work, ms(5));
        // (The first round may have started later on one.)
        assert!(least < waited + ms(2) && waited < least + ms(6), "{work:?}: {waited:?}");
    }
}
