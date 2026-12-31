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
| Place in the sender's route | 8 | `Edges` in `crates/tempo-runtime/src/route.rs` |

The alpha rule, three-factor learning, and weight decay, noise or normalization add 4 or 8 bytes each. A neuron's
synapses are numbered in the order they were made, and stored in *runs* with the same parameters: a new kind of synapse
starts a run. So a neuron with a few kinds, one after the other, has a few runs. If kinds alternate from synapse to
synapse, each of them is a run (12 to 24 bytes more). The weight that a synapse relaxes toward or is normalized to, its
equilibrium, is kept once per run while it is the same for all, or 4 bytes each.

## A time grid

With `time_step` in the network's description (or `BuildSettings::time_step`, `--time-step` in the CLI) all neurons go
through short steps of time together, instead of each through its own signals at their exact times. `Grid` in
`crates/spikes-model/src/grid.rs` has the same equations as `Model`, for 16 connections or neurons at a time, on numbers
that lie in memory in the order they are needed. That is about four times as fast for large networks in which all neurons
are active, and slower for small, quiet ones, since every neuron is computed at every step.

Results aren't those of an exact run spike by spike, but rates are the same to a percent or two at 0.1 ms, and they are
the same to the last bit on any number of shards and machines, and wherever a run stops. (On a cluster each node knows
only the connections onto its own neurons, so once built, the nodes tell each other whether they can use the grid: all
do, or none does.) What the grid can't compute (`why_not` in `grid.rs`, `crates/spikes-network/src/steps.rs` and
`build.rs`) keeps the whole network from it: then it runs exactly, as without `time_step`, and
`NetworkInfo::not_in_steps` says why. While a run goes, and no longer, the states of neurons and connections are in memory
twice: the grid takes 24 bytes per connection.

## Starting and running

![Starting, running and stopping a run](img/run-sequence.png)

## From events to the UI's charts

![From events to the UI's charts](img/events-to-charts.png)

The frame header's **behind the clock** (`lag_ms`) is the clock's horizon minus the simulated time the frame
reaches. It is measured only while a run goes. A run's clock keeps its mapping after the simulation stops, so after
the end, frames carry the lag the run last had.

**Weights** go another way at first. Learning changes them a million times a second or more, and to emit an event for each
change takes longer than the change itself. Only a recording has the neurons do that. For charts of the weights, each shard
compares its synapses' weights with a copy of what was last told, between two windows, and emits an event for each that is
different. It does so as often as a chart takes frames, less often if they don't fit in its bytes per second, for at most a
twentieth of the time, and once more when a run ends. So a chart shows where the weights have come to, not each step on the
way. The copy takes 4 bytes per synapse and is there only while such a chart is open.

**The whole run** doesn't come in frames at all. Frames have the last moments, in as much detail as fits. Beside them,
every spike is counted on the shard that made it, from the run's start, whether anyone looks or not: by tile (a few
neighbors of one population; a network has about 256 tiles, or more so that none has over 1,000 neurons) and by 10 ms.
The counts stay in memory, packed, as long as the built network. A chart asks for as many rows and columns as it draws
(`getOverview`), of the whole run or a part, and the counts are added up to those. On a cluster each node keeps and adds
up its own neurons' counts, so what crosses the network depends on the size of the picture, not on that of the network or
the length of the run. The narrowest counts may take 256 MB on each node, which is hours of a network of thousands of
neurons; then the oldest go, and that long ago 100 ms is the finest there is. A replay's counts are made from its
recording.

**The latest spikes** also stay one by one, on the node that made them: 8 bytes each, up to 256 MB, then the oldest go.
Nothing of them crosses the network until somebody asks. `getSpikes` has those of a part of the run, or only how many
there are if they are more than asked for. `saveMoment` writes them into a recording, in pieces, while the run goes on. A
recording made so has the spikes, the trials, and the synapses with their weights at that time (up to 5 million); its
`run.arrow` says from when until when it lasts, and its replay begins there.

**A trigger** (`setTrigger`) has a run save such moments by itself. A thread beside the run looks at the counts five times
a second, 100 ms by 100 ms, so it misses nothing however fast the run is. When the rate gets too high it says so
(`momentDue`), waits until the run is past the end of the moment, and saves it (`momentSaved`). At the end of a run it
saves what is still due before the run counts as over. None of this changes the run: it only reads.

**Saving a run** (`saveRun`, or `setAutoSave` for every so many minutes) writes the state of every partition, piece by
piece, into one file. During a run, the shards agree at the barrier between two windows that they save there. They *meet*:
everything sent before has arrived. Each writes its partitions, they meet again, and go on. The clock is held in between. On a
cluster the nodes meet too, and each writes a file of its own; the coordinator collects those while the run goes on. In
lockstep all nodes are at the same time anyway. At best effort those behind first run to where the furthest one is, without
waiting for the clock.

**Going on after a failure** (`goOn`): a session remembers its saves, and how far the recording had got at each: the number of rows
in every table (`Marks`), taken where the shards meet, too. On a cluster the save comes with a copy of the other nodes'
parts up to there, or of what's new since the last save. When a run fails, the session knows its last save, when it was to end, and at
which speed. `go_on` builds the network on the nodes that answer, reads the save, cuts the recording's tables back to its marks
(what other nodes recorded is added at the end, as ever), and starts again until the same time. If a machine is lost while its part is
being copied for a save, only the save before has all of the recording: then that one counts as the last. The counts for the picture
of the whole run are in the save itself.

## Code map

| Concern | Where |
| --- | --- |
| Building actors from a description | `crates/spikes-network/src/build.rs` |
| Neuron and input actors, messages, events | `crates/spikes-network/src/{neuron,inputs,messages}.rs` |
| Synapses in memory, and what happens at a spike | `crates/spikes-model/src/{synapses,synapse,neuron,at_spike}.rs` |
| Signals at a neuron, many in a row | `crates/spikes-model/src/signals.rs` |
| Neurons and connections computed in steps of time | `crates/spikes-model/src/grid.rs`, `grid/kernels.rs`, `crates/spikes-network/src/steps.rs` |
| Session phases, start / stop / pause / step | `crates/spikes-session/src/session.rs` |
| Frame aggregator, viewers, level of detail | `crates/spikes-session/src/viewer.rs` |
| Weights for viewers, without an event per change | `crates/spikes-session/src/weights.rs` |
| The whole run at a glance, counted as it goes | `crates/spikes-session/src/overview.rs` |
| The latest spikes, one by one | `crates/spikes-session/src/recent.rs` |
| Moments saved after they happened, and triggers | `crates/spikes-session/src/moments.rs` |
| Files of saved runs, and runs that save themselves | `crates/spikes-session/src/{pieces,saves}.rs`; at the barrier: `save_here` in `crates/tempo-runtime/src/shard.rs` |
| Going on after a failure, and recordings that go on | `crates/spikes-session/src/{going_on,parts}.rs`; cutting tables: `crates/spikes-record/src/recorder.rs` |
| Frame format | `crates/spikes-api/src/frame.rs` |
| UI side | `apps/spikes-ui/src/{live,overview,moments,runGate,chartSettings}.ts` |
