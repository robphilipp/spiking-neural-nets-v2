// A built network as the app uses it. The engine lists every neuron of a network of up to 50,000. Of a bigger one it sends the
// populations, from which every neuron's name and type follow, and only some of the neurons with their positions.

import type { Network as SentNetwork, NetworkPreview as SentPreview, Neuron as SentNeuron, Population } from "./generated/index";

/** A neuron with everything there is to know about it, as the engine sends it. */
export type ListedNeuron = SentNeuron;

/** A neuron. In a big network, only the listed ones come with their position and spatial cell (see {@link Network.listed}). */
export type Neuron = Omit<SentNeuron, "position" | "cell"> & Partial<Pick<SentNeuron, "position" | "cell">>;

/** What an array can do that needn't have all its items at once (an array will do, too). */
export interface ListOf<T> extends Iterable<T> {
  readonly length: number;
  at(index: number): T | undefined;
  forEach(each: (item: T, index: number) => void): void;
  map<U>(of: (item: T, index: number) => U): U[];
  filter(test: (item: T, index: number) => unknown): T[];
  find(test: (item: T, index: number) => unknown): T | undefined;
}

/** All neurons of a network, by index. In a big network, most are made when asked for: keep the few that you need. */
export type NeuronList = ListOf<Neuron>;

/** A named set of neurons from the network description. */
export interface NeuronSet {
  name: string;
  /** Its neurons (indices). */
  readonly members: number[];
}

/** A built network. */
export interface Network extends Pick<SentNetwork, "synapses" | "synapseCount" | "modulators" | "learningRules">, Partial<Pick<SentNetwork, "timeStepMs" | "notInSteps" | "shape" | "body" | "background">> {
  /** All neurons, by index. */
  neurons: NeuronList;
  /** The neurons that the engine lists, in order of index: all of them, unless the network is a big one. */
  listed: ListedNeuron[];
  /** The description's sets, in description order. */
  sets: NeuronSet[];
}

/** A description's network, built just to look at. The counts and pins are those of the listed neurons, in order. */
export type NetworkPreview = Omit<SentPreview, "network"> & { network: Network };

/** The neurons of a big network: those in populations are made when asked for, but for the listed ones. */
class PopulationNeurons implements NeuronList {
  private readonly listed = new Map<number, ListedNeuron>();

  constructor(
    readonly length: number,
    listed: ListedNeuron[],
    private readonly populations: Population[],
  ) {
    for (const n of listed) this.listed.set(n.index, n);
  }

  at(index: number): Neuron | undefined {
    if (!Number.isInteger(index) || index < 0 || index >= this.length) return undefined;
    let [low, high] = [0, this.populations.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (this.populations[middle]!.first <= index) low = middle + 1;
      else high = middle;
    }
    const p = this.populations[low - 1];
    return this.listed.get(index) ?? (p && index < p.first + p.count ? member(p, index) : undefined);
  }

  *[Symbol.iterator](): Iterator<Neuron> {
    for (let i = 0; i < this.length; i++) yield this.at(i)!;
  }

  forEach(each: (neuron: Neuron, index: number) => void): void {
    this.find((n, i) => {
      each(n, i);
      return false;
    });
  }

  map<T>(of: (neuron: Neuron, index: number) => T): T[] {
    const all: T[] = [];
    this.forEach((n, i) => all.push(of(n, i)));
    return all;
  }

  filter(test: (neuron: Neuron, index: number) => unknown): Neuron[] {
    const found: Neuron[] = [];
    this.forEach((n, i) => test(n, i) && found.push(n));
    return found;
  }

  find(test: (neuron: Neuron, index: number) => unknown): Neuron | undefined {
    let i = 0;
    const among = (end: number, make: (index: number) => Neuron): Neuron | undefined => {
      for (; i < end; i++) {
        const n = this.listed.get(i) ?? make(i);
        if (test(n, i)) return n;
      }
      return undefined;
    };
    const missing = (index: number): never => {
      throw new Error(`the engine didn't send neuron ${index}`);
    };
    for (const p of this.populations) {
      const found = among(p.first, missing) ?? among(p.first + p.count, (index) => member(p, index));
      if (found) return found;
    }
    return among(this.length, missing);
  }

  /** Each population's name, and how many neurons it has. */
  sizes(): Array<[string, number]> {
    return this.populations.map((p) => [p.name, p.count]);
  }

  /** From now on, these come with their positions. */
  add(neurons: ListedNeuron[]): void {
    for (const n of neurons) this.listed.set(n.index, n);
  }
}

const member = (p: Population, index: number): Neuron => ({
  index,
  name: p.names?.[index - p.first] ?? `${p.name}-${index - p.first}`,
  population: p.name,
  kind: p.kind,
  inhibitory: p.inhibitory,
  spikeMv: p.spikeMv,
});

/** The populations of a list of neurons and their sizes, in order. */
export function populationsOf(neurons: ListOf<Pick<Neuron, "population">>): Array<{ name: string; count: number }> {
  const known = populationsKnown.get(neurons);
  if (known) return known;
  const counts = new Map<string, number>();
  const add = (name: string, count: number) => counts.set(name, (counts.get(name) ?? 0) + count);
  if (neurons instanceof PopulationNeurons) for (const [name, count] of neurons.sizes()) add(name, count);
  else neurons.forEach((n) => n.population && add(n.population, 1));
  const populations = [...counts].map(([name, count]) => ({ name, count }));
  populationsKnown.set(neurons, populations);
  return populations;
}

const populationsKnown = new WeakMap<object, Array<{ name: string; count: number }>>();

/** Where each neuron (by index) is among the network's listed ones; undefined for one that isn't. */
export function listedPlaces({ listed, neurons }: Pick<Network, "listed" | "neurons">): (neuron: number) => number | undefined {
  if (listed.length === neurons.length) return (neuron) => neuron;
  const places = new Map(listed.map((n, i) => [n.index, i]));
  return (neuron) => places.get(neuron);
}

/** Which of these neurons (indices) of a network have no known position: in a big network, those that the engine didn't list. */
export const unlocated = (network: Pick<Network, "neurons">, neurons: number[]): number[] => neurons.filter((i) => !network.neurons.at(i)?.position);

/** Adds the positions of neurons of a big network (from `getNeurons`) to what is known of it. */
export function locate(network: Pick<Network, "neurons">, neurons: ListedNeuron[]): void {
  if (network.neurons instanceof PopulationNeurons) network.neurons.add(neurons);
}

/** The network that the engine sent. */
export function networkOf(sent: SentNetwork): Network {
  const { neuronCount, neurons: listed, populations, sets, ...rest } = sent;
  return {
    ...rest,
    neurons: listed.length === neuronCount ? listed : new PopulationNeurons(neuronCount, listed, populations),
    listed,
    sets: sets.map(({ name, members }) => {
      let all: number[] | null = null;
      return {
        name,
        // (Written out only when needed: a set can be most of a big network.)
        get members() {
          return (all ??= members.flatMap(([from, end]) => Array.from({ length: end - from }, (_, k) => from + k)));
        },
      };
    }),
  };
}
