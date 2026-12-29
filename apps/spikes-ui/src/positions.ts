// The positions that an input file's layouts go by. A big network comes without most neurons' positions (see `Network` in
// the client), so those needed are asked for.

import { type ListedNeuron, locate, type Network, unlocated } from "@spikes/client";
import { byPosition } from "./channelLayout";
import { type InputFile, targetNeurons } from "./inputFile";

/** Who knows the neurons (the engine's client). */
export interface NeuronSource {
  getNeurons(session: number, neurons: number[]): Promise<ListedNeuron[]>;
}

/** The most neurons to ask for at once. */
const AT_ONCE = 50_000;

/** Makes sure that `network` has the positions of `neurons`. */
export async function locateNeurons(client: NeuronSource, session: number, network: Network, neurons: number[]): Promise<void> {
  const missing = unlocated(network, neurons);
  for (let i = 0; i < missing.length; i += AT_ONCE) locate(network, await client.getNeurons(session, missing.slice(i, i + AT_ONCE)));
}

/** The target neurons that the file's sources map their channels to by position. */
export function positionTargets(file: InputFile, network: Network): number[] {
  const targets = new Set<number>();
  for (const s of file.sources.filter(byPosition)) {
    try {
      for (const n of targetNeurons(s.targets, network)) targets.add(n);
    } catch {
      // (The source says so itself: an unknown set or a bad pattern.)
    }
  }
  return [...targets];
}
