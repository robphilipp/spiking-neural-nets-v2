# Spikes on tempo: sessions, runs and live frames

`spikes-network` turns a `.boo` description into tempo actors: neurons, input actors and modulator fields.
`spikes-session` wraps a built runtime in a **session**, which can be built, run, paused, stepped, stopped, inspected,
viewed live and recorded. `spikes-server` (or the desktop app) exposes sessions to the UI.

## A session's parts

![A session's parts](img/session-parts.png)

## What a connection takes

Connections are nearly all of a large network, so each keeps only what its parameters use. Nothing is rounded for that:
results are those of a network that keeps everything.

| Part of a connection | Bytes | Where |
| --- | --- | --- |
| Synapse, fixed | 4 | `Synapses` in `crates/spikes-model/src/synapses.rs` |
| Synapse with stochastic release | 20 | |
| Synapse with STDP | 16 | |
| Synapse with both | 24 | |
| Sender | 4 | `Senders` in `crates/spikes-network/src/senders.rs` |
| Place in the sender's route | 8 if the sender's connections on that shard have the same delay, otherwise 12 | `Edges` in `crates/tempo-runtime/src/route.rs` |

The alpha rule, three-factor learning, and weight decay, noise or normalization add 4 or 8 bytes each. A neuron's
synapses are numbered in the order they were made, and stored in *runs* with the same parameters: a new kind of synapse
starts a run. So a neuron with a few kinds, one after the other, has a few runs. If kinds alternate from synapse to
synapse, each of them is a run (12 to 24 bytes more). The weight that a synapse relaxes toward or is normalized to, its
equilibrium, is kept once per run while it is the same for all, or 4 bytes each.

## Starting and running

![Starting, running and stopping a run](img/run-sequence.png)

## From events to the UI's charts

![From events to the UI's charts](img/events-to-charts.png)

The frame header's **behind the clock** (`lag_ms`) is the clock's horizon minus the simulated time the frame
reaches. It is measured only while a run goes. A run's clock keeps its mapping after the simulation stops, so after
the end, frames carry the lag the run last had.

## Code map

| Concern | Where |
| --- | --- |
| Building actors from a description | `crates/spikes-network/src/build.rs` |
| Neuron and input actors, messages, events | `crates/spikes-network/src/{neuron,inputs,messages}.rs` |
| Synapses in memory, and what happens at a spike | `crates/spikes-model/src/{synapses,synapse,neuron,at_spike}.rs` |
| Signals at a neuron, many in a row | `crates/spikes-model/src/signals.rs` |
| Session phases, start / stop / pause / step | `crates/spikes-session/src/session.rs` |
| Frame aggregator, viewers, level of detail | `crates/spikes-session/src/viewer.rs` |
| Frame format | `crates/spikes-api/src/frame.rs` |
| UI side | `apps/spikes-ui/src/{live,runGate,chartSettings}.ts` |
