// The 3D view's colors by the network's sets (`sets=[…]` in its description). Sets may overlap, but a neuron has one
// color: that of the smallest set it's in, which says most about it (`nociceptive` rather than `sensory`).

import type { NeuronSet } from "@spikes/client";
import { PALETTE } from "./layoutHelpers";

/** The layouts' palette without its gray (which is for neurons in no set), and as many more: a network may have many sets. */
const COLORS = [
  ...PALETTE.filter((c) => c !== "#7f7f7f"),
  ...["#ffbb33", "#00755e", "#b5179e", "#98df8a", "#5a3fd6", "#ff9896", "#8a9a00", "#aec7e8", "#c49c94", "#c5b0d5", "#9edae5"],
];

/** For each of `neurons` neurons, the set that colors it: the smallest it's in, and of equal ones the first; -1: none. */
export function setsOf(neurons: number, sets: readonly NeuronSet[]): Int32Array {
  const of = new Int32Array(neurons).fill(-1);
  sets.forEach((set, k) => {
    for (const i of set.members) if (of[i]! < 0 || set.members.length < sets[of[i]!]!.members.length) of[i] = k;
  });
  return of;
}

export interface SetColors {
  /** Each neuron's. */
  colors: string[];
  /** The sets that color any neuron, in the description's order, with all of their members (also those that a smaller set
   *  colors). */
  sets: Array<{ name: string; color: string; members: Set<number> }>;
  /** The neurons in no set. */
  rest: Set<number>;
}

/** The colors of a network's neurons by its sets; `neutral`: of those in none. */
export function setColors(neurons: number, sets: readonly NeuronSet[], neutral: string): SetColors {
  const of = setsOf(neurons, sets);
  const used = new Set(of);
  const color = new Map<number, string>();
  sets.forEach((_, k) => used.has(k) && color.set(k, COLORS[color.size % COLORS.length]!));
  return {
    colors: Array.from(of, (k) => color.get(k) ?? neutral),
    sets: [...color].map(([k, c]) => ({ name: sets[k]!.name, color: c, members: new Set(sets[k]!.members) })),
    rest: new Set(Array.from(of.keys()).filter((i) => of[i] === -1)),
  };
}
