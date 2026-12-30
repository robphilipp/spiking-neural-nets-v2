import { describe, expect, it } from "vitest";
import {
  ALL_SERIES,
  type ChartSpec,
  DEFAULT_VIEW,
  GroupBinner,
  groupsOf,
  parseView,
  rasterRows,
  rateGroups,
  serializeView,
  seriesStyles,
  styleOf,
  withPageSettings,
  CHART_TYPES,
  describeSelector,
  newChart,
  viewErrorPath,
  legendOf,
} from "../src/chartView";
import { globMatches, parseProject, serializeProject, viewFor } from "../src/project";

const ASSEMBLIES = `
name = "Three assemblies"
window_s = 5
legend = true
filter = { prefix = "exc-" }

[stream]
buffer_ms = 40
update_ms = 32
keep_s = 60
cadence = true

[[style]]
regex = "^inh"
color = "#d62728"
dark_color = "#ff6b6b"

[[style]]
prefix = "exc-"
color = "#1f77b4"
width = 1.5

[[chart]]
type = "raster"
title = "Excitatory"
height = 300
neurons = { regex = "^exc-" }
max_rows = 200
order = "name"

[[chart]]
type = "rate"
title = "Assemblies"
group_by = "regex"
groups = [{ name = "A", regex = "^exc-[0-3]$" }, { name = "inh", prefix = "inh-" }]
aggregate = "mean"
bin_ms = 50
y = { min = 0, max = 30, auto = false }
bands = true

[[chart]]
type = "membrane"
neurons = { names = ["exc-0", "inh-0"] }

[[chart]]
type = "network3d"
color_by = "style"
shown = false
`;

/** Eight exc cells and two inh cells, in two populations. */
const NEURONS = [
  ...Array.from({ length: 8 }, (_, i) => ({ index: i, name: `exc-${i}`, population: "exc" })),
  { index: 8, name: "inh-0", population: "inh" },
  { index: 9, name: "inh-1", population: "inh" },
];

const chart = <T extends ChartSpec["type"]>(text: string, type: T) => parseView(`[[chart]]\ntype = "${type}"\n${text}`).charts[0] as Extract<ChartSpec, { type: T }>;

describe("view files", () => {
  it("read every setting", () => {
    const v = parseView(ASSEMBLIES);
    expect(v).toMatchObject({ name: "Three assemblies", windowMs: 5000, legend: true, filter: { mode: "prefix", pattern: "exc-" } });
    expect(v.stream).toEqual({ bufferMs: 40, updateMs: 32, keepMs: 60_000, cadence: true });
    expect(v.styles[0]).toEqual({ select: { match: { mode: "regex", pattern: "^inh" } }, color: "#d62728", darkColor: "#ff6b6b" });
    expect(v.styles[1]).toEqual({ select: { match: { mode: "prefix", pattern: "exc-" } }, color: "#1f77b4", width: 1.5 });
    expect(v.charts.map((c) => c.type)).toEqual(["raster", "rate", "membrane", "network3d"]);
    expect(v.charts[0]).toEqual({ type: "raster", title: "Excitatory", height: 300, neurons: { match: { mode: "regex", pattern: "^exc-" } }, maxRows: 200, order: "name" });
    expect(v.charts[1]).toMatchObject({ type: "rate", groupBy: "regex", aggregate: "mean", binMs: 50, bands: true, y: { min: 0, max: 30, auto: false } });
    expect(v.charts[2]).toEqual({ type: "membrane", neurons: { names: ["exc-0", "inh-0"] } });
    expect(v.charts[3]).toEqual({ type: "network3d", colorBy: "style", shown: false, connections: true, shape: true, neuronSize: 1, bending: true });
  });

  it("write what they read", () => {
    const v = parseView(ASSEMBLIES);
    expect(parseView(serializeView(v))).toEqual(v);
    expect(parseView(serializeView(DEFAULT_VIEW))).toEqual(DEFAULT_VIEW);
  });

  it("keep a y range given only a minimum", () => {
    expect(chart("y = { min = 20 }", "rate").y).toEqual({ min: 20, max: 30, auto: true });
  });

  it("without charts, have today's", () => {
    expect(parseView('name = "x"').charts).toEqual(DEFAULT_VIEW.charts);
  });

  it("say what's wrong, and where", () => {
    const bad = (text: string) => () => parseView(text, "a.view.toml");
    expect(bad("name = ")).toThrow(/^a\.view\.toml: /);
    expect(bad('colour = "red"')).toThrow("colour isn't a setting here");
    expect(bad('[[chart]]\ntype = "pie"')).toThrow("chart[1].type must be one of raster, rate, activity, synchrony, learning, membrane, weights, network3d, modulators, overview, body (got pie)");
    expect(bad("[[chart]]\ntitle = 'x'")).toThrow("chart[1].type is missing");
    expect(bad('[[chart]]\ntype = "raster"\nneurons = { regex = "exc-[" }')).toThrow(/chart\[1\]\.neurons\.regex: /);
    expect(bad('[[chart]]\ntype = "raster"\nneurons = { prefix = "a", regex = "b" }')).toThrow("has prefix and regex: give one");
    expect(bad('[[chart]]\ntype = "rate"\ngroup_by = "regex"')).toThrow('group_by = "regex" needs groups');
    expect(bad('[[chart]]\ntype = "rate"\ngroup_by = "none"')).toThrow('group_by = "none" needs neurons');
    expect(bad('[[chart]]\ntype = "rate"\ny = { min = 5, max = 1 }')).toThrow("max must be above min");
    expect(bad('[[chart]]\ntype = "membrane"')).toThrow("needs neurons");
    expect(bad('[[style]]\nprefix = "a"\ncolor = "not a color!"')).toThrow("style[1].color must be a color");
    expect(bad('[[style]]\ncolor = "red"')).toThrow("style[1] needs prefix, regex or names");
    expect(bad("window_s = -1")).toThrow("window_s isn't valid");
    expect(bad('[[chart]]\ntype = "raster"\nneurons = { regex = "(a+)+$" }')).toThrow("could take exponential time");
    expect(bad('filter = { prefix = "a", regex = "b" }')).toThrow("filter has prefix and regex: give one");
    expect(bad('filter = { prefix = "a", colour = "b" }')).toThrow("filter.colour isn't a setting here");
    expect(bad('[[chart]]\ntype = "rate"\ngroups = [{ name = "A", prefix = "a" }]')).toThrow('groups is only for group_by = "regex"');
    expect(bad('[[chart]]\ntype = "rate"\ncapture = "^(a)"')).toThrow('capture is only for group_by = "capture"');
    expect(bad('[[chart]]\ntype = "rate"\ngroup_by = "capture"\ncapture = ""')).toThrow('group_by = "capture" needs capture');
    expect(bad('[[chart]]\ntype = "rate"\ngroup_by = "regex"\ngroups = { name = "A" }')).toThrow("groups must be a list");
  });
});

describe("rasters", () => {
  it("show their neurons, ordered and capped, or the filter's", () => {
    expect(rasterRows(NEURONS, chart('neurons = { prefix = "inh-" }', "raster"), { mode: "prefix", pattern: "" }).map((n) => n.name)).toEqual(["inh-0", "inh-1"]);
    expect(rasterRows(NEURONS, chart("max_rows = 3", "raster"), { mode: "prefix", pattern: "exc-" }).map((n) => n.index)).toEqual([0, 1, 2]);
    expect(rasterRows(NEURONS, chart('neurons = { names = ["inh-1", "exc-2", "nobody"] }', "raster"), { mode: "prefix", pattern: "" }).map((n) => n.name)).toEqual(["inh-1", "exc-2"]);
    const named = [{ index: 0, name: "n-10", population: "b" }, { index: 1, name: "n-9", population: "a" }];
    expect(rasterRows(named, chart('order = "name"', "raster"), { mode: "prefix", pattern: "" }).map((n) => n.name)).toEqual(["n-9", "n-10"]);
    expect(rasterRows(named, chart('order = "population"', "raster"), { mode: "prefix", pattern: "" }).map((n) => n.population)).toEqual(["a", "b"]);
  });
});

describe("rate groups", () => {
  it("are the whole network by default, under today's series name", () => {
    const g = rateGroups(NEURONS, chart("", "rate"));
    expect(g.names).toEqual([ALL_SERIES]);
    expect(g.sizes).toEqual([10]);
  });

  it("by regex: listed groups, a neuron in every group it matches (assemblies overlap)", () => {
    const g = rateGroups(NEURONS, chart('group_by = "regex"\ngroups = [{ name = "A", regex = "^exc-[0-3]$" }, { name = "exc", prefix = "exc-" }, { name = "none", prefix = "zzz" }]', "rate"));
    expect(g.names).toEqual(["A", "exc", "none"]);
    expect(g.sizes).toEqual([4, 8, 0]);
    expect(groupsOf(g, 2)).toEqual([0, 1]);
    expect(groupsOf(g, 6)).toEqual([1]);
    expect(groupsOf(g, 8)).toEqual([]);
    // A spike from a shared cell counts in both groups.
    expect(new GroupBinner(g, "sum", 0).add(0, 1000, [2, 6])).toEqual([{ t: 1000, values: [1, 2, 0] }]);
  });

  it("by capture, by population, one per neuron, and only some neurons", () => {
    expect(rateGroups(NEURONS, chart('group_by = "capture"\ncapture = "^(exc|inh)-"', "rate"))).toMatchObject({ names: ["exc", "inh"], sizes: [8, 2] });
    expect(rateGroups(NEURONS, chart('group_by = "population"', "rate"))).toMatchObject({ names: ["exc", "inh"], sizes: [8, 2] });
    expect(rateGroups(NEURONS, chart('group_by = "none"\nneurons = { names = ["inh-1", "exc-0"] }', "rate"))).toMatchObject({ names: ["inh-1", "exc-0"], sizes: [1, 1] });
    expect(rateGroups(NEURONS, chart('group_by = "population"\nneurons = { regex = "-[01]$" }', "rate"))).toMatchObject({ names: ["exc", "inh"], sizes: [2, 2] });
  });
});

describe("group binning", () => {
  const groups = rateGroups(NEURONS, chart('group_by = "population"', "rate"));

  it("gives the mean rate per neuron, the total, or the cells active", () => {
    // 20 ms: exc cells 0, 0, 1 spike; inh cell 8 once.
    const spikes = [0, 0, 1, 8];
    expect(new GroupBinner(groups, "mean", 0).add(0, 20, spikes)).toEqual([{ t: 20, values: [(3 / 8) * 50, (1 / 2) * 50] }]);
    expect(new GroupBinner(groups, "sum", 0).add(0, 20, spikes)).toEqual([{ t: 20, values: [150, 50] }]);
    expect(new GroupBinner(groups, "count", 0).add(0, 20, spikes)).toEqual([{ t: 20, values: [2, 1] }]);
  });

  it("gives the same rates at any speed of ×1 or slower: a point covers simulated time, not a frame", () => {
    // A burst of 4 spikes every 32 ms, in frames of 16 ms of wall-clock time.
    const peaks = (speed: number) => {
      const b = new GroupBinner(groups, "sum", 0);
      const frame = 16 * speed;
      const out: number[] = [];
      for (let k = 0; k * frame < 320; k++) {
        const burst = (k * frame) % 32 === 0;
        out.push(...b.add(k * frame, (k + 1) * frame, burst ? [0, 0, 0, 0] : []).map((p) => p.values[0]!));
      }
      return out;
    };
    const real = peaks(1);
    expect(real).toHaveLength(20);
    expect(Math.max(...real)).toBe(250);
    expect(peaks(1 / 2)).toEqual(real);
    expect(peaks(1 / 8)).toEqual(real);
  });

  it("gathers frames into bins, and starts again when time goes back", () => {
    const b = new GroupBinner(groups, "sum", 50);
    expect(b.add(0, 20, [0])).toEqual([]);
    expect(b.add(20, 40, [1])).toEqual([]);
    expect(b.add(40, 60, [8])).toEqual([{ t: 60, values: [(2 * 1000) / 60, 1000 / 60] }]);
    expect(b.add(60, 80, [])).toEqual([]);
    // A new run: the old bin is dropped.
    expect(b.add(0, 50, [8, 9])).toEqual([{ t: 50, values: [0, 40] }]);
    // Count: a cell counts once per bin.
    const c = new GroupBinner(groups, "count", 40);
    expect(c.add(0, 20, [0, 0])).toEqual([]);
    expect(c.add(20, 40, [0, 1])).toEqual([{ t: 40, values: [2, 0] }]);
    expect(c.add(40, 80, [0])).toEqual([{ t: 80, values: [1, 0] }]);
  });
});

describe("styles", () => {
  const { styles } = parseView(ASSEMBLIES);

  it("come from the first matching rule, with the dark theme's color there", () => {
    expect(styleOf(styles, "inh-0", false)).toEqual({ color: "#d62728" });
    expect(styleOf(styles, "inh-0", true)).toEqual({ color: "#ff6b6b" });
    expect(styleOf(styles, "exc-3", true)).toEqual({ color: "#1f77b4", width: 1.5 });
    expect(styleOf(styles, "A", false)).toEqual({});
  });

  it("become stream-charts' line styles, with a fallback", () => {
    const map = seriesStyles(["exc-1", "A"], styles, false, { color: "#888", highlight: "#f00" });
    expect(map.get("exc-1")).toMatchObject({ color: "#1f77b4", lineWidth: 1.5, highlightWidth: 3.5 });
    expect(map.get("A")).toMatchObject({ color: "#888", lineWidth: 1, highlightColor: "#f00" });
  });
});

describe("project views", () => {
  const TOML = `name = "p"
network = "network.boo"
inputs = ["a.inputs.toml", "three-assemblies.inputs.toml"]

[[views]]
inputs = "three-*.inputs.toml"
file = "views/assemblies.view.toml"

[[views]]
network = "variants/*.boo"
file = "views/variant.view.toml"

[[views]]
network = "network.boo"
inputs = "*"
file = "views/default.view.toml"
`;

  it("are read in order, with * matching anything, and written back", () => {
    const { project } = parseProject(TOML);
    expect(project.views).toEqual([
      { network: "*", inputs: "three-*.inputs.toml", file: "views/assemblies.view.toml" },
      { network: "variants/*.boo", inputs: "*", file: "views/variant.view.toml" },
      { network: "network.boo", inputs: "*", file: "views/default.view.toml" },
    ]);
    expect(parseProject(serializeProject(project)).project).toEqual(project);
    expect(parseProject('name = "p"').project.views).toBeUndefined();
  });

  it("pick the first match for a network and input file", () => {
    const { project } = parseProject(TOML);
    expect(viewFor(project, "network.boo", "three-assemblies.inputs.toml")).toBe("views/assemblies.view.toml");
    expect(viewFor(project, "variants/step7.boo", "three-assemblies.inputs.toml")).toBe("views/assemblies.view.toml");
    expect(viewFor(project, "variants/step7.boo", "a.inputs.toml")).toBe("views/variant.view.toml");
    expect(viewFor(project, "network.boo", "a.inputs.toml")).toBe("views/default.view.toml");
    expect(viewFor(project, "network.boo", null)).toBe("views/default.view.toml");
    expect(viewFor(project, "other.boo", "a.inputs.toml")).toBeNull();
    expect(viewFor({}, "network.boo", "a.inputs.toml")).toBeNull();
  });

  it("refuse files outside the project, and missing files", () => {
    expect(() => parseProject('[[views]]\nfile = "../x.view.toml"')).toThrow("views[1].file must be inside the project folder");
    expect(() => parseProject('[[views]]\ninputs = "*"')).toThrow("views[1].file must be a file name");
  });

  it("match only * specially", () => {
    expect(globMatches("a.b(c)*", "a.b(c)d")).toBe(true);
    expect(globMatches("a.b", "axb")).toBe(false);
    expect(globMatches("*", "")).toBe(true);
  });
});

describe("an overview's cadence", () => {
  const overview = (more: string) => parseView(`name = "a"\n[[chart]]\ntype = "overview"\n${more}`);

  it("is the other charts' unless the layout says", () => {
    expect(overview("").charts).toEqual([{ type: "overview" }]);
    for (const cadence of [true, false]) {
      const v = overview(`cadence = ${cadence}`);
      expect(v.charts).toEqual([{ type: "overview", cadence }]);
      expect(parseView(serializeView(v))).toEqual(v);
    }
    expect(() => overview('cadence = "on"')).toThrow("chart[1].cadence must be true or false");
  });
});

describe("the page's settings, as a view", () => {
  const page = { windowMs: 1000, filter: { mode: "regex" as const, pattern: "^exc" }, show3d: false, colorBy: "population" as const, connections: false, shape: false, neuronSize: 2.5, bending: true, stream: { bufferMs: 90, updateMs: 32, keepMs: 30_000, cadence: true } };

  it("go into the view: window, stream, filter and the 3D view, its charts and styles kept", () => {
    const v = withPageSettings(parseView(ASSEMBLIES), page);
    expect(v).toMatchObject({ windowMs: 1000, filter: page.filter, stream: page.stream });
    expect(v.charts.find((c) => c.type === "network3d")).toMatchObject({ shown: false, colorBy: "population", connections: false, shape: false, neuronSize: 2.5, bending: true });
    expect(v.styles).toEqual(parseView(ASSEMBLIES).styles);
    expect(parseView(serializeView(v))).toEqual(v);
  });

  it("leave the filter out when neither the view nor the page has one", () => {
    expect(withPageSettings(DEFAULT_VIEW, { ...page, filter: { mode: "prefix", pattern: "" } }).filter).toBeUndefined();
    expect(withPageSettings({ ...DEFAULT_VIEW, filter: { mode: "prefix", pattern: "a" } }, { ...page, filter: { mode: "prefix", pattern: "" } }).filter).toEqual({ mode: "prefix", pattern: "" });
  });
});

describe("for editors", () => {
  it("new charts have the defaults a file with only their type gets", () => {
    for (const type of CHART_TYPES) {
      if (type === "membrane" || type === "body") continue; // (a file must name its neurons)
      expect(newChart(type)).toEqual(parseView(`[[chart]]\ntype = "${type}"`).charts[0]);
    }
    expect(newChart("membrane")).toEqual({ type: "membrane", neurons: { names: [] } });
    expect(newChart("body")).toEqual({ type: "body", back: { names: [] }, belly: { names: [] }, bend: 1 });
  });

  it("errors are put by their fields", () => {
    const error = (text: string) => {
      try {
        parseView(text, "a.view.toml");
      } catch (e) {
        return viewErrorPath((e as Error).message, "a.view.toml");
      }
      throw new Error("no error");
    };
    expect(error('[[chart]]\ntype = "rate"\ngroup_by = "regex"\ngroups = [{ name = "A", regex = "a[" }]')).toMatchObject({ path: "chart[1].groups[1].regex" });
    expect(error('[[chart]]\ntype = "pie"')).toEqual({ path: "chart[1].type", message: "must be one of raster, rate, activity, synchrony, learning, membrane, weights, network3d, modulators, overview, body (got pie)" });
    expect(error("window_s = -1")).toEqual({ path: "window_s", message: "isn't valid (-1)" });
    expect(error('[[style]]\ncolor = "red"')).toEqual({ path: "style[1]", message: "needs prefix, regex or names" });
    expect(error("name = ").path).toBeNull();
  });

  it("selectors are described in a few words", () => {
    expect(describeSelector({ match: { mode: "prefix", pattern: "exc-" } })).toBe("starts with exc-");
    expect(describeSelector({ match: { mode: "regex", pattern: "^inh" } })).toBe("/^inh/");
    expect(describeSelector({ names: ["a", "b"] })).toBe("a, b");
    expect(describeSelector({ names: ["a", "b", "c", "d"] })).toBe("4 names");
  });
});

describe("legend layout and position", () => {
  it("read true/false or a table (shown unless show = false), per view and per chart", () => {
    const v = parseView(`legend = { layout = "column", position = "right" }
[[chart]]
type = "rate"
legend = { position = "top-left" }
[[chart]]
type = "rate"
legend = { show = false, layout = "row" }
[[chart]]
type = "rate"
legend = true
[[chart]]
type = "rate"
`);
    expect(v).toMatchObject({ legend: true, legendLayout: "column", legendPosition: "right" });
    expect(v.charts[0]).toMatchObject({ legend: true, legendPosition: "top-left" });
    expect(v.charts[0]).not.toHaveProperty("legendLayout");
    expect(v.charts[1]).toMatchObject({ legend: false, legendLayout: "row" });
    expect(v.charts[2]).toMatchObject({ legend: true });
    expect(legendOf(v, v.charts[0]!)).toEqual({ show: true, layout: "column", position: "top-left" });
    expect(legendOf(v, v.charts[1]!)).toEqual({ show: false, layout: "row", position: "right" });
    expect(legendOf(v, v.charts[3]!)).toEqual({ show: true, layout: "column", position: "right" });
    expect(legendOf(parseView(""), newChart("rate"))).toEqual({ show: false, layout: "row", position: "below" });
    expect(parseView(serializeView(v))).toEqual(v);
  });

  it("write a plain true/false when there's no layout or position", () => {
    expect(serializeView(parseView("legend = true"))).toContain("legend = true");
    expect(serializeView(parseView('legend = { position = "above" }'))).toMatch(/\[legend\]\s*position = "above"|legend = \{ position = "above" \}/);
  });

  it("say what's wrong", () => {
    expect(() => parseView('legend = { place = "x" }')).toThrow("legend.place isn't a setting here");
    expect(() => parseView('legend = { position = "middle" }')).toThrow("legend.position must be one of below, above, right");
    expect(() => parseView('[[chart]]\ntype = "rate"\nlegend = "yes"')).toThrow("chart[1].legend must be true, false or a table");
  });
});
