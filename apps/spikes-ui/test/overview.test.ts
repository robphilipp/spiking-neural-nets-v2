import type { Overview } from "@spikes/client";
import { describe, expect, it } from "vitest";
import { ask, chosen, columnMs, columnsOf, dotSize, extended, meanRate, nearestSpike, populationsOf, ratesOf, scrolled, since, spanOf, spikesIn, timeOf, topOf } from "../src/overview";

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

describe("the network at a glance", () => {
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

  it("chooses whole columns, or any part of what is shown spike by spike", () => {
    const columns = { step: 10, least: 20 };
    expect(chosen(1_003, 1_518, columns)).toEqual({ fromMs: 1_000, toMs: 1_520 });
    expect(chosen(1_518, 1_003, columns)).toEqual({ fromMs: 1_000, toMs: 1_520 });
    expect(chosen(1_004, 1_005, columns)).toEqual({ fromMs: 990, toMs: 1_020 });
    expect(chosen(0, 3, columns)).toEqual({ fromMs: 0, toMs: 20 });
    const spikes = { step: 0.1, least: 1 };
    expect(chosen(1_003.24, 1_004.56, spikes)).toEqual({ fromMs: 1_003.2, toMs: 1_004.6 });
    expect(chosen(1_003.2, 1_004.6, spikes)).toEqual({ fromMs: 1_003.2, toMs: 1_004.6 });
    expect(chosen(1_003.24, 1_003.24, spikes)).toEqual({ fromMs: 1_002.7, toMs: 1_003.8 });
  });

  it("shows the time that was asked for, or that there are spikes of", () => {
    expect(timeOf(overview(0, 3_000, 10), null, null)).toEqual({ fromMs: 0, toMs: 3_000 });
    expect(timeOf(overview(0, 3_000, 1_000, 1_600), null, null)).toEqual({ fromMs: 1_600, toMs: 3_000 });
    const range = { fromMs: 1_003.2, toMs: 1_004.6 };
    expect(timeOf(overview(1_003.2, 1_004.6, 10), null, range)).toEqual({ fromMs: 1_003.2, toMs: 1_004.6 });
    expect(timeOf(overview(0, 3_000, 10), null, range)).toEqual({ fromMs: 0, toMs: 3_000 });
    const spikes = { fromMs: 1_003.2, untilMs: 1_004, count: 0, neurons: [], places: [], timesMs: [] };
    expect(timeOf(overview(1_003.2, 1_004.6, 10), spikes, range)).toEqual({ fromMs: 1_003.2, toMs: 1_004 });
  });

  it("shows the time window as the time charts do: from 0 at first, then moving along", () => {
    expect(timeOf(overview(0, 300, 10), null, null, 2_000)).toEqual({ fromMs: 0, toMs: 2_000 });
    expect(timeOf(overview(1_000, 3_005, 10), null, null, 2_000)).toEqual({ fromMs: 1_005, toMs: 3_005 });
    expect(since(overview(0, 300, 10), 95)).toEqual(overview(90, 300, 10));
    expect(since(overview(100, 300, 10), 95)).toEqual(overview(100, 300, 10));
    expect(since(overview(0, 100, 10), 5_000).counts).toEqual([]);
  });

  it("draws few spikes larger than many", () => {
    expect([0, 10, 1_000, 50_000].map((n) => dotSize(n, 100_000))).toEqual([4, 4, 2, 1.5]);
  });

  it("finds the spike pointed at", () => {
    const spikes = { fromMs: 0, untilMs: 10, count: 3, neurons: [7, 8, 9], places: [0, 1, 2], timesMs: [1, 2, 9] };
    const at = (i: number) => ({ x: spikes.timesMs[i]! * 10, y: spikes.places[i]! * 10 });
    expect(nearestSpike(spikes, at, { x: 13, y: 4 }, 8)).toBe(0);
    expect(nearestSpike(spikes, at, { x: 18, y: 9 }, 8)).toBe(1);
    expect(nearestSpike(spikes, at, { x: 50, y: 10 }, 8)).toBeNull();
    expect(spikesIn(overview(0, 100, 10))).toBe(60);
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
  const room = { range: null, windowMs: null, columns: 100, rows: 50 };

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

  it("keeps to the time window, and asks only for what is new in it", async () => {
    let now = 730;
    const e = engine(() => now);
    const room2 = { ...room, windowMs: 2_000 };
    let o = await ask(e, 0, { ...room2, before: null, simMs: 0 });
    expect(o).toEqual(overview(0, 730, 20));
    now = 3_010;
    o = await ask(e, 0, { ...room2, before: o, simMs: 760 });
    expect(o).toEqual(overview(1_000, 3_010, 20));
    now = 3_050;
    o = await ask(e, 0, { ...room2, before: o, simMs: 3_010 });
    expect(o).toEqual(overview(1_040, 3_050, 20));
    // After a pause longer than the window: only the window.
    now = 60_000;
    o = await ask(e, 0, { ...room2, before: o, simMs: 60_000 });
    expect(o).toEqual(overview(58_000, 60_000, 20));
    expect(e.asked.map((q) => q.fromMs)).toEqual([0, 720, 3_000, 58_000, 58_000]);
    // Another run: all of its window.
    now = 500;
    expect(await ask(e, 0, { ...room2, before: null, simMs: 500 })).toEqual(overview(0, 500, 20));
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

describe("the time window with cadence", () => {
  /** A run at real time whose updates arrive at `arrivals` (ms), looked at every 16 ms. */
  function scroll(arrivals: number[], untilMs: number) {
    const ends: number[] = [];
    let end: number | null = null;
    for (let t = arrivals[0]!; t <= untilMs; t += 16) {
      const known = arrivals.findLast((a) => a <= t)!;
      end = scrolled(end, 16, { untilMs: known, ageMs: t - known, lagMs: 100 });
      expect(end).toBeLessThanOrEqual(known);
      ends.push(end);
    }
    return ends;
  }

  it("moves evenly, however unevenly the updates arrive", () => {
    const arrivals = Array.from({ length: 60 }, (_, i) => 1_000 + 50 * i + (i % 3) * 12);
    const ends = scroll(arrivals, 3_900);
    const steps = ends.slice(1).map((e, i) => e - ends[i]!);
    expect(Math.min(...steps)).toBeGreaterThan(14);
    expect(Math.max(...steps)).toBeLessThan(18);
    expect(ends.at(-1)! - (1_000 + 16 * (ends.length - 1))).toBeCloseTo(-100, 0);
  });

  it("waits at the end of what is known, and never goes back", () => {
    const ends = scroll([1_000, 1_050], 2_000);
    expect(ends.at(-1)).toBe(1_050);
    ends.slice(1).forEach((e, i) => expect(e).toBeGreaterThanOrEqual(ends[i]!));
  });

  it("goes there at once from far off, and starts anew with another run", () => {
    expect(scrolled(1_000, 16, { untilMs: 60_000, ageMs: 0, lagMs: 100 })).toBe(59_900);
    expect(scrolled(60_000, 16, { untilMs: 50, ageMs: 0, lagMs: 100 })).toBeLessThanOrEqual(50);
  });

  it("has what is shown at its start, though it's late", async () => {
    const client = { getOverview: (_: number, q: { fromMs?: number | null; binMs: number }) => Promise.resolve(overview(q.fromMs ?? 0, 10_000, q.binMs)) } as unknown as Parameters<typeof ask>[0];
    const o = await ask(client, 0, { range: null, windowMs: 2_000, spareMs: 100, columns: 200, rows: 3, before: null, simMs: 10_000 });
    const shown = timeOf(o, null, null, 2_000, 9_900);
    expect(shown).toEqual({ fromMs: 7_900, toMs: 9_900 });
    expect(o.fromMs).toBeLessThanOrEqual(shown.fromMs);
  });
});
