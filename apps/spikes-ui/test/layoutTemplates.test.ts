import { describe, expect, it } from "vitest";
import { DEFAULT_VIEW, groupsOf, parseView, rateGroups, serializeView, styleOf } from "../src/chartView";
import { drawnStyles } from "../src/layoutGroups";
import { templates } from "../src/layoutTemplates";

const net = (spec: [string, string, number][]) =>
  spec.flatMap(([population, stem, count]) => Array.from({ length: count }, (_, i) => ({ name: `${stem}${i}`, population }))).map((n, index) => ({ ...n, index }));
const SYMBOLS = ["L", "T", "X", "2", "4", "7"];
const ENGRAMS = net([["pixel", "pixel-", 35], ...SYMBOLS.map((s): [string, string, number] => [`engram-${s}`, `engram-${s}-`, 8]), ["inhibitory", "inhibitory-", 12]]);

describe("layout templates", () => {
  const all = templates(ENGRAMS);

  it("offers the default, by population, and by engram for the engrams network", () => {
    expect(all.map((t) => t.id)).toEqual(["default", "populations", "family:engram-"]);
  });

  it("every template is a valid view that reads back the same", () => {
    for (const t of all) {
      const v = t.build();
      expect(parseView(serializeView(v))).toEqual(parseView(serializeView(parseView(serializeView(v)))));
    }
  });

  it("the default is the default layout", () => expect(all[0]!.build().charts).toEqual(DEFAULT_VIEW.charts));

  it("by engram gives the engrams layout: a line per symbol of its 8 neurons, line and neurons in one colour", () => {
    const v = all.find((t) => t.id === "family:engram-")!.build();
    const rate = v.charts.find((c) => c.type === "rate");
    if (rate?.type !== "rate") throw new Error("no rate chart");
    const g = rateGroups(ENGRAMS, rate);
    expect(g.names).toEqual(SYMBOLS);
    expect(g.sizes).toEqual([8, 8, 8, 8, 8, 8]);
    expect(groupsOf(g, ENGRAMS.find((n) => n.name === "engram-X-3")!.index).map((i) => g.names[i])).toEqual(["X"]);
    for (const s of SYMBOLS) expect(styleOf(drawnStyles(v), `engram-${s}-0`, false).color).toBe(styleOf(drawnStyles(v), s, false).color);
    expect(new Set(SYMBOLS.map((s) => styleOf(drawnStyles(v), s, false).color)).size).toBe(6);
  });

  it("by population gives one group per population, exactly its neurons", () => {
    const v = all.find((t) => t.id === "populations")!.build();
    const rate = v.charts.find((c) => c.type === "rate");
    if (rate?.type !== "rate") throw new Error("no rate chart");
    const g = rateGroups(ENGRAMS, rate);
    expect(g.names).toEqual(["pixel", ...SYMBOLS.map((s) => `engram-${s}`), "inhibitory"]);
    expect(g.sizes).toEqual([35, 8, 8, 8, 8, 8, 8, 12]);
  });

  it("a single population offers only the default", () => {
    expect(templates(net([["exc", "exc-", 10]])).map((t) => t.id)).toEqual(["default"]);
  });
});
