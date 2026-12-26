import { describe, expect, it } from "vitest";
import { activityRows, type ChartSpec, groupsOf, newChart, parseView, serializeView } from "../src/chartView";

type Activity = Extract<ChartSpec, { type: "activity" }>;

const neurons = [
  ...Array.from({ length: 25 }, (_, i) => ({ name: `exc-${i}`, index: i, population: "exc" })),
  ...Array.from({ length: 6 }, (_, i) => ({ name: `inh-${i}`, index: 25 + i, population: "inh" })),
];

const activity = (patch: Partial<Activity> = {}): Activity => ({ ...(newChart("activity") as Activity), ...patch });

describe("activity charts", () => {
  it("read with their defaults, and write back only what differs", () => {
    const view = parseView(`[[chart]]\ntype = "activity"\n`);
    expect(view.charts[0]).toEqual(activity());
    expect(serializeView(view)).toContain('type = "activity"');
    expect(serializeView(view)).not.toContain("rows_of");
    // (The scale follows the data unless told not to, also with a scale_max for when it doesn't.)
    expect(parseView(`[[chart]]\ntype = "activity"\nscale_max = 30\n`).charts[0]).toEqual(activity({ scaleAuto: true, scaleMax: 30 }));
  });

  it("read every setting, and round-trip", () => {
    const text = `[[chart]]
type = "activity"
neurons = { prefix = "exc-" }
groups = [{ name = "A", regex = "^exc-1?[0-9]$" }]
rows_of = 5
order = "name"
bin_ms = 20
scale_auto = false
scale_max = 40
colormap = "viridis"
`;
    const chart = parseView(text).charts[0] as Activity;
    expect(chart).toMatchObject({ rowsOf: 5, order: "name", binMs: 20, scaleAuto: false, scaleMax: 40, colormap: "viridis", neurons: { match: { mode: "prefix", pattern: "exc-" } } });
    expect(chart.groups).toHaveLength(1);
    expect(parseView(serializeView(parseView(text)))).toEqual(parseView(text));
  });

  it("reject bad settings", () => {
    expect(() => parseView(`[[chart]]\ntype = "activity"\nrows_of = 0\n`)).toThrow(/rows_of/);
    expect(() => parseView(`[[chart]]\ntype = "activity"\ncolormap = "jet"\n`)).toThrow(/colormap/);
    expect(() => parseView(`[[chart]]\ntype = "activity"\nscale_max = 0\n`)).toThrow(/scale_max/);
    expect(() => parseView(`[[chart]]\ntype = "activity"\nmax_rows = 3\n`)).toThrow(/max_rows/);
  });

  it("put groups first, then the rest by population, rowsOf cells to a row", () => {
    const rows = activityRows(neurons, activity({ groups: [{ name: "A", select: { match: { mode: "regex", pattern: "^exc-(1[0-9])$" } } }] }));
    expect(rows.names).toEqual(["A 1–10", "exc 1–10", "exc 11–15", "inh 1–6"]);
    expect(rows.sizes).toEqual([10, 10, 5, 6]);
    expect(groupsOf(rows, 12)).toEqual([0]);
    expect(groupsOf(rows, 0)).toEqual([1]);
    expect(groupsOf(rows, 22)).toEqual([2]);
    expect(groupsOf(rows, 30)).toEqual([3]);
  });

  it("put a cell in its first matching group only", () => {
    const rows = activityRows(neurons, activity({
      rowsOf: 100,
      groups: [
        { name: "A", select: { match: { mode: "regex", pattern: "^exc-[0-9]$" } } },
        { name: "B", select: { match: { mode: "regex", pattern: "^exc-[5-9]$|^exc-1[0-4]$" } } },
      ],
    }));
    expect(rows.names).toEqual(["A 1–10", "B 1–5", "exc 1–10", "inh 1–6"]);
    expect(groupsOf(rows, 7)).toEqual([0]);
  });

  it("name single-cell rows by the cell, keep names distinct, and honor neurons", () => {
    expect(activityRows(neurons, activity({ rowsOf: 1, neurons: { match: { mode: "prefix", pattern: "inh-" } } })).names).toEqual(neurons.slice(25).map((n) => n.name));
    const rows = activityRows(neurons, activity({
      groups: [
        { name: "A", select: { names: ["exc-0", "exc-1"] } },
        { name: "A", select: { names: ["exc-2", "exc-3"] } },
      ],
    }));
    expect(rows.names.slice(0, 2)).toEqual(["A 1–2", "A 1–2 (2)"]);
  });
});
