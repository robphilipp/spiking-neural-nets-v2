import type { Datum } from "stream-charts";
import { describe, expect, it } from "vitest";
// (The plot's own binning, to check what it makes of the points.)
import { binnedRowOf, visibleRowOf } from "../../../node_modules/stream-charts/dist/app/charts/plots/plot-utils/timeCells";
import type { RateGroups } from "../src/chartView";
import { SpikeRates } from "../src/spikeRates";

// Neurons 0 and 1 in row A, 2 in row B, 3 in none.
const groups = { names: ["A", "B"], sizes: [2, 1], start: Uint32Array.from([0, 1, 2, 3, 3]), groups: Uint32Array.from([0, 0, 1]) } as unknown as RateGroups;

type Rows = Record<string, Datum[]>;
const take = (rows: Rows, points: Map<string, Datum[]>) => points.forEach((p, name) => (rows[name] ??= []).push(...p));
/** Frames of `frameMs` from `from` to `to`, with the (neuron, time) spikes in each: each row's points. */
const run = (r: SpikeRates, frameMs: number, to: number, spikes: Array<[number, number]> = [], from = 0, rows: Rows = {}) => {
  for (let t = from; t < to; t += frameMs) {
    const mine = spikes.filter(([, at]) => at >= t && at < t + frameMs);
    take(rows, r.add(t, t + frameMs, mine.map(([n]) => n), mine.map(([, at]) => at)));
  }
  return rows;
};
/** What the plot shows of a row: its cells, as [start, Hz], and the stretches without data. */
const plotted = (data: Datum[], binMs: number) => {
  const { cells, missing } = visibleRowOf(binnedRowOf(undefined, data as never, binMs, "sum"), [0, 1e6], [data[0]!.x, data.at(-1)!.x]);
  return { cells: cells.map((c) => [c.start, c.value]), missing };
};

describe("the activity heatmap's spikes", () => {
  it("add up to Hz per neuron in exact bins, each spike in the bin of its own time", () => {
    // 16 ms frames don't line up with 50 ms bins: the frame from 48 to 64 has spikes of two bins.
    const rows = run(new SpikeRates(groups, 50), 16, 160, [[0, 49], [1, 50], [2, 63], [3, 63]]);
    expect(plotted(rows.A!, 50).cells).toEqual([[0, 10], [50, 10], [100, 0], [150, 0]]);
    expect(plotted(rows.B!, 50).cells).toEqual([[0, 0], [50, 20], [100, 0], [150, 0]]);
  });

  it.each([[50, 16], [50, 128], [10, 16], [20, 2], [33.3, 16], [1000, 50]])("leave no bin without data: %d ms bins, %d ms frames", (binMs, frameMs) => {
    const rows = run(new SpikeRates(groups, binMs), frameMs, 20 * Math.max(binMs, frameMs));
    expect(plotted(rows.A!, binMs).missing).toEqual([]);
  });

  it("leave the bins where frames are missing without data", () => {
    const r = new SpikeRates(groups, 50);
    const rows = run(r, 10, 500, [], 400, run(r, 10, 200));
    expect(plotted(rows.A!, 50).missing).toEqual([[200, 400]]);
  });

  it("are spread over the frame without their times", () => {
    const rows: Rows = {};
    take(rows, new SpikeRates(groups, 50).add(0, 100, Array(100).fill(2)));
    const [a, b] = plotted(rows.B!, 50).cells.map(([, hz]) => hz! / 20);
    expect(a! + b!).toBeCloseTo(100);
    expect(Math.abs(a! - b!)).toBeLessThan(6);
  });

  it("stay in time order when frames overlap a little, and start over when time goes back", () => {
    const r = new SpikeRates(groups, 50);
    const rows = run(r, 50, 1000);
    take(rows, r.add(999.8, 1050, [2, 2], [1010, 999.9]));
    const times = rows.B!.map((p) => p.x);
    expect(times).toEqual([...times].sort((x, y) => x - y));
    expect(r.add(0, 50, [], []).get("A")).toEqual([{ x: 0, y: 0 }]);
  });
});
