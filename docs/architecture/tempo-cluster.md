# tempo over several machines

A cluster runs **one** simulation over several processes or hosts ("nodes"). `tempo-runtime` knows how to split
actors over nodes and when to hand messages to another node. `tempo-cluster` supplies the [`Link`] between them: the
transport and the cross-node window protocol. `spikes-session` adds the application side: a coordinator, node agents,
and what the nodes tell the coordinator of their events. For running a cluster, see [cluster.md](../cluster.md).

## Deployment

![One simulation over several machines](img/cluster-deployment.png)

Two kinds of connection:
- **Control** (coordinator → each agent): request/response for building, running and per-neuron requests, and for
  collecting a recording after its run.
- **Mesh** (every pair of nodes): the simulation's own traffic. Spikes go straight from node to node, not through
  the coordinator. Window reports and decisions go between each node and the coordinator. What viewers show of a node's
  events, and its system notices, go to the coordinator.

## Placement across nodes

![Placement across nodes](img/cluster-placement.png)

Every node builds the **same network in the same order**, so every node has the same directory: which ID block
lives on which (node, shard). Each node keeps only its own actors. Partitions go to nodes as contiguous ranges, then
to each node's shards. A description can also pin neurons to a named node. IDs don't depend on placement, so a strict
cluster run gives exactly the results of one process.

## Building a cluster

![Building a cluster](img/cluster-build.png)

## A run in lockstep (strict, exact)

Each node runs the ordinary window loop. Its **last shard to reach the barrier** calls `Link::decide`, which makes
the barrier span the cluster:

![A run in lockstep](img/cluster-lockstep.png)

Each window costs a network round trip, so lockstep across a network is slower, but it is exact to the nanosecond.
Runs as fast as possible always use lockstep.

## A run in best effort

![A run in best effort](img/cluster-best-effort.png)

Slower speeds give spikes more slack to cross, so the share of late spikes falls as the speed drops. Clock offsets
between machines show up as lateness, which is why NTP or PTP matters here.

## A node that's lost

A connection that breaks ends the run on every node. One that just goes silent (a cable pulled, a machine that hangs) is noticed
by time: a thread of each link sends `Alive` every few seconds, whatever the shards do, so a node with a long window is
never silent. When nothing has come from a node for 30 seconds, whoever notices tells the others (`Failed`), and all of them
give up with the same reason, which names the node. Nodes only watch each other during a run that isn't paused, and nobody holds the
coordinator's silence against it: it may be a laptop that was put to sleep.

## Seeing the whole network from the coordinator

![Seeing the whole network from the coordinator](img/cluster-events.png)

What a node sends is limited by the viewers' budgets, not by how much its neurons do, so the coordinator doesn't become
the bottleneck of a large network. For the picture of the whole run each node counts its own neurons' spikes, and is asked
only for the rows and columns that are drawn. Each also keeps its neurons' latest spikes, and is asked for them only when
somebody looks closely or a moment is saved. A recording has every event, and stays on the nodes' own disks until the run is over.
If the coordinator then can't get a node's part, the recording's `incomplete.txt` says where it is.

## Code map

| Concern | Where |
| --- | --- |
| Node placement, `Link` trait, window report/decision | `crates/tempo-runtime/src/cluster.rs` |
| Strict protocol, best effort, arrival statistics | `crates/tempo-cluster/src/link.rs` |
| Memory and TCP transports | `crates/tempo-cluster/src/transport.rs` |
| Wire format (postcard), field codecs | `crates/tempo-cluster/src/wire.rs` |
| Coordinator, node agent, control protocol, collecting recordings | `crates/spikes-session/src/cluster.rs` |
| What viewers want of a node's events, and its part of their frames | `crates/spikes-session/src/watching.rs` |
| The spikes of the whole run, counted on each node, and the latest one by one | `crates/spikes-session/src/{overview,recent}.rs` |

[`Link`]: ../../crates/tempo-runtime/src/cluster.rs
