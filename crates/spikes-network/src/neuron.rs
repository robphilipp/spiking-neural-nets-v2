//! The neuron actor: turns messages into model updates, and model outcomes into sends, timers and events.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rand::{RngExt, SeedableRng};
use spikes_model::{
    Input, Model, Modulators, NeuronParams, NeuronState, NoModulators, Outcome, Receptor, Signals, Synapse,
    SynapseParams, Synapses, Wakeup, WeightChange,
};
use tempo_runtime::{
    Actor, ActorId, ActorRng, Arrival, Ctx, EdgeIdx, GroupId, Reserved, SimDuration, SimTime, Timer, Turn, fetch_ahead,
};

use crate::messages::{Event, InputMsg, NeuronMsg, SimMsg};
use crate::modulators::{ModulatorField, ModulatorKind, release};
use crate::senders::Senders;

/// Parameters shared by every neuron in a network: population and synapse tables, and recording options.
#[derive(Clone, Debug, Default)]
pub struct NetworkParams {
    /// Neuron parameter sets, indexed by [`NeuronActor::population`].
    pub neurons: Vec<NeuronParams>,
    /// Each population's neuromodulator receptors.
    pub receptors: Vec<Vec<Receptor>>,
    /// Each population's modulator release on spiking: (modulator, amount).
    pub releases: Vec<Option<(u16, f64)>>,
    /// Which populations are muscles of a body that neurons feel: where their spikes go besides their targets, and how
    /// long that takes.
    pub pulls: Vec<Option<(GroupId, SimDuration)>>,
    /// The network's modulators.
    pub modulators: Arc<Vec<ModulatorKind>>,
    /// Synapse parameter sets, indexed by [`Synapse::params`].
    pub synapses: Vec<SynapseParams>,
    /// Emit an [`Event::Weight`] for every weight change from learning.
    pub record_weights: bool,
    /// Whether anyone wants those events now (with `record_weights`; on at first). It can be switched at any time: a
    /// learning network changes a million weights a second or more, and reporting them takes a good part of a run. (To
    /// follow the weights without each change, look at them now and then: [`tempo_runtime::Control::visit`].)
    pub weight_events: Arc<AtomicBool>,
    /// The run's plasticity schedule (see [`spikes_model::Model::schedule`]), sorted by time.
    pub plasticity_schedule: Vec<(tempo_runtime::SimTime, f64)>,
}

impl NetworkParams {
    /// Whether neurons of this population have receptors for three-factor learning.
    pub fn is_gated(&self, population: u32) -> bool {
        self.receptors[population as usize]
            .iter()
            .any(|r| r.three_factor.is_some())
    }

    /// Whether this network's neurons may draw their random outside input themselves, as far as its synapses go (see
    /// [`spikes_model::Model::draws_background`] for the neuron itself): not with more kinds of slow currents than a
    /// neuron can look ahead with.
    pub fn may_draw_background(&self) -> bool {
        let mut kinds: Vec<_> = Vec::new();
        for c in self.synapses.iter().filter_map(|s| s.current) {
            if !kinds.contains(&(c.tau_ms, c.gate)) {
                kinds.push((c.tau_ms, c.gate));
            }
        }
        kinds.len() < spikes_model::background::MAX_CURRENTS // (and one for adaptation)
    }
}

/// A neuron.
#[derive(Debug)]
pub struct NeuronActor {
    /// Dynamic state.
    pub state: NeuronState,
    /// Incoming synapses; a route edge's index is its number here.
    pub synapses: Synapses,
    /// The sending neuron of each incoming synapse. (Rarely needed, so not in the way of what each turn reads.)
    pub pre: Box<Senders>,
    /// Shared parameter tables.
    pub params: Arc<NetworkParams>,
    /// This neuron's parameter set.
    pub population: u32,
    /// Whether it sends its spikes along its route: whether it has outgoing connections, as far as is known here.
    pub sends: bool,
    /// Soma position in µm (where modulator concentrations are evaluated, and where releases happen).
    pub position: [f64; 3],
    pub(crate) timer: Timer,
}

thread_local! {
    /// The weight changes of the event being handled. One list serves all neurons, or each would keep one as long as its
    /// synapses.
    static CHANGES: Cell<Vec<WeightChange>> = const { Cell::new(Vec::new()) };
}

impl NeuronActor {
    /// Adds an incoming synapse from `pre`; returns its index (the route edge's `EdgeIdx`).
    pub fn add_synapse(&mut self, pre: ActorId, synapse: Synapse) -> u32 {
        let gated = self.params.is_gated(self.population);
        self.synapses.push(&self.params.synapses, gated, &synapse);
        self.pre.push(pre);
        self.synapses.len() as u32 - 1
    }

    /// Prunes the (first live) synapse from `pre`: it keeps its slot, so other synapses keep their indices, but
    /// has no sender and no weight. Returns its index.
    pub fn prune_synapse(&mut self, pre: ActorId) -> Option<u32> {
        let i = self.pre.iter().position(|p| p == pre)?;
        self.pre.set(i, ActorId::WORLD);
        let mut s = self.synapses.get(i as u32)?;
        s.weight = 0.0;
        s.equilibrium = 0.0;
        s.eligibility = 0.0;
        self.synapses.set(i as u32, &s);
        Some(i as u32)
    }

    /// A neuron at rest, without synapses or outgoing connections yet.
    pub fn new(params: Arc<NetworkParams>, population: u32, position: [f64; 3]) -> Self {
        let state = NeuronState::at_rest(&params.neurons[population as usize]);
        Self {
            state,
            synapses: Synapses::default(),
            pre: Box::default(),
            params,
            population,
            sends: false,
            position,
            timer: Timer::default(),
        }
    }

    /// The parts of a neuron that events change, and what they need to.
    #[inline(always)]
    fn split(&mut self) -> (Works<'_>, &mut NeuronState, &mut Timer) {
        let works = Works {
            params: &self.params,
            population: self.population as usize,
            position: self.position,
            sends: self.sends,
            pre: &self.pre,
            synapses: &mut self.synapses,
            changes: CHANGES.take(),
        };
        (works, &mut self.state, &mut self.timer)
    }

    /// The neuron's state at `now`, up to which the network has run. Unlike [`Self::state`], that of a neuron that draws
    /// its own random input includes all of it up to `now`, and its potential is that at `now`.
    pub fn state_at(&self, now: SimTime) -> NeuronState {
        let mut state = self.state.clone();
        if !state.background.is_empty() {
            let neuron = &self.params.neurons[self.population as usize];
            let model = Model::new(neuron, &self.params.synapses);
            // (It doesn't spike before `now`, or it would have: that takes no random numbers.)
            let mut rng = ActorRng::seed_from_u64(0);
            model.run_background(&mut state, &mut Synapses::default(), now, &mut rng, &mut Vec::new());
            state.u = state.background.potential(now, neuron).unwrap_or(state.u);
        }
        state
    }

    /// Handles an event by itself.
    fn update(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, what: Update) {
        let (mut works, state, timer) = self.split();
        let outcome = works.update(ctx, state, what, true);
        works.report(ctx, &outcome);
        set_timer(ctx, timer, outcome.wakeup, !state.background.is_empty());
    }
}

/// Has the neuron woken after an event, if it asked for that. Wake-ups of a neuron that draws its own input aren't
/// counted among its messages, because there are none when running by actor.
fn set_timer(ctx: &mut Ctx<'_, SimMsg, Event>, timer: &mut Timer, wakeup: Wakeup, draws: bool) {
    match wakeup {
        Wakeup::Keep => {}
        Wakeup::Cancel => timer.cancel(),
        Wakeup::In(delay) => {
            let token = timer.arm();
            let msg = SimMsg::Neuron(NeuronMsg::Wake(token));
            if draws {
                ctx.schedule_self_apart(delay, token.number(), msg);
            } else {
                ctx.schedule_self(delay, msg);
            }
        }
    }
}

/// Notes when a neuron wants to be woken, within its turn.
#[inline(always)]
fn wake_later(
    turn: &mut Turn<'_, SimMsg, Event>,
    timer: &mut Timer,
    wake: &mut Option<Reserved>,
    wakeup: Wakeup,
    state: &NeuronState,
) {
    match wakeup {
        Wakeup::Keep => {}
        Wakeup::In(delay) if state.background.is_empty() => {
            timer.cancel(); // (any message on its way)
            *wake = Some(turn.ctx().reserve(delay));
        }
        _ => {
            timer.cancel();
            *wake = None;
        }
    }
}

/// The signals of a turn.
struct Coming<'t, 'a>(&'t mut Turn<'a, SimMsg, Event>);

impl Signals for Coming<'_, '_> {
    type Rng = ActorRng;

    #[inline(always)]
    fn next_at(&mut self) -> Option<SimTime> {
        self.0.routed_at()
    }

    #[inline(always)]
    fn take(&mut self) -> Option<(u32, f64)> {
        match self.0.arrive_routed()? {
            (edge, SimMsg::Neuron(NeuronMsg::Spike { mv })) => Some((edge.0, f64::from(mv))),
            _ => None,
        }
    }

    #[inline(always)]
    fn rng(&mut self) -> &mut ActorRng {
        self.0.ctx().rng()
    }
}

/// All of a neuron but its state and timer.
struct Works<'a> {
    params: &'a NetworkParams,
    population: usize,
    position: [f64; 3],
    sends: bool,
    pre: &'a Senders,
    synapses: &'a mut Synapses,
    changes: Vec<WeightChange>,
}

impl Drop for Works<'_> {
    fn drop(&mut self) {
        CHANGES.set(std::mem::take(&mut self.changes));
    }
}

impl Works<'_> {
    /// Runs one model update with this neuron's receptors and the shard's modulator concentrations. `wakes`: whether the
    /// neuron is to look ahead for when its own random input makes it spike.
    #[inline(always)]
    fn update(
        &mut self,
        ctx: &mut Ctx<'_, SimMsg, Event>,
        state: &mut NeuronState,
        what: Update,
        wakes: bool,
    ) -> Outcome {
        let now = ctx.now();
        let params = self.params;
        let (field, rng) = ctx.field_and_rng::<ModulatorField>();
        let view = field.map(|f| f.at(self.position));
        let modulators: &dyn Modulators = match &view {
            Some(v) => v,
            None => &NoModulators,
        };
        let model = Model {
            wakes,
            reports: self.reports(),
            ..Model::new(&params.neurons[self.population], &params.synapses)
        }
        .with_modulation(&params.receptors[self.population], modulators)
        .with_schedule(&params.plasticity_schedule);
        let (synapses, changes) = (&mut *self.synapses, &mut self.changes);
        match what {
            Update::Input(input) => model.on_input(state, synapses, now, input, rng, changes),
            Update::Wake => model.on_wakeup(state, synapses, now, rng, changes),
            Update::Modulate => model.on_modulation(state, synapses, now, rng, changes),
            Update::StartBackground { hz, mv } => {
                let seed = rng.random();
                model.on_background(state, synapses, now, |own| own.start(hz, mv, now, seed), rng, changes)
            }
            Update::EndBackground { hz, mv } => {
                model.on_background(state, synapses, now, |own| own.end(hz, mv), rng, changes)
            }
        }
    }

    /// Takes a neuron that draws its own random input through it up to `limit` (not included), or to its next spike.
    #[inline]
    fn run_background(
        &mut self,
        ctx: &mut Ctx<'_, SimMsg, Event>,
        state: &mut NeuronState,
        limit: SimTime,
    ) -> Option<(SimTime, Outcome)> {
        let params = self.params;
        let (field, rng) = ctx.field_and_rng::<ModulatorField>();
        let view = field.map(|f| f.at(self.position));
        let modulators: &dyn Modulators = match &view {
            Some(v) => v,
            None => &NoModulators,
        };
        let model = Model {
            reports: self.reports(),
            ..Model::new(&params.neurons[self.population], &params.synapses)
        };
        model
            .with_modulation(&params.receptors[self.population], modulators)
            .with_schedule(&params.plasticity_schedule)
            .run_background(state, self.synapses, limit, rng, &mut self.changes)
    }

    /// Handles the signals that come next, up to the first that has consequences elsewhere: when, and what.
    #[inline(always)]
    fn on_signals(
        &mut self,
        turn: &mut Turn<'_, SimMsg, Event>,
        state: &mut NeuronState,
    ) -> Option<(SimTime, Outcome)> {
        let params = self.params;
        let model = Model {
            wakes: false,
            reports: self.reports(),
            // (With receptors it does nothing: there is no need for the modulators.)
            receptors: &params.receptors[self.population],
            schedule: &params.plasticity_schedule,
            ..Model::new(&params.neurons[self.population], &params.synapses)
        };
        model.on_signals(state, self.synapses, &mut Coming(turn), &mut self.changes)
    }

    /// Sends and emits what came of an update, except for the wake-up.
    #[inline(always)]
    fn report(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, outcome: &Outcome) {
        if let Some(rise) = outcome.spike {
            self.spike(ctx, rise);
        }
        if let Some(transition) = outcome.transition {
            ctx.emit(Event::Transition(transition));
        }
        if !self.changes.is_empty() {
            self.report_weights(ctx);
        }
        if ctx.is_observed() && outcome.released {
            ctx.emit(Event::Membrane {
                mv: outcome.membrane_mv as f32,
            });
        }
    }

    /// Emits the potential of a neuron that draws its own random input.
    fn show(&self, ctx: &mut Ctx<'_, SimMsg, Event>, state: &NeuronState) {
        let neuron = &self.params.neurons[self.population];
        if let Some(mv) = state.background.potential(ctx.now(), neuron) {
            ctx.emit(Event::Membrane { mv: mv as f32 });
        }
    }

    fn spike(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, rise: SimDuration) {
        let at = ctx.now() + rise;
        ctx.emit(Event::Spike { at });
        if self.sends {
            let mv = self.params.neurons[self.population].spike_mv as f32;
            ctx.fanout_at(at, SimMsg::Neuron(NeuronMsg::Spike { mv }));
        }
        if let Some((kind, amount)) = self.params.releases[self.population] {
            release(ctx, &self.params.modulators, kind, amount, self.position, at);
        }
        if let Some((body, delay)) = self.params.pulls[self.population] {
            ctx.multicast(body, rise + delay, SimMsg::Input(InputMsg::Pull));
        }
    }

    /// Whether anyone wants the changes of weights now.
    fn reports(&self) -> bool {
        self.params.record_weights && self.params.weight_events.load(Ordering::Relaxed)
    }

    fn report_weights(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>) {
        if self.reports() {
            for change in self.changes.drain(..) {
                ctx.emit(Event::Weight {
                    synapse: change.synapse,
                    pre: self.pre.get(change.synapse as usize),
                    before: change.before,
                    after: change.after,
                });
            }
        } else {
            self.changes.clear();
        }
    }
}

/// Whether a message is a wake-up that has been replaced or canceled since it was sent.
#[inline(always)]
fn is_late(timer: &mut Timer, msg: SimMsg) -> bool {
    matches!(msg, SimMsg::Neuron(NeuronMsg::Wake(token)) if !timer.fire(token))
}

/// What a message means for a neuron.
#[inline(always)]
fn update_for(edge: Option<EdgeIdx>, msg: SimMsg) -> Option<Update> {
    let SimMsg::Neuron(msg) = msg else { return None };
    Some(match (edge, msg) {
        (Some(edge), NeuronMsg::Spike { mv }) => Update::Input(Input::Synaptic {
            synapse: edge.0,
            mv: f64::from(mv),
        }),
        (Some(_), _) => return None,
        // A spike sent directly rather than along a route has no synapse: treat it as external input.
        (None, NeuronMsg::External { mv } | NeuronMsg::Spike { mv }) => {
            Update::Input(Input::External { mv: f64::from(mv) })
        }
        (None, NeuronMsg::Wake(_)) => Update::Wake,
        (None, NeuronMsg::Modulate) => Update::Modulate,
        (None, NeuronMsg::StartBackground { hz, mv }) => Update::StartBackground { hz, mv },
        (None, NeuronMsg::EndBackground { hz, mv }) => Update::EndBackground { hz, mv },
    })
}

impl Actor<SimMsg, Event> for NeuronActor {
    fn on_message(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, _from: ActorId, msg: SimMsg) {
        if is_late(&mut self.timer, msg) {
            return;
        }
        if let Some(what) = update_for(None, msg) {
            self.update(ctx, what);
        }
    }

    fn on_route_message(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>, _from: ActorId, edge: EdgeIdx, msg: SimMsg) {
        if let Some(what) = update_for(Some(edge), msg) {
            self.update(ctx, what);
        }
    }

    /// The same as event by event, except that only the turn's last wake-up is sent, and a neuron that draws its own
    /// random input goes through it here instead of looking ahead to be woken.
    fn on_turn(&mut self, turn: &mut Turn<'_, SimMsg, Event>) {
        let (mut works, state, timer) = self.split();
        // The wake-up the neuron asked for last, unless a message for it is on its way.
        let mut wake: Option<Reserved> = None;
        let watched = turn.ctx().is_observed();
        loop {
            // (Of one that is watched, the potential is shown at each signal.)
            if !watched
                && wake.is_none()
                && turn.routed_at().is_some()
                && let Some((at, outcome)) = works.on_signals(turn, state)
            {
                turn.go_to(at);
                works.report(turn.ctx(), &outcome);
                wake_later(turn, timer, &mut wake, outcome.wakeup, state);
                continue;
            }
            let draws = !state.background.is_empty();
            let what = if draws {
                let (next, point) = (turn.next_at(), state.background.next_point());
                let mut limit = next;
                if point == next && turn.comes_first(point) {
                    limit = limit.saturating_add(SimDuration::NANOSECOND);
                }
                // One that is watched stops at each of its own signals, to show its potential.
                let shows = point < limit && watched;
                if shows {
                    limit = point.saturating_add(SimDuration::NANOSECOND);
                }
                if let Some((at, outcome)) = works.run_background(turn.ctx(), state, limit) {
                    turn.go_to(at);
                    works.report(turn.ctx(), &outcome);
                    continue;
                }
                if shows {
                    turn.go_to(point);
                    works.show(turn.ctx(), state);
                    continue;
                }
                None
            } else {
                wake.filter(|&at| turn.is_next(at)).map(|reserved| {
                    turn.go_to(reserved.at());
                    timer.cancel();
                    wake = None;
                    Update::Wake
                })
            };
            let what = match what {
                Some(what) => what,
                None => {
                    let Some(Arrival { edge, msg, .. }) = turn.arrive() else {
                        break;
                    };
                    if is_late(timer, msg) {
                        continue;
                    }
                    let Some(what) = update_for(edge, msg) else { continue };
                    if draws && matches!(what, Update::Wake) {
                        continue; // (from when it ran event by event)
                    }
                    what
                }
            };
            let outcome = works.update(turn.ctx(), state, what, false);
            works.report(turn.ctx(), &outcome);
            wake_later(turn, timer, &mut wake, outcome.wakeup, state);
        }
        if let Some(reserved) = wake {
            let token = timer.arm();
            turn.ctx()
                .send_reserved(reserved, SimMsg::Neuron(NeuronMsg::Wake(token)));
        }
    }

    #[inline]
    fn restless(&self) -> Option<SimTime> {
        self.state.background.quiet_until()
    }

    fn on_turns_end(&mut self, ctx: &mut Ctx<'_, SimMsg, Event>) {
        let now = ctx.now();
        let model = Model::new(&self.params.neurons[self.population as usize], &self.params.synapses);
        let wakeup = model.next_wakeup(&mut self.state, now);
        set_timer(ctx, &mut self.timer, wakeup, true);
    }

    /// A large network's synapses don't fit in the processor's cache, and spikes arrive at them in no order.
    #[inline]
    fn prefetch(&self, edge: EdgeIdx) {
        fetch_ahead(self.synapses.memory(edge.0));
    }

    #[inline]
    fn prefetch_turn(&self) {
        if let Some(own) = self.state.background.boxed() {
            fetch_ahead(own);
        }
        if let Some(current) = self.state.currents.first() {
            fetch_ahead(current);
        }
    }
}

/// What a model update is for.
#[derive(Copy, Clone, Debug)]
enum Update {
    Input(Input),
    Wake,
    Modulate,
    StartBackground { hz: f32, mv: f32 },
    EndBackground { hz: f32, mv: f32 },
}
