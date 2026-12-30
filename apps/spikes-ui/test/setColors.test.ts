import type { ListedNeuron, NeuronSet } from "@spikes/client";
import { describe, expect, it } from "vitest";
import { setColors, setsOf } from "../src/setColors";

/** A network of `n` neurons, of which only the `listed` are drawn (default: all). */
function network(n: number, sets: NeuronSet[], listed = Array.from({ length: n }, (_, i) => i)) {
  const neuron = (index: number) => ({ index, name: `n${index}` }) as ListedNeuron;
  return { neurons: Array.from({ length: n }, (_, i) => neuron(i)), listed: listed.map(neuron), sets };
}

describe("colors by the network's sets", () => {
  const sets = [
    { name: "sensory", members: [0, 1, 2, 3] },
    { name: "touch", members: [1, 2] },
    { name: "also touch", members: [2, 1] },
    { name: "motor", members: [4] },
  ];

  it("are each neuron's smallest set's, whatever their order", () => {
    expect([...setsOf(network(6, sets))]).toEqual([0, 1, 1, 0, 3, -1]);
    expect([...setsOf(network(6, [...sets].reverse()))]).toEqual([3, 1, 1, 3, 0, -1]);
  });

  it("have a key: the sets that color any, with all their members, and the rest", () => {
    const { colors, sets: key, rest } = setColors(network(6, sets), "gray");
    expect(key.map((s) => s.name)).toEqual(["sensory", "touch", "motor"]);
    expect([...key[0]!.members]).toEqual([0, 1, 2, 3]);
    expect(new Set(key.map((s) => s.color)).size).toBe(3);
    expect(colors).toEqual([key[0]!.color, key[1]!.color, key[1]!.color, key[0]!.color, key[2]!.color, "gray"]);
    expect([...rest]).toEqual([5]);
  });

  it("are those of the neurons drawn, in a big network", () => {
    const big = network(1000, [
      { name: "most", members: Array.from({ length: 900 }, (_, i) => i) },
      { name: "few", members: [500, 501, 502] },
    ], [0, 450, 501, 950]);
    const { colors, sets: key, rest } = setColors(big, "gray");
    expect(colors).toEqual([key[0]!.color, key[0]!.color, key[1]!.color, "gray"]);
    expect(key.map((s) => [...s.members])).toEqual([[0, 450, 501], [501]]);
    expect([...rest]).toEqual([950]);
  });

  it("differ for twenty sets", () => {
    const many = Array.from({ length: 20 }, (_, i) => ({ name: `s${i}`, members: [i] }));
    expect(new Set(setColors(network(20, many), "gray").colors).size).toBe(20);
  });
});
