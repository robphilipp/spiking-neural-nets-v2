import type { Network } from "@spikes/client";

/**
 * Connections indexed by neuron, in compressed rows: neuron `i`'s are `neurons[offsets[i]]` up to (not including)
 * `neurons[offsets[i + 1]]` -- the neurons at their other ends -- and `inhibitory` says, for each, whether it's
 * inhibitory (1) or excitatory (0), and `synapses` which of the network's synapses it is. Found once per network, so hovering a neuron doesn't search every synapse.
 */
export interface ConnectionIndex {
  offsets: Int32Array;
  neurons: Int32Array;
  inhibitory: Uint8Array;
  synapses: Int32Array;
}

/** The connections indexed by one end (`from`), listing the other (`to`). */
function indexBy(network: Pick<Network, "neurons" | "synapses">, from: "pre" | "post", to: "pre" | "post"): ConnectionIndex {
  const n = network.neurons.length;
  const offsets = new Int32Array(n + 1);
  for (const syn of network.synapses) offsets[syn[from] + 1]! += 1;
  for (let i = 0; i < n; i++) offsets[i + 1]! += offsets[i]!;
  const neurons = new Int32Array(network.synapses.length);
  const inhibitory = new Uint8Array(network.synapses.length);
  const synapses = new Int32Array(network.synapses.length);
  const next = offsets.slice(0, n);
  network.synapses.forEach((syn, i) => {
    const k = next[syn[from]]!++;
    neurons[k] = syn[to];
    inhibitory[k] = syn.inhibitory ? 1 : 0;
    synapses[k] = i;
  });
  return { offsets, neurons, inhibitory, synapses };
}

/** Each neuron's outgoing connections: the neurons it sends to. */
export const outgoingOf = (network: Pick<Network, "neurons" | "synapses">): ConnectionIndex => indexBy(network, "pre", "post");

/** Each neuron's incoming connections: the neurons it receives from. */
export const incomingOf = (network: Pick<Network, "neurons" | "synapses">): ConnectionIndex => indexBy(network, "post", "pre");
