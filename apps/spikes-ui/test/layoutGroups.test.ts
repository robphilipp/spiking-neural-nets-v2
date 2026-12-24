import { describe, expect, it } from "vitest";
import { type ChartSpec, type ChartView, parseView, serializeView, styleOf, viewErrorPath } from "../src/chartView";
import { addLayoutGroups, chartsUsing, drawnStyles, includeGroups, removeLayoutGroup, setLayoutGroup, shareGroups, shareProblem, withChartGroups } from "../src/layoutGroups";
import { layoutWarnings } from "../src/layoutHelpers";

const SHARED = `
name = "Shared"
[[group]]
name = "A"
regex = "^exc-[0-3]$"
color = "#111111"
dark_color = "#eeeeee"
[[group]]
name = "B"
prefix = "inh-"
color = "#222222"
[[chart]]
type = "activity"
groups = ["A", "B"]
[[chart]]
type = "rate"
group_by = "regex"
groups = ["A", { name = "mine", prefix = "exc-", color = "#333333" }]
`;
const groupsOf = (v: ChartView, i: number) => (v.charts[i] as Extract<ChartSpec, { type: "rate" }>).groups;
const names = (v: ChartView, i: number) => groupsOf(v, i).map((g) => g.name);
const colour = (v: ChartView, name: string, dark = false) => styleOf(drawnStyles(v), name, dark).color;
const NEURONS = [...Array.from({ length: 8 }, (_, i) => ({ name: `exc-${i}`, population: "exc" })), { name: "inh-0", population: "inh" }].map((n, index) => ({ ...n, index }));

describe("groups in a view file", () => {
  it("a chart lists the layout's groups by name, beside its own; written and read back the same", () => {
    const v = parseView(SHARED);
    expect(groupsOf(v, 1)).toEqual([
      { name: "A", select: v.groups![0]!.select, shared: true },
      { name: "mine", select: { match: { mode: "prefix", pattern: "exc-" } }, color: "#333333" },
    ]);
    expect(parseView(serializeView(v))).toEqual(v);
    expect(serializeView(v)).toMatch(/groups = \[ "A", "B" \]/);
  });

  it("names what is wrong, at its place", () => {
    const fails = (text: string) => {
      try {
        parseView(text, "a.view.toml");
      } catch (e) {
        return viewErrorPath((e as Error).message, "a.view.toml");
      }
      throw new Error("it parsed");
    };
    expect(fails(SHARED.replace('["A", "B"]', '["A", "C"]'))).toEqual({ path: "chart[1].groups[2]", message: 'no [[group]] is named "C" (there are A, B)' });
    expect(fails(SHARED.replace('name = "B"', 'name = "A"'))).toEqual({ path: "group[2].name", message: 'there is already a group named "A"' });
    expect(fails(SHARED.replace('color = "#222222"', 'colour = "red"')).path).toBe("group[2].colour");
  });

  it("colours a group's line and neurons, after the colour rules; a chart's own colour stays out of the others", () => {
    const v = parseView(SHARED);
    expect([colour(v, "A"), colour(v, "exc-2"), colour(v, "inh-0"), colour(v, "exc-7")]).toEqual(["#111111", "#111111", "#222222", undefined]);
    expect(colour(v, "A", true)).toBe("#eeeeee");
    expect(colour(v, "mine")).toBeUndefined();
    const ruled = { ...v, styles: [{ select: { names: ["exc-2"] }, color: "red" }] };
    expect([colour(ruled, "exc-2"), colour(ruled, "exc-1")]).toEqual(["red", "#111111"]);
  });

  it("a group of every neuron colours only its line", () => {
    const v = addLayoutGroups(parseView(SHARED), [{ name: "new", select: { match: { mode: "prefix", pattern: "" } } }]);
    expect(colour(v, "new")).toBeDefined();
    expect(colour(v, "exc-7")).toBeUndefined();
  });
});

describe("changing groups", () => {
  it("a change to the layout's group reaches every chart that lists it, and no others", () => {
    const v = setLayoutGroup(parseView(SHARED), "A", { name: "A2", select: { names: ["exc-5"] }, color: "#444444" });
    expect([names(v, 0), names(v, 1)]).toEqual([["A2", "B"], ["A2", "mine"]]);
    expect(groupsOf(v, 1)[0]!.select).toEqual({ names: ["exc-5"] });
    expect(parseView(serializeView(v))).toEqual(v);
  });

  it("leaving a group out of one chart keeps it, and its colour, in the others", () => {
    const v0 = parseView(SHARED);
    const v = withChartGroups(v0, 1, groupsOf(v0, 1).slice(1));
    expect([names(v, 0), names(v, 1)]).toEqual([["A", "B"], ["mine"]]);
    expect(colour(v, "A")).toBe("#111111");
    expect(chartsUsing(v, "A")).toEqual([0]);
    expect(names(includeGroups(v, 1, ["A", "B"]), 1)).toEqual(["mine", "A", "B"]);
  });

  it("removing the layout's group takes it from every chart; what's left can be saved", () => {
    let v = removeLayoutGroup(parseView(SHARED), "A");
    expect([names(v, 0), names(v, 1)]).toEqual([["B"], ["mine"]]);
    v = withChartGroups(removeLayoutGroup(v, "B"), 1, []);
    expect(v.groups).toBeUndefined();
    expect(parseView(serializeView(v)).charts[1]).toMatchObject({ type: "rate", groupBy: "all" });
  });

  it("new groups get names and colours of their own", () => {
    const v = addLayoutGroups(parseView(SHARED), ["A", "C", "D"].map((name) => ({ name, select: { names: [name] } })));
    expect(v.groups!.map((g) => g.name)).toEqual(["A", "B", "C", "D"]);
    expect(new Set(v.groups!.map((g) => g.color)).size).toBe(4);
  });
});

describe("sharing a chart's own groups", () => {
  // As the editor wrote them before layouts had groups: a table in each chart, and a colour rule for the group.
  const OLD = parseView(`
[[style]]
regex = "^A$|^exc-[0-3]$"
color = "#123456"
[[chart]]
type = "activity"
groups = [{ name = "A", regex = "^exc-[0-3]$" }, { name = "B", prefix = "inh-" }]
[[chart]]
type = "rate"
group_by = "regex"
groups = [{ name = "A", regex = "^exc-[0-3]$" }, { name = "B", prefix = "exc-" }]
`);
  it("the same group in another chart becomes shared too, a different one of its name doesn't; colours are kept", () => {
    const v = shareGroups(OLD, 0);
    expect(v.groups!.map((g) => g.name)).toEqual(["A", "B"]);
    expect(v.styles).toEqual([]); // A's rule is its colour now
    expect([colour(v, "A"), colour(v, "exc-2")]).toEqual(["#123456", "#123456"]);
    expect(v.groups![1]!.color).toBeDefined();
    expect(groupsOf(v, 1).map((g) => !!g.shared)).toEqual([true, false]);
    expect(shareProblem(v, 1)).toBe("The layout already has a different group named B");
    expect(shareGroups(v, 1)).toBe(v);
  });
});

describe("warnings", () => {
  const messages = (v: ChartView) => layoutWarnings(v, NEURONS).map((w) => w.message);
  it("says when a colour rule hides a group's colour, a group is empty, or a chart has no groups left", () => {
    const v = parseView(SHARED);
    expect(messages(v)).toEqual([]);
    expect(messages({ ...v, styles: [{ select: { match: { mode: "prefix", pattern: "exc-" } }, color: "grey" }] })).toEqual([expect.stringContaining("group A: a colour rule colours its neurons instead")]);
    expect(messages(setLayoutGroup(v, "B", { name: "B", select: { names: ["x"] } }))).toEqual(["group B picks no neurons"]);
    expect(messages(withChartGroups(v, 1, []))).toEqual([expect.stringContaining("has no groups, so it draws nothing")]);
  });
});
