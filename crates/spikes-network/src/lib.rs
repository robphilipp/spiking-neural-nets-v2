//! Spiking networks on the `tempo` runtime.
//!
//! - [`messages`]: the message enum [`SimMsg`], events [`Event`], and typed handles ([`NeuronRef`], [`Tell`]).
//! - [`neuron`]: the neuron actor, a thin adapter between messages and `spikes-model`.
//! - [`senders`]: which neuron each synapse comes from.
//! - [`body`]: the body that muscles bend and neurons feel.
//! - [`inputs`]: Poisson and periodic input actors.
//! - [`modulators`]: neuromodulator releases and concentrations.
//! - [`build`]: builds a runtime network from a parsed `.boo` description.
//! - [`ids`]: which actor each neuron is.
//!
//! ```no_run
//! use spikes_network::{BuildOptions, Runtime, build};
//! use tempo_runtime::{RuntimeConfig, SimDuration, SimTime};
//!
//! let description = spikes_dna::parse(&std::fs::read_to_string("ring.boo").unwrap()).unwrap();
//! let mut rt = Runtime::new(RuntimeConfig::default());
//! let network = build(&mut rt, &description, &BuildOptions::default());
//! # let _ = network;
//! rt.run_until(SimTime::from_start(SimDuration::from_secs(1)));
//! ```

mod areas;
pub mod body;
pub mod build;
mod connect;
pub mod ids;
pub mod inputs;
mod locations;
pub mod messages;
pub mod modulators;
mod near;
pub mod neuron;
pub mod senders;
pub mod snapshot;
mod steps;

pub use areas::{LEAST_PARTITIONS, partitions};
pub use build::{BuildOptions, Network, NewConnection, build, pinned_work};
pub use ids::NeuronIds;
pub use inputs::{
    BackgroundInput, INPUT_DELAY, PeriodicInput, PoissonInput, PulseInput, SignalInput, direct_delay,
    direct_delay_between_nodes,
};
pub use messages::{
    Event, InputMsg, InputRef, ModulatorMsg, ModulatorRef, NeuronMsg, NeuronRef, Ref, ReplayMsg, SimMsg, Tell,
};
pub use modulators::{ModulatorField, ModulatorKind, ModulatorRelease, ReleaseEvent};
pub use neuron::{NetworkParams, NeuronActor};
pub use senders::Senders;
pub use snapshot::snapshot_codec;

/// A runtime for spiking networks.
pub type Runtime = tempo_runtime::Runtime<SimMsg, Event>;
