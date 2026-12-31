//! Actors computed together, in equal steps of time ([`Runtime::run_in_steps`]).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tempo_runtime::{ActorId, EdgeIdx, Emitted, RouteEdge, Runtime, RuntimeConfig, SimDuration, SimTime, Visit};
use tempo_testkit::models::together::{self, Cell, Event, Msg, STEP};

fn network(shards: usize) -> (Runtime<Msg, Event>, Vec<ActorId>) {
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 3,
        shards,
        partitions: 8,
        by_actor: true,
        min_remote_delay: Some(together::INPUT_DELAY),
        ..RuntimeConfig::default()
    });
    let cells = together::build(&mut rt);
    rt.buffer_events();
    (rt, cells)
}

fn ms(ms: u64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis(ms))
}

fn events(shards: usize, until: u64) -> Vec<Emitted<Event>> {
    let (mut rt, _) = network(shards);
    rt.run_until(ms(until));
    rt.take_events()
}

#[test]
fn results_are_the_same_on_any_number_of_shards() {
    let one = events(1, 400);
    assert!(one.len() > 500, "{} events", one.len());
    assert!(one.iter().all(|e| e.at.as_nanos().is_multiple_of(STEP.as_nanos())));
    for shards in [2, 3, 8] {
        assert_eq!(events(shards, 400), one, "{shards} shards");
    }
}

#[test]
fn results_are_the_same_in_several_runs_and_when_paced() {
    let one = events(1, 300);
    for shards in [1, 4] {
        let (mut rt, cells) = network(shards);
        rt.run_until(ms(70));
        // (Anyone may look between two runs: the actors are up to date.)
        let fired: u32 = cells.iter().map(|&c| rt.actor::<Cell>(c).unwrap().fired).sum();
        let events = rt.take_events();
        assert_eq!(events.len(), fired as usize);
        rt.clock().set_time_factor(0.4);
        rt.run_until(ms(170));
        rt.clock().set_as_fast_as_possible();
        rt.run_until(ms(300));
        let all: Vec<_> = events.into_iter().chain(rt.take_events()).collect();
        assert_eq!(all, one, "{shards} shards");
    }
}

#[test]
fn a_run_ends_between_two_steps() {
    let (mut rt, _) = network(2);
    rt.run_until(SimTime::from_nanos(1_234_567));
    assert_eq!(rt.now(), SimTime::from_nanos(1_300_000));
    rt.run_until(ms(2));
    assert_eq!(rt.now(), ms(2));
}

/// Runs a network for 300 ms, paced, while `ask` asks something of it again and again. Returns how often it could.
fn while_asking(rt: &mut Runtime<Msg, Event>, mut ask: impl FnMut() -> bool + Send) -> u32 {
    let asking = AtomicBool::new(true);
    std::thread::scope(|scope| {
        let asker = scope.spawn(|| {
            let mut asked = 0;
            while asking.load(Ordering::Relaxed) {
                asked += u32::from(ask());
            }
            asked
        });
        rt.clock().set_time_factor(1.0);
        rt.run_until(ms(300));
        asking.store(false, Ordering::Relaxed);
        asker.join().unwrap()
    })
}

const SOON: Duration = Duration::from_millis(100);

#[test]
fn commands_find_the_actors_up_to_date_and_change_nothing_else() {
    let one = events(1, 300);
    let (mut rt, cells) = network(2);
    let control = rt.control();
    let mut last = 0;
    let looked = while_asking(&mut rt, || {
        let reply = control.query(cells[4], |cell: &Cell| cell.fired);
        let Some(Ok(Some(fired))) = reply.wait_timeout(SOON) else {
            return false;
        };
        assert!(fired >= last);
        last = fired;
        true
    });
    assert!(looked > 3, "{looked}");
    assert_eq!(rt.take_events(), one);
    // Going through all of them, too, while others change (nothing, here).
    let (mut rt, cells) = network(2);
    let control = rt.control();
    let mut before = vec![Cell::default(); cells.len()];
    let looked = while_asking(&mut rt, || {
        let shards = control.visit(|visit: &mut Visit<'_, Cell, Msg, Event>| {
            let mut own = Vec::new();
            visit.each(|cell, visited| own.push((visited.id(), cell.clone())));
            own
        });
        let changed = control.update(cells[7], |cell: &mut Cell| cell.weights.shrink_to_fit());
        let all = shards.into_iter().map(|shard| shard.wait_timeout(SOON));
        let Some(all) = all.collect::<Option<Result<Vec<_>, _>>>() else {
            return false;
        };
        let all = all.unwrap().concat();
        assert_eq!(all.len(), cells.len());
        for (id, cell) in all {
            let before = &mut before[cells.iter().position(|c| *c == id).unwrap()];
            assert!(cell.fired >= before.fired && cell.signals >= before.signals);
            assert!(!cell.weights.is_empty());
            *before = cell;
        }
        changed.wait_timeout(SOON).is_some()
    });
    assert!(looked > 3, "{looked}");
    assert!(before.iter().any(|cell| cell.fired > 0));
    assert_eq!(rt.take_events(), one);
}

#[test]
fn what_is_sent_during_a_run_is_as_if_it_was_known_before() {
    let (mut rt, cells) = network(2);
    let control = rt.control();
    let mut arrivals = Vec::new();
    while_asking(&mut rt, || {
        std::thread::sleep(Duration::from_millis(5));
        let arrives = control.inject_live(cells[11], Msg::Input(0.75)).wait_timeout(SOON);
        arrivals.extend(arrives.and_then(Result::ok));
        arrives.is_some()
    });
    let events = rt.take_events();
    assert!(arrivals.len() > 3, "{arrivals:?}");
    let (mut again, cells) = network(1);
    for at in arrivals {
        again.inject(cells[11], at, Msg::Input(0.75));
    }
    again.run_until(ms(300));
    assert!(again.take_events() == events);
    assert!(events != self::events(1, 300), "it makes a difference");
}

#[test]
fn observed_actors_can_tell_more() {
    let (mut rt, cells) = network(2);
    rt.observe(cells[5], true);
    rt.run_until(ms(20));
    let events = rt.take_events();
    let levels = events.iter().filter(|e| matches!(e.event, Event::Level(_)));
    assert_eq!(levels.filter(|e| e.src == cells[5]).count(), 200);
}

#[test]
fn a_new_connection_shorter_than_a_round_arrives_at_its_end() {
    let (mut rt, cells) = network(1);
    rt.run_until(ms(10));
    rt.actor_mut::<Cell>(cells[9]).unwrap().weights.push(0.5);
    let edge = EdgeIdx(rt.actor::<Cell>(cells[9]).unwrap().weights.len() as u32 - 1);
    let new = RouteEdge {
        target: cells[9],
        delay: SimDuration::from_micros(3),
        edge,
    };
    let done = rt
        .control()
        .change_route(cells[8], tempo_runtime::TopologyOp::Connect(new));
    rt.run_until(ms(60));
    assert_eq!(done.wait_timeout(std::time::Duration::from_secs(1)), Some(Ok(true)));
    let fired = rt.actor::<Cell>(cells[9]).unwrap().fired;
    assert!(fired > 0);
}
