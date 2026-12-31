//! Saving a running network (see `tempo_runtime::Snapshot`): what changes in each kind of actor, and in the
//! modulator field. Everything else (parameters, positions, routes' owners) is rebuilt from the description.

use serde::{Deserialize, Serialize};
use spikes_model::{Background, NeuronState, Synapse, Synapses};
use tempo_runtime::{ActorId, Persist, PersistField, SnapshotCodec, Timer};

use crate::body::{Body, BodySnapshot};
use crate::messages::{Event, SimMsg};
use crate::modulators::{ModulatorField, ModulatorRelease, ReleaseEvent};
use crate::neuron::NeuronActor;
use crate::{BackgroundInput, PeriodicInput, PoissonInput, PulseInput, SignalInput};

/// A neuron, as saved.
#[derive(Debug, Serialize, Deserialize)]
pub struct NeuronSnapshot {
    state: NeuronState,
    synapses: Vec<Synapse>,
    pre: Vec<ActorId>,
    /// Whether it sends along its route. (Earlier versions gave the route a number, which is of no use now.)
    out: Option<u32>,
    timer: Timer,
    background: Own,
}

/// The random input a neuron draws itself, as saved: the last thing, and none in the runs saved before there was any.
#[derive(Debug, Serialize)]
struct Own(Background);

impl<'de> Deserialize<'de> for Own {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self(Background::deserialize(from).unwrap_or_default()))
    }
}

impl Persist<SimMsg, Event> for NeuronActor {
    type State = NeuronSnapshot;

    fn save(&self) -> NeuronSnapshot {
        NeuronSnapshot {
            state: self.state.clone(),
            synapses: self.synapses.iter().collect(),
            pre: self.pre.iter().collect(),
            out: self.sends.then_some(0),
            timer: self.timer.clone(),
            background: Own(self.state.background.clone()),
        }
    }

    fn restore(&mut self, s: NeuronSnapshot) {
        self.state = s.state;
        self.state.background = s.background.0;
        self.synapses = Synapses::new(&self.params.synapses, self.params.is_gated(self.population), s.synapses);
        *self.pre = s.pre.into_iter().collect();
        self.sends = s.out.is_some();
        self.timer = s.timer;
    }
}

/// A signal source, as saved: its encoders and its next sample (its formula and targets are rebuilt from the
/// input file).
#[derive(Debug, Serialize, Deserialize)]
pub struct SignalSnapshot {
    encoders: Vec<spikes_signal::Channel>,
    next: u64,
}

impl Persist<SimMsg, Event> for SignalInput {
    type State = SignalSnapshot;

    fn save(&self) -> SignalSnapshot {
        SignalSnapshot {
            encoders: self.encoders.clone(),
            next: self.next,
        }
    }

    fn restore(&mut self, s: SignalSnapshot) {
        self.encoders = s.encoders;
        self.next = s.next;
    }
}

impl Persist<SimMsg, Event> for Body {
    type State = BodySnapshot;

    fn save(&self) -> BodySnapshot {
        self.save_state()
    }

    fn restore(&mut self, s: BodySnapshot) {
        self.restore_state(s);
    }
}

impl PersistField for ModulatorField {
    type State = Vec<ReleaseEvent>;

    fn save(&self) -> Vec<ReleaseEvent> {
        self.releases().to_vec()
    }

    fn restore(&mut self, releases: Vec<ReleaseEvent>) {
        self.set_releases(releases);
    }
}

/// How a network's actors and fields are saved. (Inputs and modulator release points keep nothing of their own:
/// their timing is in their pending events and random streams, which the runtime saves.)
pub fn snapshot_codec() -> SnapshotCodec<SimMsg, Event> {
    SnapshotCodec::new()
        .actor::<NeuronActor>("neuron")
        .stateless::<PoissonInput>("poisson input")
        .stateless::<PeriodicInput>("periodic input")
        .stateless::<BackgroundInput>("background input")
        .stateless::<PulseInput>("pulse input")
        .actor::<SignalInput>("signal input")
        .actor::<Body>("body")
        .stateless::<ModulatorRelease>("modulator release")
        .field::<ModulatorField>()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::neuron::NetworkParams;

    /// What a neuron was saved as before it could draw random input itself.
    #[derive(Serialize)]
    struct Before {
        state: NeuronState,
        synapses: Vec<Synapse>,
        pre: Vec<ActorId>,
        out: Option<u32>,
        timer: Timer,
    }

    #[test]
    fn a_neuron_keeps_its_own_input_and_one_saved_before_there_was_any_still_loads() {
        let params = Arc::new(NetworkParams {
            neurons: vec![spikes_model::NeuronParams::monostable_integrator(15.0)],
            synapses: Vec::new(),
            record_weights: false,
            weight_events: Arc::default(),
            receptors: vec![Vec::new()],
            releases: vec![None],
            pulls: vec![None],
            modulators: Arc::default(),
            plasticity_schedule: Vec::new(),
        });
        let mut neuron = NeuronActor::new(Arc::clone(&params), 0, [0.0; 3]);
        neuron.state.u = 3.0;
        let s = neuron.save();
        let before = Before {
            state: s.state,
            synapses: s.synapses,
            pre: s.pre,
            out: s.out,
            timer: s.timer,
        };
        let mut loaded = NeuronActor::new(Arc::clone(&params), 0, [0.0; 3]);
        loaded.restore(postcard::from_bytes(&postcard::to_stdvec(&before).unwrap()).unwrap());
        assert_eq!(loaded.state, neuron.state);

        neuron
            .state
            .background
            .start(2_000.0, 0.3, tempo_runtime::SimTime::ZERO, 7);
        let mut loaded = NeuronActor::new(params, 0, [0.0; 3]);
        loaded.restore(postcard::from_bytes(&postcard::to_stdvec(&neuron.save()).unwrap()).unwrap());
        assert_eq!(loaded.state, neuron.state);
        assert!(!loaded.state.background.is_empty());
    }
}
