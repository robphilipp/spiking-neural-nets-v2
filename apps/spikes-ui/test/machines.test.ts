import { describe, expect, it } from "vitest";
import { clusterSettings, type Machine, type Machines, nameProblem, networkLimit, PARTITIONS, parseMachines, percentOf, shareOut, suggestSplit as suggest, withPercent, withShares } from "../src/machines";
import { settingsFrom } from "../src/store";

const machine = (change: Partial<Machine> = {}): Machine => ({ name: "", address: "h:1", shards: null, share: 100, on: true, ...change });
const percents = (all: Machines) => [-1, ...all.machines.keys()].map((i) => Math.round(10 * percentOf(all, i)) / 10);

describe("machines", () => {
  it("are read from text", () => {
    expect(parseMachines(" 10.0.0.5:7400, camera = 10.0.0.6:7400 ,,")).toEqual([
      machine({ address: "10.0.0.5:7400" }),
      machine({ name: "camera", address: "10.0.0.6:7400" }),
    ]);
    expect(parseMachines("")).toEqual([]);
  });

  it("become the engine's settings: those in use, with their shards and shares", () => {
    const machines = [machine({ name: "camera", share: 20, shards: 4 }), machine({ address: "h:2", on: false }), machine({ address: "" }), machine({ address: "h:3", share: 5 })];
    expect(clusterSettings({ mainShare: 75, machines, nodeDelayMs: 5 }, 8)).toEqual({ nodes: ["camera=h:1", "h:3"], nodeShards: [4, 8], nodeShares: [48, 13, 3], nodeDelayMs: 5 });
    expect(clusterSettings({ mainShare: 75, machines: [], nodeDelayMs: 0 }, 8)).toEqual({ nodes: [], nodeShards: [], nodeShares: [], nodeDelayMs: 0 });
    // One that gets nothing: the engine says so.
    expect(clusterSettings({ mainShare: 99.5, machines: [machine({ share: 0.5 })], nodeDelayMs: 0 }, 8).nodeShares).toEqual([99.5, 0.5]);
  });

  it("can't have the engine's own name, or one that reads as part of an address", () => {
    expect(["", "camera", "a b"].map(nameProblem)).toEqual([null, null, null]);
    expect(["main", "a=b", "a,b"].map((n) => nameProblem(n) !== null)).toEqual([true, true, true]);
  });
});

describe("shares", () => {
  it("are rounded to whole partitions as the engine does", () => {
    // (The same cases as in tempo-runtime's placement.rs.)
    expect(shareOut([75, 25])).toEqual([48, 16]);
    expect(shareOut([3, 1])).toEqual([48, 16]);
    expect(shareOut([80, 20])).toEqual([51, 13]);
    expect(shareOut([1, 1, 1])).toEqual([22, 21, 21]);
    expect(shareOut([48, 16])).toEqual([48, 16]);
    expect(shareOut([1])).toEqual([64]);
    expect(shareOut([99.9, 0.1])).toEqual([64, 0]);
  });

  it("are percentages of the machines in use, and changing one leaves the others the rest", () => {
    let all: Machines = { mainShare: 100, machines: [machine()] };
    expect(percents(all)).toEqual([50, 50]);
    all = withPercent(all, -1, 75);
    expect(percents(all)).toEqual([75, 25]);
    // As typed, digit by digit: nothing is lost on the way.
    all = { ...all, machines: [...all.machines, machine({ share: 100 })] };
    expect(percents(all)).toEqual([37.5, 12.5, 50]);
    for (const p of [8, 87, 87.5, 20]) all = withPercent(all, 1, p);
    expect(percents(all)).toEqual([60, 20, 20]);
    // One not in use has no part in it, and comes back with its proportion.
    const off = { ...all, machines: all.machines.map((m, i) => (i === 0 ? { ...m, on: false } : m)) };
    expect(percents(off)[0]).toBe(75);
    const later = withPercent(off, -1, 60);
    expect(percents({ ...later, machines: later.machines.map((m) => ({ ...m, on: true })) })).toEqual([42.9, 28.6, 28.6]);
  });

  it("can be set for all machines in use at once, exactly", () => {
    const all = withShares({ mainShare: 50, machines: [machine({ share: 7, on: false }), machine({ share: 50 })] }, [57, 7]);
    expect(all.mainShare + all.machines[1]!.share).toBeCloseTo(100);
    expect(all.machines[0]!.share).toBe(7);
    expect(shareOut([all.mainShare, all.machines[1]!.share])).toEqual([57, 7]);
  });
});

const even = Array<number>(PARTITIONS).fill(1000);
const sum = (numbers: number[]) => numbers.reduce((a, b) => a + b, 0);

/** Nodes whose shards each work `each` ms on 1000 events, in a run with these events per partition that takes as long as
 *  the busiest shard needs (or its machine, with fewer cores than shards), and `overhead` ms on each shard besides. */
function run(nodes: { shards: number; partitions: number; each: number; pinned?: number; cores?: number }[], events = even, overhead = 0) {
  const own = nodes.map((n, i) => events.slice(sum(nodes.slice(0, i).map((m) => m.partitions))).slice(0, n.partitions));
  const load = nodes.map((n, i) => {
    const shards = Array<number>(n.shards).fill(overhead);
    own[i]!.forEach((e, p) => (shards[Math.floor((p * n.shards) / n.partitions)]! += (e / 1000) * n.each));
    return shards;
  });
  const runMs = Math.max(...load.flat(), ...load.map((shards, i) => sum(shards) / (nodes[i]!.cores ?? 64)));
  return nodes.map((n, i) => ({
    runMs,
    shardsWaitedMs: load[i]!.map((l) => runMs - l),
    partitionEvents: own[i]!,
    cores: n.cores ?? 64,
    partitions: n.partitions,
    pinned: n.pinned ?? 0,
  }));
}

describe("networkLimit", () => {
  it("is how far a check-in lets them go, in the time it takes", () => {
    expect(networkLimit(5, 2)).toEqual({ checkIns: 500, speed: 0.4 });
    expect(networkLimit(0.5, 1)).toEqual({ checkIns: 1000, speed: 2 });
    // They check in at least every 10 ms.
    expect(networkLimit(5, 50)).toEqual(networkLimit(5, 10));
  });
});

/** From a run as fast as possible, in which nobody waited for the network. */
const suggestSplit = (nodes: Parameters<typeof suggest>[0]["nodes"]) => suggest({ nodes, flatOut: true, networkMs: 0 });

describe("suggestSplit", () => {
  it("gives each machine what it can do", () => {
    // The same cores, three here and one there: three times as much here, and twice as fast as half and half.
    expect(suggestSplit(run([{ shards: 3, partitions: 32, each: 50 }, { shards: 1, partitions: 32, each: 50 }]))).toEqual({ kind: "split", partitions: [48, 16], faster: 2, unsure: null });
    // Slower cores there: and a number of partitions that suits the shards.
    const s = suggestSplit(run([{ shards: 8, partitions: 32, each: 20 }, { shards: 4, partitions: 32, each: 50 }]))!;
    expect(s).toMatchObject({ kind: "split", partitions: [56, 8] });
    expect((s as { faster: number }).faster).toBeCloseTo((8 * 50) / (7 * 20));
  });

  it("is happy with its own suggestion", () => {
    for (const [a, b] of [[20, 20], [20, 35], [20, 50], [10, 11]] as const) {
      for (const shards of [[8, 8], [8, 4], [4, 2], [3, 1]] as const) {
        const nodes = (p: number[]) => run([{ shards: shards[0], partitions: p[0]!, each: a }, { shards: shards[1], partitions: p[1]!, each: b }]);
        let s = suggestSplit(nodes([32, 32]))!;
        if (s.kind === "split") s = suggestSplit(nodes(s.partitions))!;
        expect(["fits", "alone"]).toContain(s.kind);
      }
    }
  });

  it("divides over three", () => {
    const s = suggestSplit(run([{ shards: 4, partitions: 22, each: 10 }, { shards: 4, partitions: 21, each: 20 }, { shards: 4, partitions: 21, each: 20 }]));
    expect(s).toMatchObject({ kind: "split", partitions: [32, 16, 16] });
  });

  it("says when the others are too slow to help", () => {
    expect(suggestSplit(run([{ shards: 8, partitions: 32, each: 10 }, { shards: 4, partitions: 32, each: 100 }]))).toEqual({ kind: "alone", waiting: false });
  });

  it("counts waiting for the network, after a run as fast as possible", () => {
    // Work as in the first example, and then everyone waits `wait` ms, `networkMs` of it for the network.
    const waited = (wait: number, partitions: [number, number], networkMs = wait, flatOut = true) =>
      suggest({
        nodes: run([{ shards: 3, partitions: partitions[0], each: 50 }, { shards: 1, partitions: partitions[1], each: 50 }]).map((n) => ({
          ...n,
          runMs: n.runMs + wait,
          shardsWaitedMs: n.shardsWaitedMs.map((w) => w + wait),
        })),
        flatOut,
        networkMs,
      });
    // Half and half took 1600 ms and the wait, 48 and 16 would take 800 ms and the wait, the first alone 1100 ms.
    const s = waited(200, [32, 32])!;
    expect(s).toMatchObject({ kind: "split", partitions: [48, 16] });
    expect((s as { faster: number }).faster).toBeCloseTo(1.8);
    expect(waited(500, [32, 32])).toEqual({ kind: "alone", waiting: true });
    expect(waited(500, [48, 16])).toEqual({ kind: "alone", waiting: true });
    expect(waited(200, [48, 16])).toEqual({ kind: "fits" });
    // Waiting for shards that were busier for a moment isn't the network's: one machine alone would wait too.
    expect(waited(500, [32, 32], 0)).toMatchObject({ kind: "split", partitions: [48, 16] });
    expect(waited(500, [48, 16], 0)).toEqual({ kind: "fits" });
    expect(waited(500, [48, 16], 200)).toEqual({ kind: "fits" });
    // Otherwise they may have waited for the clock.
    expect(waited(500, [32, 32], 0, false)).toMatchObject({ kind: "split", partitions: [48, 16], faster: 2 });
  });

  it("goes by where the activity is, from any division", () => {
    // Two machines that are equally fast; partitions 24 to 31 are ten times as active as the rest.
    const events = even.map((e, p) => (p >= 24 && p < 32 ? 10 * e : e));
    const nodes = (here: number, each = 10) => run([{ shards: 1, partitions: here, each: 10 }, { shards: 1, partitions: 64 - here, each }], events);
    for (const here of [32, 15, 46, 18, 60]) expect(suggestSplit(nodes(here))).toMatchObject({ kind: "split", partitions: [28, 36] });
    expect(suggestSplit(nodes(28))).toEqual({ kind: "fits" });
    // The other half as fast: of the 136, 94 here and 42 there, which take it as long as 84.
    for (const here of [32, 20, 44]) expect(suggestSplit(nodes(here, 20))).toMatchObject({ kind: "split", partitions: [31, 33] });
  });

  it("doesn't take a machine that had little to do for a slow one", () => {
    // All the activity is in the first machine's part. The other's shard worked 20 ms, on nearly nothing.
    const events = even.map((e, p) => (p < 32 ? e : 1));
    const nodes = (here: number, each: number) => run([{ shards: 1, partitions: here, each: 50 }, { shards: 1, partitions: 64 - here, each }], events, 20);
    expect(suggestSplit(nodes(32, 50))).toMatchObject({ kind: "split", partitions: [16, 48], unsure: 1 });
    expect(suggestSplit(nodes(16, 50))).toEqual({ kind: "fits" });
    // It is slower: the next run tells.
    expect(suggestSplit(nodes(32, 150))).toMatchObject({ kind: "split", partitions: [16, 48], unsure: 1 });
    expect(suggestSplit(nodes(16, 150))).toMatchObject({ kind: "split", partitions: [24, 40], unsure: null });
    expect(suggestSplit(nodes(24, 150))).toEqual({ kind: "fits" });
    // Nothing at all is no different.
    const none = even.map((e, p) => (p < 32 ? e : 0));
    expect(suggestSplit(run([{ shards: 1, partitions: 32, each: 50 }, { shards: 1, partitions: 32, each: 50 }], none))).toMatchObject({ partitions: [16, 48], unsure: 1 });
  });

  it("doesn't recommend the first machine alone before it has had something to do", () => {
    // Everything happens on the other machine, which has one shard; the first has 32.
    const events = even.map((e, p) => (p < 32 ? 0 : e));
    const nodes = (here: number) => run([{ shards: 32, partitions: here, each: 50 }, { shards: 1, partitions: 64 - here, each: 50 }], events);
    const s = suggestSplit(nodes(32))!;
    expect(s).toMatchObject({ kind: "split", unsure: 0 });
    expect(suggestSplit(nodes((s as { partitions: number[] }).partitions[0]!))).toEqual({ kind: "fits" });
  });

  it("knows that shards without a core of their own take turns", () => {
    const nodes = (here: number) => run([{ shards: 4, partitions: here, each: 50 }, { shards: 4, partitions: 64 - here, each: 50, cores: 2 }]);
    const s = suggestSplit(nodes(32))!;
    expect(s.kind === "split" && s.partitions[0]).toBeGreaterThanOrEqual(42);
    expect(suggestSplit(nodes(44))).toEqual({ kind: "fits" });
    // A shard that waits for a core says it works: all four, then, all the time.
    const waiting = nodes(32).map((n, i) => (i === 1 ? { ...n, shardsWaitedMs: [0, 0, 0, 0] } : n));
    expect(suggestSplit(waiting)).toMatchObject({ partitions: s.kind === "split" && s.partitions });
  });

  it("can't move pinned neurons", () => {
    const pinned = (here: number, there: number) => suggestSplit(run([{ shards: 3, partitions: 32, each: 50, pinned: here }, { shards: 1, partitions: 32, each: 50, pinned: there }]));
    expect(pinned(0.5, 0.5)).toEqual({ kind: "pinned", node: 1 });
    // A few are no problem.
    expect(pinned(0, 0.1)).toMatchObject({ kind: "split", partitions: [48, 16] });
  });

  it("waits until there's something to go by", () => {
    expect(suggestSplit([32, 32].map((partitions) => ({ runMs: 0, shardsWaitedMs: [], partitionEvents: [], cores: 0, partitions, pinned: 0 })))).toBeNull();
    expect(suggestSplit(run([{ shards: 2, partitions: 32, each: 0.1 }, { shards: 2, partitions: 32, each: 0.1 }]))).toBeNull();
  });
});

describe("remembered settings", () => {
  it("keep node agents given as text, as they used to be", () => {
    const settings = settingsFrom({ nodes: "10.0.0.5:7400, camera=10.0.0.6:7400", nodeDelayMs: 5 });
    expect(settings.machines.map((m) => `${m.name}|${m.address}`)).toEqual(["|10.0.0.5:7400", "camera|10.0.0.6:7400"]);
    expect(percents(settings)).toEqual([33.3, 33.3, 33.3]);
    expect(settings).not.toHaveProperty("nodes");
    expect(settingsFrom({ nodes: "", mainShare: 75, machines: [machine({ share: 25 })] })).toMatchObject({ mainShare: 75, machines: [{ share: 25 }] });
    expect(settingsFrom({})).toMatchObject({ mainShare: 100, machines: [], nodeDelayMs: 0 });
  });

  it("leave out what isn't as it should be", () => {
    for (const nothing of [null, "x", 3, { machines: null }, { machines: "h:1" }, { nodes: 3, mainShare: 0, nodeDelayMs: -1 }, { mainShare: null }]) {
      expect(settingsFrom(nothing)).toMatchObject({ mainShare: 100, machines: [], nodeDelayMs: 0 });
    }
    expect(settingsFrom({ machines: [null, { address: "h:1" }, machine({ name: "main", shards: 65, share: 0, on: false })] }).machines).toEqual([machine(), machine({ on: false })]);
    expect(settingsFrom({ server: "ws://h", tooltips: false, machines: [machine({ name: "camera", shards: 4, share: 25 })] })).toMatchObject({
      server: "ws://h",
      tooltips: false,
      machines: [machine({ name: "camera", shards: 4, share: 25 })],
    });
  });
});
