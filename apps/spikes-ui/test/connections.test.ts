import type { Network } from "@spikes/client";
import { describe, expect, it } from "vitest";
import { type ConnectionIndex, incomingOf, outgoingOf } from "../src/connections";

/** A network of `n` neurons with these synapses, `[pre, post]`. */
const net = (n: number, synapses: Array<[number, number]>): Pick<Network, "neurons" | "synapses"> =>
  ({
    neurons: Array.from({ length: n }, (_, index) => ({ index })),
    synapses: synapses.map(([pre, post]) => ({ pre, post })),
  }) as unknown as Pick<Network, "neurons" | "synapses">;

/** The neurons at the other ends of neuron `i`'s connections, from an index. */
const of = (index: ConnectionIndex, i: number) => Array.from(index.neurons.slice(index.offsets[i], index.offsets[i + 1]));

describe("each neuron's connections", () => {
  const network = net(4, [[2, 0], [0, 1], [2, 3], [0, 3], [2, 2]]);

  it("lists the neurons each neuron sends to, whatever order the synapses come in", () => {
    const outgoing = outgoingOf(network);
    expect([0, 1, 2, 3].map((i) => of(outgoing, i))).toEqual([[1, 3], [], [0, 3, 2], []]);
  });

  it("lists the neurons each neuron receives from", () => {
    const incoming = incomingOf(network);
    expect([0, 1, 2, 3].map((i) => of(incoming, i))).toEqual([[2], [0], [2], [2, 0]]);
  });

  it("handles a network with no synapses", () => {
    expect([0, 1, 2].map((i) => of(outgoingOf(net(3, [])), i))).toEqual([[], [], []]);
    expect([0, 1, 2].map((i) => of(incomingOf(net(3, [])), i))).toEqual([[], [], []]);
  });
});
