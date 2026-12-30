// The way a connection takes from its sending neuron to its receiving one: straight, or bent where it would leave the network's
// shape (the engine says where).

import type { Network, Synapse } from "@spikes/client";

type Point = readonly [number, number, number];

/** A connection's way: its ends, and its corners in between. Null if an end's position isn't known (in a big network). */
export function pathOf(network: Pick<Network, "neurons">, synapse: Pick<Synapse, "pre" | "post" | "corners">): Point[] | null {
  const [from, to] = [network.neurons.at(synapse.pre)?.position, network.neurons.at(synapse.post)?.position];
  return from && to ? [from, ...(synapse.corners ?? []), to] : null;
}

/** How long a way is, µm. */
export function lengthOf(path: readonly Point[]): number {
  let sum = 0;
  for (let i = 1; i < path.length; i++) sum += Math.hypot(...([0, 1, 2] as const).map((d) => path[i]![d] - path[i - 1]![d]));
  return sum;
}

/** Adds a way's pieces, each as its two ends. Returns how many. */
export function pushPieces(points: number[], path: readonly Point[]): number {
  for (let i = 1; i < path.length; i++) points.push(...path[i - 1]!, ...path[i]!);
  return path.length - 1;
}

/** The way that comes nearest to a point of the view (its index), if one comes within `reach`. `project` says where a place is in
 *  the view (null: behind the viewer). */
export function nearestPath(
  paths: Iterable<readonly Point[] | null>,
  project: (at: Point) => { x: number; y: number } | null,
  at: { x: number; y: number },
  reach: number,
): number | undefined {
  let nearest: number | undefined;
  let least = reach;
  let index = -1;
  for (const path of paths) {
    index++;
    let from: { x: number; y: number } | null = null;
    for (const point of path ?? []) {
      const to = project(point);
      if (from && to) {
        const [dx, dy] = [to.x - from.x, to.y - from.y];
        const square = dx * dx + dy * dy;
        const along = square > 0 ? Math.min(1, Math.max(0, ((at.x - from.x) * dx + (at.y - from.y) * dy) / square)) : 0;
        const away = Math.hypot(from.x + along * dx - at.x, from.y + along * dy - at.y);
        if (away <= least && (away < least || nearest === undefined)) {
          least = away;
          nearest = index;
        }
      }
      from = to;
    }
  }
  return nearest;
}
