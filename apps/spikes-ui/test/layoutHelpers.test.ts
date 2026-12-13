import { describe, expect, it } from "vitest";
import { parseView, styleOf } from "../src/chartView";
import {
  checkGroups,
  darkVariant,
  freshColors,
  describeSummary,
  familySelector,
  familySets,
  groupStyleRule,
  layoutWarnings,
  nameFamilies,
  namesRegex,
  numberRange,
  PALETTE,
  populationSelector,
  rangeRegex,
  summarize,
} from "../src/layoutHelpers";

const net = (spec: [string, string, number][]) =>
  spec.flatMap(([population, stem, count]) => Array.from({ length: count }, (_, i) => ({ name: `${stem}${i}`, population }))).map((n, index) => ({ ...n, index }));

// The engrams network: pixels, six engrams of 8, inhibitory.
const ENGRAMS = net([
  ["pixel", "pixel-", 35],
  ...["L", "T", "X", "2", "4", "7"].map((s): [string, string, number] => [`engram-${s}`, `engram-${s}-`, 8]),
  ["inhibitory", "inhibitory-", 12],
]);

describe("numberRange", () => {
  it.each([
    [0, 79, "[0-9]|[1-7][0-9]"],
    [80, 159, "[89][0-9]|1[0-5][0-9]"],
    [140, 219, "1[4-9][0-9]|2[01][0-9]"],
    [0, 9, "[0-9]"],
    [5, 5, "5"],
    [0, 999, "[0-9]|[1-9][0-9]|[1-9][0-9][0-9]"],
  ])("%i..%i → %s", (from, to, re) => expect(numberRange(from, to)).toBe(re));

  it("matches exactly the range, for many ranges", () => {
    for (const [from, to] of [[0, 0], [3, 47], [10, 10], [17, 1203], [99, 101], [250, 999], [0, 1000]] as const) {
      const re = new RegExp(`^(${numberRange(from, to)})$`);
      for (let k = 0; k <= 1300; k++) expect(re.test(String(k)), `${k} in ${from}..${to}`).toBe(k >= from && k <= to);
      expect(re.test("07")).toBe(false);
    }
  });

  it("rejects a backwards range", () => expect(() => numberRange(5, 2)).toThrow());
});

describe("regex builders", () => {
  it("rangeRegex anchors and groups", () => {
    expect(rangeRegex("exc-", 0, 79)).toBe("^exc-([0-9]|[1-7][0-9])$");
    expect(rangeRegex("a.b-", 3, 3)).toBe("^a\\.b-3$");
  });
  it("namesRegex escapes", () => expect(namesRegex(["A", "x.y"])).toBe("^(A|x\\.y)$"));
  it("populationSelector picks a population and nothing else", () => {
    const pick = summarize(net([["engram", "engram-", 3], ["engram-L", "engram-L-", 8]]), populationSelector("engram"));
    expect(pick.count).toBe(3);
  });
});

describe("summarize", () => {
  it("counts and samples", () => {
    const s = summarize(ENGRAMS, { match: { mode: "prefix", pattern: "inhibitory-" } });
    expect(s).toEqual({ count: 12, sample: ["inhibitory-0", "inhibitory-1", "inhibitory-2", "inhibitory-3"] });
    expect(describeSummary(s)).toBe("12 neurons: inhibitory-0, inhibitory-1, inhibitory-2, inhibitory-3, …");
  });
  it("reports a bad or slow regular expression", () => {
    expect(summarize(ENGRAMS, { match: { mode: "regex", pattern: "(" } }).error).toMatch(/not a regular expression/);
    expect(summarize(ENGRAMS, { match: { mode: "regex", pattern: "(a+)+" } }).error).toMatch(/exponential/);
  });
  it("says when nothing matches", () => expect(describeSummary(summarize(ENGRAMS, { names: ["nope"] }))).toBe("no neurons"));
});

describe("name families", () => {
  const families = nameFamilies(ENGRAMS);
  it("finds each numbered family, in network order", () => {
    expect(families.map((f) => [f.stem, f.from, f.to])).toEqual([
      ["pixel-", 0, 34],
      ...["L", "T", "X", "2", "4", "7"].map((s) => [`engram-${s}-`, 0, 7]),
      ["inhibitory-", 0, 11],
    ]);
  });
  it("finds the engrams as one set, with their symbols", () => {
    const sets = familySets(families);
    expect(sets).toHaveLength(1);
    expect(sets[0]!.parent).toBe("engram-");
    expect(sets[0]!.members.map((m) => m.name)).toEqual(["L", "T", "X", "2", "4", "7"]);
  });
  it("a family's selector picks exactly it", () => {
    const f = families.find((x) => x.stem === "engram-T-")!;
    expect(summarize(ENGRAMS, familySelector(f)).count).toBe(8);
  });
});

describe("checkGroups", () => {
  const exc = net([["exc", "exc-", 1000]]);
  const g = (name: string, from: number, to: number) => ({ name, select: { match: { mode: "regex" as const, pattern: rangeRegex("exc-", from, to) } } });
  it("sizes, overlaps and empty groups", () => {
    const check = checkGroups(exc, [g("A", 0, 79), g("B", 80, 159), g("C", 140, 219), { name: "none", select: { names: ["x"] } }]);
    expect(check.sizes).toEqual([80, 80, 80, 0]);
    expect(check.overlaps).toEqual([{ a: "B", b: "C", shared: 20 }]);
    expect(check.empty).toEqual(["none"]);
  });
});

describe("groupStyleRule", () => {
  it("colours the group's line and its neurons alike", () => {
    const rule = groupStyleRule({ name: "L", select: { match: { mode: "prefix", pattern: "engram-L-" } } }, PALETTE[0]!);
    for (const name of ["L", "engram-L-0", "engram-L-7"]) expect(styleOf([rule], name, false).color).toBe(PALETTE[0]);
    for (const name of ["T", "engram-T-0", "Lx"]) expect(styleOf([rule], name, false).color).toBeUndefined();
  });
  it("is a valid view rule", () => {
    const rule = groupStyleRule({ name: "B", select: { names: ["exc-1", "exc-2"] } }, "#123456");
    const pattern = "match" in rule.select ? rule.select.match.pattern : "";
    expect(() => parseView(`[[style]]\nregex = ${JSON.stringify(pattern)}\ncolor = "#123456"\n[[chart]]\ntype = "weights"\n`)).not.toThrow();
  });
});

describe("freshColors", () => {
  it("skips colours in use, then cycles", () => {
    expect(freshColors([PALETTE[0], PALETTE[3]?.toUpperCase(), undefined], 2)).toEqual([PALETTE[1], PALETTE[2]]);
    expect(freshColors(PALETTE, 2)).toEqual([PALETTE[0], PALETTE[1]]);
  });
});

describe("darkVariant", () => {
  it("lightens #rrggbb and leaves the rest", () => {
    expect(darkVariant("#000000")).toBe("#595959");
    expect(darkVariant("red")).toBe("red");
  });
});

describe("layoutWarnings", () => {
  const view = (charts: string) => parseView(`${charts}\n`);
  it("warns of raster rows cut off and empty picks", () => {
    const w = layoutWarnings(view(`[[chart]]\ntype = "raster"\nneurons = { prefix = "pixel-" }\nmax_rows = 10\n[[chart]]\ntype = "membrane"\nneurons = { names = ["nope"] }`), ENGRAMS);
    expect(w.map((x) => x.chart)).toEqual([0, 1]);
    expect(w[0]!.message).toMatch(/picks 35 neurons but shows at most 10 rows/);
  });
  it("warns of empty groups", () => {
    const w = layoutWarnings(view(`[[chart]]\ntype = "rate"\ngroup_by = "regex"\ngroups = [{ name = "Q", prefix = "q-" }]`), ENGRAMS);
    expect(w.map((x) => x.message)).toEqual(["group Q picks no neurons"]);
  });
  it("doesn't warn of a colour rule for a rate line, only of one that matches nothing", () => {
    const v = view(`[[style]]\nnames = ["L"]\ncolor = "red"\n[[style]]\nprefix = "nope-"\ncolor = "blue"\n[[chart]]\ntype = "rate"\ngroup_by = "regex"\ngroups = [{ name = "L", prefix = "engram-L-" }]`);
    expect(layoutWarnings(v, ENGRAMS).map((w) => w.message)).toEqual(["colour rule 2 matches no neuron and no rate line"]);
  });
  it("warns of grouped rates on a large network, not of the whole-network rate", () => {
    const big = net([["exc", "exc-", 100_001]]);
    const grouped = layoutWarnings(view(`[[chart]]\ntype = "rate"\ngroup_by = "population"`), big);
    expect(grouped).toHaveLength(1);
    expect(layoutWarnings(view(`[[chart]]\ntype = "rate"`), big)).toEqual([]);
  });
});
