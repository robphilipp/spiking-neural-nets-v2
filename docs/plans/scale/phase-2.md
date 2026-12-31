# Phase 2: a machine holds only its own share

Status: **steps 1 to 4 are built** and in `main`, 2026-12-30. Step 5 is built on the branch `claude/areas`, 2026-12-31. Part of [the plan for a billion neurons](README.md). The numbers are measured
on a 4-core machine unless marked otherwise.

## In short

- **Today every machine knows every neuron**, about 250 bytes for each, whatever its own share is. That is nothing for 5,000
  neurons, 250 MB for a million and 250 GB for a billion.
- **The idea:** a machine owns an area of space, and works out by itself which neurons are in it and near it. So nobody
  needs a list of all of them.
- **Neurons stay where the file puts them.** Only `random=` leaves the places open, and only there a new way to draw them is
  needed.
- **It works in a test:** 40,000 neurons with 1,000 connections each take 1.2 s to connect, both as part of a million neurons
  and as part of a billion.
- **At today's sizes you wouldn't notice it.** From about 100,000 neurons building gets faster. From about 10 million it is
  needed.
- **Existing networks stay exactly as they are.** A large network asks for the new placement in its file.

## What grows with the whole network today

For each neuron of the network, on every machine:

| | Bytes | |
| --- | --- | --- |
| The network's description | 24 for the place, 4 each time a connection entry names the neuron | 32 in a simple network, 115 in t10 |
| Tables from building: who is who, types, places again, routes and where they lead | 143 | 122 more while building |
| Tables for the app: numbers, places once more, regions of space, the overview's rows | about 72 | counted from the code |

A neuron's own state takes about 570 bytes, but only on its own machine. That is fine: 4.5 GB on each of 128 machines.

Other things that grow:

- **Time to build.** Each machine goes through all neurons, at 0.4 µs each (1.1 with 1,000 machines). Then it makes its own
  connections on a single core, at 0.23 to 1.1 µs each. With a billion neurons on 128 machines, that is about 7 minutes, and
  then half an hour to over two hours.
- **Looking for neighbors is the slowest part when a neuron has few connections.** Each neuron looks up the place of every
  candidate in reach, in a list of the whole network, on one core. A million neurons with only 10 connections each, from
  within 500 µm, take 49 s. Without connections they are ready in
  the app after 14 s (its test build).
- **What the coordinator sends to build:** every neuron's place, 24 to 71 bytes each, to every machine.
- **What the app gets:** about 205 bytes per neuron in one message. That is 20 MB for 100,000 neurons, which is fine. For a
  million it is 204 MB: the page takes 580 MB of memory and stops for up to 2 s at a time.
- **Connections from anywhere** cost 78 bytes each if hardly any two on a machine have the same sender, instead of 17 (the
  simplest kind) if they come from nearby. Each sender has its own entry in a table.
- **Fixed limits:** 64 machines, 64 shards on each, and 64 partitions in all.

## The idea: a machine owns an area

Space is divided into areas, about as many neurons in each, and a machine gets some neighboring ones. To build its share it asks
each population two questions: **which neurons are in this area?** and **where is neuron number 340?** How they are answered
depends on how the file places the population:

| In the file | Which neurons are in an area, and where they are |
| --- | --- |
| `grid`, `line` | A formula, both ways. The places are exactly today's |
| `positions=[…]`, `ring`, `random=` in a ball, and neurons listed one by one | Each machine reads the list and keeps the ones in its areas and in reach of them. The places are exactly today's |
| `random=` in a box | Drawn anew, tile by tile (below), as today's draws go through all neurons in order |

- **The number of partitions follows from the network's size,** about one per 16,000 neurons and at least 64. So it doesn't
  depend on the machines, and neither do the results.
- **Every machine must come to the same places.** So they are computed only with operations that give the same bits on Intel
  and Apple processors: no logarithms or sines.

### Random places, by number

```
 a population's box, cut in halves           numbers run tile by tile
 until a tile has at most 64 neurons

 ┌─────┬─────┬─────┬─────┐                   tile 5 of 16, 1,000 neurons:
 │  0  │  1  │  4  │  5  │                   numbers 313 to 374
 ├─────┼─────┼─────┼─────┤
 │  2  │  3  │  6  │  7  │                   neuron 340 ─► tile 5 ─► its place in the tile,
 ├─────┼─────┼─────┼─────┤                                          drawn from the number 340
 │  8  │  9  │ 12  │ 13  │
 ├─────┼─────┼─────┼─────┤                   who is near here? ─► the tiles in reach
 │ 10  │ 11  │ 14  │ 15  │                                     ─► their numbers ─► their places
 └─────┴─────┴─────┴─────┘
```

- **From number to place:** a division gives the tile. The place inside it is drawn at random from the number alone. That
  takes 0.1 µs, so places needn't be kept.
- **From place to number:** a neuron that looks for partners goes through the tiles in reach. It never looks at the rest of
  the network.
- **From number to machine:** neighboring numbers are neighbors in space, so an area is a few ranges of numbers. A table of a
  few MB says whose they are.

### The test

One machine's share of a sheet, 1,000 connections per neuron from within 500 µm, on 4 threads. The program is separate from the
engine and its connections are simpler:

| | 1 million neurons | 1 billion |
| --- | --- | --- |
| Making the 40 million connections of 40,000 neurons | 1.3 s | 1.2 s |
| Per connection and core | 0.13 µs | 0.12 µs (today 0.23 at best) |
| Memory for them | 643 MB | 643 MB |

It is as fast per core on 1, 2 and 4 threads.

And against today's engine, for 100,000 neurons with 100 connections each from within 500 µm:

| | Time |
| --- | --- |
| Today, one core (the whole build) | 5.3 s |
| The test, one core (only the connections) | 1.5 s |
| The test, 4 cores (only the connections) | 0.4 s |

## The steps

The order puts first what also helps networks of 100,000 to a million neurons. **Steps 1 to 4 change no results.**

| Step | What changes | Test |
| --- | --- | --- |
| **1. Ranges instead of lists** (built) | "From `exc` to `inh`" is kept, and sent, as two ranges of numbers | Same spikes and weights in all sample networks. t10's description takes 24 bytes per neuron instead of 115 |
| **2. Build only the own share, on all cores** (built) | Other machines' neurons are only counted. A route is found by its neuron, not in a list. Machines tell each other directly where routes lead. No limit of 64 machines | Same results on 1 and 2 machines. A share takes the same memory whatever the network's size, except for places. 4 cores build at least 3 times as fast as one. A million neurons with 10 connections each take under 15 s here instead of 49. Measured: 6.8 s; a 16th of them takes 105 MB, 32 bytes for each neuron of the network and the rest for its own share |
| **3. The app asks for what it shows** (built) | Above 50,000 neurons the app gets the populations, and single neurons when it needs them. The 3D view shows a sample | A million neurons without connections open in under 5 s instead of 14, and the page doesn't stop. Measured: they build in 1.5 s and open in 0.5 s, the largest message is 10 MB instead of 204, and the page takes 65-125 MB instead of 580. It still stops for 0.75 s when the 3D view opens, on a machine that draws without a graphics card (as long as with 50,000 neurons) |
| **4. Senders with few connections** (built) | A sorted list instead of a table | Under 30 bytes per connection from anywhere, instead of 78. Not slower. Measured, on one of 64 machines for a million neurons: 27 bytes with 20 connections per neuron, 23 with 100 and 20 with 300 (before: 100, 52 and 38). Runs take the same time, or 2-4% less where senders have few connections. Same results in 70 networks |
| **5. A machine owns an area** (built) | Areas for every kind of placement: formulas, lists, and the new random places | One of 128 shares of a billion neurons, without connections, builds here in less than 8 GB, on a grid and at random. A list of 10 million places: each machine keeps only its part. Neurons that aren't placed at random are where they were. Measured: see [below](#what-came-out-of-step-5) |
| **6. The rest goes by share, too** (built) | Inputs, the overview's rows, recordings and saved runs | The same with inputs, recorded, and looked at in the app. Measured: see [below](#what-came-out-of-step-6) |
| **7. The whole phase's test** (done) | A run gives back the memory of its bursts. Machines wait for each other for as long as building takes | 100 million neurons on 8 machines: each uses memory only for its share. Measured: see [below](#what-came-out-of-step-7) |

Step 5 is large, and is only needed from about 10 million neurons. After step 4 is a good place to stop and look.

### What came out of step 5

A network asks for it with `placement=by_area`. All on 4 cores:

| | Time | Memory at most | Kept |
| --- | --- | --- | --- |
| One of 128 shares of a billion neurons, at random | 3.6 s | 5.0 GB | 3.7 GB |
| The same on a grid | 5.6 s | 5.1 GB | 3.9 GB |
| 48,000 neurons with 1,000 connections each, of a million | 5.1 s | 1.8 GB | 0.8 GB |
| The same, of a billion | 5.5 s | 2.0 GB | 0.8 GB |
| 1/64 of 30 million neurons at random | 0.2 s (as before: 5.1 s) | 0.3 GB (as before: 0.9, and 0.7 for the places) | 0.2 GB |
| A helper with 1/64 of 10 million neurons whose places are listed | | 0.8 GB | 0.23 GB |

- **A connection takes 0.43 to 0.46 µs per core,** not the 0.12 of the test program: the engine also draws its weight, sets its
  delay and sorts it in for its sender. Whether the network has a million neurons or a billion hardly matters, as in the test.
- **200,000 neurons with 50 connections each from within 300 µm, on one machine,** build in 3.6 s instead of 5.0, and run
  about 7% faster.
- **Without `placement=by_area` nothing changes:** 64 networks give the same spikes, weights and connections as before, and
  build as fast.
- **Rings and balls stay lists.** A ring needs sines, which processors round differently, and a ball can't be cut into equal
  boxes. Each machine reads the list once and keeps its own neurons' places.
- **Machines still get their shares in 64ths of the network,** each now several partitions. So at most 64 machines until phase 5.
- **Still by neuron, for step 6:** the app's tables on each machine (4 bytes for the overview, for example).

### What came out of step 6

One of 64 shares of 500 million neurons (as many as one of 128 shares of a billion), with two connections each, on 4 cores.
Every neuron gets random input, is recorded, and is watched by two viewers:

| | Memory |
| --- | --- |
| Built, with 15.6 million connections | 4.9 GB (at most 6.6 on the way) |
| With two inputs to all 500 million neurons | 5.0 GB |
| After 100 ms, with 14.6 million spikes counted for the overview and recorded | 9.5 GB |

And a helper with 1/64 of a network, with two inputs to its neurons, recorded:

| Neurons in the network | Before | After |
| --- | --- | --- |
| 1.5 million | 74 MB | 24 MB |
| 4 million | The app's message with the input's neurons was too long | 50 MB |
| 10 million | The same | 108 MB |

- **An input says "all of `exc`" as a range,** in the app's messages, between machines and in saved runs. Each machine keeps
  only its own neurons of it.
- **The overview works out which row a neuron is in,** where its place follows from its number. Otherwise a machine keeps this for
  its own neurons only.
- **Connections are listed piece by piece** for a recording, and for a run that continues. The recording of a network with more
  than a billion doesn't list them (they would take 40 GB or more).
- **A saved run comes back in parts:** each machine gets only its own. It is still collected on the engine's machine: phase 6.
- **Random input that is sent to the neurons has other random numbers with `placement=by_area`:** each partition has a source
  of its own. All other networks give the same results as before.
- **What a run takes while it goes** was most of it, since the engine kept the space of its largest burst. That changed in
  step 7.
- **Still by neuron of the network:** a signal with a channel for each neuron is worked out for all of them on every machine. The
  engine's machine writes the table of all neurons for a recording: about 75 bytes each, so 75 GB for a billion.

### What came out of step 7

There were no 8 machines for this, only one computer with 4 cores and 15 GB. So there are two halves: 8 machines as 8 programs on
it, with a tenth of the neurons, and one of the 8 shares of 100 million alone.

**8 machines, 10 million neurons** with 6 connections each, random input, recorded and counted for the overview: built in 109 s,
with about 740 MB on each machine, and 1.1 GB after 20 ms. With 200,000 and 2 million neurons, one machine and 8 give exactly the
same spikes, also with very different shares, and when a saved run continues.

**One machine's share takes the same memory whatever the size of the network.** Always 1.25 million neurons of its own, with 2.5
million connections:

| Neurons in the network | Machines | Built | After 50 ms |
| --- | --- | --- | --- |
| 10 million | 8 | 651 MB | 1,077 MB |
| 40 million | 32 | 651 MB | 1,090 MB |
| 80 million | 64 | 652 MB | 1,095 MB |

**One of 8 shares of 100 million neurons:** 12.5 million of its own, with 25 million connections. Built in 62 s with 6.4 GB (at
most 9.2 on the way), 10.0 GB after 100 ms with 23 million spikes recorded. At first it didn't fit: the run needed more than
15 GB. So this was changed (and the share of 500 million neurons in step 6 now takes 4.0 GB when built and 6.4 GB after 100 ms,
instead of 4.9 and 9.5):

- **A run gives back the memory of its bursts.** At the first instant every neuron is told of its input, and that passed through
  six lists that each kept their largest size: about 330 bytes for each neuron. And each slot of the calendar of events kept its
  own largest list: 47 times what was in it, in a test. Now lists keep about what they needed lately. Runs are as fast as before.
- **Where neurons are is only looked up for modulators.** Without any, that saves another 100 bytes for each neuron.
- **Machines wait for each other as long as it takes.** With three or more, a build failed if one of the later machines took half a
  second longer than one before it. And it failed whenever a part took longer than 150 seconds, as large ones do. Now a machine
  that is building shows every 5 seconds that it's still there. Measured: a build of
  266 s on 8 machines.

What is left: a saved run is still collected on the engine's machine, with about 3.5 kB for each neuron of the network on the
way (with 10 connections each). So 100 million neurons can run, but not be saved, until phase 6.

**What it gives,** for a billion neurons with 1,000 connections each, on 128 machines with 64 cores (calculated):

| On each machine | Today | After |
| --- | --- | --- |
| Memory | About 250 GB | About 5 GB |
| Its connections, in addition | 160 to 300 GB, by their kind | The same |
| Building | 40 minutes to over 2 hours | Under a minute, if it goes as in the test |

And for a million neurons with 1,000 connections each on one machine with 8 cores: building takes about half a minute, if it
goes as in the test, instead of 4 minutes or more. (Calculated, too. The connections take 20 to 38 GB.)

## What would be different for you

- **A large network's file says so,** for example `placement=by_area`, as `wiring=by_name` does today. Without it everything
  stays as it is. The app suggests it above a million neurons.
- **With `random=`, the same network with and without it is two different networks**: the neurons are in other places. Both
  are as good a sample of the same description. All other neurons stay where they are.
- **Random neurons are spread a little more evenly.** Each tile has the same number of them, and they are at random within
  it. How many others a neuron has within 500 µm varies by 3.1% instead of 3.6% in a sheet like t10's, and by 1.6% instead
  of 3.7% if all of its neurons are one population.
- **Neighboring numbers are neighbors in space,** for random places. So a chart ordered by number also shows how activity
  travels.
- **Pinning with `node=` doesn't go together with it.** Giving machines different shares does.

## Not in this phase

- Check-ins through a tree, and connections only between machines that exchange spikes: phase 5.
- Saved states that each machine writes by itself: phase 6.
- **Wiring from anywhere stays expensive.** With 1,000 connections from the whole network, a machine hears of nearly every
  neuron, whatever the tables look like. A billion neurons need mostly local wiring, as the cortex has.

## Decisions

1. **For `random=` only: evenly spread, or purely at random?** Decided: evenly. It is simple and exact, and all shares are
   equally large. (Purely random would need random numbers that all machines must agree on for every tile.)
2. **Up to where?** Decided: steps 1 to 4 now. Then decide about 5 to 7. They pay off once a network has 10 million neurons,
   which needs large machines anyway: 200 to 380 GB for its connections, with 1,000 for each neuron.
