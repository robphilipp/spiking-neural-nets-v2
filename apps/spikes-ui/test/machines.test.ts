import { describe, expect, it } from "vitest";
import { calledMachine, clusterSettings, type Machine, mainShards, mainShare, nameProblem, networkLimit, PARTITIONS, parseMachines, partitionsOf, pingAxis, shardsOf, suggestSplit as suggest, withCores, withEqual, withPartitions, withRoom } from "../src/machines";
import { settingsFrom } from "../src/store";

const machine = (change: Partial<Machine> = {}): Machine => ({ name: "", address: "h:1", shards: null, cores: null, share: 0, on: true, ...change });

describe("machines", () => {
  it("are read from text", () => {
    expect(parseMachines(" 10.0.0.5:7400, camera = 10.0.0.6:7400 ,,")).toEqual([
      machine({ address: "10.0.0.5:7400" }),
      machine({ name: "camera", address: "10.0.0.6:7400" }),
    ]);
    expect(parseMachines("")).toEqual([]);
  });

  it("become the engine's settings: those in use, with their shards and shares", () => {
    const machines = [machine({ name: "camera", share: 20, shards: 4 }), machine({ address: "h:2", share: 9, on: false }), machine({ address: "" }), machine({ address: "h:3", share: 5 })];
    expect(clusterSettings({ machines, nodeDelayMs: 5 }, 8)).toEqual({ nodes: ["camera=h:1", "h:3"], nodeShards: [4, 8], nodeShares: [48, 13, 3], nodeDelayMs: 5 });
    expect(clusterSettings({ machines: [], nodeDelayMs: 0 }, 8)).toEqual({ nodes: [], nodeShards: [], nodeShares: [], nodeDelayMs: 0 });
  });

  it("are called by their names, if they have one", () => {
    expect(["lab=10.0.0.5:7400", "10.0.0.5:7400"].map(calledMachine)).toEqual(["lab (10.0.0.5:7400)", "10.0.0.5:7400"]);
  });

  it("can't have the engine's own name, or one that reads as part of an address", () => {
    expect(["", "camera", "a b"].map(nameProblem)).toEqual([null, null, null]);
    expect(["main", "a=b", "a,b"].map((n) => nameProblem(n) !== null)).toEqual([true, true, true]);
  });
});

describe("shards", () => {
  it("are one per fast core, unless set, or not known", () => {
    const machines = [machine({ share: 25, cores: 8 }), machine({ share: 25, cores: 8, shards: 3 }), machine({ share: 25 }), machine({ share: 25, cores: 4, on: false })];
    expect(shardsOf(machines, 2)).toEqual([8, 3, 2]);
    expect(clusterSettings({ machines, nodeDelayMs: 0 }, 2).nodeShards).toEqual([8, 3, 2]);
    // No more than it has partitions; but a number that's set stays.
    expect(shardsOf([machine({ share: 5, cores: 8 }), machine({ share: 5, shards: 8 })], 2)).toEqual([3, 8]);
  });

  it("of this machine are the project's, or one per fast core", () => {
    expect(mainShards(3, [], 8)).toBe(3);
    expect(mainShards(null, [], 8)).toBe(8);
    expect(mainShards(null, [], null)).toBe(2);
    // No more than it has partitions.
    expect(mainShards(null, [machine({ share: 95 })], 8)).toBe(3);
    expect(mainShards(8, [machine({ share: 95 })], 8)).toBe(8);
  });

  it("follow the cores found at an address", () => {
    const machines = [machine({ address: "a:1" }), machine({ address: "b:1", cores: 4 }), machine({ address: "c:1", cores: 2 })];
    expect(withCores(machines, new Map([["a:1", 8], ["b:1", 6]])).map((m) => m.cores)).toEqual([8, 6, 2]);
    expect(withCores(machines, new Map([["b:1", 4]]))).toBe(machines);
    expect(settingsFrom({ machines: [machine({ cores: 8 }), machine({ cores: -1 })] }).machines.map((m) => m.cores)).toEqual([8, null]);
  });
});

describe("shares", () => {
  it("are the other machines' own, and this one has the rest", () => {
    const machines = [machine({ share: 12.5 }), machine({ share: 6 })];
    expect(mainShare(machines)).toBe(81.5);
    expect(partitionsOf(machines)).toEqual([52, 8, 4]);
    // Changing one leaves the other as it was, also in whole partitions.
    const more = withRoom(machines.map((m, i) => (i === 0 ? { ...m, share: 30 } : m)), [0]);
    expect(more.map((m) => m.share)).toEqual([30, 6]);
    expect(partitionsOf(more)).toEqual([41, 19, 4]);
    expect(partitionsOf([])).toEqual([64]);
    expect(partitionsOf([machine({ share: 0.5 })])).toEqual([63, 1]);
  });

  it("of new machines come from this one's, in equal parts", () => {
    expect(partitionsOf(withRoom([machine(), machine()]))).toEqual([22, 21, 21]);
    expect(withRoom([machine({ share: 20 }), machine()]).map((m) => m.share)).toEqual([20, 40]);
    // Without an address yet, it has none.
    expect(withRoom([machine({ address: "" })])[0]!.share).toBe(0);
  });

  it("go back to this one from a machine turned off, which gets its own again later", () => {
    const off = [machine({ share: 20, on: false }), machine({ share: 10 })];
    expect(mainShare(off)).toBe(90);
    expect(withRoom(off.map((m) => ({ ...m, on: true })), [0]).map((m) => m.share)).toEqual([20, 10]);
    // There's no room for as much anymore: it divides what's left. The other keeps its own.
    expect(withRoom([machine({ share: 30 }), machine({ share: 80 })], [0]).map((m) => m.share)).toEqual([10, 80]);
    // No room at all.
    expect(partitionsOf(withRoom([machine(), machine({ share: 100 })]))).toEqual([22, 21, 21]);
  });

  it("can be set for all machines in use at once, in exact partitions", () => {
    const all = withPartitions([machine({ share: 7, on: false }), machine({ share: 50 }), machine()], [50, 7, 7]);
    expect(all[0]!.share).toBe(7);
    expect(partitionsOf(all)).toEqual([50, 7, 7]);
    expect(withEqual([machine(), machine(), machine()]).map((m) => m.share)).toEqual([25, 25, 25]);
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

describe("pingAxis", () => {
  it("covers the times on a logarithmic scale", () => {
    const { at, ticks } = pingAxis([3.6, 12.8, 410]);
    expect(ticks).toEqual([2, 5, 10, 20, 50, 100, 200, 500]);
    expect([at(2), at(500)]).toEqual([0, 1]);
    expect(at(20) - at(10)).toBeCloseTo(at(200) - at(100));
    expect(pingAxis([0.03, 410]).ticks).toEqual([0.02, 0.1, 1, 10, 100, 500]);
    // All the same, or none.
    expect(pingAxis([5]).ticks).toEqual([5, 10]);
    expect(pingAxis([]).ticks).toEqual([]);
  });
});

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
    expect(partitionsOf(settings.machines)).toEqual([22, 21, 21]);
    expect(settings).not.toHaveProperty("nodes");
    // Shares, as they used to be, of the machines in use.
    const old = { mainShare: 75, machines: [{ address: "h:1", share: 25 }, { address: "h:2", share: 50, on: false }] };
    expect(partitionsOf(settingsFrom(old).machines)).toEqual([48, 16]);
    expect(settingsFrom(old).machines[1]!.share).toBe(50);
    expect(settingsFrom(old)).not.toHaveProperty("mainShare");
    const now = { machines: [machine({ share: 9 })] };
    expect(settingsFrom(now)).toMatchObject(now);
    expect(settingsFrom({})).toMatchObject({ machines: [], nodeDelayMs: 0 });
  });

  it("leave out what isn't as it should be", () => {
    for (const nothing of [null, "x", 3, { machines: null }, { machines: "h:1" }, { nodes: 3, mainShare: 0, nodeDelayMs: -1 }, { mainShare: null }]) {
      expect(settingsFrom(nothing)).toMatchObject({ machines: [], nodeDelayMs: 0 });
    }
    expect(settingsFrom({ machines: [null, { address: "h:1" }, { ...machine({ name: "main", shards: 65, share: -1, on: false }) }] }).machines).toEqual([machine({ share: 50 }), machine({ on: false })]);
    expect(settingsFrom({ server: "ws://h", tooltips: false, machines: [machine({ name: "camera", shards: 4, share: 25 })] })).toMatchObject({
      server: "ws://h",
      tooltips: false,
      machines: [machine({ name: "camera", shards: 4, share: 25 })],
    });
  });
});
