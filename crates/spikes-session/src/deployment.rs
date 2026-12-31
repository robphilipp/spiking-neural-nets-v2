//! Where a built network runs: its nodes and their shards, and how its populations and sets are spread over the nodes, with the pins (`node=`) that asked for it.

use spikes_dna::{NetworkDescription, NeuronRuns, Placement};

/// Where a built network runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Deployment {
    /// Every node, this engine (`main`) first, then the node agents in the order given.
    pub nodes: Vec<DeployedNode>,
    /// The populations and sets, and neurons listed alone that are pinned, in description order.
    pub groups: Vec<DeployedGroup>,
    /// The nodes the description names (`nodes=[(name=…)]`).
    pub declared_nodes: Vec<String>,
    /// What doesn't fit: pins that weren't honored, named nodes no agent is.
    pub warnings: Vec<String>,
}

/// One node of a deployment.
#[derive(Clone, Debug, PartialEq)]
pub struct DeployedNode {
    /// Its name: `main` for this engine, the name given to a node agent (`name=host:port`), or empty.
    pub name: String,
    /// `host:port` of a node agent; empty for this engine.
    pub address: String,
    /// Neurons on each of its shards.
    pub shard_neurons: Vec<u64>,
    /// Synapses it made (onto its own neurons), when built.
    pub synapses: u64,
}

/// Where a neuron of a built network runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeuronHome {
    /// Its node (an index into [`Deployment::nodes`]).
    pub node: u32,
    /// Its shard on that node.
    pub shard: u16,
    /// The node it's pinned to (`node=`; its own, its population's or a set's), if any, whether or not the pin could be
    /// honored.
    pub pin: Option<String>,
}

/// What a group is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupKind {
    Population,
    Set,
    /// A neuron listed on its own (listed only when pinned).
    Neuron,
}

/// A population, set or pinned neuron, and where its neurons run.
#[derive(Clone, Debug, PartialEq)]
pub struct DeployedGroup {
    pub name: String,
    pub kind: GroupKind,
    /// The node it's pinned to (`node=`), if any.
    pub pinned: Option<String>,
    /// Its neurons on each node (as `Deployment::nodes`).
    pub per_node: Vec<u64>,
}

impl Deployment {
    /// `agents`: the node agents built on (`host:port` or `name=host:port`; empty for this engine alone).
    /// `agent_shards`: their shards (empty: `shards`, as here). `homes`: neurons one after another on the same shard, in
    /// order: until which one, and their node and shard. `synapses`: each node's synapses.
    pub(crate) fn new(
        description: &NetworkDescription,
        agents: &[String],
        shards: usize,
        agent_shards: &[usize],
        homes: &[(u32, (u32, u16))],
        synapses: &[u64],
        replay: bool,
    ) -> Self {
        let entries = crate::cluster::node_entries(agents);
        let mut nodes = vec![DeployedNode {
            name: "main".into(),
            address: String::new(),
            shard_neurons: vec![0; shards],
            synapses: 0,
        }];
        nodes.extend(entries.iter().enumerate().map(|(k, (name, address))| DeployedNode {
            name: name.clone().unwrap_or_default(),
            address: address.clone(),
            shard_neurons: vec![0; agent_shards.get(k).copied().unwrap_or(shards)],
            synapses: 0,
        }));
        for (node, &count) in nodes.iter_mut().zip(synapses) {
            node.synapses = count;
        }
        let mut next = 0;
        for &(end, (node, shard)) in homes {
            let count = u64::from(end - std::mem::replace(&mut next, end));
            if let Some(n) = nodes.get_mut(node as usize) {
                if n.shard_neurons.len() <= shard as usize {
                    n.shard_neurons.resize(shard as usize + 1, 0);
                }
                n.shard_neurons[shard as usize] += count;
            }
        }

        let spread = |members: &NeuronRuns| {
            let mut per_node = vec![0u64; nodes.len()];
            for range in members.ranges() {
                let from = homes.partition_point(|&(end, _)| end <= range.start);
                let mut start = range.start;
                for &(end, (node, _)) in &homes[from..] {
                    let end = end.min(range.end);
                    per_node[(node as usize).min(nodes.len() - 1)] += u64::from(end - start);
                    start = end;
                    if start == range.end {
                        break;
                    }
                }
            }
            per_node
        };
        let mut groups: Vec<DeployedGroup> = Vec::new();
        for (neuron, i) in description.neurons.listed().iter().zip(0..) {
            if neuron.node.is_some() {
                groups.push(DeployedGroup {
                    name: neuron.id.clone(),
                    kind: GroupKind::Neuron,
                    pinned: neuron.node.clone(),
                    per_node: spread(&NeuronRuns::from(i..i + 1)),
                });
            }
        }
        for p in &description.populations {
            groups.push(DeployedGroup {
                name: p.name.clone(),
                kind: GroupKind::Population,
                pinned: p.node.clone(),
                per_node: spread(&NeuronRuns::from(p.first..p.first + p.count)),
            });
        }
        for s in &description.sets {
            groups.push(DeployedGroup {
                name: s.name.clone(),
                kind: GroupKind::Set,
                pinned: s.node.clone(),
                per_node: spread(&s.members),
            });
        }

        let mut warnings = Vec::new();
        let named = |name: &str| nodes.iter().any(|n| n.name == name);
        if replay {
            warnings.push("A replay runs on this engine alone: pins are ignored.".into());
        } else if nodes.len() == 1 {
            if groups.iter().any(|g| g.pinned.as_deref().is_some_and(|p| p != "main")) {
                warnings.push(
                    "Built on this engine alone: pins to other nodes are ignored. Give node agents those \
                     names in Settings › Cluster to place them."
                        .into(),
                );
            }
        } else {
            // (A pin to a node no agent is refuses the build; a named node nothing is pinned to doesn't.)
            for name in &description.nodes {
                if !named(name) {
                    warnings.push(format!(
                        "The network names node '{name}', but no node agent is named '{name}'."
                    ));
                }
            }
            warnings.extend(better_by_area(description));
        }
        Self {
            nodes,
            groups,
            declared_nodes: description.nodes.clone(),
            warnings,
        }
    }
}

/// From so many neurons on, a machine that knows only its own part of the network saves much.
const MANY: usize = 1_000_000;

/// What to do about a large network on several machines, each of which goes through all of its neurons.
fn better_by_area(description: &NetworkDescription) -> Option<String> {
    let much = description.neurons.len() > MANY;
    (much && description.placement == Placement::ByNeuron && !description.pins_any()).then(|| {
        "Every machine has to go through all of the network's neurons to find its own. With placement=by_area at the top \
         of the network file, each makes only its own part. Random neurons are then in other places."
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::better_by_area;

    #[test]
    fn a_large_network_is_better_divided_by_area() {
        let suggested = |more: &str, count: u32, own: &str| {
            let text = format!(
                "({more} nodes=[(name=edge)], populations=[(name=a, count={count}, line=(from=[0, 0, 0], to=[9, 9, 9]){own})])"
            );
            better_by_area(&spikes_dna::parse(&text).unwrap()).is_some()
        };
        assert!(suggested("", 1_000_001, ""));
        assert!(!suggested("", 1_000_000, ""));
        assert!(!suggested("placement=by_area,", 1_000_001, ""));
        // (That doesn't go together with it.)
        assert!(!suggested("", 1_000_001, ", node=edge"));
    }
}
