import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { type ChartSpec, groupsOf, parseView, rateGroups, styleOf } from "../src/chartView";
import { globMatches, parseProject } from "../src/project";

// The repository's test-data/ folder: apps/spikes-ui/test -> repository root.
const TEST_DATA = resolve(dirname(fileURLToPath(import.meta.url)), "../../../test-data");

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((f) => {
    const p = join(dir, f);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });
}
const all = walk(join(TEST_DATA, "samples"));
const rel = (p: string) => p.slice(TEST_DATA.length + 1);

const errorOf = (f: () => unknown): string | null => {
  try {
    f();
    return null;
  } catch (e) {
    return e instanceof Error ? e.message : String(e);
  }
};

describe("sample view files", () => {
  const views = all.filter((p) => p.endsWith(".view.toml"));

  it("exist", () => expect(views.length).toBeGreaterThan(0));

  it.each(views.map((p) => [rel(p), p]))("%s parses", (_name, path) => {
    expect(errorOf(() => parseView(readFileSync(path!, "utf8"), rel(path!)))).toBeNull();
  });
});

describe("sample projects' [[views]]", () => {
  const projects = all.filter((p) => p.endsWith("/project.toml")).filter((p) => readFileSync(p, "utf8").includes("[[views]]"));

  it("exist", () => expect(projects.length).toBeGreaterThan(0));

  it.each(projects.map((p) => [rel(p), p]))("%s", (_name, path) => {
    const folder = dirname(path!);
    const files = readdirSync(folder);
    const { project } = parseProject(readFileSync(path!, "utf8"));
    expect(project.views?.length).toBeGreaterThan(0);
    for (const v of project.views ?? []) {
      const file = join(folder, v.file);
      expect(existsSync(file), `${v.file} doesn't exist`).toBe(true);
      expect(errorOf(() => parseView(readFileSync(file, "utf8"), v.file))).toBeNull();
      expect(
        files.some((f) => globMatches(v.network, f)),
        `network pattern '${v.network}' matches no file`,
      ).toBe(true);
      expect(
        files.some((f) => f.endsWith(".inputs.toml") && globMatches(v.inputs, f)),
        `inputs pattern '${v.inputs}' matches no input file`,
      ).toBe(true);
    }
  });
});

describe("engram-ei assemblies view", () => {
  const view = parseView(readFileSync(join(TEST_DATA, "samples/engrams/engram-ei/views/assemblies.view.toml"), "utf8"));
  // The network's neurons: exc-0..999, inh-0..249, gate (populations exc and inh, and the single neuron gate).
  const neurons = [
    ...Array.from({ length: 1000 }, (_, i) => ({ name: `exc-${i}`, population: "exc" })),
    ...Array.from({ length: 250 }, (_, i) => ({ name: `inh-${i}`, population: "inh" })),
    { name: "gate", population: "" },
  ].map((n, index) => ({ ...n, index }));
  const idx = (name: string) => neurons.find((n) => n.name === name)!.index;
  const rate = view.charts.find((c): c is Extract<ChartSpec, { type: "rate" }> => c.type === "rate")!;
  const groups = rateGroups(neurons, rate);
  const size = (name: string) => groups.sizes[groups.names.indexOf(name)];
  const namesOf = (cell: string) => groupsOf(groups, idx(cell)).map((g) => groups.names[g]);

  it("has the groups A, B, C, inh in order", () => expect(groups.names).toEqual(["A", "B", "C", "inh"]));

  // Assemblies (code/make_inputs.py): A exc-0..79, B exc-80..159, C exc-140..219; B and C share exc-140..159.
  // Groups may overlap, so the shared cells count in both: B = 80, C = 80.
  it("selects the intended cells", () => {
    expect(size("A")).toBe(80);
    expect(size("B")).toBe(80);
    expect(size("C")).toBe(80);
    expect(size("inh")).toBe(250);
  });

  it("puts the boundary cells in the right groups", () => {
    expect(namesOf("exc-0")).toEqual(["A"]);
    expect(namesOf("exc-79")).toEqual(["A"]);
    expect(namesOf("exc-80")).toEqual(["B"]);
    expect(namesOf("exc-139")).toEqual(["B"]);
    expect(namesOf("exc-140")).toEqual(["B", "C"]);
    expect(namesOf("exc-150")).toEqual(["B", "C"]);
    expect(namesOf("exc-159")).toEqual(["B", "C"]);
    expect(namesOf("exc-160")).toEqual(["C"]);
    expect(namesOf("exc-219")).toEqual(["C"]);
    expect(namesOf("exc-220")).toEqual([]);
    expect(namesOf("inh-0")).toEqual(["inh"]);
    expect(namesOf("gate")).toEqual([]);
  });

  it("colors the groups and cells as in the project's figures", () => {
    const color = (name: string) => styleOf(view.styles, name, false).color;
    for (const [name, c] of [["A", "#257de0"], ["B", "#f47230"], ["C", "#00a888"]] as const) expect(color(name)).toBe(c);
    expect(color("exc-0")).toBe("#257de0");
    expect(color("exc-79")).toBe("#257de0");
    expect(color("exc-80")).toBe("#f47230");
    expect(color("exc-159")).toBe("#f47230");
    expect(color("exc-160")).toBe("#00a888");
    expect(color("exc-219")).toBe("#00a888");
    expect(color("exc-220")).toBe("#8c8c8c");
    expect(color("inh-3")).toBe(color("inh"));
    expect(color("inh-3")).not.toBe("#8c8c8c");
  });

  it("rasters 220 exc and 40 inh cells, within max_rows", () => {
    const raster = view.charts.find((c): c is Extract<ChartSpec, { type: "raster" }> => c.type === "raster")!;
    const pick = rasterCount(raster);
    expect(pick.exc).toBe(220);
    expect(pick.inh).toBe(40);
    expect(pick.exc + pick.inh).toBeLessThanOrEqual(raster.maxRows);
    function rasterCount(r: typeof raster) {
      const re = new RegExp(("match" in r.neurons! ? r.neurons.match.pattern : ""));
      const hit = neurons.filter((n) => re.test(n.name));
      return { exc: hit.filter((n) => n.population === "exc").length, inh: hit.filter((n) => n.population === "inh").length };
    }
  });
});

describe("engrams views", () => {
  // The network (test-data/samples/engrams/engrams/network.boo): pixel-0..34 (a 5 × 7 retina), six engrams of 8
  // (engram-L-0..7, then T, X, 2, 4, 7) and inhibitory-0..11, in that order.
  const SYMBOLS = ["L", "T", "X", "2", "4", "7"];
  const neurons = [
    ...Array.from({ length: 35 }, (_, i) => ({ name: `pixel-${i}`, population: "pixel" })),
    ...SYMBOLS.flatMap((s) => Array.from({ length: 8 }, (_, i) => ({ name: `engram-${s}-${i}`, population: `engram-${s}` }))),
    ...Array.from({ length: 12 }, (_, i) => ({ name: `inhibitory-${i}`, population: "inhibitory" })),
  ].map((n, index) => ({ ...n, index }));
  const idx = (name: string) => neurons.find((n) => n.name === name)!.index;

  for (const file of ["learn-and-recall", "learn-and-recall-noise", "untrained"]) {
    describe(file, () => {
      const view = parseView(readFileSync(join(TEST_DATA, `samples/engrams/engrams/views/${file}.view.toml`), "utf8"));
      const rates = view.charts.filter((c): c is Extract<ChartSpec, { type: "rate" }> => c.type === "rate");
      const engrams = rateGroups(neurons, rates[0]!);

      // learn-and-recall shows the engrams only (its inhibitory line left out, by choice); the others add the pool.
      const inhibitory = file !== "learn-and-recall";
      it(`has a rate line per engram, of its 8 neurons${inhibitory ? ", and one for the 12 inhibitory ones" : ""}`, () => {
        expect(engrams.names).toEqual(inhibitory ? [...SYMBOLS, "inhibitory"] : SYMBOLS);
        expect(engrams.sizes).toEqual(inhibitory ? [8, 8, 8, 8, 8, 8, 12] : [8, 8, 8, 8, 8, 8]);
        for (const s of SYMBOLS) for (const i of [0, 7]) {
          expect(groupsOf(engrams, idx(`engram-${s}-${i}`)).map((g) => engrams.names[g])).toEqual([s]);
        }
        expect(groupsOf(engrams, idx("pixel-0"))).toEqual([]);
      });

      it("colors each engram's line and neurons alike, each engram differently", () => {
        const color = (name: string) => styleOf(view.styles, name, false).color;
        for (const s of SYMBOLS) expect(color(`engram-${s}-5`)).toBe(color(s));
        expect(new Set(SYMBOLS.map(color)).size).toBe(SYMBOLS.length);
        expect(color("inhibitory-11")).toBe(color("inhibitory"));
        expect(color("pixel-34")).toBe(color("pixels"));
      });

      it("rasters every neuron, within max_rows", () => {
        const raster = view.charts.find((c): c is Extract<ChartSpec, { type: "raster" }> => c.type === "raster")!;
        const re = new RegExp("match" in raster.neurons! ? raster.neurons.match.pattern : "");
        expect(neurons.filter((n) => re.test(n.name)).length).toBe(95);
        expect(raster.maxRows).toBeGreaterThanOrEqual(95);
      });

      if (file === "learn-and-recall-noise") {
        it("has a pixel rate chart of all 35 pixels", () => {
          const pixels = rateGroups(neurons, rates[1]!);
          expect(pixels.names).toEqual(["pixels"]);
          expect(pixels.sizes).toEqual([35]);
        });
      }
    });
  }
});
