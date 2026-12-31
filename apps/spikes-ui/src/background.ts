// The random input that a network's own description gives neurons all the time (`background`), in words.

import type { Network } from "@spikes/client";

/** How many neurons are named. */
const NAMED = 4;

const number = (v: number) => v.toLocaleString("en-US", { maximumFractionDigits: 3 });

/** One line for each kind of input: who gets it, and what. */
export function backgroundLines(network: Pick<Network, "neurons" | "background">): string[] {
  return (network.background ?? []).map(({ rateHz, inputMv, members }) => {
    const count = members.reduce((sum, [from, to]) => sum + to - from, 0);
    const names: string[] = [];
    for (const [from, to] of members) for (let i = from; i < to && names.length < NAMED; i++) names.push(network.neurons.at(i)!.name);
    const others = count - names.length;
    const who = others > 0 ? `${names.join(", ")} and ${number(others)} more` : names.join(", ");
    return `${who}: ${number(rateHz)} Hz of ${number(inputMv).replace("-", "−")} mV${count > 1 ? " each" : ""}`;
  });
}
