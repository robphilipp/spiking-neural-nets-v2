# Plan: a billion neurons, a trillion connections

Status: **reviewed, first decisions made** ([below](#decisions)), 2026-12-28. Built so far: the outside input without
messages, as an option, and [cheap events](#cheap-events-are-built), after [a prototype](#what-the-prototype-showed). The plan builds on the early
design note [actors/08](../actors/08-scaling-to-billions.md) and replaces its estimates with measurements of
today's engine. What can be dropped from today's calculations is in [pruning.md](pruning.md).

## Short answers

- **Would the coordinator be overwhelmed?** Yes. Today every spike goes to it. At this size that is 5 billion spikes
  per simulated second, 80 GB. It isn't the only thing that breaks: [five others](#what-breaks-today) do too.
- **Do all events need to be stored?** No. Keep summaries of everything, and full detail only where somebody looks or
  something happens. A run repeats exactly, so detail that wasn't kept can be computed again from a checkpoint.
- **Can events stay on the machine that made them, with a dashboard fed separately and more slowly?** Yes, that is the
  core of this plan. The simulation never waits for the dashboard.
- **ClickHouse?** A good fit for the summaries, as an option. Raw spikes should stay in files on each node: no
  database has to keep up with the simulation then, and small runs don't need one at all.
- **Is storage the main obstacle?** No. Computing is. At today's cost per event, 128 machines with 64 cores each would
  need about 5 minutes for one simulated second. The plan's first goal is about 1 minute, and it has to get faster
  from there.

## The size of it

10⁹ neurons, 10³ connections each, 5 spikes per second:

| | Amount |
| --- | --- |
| Spikes | 5·10⁹ per simulated second |
| Connection events (a spike arriving at one connection) | 5·10¹² per simulated second |
| Memory for connections, today (72 bytes each, 108 while building) | 72 TB, 108 TB while building |
| The same at 12 bytes each | 12 TB |
| Computing, today (0.5 µs per connection event) | 2.5 million core-seconds per simulated second |
| The same at 0.1 µs | 0.5 million |

Time for one simulated second:

| Machines (64 cores each) | Today's cost per event | At 0.1 µs |
| --- | --- | --- |
| 32 | 20 min | 4 min |
| 128 | 5 min | 1 min |
| 512 | 76 s | 15 s |
| 7,800 | 5 s | 1 s (real time) |

**This leaves out the random input from outside.** At the 2,700 events per neuron and second that our sheets use, it
would add half as much again. It can be computed without events: see
[pruning.md](pruning.md#1-the-outside-input-88-of-all-events).

So real time needs a supercomputer. A simulated minute in about an hour, on 128 machines, is a realistic first goal.
It is too slow to stay with: see [faster than that](#faster-than-that).

**Where the numbers come from.** Measured on a 4-core machine with 15 GB, release build:

- 0.5-0.6 µs per connection event for fixed connections (10,000 neurons with 1,000 connections each, 8 Hz), and as
  much for `h6-a`, which has more to compute per event but fits better into the processor's cache.
  [actors/08](../actors/08-scaling-to-billions.md) had assumed 0.025 µs.
- About 0.85 KB per neuron and 108 bytes per connection at the peak while building.
- 0.04-0.07 µs per event in a separate test program that stores 8 bytes per connection and handles each neuron's
  events together, at their exact times. Its cells are simpler than ours (no slow currents, no failing signals), hence
  the more careful target of 0.1 µs.

**What others have reached** (from summaries, not checked in the papers):

| Simulation | Size | Machine |
| --- | --- | --- |
| [NEST, 2013](https://www.riken.jp/en/news_pubs/research_news/pr/2013/20130802_1/) | 1.7·10⁹ neurons, 10¹³ connections | 82,944 processors, 40 min per simulated second |
| [NEST GPU, 2025](https://arxiv.org/abs/2512.09502) | 2.3·10⁸ neurons, 2.6·10¹² connections | 1,024 GPUs |
| [Digital Twin Brain, 2023](https://arxiv.org/pdf/2308.01241) | 8.6·10¹⁰ neurons, 4.8·10¹³ connections | 14,012 GPUs |

So it can be done. NEST, too, first had to get rid of everything on a node that grows with the whole network ([Jordan
et al. 2018](https://pmc.ncbi.nlm.nih.gov/articles/PMC5820465/)).

## What breaks today

| | Today | At 10⁹ neurons | Where |
| --- | --- | --- | --- |
| 1. Events | All spikes go to the coordinator, which shows and records them | 80 GB per simulated second into one machine | `Forwarder` in `spikes-session/src/cluster.rs`, `spikes-record` |
| 2. Building | Every node goes through all neurons, whatever its share | About 260 GB on every node (measured: 270 MB on a node with 1.6% of a million neurons) | `spikes-network/src/build.rs`, positions in `spikes-dna` |
| 3. Connections | 72 bytes each: 48 of state, 8 for the sender, 16 for the route | 72 TB | `spikes-model/src/synapse.rs`, routes in `tempo-runtime` |
| 4. Computing | One event at a time in time order, so nearly each one waits for memory | 2.5 million core-seconds | `tempo-runtime/src/shard.rs`, `spikes-model/src/neuron.rs` |
| 5. Check-ins | The coordinator collects a report from every node and answers each one, at every check-in. One connection between every two nodes | 128 nodes: 16,384 numbers per check-in, about 1,000 check-ins per simulated second, 8,128 connections | `tempo-cluster/src/link.rs`, `transport.rs` |
| 6. Failures | A node that fails ends the run. Snapshots are put together on the coordinator | A long run on 128 machines will meet a failure; a snapshot is over 12 TB | `Request::SaveState` |

Also: 64 partitions limit a cluster to 64 shards in all, and neuron numbers of 32 bits end at 4.3·10⁹. The second is
enough here.

**Already right:** connections are made on the receiver's node from random numbers of their own, a spike crosses the
network once per node and is spread there, actors are found by block, viewers get less detail when zoomed out, and
results don't depend on the number of nodes.

## The design: three separate paths

```
 spikes        node ───── node ───── node        directly, only to nodes with a receiver
 control       node ─ group ─ coordinator         a tree: check-ins, clock, commands. No events
 observation   node ─ local store ─ summaries ─ dashboard     separate and slower; may skip detail, never slows the run
```

### Observation: what is kept, and where

| Level | What | Kept | Size for 10⁹ neurons |
| --- | --- | --- | --- |
| Summaries | Spikes per tile of about 1,000 neurons and 10 ms, the same per region and for the whole network; rates, weights as distributions, speed and lag | Always, for the whole run | About 0.1 GB per simulated second |
| Recent spikes | Every spike, on the node that made it | The last seconds or minutes, then overwritten | 21 GB per simulated second, 170 MB on each of 128 nodes |
| Chosen detail | Every spike, potential and weight change of chosen neurons, regions or times | As long as wanted | As chosen |
| Checkpoints | The full state | Every few simulated seconds or minutes | 12 TB or more each, spread over the nodes |

- **Every weight change can't be kept**: 40 TB per simulated second. Weights are read from checkpoints, or followed
  for chosen connections.
- **Zooming in** asks the node that has the neurons. It answers from its recent spikes, exact to the nanosecond. If
  they are gone, the dashboard offers to compute that stretch again from the checkpoint before it.
- **Triggers** keep detail by themselves. For example, when a region passes 50 Hz, each node keeps its recent spikes
  from 2 s before to 2 s after. A seizure is then recorded in full although nobody was looking.
- **Under load** a node first drops recent spikes, then makes summaries coarser. The dashboard says what is missing.
  The simulation doesn't wait.
- **Small runs stay as they are**: all spikes, recorded in full. The switch happens by size, or by hand.

### ClickHouse, or files?

Measured with ClickHouse 26.12 running inside a program on this 4-core machine, with 30 million random spikes of a
million neurons:

| | Rows per second taken in | Size per spike |
| --- | --- | --- |
| Every spike, exact time | 12 million | 4.3 bytes (16 in our Arrow files) |
| Every spike, to 10 µs | 12 million | 2.4 bytes |
| Summaries of 1,000 neurons and 10 ms | from 69 million spikes per second | 0.02 bytes |

The rate of the whole network over 6 s took 3 ms from the summaries. All spikes of one tile for 1 s took 4 ms.

**Recommendation:**

- **Recent spikes and chosen detail: files on each node** (Arrow, then Parquet, which we write already).
- **Summaries: a store behind an interface,** with two versions. Files are the default. ClickHouse is for clusters and
  for long runs that are compared with each other. It can also read the Parquet files.
- **Not ClickHouse for every spike.** It could probably keep up at the slow speeds above, spread over several
  machines. But it adds a system that must keep up, for data hardly anyone reads.

## What the prototype showed

The prototype ran a network neuron by neuron (phase 4). No spike reaches another cell
sooner than the shortest delay. So at the start of a window of that length, everything that arrives in it is known, and
each cell goes through all its events of the window at their exact times.

**Every spike, every weight and every cell's state came out the same as today**, in all networks tried. Per arriving
signal, on one core:

| | Today | Prototype |
| --- | --- | --- |
| Fixed connections (1,000 per cell, 10 million) | 0.40 µs | **0.10-0.11 µs** |
| The same with 40 million, far more than the cache holds | | 0.115 µs |
| Connections with a simple learning rule | 0.47 µs | **0.13 µs** |
| `h6-a`'s connections: they learn, fail at random, and most feed slow currents | 0.48 µs | **0.18 µs** |
| `h6-a` in heavy activity (36 Hz) | 0.54 µs | 0.19 µs |

- **Most of the gain** comes from fetching connections from memory ahead of use, which works only when it is known what
  comes next.
- **Four cores at once are as fast each as one alone.** Tried with separate networks: the prototype itself uses one.
- **A cell of `h6-a` also costs something by itself**, for its outside input and slow currents: 0.17 ms per simulated
  second, as much as 1,000 signals.

**What it means for the first goal** (0.1 µs, about a minute per simulated second for 10⁹ neurons on 128 machines):
reached with fixed connections (67 s). With cells and connections like those of `h6-a` it would take about 130 s.
The connections still have their present size here. Making them small (phase 3) is the next step for speed too, because
less has to come from memory.

## Cheap events are built

On the branch `claude/events-by-neuron`, the engine itself now works like the prototype, which it replaces, with several
threads, input files, modulators, recording, saved states and clusters. Every spike and every change of a weight is the
same as before, in all recordings compared. Time needed (2026-12-29):

| | Before | Now | |
| --- | --- | --- | --- |
| t10 in its seizure, 4 threads, 1 s | 29.4 s | 7.2 s | 4.1 times as fast |
| t10 in normal activity, 4 threads, 1.5 s | 3.8 s | 2.5 s | 1.5 times |
| Fixed connections (1,000 per cell), 1 thread, 0.2 s | 5.6 s | 1.8 s | 3.1 times: 0.36 to 0.115 µs per signal |
| The same, 4 threads | 1.29 s | 0.52 s | 2.5 times |
| `h6-a` with its outside input drawn in the cells, 1 thread, 1 s | 2.29 s | 1.36 s | 1.7 times |
| `h6-a` with input as messages, 1 thread, 0.3 s | 1.74 s | 1.14 s | 1.5 times |
| All cells releasing a modulator, 200 times per ms, 50 ms | 1.07 s | 0.92 s | 1.2 times |

- **The more signals a cell gets, the more it gains**: its state is fetched once for all of them.
- **Short delays gain less.** With a shortest delay of 50 µs instead of 0.5 ms, `h6-a` is 1.2 times as fast. Under 20 µs,
  the engine works as before.
- **One thing looks different**: a watched cell that draws its own outside input shows its potential at each of these
  events, not only when it checks on itself. That gives more points on the chart, on the same curve.

## Phases

Each phase is useful by itself, and stops if its test fails.

| Phase | What changes | Test |
| --- | --- | --- |
| **0. Prune and measure** | [pruning.md](pruning.md). Benchmarks for time per event, bytes per neuron and per connection, run with the tests | The numbers above come out of one command |
| **1. Observation path** | Each node summarizes and stores its own spikes. The dashboard reads summaries, and asks nodes for detail. Triggers | The coordinator's traffic stays the same when the network grows 10 times. Stopping the dashboard's machine doesn't slow the run |
| **2. Nothing on a node grows with the whole network** | Neurons given by rules (population, number) instead of lists. Positions computed when needed. Thousands of partitions instead of 64 | 10⁸ neurons without connections on 8 nodes: each uses memory for its share only |
| **3. Small connections** | Fixed ones 8 bytes, learning ones 12-16. Which ones learn is set for each type of connection, as now. State that a network doesn't use isn't stored | Same spikes and weights as before for all example networks, or the differences listed (smaller numbers round differently) |
| **4. Cheap events** ([built](#cheap-events-are-built)) | Each neuron's events of one time window handled together, at their exact times. Spikes stored by sender, so one spike runs through memory once | Every spike and weight the same as today ([shown](#what-the-prototype-showed)). The next speed goal |
| **5. Communication** | Check-ins through a tree. Connections only between nodes that exchange spikes | 128 simulated nodes: check-ins take less than 5% of the time |
| **6. Checkpoints** | Each node saves its own part, all at the same simulated time. Restart on another number of nodes | Kill a node, restart, get the same spikes |
| **7. Faster still** | GPUs for the cells and connections. Perhaps fixed connections computed again at each spike instead of stored | A prototype of one node's share: at least 5 times faster than the same node without it |

**Order.** 0 and 1 first: they also help today's networks, and change results only where a network asks for the new
outside input. The prototype of 4 came early because speed is what matters most. 3 and 4 are built together, as the way
connections are stored decides how fast events are. 2 is needed from about 10⁷ neurons, 5 from about 16 nodes, 6 before
the first long run on many machines.

**Phase 2 has a catch.** To find a cell's neighbors without a list of all positions, positions must be drawn area by
area. That puts neurons in other places than today. So existing networks keep the present way, and large ones ask for
the new one.

## Milestones

At 5 Hz and 1,000 connections per neuron, with phases 0-4 done:

| Neurons / connections | Connections' memory | Machine | One simulated second |
| --- | --- | --- | --- |
| 10⁶ / 10⁹ | 12 GB (today 72, 108 while building) | One Mac, 8 cores | About 1 min (today 5) |
| 10⁷ / 10¹⁰ | 120 GB | 4 machines of 32 cores | About 40 s |
| 10⁸ / 10¹¹ | 1.2 TB | 16 machines of 64 cores | About 50 s |
| 10⁹ / 10¹² | 12 TB | 128 machines of 64 cores | About 1 min |

**Cost of the last one:** at an assumed $3.50 per machine and hour (prices not checked), 128 machines cost about $450
per hour. That is about one simulated minute.

**Traffic between the 128 nodes** is no obstacle, even if connections go anywhere: about 40 GB per node and simulated
second, or 0.7 GB/s at that speed. With wiring that is mostly local, as in the sheet, it is a small part of that.

## Faster than that

A minute per simulated second is where to start, not where to end. What can make it faster, for 10⁶ neurons on one Mac
with 8 cores:

| | One simulated second |
| --- | --- |
| Today | About 5 min |
| First goal: 0.1 µs per event | About 1 min |
| The prototype, everything like `h6-a` | About 130 s |
| The prototype, fixed connections | About 65 s |
| 0.05 µs, as in the test program | About 30 s |
| The same in a calm sheet, at 2 Hz instead of 5 | About 12 s |
| Real time at 5 Hz | Needs 0.0016 µs per event, 60 times less than the first goal |

- **More machines** help in proportion, as long as check-ins stay cheap (phase 5).
- **GPUs** are what others use at this size. How much they would gain with our cells and exact times isn't known, so
  phase 7 starts with a prototype.
- **Smaller networks are fast sooner.** In real time on 8 cores, with 1,000 connections each at 5 Hz: about 3,000
  neurons today, 16,000 at the first goal, 32,000 at 0.05 µs.

**Proposed next goal: half of what the prototype needs.** 0.05 µs per event for fixed connections and 0.09 µs for those
of `h6-a`, on one core. That is about 30 and 70 s for 10⁶ neurons on one Mac, and the same for 10⁹ on 128 machines. The
way there is phase 3: 8 to 16 bytes per connection instead of 64 in the prototype. The test program with 8 bytes needed
0.04-0.07 µs. Beyond that, GPUs.

## Risks

- **Half the prototype's cost is a target, not a measurement.** The test program that came close is simpler than our
  cells.
- **Learning costs more** than fixed connections, in memory and time. Not all will learn. With the mix of `h6-a`,
  where 58% do (those onto excitatory cells), 10¹² connections take about 12.6 TB at 16 bytes for a learning one,
  instead of 16 TB if all did.
- **Activity decides the price.** A seizure at 200 Hz costs 40 times as much as 5 Hz. A run needs a limit at which it
  stops or saves its state.
- **Slow experiments.** A setting that needs many tries should be found in small networks first.

## Decisions

Made on 2026-12-28:

1. **A minute per simulated second is too slow, but a good starting goal.** So speed comes first in the order of the
   phases.
2. **Each neuron's events are handled together** (phase 4). Spikes and weights stay exactly the same.
3. **Not all connections learn.** Which ones is set for each type of connection. The sizes here assume the mix of
   `h6-a`: those onto excitatory cells learn, those onto inhibitory cells are fixed.
4. **The outside input without messages** may be built as an option. It is, on the branch `claude/background-input`:
   each cell draws its own random events, which takes 2.5 times less computing for `h6-a`. See
   [pruning.md](pruning.md).

Still open:

5. **The next speed goal:** [half of what the prototype needs](#faster-than-that)?
6. **ClickHouse as an option for summaries, files as the default:** agreed?
