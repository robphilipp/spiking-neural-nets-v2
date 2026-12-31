# Running a network over several machines

A session can spread its network over other machines' cores. One `spikes-server` is the **coordinator**: the UI
and API talk to it, and it keeps the clock, the live views, recordings and sensors. Each other machine runs a
**node agent**, which builds its share of the network when the coordinator asks.

```sh
# on each helper machine (trusted network only: node agents take no token)
spikes-server --node --listen 0.0.0.0:7400

# on the coordinator, as usual
spikes-server --listen 0.0.0.0:7070 --token-file token --ui apps/spikes-ui/dist
```

In the UI, add each machine under **Settings › Cluster** with its agent's address, e.g. `10.0.0.5:7400`, then build on
the Run page. Untick **Use** to build without it and keep its settings. Over the API, pass `nodes` in `build`'s settings.
Every machine must run the same version of Spikes.

## How it works

- Every node builds the same network from the same description and keeps only its own neurons: the network is
  split into 64 spatial partitions, spread over the nodes (in equal numbers, or [as you
  say](#machines-that-arent-equally-fast)), then over each node's shards. A neuron's ID doesn't depend
  on where it runs, so results don't either. For [very large networks](#very-large-networks), each node makes only its own
  part from the start.
- Spikes between nodes go directly from node to node over TCP, in batches. Dopamine (and any modulator) reaches every
  node.
- Synthetic inputs (background input, pulses, signals) don't cross between nodes: every node runs its own copy of each
  input, with the same random stream, and drives its own neurons, which get exactly what one source would send them.
- **Views**: each node sends the coordinator only what is looked at, already in the detail the view can show: every spike
  while that fits, else counts per neuron or per region, and each weight's latest value. So watching a network takes about
  as much of the connection however large it is, and none if nobody watches.
- **Recordings** need everything, so every node records its own neurons' spikes, membrane traces and weight changes, on its
  own disk (in `--recordings`, by default the folder `recordings` where the agent was started). After the run, the
  coordinator collects these parts into the one recording, and the nodes delete them. The Run page shows how far that is;
  **Stop** then leaves the rest on the nodes. If a part doesn't come, because of that, or because a machine or the network
  failed, the recording is complete but for that machine's neurons, and its `incomplete.txt` says where the missing part
  is. Its tables have the same columns, so they can be read together, and the machine keeps
  it until you delete it. (With each [save](#saved-runs) of a recorded run, a copy of every part up to there comes to the
  engine's machine. So a machine that's lost only takes along what it recorded since.)
- The cluster panel shows how busy each node is: how much of the time its shards worked rather than waited (for other
  shards or nodes, or for the clock), on average and for its busiest shard; over the last second while running, over the
  whole run afterwards. The node with the busiest shard holds the others back; if none is close to 100%, the nodes are
  mostly waiting for the network or the clock.
- Requests about one neuron (inspecting it, observing it, connecting or pruning) go to the node that has it.

## Very large networks

Normally, every machine gets the places of all neurons, and goes through them to find its own. That is no trouble with a
million neurons. With 30 million, it takes 5 seconds and 1.6 GB on each machine, whatever its share. With `placement=by_area` at
the top of the network file, a machine owns areas of space instead, and finds out by itself which neurons are in them and close to
them (0.2 seconds and 0.3 GB, for 1/64 of those neurons):

- A machine makes its own neurons and nothing more. The others' places are worked out when needed; if the file lists them, or they
  are in a `ball` or a `ring`, each machine reads the list once and keeps only its own neurons'.
- **Neurons placed with `random=(box=…)` are in other places than without it.** It is as good a sample of the same network, but
  another one. They are spread a little more evenly, and neurons with neighboring numbers are close to each other.
  All other neurons are where they were.
- There are more partitions: one for about 16,000 neurons. Machines still get their shares in 64ths of the network, which the
  table in the settings calls partitions.
- Neurons can't be pinned to a node (`node=`). Give the machines different shares instead.
- **Random input that is sent to the neurons has other random numbers.** Each partition has a source of its own for its neurons,
  instead of one source for all that every machine has to follow. Together they send as much, just as randomly.
- Of a signal's channels, every machine computes all, but sends only to its own neurons. With a channel for each neuron, that
  takes as long on each machine as on one alone.
- The engine's machine still collects recordings and saved runs. They pass through it a few megabytes at a time, so they only have
  to fit on its disk. (See [Saved runs](#saved-runs).)

- Building can take minutes, and much longer on one machine than on another. They wait for each other. If one of them fails,
  the build ends right away on all of them.

Results don't depend on the number of machines and shards, as ever.

## Machines that aren't equally fast

Every node waits for the busiest one, so with equal shares a slow machine sets the speed for all of them. Two can then
be slower than the fast one alone. In **Settings › Cluster**, each machine has:

- **Share**: how much of the network it runs, in percent. You set the other machines'; the engine's own (`main`) runs the
  rest, so changing one machine's share changes only `main`'s. A machine that's turned off leaves its share to `main`.
  Shares are rounded to whole partitions, of the network's 64, which the table shows.
- **Shards**: its worker threads. Empty: one per fast core of that machine (all cores, but on a Mac only the performance
  cores: a shard on an efficiency core would hold the others back), and at most one per partition. Node agents report
  their cores, and the number is remembered; a machine that was never reached gets as many as the engine's. The engine's
  own are the Run page's shards, saved with the project if set. A small network can run faster on fewer: its shards
  spend more time waiting for each other than working.

A machine's shards get equal numbers of its partitions, as far as they go, and wait for the one with the most. Shares
that divide evenly are best: with 8 shards here and 4 there, 75% / 25% (6 and 4 per shard) or 87.5% / 12.5% (7 and 2).
Each machine needs at least as many partitions as it has shards.

**After a run, the cluster panel (on the Run page, above the charts) suggests a split**, with a button that sets it for the next build. The nodes count the
events in each partition, and measure how long they work on them. That tells where the activity is, and how fast each
machine is. Do a run *as fast as possible* for this: then the suggestion also counts waiting for the network between the
machines, and says so if the engine's machine alone would be about as fast. After other runs, and after one that was
paused, it counts the work only, because the nodes may have waited for the clock.

The suggestion is an estimate:

- It goes by the run you did. If other input makes other parts of the network active, another split can be better.
- The gain it gives is the most to expect. The more evenly the machines are loaded, the more of the network's delays they
  wait for.
- A node that had almost nothing to do says little about its speed. It's taken to be as fast as the others, and the
  panel says so: look again after a run with the new split.

An example: a sheet of 5,000 cortical neurons on two machines, with three cores of the same speed on one and one on the
other. The first alone ran at 0.18×, both with equal shares at 0.12×, and with 75% / 25% at 0.24×.

- Results are the same however the network is divided, to the nanosecond, with two exceptions. With a [shortest delay
  between nodes](#how-often-the-nodes-check-in) they depend on which neurons share a node. And if the network pins
  neurons to nodes (`node=`), another division gives neurons other random numbers: another sample of the same network.
- Neurons pinned to a node (`node=`) stay there, and the others fill up the shares. If the network pins more to a node
  than its share, its share doesn't matter.
- The split applies at the next build. It doesn't change during a run.
- A saved run can continue with another split, or on one machine, unless the network pins neurons to nodes. Then it
  continues only with the nodes and shares it was saved with; otherwise opening it says which those are.
- A split that can't be built is refused, and the network that was built before stays as it was.

Over the API: `nodeShards` and `nodeShares` in `build`'s settings.

## Lockstep or best effort

The cluster panel on the Run page has a **Lockstep (exact)** switch.

- **Lockstep** (the default): the nodes check in with each other as often as they could affect each other, and a node
  goes on only once every spike sent to it has arrived. Results are exactly those of a single machine, to the nanosecond
  (unless the network pins neurons to nodes: neurons then get other random numbers than on one machine, which
  ignores pins, so the run is another sample of the same network; it repeats exactly on the same nodes). Each check-in
  costs a network round trip, so this is slower across a network: see [How often the nodes check
  in](#how-often-the-nodes-check-in). Runs as fast as possible always use lockstep.
- **Best effort**: each node follows its own copy of the coordinator's clock (speed, pause, step and resume are
  sent to every node). A spike that arrives after its time is delivered at once and counted. The panel shows each
  link's share of late spikes, and how late they were (99th percentile and worst). Slower runs give spikes more time
  to cross, so lateness falls as the speed drops. Machines need synchronized clocks (NTP; better, PTP): an offset
  between two clocks shows up as lateness on their links.

In best effort nobody waits for a node that can't keep up: it falls further and further behind the others, its spikes
reach them later and later, and views show two different moments at once. **Auto slowdown** (next to the speed) prevents
that. Each node reports every 10 ms how far behind the clock it is and how fast it could go, and the coordinator slows
the clock for all of them to what the slowest can manage; when a node is over 10 ms behind, it also moves the clock back
to it, and the others wait there. It's back at the set speed as soon as every node can keep up. The panel's **Behind**
column shows how far each node is behind, in real time.

- It limits how late spikes are, not whether any are: a node's spikes can still be late by what the others got ahead
  before the clock slowed down, usually a few ms of simulated time at most. A shortest delay between nodes (below) of a
  few ms covers that.
- Results still don't repeat exactly.
- It's for slow networks. Auto slowdown works in lockstep too, which is exact, and with a shortest delay of 5 ms between
  nodes just as fast until round trips get long. A sheet of 5,000 cortical neurons on two machines, one with half the
  cores of the other, with that delay and auto slowdown: at a round trip of 1 ms it ran at 0.10× in lockstep and 0.09×
  in best effort, at 20 ms at 0.08× in both, and at 50 ms at 0.05× and 0.08×.

## How often the nodes check in

In lockstep, the nodes check in with each other once per **shortest delay between them**: a spike can't reach another
node sooner than that, so until then each can go on by itself. A node's own threads still meet as often as the delays
between them need, which costs no network.

A single short connection between two nodes is enough to make them check in often. With a shortest delay of 0.8 ms,
that's 1,250 round trips per simulated second; over a network with a 5 ms round trip, the waiting alone takes over 6 s.

**Settings › Cluster measures the network to each machine** when it's added, and whether its agent answers and runs the
same version (`checkNodes` in the API). It sends each machine up to 200 small messages, one after the other, for at most
2 s, and shows how long each took, on one (logarithmic) time axis for all machines. Dots close together are a steady
connection; dots spread far to the right are a machine that sometimes answers late, which every node then waits for: often
Wi-Fi that sleeps between messages or a weak signal. From the slowest average round trip it works out how fast a run in lockstep can go at
most, however fast the machines are: the shortest delay between nodes divided by the round trip. With 2 ms and a round
trip of 5 ms, that's 0.4× real time. If the engine's machine alone runs the network faster than that, adding a machine
makes it slower. The other way round doesn't follow: a slow machine holds the others back on a fast network too, which
only a run shows.

**Settings › Cluster › Shortest delay between nodes** sets a floor (`nodeDelayMs` in the API): connections between
neurons on different nodes, also ones made during a run, and modulator releases take at least this long. With 5 ms, the
nodes check in 200 times per simulated second. Connections within a node don't change.

- **0, the default:** every delay is as the network describes, and results are exactly those of one machine.
- **Otherwise** a run (in lockstep) still repeats exactly on the same nodes, but it's a slightly different network:
  which connections are longer depends on which neurons share a node. Learning that depends on spike timing (STDP) sees
  those spikes later, so over a long run connections between nodes can end up weaker than ones within a node. In a sheet
  of 5,000 cortical neurons with 0.8 ms synapses, they were 0.7% weaker after 8 s of background activity with 5 ms, and
  0.1% with 2 ms; what it learned from a short strong input was the same. Keep it well below the times that matter to
  the network, and smaller for long runs that learn.
- More than 10 ms saves nothing further: the nodes check in at least that often.
- In best effort there are no check-ins, but the floor gives spikes more time to arrive, so fewer are late.
- Live input and Stop take effect at a check-in, so they can come up to two of them later.
- A saved run keeps the delays it had. If it continues with a shortest delay between nodes, connections that are between
  nodes there take at least that long too.

The setting applies at the next build. The cluster panel shows the floor in use, the number of check-ins in the run, and
how long the coordinator waited: for the network (when every node was waiting), and otherwise for the others to finish
their part.

## Saved runs

**Save** on the Run page keeps the whole run as it is at that moment: the network, the inputs, every neuron and connection, and the
signals on their way. It can continue later from the Recordings page, on as many machines and shards as you like then, exactly
as it would have here.

A run can be saved at any time: while it runs, while it's paused, or when it has stopped, on one machine or on a cluster. A
run that goes on waits while its state is written, and its clock stands still meanwhile, so it isn't behind afterwards. Its
spikes, weights and recording are the same as if it had never been saved.

**Save every … minutes** has the run do that by itself. If a machine fails, the run can [go on](#going-on-after-a-failure) from
its last save. If the app does, open the save on the Recordings page. Either way you lose at most what ran since. It's off unless you switch it on, and the project remembers it. The minutes are real time during which the run goes on.
Each session keeps the last two of these saves (marked *automatic* on the Recordings page), and an older one is only deleted once
a newer one is complete. Runs you save yourself stay.

- Every machine saves its own part, all at the same time, on its own disk. Then the engine's machine puts the parts together
  in one file, and the others delete theirs. Each needs space for its part in the meantime.
- When a saved run is opened, the engine's machine sends each machine the part that it runs now.
- Neither takes much memory: parts are written, sent and read a few megabytes at a time.
- The file is compressed. For example, 400,000 neurons with 20 connections each take about 100 MB, a second to save, and two seconds
  to open after the network is built (all on one computer with 4 cores).
- Machines that each go by their own clock (without lockstep) come together for a save: those that are behind first catch up
  with the one that is furthest. After that they go on as before.
- Runs that earlier versions saved still open. Earlier versions can't open those of this one.
- A file that is damaged or cut off is refused. If saving fails, for example because the disk is full, no file is left, and the
  run goes on. A run that couldn't save itself says so, and tries again next time.

## Going on after a failure

If a machine of the cluster fails during a run, the run ends everywhere, and the Run page says which machine it was. This
happens as soon as its connection breaks. A machine that's cut off without a word, or that hangs, counts as lost when nothing has been
heard of it for 30 seconds. A busy machine says that it's still there, however long a window takes it.

**Go on from … s** then continues the run from its last save, whether you made it or the run did:

- It uses the machines that Settings lists now, without those that don't answer, and the Run page's shards. So you can also give
  it another machine first.
- What the run did after the save, it does again. Its result is the same as if nothing had failed, on however many machines
  it goes on. (Without lockstep no run repeats exactly, so this one doesn't either.)
- Its recording goes on, too: what came after the save is cut off, and recorded again. In the end there's one recording, with no gap and
  nothing twice. The chart of the whole run stays as well. If recording only began after the save, the run goes on
  with a new recording, and says so.
- Input from outside (a camera, a microphone, a program, the mouse) isn't repeated: it goes on with what comes in now. The same goes for
  pulses that you fired, and parameters that you changed, after the save.
- With no save there's nothing to go on from: build the network, and start again.

A run doesn't go on by itself. If the engine's own machine fails, open the last save on the Recordings page: it continues as a new session.

## Containers

The `Dockerfile` builds one image with the server and the UI; the same image runs a node agent:

```sh
docker build -t spikes .
docker run --rm -p 7070:7070 -v "$PWD/token:/run/secrets/spikes-token:ro" -v spikes-data:/data spikes
docker run --rm --network host spikes --node --listen 0.0.0.0:7400
```

Nodes open connections to each other on ports chosen when a network is built, so cluster containers need host
networking. `docker-compose.cluster.yml` starts a coordinator and two agents on one host to try it out.

## Limits

- A node that fails or disconnects ends the run. You can [go on](#going-on-after-a-failure) from its last save, without that
  node.
- Every node holds the network's description and wiring (not just its share), and the coordinator lists every
  synapse: fine for a few machines, not yet for networks of hundreds of millions of neurons.
- Every machine must run the same version of spikes; a coordinator refuses a node of another version.
- Clock offsets between machines aren't estimated or corrected; best effort relies on NTP or PTP.
