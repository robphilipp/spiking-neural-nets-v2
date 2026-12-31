//! Actors computed together, in equal steps of time ([`Runtime::run_in_steps`]).

use rand::RngExt;
use tempo_runtime::{Actor, ActorId, Ctx, EdgeIdx, Members, RouteEdge, Runtime, SimDuration, SimTime, Stepper, Steps};

/// How long the steps are.
pub const STEP: SimDuration = SimDuration::from_micros(100);
/// How long input takes from its source.
pub const INPUT_DELAY: SimDuration = SimDuration::from_millis(1);
const HALF: SimDuration = SimDuration::from_micros(50);

/// Leaks, adds up what arrives (in units of 2⁻²⁰, so that the order doesn't matter), and tells its receivers when it is
/// full.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cell {
    level: f64,
    /// Of its connections, by their edges' index.
    pub weights: Vec<f64>,
    /// How often it has.
    pub fired: u32,
    /// How many signals came along routes.
    pub signals: u32,
}

/// What is sent.
#[derive(Copy, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Msg {
    /// Along a route.
    Signal,
    /// From a source.
    Input(f64),
    /// To a source, from itself.
    Again,
}

/// What cells emit.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Event {
    /// A cell was full.
    Fired,
    /// How full an observed cell is.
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
}

impl Actor<Msg, Event> for Source {
    fn on_start(&mut self, ctx: &mut Ctx<'_, Msg, Event>) {
        ctx.schedule_self(SimDuration::ZERO, Msg::Again);
    }

    fn on_message(&mut self, ctx: &mut Ctx<'_, Msg, Event>, _: ActorId, msg: Msg) {
        assert!(matches!(msg, Msg::Again));
        let mv = f64::from(ctx.rng().random_range(1..1000u32)) / 1024.0;
        ctx.send_after(self.to, INPUT_DELAY, Msg::Input(mv));
        let wait = SimDuration::from_micros(ctx.rng().random_range(50..3000));
        ctx.schedule_self(wait, Msg::Again);
    }
}

/// Computes a shard's cells.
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
        let cell = &mut self.cells[member as usize];
        cell.signals += 1;
        let weight = cell.weights[edge.0 as usize];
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

    fn show(&mut self, member: u32, actor: &mut Cell) {
        actor.clone_from(&self.cells[member as usize]);
    }

    fn end(&mut self, members: &mut Members<'_, Cell, Msg, Event>) {
        members.each(|i, member| *member.actor = std::mem::take(&mut self.cells[i as usize]));
    }

    fn memory_bytes(&self) -> usize {
        self.cells.len() * size_of::<Cell>()
    }
}

/// How many cells there are.
pub const CELLS: usize = 60;

/// A ring of cells, each with a few receivers at different delays, and sources for some. The runtime needs
/// [`INPUT_DELAY`] as its `min_remote_delay`, and to run by actor. On a node of a cluster, every node has a copy of the
/// sources.
pub fn build(rt: &mut Runtime<Msg, Event>) -> Vec<ActorId> {
    let cells: Vec<ActorId> = (0..CELLS).map(|_| rt.spawn(Cell::default())).collect();
    let mut weights: Vec<Vec<f64>> = vec![Vec::new(); CELLS];
    for (i, &from) in cells.iter().enumerate() {
        let edges = [(1, 730), (7, 1234), (22, 905), (30, 7801)].map(|(ahead, delay_us)| {
            let to = (i + ahead) % CELLS;
            weights[to].push(0.2 + (i % 5) as f64 * 0.1);
            RouteEdge {
                target: cells[to],
                delay: SimDuration::from_micros(delay_us),
                edge: EdgeIdx(weights[to].len() as u32 - 1),
            }
        });
        rt.add_route(from, edges.to_vec());
    }
    for (&cell, weights) in cells.iter().zip(weights) {
        if let Some(cell) = rt.actor_mut::<Cell>(cell) {
            cell.weights = weights;
        }
    }
    for &to in cells.iter().step_by(3) {
        rt.spawn_replicated(Source { to });
    }
    rt.run_in_steps(STEP, |_| Together::default());
    cells
}
