// The neurons of a big network, of which the engine sends the populations and only some of the neurons.

import { describe, expect, it } from "vitest";
import { type ListedNeuron, listedPlaces, locate, networkOf, populationsOf, unlocated } from "../src";
import type { Network as SentNetwork } from "../src/generated/index";

const neuron = (index: number, name: string, population: string, more: Partial<ListedNeuron> = {}): ListedNeuron => ({
  index,
  name,
  population,
  kind: "integrator",
  inhibitory: population === "inh",
  spikeMv: population === "inh" ? -1 : 1,
  position: [index, 0, 0],
  cell: 0,
  ...more,
});

/** `alone`, then 6 of `exc`, then 4 of `inh` (with names of their own), then `last`; of the populations, 2 and 1 are listed. */
const sent = (): SentNetwork => ({
  neuronCount: 12,
  neurons: [neuron(0, "alone", ""), neuron(2, "exc-1", "exc"), neuron(5, "exc-4", "exc"), neuron(8, "b", "inh"), neuron(11, "last", "")],
  populations: [
    { name: "exc", first: 1, count: 6, names: null, kind: "integrator", inhibitory: false, spikeMv: 1 },
    { name: "inh", first: 7, count: 4, names: ["a", "b", "c", "d"], kind: "integrator", inhibitory: true, spikeMv: -1 },
  ],
  synapses: [],
  synapseCount: 0,
  modulators: [],
  learningRules: [],
  sets: [{ name: "some", members: [[0, 1], [3, 6]] }],
  shape: null,
  body: null,
  timeStepMs: null,
  notInSteps: null,
  background: [],
});
const NAMES = ["alone", "exc-0", "exc-1", "exc-2", "exc-3", "exc-4", "exc-5", "a", "b", "c", "d", "last"];

describe("a big network", () => {
  it("has every neuron, listed or not", () => {
    const { neurons, listed } = networkOf(sent());
    expect(neurons.length).toBe(12);
    expect(listed).toHaveLength(5);
    expect(neurons.map((n) => n.name)).toEqual(NAMES);
    expect(neurons.map((n) => n.index)).toEqual(NAMES.map((_, i) => i));
    expect([...neurons].map((n) => n.name)).toEqual(NAMES);
    expect(NAMES.map((_, i) => neurons.at(i)!.name)).toEqual(NAMES);
    expect(neurons.at(3)).toEqual({ index: 3, name: "exc-2", population: "exc", kind: "integrator", inhibitory: false, spikeMv: 1 });
    expect(neurons.at(5)).toEqual(neuron(5, "exc-4", "exc"));
    expect(neurons.filter((n) => n.inhibitory).map((n) => n.name)).toEqual(["a", "b", "c", "d"]);
    expect(neurons.at(12)).toBeUndefined();
    expect(neurons.at(-1)).toBeUndefined();
  });

  it("looks no further than it needs to", () => {
    const { neurons } = networkOf(sent());
    const seen: number[] = [];
    expect(neurons.find((n, i) => (seen.push(i), n.name === "exc-2"))?.index).toBe(3);
    expect(seen).toEqual([0, 1, 2, 3]);
    expect(neurons.find((n) => n.name === "nobody")).toBeUndefined();
  });

  it("knows its populations and where its listed neurons are among them", () => {
    const network = networkOf(sent());
    expect(populationsOf(network.neurons)).toEqual([{ name: "exc", count: 6 }, { name: "inh", count: 4 }]);
    const placeOf = listedPlaces(network);
    expect([0, 1, 2, 5, 8, 11].map(placeOf)).toEqual([0, undefined, 1, 2, 3, 4]);
  });

  it("writes out the sets' neurons", () => {
    expect(networkOf(sent()).sets.map((s) => [s.name, s.members])).toEqual([["some", [0, 3, 4, 5]]]);
  });

  it("learns the positions of more neurons", () => {
    const network = networkOf(sent());
    expect(unlocated(network, [0, 2, 3, 9])).toEqual([3, 9]);
    locate(network, [neuron(3, "exc-2", "exc"), neuron(9, "c", "inh")]);
    expect(unlocated(network, [0, 2, 3, 9])).toEqual([]);
    expect(network.neurons.at(9)!.position).toEqual([9, 0, 0]);
    expect(network.neurons.map((n) => n.name)).toEqual(NAMES);
    expect(network.listed).toHaveLength(5);
  });

  it("says so if a neuron is in no population and wasn't sent", () => {
    const network = sent();
    network.neurons.pop();
    expect(() => networkOf(network).neurons.map((n) => n.name)).toThrow("neuron 11");
  });
});

describe("a small network", () => {
  it("has the neurons as they were sent", () => {
    const small = networkOf({ ...sent(), neuronCount: 5, populations: [], sets: [] });
    expect(small.neurons).toBe(small.listed);
    expect(populationsOf(small.neurons)).toEqual([{ name: "exc", count: 2 }, { name: "inh", count: 1 }]);
    expect(listedPlaces(small)(3)).toBe(3);
  });
});
