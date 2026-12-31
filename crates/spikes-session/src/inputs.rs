//! Synthetic inputs of a run: what they are ([`InputSpec`]), and the actors that make them.

use std::collections::BTreeMap;

use spikes_dna::{NetworkDescription, NeuronDescription, NeuronRuns, Placement};
use spikes_network::{
    BackgroundInput, Network, NeuronRef, PeriodicInput, PoissonInput, PulseInput, Runtime, SignalInput,
};
use tempo_runtime::{Partition, SimDuration, SimTime};

use crate::SessionError;
use crate::network::NetworkInfo;

/// A synthetic input running inside the simulation, from the current time on.
pub type InputSpec = InputOf<NeuronRuns>;

/// An [`InputSpec`], with its neurons kept as `T`. (Runs saved by earlier versions have a list of them.)
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum InputOf<T> {
    /// Each event goes to one target chosen at random, at Poisson-distributed times.
    Poisson {
        /// Neurons (by index).
        targets: T,
        /// Mean rate in Hz (over all targets).
        rate_hz: f64,
        /// Input per event in mV.
        mv: f32,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
    },
    /// Every target, every `period`.
    Periodic {
        /// Neurons (by index).
        targets: T,
        /// Interval.
        period: SimDuration,
        /// Input per pulse in mV.
        mv: f32,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
    },
    /// Every target at each of `times` (from the input's start).
    Pulses {
        /// Neurons (by index).
        targets: T,
        /// When, from the input's start.
        times: Vec<SimDuration>,
        /// Input per pulse in mV.
        mv: f32,
    },
    /// A formula sampled in simulated time (`t` in ms from the input's start), encoded, into each channel's neurons.
    Signal {
        /// Each channel's neurons (by index).
        channels: Vec<T>,
        /// The formula (see `spikes_signal::formula`).
        formula: String,
        /// Time between samples.
        sample: SimDuration,
        /// How samples become input.
        encoding: spikes_signal::SampleEncoding,
        /// The noise key (set by [`Session::set_inputs`] from the seed and the source's name).
        key: u64,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
        /// The data files the formula's `data(…)` looks up (those it uses). Part of the spec, so a reset and a
        /// saved run keep them.
        data: Vec<spikes_signal::DataFile>,
    },
    /// [`Self::Poisson`] with the events drawn inside the neurons rather than sent to them: the same random process
    /// (other random numbers), and much less to compute where every neuron gets hundreds of events a second or more.
    /// Neurons that can't (see `spikes_model::Model::draws_background`), and slow sources, get them sent.
    Background {
        /// Neurons (by index).
        targets: T,
        /// Mean rate in Hz (over all targets).
        rate_hz: f64,
        /// Input per event in mV.
        mv: f32,
        /// How long; `None` for ever.
        duration: Option<SimDuration>,
    },
}

/// Below this rate per neuron, in Hz, a neuron doesn't draw its events itself: it would wake to look ahead about as
/// often as they come.
const MIN_BACKGROUND_HZ: f64 = 200.0;

impl<T: Into<NeuronRuns>> InputOf<T> {
    /// The same, with ranges of neurons.
    pub(crate) fn in_runs(self) -> InputSpec {
        match self {
            Self::Poisson {
                targets,
                rate_hz,
                mv,
                duration,
            } => InputOf::Poisson {
                targets: targets.into(),
                rate_hz,
                mv,
                duration,
            },
            Self::Background {
                targets,
                rate_hz,
                mv,
                duration,
            } => InputOf::Background {
                targets: targets.into(),
                rate_hz,
                mv,
                duration,
            },
            Self::Periodic {
                targets,
                period,
                mv,
                duration,
            } => InputOf::Periodic {
                targets: targets.into(),
                period,
                mv,
                duration,
            },
            Self::Pulses { targets, times, mv } => InputOf::Pulses {
                targets: targets.into(),
                times,
                mv,
            },
            Self::Signal {
                channels,
                formula,
                sample,
                encoding,
                key,
                duration,
                data,
            } => InputOf::Signal {
                channels: channels.into_iter().map(Into::into).collect(),
                formula,
                sample,
                encoding,
                key,
                duration,
                data,
            },
        }
    }
}

impl InputSpec {
    /// The neurons it reaches, in lists.
    fn targets(&self) -> &[NeuronRuns] {
        match self {
            Self::Poisson { targets, .. }
            | Self::Background { targets, .. }
            | Self::Periodic { targets, .. }
            | Self::Pulses { targets, .. } => std::slice::from_ref(targets),
            Self::Signal { channels, .. } => channels,
        }
    }

    /// Checks it can run, without starting it.
    pub(crate) fn validate(&self, network: &NetworkInfo) -> Result<(), SessionError> {
        let n = network.neurons.len() as u32;
        let mut ranges = self.targets().iter().flat_map(NeuronRuns::ranges);
        if let Some(beyond) = ranges.find(|range| range.end > n) {
            return Err(SessionError::NotFound(format!("neuron {}", beyond.start.max(n))));
        }
        match self {
            Self::Poisson { rate_hz, .. } | Self::Background { rate_hz, .. }
                if !(rate_hz.is_finite() && *rate_hz > 0.0) =>
            {
                Err(SessionError::Invalid(format!("rate must be positive, not {rate_hz}")))
            }
            Self::Periodic { period, .. } if period.is_zero() => {
                Err(SessionError::Invalid("the period must be positive".into()))
            }
            Self::Signal {
                formula,
                sample,
                channels,
                data,
                ..
            } => {
                if sample.is_zero() {
                    return Err(SessionError::Invalid("the sample interval must be positive".into()));
                }
                let compiled = spikes_signal::Formula::compile(formula)
                    .map_err(|e| SessionError::Invalid(format!("formula: {e}")))?;
                check_data(&compiled, data, channels.len())
            }
            _ => Ok(()),
        }
    }
}

/// Checks that every data file a formula looks up is given, can be read, and has the channels the formula reads
/// (`data("x", t, c)` needs one per channel of the source; `data("x", t)` one; `data("x", t, 3)` four).
fn check_data(
    formula: &spikes_signal::Formula,
    files: &[spikes_signal::DataFile],
    channels: usize,
) -> Result<(), SessionError> {
    use spikes_signal::DataChannel;
    let invalid = |m: String| SessionError::Invalid(m);
    let sets = spikes_signal::DataSets::load(files).map_err(|e| invalid(e.to_string()))?;
    for u in formula.data_uses() {
        let set = sets
            .get(&u.name)
            .ok_or_else(|| invalid(format!("no data file named '{}'", u.name)))?;
        let needed = match u.channel {
            DataChannel::Zero => 1,
            DataChannel::C => channels,
            DataChannel::Fixed(k) => k as usize + 1,
            DataChannel::Computed => 0,
        };
        if set.channel_count() < needed {
            return Err(invalid(format!(
                "data file '{}' has {} channel{}, the source needs {needed}",
                u.name,
                set.channel_count(),
                if set.channel_count() == 1 { "" } else { "s" }
            )));
        }
    }
    Ok(())
}

/// Spawns a synthetic input that starts at `start`. Every node of a cluster has a copy that drives only its own neurons, with
/// what a single source would send them: input to a whole network would otherwise be most of the traffic between nodes.
/// (See `spawn_poisson` for the exception.)
pub(crate) fn spawn_input(
    rt: &mut Runtime,
    net: &Network,
    network: &NetworkInfo,
    description: &NetworkDescription,
    input: InputSpec,
    start: SimTime,
) -> Result<(), SessionError> {
    input.validate(network)?;
    let own = network.ids().those(|id| rt.is_local(id));
    let refs = |neurons: &NeuronRuns| -> Vec<NeuronRef> {
        (neurons.iter().map(|i| NeuronRef::new(network.ids().at(i)))).collect()
    };
    let refs_here = |neurons: &NeuronRuns| refs(&neurons.among(&own));
    let delay = spikes_network::INPUT_DELAY;
    let until = |duration: Option<SimDuration>| duration.map_or(SimTime::MAX, |d| start.saturating_add(d));
    match input {
        InputSpec::Poisson {
            targets,
            rate_hz,
            mv,
            duration,
        } => {
            let source = PoissonInput {
                rate_hz,
                targets: Vec::new(),
                mv,
                delay,
                start,
                until: until(duration),
            };
            spawn_poisson(rt, network, description, &targets, source, refs);
        }
        InputSpec::Background {
            targets,
            rate_hz,
            mv,
            duration,
        } => {
            let hz = rate_hz / targets.len().max(1) as f64;
            let able = hz >= MIN_BACKGROUND_HZ && net.params.may_draw_background();
            let drawing = if able { drawing(description) } else { NeuronRuns::new() };
            let drawn = targets.among(&drawing);
            if !drawn.is_empty() {
                rt.spawn_replicated(BackgroundInput {
                    hz: hz as f32,
                    targets: refs_here(&drawn),
                    mv,
                    delay,
                    start,
                    until: until(duration),
                });
            }
            let sent = if drawn.len() == targets.len() {
                NeuronRuns::new()
            } else {
                targets.among(&others(&drawing, network.neurons.len() as u32))
            };
            if !sent.is_empty() {
                let source = PoissonInput {
                    rate_hz: hz * sent.len() as f64,
                    targets: Vec::new(),
                    mv,
                    delay,
                    start,
                    until: until(duration),
                };
                spawn_poisson(rt, network, description, &sent, source, refs);
            }
        }
        InputSpec::Periodic {
            targets,
            period,
            mv,
            duration,
        } => {
            rt.spawn_replicated(PeriodicInput {
                period,
                targets: refs_here(&targets),
                mv,
                delay,
                start,
                until: until(duration),
            });
        }
        InputSpec::Pulses { targets, times, mv } => {
            let mut times: Vec<SimTime> = times.iter().map(|&t| start.saturating_add(t)).collect();
            times.sort_unstable();
            rt.spawn_replicated(PulseInput {
                targets: refs_here(&targets),
                times,
                mv,
                delay,
            });
        }
        InputSpec::Signal {
            channels,
            formula,
            sample,
            encoding,
            key,
            duration,
            data,
        } => {
            let formula = spikes_signal::Formula::compile(&formula)
                .map_err(|e| SessionError::Invalid(format!("formula: {e}")))?;
            let data = spikes_signal::DataSets::load(&data).map_err(|e| SessionError::Invalid(e.to_string()))?;
            rt.spawn_replicated(SignalInput {
                channels: channels.iter().map(refs_here).collect(),
                formula,
                encoding,
                sample,
                key,
                delay,
                start,
                until: until(duration),
                data,
                encoders: Vec::new(),
                next: 0,
            });
        }
    }
    Ok(())
}

/// Spawns the random input that the description gives neurons all the time (`background`), when the network is built.
/// It isn't among the run's inputs: a network built again from the description has it again.
pub(crate) fn spawn_background(
    rt: &mut Runtime,
    net: &Network,
    network: &NetworkInfo,
    description: &NetworkDescription,
) -> Result<(), SessionError> {
    for b in &description.background {
        let input = InputSpec::Background {
            targets: b.neurons.clone(),
            rate_hz: b.rate_hz * b.neurons.len() as f64,
            mv: b.input_mv as f32,
            duration: None,
        };
        spawn_input(rt, net, network, description, input, SimTime::ZERO)?;
    }
    Ok(())
}

/// Spawns `source` with these targets.
///
/// Every event goes to one of all targets. So every node goes through all events, and has to know all targets. In a network
/// divided by area, each of its partitions has a source of its own for its targets instead, which sends them as much.
/// Together they are the same random process, with other random numbers, and each is only where its neurons are.
fn spawn_poisson(
    rt: &mut Runtime,
    network: &NetworkInfo,
    description: &NetworkDescription,
    targets: &NeuronRuns,
    source: PoissonInput,
    refs: impl Fn(&NeuronRuns) -> Vec<NeuronRef>,
) {
    if description.placement != Placement::ByArea {
        rt.spawn_replicated(PoissonInput {
            targets: refs(targets),
            ..source
        });
        return;
    }
    for (partition, neurons) in by_partition(rt, network, targets) {
        rt.spawn_in_with(partition, || PoissonInput {
            rate_hz: source.rate_hz * neurons.len() as f64 / targets.len() as f64,
            targets: refs(&neurons),
            ..source
        });
    }
}

/// These neurons by partition, in their order.
fn by_partition(rt: &Runtime, network: &NetworkInfo, neurons: &NeuronRuns) -> BTreeMap<Partition, NeuronRuns> {
    let mut found: BTreeMap<Partition, NeuronRuns> = BTreeMap::new();
    for range in neurons.ranges() {
        let stretches = network.ids().stretches_from(range.start);
        for (some, first) in stretches.take_while(|(some, _)| some.start < range.end) {
            let partition = rt.partition_of(first).expect("neurons aren't replicated");
            let some = some.start..some.end.min(range.end);
            found.entry(partition).or_default().push_range(some);
        }
    }
    found
}

/// The neurons (ascending) that can draw random input themselves.
fn drawing(description: &NetworkDescription) -> NeuronRuns {
    let draws = |n: &NeuronDescription| spikes_model::Model::draws_background(&n.params, &n.receptors);
    let mut found = NeuronRuns::new();
    for (neuron, i) in description.neurons.listed().iter().zip(0..) {
        if draws(neuron) {
            found.push(i);
        }
    }
    for p in description.neurons.populations().filter(|p| draws(p.template)) {
        found.push_range(p.first..p.first + p.count);
    }
    found
}

/// All of `n` neurons that aren't in this list (ascending).
fn others(neurons: &NeuronRuns, n: u32) -> NeuronRuns {
    let (mut others, mut next) = (NeuronRuns::new(), 0);
    for range in neurons.ranges() {
        others.push_range(next..range.start);
        next = range.end;
    }
    others.push_range(next..n);
    others
}
