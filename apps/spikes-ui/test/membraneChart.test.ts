import { defaultLineStyle, type SeriesLineStyle } from "stream-charts";
import { describe, expect, it } from "vitest";
import { membraneSeriesStyles } from "../src/components/MembraneChart";
import type { ChartColors } from "../src/theme";

const colors: ChartColors = {
  color: "#111",
  backgroundColor: "#fff",
  series: "#abcdef",
  highlight: "#ff0000",
  litNeuron: "#ff0000",
  tooltip: { fontColor: "#000", backgroundColor: "#fff", borderColor: "#ccc" },
};

describe("membraneSeriesStyles", () => {
  it("gives one style per name, in order, using the given styles", () => {
    const a: SeriesLineStyle = { ...defaultLineStyle(), color: "#123456" };
    const out = membraneSeriesStyles(["n1", "n2"], new Map([["n1", a]]), colors);
    expect([...out.keys()]).toEqual(["n1", "n2"]);
    expect(out.get("n1")).toBe(a);
  });

  it("falls back to the default series colour", () => {
    const out = membraneSeriesStyles(["x"], new Map(), colors);
    expect(out.get("x")?.color).toBe("#abcdef");
    expect(out.get("x")?.highlightColor).toBe("#ff0000");
  });

  it("ignores styles for names not shown", () => {
    const out = membraneSeriesStyles(["a"], new Map([["b", { ...defaultLineStyle(), color: "#000" }]]), colors);
    expect([...out.keys()]).toEqual(["a"]);
  });
});
