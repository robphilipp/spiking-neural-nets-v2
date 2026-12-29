import type { Overview } from "@spikes/client";
import { describe, expect, it } from "vitest";
import { ask, columnMs, columnsOf, extended, meanRate, populationsOf, ratesOf, spanOf, topOf } from "../src/overview";

/** A run whose rows (two of `a`, one of `b`, 10, 5 and 2 neurons) make 1, 2 and 3 spikes in each 10 ms. */
const ROWS = [
  { population: "a", neurons: 10 },
  { population: "a", neurons: 5 },
  { population: "b", neurons: 2 },
];
function overview(fromMs: number, untilMs: number, binMs: number, beganMs = 0): Overview {
  const from = Math.floor(Math.max(fromMs, beganMs) / binMs) * binMs;
  const counts: number[] = [];
  for (let t = from; t < untilMs; t += binMs) {
    const tens = Math.ceil((Math.min(t + binMs, untilMs) - Math.max(t, beganMs)) / 10);
    counts.push(tens, 2 * tens, 3 * tens);
  }
  return { beganMs, fromMs: from, untilMs: Math.max(untilMs, from), binMs, rows: ROWS, counts };
}

describe("the whole run at a glance", () => {
  it("has the narrowest columns that fit", () => {
    expect(columnMs(0, 100)).toBe(10);
    expect(columnMs(1000, 100)).toBe(10);
    expect(columnMs(1001, 100)).toBe(20);
    expect(columnMs(4000, 100)).toBe(50);
    expect(columnMs(3_600_000, 900)).toBe(5000);
  });

  it("reads as rates per neuron, whatever the columns' width", () => {
    const o = overview(0, 1_040, 100);
    const rates = ratesOf(o);
    expect(columnsOf(o)).toBe(11);
    // 1 spike per 10 ms of 10 neurons: 10 Hz each. The last column has only 40 ms of the run in it.
    for (const c of [0, 5, 10]) {
      expect(rates[c * 3]).toBeCloseTo(10);
      expect(rates[c * 3 + 1]).toBeCloseTo(40);
      expect(rates[c * 3 + 2]).toBeCloseTo(150);
      expect(meanRate(o, c)).toBeCloseTo(600 / 17);
      expect(meanRate(o, c, 0, 2)).toBeCloseTo(20);
    }
    expect(spanOf(o, 10)).toEqual({ fromMs: 1000, toMs: 1040 });
    // A saved run that went on within the first column.
    const later = overview(0, 3_000, 1_000, 1_600);
    expect(spanOf(later, 0)).toEqual({ fromMs: 1_600, toMs: 2_000 });
    expect(ratesOf(later)[0]).toBeCloseTo(10);
  });

  it("colors up to what nearly all rates stay below", () => {
    const rates = new Float32Array(1_000).fill(0, 0, 500).fill(5, 500, 997).fill(200, 997);
    expect(topOf(rates)).toBe(5);
    expect(topOf(new Float32Array(10))).toBe(1);
    expect(topOf(new Float32Array([0, 3, 4]))).toBe(4);
  });

  it("knows which rows are a population", () => {
    expect(populationsOf(ROWS)).toEqual([
      { population: "a", first: 0, end: 2, neurons: 15 },
      { population: "b", first: 2, end: 3, neurons: 2 },
    ]);
    expect(populationsOf([])).toEqual([]);
  });

  it("goes on where it was", () => {
    const before = overview(0, 95, 10);
    expect(extended(before, overview(90, 200, 10))).toEqual(overview(0, 200, 10));
    expect(extended(before, overview(90, 95, 10))).toEqual(before);
    expect(extended(before, overview(80, 200, 20)), "other columns").toBeNull();
    expect(extended(before, overview(120, 200, 10)), "a gap").toBeNull();
    expect(extended(before, overview(90, 200, 10, 50)), "another run").toBeNull();
  });
});

describe("asking for it", () => {
  /** An engine whose run is at `now`, and what it was asked for. */
  function engine(now: () => number, { beganMs = 0, least = 10 } = {}) {
    const asked: Array<{ fromMs?: number; toMs?: number | null; binMs: number }> = [];
    return {
      asked,
      getOverview: (_session: number, q: { fromMs?: number; toMs?: number | null; binMs: number; rows: number }) => {
        asked.push({ fromMs: q.fromMs, toMs: q.toMs, binMs: q.binMs });
        return Promise.resolve(overview(q.fromMs ?? 0, Math.min(now(), q.toMs ?? Infinity), Math.max(q.binMs, least), beganMs));
      },
    };
  }
  const room = { range: null, columns: 100, rows: 50 };

  it("asks only for what is new while the columns stay as they are", async () => {
    let now = 730;
    const e = engine(() => now);
    let o = await ask(e, 0, { ...room, before: null, simMs: now });
    expect(o).toEqual(overview(0, 730, 10));
    now = 905;
    o = await ask(e, 0, { ...room, before: o, simMs: now });
    expect(o).toEqual(overview(0, 905, 10));
    expect(e.asked).toEqual([
      { fromMs: 0, toMs: null, binMs: 10 },
      { fromMs: 720, toMs: null, binMs: 10 },
    ]);
    // Longer than fits: wider columns, all of them.
    now = 1_300;
    o = await ask(e, 0, { ...room, before: o, simMs: now });
    expect(o).toEqual(overview(0, 1_300, 20));
    expect(e.asked.at(-1)).toEqual({ fromMs: 0, toMs: null, binMs: 20 });
  });

  it("finds the columns for a saved run that went on", async () => {
    const e = engine(() => 60_900, { beganMs: 60_000 });
    const o = await ask(e, 0, { ...room, before: null, simMs: 60_900 });
    expect(o).toEqual(overview(60_000, 60_900, 10, 60_000));
    expect(e.asked.map((q) => q.binMs)).toEqual([1000, 10]);
  });

  it("looks closer at a part, and takes what detail there is", async () => {
    const range = { fromMs: 5_000, toMs: 5_500 };
    const e = engine(() => 60_000);
    expect(await ask(e, 0, { ...room, range, before: null, simMs: 60_000 })).toEqual(overview(5_000, 5_500, 10));
    expect(e.asked).toEqual([{ ...range, binMs: 10 }]);
    const forgetful = engine(() => 60_000, { least: 100 });
    expect(await ask(forgetful, 0, { ...room, range, before: null, simMs: 60_000 })).toEqual(overview(5_000, 5_500, 100));
    expect(forgetful.asked).toHaveLength(1);
  });
});
