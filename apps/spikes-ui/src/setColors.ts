// The 3D view's colors by the network's sets (`sets=[…]` in its description). Sets may overlap, but a neuron has one
// color: that of the smallest set it's in, which says most about it (`nociceptive` rather than `sensory`).

import { listedPlaces, type Network } from "@spikes/client";
import { PALETTE } from "./layoutHelpers";

/** The layouts' palette without its gray (which is for neurons in no set), and as many more: a network may have many sets. */
const COLORS = [
  ...PALETTE.filter((c) => c !== "#7f7f7f"),
  ...["#ffbb33", "#00755e", "#b5179e", "#98df8a", "#5a3fd6", "#ff9896", "#8a9a00", "#aec7e8", "#c49c94", "#c5b0d5", "#9edae5"],
];

type Drawn = Pick<Network, "listed" | "neurons" | "sets">;

/** For each neuron that the 3D view draws (the network's listed ones), the set that colors it: the smallest it's in, and
 *  of equal ones the first; -1: none. */
export function setsOf(network: Drawn): Int32Array {
  const { sets } = network;
  const of = new Int32Array(network.listed.length).fill(-1);
  const placeOf = listedPlaces(network);
  sets.forEach(({ members }, k) => {
    for (const neuron of members) {
      const i = placeOf(neuron);
      if (i !== undefined && (of[i]! < 0 || members.length < sets[of[i]!]!.members.length)) of[i] = k;
    }
  });
  return of;
}

export interface SetColors {
  /** Each drawn neuron's. */
  colors: string[];
  /** The sets that color any neuron, in the description's order, with all of their members that are drawn (also those that a
   *  smaller set colors). */
  sets: Array<{ name: string; color: string; members: Set<number> }>;
  /** The drawn neurons in no set. */
  rest: Set<number>;
}

/** The colors of a network's neurons by its sets; `neutral`: of those in none. */
export function setColors(network: Drawn, neutral: string): SetColors {
  const { listed, sets } = network;
  const of = setsOf(network);
  const placeOf = listedPlaces(network);
  const used = new Set(of);
  const color = new Map<number, string>();
  sets.forEach((_, k) => used.has(k) && color.set(k, COLORS[color.size % COLORS.length]!));
  return {
    colors: Array.from(of, (k) => color.get(k) ?? neutral),
    sets: [...color].map(([k, c]) => ({ name: sets[k]!.name, color: c, members: new Set(sets[k]!.members.filter((i) => placeOf(i) !== undefined)) })),
    rest: new Set(listed.flatMap((n, i) => (of[i] === -1 ? [n.index] : []))),
  };
}
