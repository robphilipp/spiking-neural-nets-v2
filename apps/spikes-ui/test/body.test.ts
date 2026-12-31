import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { Network } from "@spikes/client";
import { Body, centerLine, halfWidth, leaveBody, musclesOf, placeMuscles, resumeBody, SECTIONS, type Muscle, USUAL_MOTION } from "../src/body";
import { parseView, serializeView } from "../src/chartView";

const row = (first: number, count: number): Muscle[] => Array.from({ length: count }, (_, i) => ({ index: first + i, at: i / (count - 1) }));
const muscles = { back: row(0, 24), belly: row(24, 24) };
const mean = (a: ArrayLike<number>) => Array.from(a).reduce((x, y) => x + y, 0) / a.length;
/** Runs a body for a while: `firing` gives the neurons that spike in each 10 ms. */
function run(body: Body, ms: number, firing: (t: number) => number[], from = 0) {
  for (let t = from; t < from + ms; t += 10) body.add({ t0Ms: t, t1Ms: t + 10, neurons: firing(t) });
}
const every = (period: number, neurons: number[]) => (t: number) => (t % period === 0 ? neurons : []);
const BACK = muscles.back.map((m) => m.index);
const BELLY = muscles.belly.map((m) => m.index);

describe("placing the muscles", () => {
  const neuron = (index: number, ...position: [number, number, number]) => ({ index, position });
  it("goes along the longest side without a shape", () => {
    const p = placeMuscles([neuron(5, 0, 10, 0), neuron(6, 0, 60, 3)], [neuron(7, 9, 110, 0)]);
    expect(p).toEqual({ back: [{ index: 5, at: 0 }, { index: 6, at: 0.5 }], belly: [{ index: 7, at: 1 }] });
  });
  it("goes along the network's shape, around its bends", () => {
    // Up 100 µm, then 100 µm to the right: the corner is halfway, though the ends are 141 µm apart.
    const shape = { type: "tube" as const, points: [[0, 0, 0], [0, 100, 0], [100, 100, 0]] as [number, number, number][], radii: [10, 10, 10] };
    const p = placeMuscles([neuron(0, 5, 0, 0), neuron(1, 0, 105, 0)], [neuron(2, 100, 95, 0)], shape);
    expect(p.back[1]!.at).toBeCloseTo(0.5);
    expect(p.belly[0]!.at).toBe(1);
  });
});

describe("a body", () => {
  it("lies straight without spikes, and when both sides pull as hard", () => {
    const body = new Body(muscles);
    run(body, 1000, () => []);
    expect(Math.max(...body.bend)).toBe(0);
    run(body, 1000, every(50, [...BACK, ...BELLY]), 1000);
    expect(body.backHz[30]).toBeGreaterThan(10);
    for (const b of body.bend) expect(b).toBeCloseTo(0);
  });
  it("bends toward the side that pulls harder, and straightens again", () => {
    const body = new Body(muscles);
    run(body, 1000, every(50, BACK));
    expect(mean(body.bend)).toBeGreaterThan(3);
    // Toward the back is up: both ends are above the middle.
    const line = centerLine(body.bend);
    expect(line[0]!.y).toBeGreaterThan(line[SECTIONS / 2]!.y);
    expect(line.at(-1)!.y).toBeGreaterThan(line[SECTIONS / 2]!.y);
    run(body, 2000, () => [], 1000);
    expect(mean(body.bend)).toBeCloseTo(0, 1);
    run(body, 1000, every(50, BELLY), 3000);
    expect(mean(body.bend)).toBeLessThan(-3);
  });
  it("bends where the muscles pull", () => {
    const body = new Body(muscles);
    run(body, 1000, every(50, [...BACK.slice(0, 12), ...BELLY.slice(12)]));
    expect(body.bend[10]).toBeGreaterThan(3);
    expect(body.bend[SECTIONS - 10]).toBeLessThan(-3);
  });
  it("bends more with more strength, and the same whatever the frames' length", () => {
    const [usual, strong, long] = [new Body(muscles), new Body(muscles, 2), new Body(muscles)];
    run(usual, 1000, every(50, BACK));
    run(strong, 1000, every(50, BACK));
    expect(mean(strong.bend)).toBeGreaterThan(mean(usual.bend) * 1.1);
    const times = Array.from({ length: 20 }, (_, k) => BACK.map(() => k * 50 + 5)).flat();
    long.add({ t0Ms: 0, t1Ms: 1000, neurons: Array.from({ length: 20 }, () => BACK).flat(), times });
    expect(long.backHz[30]! / usual.backHz[30]!).toBeCloseTo(1, 1);
  });
  it("goes on from where the view before it left it, for the same frames and view only", () => {
    const [frames, body] = [{}, new Body(muscles)];
    run(body, 1000, every(50, BACK));
    leaveBody(frames, "3d", body);
    const [next, chart, other] = [new Body(muscles), new Body(muscles), new Body(muscles)];
    resumeBody(frames, "3d", next);
    resumeBody(frames, "chart", chart);
    resumeBody({}, "3d", other);
    expect(next.bend).toEqual(body.bend);
    expect([mean(chart.bend), mean(other.bend)]).toEqual([0, 0]);
    // It's a body of its own, and moves on the same.
    run(next, 100, () => [], 1000);
    expect(mean(next.bend)).toBeLessThan(mean(body.bend));
    run(body, 100, () => [], 1000);
    expect(next.bend).toEqual(body.bend);
  });
  it("starts anew when time goes back", () => {
    const body = new Body(muscles);
    run(body, 1000, every(50, BACK));
    body.add({ t0Ms: 0, t1Ms: 10, neurons: [] });
    expect(mean(body.bend)).toBe(0);
    expect(mean(body.backHz)).toBe(0);
  });
  it("stays bent when a run's last frame ends a little before the one before it did", () => {
    const body = new Body(muscles);
    run(body, 1000, every(50, BACK));
    const before = mean(body.bend);
    body.add({ t0Ms: 996, t1Ms: 998, neurons: [] });
    expect(mean(body.bend)).toBeCloseTo(before);
  });
});

it("a center line is as long as the body, centered, and level when it's straight", () => {
  const straight = centerLine(new Float64Array(SECTIONS));
  expect(straight[0]!.x).toBeCloseTo(-0.5);
  expect(straight.at(-1)!).toMatchObject({ y: 0, angle: 0 });
  const bent = centerLine(new Float64Array(SECTIONS).fill(5));
  for (const v of [bent.map((p) => p.x), bent.map((p) => p.y)]) expect(Math.min(...v) + Math.max(...v)).toBeCloseTo(0);
  expect(halfWidth(0)).toBe(0);
  expect(halfWidth(0.5)).toBeGreaterThan(halfWidth(0.1));
});

describe("the network's own body", () => {
  const neurons = Array.from({ length: 6 }, (_, index) => ({ index, name: `n${index}`, population: "", position: [index * 10, 0, 0] }));
  const muscles = (side: "back" | "belly", strength: number, ...members: [number, number][]) => ({ side, strength, members });
  const network = (more: object | null) =>
    ({ neurons, body: more && { ...USUAL_MOTION, muscles: [muscles("back", 1, [0, 2]), muscles("belly", 2, [3, 4], [5, 6])], ...more } }) as unknown as Network;
  it("gives its muscles, unless the layout names others", () => {
    const own = musclesOf(network({}), {})!;
    expect(own.back.map((m) => [m.index, m.strength])).toEqual([[0, 1], [1, 1]]);
    expect(own.belly.map((m) => [m.index, m.strength])).toEqual([[3, 2], [5, 2]]);
    const other = musclesOf(network({}), { back: { names: ["n4"] }, belly: { names: ["n2"] } })!;
    expect([other.back, other.belly].map((side) => side.map((m) => m.index))).toEqual([[4], [2]]);
    expect(musclesOf(network(null), {})).toBeNull();
  });
  it("sets how it moves, and how strongly each muscle pulls", () => {
    const placed = placeMuscles([{ index: 0, position: [0, 0, 0] }], [{ index: 1, position: [0, 0, 0], strength: 2 }]);
    const pulled = (motion: Partial<typeof USUAL_MOTION>, neuron: number, rate = 50) => {
      const body = new Body(placed, 1, { ...USUAL_MOTION, ...motion });
      for (let t = 0; t < 3000; t += 1000 / rate) body.add({ t0Ms: t, t1Ms: t + 1000 / rate, neurons: [neuron] });
      return body.bend[30]!;
    };
    expect(pulled({ fullDifferenceHz: 100 }, 1)).toBeCloseTo(-pulled({ fullDifferenceHz: 50 }, 0), 5);
    expect(pulled({ mostBend: 3 }, 0)).toBeCloseTo((pulled({}, 0) * 3) / 11, 5);
    // A pull that lasts longer lags further behind.
    const quick = new Body(placed, 1, { ...USUAL_MOTION, pullMs: 20, followMs: 20 });
    const slow = new Body(placed, 1, USUAL_MOTION);
    for (const b of [quick, slow]) {
      for (let t = 0; t < 1000; t += 10) b.add({ t0Ms: t, t1Ms: t + 10, neurons: [0] });
      for (let t = 1000; t < 1200; t += 10) b.add({ t0Ms: t, t1Ms: t + 10, neurons: [] });
    }
    expect(quick.bend[30]).toBeLessThan(1);
    expect(slow.bend[30]).toBeGreaterThan(5);
  });
});
describe("a body chart in a layout", () => {
  const chart = (more: string) => parseView(`name = "a"\n[[chart]]\ntype = "body"\n${more}`);
  it("reads and writes its muscles", () => {
    const v = chart('back = { regex = "^MD" }\nbelly = { names = ["a"] }\nbend = 1.5');
    expect(v.charts).toEqual([{ type: "body", back: { match: { mode: "regex", pattern: "^MD" } }, belly: { names: ["a"] }, bend: 1.5 }]);
    expect(parseView(serializeView(v))).toEqual(v);
  });
  it("takes the network's own muscles when it names none", () => {
    expect(chart("").charts).toEqual([{ type: "body", bend: 1 }]);
    const v = chart("bend = 2");
    expect(v.charts).toEqual([{ type: "body", bend: 2 }]);
    expect(parseView(serializeView(v))).toEqual(v);
  });
  it("needs both sides, and a strength above 0", () => {
    expect(() => chart('back = { prefix = "a" }')).toThrow("chart[1]: needs both back and belly, or neither");
    expect(() => chart('back = { prefix = "a" }\nbelly = { prefix = "b" }\nbend = 0')).toThrow("chart[1].bend isn't valid (0)");
  });
});

// The engine works out the bend for the neurons that feel it (crates/spikes-network/src/body.rs). Its test records these:
// UPDATE_GOLDEN=1 cargo test -p spikes-network --test body
it("bends as the engine's body does", () => {
  const fixture = JSON.parse(readFileSync(new URL("./fixtures/body-parity.json", import.meta.url), "utf8")) as {
    shape: { points: [number, number, number][]; radii: number[] };
    motion: typeof USUAL_MOTION;
    back: { index: number; position: [number, number, number]; strength: number }[];
    belly: { index: number; position: [number, number, number]; strength: number }[];
    spikes: [number, number][];
    bends: { ms: number; bend: number[] }[];
  };
  const body = new Body(placeMuscles(fixture.back, fixture.belly, { type: "tube", ...fixture.shape }), 1, fixture.motion);
  let compared = 0;
  for (let ms = 1; ms <= 600; ms++) {
    const own = fixture.spikes.filter(([, at]) => at > ms - 1 && at <= ms);
    body.add({ t0Ms: ms - 1, t1Ms: ms, neurons: own.map(([n]) => n), times: own.map(([, at]) => at) });
    for (const { bend } of fixture.bends.filter((b) => b.ms === ms)) {
      expect(Math.max(...bend.map(Math.abs))).toBeGreaterThan(0.5);
      bend.forEach((b, s) => expect(body.bend[s]).toBeCloseTo(b, 4));
      compared++;
    }
  }
  expect(compared).toBe(6);
});
