import type { BuildSettings, Cluster, ClusterNode } from "@spikes/client";

// The machines a network is spread over (Settings › Cluster), and how it's divided between them.

/** How many partitions of about equal work the engine divides a network into, whatever it runs on. A machine's share
 *  is a number of them, and its shards get them in equal numbers, as far as they go. */
export const PARTITIONS = 64;

/** A node agent on another machine. */
export interface Machine {
  /** The name a network can pin neurons to (`node=name`); empty for none. */
  name: string;
  /** `host:port`. */
  address: string;
  /** How many shards it runs; null: as many as the Run page says, like this machine. */
  shards: number | null;
  /** Its share of the network, relative to the other machines' in use. */
  share: number;
  /** Used by the next build. */
  on: boolean;
}

export interface Machines {
  /** This machine's (the engine's) share. */
  mainShare: number;
  machines: Machine[];
}

/** Node agents from text: `host:port` or `name=host:port`, comma-separated, each with this share. */
export const parseMachines = (text: string, share = 100): Machine[] =>
  text
    .split(",")
    .map((entry) => entry.trim())
    .filter(Boolean)
    .map((entry) => {
      const at = entry.indexOf("=");
      return { name: at < 0 ? "" : entry.slice(0, at).trim(), address: entry.slice(at + 1).trim(), shards: null, share, on: true };
    });

/** Why a machine can't have this name, if it can't. */
export const nameProblem = (name: string): string | null =>
  name === "main" ? "main is the engine's own name" : /[=,]/.test(name) ? "A name can't have = or , in it" : null;

/** The machines the next build uses besides this one. */
export const inUse = (machines: Machine[]): Machine[] => machines.filter((m) => m.on && m.address !== "");

/** How a build is spread over the machines in use, for the engine; `shards`: the Run page's. */
export function clusterSettings(
  { mainShare, machines, nodeDelayMs }: Machines & { nodeDelayMs: number },
  shards: number,
): Required<Pick<BuildSettings, "nodes" | "nodeShards" | "nodeShares" | "nodeDelayMs">> {
  const used = inUse(machines);
  // As whole partitions, so that the engine builds just what the Settings page shows. (If one gets none, the engine is to
  // say so.)
  const shares = [mainShare, ...used.map((m) => m.share)];
  const partitions = shareOut(shares);
  return {
    nodes: used.map((m) => (m.name ? `${m.name}=${m.address}` : m.address)),
    nodeShards: used.map((m) => m.shards ?? shards),
    nodeShares: used.length === 0 ? [] : partitions.includes(0) ? shares : partitions,
    nodeDelayMs,
  };
}

/** The partitions each machine gets, by its share, as the engine divides them (`share_out` in tempo-runtime). */
export function shareOut(shares: number[]): number[] {
  const total = shares.reduce((a, b) => a + b, 0);
  const exact = shares.map((s) => (s / total) * PARTITIONS);
  const counts = exact.map(Math.floor);
  const remainder = (i: number) => exact[i]! - Math.floor(exact[i]!);
  const order = shares.map((_, i) => i).sort((a, b) => remainder(b) - remainder(a));
  const left = PARTITIONS - counts.reduce((a, b) => a + b, 0);
  for (let k = 0; k < left; k++) counts[order[k % order.length]!]!++;
  return counts;
}

/** A machine's share, of the machines in use, in percent. (`machine`: -1 for this one, or an index of `machines`.) */
export function percentOf({ mainShare, machines }: Machines, machine: number): number {
  const total = mainShare + inUse(machines).reduce((sum, m) => sum + m.share, 0);
  return (100 * (machine < 0 ? mainShare : machines[machine]!.share)) / total;
}

/** Gives a machine (as for `percentOf`) `percent` of the network; the others in use divide the rest as they did. */
export function withPercent(all: Machines, machine: number, percent: number): Machines {
  const share = machine < 0 ? all.mainShare : all.machines[machine]!.share;
  const others = (share * 100) / percentOf(all, machine) - share;
  if (!(others > 0)) return all; // (The only one: it has everything.)
  // (The shares then add up to 100, so that they stay percentages. Those of machines not in use keep their proportion.)
  const scale = (100 - percent) / others;
  return {
    mainShare: machine < 0 ? percent : all.mainShare * scale,
    machines: all.machines.map((m, i) => ({ ...m, share: i === machine ? percent : m.share * scale })),
  };
}

/** Divides the network over the machines in use (this one first) in these proportions. */
export function withShares({ mainShare, machines }: Machines, shares: number[]): Machines {
  const used = inUse(machines);
  const before = mainShare + used.reduce((sum, m) => sum + m.share, 0);
  const scale = before / shares.reduce((a, b) => a + b, 0);
  return {
    mainShare: shares[0]! * scale,
    machines: machines.map((m) => (used.includes(m) ? { ...m, share: shares[used.indexOf(m) + 1]! * scale } : m)),
  };
}

/** What a run on a cluster says about how well it's divided. */
type Measured = Pick<Cluster, "flatOut" | "networkMs"> & { nodes: Pick<ClusterNode, "runMs" | "shardsWaitedMs" | "partitions" | "pinned">[] };

export type Suggestion =
  /** Divided like this, it would run about `faster` times as fast (at most, if waiting wasn't counted). */
  | { kind: "split"; partitions: number[]; faster: number }
  /** It's divided about as well as it can be. */
  | { kind: "fits" }
  /** The first machine alone would be about as fast, or faster: the others are too slow to help, or `waiting` for the
   *  network between them costs more than they help. */
  | { kind: "alone"; waiting: boolean }
  /** A better division would need less on this node (its index) than what the network pins there. */
  | { kind: "pinned"; node: number };

/** Less work than this (ms, all shards together) says little about how fast a machine is. */
const ENOUGH_WORK_MS = 100;
/** A gain smaller than this isn't worth another build. */
const WORTHWHILE = 1.05;

/** How the network could be divided better, from how busy each node (the coordinator first) was in a run. Null if
 *  that isn't known yet. After a run as fast as possible, waiting is counted: when even the busiest shard waited, it was
 *  for the network between the machines, or for shards that were busier for a moment. In other runs it may have waited
 *  for the clock, and only the work is counted. It's an estimate: it takes every partition of a node to be as much work
 *  as its others, though where the activity is can make some of them much more. */
export function suggestSplit({ nodes, flatOut, networkMs }: Measured): Suggestion | null {
  const shards = nodes.map((n) => n.shardsWaitedMs.length);
  const work = nodes.map((n) => n.shardsWaitedMs.reduce((sum, w) => sum + Math.max(0, n.runMs - w), 0));
  if (nodes.length < 2 || shards.includes(0) || work.some((w) => w < ENOUGH_WORK_MS) || nodes.some((n) => n.partitions === 0)) return null;
  // How long one of its shards worked on one partition. Everyone waits for the busiest shard, which has the most.
  const each = work.map((w, i) => w / nodes[i]!.partitions);
  const busiest = (counts: number[]) => Math.max(...counts.map((count, i) => Math.ceil(count / shards[i]!) * each[i]!));
  const now = busiest(nodes.map((n) => n.partitions));
  const alone = Math.ceil(PARTITIONS / shards[0]!) * each[0]!;
  const waiting = flatOut ? Math.min(...nodes.flatMap((n) => n.shardsWaitedMs.map((w) => Math.max(0, w)))) : 0;
  // One machine's shards would wait for each other too, but not for the network.
  const waitingAlone = waiting - Math.min(networkMs, waiting);

  // The shortest time in which all shards together get through every partition, each shard having at least one.
  const least = Math.max(...each);
  const capacity = (time: number) => each.map((e, i) => shards[i]! * Math.floor(time / e + 1e-9));
  const sum = (counts: number[]) => counts.reduce((a, b) => a + b, 0);
  const times = each.flatMap((e) => Array.from({ length: PARTITIONS }, (_, k) => (k + 1) * e)).sort((a, b) => a - b);
  const best = times.find((t) => t >= least && sum(capacity(t)) >= PARTITIONS);
  if (best === undefined) return null;
  // They may have time for more partitions than there are: fewer, then, for those that would be the busiest.
  const counts = capacity(best);
  while (sum(counts) > PARTITIONS) {
    const load = counts.map((count, i) => (count > shards[i]! ? (count * each[i]!) / shards[i]! : -1));
    const most = load.indexOf(Math.max(...load));
    if (load[most]! < 0) return null; // (More shards than partitions: the engine wouldn't build it.)
    counts[most]!--;
  }

  const faster = (now + waiting) / (best + waiting);
  if (alone + waitingAlone <= (best + waiting) * WORTHWHILE && alone + waitingAlone < now + waiting) return { kind: "alone", waiting: alone > best * WORTHWHILE };
  if (faster < WORTHWHILE) return { kind: "fits" };
  // Pinned neurons stay where they are, whatever the shares: a node can't have less than those.
  const pinned = nodes.findIndex((n, i) => n.pinned > Math.min(n.partitions, counts[i]!) / PARTITIONS + 0.01);
  if (pinned >= 0) return { kind: "pinned", node: pinned };
  return { kind: "split", partitions: counts, faster };
}
