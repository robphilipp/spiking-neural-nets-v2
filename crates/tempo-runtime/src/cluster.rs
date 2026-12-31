//! Running one simulation over several processes or hosts ("nodes").
//!
//! Every node builds the same network in the same order, so every node has the same directory (which ID block lives
//! where), but each keeps only its own share of the actors: partitions are spread over nodes as contiguous ranges,
//! then over each node's shards (see [`crate::placement`]). A message to an actor on another node goes into a
//! per-node outbox and leaves at the end of the window, through a [`Link`]: the transport and the cross-node window
//! protocol, implemented outside this crate (`tempo-cluster`).
//!
//! With a link, the nodes agree on **epochs**: as long as the shortest delay between nodes, so nothing sent in one can
//! reach another node before it ends. Each node goes through an epoch by itself, in its own shards' windows. At the end
//! its last shard to arrive at the barrier reports to the link, which returns the next epoch for everyone (in strict
//! mode, the coordinator decides it from every node's report, and a node only goes on once every message sent to it has
//! arrived). Since event order never depends on where an
//! actor runs, a strict cluster run gives exactly the results of a single-process run.

use std::any::Any;

use tempo_core::{ActorId, OrderKey, SimDuration, SimTime};

use crate::{EdgeIdx, GroupId, SpatialBroadcast, TopologyOp};

/// Where this runtime sits in a cluster: its node index, and every node's shard and partition counts (in node order).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodePlacement {
    /// This node.
    pub node: u32,
    /// How many shards each node runs.
    pub shards_per_node: Vec<usize>,
    /// How many partitions each node runs (all of them together: every partition); empty for equal numbers: see
    /// [`share_out`] to give a faster node more. Results don't depend on it, if which partition an actor is in doesn't.
    pub partitions_per_node: Vec<u32>,
}

impl NodePlacement {
    /// A single node with `shards` shards (no cluster).
    pub fn single(shards: usize) -> Self {
        Self {
            node: 0,
            shards_per_node: vec![shards],
            partitions_per_node: Vec::new(),
        }
    }

    /// Number of nodes.
    pub fn nodes(&self) -> u32 {
        self.shards_per_node.len() as u32
    }

    /// The partitions node `node` runs: `[first, end)`.
    pub fn partitions_of(&self, node: u32, partitions: u32) -> (u32, u32) {
        if let Some(&count) = self.partitions_per_node.get(node as usize) {
            let first = self.partitions_per_node[..node as usize].iter().sum();
            return (first, first + count);
        }
        let n = u64::from(self.nodes());
        let p = u64::from(partitions);
        let first = |k: u64| (k * p).div_ceil(n) as u32;
        (first(u64::from(node)), first(u64::from(node) + 1))
    }

    /// The node and shard that run `partition`.
    pub fn home_of(&self, partition: u32, partitions: u32) -> (u32, u16) {
        let (mut node, mut range) = (0, (0, 0));
        // (Adding up all shares before each node's would take long for many nodes.)
        for (k, &count) in (0..).zip(&self.partitions_per_node) {
            (node, range) = (k, (range.1, range.1 + count));
            if partition < range.1 {
                break;
            }
        }
        if self.partitions_per_node.is_empty() {
            node = (u64::from(partition) * u64::from(self.nodes()) / u64::from(partitions)) as u32;
            range = self.partitions_of(node, partitions);
        }
        let (first, end) = range;
        assert!((first..end).contains(&partition), "a partition below `partitions`");
        let shards = self.shards_per_node[node as usize] as u64;
        let shard = (u64::from(partition - first) * shards / u64::from(end - first)) as u16;
        (node, shard)
    }
}

/// Divides `partitions` over nodes in proportion to `shares` (each ≥ 0, and not all 0), as closely as whole partitions
/// allow: for [`NodePlacement::partitions_per_node`]. A node whose share is well below one partition gets none.
pub fn share_out(shares: &[f64], partitions: u32) -> Vec<u32> {
    let total: f64 = shares.iter().sum();
    let exact: Vec<f64> = shares.iter().map(|s| s / total * f64::from(partitions)).collect();
    let mut counts: Vec<u32> = exact.iter().map(|e| e.floor() as u32).collect();
    // What's left goes to the largest remainders (the first nodes, of equal ones).
    let mut order: Vec<usize> = (0..shares.len()).collect();
    let remainder = |i: usize| exact[i] - exact[i].floor();
    order.sort_by(|&a, &b| remainder(b).total_cmp(&remainder(a)));
    let left = partitions.saturating_sub(counts.iter().sum()) as usize;
    for &i in order.iter().cycle().take(left) {
        counts[i] += 1;
    }
    counts
}

/// A broadcast's target, as sent to another node.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum BroadcastTarget {
    /// Every member of a group (see [`crate::Runtime::add_group`]).
    Group(GroupId),
    /// Every positioned actor within a region.
    Region(SpatialBroadcast),
}

/// An event for another node.
#[derive(Debug)]
pub enum RemoteItem<M> {
    /// A message for one actor.
    Message {
        /// The receiving actor.
        dst: ActorId,
        /// The message.
        msg: M,
    },
    /// A message through a route edge.
    Routed {
        /// The receiving actor.
        dst: ActorId,
        /// The receiver's index for the edge.
        edge: EdgeIdx,
        /// The message.
        msg: M,
    },
    /// A broadcast, expanded on the receiving node (for every shard: see [`ALL_SHARDS`]).
    Broadcast {
        /// Who receives it.
        target: BroadcastTarget,
        /// The message.
        msg: M,
    },
    /// An update to field number `field` (in the order fields were added), for every shard.
    Field {
        /// The field's index.
        field: u16,
        /// The update: the field's `Update` type, boxed. A link encodes it with the codec registered for the field.
        update: Box<dyn Any + Send>,
    },
    /// A change to the route of an actor on the receiving node.
    Topology {
        /// The actor.
        owner: ActorId,
        /// The change.
        op: TopologyOp,
    },
    /// A send along its sender's route, for the receiving node's slices of it (sent to [`ALL_SHARDS`]; the shards holding
    /// a slice deliver its edges). The key's sender and sequence number are the send's.
    Fanout {
        /// The send's time: each edge is delivered at this plus its delay.
        base: SimTime,
        /// The message.
        msg: M,
    },
    /// A change to the receiving shard's slice of a route (forwarded by the node of the actor that sends along it).
    Slice {
        /// That actor.
        owner: ActorId,
        /// The change.
        op: TopologyOp,
    },
}

/// The `shard` of a [`Remote`] that every shard of the receiving node gets (broadcasts and field updates).
pub const ALL_SHARDS: u16 = u16::MAX;

/// An event for another node: which of its shards, the event's order key, and the event.
#[derive(Debug)]
pub struct Remote<M> {
    /// The receiving shard on the destination node, or [`ALL_SHARDS`].
    pub shard: u16,
    /// When, and in what order, it's delivered.
    pub key: OrderKey,
    /// The event.
    pub item: RemoteItem<M>,
}

/// One node's report at the end of an epoch: its earliest pending event, the lookahead it proposes, and whether it
/// wants the run to stop.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WindowReport {
    /// The earliest event this node knows of (pending, or just sent elsewhere); `SimTime::MAX` for none.
    pub next: SimTime,
    /// The shortest delay of anything from another node to this one.
    pub lookahead: SimDuration,
    /// This node's clock asks to stop.
    pub stop: bool,
}

/// The next epoch, as agreed by every node.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WindowDecision {
    /// Its start.
    pub start: SimTime,
    /// Its end (exclusive).
    pub end: SimTime,
    /// The agreed lookahead between nodes.
    pub lookahead: SimDuration,
    /// End the run.
    pub stop: bool,
    /// Save the run's state before going on (there is no epoch then).
    pub save: bool,
}

impl WindowDecision {
    /// Ends the run.
    pub const STOP: Self = Self {
        start: SimTime::MAX,
        end: SimTime::MAX,
        lookahead: SimDuration::MAX,
        stop: true,
        save: false,
    };
}

/// A runtime's connection to the other nodes of its cluster. See the module documentation.
///
/// Calls come from shard threads: `send` from any shard at the end of each window, `receive` from each shard after
/// each barrier, `decide` from one shard per epoch (the node's last to arrive) while the others wait.
pub trait Link<M>: Send + Sync {
    /// Sends events produced in the window just finished to `node`. They must reach it before `decide` lets the next
    /// epoch start there.
    fn send(&self, node: u32, events: Vec<Remote<M>>);

    /// Hands `shard` (a shard of this node) every event that has arrived for it, in any order. The sink returns how
    /// late each one was (zero if on time), for the link's statistics.
    fn receive(&self, shard: u16, sink: &mut dyn FnMut(OrderKey, RemoteItem<M>) -> SimDuration);

    /// Whether the nodes keep in step (the default): each epoch starts only once every node is done with the last.
    /// Otherwise each node goes by its own clock, and an epoch is one window. It doesn't change during a run.
    fn is_lockstep(&self) -> bool {
        true
    }

    /// The barrier across the cluster: given this node's report, returns the next epoch. On the node that
    /// decides (the coordinator), `decide` turns the cluster's reduced report into the decision, using that node's
    /// clock (which it may wait for). While waiting, call `idle` regularly: it applies control commands, so a paused cluster can still be
    /// inspected. Return [`WindowDecision::STOP`] if the cluster has failed.
    fn decide(
        &self,
        report: WindowReport,
        decide: &dyn Fn(WindowReport, &mut dyn FnMut()) -> WindowDecision,
        idle: &mut dyn FnMut(),
    ) -> WindowDecision;

    /// Waits until every node has called this as often as this one in this run, and what they sent before has arrived.
    /// Returns the earliest and the latest of the times they called it with. `None` if it can't be: another node's run is
    /// over, or the cluster has failed.
    fn meet(&self, at: SimTime) -> Option<(SimTime, SimTime)> {
        Some((at, at))
    }

    /// Whether another node waits in [`Self::meet`] for this one. (If the nodes keep in step, [`Self::decide`] tells them all
    /// to meet at the same time instead.)
    fn is_called(&self) -> bool {
        false
    }

    /// This node's run begins: every node takes part in every run.
    fn begins(&self) {}

    /// This node's run is over.
    fn ends(&self) {}
}
