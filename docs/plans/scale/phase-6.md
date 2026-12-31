# Phase 6: runs that survive a failure

Status: 2026-12-31. The plan is agreed. **Steps 1 and 2 are built** (in `main`), and so is **step 3** (branch
`claude/go-on-after-failure`). Step 4 isn't. Part of
[the plan for a billion neurons](README.md). Numbers are measured on a 4-core machine with 15 GB unless marked as
calculated.

## In short

- **Before step 1, one machine collected the whole network to save it,** and needed 3.5 times the saved file's size in memory
  for that. So 100 million neurons ran on 8 machines, but couldn't be saved.
- **The idea:** each machine writes its own part, piece by piece, all at the same simulated instant. Nobody ever holds more
  than a few megabytes of it.
- **A run can save itself from time to time.** It stops for a moment, writes, and goes on. Results don't change.
- **After a failure the run goes on from its last save,** on the machines that are left if need be, with the same spikes as
  if nothing had happened. Its recording goes on, too.
- **It helps today's networks as well:** a long run no longer loses everything when a machine fails, and a cluster can be
  saved while it is paused.

## What happened before

**Saving:**

| | File | Time | Memory of the engine's machine |
| --- | --- | --- | --- |
| A cortex sheet of 5,000 neurons, 1.1 million connections, many of them learning | 49 MB | 0.16 s | |
| 200,000 neurons, 20 million fixed connections | 916 MB | 3.1 s | From 0.7 to 3.9 GB |
| 400,000 neurons, 8 million connections, on 8 machines | 459 MB | 3.0 s | From 0.08 to 1.7 GB. 2.4 GB when it's opened again |

That is about 280 bytes for each neuron and 43 for each connection, whether it learns or not.

- A run on a cluster had to be stopped to be saved. Pausing wasn't enough. (Until step 2.)
- Nothing was saved unless somebody pressed the button. (Until step 2.)

**Losing a machine,** tried with three machines on this computer:

- **If its program ends,** the run fails within a second. All that happened since the start is lost, except for the
  recordings of the other machines. The lost machine's own recording was empty: its spikes of 2 seconds were still in
  memory.
- **If it falls silent,** as after a power cut, the run stands still without a message. That was so for the 25 s I waited,
  and there is no time limit in the code.

## How it will work

### One save, many pieces

A network is divided into partitions, and results don't depend on which machine runs which of them. So a save consists of
pieces. Each has some neurons of one partition, with their connections and the signals on their way to them, and a checksum.
A table of contents says where each piece is.

- **Saving:** each thread writes the pieces of its own partitions to its machine's disk. Memory needed: a few MB for each
  thread.
- **Opening:** each machine reads the pieces of the partitions that it has now. That can be another number of machines, or
  one.
- **Small saves are put together** on the engine's machine afterwards, as recordings are. So a save stays one file that can
  be copied and opened anywhere. The run doesn't wait for that.
- **Large ones stay where they were written,** and only the table of contents is on the engine's machine. Then each piece is
  also copied to one other machine, so that losing a machine doesn't lose its part.
- **A save counts only when it's complete.** The table of contents is written last. The save before it is deleted only after
  that.

### All at the same instant

In lockstep, Stop already ends a run at the same simulated time on all machines, with every signal delivered. A save in the
middle of a run is just that: stop, write, go on, without the run being over for anyone who looks at it.

At best effort each machine goes by its own clock, so a save after Stop mixes moments that are slightly apart. It opens and
goes on (tried with two machines); what is late then counts as it comes, as always at best effort. For a save during a run the
machines come together first: those that are behind run on to where the furthest one is, and then all write.

The run waits while the parts are written. How long, at 3 GB per second (calculated):

| | Each machine writes | The run waits |
| --- | --- | --- |
| The cortex sheet above | Under 50 MB | Under 0.2 s, as measured today |
| 1 million neurons with 1,000 connections each like `h6-a`'s, on one machine | 20 GB | 7 s |
| A billion of them on 128 machines | 160 GB (20 TB together) | 1 minute |

### How often

The less often, the more is lost in a failure. The best interval is √(2 × time to save × time between failures), a
well-known rule. If each machine fails once in three years (assumed), one of 128 fails every 9 days, and saving every 2.5
hours is best. Both together, saving and repeating what was lost, then cost about 1.3% of the time. For one or two machines,
saving every 10 minutes costs next to nothing.

### After a failure

- **It's noticed:** a machine that says nothing for 30 seconds counts as lost, unless it has said that it's busy. The run
  then ends with a message that names the machine.
- **"Go on from 12.4 s":** the app offers the last save, with the machines that still answer. Changing them in Settings
  works, too.
- **The same spikes come again.** In lockstep exactly, as always. At best effort a run never repeats exactly, with or
  without a failure.
- **The recording goes on.** Each save notes how far it had got. What came after that is cut off, and the run writes it
  again. So there is one recording, without a gap and without anything twice.
- **Live input doesn't come again:** what a microphone, a camera or a sensor sent before the failure is only repeated if it
  was recorded.

### Smaller

- **What can be built again needn't be saved.** A network is built before a save is put into it, and its description and
  seed give exactly the same connections each time. A fixed connection never changes, so it needs 0 bytes instead of 43.
  Others need what changes about them: 24 bytes for one like `h6-a`'s that learns and fails at random, 16 for one that only
  fails at random. That is about 20 on average there (calculated). Neurons whose connections grew or were pruned are saved
  in full.
- **The catch:** such a save opens only in a version of the engine that builds the network the same way. A checksum tells,
  and opening says so instead of going on with something else. Small saves have everything in them, as now, and don't have
  this catch.
- **Compression:** the cortex sheet's file shrinks from 49 to 17 MB, in 0.06 s.

## The steps

First what helps today's networks. No step changes results.

| Step | What changes | Test |
| --- | --- | --- |
| **1. Pieces** (built) | Each machine writes and reads its own, a few MB at a time. Compressed. The engine's machine puts them together in one file. Older saves still open | Same spikes after saving and opening, on 1, 2 and 8 machines in all combinations. The engine's machine needs less than 100 MB more to save and open the 400,000 neurons above, instead of 1.6 and 2.3 GB. One of 8 shares of 100 million neurons can be saved here |
| **2. Saving during a run** (built) | Also on a cluster, running or paused. A checkbox **Save every … minutes** that keeps the last two saves | A run that saves itself has the same spikes, weights and recording as one that doesn't. It costs less than 1% for the cortex sheet, once a minute |
| **3. Going on after a failure** (built) | A silent machine is noticed. **Go on from …** in the app. The recording goes on, and so does the chart of the whole run | **The phase's test:** end one of three machines in the middle of a run, go on with the other two. Spikes, weights and the recording are the same as without the failure. The same with one that falls silent |
| **4. Large networks** | What can be built again isn't saved. Parts stay on their machines, with a copy on another | 200,000 neurons with 20 million fixed connections take under 100 MB instead of 916. A machine and its disk are lost: the run goes on from the copy. 10 million neurons on 8 machines, one of them lost |

After step 3 is a good place to stop. Step 4 is needed from about a million neurons with 1,000 connections each.

## What came out

### Step 1: pieces

The same networks as above, before and now:

| | File | Time to save | Memory of the engine's machine, for saving | For opening |
| --- | --- | --- | --- | --- |
| 400,000 neurons, 8 million connections, on 8 machines | 459 → **106 MB** | 3.0 → **0.6 s** | 1,600 → **11 MB more** | 2,300 → **40 MB more** |
| 40,000 neurons, 4 million connections, all firing at 200 Hz, on one | 272 → **84 MB** | 1.9 → **0.2 s** | 1,440 → **55 MB more** | |

- **One of 8 shares of 100 million neurons:** 12.5 million of its own and 25 million connections. Saved in 4.5 s, in a file of
  1.5 GB, without needing more memory than the run had. Restored in 4 s, with 1.9 GB more for a moment.
- **The same spikes** after saving on 1, 2 and 8 machines and going on on 1, 2, 4 and 8, in every combination, with a
  network that learns. Also in steps of time and by area, on fewer combinations.
- **Signals on their way take little.** At 200 Hz, with delays of up to 5 ms, they double the file. So they needn't be saved by
  sender, unless delays are much longer.
- **All parts still end up in one file** on the engine's machine, and each machine needs space for its own part in the meantime.
  That changes in step 4.
- **Saves of all earlier versions still open.**
- **Two old mistakes found on the way:** an input that was added after a run and before saving never started in the saved run.
  And a time step chosen in the settings wasn't saved.

### Step 2: saving during a run

- **The same run:** spikes, weights and the recording are the same as without saving. That was so in one process and with one
  and three other machines, at a set speed and as fast as possible, also in steps of time (one process and three machines).
  Every save went on to the same end, on one machine and on three.
- **The cortex sheet,** saved while it ran as fast as possible:

| | Without saving | Saving every second | One save costs | Once a minute |
| --- | --- | --- | --- | --- |
| 4 threads, 15 s of the network's time | 7.6 s | 8.0 s | 0.06 s | **0.1%** |
| Three machines with a thread each, 5 s | 4.9 s | 5.2 s | 0.08 s | **0.1%** |

  Its files are 32 MB. The goal was less than 1%.
- **The run isn't behind afterwards:** its clock stands still while the state is written. On a cluster the parts are collected
  after that, while the run goes on.
- **At best effort** the machines come together for each save. Afterwards each goes on by the clock, as before.
- **If a save fails,** because a disk is full here or on another machine, the run goes on. The app says why, and the run tries
  again next time.
- **A run that ends in the meantime** is saved as it was at its end.
- **All machines need the same version** of the engine again, as for step 1.

### Step 3: going on after a failure

- **The phase's test passes.** A run on three machines loses one, goes on with two, loses another, and goes on alone. Every
  neuron's state, every weight change, every spike, the recording and the chart of the whole run are the same as without a failure.
  That's so for a machine that is killed (tested on the time grid) and for one that falls silent (event by event).
- **The cortex sheet,** on three machines with a thread each (processes on one computer):

| | The failure is noticed after | The run goes on, once you say so, after |
| --- | --- | --- |
| A machine is killed | 0.05 s | 0.2 s |
| A machine freezes | 30.6 s | 2.2 s, most of it waiting for an answer from that machine |

  Its recording is the same afterwards. With the learning sheet that was 55 million weight changes.
- **Each save has a copy of the other machines' part of the recording** up to there, or what's new since the save before.
  Otherwise a lost machine would take its part along. That goes over the network while the run goes on.
- **If a machine is lost during a save,** its part of the recording may not be there yet. The run then goes on from the
  save before.
- **If recording began after the last save,** the run goes on with a new recording, and the app says so.
- **The engine's own machine is never counted as lost for being silent,** as it may be a laptop that went to sleep. If its
  connection breaks, the run ends.
- **Saving costs the same as before:** 0.1% for the cortex sheet, once a minute.
- **Input you gave by hand isn't repeated either:** pulses fired and parameters changed after the save.
- **All machines need the same version** of the engine again.

## What would be different for you

- **A checkbox on the Run page:** Save every 10 min. Off unless you switch it on. (Built.)
- **After a failure,** a button to go on from the last save, instead of a run that is lost. (Built.)
- **A cluster can be saved while it's paused, or running.** (Built.)
- **Saves are smaller,** and your old ones still open. An older version of the app can't open new ones.
- **The helper has to be updated** together with the Mac again.

## Not in this phase

- **Going on by itself,** without anyone pressing a button. It can come later: all it needs is there after step 3.
- **Running on while the parts are written.** That takes a second copy of all that changes, and in a network that learns
  that's nearly everything. The run waits a minute every few hours instead.
- **Saving only what changed since the last save:** for the same reason.
- **Recordings that stay on their machines** when they are too large to collect. The same way of finding pieces will help
  there.
- **The engine's own machine failing.** Its part and the table of contents are copied as well from step 4, but another
  machine doesn't take over its role. Somebody has to start the app there and open the save.

## Risks

- **A seizure makes saves larger.** At 5 Hz about 25 signals are on their way to each neuron. At 200 Hz it's a thousand,
  which can be more than all its other state. Then they are to be saved by sender, once for all its connections. Measured in
  step 1: with delays of up to 5 ms, the file is twice as large, so that isn't needed for now.
- **Slow disks.** A network drive in the cloud may do 0.25 GB per second instead of 3: 10 minutes instead of 1 for the
  largest network. It makes saves rarer, not wrong.
- **Cutting off a recording has to be exact,** in each of its tables and on each machine. If a save doesn't match the
  recording, the run goes on with a new one, and says so.

## Decisions

All three are agreed.

1. **Saving by itself:** off by default, every 10 minutes, and the last two saves are kept.
2. **Large networks leave out what can be built again,** small ones (under 1 GB) save everything.
3. **After a failure you press a button,** and the run doesn't go on by itself.
