//! Neurons computed together, in equal steps of time ([`spikes_model::grid`]), instead of one event at a time.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use spikes_dna::{NetworkDescription, NeuronRuns};
use spikes_model::grid::{self, Grid};
use tempo_runtime::{EdgeIdx, Members, SimDuration, SimTime, Stepper, Steps};

use crate::messages::{Event, InputMsg, NeuronMsg, SimMsg};
use crate::neuron::{NetworkParams, NeuronActor};

/// Why a network's neurons and connections can't be computed in steps of this length, if they can't.
/// `populations`: each neuron's parameter set; `connections`: each connection's.
pub(crate) fn why_not(
    description: &NetworkDescription,
    params: &NetworkParams,
    step: SimDuration,
    populations: impl Iterator<Item = u32>,
    connections: &[u16],
) -> Option<String> {
    // Of each parameter set, the first neuron that has it is named.
    let mut firsts: Vec<Option<u32>> = vec![None; params.neurons.len()];
    for (i, population) in (0..).zip(populations) {
        firsts[population as usize].get_or_insert(i);
    }
    for (p, first) in firsts.into_iter().enumerate() {
        let Some(first) = first else { continue };
        let releases = params.releases[p].map(|_| "releases a neuromodulator".to_string());
        if let Some(why) = releases.or_else(|| grid::why_not(&params.neurons[p], &params.receptors[p], step)) {
            return Some(format!("'{}' {why}", whose(description, first)));
        }
    }
    for (c, p) in description.connections.iter().zip(connections) {
        if let Some(why) = grid::why_not_synapse(&params.synapses[usize::from(*p)]) {
            let name = |own: &NeuronRuns| own.iter().next().map(|i| whose(description, i)).unwrap_or_default();
            let (from, to) = (name(&c.from), name(&c.to));
            return Some(format!("the connections from '{from}' to '{to}' {why}"));
        }
    }
    // (Connections made during a run could have them.)
    let unused = params.synapses.iter().find_map(grid::why_not_synapse);
    unused.map(|why| format!("the network defines a learning rule with which connections {why}"))
}

/// The population a neuron is in, or its own name.
fn whose(description: &NetworkDescription, neuron: u32) -> String {
    let own = (description.populations.iter()).find(|p| (p.first..p.first + p.count).contains(&neuron));
    match own {
        Some(population) => population.name.clone(),
        None => (description.neurons.iter().nth(neuron as usize)).map_or(String::new(), |n| n.id().into_owned()),
    }
}

/// Computes all neurons of a shard together.
pub(crate) struct NeuronsInSteps {
    step: SimDuration,
    seed: u64,
    /// The parameters that the grid was made for.
    params: Option<Arc<NetworkParams>>,
    grid: Option<Grid>,
    /// The neurons whose potentials are wanted.
    observed: Vec<u32>,
}

impl NeuronsInSteps {
    pub(crate) fn new(step: SimDuration, seed: u64) -> Self {
        Self {
            step,
            seed,
            params: None,
            grid: None,
            observed: Vec::new(),
        }
    }

    fn grid(&mut self) -> &mut Grid {
        self.grid.as_mut().expect("it has taken over")
    }

    /// The grid, made for the neurons' parameters if it isn't yet.
    fn grid_for(&mut self, params: &Arc<NetworkParams>) -> &mut Grid {
        if !self.params.as_ref().is_some_and(|own| Arc::ptr_eq(own, params)) {
            self.params = Some(Arc::clone(params));
            self.grid = None;
        }
        self.grid.get_or_insert_with(|| {
            Grid::new(
                self.step,
                self.seed,
                params.neurons.clone(),
                params.synapses.clone(),
                params.plasticity_schedule.clone(),
            )
        })
    }
}

impl Stepper<SimMsg, Event> for NeuronsInSteps {
    type Actor = NeuronActor;

    fn begin(&mut self, members: &mut Members<'_, NeuronActor, SimMsg, Event>, next: u64) {
        let mut params = None;
        members.each(|_, m| {
            params.get_or_insert_with(|| Arc::clone(&m.actor.params));
        });
        // (Of a shard without neurons, there are no parameters: any will do.)
        let params = params.unwrap_or_else(|| Arc::new(NetworkParams::default()));
        let grid = self.grid_for(&params);
        grid.clear(next);
        members.each(|_, m| grid.announce(m.actor.population, &m.actor.synapses));
        grid.lay_out();
        let mut observed = Vec::new();
        members.each(|number, m| {
            grid.take_over(m.id.raw(), &m.actor.state, &m.actor.synapses);
            if m.observed {
                observed.push(number);
            }
        });
        self.observed = observed;
    }

    #[inline(always)]
    fn send(&mut self, msg: &SimMsg) {
        if let SimMsg::Neuron(NeuronMsg::Spike { mv }) = msg {
            self.grid().send(*mv);
        }
    }

    #[inline(always)]
    fn signal(&mut self, member: u32, edge: EdgeIdx, step: u32) {
        self.grid().signal(member, edge.0, step);
    }

    fn message(&mut self, member: u32, step: u32, msg: SimMsg) {
        let SimMsg::Neuron(msg) = msg else { return };
        let grid = self.grid();
        match msg {
            NeuronMsg::Spike { mv } | NeuronMsg::External { mv } => grid.input_from_outside(member, step, mv),
            NeuronMsg::StartBackground { hz, mv } => grid.start_background(member, step, hz, mv),
            NeuronMsg::EndBackground { hz, mv } => grid.end_background(member, step, hz, mv),
            // (A wake-up from when it ran event by event; and there are no modulators.)
            NeuronMsg::Wake(_) | NeuronMsg::Modulate => {}
        }
    }

    fn run(&mut self, steps: &mut Steps<'_, NeuronActor, SimMsg, Event>) {
        let (Some(grid), Some(params)) = (&mut self.grid, &self.params) else {
            return;
        };
        grid.report_changes(params.record_weights && params.weight_events.load(Ordering::Relaxed));
        // (So that delays are rounded to the nearest step.)
        let half = SimDuration::from_nanos(self.step.as_nanos() / 2);
        for (ahead, step) in steps.round().enumerate() {
            let now = SimTime::from_nanos(step * self.step.as_nanos());
            for spiker in grid.step(ahead) {
                steps.act(spiker.member, now, |neuron, ctx| {
                    let at = now + spiker.rise;
                    ctx.emit(Event::Spike { at });
                    if neuron.sends {
                        let mv = params.neurons[neuron.population as usize].spike_mv as f32;
                        ctx.fanout_at(at + half, SimMsg::Neuron(NeuronMsg::Spike { mv }));
                    }
                    if let Some((body, delay)) = params.pulls[neuron.population as usize] {
                        ctx.multicast(body, spiker.rise + delay, SimMsg::Input(InputMsg::Pull));
                    }
                });
            }
            for changes in grid.changes().chunk_by(|a, b| a.0 == b.0) {
                steps.act(changes[0].0, now, |neuron, ctx| {
                    for (_, change) in changes {
                        ctx.emit(Event::Weight {
                            synapse: change.synapse,
                            pre: neuron.pre.get(change.synapse as usize),
                            before: change.before,
                            after: change.after,
                        });
                    }
                });
            }
            for &member in &self.observed {
                let mv = grid.potential(member) as f32;
                steps.act(member, now, |_, ctx| ctx.emit(Event::Membrane { mv }));
            }
        }
    }

    fn show(&mut self, member: u32, actor: &mut NeuronActor) {
        self.grid().give_back(member, &mut actor.state, &mut actor.synapses);
    }

    fn end(&mut self, members: &mut Members<'_, NeuronActor, SimMsg, Event>) {
        let grid = self.grid();
        members.each(|number, m| grid.give_back(number, &mut m.actor.state, &mut m.actor.synapses));
    }

    fn lasts_until(&self) -> u64 {
        self.grid.as_ref().map_or(u64::MAX, Grid::lasts_until)
    }

    fn memory_bytes(&self) -> usize {
        self.grid.as_ref().map_or(0, Grid::memory_bytes)
    }
}
