//! Actors computed together, in equal steps of time ([`Runtime::run_in_steps`]).

use rand::RngExt;
use tempo_runtime::{
    Actor, ActorId, Ctx, EdgeIdx, Emitted, Members, RouteEdge, Runtime, RuntimeConfig, SimDuration, SimTime, Stepper,
    Steps, Timer,
};

const STEP: SimDuration = SimDuration::from_micros(100);
const HALF: SimDuration = SimDuration::from_micros(50);

/// Leaks, adds up what arrives (in units of 2⁻²⁰, so that the order doesn't matter), and tells its receivers when it is
/// full.
#[derive(Debug, Default, Clone, PartialEq)]
struct Cell {
    level: f64,
    weights: Vec<f64>,
    fired: u32,
}

#[derive(Copy, Clone, Debug)]
enum Msg {
    Signal,
    Input(f64),
    Again(tempo_runtime::TimerToken),
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Event {
    Fired,
    Level(f64),
}

impl Actor<Msg, Event> for Cell {
    fn on_message(&mut self, _: &mut Ctx<'_, Msg, Event>, _: ActorId, _: Msg) {
        unreachable!("computed in steps");
    }

    fn on_route_message(&mut self, _: &mut Ctx<'_, Msg, Event>, _: ActorId, _: EdgeIdx, _: Msg) {
        unreachable!("computed in steps");
    }
}

/// Sends a cell input at random times.
#[derive(Debug)]
struct Source {
    to: ActorId,
    timer: Timer,
}

impl Actor<Msg, Event> for Source {
    fn on_start(&mut self, ctx: &mut Ctx<'_, Msg, Event>) {
        let token = self.timer.arm();
        ctx.schedule_self(SimDuration::ZERO, Msg::Again(token));
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, Event>, _: ActorId, msg: Msg) {
        let Msg::Again(token) = msg else { return };
        if self.timer.fire(token) {
            let mv = f64::from(ctx.rng().random_range(1..1000u32)) / 1024.0;
            ctx.send_after(self.to, SimDuration::from_millis(1), Msg::Input(mv));
            let wait = SimDuration::from_micros(ctx.rng().random_range(50..3000));
            let token = self.timer.arm();
            ctx.schedule_self(wait, Msg::Again(token));
        }
    }
}

#[derive(Debug, Default)]
struct Together {
    cells: Vec<Cell>,
    observed: Vec<u32>,
    /// What comes, by the step of the round.
    coming: Vec<Vec<(u32, f64)>>,
    next: u64,
    begun: u32,
}

impl Together {
    fn coming(&mut self, step: u32) -> &mut Vec<(u32, f64)> {
        let step = step as usize;
        if self.coming.len() <= step {
            self.coming.resize_with(step + 1, Vec::new);
        }
        &mut self.coming[step]
    }
}

impl Stepper<Msg, Event> for Together {
    type Actor = Cell;

    fn begin(&mut self, members: &mut Members<'_, Cell, Msg, Event>, next: u64) {
        assert!(self.begun == 0 || next == self.next, "{next} instead of {}", self.next);
        self.begun += 1;
        self.next = next;
        self.cells.clear();
        self.observed.clear();
        members.each(|i, member| {
            assert_eq!(i as usize, self.cells.len());
            self.cells.push(std::mem::take(member.actor));
            if member.observed {
                self.observed.push(i);
            }
        });
    }

    fn send(&mut self, msg: &Msg) {
        assert!(matches!(msg, Msg::Signal));
    }

    fn signal(&mut self, member: u32, edge: EdgeIdx, step: u32) {
        let weight = self.cells[member as usize].weights[edge.0 as usize];
        self.coming(step).push((member, weight));
    }

    fn message(&mut self, member: u32, step: u32, msg: Msg) {
        let Msg::Input(mv) = msg else { panic!("{msg:?}") };
        self.coming(step).push((member, mv));
    }

    fn run(&mut self, steps: &mut Steps<'_, Cell, Msg, Event>) {
        for (i, step) in steps.round().enumerate() {
            assert_eq!(step, self.next, "no step is left out");
            self.next += 1;
            let at = SimTime::from_start(STEP * step);
            for cell in &mut self.cells {
                cell.level *= 0.96875;
                cell.level = (cell.level * 1048576.0).round() / 1048576.0;
            }
            if let Some(coming) = self.coming.get_mut(i) {
                for (member, mv) in coming.drain(..) {
                    self.cells[member as usize].level += (mv * 1048576.0).round() / 1048576.0;
                }
            }
            for &member in &self.observed {
                let level = self.cells[member as usize].level;
                steps.act(member, at, |_, ctx| ctx.emit(Event::Level(level)));
            }
            for (member, cell) in (0..).zip(&mut self.cells) {
                if cell.level >= 1.0 {
                    cell.level = 0.0;
                    cell.fired += 1;
                    steps.act(member, at, |_, ctx| {
                        ctx.emit(Event::Fired);
                        ctx.fanout_at(at + HALF, Msg::Signal);
                    });
                }
            }
        }
        assert!(self.coming.iter().all(Vec::is_empty), "all has come in time");
    }

    fn end(&mut self, members: &mut Members<'_, Cell, Msg, Event>) {
        members.each(|i, member| *member.actor = std::mem::take(&mut self.cells[i as usize]));
    }

    fn memory_bytes(&self) -> usize {
        self.cells.len() * size_of::<Cell>()
    }
}

const CELLS: usize = 60;

/// A ring of cells, each with a few receivers at different delays, and sources for some.
fn network(shards: usize) -> (Runtime<Msg, Event>, Vec<ActorId>) {
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 3,
        shards,
        partitions: 8,
        by_actor: true,
        min_remote_delay: Some(SimDuration::from_millis(1)),
        ..RuntimeConfig::default()
    });
    let cells: Vec<ActorId> = (0..CELLS).map(|_| rt.spawn(Cell::default())).collect();
    for (i, &from) in cells.iter().enumerate() {
        let edges = [(1, 730), (7, 1234), (22, 905), (30, 7801)].map(|(ahead, delay_us)| {
            let target = cells[(i + ahead) % CELLS];
            let weights = &mut rt.actor_mut::<Cell>(target).unwrap().weights;
            weights.push(0.2 + (i % 5) as f64 * 0.1);
            RouteEdge {
                target,
                delay: SimDuration::from_micros(delay_us),
                edge: EdgeIdx(weights.len() as u32 - 1),
            }
        });
        rt.add_route(from, edges.to_vec());
    }
    for &to in cells.iter().step_by(3) {
        let timer = Timer::default();
        rt.spawn(Source { to, timer });
    }
    rt.run_in_steps(STEP, |_| Together::default());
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
