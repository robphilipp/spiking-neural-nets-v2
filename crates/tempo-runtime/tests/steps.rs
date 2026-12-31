//! Actors computed together, in equal steps of time ([`Runtime::run_in_steps`]).

use tempo_runtime::{ActorId, EdgeIdx, Emitted, RouteEdge, Runtime, RuntimeConfig, SimDuration, SimTime};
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

#[test]
fn commands_find_the_actors_up_to_date_and_change_nothing_else() {
    let one = events(1, 300);
    let (mut rt, cells) = network(2);
    let control = rt.control();
    let looking = std::sync::atomic::AtomicBool::new(true);
    let looked = std::thread::scope(|scope| {
        let looker = scope.spawn(|| {
            let mut last = 0;
            let mut looks = 0;
            while looking.load(std::sync::atomic::Ordering::Relaxed) {
                let reply = control.query(cells[4], |cell: &Cell| cell.fired);
                if let Some(Ok(Some(fired))) = reply.wait_timeout(std::time::Duration::from_millis(100)) {
                    assert!(fired >= last);
                    last = fired;
                    looks += 1;
                }
            }
            looks
        });
        rt.clock().set_time_factor(1.0);
        rt.run_until(ms(300));
        looking.store(false, std::sync::atomic::Ordering::Relaxed);
        looker.join().unwrap()
    });
    assert!(looked > 3, "{looked}");
    assert_eq!(rt.take_events(), one);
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
