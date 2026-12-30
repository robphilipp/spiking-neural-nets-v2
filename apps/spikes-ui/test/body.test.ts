import { describe, expect, it } from "vitest";
import { Body, centerLine, halfWidth, type Muscle, placeMuscles, SECTIONS } from "../src/body";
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

describe("a body chart in a layout", () => {
  const chart = (more: string) => parseView(`name = "a"\n[[chart]]\ntype = "body"\n${more}`);
  it("reads and writes its muscles", () => {
    const v = chart('back = { regex = "^MD" }\nbelly = { names = ["a"] }\nbend = 1.5');
    expect(v.charts).toEqual([{ type: "body", back: { match: { mode: "regex", pattern: "^MD" } }, belly: { names: ["a"] }, bend: 1.5 }]);
    expect(parseView(serializeView(v))).toEqual(v);
  });
  it("needs both sides, and a strength above 0", () => {
    expect(() => chart('back = { prefix = "a" }')).toThrow("chart[1]: a body needs back and belly");
    expect(() => chart('back = { prefix = "a" }\nbelly = { prefix = "b" }\nbend = 0')).toThrow("chart[1].bend isn't valid (0)");
  });
});
