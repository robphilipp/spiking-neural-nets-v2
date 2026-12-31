# Faster runs at today's sizes

Status: **plan**, 2026-12-30. For networks of a few thousand neurons, like the sheets `t10` and `h6-a`. Part of
[the plan for a billion neurons](README.md), and it helps there too.

**In short:** two things are left that make a large difference.

1. **A switch that exists already:** let the neurons draw the outside input themselves. Calm sheets run about 3 times as fast.
2. **A time grid, as an option to build:** spikes and signals come at multiples of 0.1 ms. A test program is about 5.5 times as
   fast as the engine, in the seizure and in calm activity. The activity is the same in kind, but not spike by spike.

All other ideas give a few percent, or up to 1.4 times for a lot of work ([below](#not-worth-it-now)).

## Where we are

Network `t10` on 4 threads of the test machine, in simulated seconds per second (1 is real time). Release build.

| | Calm, 5 Hz | In the seizure, 300 Hz |
| --- | --- | --- |
| Before the speed work (until 2026-12-28) | 0.4 | 0.02 |
| Now, with the outside input sent as messages (the default) | 0.57 | 0.09 |
| Now, with the outside input drawn in the neurons | 1.9 | 0.12 |
| Test program on a time grid | **10** | **0.66** |

**On an M1 Max,** 0.7 and 0.045 were measured before the speed work: about twice the test machine. If that still holds, it
should reach about 1 calm and 0.2 in the seizure now, 3-4 calm with the switch, and over 1 even in the seizure on a grid.
This isn't measured.

## Step 1: the switch (nothing to build)

`in_neurons = true` in an input file, or **Drawn inside the neurons (faster)** in the app's source editor, for the sources
`outside-exc` and `outside-inh`. It is off unless a file asks for it, and no input file in this repository does.

- **It changes results in detail,** as another random seed does: see [pruning.md](pruning.md#1-the-outside-input-88-of-all-events).
  There, the replay after the lessons was weaker by 9%, which comes from a more exact slow current.
- **It gains nothing in a seizure,** where nearly all signals come from the network itself.

## Step 2: a time grid, as an option

### What it is

Today each signal is handled at its exact time, one after the other. On a grid, time goes in steps of 0.1 ms. All signals of
one step count together, and then all neurons take the step together. So the processor does the same calculation for 4 to 8
connections or neurons at once, and there is less bookkeeping. NEST, the best known simulator of this kind, works in steps of
0.1 ms by default.

### What the test program showed

[`grid-prototype.rs`](grid-prototype.rs) has t10's cells, connections, learning rules, outside input and first lesson, but its
own wiring and random numbers. Nothing in it is adjusted to make the results fit.

| Spikes per second | exc0 | exc1 | exc2 | exc3 | exc4 | exc5 | exc6 | exc7 | inh |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Calm, from 1 to 4 s: engine | 11.5 | 7.5 | 5.6 | 4.2 | 3.2 | 2.3 | 1.4 | 0.6 | 4.6 |
| Grid | 11.7 | 7.5 | 5.7 | 4.3 | 3.2 | 2.3 | 1.5 | 0.7 | 4.7 |
| Grid, another wiring | 11.1 | 7.2 | 5.3 | 4.1 | 3.0 | 2.1 | 1.4 | 0.6 | 4.4 |
| At the seizure's peak: engine | 421 | 406 | 398 | 392 | 386 | 379 | 371 | 351 | 58 |
| Grid | 407 | 393 | 383 | 375 | 368 | 357 | 345 | 315 | 62 |

- **The seizure** starts at the first lesson, grows alike, and fades after about 1.4 s in both. Afterwards both fire at about
  3.7 Hz.
- **Steps of 0.05 ms** gave the same calm rates, and took 1.8 times as long.

| | Engine | Grid | |
| --- | --- | --- | --- |
| Seizure at 300 Hz, 1 thread | 0.029 | 0.163 | 5.6 times |
| Seizure at 300 Hz, 4 threads | 0.121 | 0.66 | 5.5 times |
| Calm, 1 thread (engine: drawn in the neurons) | 0.59 | 2.8 | 4.8 times |
| Calm, 4 threads (the same) | 1.9 | 10 | 5.6 times |
| Per signal in the seizure, everything included | 0.13 µs | 0.025 µs | |
| Bytes per learning connection | 40 | 24 | |

**The engine will be slower than the test program,** as it also has to record, show, take input, and give the same results on
any number of threads. The goal is at least 4 times today's speed.

### What changes for you

| | Exact, as now | On a grid |
| --- | --- | --- |
| Spike times | Exact | Multiples of 0.1 ms |
| Delays | Exact | Rounded to 0.1 ms: 30 µm of distance at 0.3 m/s |
| Several signals within 0.1 ms | One after the other | Together |
| Single spikes | | Differ, as with another seed |
| Rates, learning, seizures | | Alike. To be tested on replay and learning, not only on t10 |
| The same results on any number of threads and machines | Yes | Yes |
| The same results on a Mac and a PC | Not to the last digit | Yes |

- **Off unless asked for.** A network says `time_step=0.1 ms`, or a run asks for it. Everything else stays exact, to the last bit.
- **When to stay exact:** where less than 0.1 ms matters, and in small or quiet networks. A grid costs the same for a neuron
  that does nothing.

### How it fits in

A shard keeps its neurons and connections in dense lists instead of one object per neuron. The rest of the engine stays: threads
meet once per shortest delay, a spike travels as one entry per sender, and names, inputs, recording, views and clusters
go by the same neurons. Random numbers come from the connection and the time, so they don't depend on the threads.

### Stages

| | What | Done when |
| --- | --- | --- |
| **A. The core** | Cells and connections of the sheets: fast and slow currents, tiring, failing signals, learning by pairs, triplets and inhibitory, scaling, homeostasis, outside input, pulses. In the CLI | At least 4 times as fast as now for t10 and `h6-a`, calm and in the seizure. Rates within the spread of several seeds. The same results on 1, 2 and 4 threads |
| **B. Does it learn the same?** | Lessons and cues of t10 and `h6-a`, several wirings each, exact and on the grid | Replay and weights within the spread of the exact runs. **If not, it stops here** |
| **C. The rest of the app** | Recording, weights view, changes while running, saved states, clusters, the setting in the app | All existing tests, with networks on a grid as well |

- **What isn't covered at first** keeps running exactly as now: resonators, bistable cells, membrane noise, modulators, very
  short delays. The app says which part of a network keeps it from running on a grid.
- **Size:** A is about as large as handling events neuron by neuron was, which took about four hours from its prototype to its
  merge. C is about as large again. Each stage goes on a branch of its own.

### What came out of A

Built on the branch `claude/time-grid`. Seconds for a run on the 4-core test machine, before and in steps of 0.1 ms:

| | 4 threads | | | 1 thread | | |
| --- | --- | --- | --- | --- | --- | --- |
| | Before | Steps | Times as fast | Before | Steps | Times as fast |
| `h6-a`, 5 s | 1.87 | 0.49 | 3.8 | 6.53 | 1.48 | 4.4 |
| t10, 5 s | 2.60 | 0.65 | 4.0 | 8.54 | 1.95 | 4.4 |
| t10, 1 s with the seizure | 5.68 | 1.48 | 3.9 | 21.81 | 4.56 | 4.8 |

- **Speed:** on 4 threads just under the goal of 4 times. The computing itself is spread perfectly over the threads, but they
  wait for each other about 13% of the time, once per shortest delay. (The table below expected a grid to make that better.
  It didn't.) Threads that may run a little ahead of each other would win most of it back.
- **Rates:** calm, most populations are within about 1% (6 seeds of t10, 5 of `h6-a`). The quietest of t10 differ by up to
  4% (0.70 instead of 0.67 Hz), which is within the spread of the seeds. Where several signals come in a step, their sum
  had to be corrected, since each would find the potential as those before it left it.
- **The seizure** grows about 6% slower, which is half the spread from seed to seed. The cause is known: event by event, a
  refractory neuron drifts from its reset potential between signals, and on the grid it stays there. (Put right in B:
  now it stays there event by event, too.)
- **The same results** on 1, 2 and 4 threads, wherever a run stops, and after saving and loading.
- Recording, the live views, the weights view and saved states already work, for networks whose file has `time_step`.
  So C is smaller than planned: clusters, the setting in the app, memory (states are there twice during a run), and speed
  while weights are shown.

### What came out of B

Built on the branch `claude/grid-precision`. Eight wirings of each network, each run exactly, exactly with other outside
noise, and in steps of 0.1 ms: lessons and cues for `h6-a` and t10, and `h6-a`'s replay.

**As it was after A, it would have failed.** After the lessons, `h6-a` answered a cue at the start of a sequence with 8.6 spikes
per cell one place on, instead of 10.2. Two exact runs differ by 0.5. Weights and replay did match. There were two causes,
about equally large:

- **In the exact engine:** a neuron's potential went on by itself during its refractory period. Now it stays at the reset
  potential until the period ends. A neuron with slow currents could also miss the moment at which it should fire again.
- **On the grid:** the threshold was compared with the potential at a step's end, not with the highest on the way. In the
  first step after the refractory period, strong signals always counted. And the slow part of signals that also act at once
  brought 1% too little.

**With all of that put right,** exact runs against the grid (means of the eight wirings):

| | Exact | Grid | Difference | Two exact runs differ by |
| --- | --- | --- | --- | --- |
| `h6-a` after lessons: cue at the start, one place on (spikes per cell) | 9.16 | 9.41 | +0.24 | 0.46 |
| Two places on | 2.75 | 2.80 | +0.06 | 0.18 |
| Cue at the end, one place on | -0.03 | -0.04 | -0.01 | 0.05 |
| Forward weights over backward ones | 2.83 | 2.79 | -0.05 | 0.05 |
| `h6-a` replay: score | 0.382 | 0.403 | +0.022 | 0.032 |
| Replays found | 224.5 | 225.1 | +0.6 | 4.3 |
| Replays in the right order | 100% | 100% | 0 | 0 |
| Time to the last place, P (ms) | 8.60 | 8.49 | -0.11 | 0.31 |
| Forward weights over backward ones | 3.84 | 3.81 | -0.03 | 0.05 |
| t10 after lessons: cue at the start, one place on | 3.54 | 3.35 | -0.19 | 0.50 |
| Forward weights over backward ones | 1.655 | 1.641 | -0.013 | 0.029 |
| **Rate during the lessons, seizures included (Hz)** | 22.9 | 22.5 | **-0.35** | 0.04 |
| **Rate at the seizure's peak (Hz)** | 374 | 369 | **-4.7** | 0.7 |
| **Mean weight between excitatory cells (mV)** | 1.378 | 1.345 | **-0.033** | 0.012 |

- **Single connections** change as alike as in two exact runs: the correlation is 0.847 (two exact runs: 0.843) in `h6-a`'s
  lessons, 0.880 (0.888) in its replay, and 0.759 (0.763) in t10.
- **What lies outside the spread:** t10's seizures are 1.5% weaker, so its excitatory connections end 2.4% weaker. What it
  learned from the lessons is within the spread.
- **Slightly off in one direction:** a second set of grid runs of `h6-a`'s lessons, with other noise, had 9.57 for the cue
  and 2.77 for the weights' ratio. So the cue's answer is probably 3 to 4% stronger and the ratio 2% smaller.
- **Networks at a tipping point** tell more: a variant that bursts by itself, without learning and with signals that never
  fail, is about 15% more active on the grid. Such a network answers
  almost as strongly in the exact engine, to a threshold of its inhibitory cells that is 0.05 mV higher.
- **Speed:** the grid takes 5 to 12% longer than after A. On 4 threads it is 3.3 (`h6-a`) and 3.5 times (t10) as fast as
  the exact engine, instead of 3.6 and 3.7, measured on the lessons.
- **Exact runs change, too:** in `h6-a` after its lessons, the answer to a cue is 12% smaller than before. In its
  replay, and in t10's lessons, only rates change, by about 1%.

Found on the way, and left as it is:

- Resonators, and modulators that act on the potential, can still miss the moment right after the refractory period.
- A neuron whose threshold isn't above its reset potential fires at once on the grid. The exact engine only looks at it when
  a signal comes. None of the networks here have that.
- For cells driven by NMDA alone, the exact engine brings about 1% too little: it holds their gates for up to 2 ms.

### What came out of C

Built on the branch `claude/grid-everywhere`, which is merged into `main`.

- **Clusters** use the grid if every machine can. Results are the same to the last bit as in one process, however the
  neurons are spread. A run that was saved on a cluster goes on in one process, and the other way round.
- **In the app** the Run page has a time step, next to the seed. If a network can't use it, the page says why.
- **Input during a run,** as from a sensor, stopped the grid each time: with 100 inputs a second, t10 ran a third slower.
  Now it costs nothing that can be measured.
- **Showing weights** takes 4 to 12% of the speed in t10 (3% of an exact run's), and 20% with 19 million connections (the
  same as in an exact run). It was left as it is.
- **Memory** with 19 million connections (20,000 neurons), in MB:

| | Before | Now |
| --- | --- | --- |
| After building | 830 | 541 |
| During an exact run | 847 | 563 |
| During a run in steps | 1,290 | 1,064 |
| After a run in steps | 1,290 | 625 |

- **Where that came from:** after building, a third of the memory was no longer used, but not given back to the system.
  The grid's own part, 24 bytes per connection, now goes when the run ends.
- **Still there twice** during a run in steps are 4 bytes for each connection that stays as it is, and 16 for each that
  learns. Dropping them for the time of a run would save about 230 MB here. It would make each look at the neurons slower,
  so the better way is to build a network right into the grid. That belongs to the billion neurons.
- **Speed** and results of single runs are as after B: `h6-a` and t10 give the same weights byte for byte.

## Not worth it now

| Idea | Gain | Why not |
| --- | --- | --- |
| Making the exact way faster still | At most 1.4 times in a seizure (estimated from where the time goes) | About three quarters of the time are equations worked out signal by signal, at exact times. Only a sixth is bookkeeping |
| Threads waiting less for each other | About 10% in a seizure, 20% calm, on 4 threads | Small, and a grid makes the work more even by itself |
| Leaving out `scaling` | 8% in a seizure | Changes the model. Can still be decided for the next search |
| Turning learning off when a trained sheet is only tested | 18% in a seizure | Exists already: `--freeze-plasticity` |
| Graphics cards | Not measured | They need a grid too, so this comes first. They pay off with far more neurons than 5,000 |

## What it means for a billion neurons

At 5 Hz and 1,000 connections per neuron, on 128 machines of 64 cores: about 20 s per simulated second instead of a minute,
if connections come from memory as fast as in the test program. That isn't tested at such sizes.
