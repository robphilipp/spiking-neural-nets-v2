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

In the UI, set **Settings › Cluster › Nodes** to the agents, e.g. `10.0.0.5:7400, 10.0.0.6:7400`, then build on
the Run page. Every node runs the Run page's shard count. Over the API, pass `nodes` in `build`'s settings.

## How it works

- Every node builds the same network from the same description and keeps only its own neurons: the network is
  split into 64 spatial partitions, spread over the nodes, then over each node's shards. A neuron's ID doesn't depend
  on where it runs, so results don't either.
- Spikes between nodes go directly from node to node over TCP, in batches. Dopamine (and any modulator) reaches every
  node.
- Synthetic inputs (background input, pulses, signals) don't cross between nodes: every node runs its own copy of each
  input, with the same random stream, and drives its own neurons, which get exactly what one source would send them.
- Weight changes are sent to the coordinator only while a viewer shows weights or the run is recorded.
- Every node's spikes, membrane traces, weight changes and system notices are forwarded to the coordinator, so the
  usual views and recordings show the whole network.
- The cluster panel shows how busy each node is: how much of the time its shards worked rather than waited (for other
  shards or nodes, or for the clock), on average and for its busiest shard; over the last second while running, over the
  whole run afterwards. The node with the busiest shard holds the others back; if none is close to 100%, the nodes are
  mostly waiting for the network or the clock.
- Requests about one neuron (inspecting it, observing it, connecting or pruning) go to the node that has it.

## Lockstep or best effort

The cluster panel on the Run page has a **Lockstep (exact)** switch.

- **Lockstep** (the default): the nodes check in with each other as often as they could affect each other, and a node
  goes on only once every spike sent to it has arrived. Results are exactly those of a single machine, to the nanosecond
  (unless the network pins neurons to nodes: a pinned neuron gets other random numbers than on one machine, which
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
- A saved run keeps the delays it had, wherever it continues.

The setting applies at the next build. The cluster panel shows the floor in use and the number of check-ins.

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

- A node that fails or disconnects ends the run with an error; there is no recovery or checkpointing yet.
- Every node holds the network's description and wiring (not just its share), and the coordinator lists every
  synapse: fine for a few machines, not yet for networks of hundreds of millions of neurons.
- All nodes run the same number of shards.
- Every machine must run the same version of spikes; a coordinator refuses a node of another version.
- Clock offsets between machines aren't estimated or corrected; best effort relies on NTP or PTP.
