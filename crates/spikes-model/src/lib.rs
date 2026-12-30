//! The spiking neuron model as plain Rust: no actors, no threads.
//!
//! Every equation is a function over plain data (plus a random-number generator where the model is stochastic),
//! so each can be tested on its own, and the actor layer (`spikes-network`) only has to turn results into
//! messages. Potentials are in mV, times in ms (see [`units`]).
//!
//! - [`neuron`]: monostable and bistable integrators and resonators; [`neuron::Model::on_input`] and
//!   [`neuron::Model::on_wakeup`] are the per-event updates.
//! - [`background`]: random input that a neuron draws itself, instead of getting it as messages.
//! - [`synapse`]: weights (decay, limits, stickiness, noise), stochastic release, STDP traces.
//! - [`stdp`]: the learning rules.
//! - [`intrinsic`]: intrinsic plasticity, with optional homeostasis.
//! - [`modulation`]: neuromodulator receptors and their effects.
//! - [`crossing`]: predicting threshold crossings between events.
//! - [`currents`]: slow synaptic currents (NMDA-like) and adaptation, for integrators.
//! - [`grid`]: many neurons computed together in equal steps of time, instead of one at a time.
//!
//! The model follows the documented v1 model (wiki, `dna-defs.md`, paper), not v1's code where the two differ;
//! the differences are listed in `docs/plans/neurons/README.md`.

mod at_spike;
pub mod background;
pub mod crossing;
pub mod currents;
pub mod grid;
pub mod intrinsic;
pub mod modulation;
pub mod neuron;
pub mod signals;
pub mod stdp;
pub mod synapse;
pub mod synapses;
pub mod units;

pub use background::Background;
pub use currents::{Adaptation, SynapticCurrent, VoltageGate};
pub use intrinsic::{Homeostasis, IntrinsicParams};
pub use modulation::{MAX_TARGETED_RECEPTORS, Modulators, NoModulators, Pulse, Receptor, ThreeFactor};
pub use neuron::{
    Input, Model, NeuronKind, NeuronParams, NeuronState, Outcome, Phase, Resonance, Transition, Wakeup, WeightChange,
};
pub use signals::Signals;
pub use stdp::{AlphaStdp, ExponentialStdp, InhibitoryStdp, LearningRule, PostTrace, TripletStdp};
pub use synapse::{
    Normalization, Release, Scaling, ShortTerm, Sign, Stickiness, Synapse, SynapseParams, WeightDecay, WeightLimit,
};
pub use synapses::Synapses;
