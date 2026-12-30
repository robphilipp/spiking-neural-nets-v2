import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { parseView, viewErrorPath, ViewError } from "../src/chartView";
import { completionsAt, keyDoc, lineOfError, tableAt } from "../src/viewText";

const ENGRAMS = readFileSync(fileURLToPath(new URL("../../../test-data/samples/engrams/engrams/views/learn-and-recall.view.toml", import.meta.url)), "utf8");
const INLINE = `name = "x"
[[chart]]
type = "raster"
[[chart]]
type = "rate"
group_by = "regex"
groups = [
  { name = "A", prefix = "exc-" },
  { name = "B", regex = "(" },
]
y = { min = 0, max = 30 }
`;
const at = (text: string, marker: string) => {
  const i = text.indexOf(marker);
  const before = text.slice(0, i);
  return [before.split("\n").length - 1, i - before.lastIndexOf("\n") - 1] as const;
};
const labels = (text: string, marker = "|", names?: Parameters<typeof completionsAt>[3]) => {
  const [line, col] = at(text, marker);
  return completionsAt(text.replace(marker, ""), line, col, names).map((c) => c.label);
};

describe("tableAt", () => {
  it("finds the table and the chart's type", () => {
    const lines = ENGRAMS.split("\n");
    const group = lines.findIndex((l) => l.includes('prefix = "engram-T-"'));
    expect(tableAt(lines, group)).toEqual({ table: "chart.groups", chartType: "rate" });
    expect(tableAt(lines, 2)).toEqual({ table: "", chartType: null });
  });
});

describe("completionsAt", () => {
  it("offers a table's keys: the top, [stream], a rate chart's", () => {
    expect(labels("|\n")).toEqual(["name", "window_s", "legend", "filter"]);
    expect(labels("[stream]\n|")).toContain("keep_s");
    const rate = labels('[[chart]]\ntype = "rate"\n|');
    expect(rate).toContain("group_by");
    expect(rate).not.toContain("max_rows");
  });
  it("offers every chart key before the type is written, and the headers after a [", () => {
    expect(labels("[[chart]]\n|")).toEqual(expect.arrayContaining(["type", "max_rows", "group_by", "color_by"]));
    expect(labels("[|")).toContain("[[chart]]");
  });
  it("offers a key's values", () => {
    expect(labels('[[chart]]\ntype = "|')).toEqual(["raster", "rate", "activity", "synchrony", "learning", "membrane", "weights", "network3d", "modulators", "overview", "body"]);
    expect(labels('[[chart]]\ntype = "rate"\naggregate = |')).toEqual(["mean", "sum", "count"]);
    expect(labels("legend = |")).toEqual(["true", "false"]);
  });
  it("offers an inline table's keys", () => {
    expect(labels('[[chart]]\ntype = "raster"\nneurons = { |')).toEqual(["prefix", "regex", "names"]);
    expect(labels('[[chart]]\ntype = "rate"\ny = { min = 0, |')).toEqual(["min", "max", "auto"]);
    expect(labels('[[chart]]\ntype = "rate"\ngroups = [\n  { |')).toEqual(["name", "prefix", "regex", "names", "color", "dark_color"]);
    expect(labels('[[group]]\nname = "A"\n[[group]]\nname = "B"\n[[chart]]\ntype = "rate"\ngroups = ["|')).toEqual(["A", "B"]);
    expect(labels("[[group]]\n|")).toEqual(["name", "prefix", "regex", "names", "color", "dark_color"]);
  });
  it("offers the network's names inside a selector's string", () => {
    const names = { neurons: ["exc-0", "exc-1"], populations: ["exc", "inh"] };
    expect(labels('[[style]]\nprefix = "|', "|", names)).toEqual(["exc-", "inh-"]);
    expect(labels('[[style]]\nnames = ["exc-0", "|', "|", names)).toEqual(["exc-0", "exc-1"]);
  });
  it("offers nothing in a comment", () => expect(labels("# a |")).toEqual([]));
});

describe("keyDoc", () => {
  it("explains a key where it is", () => {
    const lines = ENGRAMS.split("\n");
    expect(keyDoc(ENGRAMS, lines.findIndex((l) => l.startsWith("keep_s")), "keep_s")).toMatch(/simulated time/);
    expect(keyDoc(ENGRAMS, lines.findIndex((l) => l.startsWith("max_rows")), "max_rows")).toMatch(/rows/);
    expect(keyDoc(INLINE, 10, "min")).toMatch(/lower end/);
  });
});

describe("lineOfError", () => {
  const line = (text: string) => {
    try {
      parseView(text, "v");
    } catch (e) {
      if (!(e instanceof ViewError)) throw e;
      const { path, message } = viewErrorPath(e.message, "v");
      return lineOfError(text, path, message);
    }
    throw new Error("parsed");
  };
  it("finds a group in an inline list", () => expect(line(INLINE)).toBe(8));
  it("finds a key in a [[chart.groups]] table", () => {
    const bad = ENGRAMS.replace('prefix = "engram-X-"', 'regex = "("');
    expect(bad.split("\n")[line(bad)]).toContain('regex = "("');
  });
  it("finds a chart's key, and a top-level one", () => {
    const bad = ENGRAMS.replace("max_rows = 100", "max_rows = -3");
    expect(bad.split("\n")[line(bad)]).toContain("max_rows = -3");
    const top = ENGRAMS.replace("window_s = 20", "window_s = -1");
    expect(top.split("\n")[line(top)]).toContain("window_s = -1");
  });
  it("finds a key in a [chart.y] table, and an unknown chart type", () => {
    const y = ENGRAMS.replace("max = 100", "max = -5");
    // "max must be above min" names y as a whole: its table.
    expect(y.split("\n")[line(y)]).toBe("[chart.y]");
    const t = ENGRAMS.replace('type = "weights"', 'type = "pie"');
    expect(t.split("\n")[line(t)]).toContain('type = "pie"');
  });
  it("uses a TOML syntax error's own line", () => expect(lineOfError("a = 1\nb = = 2\n", null, "Invalid TOML document: line 2, column 5")).toBe(1));
});

describe("legend placement", () => {
  it("suggests a legend table's keys and their values, and explains them", () => {
    expect(labels('[[chart]]\ntype = "rate"\nlegend = { |')).toEqual(["show", "layout", "position"]);
    expect(labels('legend = { position = "|')).toEqual(["below", "above", "right", "top-left", "top-right", "bottom-left", "bottom-right"]);
    expect(labels('legend = { layout = |')).toEqual(["row", "column"]);
    expect(labels("legend = { show = |")).toEqual(["true", "false"]);
    expect(keyDoc('legend = { position = "right" }', 0, "position")).toMatch(/narrows the chart/);
    expect(keyDoc('[[chart]]\ntype = "rate"\nlegend = true', 2, "legend")).toMatch(/show, layout, position/);
  });
});

describe("show: a learning chart's choice, a legend's boolean", () => {
  it("offers each where it belongs", () => {
    const at = (text: string) => {
      const lines = text.split("\n");
      return completionsAt(text.replace("|", ""), lines.length - 1, lines.at(-1)!.indexOf("|")).map((c) => c.label);
    };
    expect(at('[[chart]]\ntype = "learning"\nshow = |')).toEqual(["mean", "turnover", "matrix"]);
    expect(at('[[chart]]\ntype = "rate"\nlegend = { show = |')).toEqual(["true", "false"]);
  });
});
