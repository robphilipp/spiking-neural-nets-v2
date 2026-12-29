import type { ClusterNode } from "@spikes/client";

/** How much of the time a node's shards worked (0 to 1): on average, and the shard that worked the most. */
export interface Busy {
  average: number;
  busiest: number;
}

type Measured = Pick<ClusterNode, "runMs" | "shardsWaitedMs">;

/** How busy a node was since `before`, an earlier reading of the same run, or over its whole run so far without one.
 *  `null` if there's nothing (new) to go by: it hasn't reported yet, or not since `before`. */
export function busyOf(now: Measured, before?: Measured): Busy | null {
  // (Less run time than before: another run has started since.)
  const since = before && before.runMs <= now.runMs && before.shardsWaitedMs.length === now.shardsWaitedMs.length ? before : undefined;
  const run = now.runMs - (since?.runMs ?? 0);
  if (run <= 0 || now.shardsWaitedMs.length === 0) return null;
  const shares = now.shardsWaitedMs.map((w, i) => Math.min(1, Math.max(0, 1 - (w - (since?.shardsWaitedMs[i] ?? 0)) / run)));
  return { average: shares.reduce((a, b) => a + b, 0) / shares.length, busiest: Math.max(...shares) };
}
