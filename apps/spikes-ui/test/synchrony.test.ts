import { describe, expect, it } from "vitest";
import { type ChartSpec, newChart, parseView, rateGroups, serializeView } from "../src/chartView";
import { SynchronyMeter } from "../src/synchrony";

const N = 100;
const neurons = Array.from({ length: 2 * N }, (_, i) => ({ name: `${i < N ? "a" : "b"}-${i}`, index: i, population: i < N ? "a" : "b" }));
const groups = rateGroups(neurons, { groupBy: "population", groups: [] });
const settings = { binMs: 5, windowMs: 1000, stepMs: 250, sample: 300 };

/** A seeded uniform random number generator (mulberry32). */
function rng(seed: number) {
  return () => {
    seed |= 0;
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** 2 s of frames of 20 ms: group a fires in lockstep at 10 Hz (all cells at once), group b independently at 10 Hz. */
function run(meter: SynchronyMeter, from = 0) {
  const random = rng(7);
  const points: Array<{ t: number; values: number[] }> = [];
  for (let t0 = from; t0 < from + 2000; t0 += 20) {
    const ns: number[] = [];
    const ts: number[] = [];
    // (a: every 100 ms, all together)
    if ((t0 - from) % 100 === 0) for (let i = 0; i < N; i++) (ns.push(i), ts.push(t0 + 2));
    // (b: Poisson, 10 Hz each)
    for (let i = N; i < 2 * N; i++) if (random() < 0.2) (ns.push(i), ts.push(t0 + random() * 20));
    const order = ts.map((_, k) => k).sort((x, y) => ts[x]! - ts[y]!);
    points.push(...meter.add(t0, t0 + 20, order.map((k) => ns[k]!), order.map((k) => ts[k]!)));
  }
  return points;
}

describe("synchrony", () => {
  it("is 1 for cells in lockstep and about 1/√N for independent ones", () => {
    const points = run(new SynchronyMeter(groups, settings));
    expect(points.length).toBeGreaterThan(0);
    for (const { values } of points) {
      expect(values[0]).toBeCloseTo(1, 6);
      expect(values[1]).toBeGreaterThan(0.02);
      expect(values[1]).toBeLessThan(0.25);
    }
  });

  it("gives a point every step once a whole window has gathered, at its end", () => {
    const points = run(new SynchronyMeter(groups, settings));
    expect(points.map((p) => p.t)).toEqual([1000, 1250, 1500, 1750, 2000]);
  });

  it("starts over when time goes back", () => {
    const meter = new SynchronyMeter(groups, settings);
    run(meter, 5000);
    expect(run(meter, 0).map((p) => p.t)[0]).toBe(1000);
  });

  it("measures a sample of each group, and gives 0 for a silent or empty group", () => {
    const meter = new SynchronyMeter(rateGroups(neurons, { groupBy: "regex", groups: [{ name: "none", select: { names: [] } }, { name: "a", select: { match: { mode: "prefix", pattern: "a-" } } }] }), {
      ...settings,
      sample: 10,
    });
    const points = run(meter);
    expect(points[0]!.values[0]).toBe(0);
    expect(points[0]!.values[1]).toBeCloseTo(1, 6);
  });

  it("takes frames that overlap a little (as the engine's do) as going on, not a new run", () => {
    const meter = new SynchronyMeter(groups, { ...settings, windowMs: 100, stepMs: 50 });
    let points = 0;
    for (let t = 0; t < 500; t += 16.5) points += meter.add(Math.max(0, t - 0.3), t + 16.5, [0, 1], [t + 1, t + 1]).length;
    expect(points).toBeGreaterThan(5);
  });

  it("orders a frame's spikes by time", () => {
    const meter = new SynchronyMeter(groups, { ...settings, windowMs: 20, stepMs: 10 });
    // Two cells of a, together in the first bin, given out of order; then nothing.
    expect(meter.add(0, 10, [1, 0, 1, 0], [6, 1, 1, 6])).toEqual([]);
    const [point] = meter.add(10, 20, [], []);
    expect(point!.t).toBe(20);
    expect(point!.values[0]).toBeGreaterThan(0);
  });
});

describe("synchrony charts", () => {
  type Synchrony = Extract<ChartSpec, { type: "synchrony" }>;
  it("read with their defaults (a line per population), and round-trip", () => {
    const chart = parseView('[[chart]]\ntype = "synchrony"\n').charts[0] as Synchrony;
    expect(chart).toEqual(newChart("synchrony"));
    expect(chart.groupBy).toBe("population");
    const text = '[[chart]]\ntype = "synchrony"\ngroup_by = "regex"\ngroups = [{ name = "A", prefix = "a-" }]\nwindow_ms = 500\nstep_ms = 100\nbin_ms = 2\nsample = 50\n';
    expect(parseView(serializeView(parseView(text)))).toEqual(parseView(text));
    expect((parseView(text).charts[0] as Synchrony).windowMs).toBe(500);
  });

  it("reject bad settings", () => {
    expect(() => parseView('[[chart]]\ntype = "synchrony"\nwindow_ms = 5\nbin_ms = 5\n')).toThrow(/two bins/);
    expect(() => parseView('[[chart]]\ntype = "synchrony"\nsample = 1\n')).toThrow(/sample/);
    expect(() => parseView('[[chart]]\ntype = "synchrony"\naggregate = "sum"\n')).toThrow(/aggregate/);
  });
});
