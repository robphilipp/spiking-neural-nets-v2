//! How long the nodes wait for the network between them, apart from waiting for each other, and that they don't wait forever.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
                let go = |r: WindowReport, _: &mut dyn FnMut()| WindowDecision {
                    start: r.next,
                    end: r.next + r.lookahead,
                    lookahead: r.lookahead,
                    stop: false,
                    save: false,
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

/// Three nodes of a best-effort cluster, without a runtime.
fn nodes() -> Vec<StrictLink<LifMsg>> {
    let memory = MemoryNetwork::new(3);
    let links: Vec<StrictLink<LifMsg>> = (0..3).map(|n| StrictLink::new(n, 3, 1, Vec::new())).collect();
    for (n, link) in links.iter().enumerate() {
        link.set_lockstep(false);
        link.attach(memory.transport(n as u32, link.sink()));
    }
    links
}

fn at(ms: u64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis(ms))
}

fn eventually(what: impl Fn() -> bool) {
    let begun = Instant::now();
    while !what() {
        assert!(begun.elapsed() < Duration::from_secs(10), "it doesn't come to that");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn nodes_meet_and_learn_how_far_the_others_are() {
    let links = nodes();
    // (The first hears from the others before its own run has begun.)
    links[1].begins();
    links[2].begins();
    std::thread::scope(|s| {
        let others: Vec<_> = [(1, 7), (2, 5)]
            .map(|(n, time)| {
                let link = &links[n];
                s.spawn(move || link.meet(at(time)))
            })
            .into();
        std::thread::sleep(Duration::from_millis(20));
        assert!(!links[0].is_called() && others.iter().all(|o| !o.is_finished()));
        links[0].begins();
        assert!(links[0].is_called());
        assert_eq!(links[0].meet(at(6)), Some((at(5), at(7))));
        assert!(others.into_iter().all(|o| o.join().unwrap() == Some((at(5), at(7)))));
    });
    assert!(links.iter().all(|link| !link.is_called()));
}

#[test]
fn nobody_waits_for_a_node_whose_run_is_over() {
    let links = nodes();
    links.iter().for_each(|link| link.begins());
    std::thread::scope(|s| {
        let waits = s.spawn(|| links[0].meet(at(1)));
        eventually(|| links[1].is_called() && links[2].is_called());
        links[2].ends();
        assert_eq!(waits.join().unwrap(), None);
        // The next to come finds out, too, and isn't called again.
        assert_eq!(links[1].meet(at(1)), None);
        assert!(!links[1].is_called());
    });
    // In the next run, they can meet again.
    links.iter().for_each(|link| link.begins());
    assert!(links.iter().all(|link| !link.is_called()));
    std::thread::scope(|s| {
        for link in &links {
            s.spawn(move || assert_eq!(link.meet(at(2)), Some((at(2), at(2)))));
        }
    });
}

/// Loses everything while it's cut off, as if the node had lost its power.
struct Cable {
    inner: Arc<dyn Transport>,
    cut: Arc<AtomicBool>,
}

impl Transport for Cable {
    fn send(&self, to: u32, frame: Vec<u8>) {
        if !self.cut.load(Ordering::Relaxed) {
            self.inner.send(to, frame);
        }
    }
}

const SILENCE: Duration = Duration::from_millis(300);

/// Three nodes in lockstep that count one as lost after [`SILENCE`], and what cuts the last one off.
fn watched() -> (Vec<StrictLink<LifMsg>>, Arc<AtomicBool>) {
    let memory = MemoryNetwork::new(3);
    let links: Vec<StrictLink<LifMsg>> = (0..3).map(|n| StrictLink::new(n, 3, 1, Vec::new())).collect();
    let cut = Arc::new(AtomicBool::new(false));
    for (n, link) in links.iter().enumerate() {
        link.set_silence(SILENCE);
        link.attach(Arc::new(Cable {
            inner: memory.transport(n as u32, link.sink()),
            cut: if n == 2 { Arc::clone(&cut) } else { Arc::default() },
        }));
    }
    links[0].watch(true);
    (links, cut)
}

/// The coordinator asks for a window, and the other two don't answer. Whether there is one.
fn waits_for_a_window(link: &StrictLink<LifMsg>) -> bool {
    let report = WindowReport {
        next: SimTime::ZERO,
        lookahead: SimDuration::from_millis(1),
        stop: false,
    };
    !link
        .decide(report, &|_, _| unreachable!("the others say nothing"), &mut || {})
        .stop
}

#[test]
fn a_node_that_falls_silent_is_lost_and_a_busy_one_is_not() {
    let (links, cut) = watched();
    let windows = std::thread::spawn({
        let link = links[0].clone();
        move || waits_for_a_window(&link)
    });
    // They are busy, for much longer than a silence can be.
    std::thread::sleep(3 * SILENCE);
    assert!(links.iter().all(|link| link.failure().is_none()) && !windows.is_finished());
    cut.store(true, Ordering::Relaxed);
    let begun = Instant::now();
    eventually(|| links[..2].iter().all(|link| link.failure().is_some()));
    assert!(begun.elapsed() > SILENCE / 2 && !windows.join().unwrap());
    for link in &links[..2] {
        assert_eq!(link.lost(), Some(2));
        assert_eq!(link.failure().unwrap(), "nothing has been heard of node 2 for 0.3 s");
    }
}

#[test]
fn nobody_is_lost_while_nobody_watches() {
    let (links, cut) = watched();
    links[0].watch(false);
    cut.store(true, Ordering::Relaxed);
    std::thread::sleep(3 * SILENCE);
    cut.store(false, Ordering::Relaxed);
    // It's back in time: only what it says from now on counts.
    links[0].watch(true);
    std::thread::sleep(2 * SILENCE);
    assert!(links.iter().all(|link| link.failure().is_none()));
}

#[test]
fn a_node_that_gives_up_ends_the_run_everywhere() {
    let (links, _) = watched();
    links[1].give_up("no memory left".into());
    for link in &links {
        assert_eq!((link.failure().as_deref(), link.lost()), (Some("no memory left"), None));
    }
}
