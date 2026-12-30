//! A body that bends as the network's muscles pull (`body`, and neurons' `muscle`). So far the simulation doesn't use it: it's
//! for drawing the body.

use crate::NeuronRuns;

/// How a body bends, and the neurons that are its muscles.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Body {
    /// How long a muscle keeps pulling after a spike, in ms: the time constant with which its pull fades (`pull_time`).
    pub pull_ms: f64,
    /// The time constant with which the body follows its muscles, in ms (`follow_time`).
    pub follow_ms: f64,
    /// How much more one side fires than the other, in Hz, to bend it `tanh(1)`, about 3/4, of the most it can
    /// (`full_difference`).
    pub full_difference_hz: f64,
    /// The most it bends, in radians over its whole length (`most_bend`).
    pub most_bend: f64,
    /// Its muscles: those with the same settings together, in order of their first neurons. There are some on each side.
    pub muscles: Vec<Muscles>,
}

/// Neurons that are muscles with the same settings.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Muscles {
    /// Which side of the body they pull on (`side`).
    pub side: BodySide,
    /// How strongly each pulls, times the usual (`strength`).
    pub strength: f64,
    /// Which neurons they are, in ascending order.
    pub neurons: NeuronRuns,
}

/// A side of a body.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BodySide {
    /// Its back.
    Back,
    /// Its belly.
    Belly,
}
