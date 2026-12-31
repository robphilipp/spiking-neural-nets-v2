import type { BuildSettings, Cluster, ClusterNode } from "@spikes/client";

// The machines a network is spread over (Settings › Cluster), and how it's divided between them.

/** How many partitions the engine divides a network into, whatever it runs on, each expected to be about equal work. A
 *  machine runs a number of them, and its shards get them in equal numbers, as far as they go. */
export const PARTITIONS = 64;

/** A node agent on another machine. */
export interface Machine {
  /** The name a network can pin neurons to (`node=name`); empty for none. */
  name: string;
  /** `host:port`. */
  address: string;
  /** How many shards it runs; null: one per fast core (see `shardsOf`). */
  shards: number | null;
  /** How many fast cores it has, from when it was last checked; null: not known. */
  cores: number | null;
  /** How much of the network it runs, in percent; 0: not set yet (see `withRoom`). This machine runs the rest. */
  share: number;
  /** Used by the next build. */
  on: boolean;
}

/** Node agents from text: `host:port` or `name=host:port`, comma-separated. */
export const parseMachines = (text: string): Machine[] =>
  text
    .split(",")
    .map((entry) => entry.trim())
    .filter(Boolean)
    .map((entry) => {
      const at = entry.indexOf("=");
      return { name: at < 0 ? "" : entry.slice(0, at).trim(), address: entry.slice(at + 1).trim(), shards: null, cores: null, share: 0, on: true };
    });

/** What a node agent (`name=host:port`, or `host:port`) is called in a text. */
export const calledMachine = (node: string): string => {
  const at = node.indexOf("=");
  return at < 0 ? node : `${node.slice(0, at)} (${node.slice(at + 1)})`;
};

/** Why a machine can't have this name, if it can't. */
export const nameProblem = (name: string): string | null =>
  name === "main" ? "main is the engine's own name" : /[=,]/.test(name) ? "A name can't have = or , in it" : null;

/** The machines the next build uses besides this one. */
export const inUse = (machines: Machine[]): Machine[] => machines.filter((m) => m.on && m.address !== "");

/** The least this machine keeps, in percent: about one partition. */
export const LEAST_MAIN = 1.6;

/** How much of the network is left for this machine, in percent. */
export const mainShare = (machines: Machine[]): number => 100 - sum(inUse(machines).map((m) => m.share));

/** The partitions of the machines in use, this one first. Each of the others gets its share in whole ones, whatever the
 *  others have, and this one the rest. */
export function partitionsOf(machines: Machine[]): number[] {
  const others = inUse(machines).map((m) => Math.max(1, Math.round((m.share / 100) * PARTITIONS)));
  return [PARTITIONS - sum(others), ...others];
}

/** The machines, with a share for those in use that have none yet, or (of the ones at `changed`) more than this machine
 *  has left: they divide what it has evenly with it. The others keep theirs. */
export function withRoom(machines: Machine[], changed: number[] = []): Machine[] {
  const used = inUse(machines);
  const without = new Set(used.filter((m) => !(m.share > 0)));
  const full = (left: number) => left < LEAST_MAIN - 1e-9;
  if (full(mainShare(machines))) for (const i of changed) if (used.includes(machines[i]!)) without.add(machines[i]!);
  const each = (100 - sum(used.filter((m) => !without.has(m)).map((m) => m.share))) / (without.size + 1);
  // (No room at all: everyone gets as much.)
  if (full(each)) return withEqual(machines);
  return machines.map((m) => (without.has(m) ? { ...m, share: each } : m));
}

/** Divides the network evenly over the machines in use. */
export const withEqual = (machines: Machine[]): Machine[] => {
  const used = inUse(machines);
  return machines.map((m) => (used.includes(m) ? { ...m, share: 100 / (used.length + 1) } : m));
};

/** Gives the machines in use these partitions (this one's first, which are what's left). */
export function withPartitions(machines: Machine[], partitions: number[]): Machine[] {
  const used = inUse(machines);
  return machines.map((m) => (used.includes(m) ? { ...m, share: (100 * partitions[used.indexOf(m) + 1]!) / PARTITIONS } : m));
}

/** How many shards this machine (the engine's) runs: the number set for the project, or one per fast core (though no more
 *  than its partitions). While its cores aren't known (null), 2. */
export const mainShards = (set: number | null, machines: Machine[], cores: number | null): number =>
  set ?? (cores === null ? 2 : Math.max(1, Math.min(cores, partitionsOf(machines)[0]!)));

/** How many shards each of the machines in use runs, without this one: the number set, or one per fast core (though no more
 *  than its partitions). While its cores aren't known, as many as this machine (`shards`). */
export function shardsOf(machines: Machine[], shards: number): number[] {
  const partitions = partitionsOf(machines);
  return inUse(machines).map((m, i) => m.shards ?? (m.cores === null ? shards : Math.min(m.cores, partitions[i + 1]!)));
}

/** The machines, with the cores found at these addresses. The same array if that's nothing new. */
export function withCores(machines: Machine[], found: Map<string, number>): Machine[] {
  const news = (m: Machine) => found.has(m.address) && found.get(m.address) !== m.cores;
  return machines.some(news) ? machines.map((m) => (news(m) ? { ...m, cores: found.get(m.address)! } : m)) : machines;
}

/** How a build is spread over the machines in use, for the engine; `shards`: this machine's. */
export function clusterSettings(
  { machines, nodeDelayMs }: { machines: Machine[]; nodeDelayMs: number },
  shards: number,
): Required<Pick<BuildSettings, "nodes" | "nodeShards" | "nodeShares" | "nodeDelayMs">> {
  const used = inUse(machines);
  return {
    nodes: used.map((m) => (m.name ? `${m.name}=${m.address}` : m.address)),
    nodeShards: shardsOf(machines, shards),
    nodeShares: used.length === 0 ? [] : partitionsOf(machines),
    nodeDelayMs,
  };
}

/** The machines' colors, this one's first. */
const COLORS = ["#257de0", "#f47230", "#00a888", "#b05cc6", "#b98a00", "#8c8c8c"];
export const colorOf = (i: number): string => COLORS[i % COLORS.length]!;

/** A logarithmic axis for these times (ms): where each is on it (0–1), and its ticks. Its ends are ticks too. */
export function pingAxis(times: number[]): { at: (ms: number) => number; ticks: number[] } {
  if (times.length === 0) return { at: () => 0, ticks: [] };
  // 1, 2 and 5 of each power of ten; without floating-point dust.
  const steps = Array.from({ length: 27 }, (_, i) => Number(`${[1, 2, 5][i % 3]}e${Math.floor(i / 3) - 3}`));
  const from = Math.max(0, steps.findLastIndex((t) => t <= Math.min(...times)));
  const past = steps.findIndex((t) => t >= Math.max(...times));
  const to = Math.max(from + 1, past < 0 ? steps.length - 1 : past);
  const [low, high] = [Math.log(steps[from]!), Math.log(steps[to]!)];
  const all = steps.slice(from, to + 1);
  return {
    at: (t) => Math.min(1, Math.max(0, (Math.log(Math.max(t, 1e-6)) - low) / (high - low))),
    // (Many: the powers of ten, and the ends unless they'd be on top of one.)
    ticks: all.length <= 8 ? all : all.filter((t) => Number.isInteger(Math.log10(t)) || t === all[0] || t === all.at(-1)),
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
