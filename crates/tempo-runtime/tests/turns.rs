//! Running by actor gives the same results as running event by event.

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use rand::RngExt;
use tempo_runtime::{
    Actor, ActorId, Arrival, Ctx, EdgeIdx, Emitted, Field, GroupId, Jitter, Pacing, RouteEdge, RouteId, Runtime,
    RuntimeConfig, SimDuration, SimTime, SpatialBroadcast, Stats, TopologyOp, TraceEntry, Turn,
};

const fn us(n: u64) -> SimDuration {
    SimDuration::from_micros(n)
}

/// The sum of all updates so far, each with its time.
#[derive(Clone, Default)]
struct Tide(u64);

impl Field for Tide {
    type Update = u32;
    fn apply(&mut self, at: SimTime, update: u32) {
        self.0 = self.0.wrapping_mul(31) ^ at.as_nanos() ^ u64::from(update);
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Msg {
    Signal(u32),
    Timer(u32),
    Cast(u32),
}

/// Does a bit of everything, at random, and keeps a running hash of all it sees. (A message leads to a little less than
/// one other.)
struct Busy {
    route: Option<RouteId>,
    all: Vec<ActorId>,
    group: Option<GroupId>,
    seen: u64,
    /// Does this by itself every so often, without a message: next at this time.
    itself: Option<SimTime>,
    timers: u32,
}

const ITSELF: SimDuration = SimDuration::from_nanos(77_777);

impl Busy {
    fn note(&mut self, ctx: &mut Ctx<'_, Msg, u64>, what: u64) {
        let tide = ctx.field::<Tide>().expect("a field").0;
        for x in [ctx.now().as_nanos(), what, tide] {
            self.seen = (self.seen ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
        }
    }

    fn act(&mut self, ctx: &mut Ctx<'_, Msg, u64>, what: u64) {
        self.note(ctx, what);
        let n = ctx.rng().random_range(0..1_000u32);
        match n {
            0..30 => {
                if let Some(route) = self.route {
                    let base = ctx.now() + SimDuration::from_micros(u64::from(n));
                    ctx.fanout_at(route, base, Msg::Signal(n));
                }
            }
            // To itself, also at once, and soon.
            300..500 => ctx.schedule_self(SimDuration::from_nanos(u64::from(n % 7) * 9_000), Msg::Timer(n)),
            500..600 => {
                let to = self.all[ctx.rng().random_range(0..self.all.len())];
                ctx.send_after(to, us(100 + u64::from(n % 3) * 50), Msg::Signal(n));
            }
            600..603 => ctx.update_field::<Tide>(us(100), n),
            603..606 => ctx.multicast(self.group.expect("a group"), us(120), Msg::Cast(n)),
            606..610 => {
                let region = SpatialBroadcast {
                    center: [f64::from(n % 5) * 10.0, 0.0, 0.0],
                    radius: 6.0,
                    base_delay: us(100),
                    speed: 1e6,
                };
                ctx.broadcast_spatial(region, Msg::Cast(n));
            }
            610..700 => ctx.emit(self.seen),
            _ => {}
        }
    }

    fn on_its_own(&mut self, ctx: &mut Ctx<'_, Msg, u64>) {
        self.itself = self.itself.map(|at| at + ITSELF);
        self.note(ctx, 1);
        if let Some(route) = self.route {
            ctx.fanout(route, Msg::Signal(1));
        }
        ctx.emit(self.seen);
    }

    fn wait(&mut self, ctx: &mut Ctx<'_, Msg, u64>) {
        if let Some(at) = self.itself {
            self.timers += 1;
            ctx.schedule_self_apart(at - ctx.now(), self.timers, Msg::Timer(u32::MAX));
        }
    }
}

impl Actor<Msg, u64> for Busy {
    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, from: ActorId, msg: Msg) {
        match msg {
            Msg::Timer(u32::MAX) => {
                self.on_its_own(ctx);
                self.wait(ctx);
            }
            Msg::Signal(n) | Msg::Timer(n) | Msg::Cast(n) => self.act(ctx, from.raw() ^ u64::from(n)),
        }
    }

    fn on_route_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, from: ActorId, edge: EdgeIdx, _msg: Msg) {
        self.act(ctx, from.raw() << 32 ^ u64::from(edge.0));
    }

    fn on_turn(&mut self, turn: &mut Turn<'_, Msg, u64>) {
        loop {
            while let Some(at) = self.itself.filter(|&at| turn.comes_first(at)) {
                turn.go_to(at);
                self.on_its_own(turn.ctx());
            }
            let Some(Arrival { from, edge, msg }) = turn.arrive() else {
                return;
            };
            match edge {
                Some(edge) => self.on_route_message(turn.ctx(), from, edge, msg),
                None if msg == Msg::Timer(u32::MAX) => {} // (from running event by event)
                None => self.on_message(turn.ctx(), from, msg),
            }
        }
    }

    fn restless(&self) -> Option<SimTime> {
        self.itself
    }

    fn on_turns_end(&mut self, ctx: &mut Ctx<'_, Msg, u64>) {
        self.wait(ctx);
    }
}

#[derive(Copy, Clone, Debug)]
struct Case {
    seed: u64,
    shards: usize,
    by_actor: bool,
    /// Some actors do things by themselves.
    restless: bool,
    /// The shortest delay of a connection.
    shortest_us: u64,
    /// Stops after this long and goes on.
    stop_every: SimDuration,
}

#[derive(Debug, PartialEq)]
struct Outcome {
    trace: Vec<TraceEntry>,
    events: Vec<Emitted<u64>>,
    seen: Vec<u64>,
}

const HALF: SimTime = SimTime::from_nanos(10_000_000);
const END: SimTime = SimTime::from_nanos(20_000_000);

fn run(case: Case) -> (Outcome, Stats) {
    let mut rt: Runtime<Msg, u64> = Runtime::new(RuntimeConfig {
        seed: case.seed,
        shards: case.shards,
        by_actor: case.by_actor,
        min_remote_delay: Some(us(100)),
        trace: true,
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    rt.add_field(Tide::default());
    let mut rng: tempo_runtime::ActorRng = rand_core::SeedableRng::seed_from_u64(case.seed);
    let ids: Vec<ActorId> = (0..60)
        .map(|i| {
            rt.spawn(Busy {
                route: None,
                all: Vec::new(),
                group: None,
                seen: 0,
                itself: None,
                timers: i,
            })
        })
        .collect();
    let group = rt.add_group(&ids[3..12]);
    let mut routes = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        rt.set_position(id, [i as f64, 0.0, 0.0]);
        let edges: Vec<RouteEdge> = (0..12)
            .map(|k| RouteEdge {
                target: ids[rng.random_range(0..ids.len())],
                // (Many alike, for ties.)
                delay: us(case.shortest_us + 25 * rng.random_range(0..=(200 / 25))),
                edge: EdgeIdx(k),
            })
            .collect();
        routes.push(edges.iter().map(|e| (e.target, e.edge)).collect::<Vec<_>>());
        let jitter = if i % 3 == 0 && case.shortest_us > 100 {
            Jitter::Uniform { half_width: us(20) }
        } else {
            Jitter::None
        };
        let route = rt.add_route(id, edges, jitter);
        let actor = rt.actor_mut::<Busy>(id).expect("lives here");
        actor.route = Some(route);
        actor.all.clone_from(&ids);
        actor.group = Some(group);
        if case.restless && i % 4 == 0 {
            actor.itself = Some(SimTime::from_nanos(1_000 * i as u64 + 500));
        }
        for ms in 0..20 {
            let at = SimTime::from_nanos(ms * 1_000_000 + i as u64 % 5 * 1_000);
            rt.inject(id, at, Msg::Signal(i as u32));
        }
    }
    if case.restless && !case.by_actor {
        for (i, &id) in ids.iter().enumerate().step_by(4) {
            rt.inject(id, SimTime::from_nanos(1_000 * i as u64 + 500), Msg::Timer(u32::MAX));
        }
    }
    let mut at = SimTime::ZERO;
    while at < END {
        if at == HALF {
            // Some connections go, others come (one of them shorter than any before).
            for (i, &id) in ids.iter().enumerate() {
                let route = rt.actor::<Busy>(id).expect("lives here").route.expect("a route");
                for (target, edge) in routes[i][..i % 4].iter().copied() {
                    assert!(rt.change_route(route, TopologyOp::Prune { target, edge }));
                }
                let edge = RouteEdge {
                    target: ids[(i * 7 + 3) % ids.len()],
                    delay: us(100 - i as u64 / 2),
                    edge: EdgeIdx(100),
                };
                assert!(rt.change_route(route, TopologyOp::Connect(edge)));
            }
        }
        at = (at + case.stop_every).min(if at < HALF { HALF } else { END });
        rt.run_until(at);
    }
    let mut trace = rt.take_trace();
    // (What an actor does by itself takes a message only when running event by event.)
    trace.retain(|t| !(t.key.seq >> 63 == 1 || t.key.src == ActorId::WORLD && t.key.at.as_nanos() % 1_000 == 500));
    trace.sort_unstable_by_key(|t| (t.key, t.dst));
    let outcome = Outcome {
        trace,
        events: rt.take_events(),
        seen: ids
            .iter()
            .map(|&id| rt.actor::<Busy>(id).expect("lives here").seen)
            .collect(),
    };
    (outcome, rt.stats())
}

#[test]
fn turns_give_the_same_results_as_single_events() {
    let mut delivered = 0;
    for seed in 0..4 {
        for (restless, shortest_us) in [(false, 100), (true, 100), (false, 150), (true, 150), (true, 30)] {
            for shards in [1, 2, 5] {
                let case = Case {
                    seed,
                    shards,
                    by_actor: false,
                    restless,
                    shortest_us,
                    stop_every: SimDuration::from_millis(20),
                };
                let (expected, stats) = run(case);
                delivered += stats.delivered;
                // (Between shards, a new connection can get a message that left before it was there, too late.)
                let late = stats.lookahead_violations;
                assert!(late == 0 || shards > 1, "{case:?}: {late} late");
                for stop_every in [SimDuration::from_millis(20), SimDuration::from_nanos(333_333)] {
                    let case = Case {
                        by_actor: true,
                        stop_every,
                        ..case
                    };
                    let (outcome, stats) = run(case);
                    assert_eq!(stats.lookahead_violations, late, "{case:?}");
                    assert_eq!(outcome.seen, expected.seen, "{case:?}");
                    let first = outcome.trace.iter().zip(&expected.trace).find(|(a, b)| a != b);
                    assert_eq!(first, None, "{case:?}");
                    assert!(outcome == expected, "{case:?}: something is missing");
                }
            }
        }
    }
    assert!(delivered > 100_000, "only {delivered} events");
}

/// When, from whom, along which edge, and the field then.
type Heard = Vec<(SimTime, ActorId, u32, u64)>;

/// Sends along its route and updates the field, over and over. In between, it gets a shorter connection than any before.
struct Beat {
    route: Option<RouteId>,
    period: SimDuration,
    connects: Option<ActorId>,
    heard: Heard,
}

const SHORTER: SimDuration = us(33);

impl Actor<Msg, u64> for Beat {
    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, _from: ActorId, msg: Msg) {
        ctx.schedule_self(self.period, msg);
        ctx.update_field::<Tide>(us(100), 1);
        let Some(route) = self.route else { return };
        ctx.fanout(route, Msg::Signal(0));
        if ctx.now() > SimTime::ZERO + us(2_000)
            && let Some(target) = self.connects.take()
        {
            let edge = RouteEdge {
                target,
                delay: SHORTER,
                edge: EdgeIdx(99),
            };
            ctx.change_route(route, TopologyOp::Connect(edge));
        }
    }

    fn on_route_message(&mut self, ctx: &mut Ctx<'_, Msg, u64>, from: ActorId, edge: EdgeIdx, _msg: Msg) {
        let tide = ctx.field::<Tide>().expect("a field").0;
        self.heard.push((ctx.now(), from, edge.0, tide));
    }
}

/// A few of them, with what each does set by its number: run by `run`, and what each heard from `since` on.
fn beats(config: RuntimeConfig, since: SimTime, run: impl FnOnce(&mut Runtime<Msg, u64>)) -> Vec<Heard> {
    let mut rt: Runtime<Msg, u64> = Runtime::new(RuntimeConfig {
        min_remote_delay: Some(us(100)),
        partitions: 6, // (so that each shard has some)
        ..config
    });
    rt.add_field(Tide::default());
    let ids: Vec<ActorId> = (0..20)
        .map(|i| {
            rt.spawn(Beat {
                route: None,
                period: SimDuration::from_nanos(31_000 + 777 * i),
                connects: None,
                heard: Vec::new(),
            })
        })
        .collect();
    for (i, &id) in ids.iter().enumerate() {
        let edges = (1..6).map(|k| RouteEdge {
            target: ids[(i + k * k) % ids.len()],
            delay: us(100 + 30 * k as u64),
            edge: EdgeIdx(k as u32),
        });
        let route = rt.add_route(id, edges.collect(), Jitter::None);
        let actor = rt.actor_mut::<Beat>(id).expect("lives here");
        actor.route = Some(route);
        actor.connects = (i % 7 == 3).then(|| ids[(i + 1) % ids.len()]);
        rt.inject(id, SimTime::from_nanos(100 * i as u64), Msg::Timer(0));
    }
    run(&mut rt);
    ids.iter()
        .map(|&id| {
            let heard = &rt.actor::<Beat>(id).expect("lives here").heard;
            heard.iter().copied().filter(|h| h.0 >= since).collect()
        })
        .collect()
}

#[test]
fn a_shorter_connection_cuts_rounds_short() {
    let heard = |by_actor: bool, shards: usize| {
        let config = RuntimeConfig {
            shards,
            by_actor,
            ..RuntimeConfig::default()
        };
        // (The change itself takes effect after the round, or the window with several shards.)
        beats(config, SimTime::ZERO + us(2_500), |rt| {
            rt.run_until(SimTime::ZERO + us(6_000));
        })
    };
    let expected = heard(false, 1);
    let shorter = expected.iter().flatten().filter(|h| h.2 == 99).count();
    assert!(shorter > 200, "only {shorter}");
    for shards in [1, 2, 3] {
        assert!(heard(true, shards) == expected, "{shards} shards");
    }
}

#[test]
fn a_stop_that_finds_one_shard_late_loses_nothing() {
    let end = SimTime::ZERO + us(1_900); // (before the connections change)
    let config = |by_actor| RuntimeConfig {
        shards: 3,
        by_actor,
        pacing: Pacing::RealTime { time_factor: 20.0 },
        ..RuntimeConfig::default()
    };
    let expected = beats(config(false), SimTime::ZERO, |rt| {
        rt.clock().set_as_fast_as_possible();
        rt.run_until(end);
    });
    for by_actor in [false, true] {
        let mut stops = 0;
        let heard = beats(config(by_actor), SimTime::ZERO, |rt| {
            let (clock, control) = (rt.clock(), rt.control());
            while rt.now() < end {
                let token = clock.stop_token();
                std::thread::scope(|scope| {
                    let running = scope.spawn(|| rt.run_until_unless_stopped(end, token));
                    std::thread::sleep(Duration::from_millis(3));
                    // One shard is held up. When the others are done with the next window, the run is stopped.
                    let (held, is_held) = mpsc::channel();
                    let (go_on, may_go_on) = mpsc::channel::<()>();
                    let gate = Mutex::new((held, may_go_on));
                    control.visit::<Beat, _>(move |beats| {
                        if beats.shard() == 1 {
                            let (held, may_go_on) = &*gate.lock().unwrap();
                            let _ = held.send(());
                            let _ = may_go_on.recv();
                        }
                    });
                    if is_held.recv_timeout(Duration::from_millis(500)).is_ok() {
                        std::thread::sleep(Duration::from_millis(5));
                        clock.stop();
                        drop(go_on);
                        stops += 1;
                    }
                    running.join().expect("it goes on");
                });
            }
        });
        assert!(stops > 2, "only {stops}");
        assert!(heard == expected, "by actor: {by_actor}");
    }
}
