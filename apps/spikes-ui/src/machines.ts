import type { BuildSettings, Cluster, ClusterNode } from "@spikes/client";

// The machines a network is spread over (Settings › Cluster), and how it's divided between them.

/** How many partitions the engine divides a network into, whatever it runs on, each expected to be about equal work. A
 *  machine's share is a number of them, and its shards get them in equal numbers, as far as they go. */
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

/** The nodes check in with each other at least this often (ms of simulated time), however long the delays between them. */
const LONGEST_WINDOW_MS = 10;

/** What a round trip over the network allows a run in lockstep, however fast the machines are: every check-in takes at
 *  least one, and lets the nodes go on by the shortest delay between them (`delayMs`). `speed`: simulated seconds per
 *  second, at most. */
export function networkLimit(roundTripMs: number, delayMs: number): { checkIns: number; speed: number } {
  const every = Math.min(delayMs, LONGEST_WINDOW_MS);
  return { checkIns: 1000 / every, speed: every / roundTripMs };
}

/** What a run on a cluster says about how well it's divided. */
type Measured = Pick<Cluster, "flatOut" | "networkMs"> & {
  nodes: Pick<ClusterNode, "runMs" | "shardsWaitedMs" | "partitionEvents" | "cores" | "partitions" | "pinned">[];
};

export type Suggestion =
  /** Divided like this, it would run about `faster` times as fast (at most, if waiting wasn't counted). `unsure`: a node
   *  (its index) that had too little to do to say how fast it is, taken to be as fast as the others. */
  | { kind: "split"; partitions: number[]; faster: number; unsure: number | null }
  /** It's divided about as well as it can be. */
  | { kind: "fits" }
  /** The first machine alone would be about as fast, or faster: the others are too slow to help, or `waiting` for the
   *  network between them costs more than they help. */
  | { kind: "alone"; waiting: boolean }
  /** A better division would need less on this node (its index) than what the network pins there. */
  | { kind: "pinned"; node: number };

/** Less work than this (ms, on all shards of a node together) says little. */
const ENOUGH_WORK_MS = 100;
/** A node whose shards worked less than this much of what the busiest shard did had little but overhead to do. */
const ENOUGH_TO_DO = 0.1;
/** A gain smaller than this isn't worth another build: the same run varies about as much from one time to the next. */
const WORTHWHILE = 1.1;
/** One machine that takes at most this much longer than all of them does as well. */
const ABOUT_AS_FAST = 1.05;

const sum = (numbers: number[]) => numbers.reduce((a, b) => a + b, 0);

/** How the network could be divided better, from a run: which partitions the events were in, and how long each node (the
 *  coordinator first) worked on its events. Null if that isn't known yet. After a run as fast as possible, waiting is
 *  counted: when even the busiest shard waited, it was for the network between the machines, or for shards that were
 *  busier for a moment. In other runs it may have waited for the clock, and only the work is counted. It's an estimate:
 *  it takes a node's events to be equally much work, and other runs to be active where this one was. */
export function suggestSplit({ nodes, flatOut, networkMs }: Measured): Suggestion | null {
  const shards = nodes.map((n) => n.shardsWaitedMs.length);
  const events = nodes.flatMap((n) => n.partitionEvents);
  if (nodes.length < 2 || shards.includes(0) || nodes.some((n) => n.partitionEvents.length !== n.partitions) || events.length !== PARTITIONS) return null;
  const worked = nodes.map((n) => n.shardsWaitedMs.map((w) => Math.max(0, n.runMs - w)));
  const busiest = Math.max(...worked.flat());
  // (More shards than cores: they were waiting for a core some of that time.)
  const work = worked.map((shard, i) => Math.min(sum(shard), nodes[i]!.cores * nodes[i]!.runMs));
  if (Math.max(...work) < ENOUGH_WORK_MS) return null;

  // How long a shard of each node works on an event. That of a node with little to do is mostly overhead: it isn't slower
  // than that, and may well be as fast as the others.
  const measured = nodes.map((n, i) => (sum(n.partitionEvents) > 0 ? work[i]! / sum(n.partitionEvents) : Infinity));
  const busy = worked.map((shard) => sum(shard) / shard.length >= ENOUGH_TO_DO * busiest);
  const fastest = Math.min(...measured.filter((_, i) => busy[i]));
  const known = measured.map((ms, i) => busy[i]! || ms <= fastest);
  const each = measured.map((ms, i) => (known[i] ? ms : fastest));
  if (!each.every(Number.isFinite)) return null;

  // How long node `i` takes for `count` partitions from `first` on. Everyone waits for its busiest shard, or for all of
  // them if they have to take turns. (They get the partitions as the engine gives them out: `home_of` in tempo-runtime.)
  const before = [0];
  for (const e of events) before.push(before.at(-1)! + e);
  const time = (i: number, first: number, count: number) => {
    const start = (shard: number) => before[first + Math.ceil((shard * count) / shards[i]!)]!;
    return each[i]! * Math.max((before[first + count]! - before[first]!) / nodes[i]!.cores, ...Array.from({ length: shards[i]! }, (_, shard) => start(shard + 1) - start(shard)));
  };
  const partitions = nodes.map((n) => n.partitions);
  const now = Math.max(...partitions.map((count, i) => time(i, sum(partitions.slice(0, i)), count)));
  const alone = time(0, 0, PARTITIONS);
  const waiting = flatOut ? Math.min(...nodes.flatMap((n) => n.shardsWaitedMs.map((w) => Math.max(0, w)))) : 0;
  // One machine's shards would wait for each other too, but not for the network.
  const waitingAlone = waiting - Math.min(networkMs, waiting);

  // The shortest time in which they get through all of it; and of the divisions that take that, one that has the others
  // finish early too, and moves few partitions.
  const shortest = divide(shards, time, Math.max);
  if (!shortest) return null; // (More shards than partitions: the engine wouldn't build it.)
  const best = shortest.cost;
  const counts = divide(
    shards,
    (i, first, count) => {
      const t = time(i, first, count) / best;
      return t > 1 + 1e-9 ? Infinity : t ** 2 + 1e-3 * ((count - partitions[i]!) / PARTITIONS) ** 2;
    },
    (a, b) => a + b,
  )!.counts;

  const faster = (now + waiting) / (best + waiting);
  if (known[0] && alone + waitingAlone <= (best + waiting) * ABOUT_AS_FAST && alone + waitingAlone < now + waiting) return { kind: "alone", waiting: alone > best * ABOUT_AS_FAST };
  if (faster < WORTHWHILE) return { kind: "fits" };
  // Pinned neurons stay where they are, whatever the shares: a node can't have less than those.
  const pinned = nodes.findIndex((n, i) => n.pinned > Math.min(n.partitions, counts[i]!) / PARTITIONS + 0.01);
  if (pinned >= 0) return { kind: "pinned", node: pinned };
  const unsure = known.indexOf(false);
  return { kind: "split", partitions: counts, faster, unsure: unsure < 0 ? null : unsure };
}

/** The cheapest way to divide the partitions, in order, over nodes with these shards (each needs a partition). `cost`: of
 *  node `i` for `count` partitions from `first` on; `together`: of nodes' costs. */
function divide(shards: number[], cost: (i: number, first: number, count: number) => number, together: (a: number, b: number) => number): { cost: number; counts: number[] } | null {
  // The best for the nodes so far, by how many partitions they have.
  let best: ({ cost: number; counts: number[] } | undefined)[] = [{ cost: 0, counts: [] }];
  shards.forEach((least, i) => {
    const next: typeof best = [];
    best.forEach((sofar, first) => {
      if (!sofar) return;
      for (let count = least; first + count <= PARTITIONS; count++) {
        const total = together(sofar.cost, cost(i, first, count));
        if (total < (next[first + count]?.cost ?? Infinity)) next[first + count] = { cost: total, counts: [...sofar.counts, count] };
      }
    });
    best = next;
  });
  return best[PARTITIONS] ?? null;
}
