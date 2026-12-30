// A chart layout ("view"): which charts the Run page shows for a (network, input file) pair, in order, what each
// shows and how. A `.view.toml` file in the project folder, named by project.toml's `[[views]]` (see project.ts):
//
//   name = "Three assemblies"
//   window_s = 5                 # the raster's and charts' time window
//   legend = true                # every chart's default; or a table: legend = { layout = "row", position = "below" }
//   filter = { prefix = "exc-" } # the Run page's "Show neurons" to start with (optional)
//
//   [stream]                     # buffering, update rate and retention (each optional)
//   buffer_ms = 50
//   update_ms = 50
//   keep_s = 100
//   cadence = false
//
//   [[group]]                    # groups of neurons, defined once: charts list them by name (groups = ["A"]), and the
//   name = "A"                   # color is the group's line's and its neurons', everywhere (after the [[style]] rules)
//   regex = "^exc-[0-7]?[0-9]$"
//   color = "#1f77b4"            # (and dark_color, optional)
//
//   [[style]]                    # series styles, in order: the first rule matching a series' name applies
//   regex = "^inh-"              # or prefix = "inh-", or names = ["A", "B"]
//   color = "#d62728"
//   dark_color = "#ff6b6b"       # in the dark theme (optional)
//   width = 1.5                  # line width (optional)
//
//   [[chart]]                    # the charts, in layout order
//   type = "raster"              # raster | rate | activity | synchrony | learning | membrane | weights | network3d | modulators |
//                                # overview (the whole network at a glance) | body (bends as its muscles pull)
//   title = "Excitatory cells"   # every chart: title, height (px), legend, bands (shade the inputs' on-times)
//   neurons = { prefix = "exc-" }# raster: which rows (absent: the "Show neurons" filter); max_rows; order
//
//   [[chart]]
//   type = "rate"
//   group_by = "regex"           # all | none | regex | capture | population
//   groups = [{ name = "A", regex = "^exc-[0-7]?[0-9]$" }, { name = "inh", prefix = "inh-" }]
//                                # (groups may overlap: a neuron counts in every group it matches)
//   aggregate = "mean"           # mean (Hz per neuron) | sum (spikes/s) | count (cells active per bin)
//   bin_ms = 50                  # 0: about 16 simulated ms
//   y = { min = -1, max = 20, auto = true }
//
//   [[chart]]
//   type = "activity"            # a heatmap: a row per few cells, colored by their mean rate in each bin
//   neurons = { prefix = "exc-" }# which cells (absent: all)
//   groups = [{ name = "A", regex = "^exc-([0-9]|[1-7][0-9])$" }]
//                                # (optional) listed first, in order; a cell goes in the first group it matches
//   rows_of = 10                 # cells per row (the rest follow by order, a row never mixing populations)
//   order = "index"              # index | name | population: the ungrouped cells' order
//   bin_ms = 50                  # each cell's time bin
//   scale_auto = true            # the top of the colors follows the data; false: it stays at scale_max
//   scale_max = 40               # Hz at the top of the colors, with scale_auto = false
//   colormap = "magma"           # magma | viridis | inferno | plasma | cividis | greys
//
//   [[chart]]
//   type = "synchrony"           # Golomb's χ per group over a sliding window: 1 in lockstep, ~1/√N independent
//   group_by = "population"      # as a rate chart's (default population)
//   window_ms = 1000             # the window; step_ms = 250 between points; bin_ms = 5; sample = 300 cells a group
//
//   [[chart]]
//   type = "learning"            # the weights by class of synapse: learning and unlearning
//   show = "mean"                # mean (each class's mean weight) | turnover (potentiation, depression) | matrix
//   groups = [{ name = "A", regex = "^exc-([0-9]|[1-7][0-9])$" }]   # (optional) e.g. the assemblies
//   bin_ms = 500                 # relative = true: means over their start; scale_max = 2: the matrix's ±log2 range
//
//   [[chart]]
//   type = "body"                # a body that bends as its muscles pull (see body.ts)
//   back = { regex = "^MD" }     # the muscles along its back, and along its belly
//   belly = { regex = "^MV" }
//   bend = 1                     # how strongly it bends, times the usual

import type { ListOf, Neuron } from "@spikes/client";
import { parse, stringify } from "smol-toml";
import { defaultLineStyle, isSafeRegex, type SeriesLineStyle } from "stream-charts";
import { compileMatch, type NeuronMatch } from "./neuronMatch";

/** Neurons picked by name: a match (starts with, or a regular expression), or a list of names. */
export type NeuronSelector = { match: NeuronMatch } | { names: string[] };

export interface StyleRule {
  select: NeuronSelector;
  color?: string;
  darkColor?: string;
  width?: number;
}

export interface GroupSpec {
  name: string;
  select: NeuronSelector;
  /** One of the layout's groups (its `[[group]]` of this name), which the file names; else the chart's own. */
  shared?: true;
  /** A chart's own group: its line's color, in this chart only. */
  color?: string;
  darkColor?: string;
}

/** A group defined for the whole layout (`[[group]]`): charts list it by name, and its color is used everywhere. */
export interface LayoutGroup {
  name: string;
  select: NeuronSelector;
  color?: string;
  darkColor?: string;
}

export type GroupBy = "all" | "none" | "regex" | "capture" | "population";
export type Aggregate = "mean" | "sum" | "count";
export type RasterOrder = "index" | "name" | "population";
export type Colormap = "magma" | "viridis" | "inferno" | "plasma" | "cividis" | "greys";
export type LearningShow = "mean" | "turnover" | "matrix";

interface Common {
  title?: string;
  /** Height, px. */
  height?: number;
  /** Overrides the view's `legend`. */
  legend?: boolean;
  /** Override the view's legend layout and position (when this chart's legend shows). */
  legendLayout?: LegendLayout;
  legendPosition?: LegendPosition;
  /** Shade the input sources' on-times (or the trials) behind the time axis. */
  bands?: boolean;
}

/** How a rate (or synchrony) chart sorts neurons into its lines. */
export interface Grouping {
  groupBy: GroupBy;
  /** group_by = "regex": the groups. */
  groups: GroupSpec[];
  /** group_by = "capture": a regular expression; each distinct first capture (or whole match) is a group. */
  capture?: string;
  /** group_by = "none": the neurons, one line each. Any group_by: only these neurons count. */
  neurons?: NeuronSelector;
}

/** A body that bends as its muscles pull (see body.ts). */
export interface BodySpec {
  /** The muscles along its back; with `belly`. Both are left out to take the muscles of the network's own body. */
  back?: NeuronSelector;
  /** The muscles along its belly. */
  belly?: NeuronSelector;
  /** How strongly it bends, times the usual. */
  bend: number;
}

export type ChartSpec =
  | (Common & { type: "raster"; neurons: NeuronSelector | null; maxRows: number; order: RasterOrder })
  | (Common &
      Grouping & {
      type: "rate";
      aggregate: Aggregate;
      binMs: number;
      y: { min: number; max: number; auto: boolean };
    })
  | (Common & {
      type: "activity";
      /** The cells (absent: all). */
      neurons?: NeuronSelector;
      /** Listed first, in order (a cell in the first group it matches); the other cells follow. */
      groups: GroupSpec[];
      /** Cells per row. */
      rowsOf: number;
      /** The ungrouped cells' order. */
      order: RasterOrder;
      binMs: number;
      /** The top of the colors follows the data (it also does without a `scaleMax`). */
      scaleAuto: boolean;
      /** Hz at the top of the colors when it doesn't. */
      scaleMax?: number;
      colormap: Colormap;
    })
  | (Common &
      Grouping & {
        type: "synchrony";
        /** The bin spikes are counted in, the window χ is measured over, and the time between points (ms). */
        binMs: number;
        windowMs: number;
        stepMs: number;
        /** At most this many cells of each group. */
        sample: number;
      })
  | (Common & {
      type: "learning";
      /** Each class's mean weight, its turnover, or the matrix of blocks' changes. */
      show: LearningShow;
      /** Groups (e.g. assemblies; a cell in the first it matches). */
      groups: GroupSpec[];
      binMs: number;
      /** show = "mean": each class's mean over its starting mean. */
      relative: boolean;
      /** show = "matrix": the colors span ±this log₂ change. */
      scaleMax: number;
    })
  | (Common & { type: "membrane"; neurons: NeuronSelector })
  | (Common & { type: "weights" })
  | (Common & { type: "network3d"; colorBy: ColorBy; shown: boolean; /** Lines for the connections. */ connections: boolean; /** The network's shape, if it has one. */ shape: boolean; /** Times the usual size. */ neuronSize: number; /** The muscles of the body it bends with, if it has one, and how strongly. */ body?: BodySpec; /** Whether it bends. */ bending: boolean; /** Whether its muscles are drawn. */ muscles: boolean })
  | (Common & { type: "modulators" })
  | (Common & { type: "overview"; /** Whether it scrolls smoothly (absent: as the other charts). */ cadence?: boolean })
  | (Common & { type: "body"; } & BodySpec);

export type ChartType = ChartSpec["type"];

/** A legend's entries: in a row (wrapping), or a column. */
export type LegendLayout = "row" | "column";
/** Where a legend goes: below, above or right of its chart, or over the plot in a corner. */
export type LegendPosition = "below" | "above" | "right" | "top-left" | "top-right" | "bottom-left" | "bottom-right";
export const LEGEND_LAYOUT_CHOICES: readonly LegendLayout[] = ["row", "column"];
export const LEGEND_POSITION_CHOICES: readonly LegendPosition[] = ["below", "above", "right", "top-left", "top-right", "bottom-left", "bottom-right"];

export interface StreamSettings {
  bufferMs?: number;
  updateMs?: number;
  keepMs?: number;
  cadence?: boolean;
}

export interface ChartView {
  name: string;
  /** The time window, ms (absent: the page's own). */
  windowMs?: number;
  /** Charts show legends unless they say otherwise. */
  legend: boolean;
  /** How legends are laid out, and where, unless a chart says otherwise (absent: row, below). */
  legendLayout?: LegendLayout;
  legendPosition?: LegendPosition;
  /** The Run page's "Show neurons" filter to start with. */
  filter?: NeuronMatch;
  stream: StreamSettings;
  /** The layout's groups, which charts share (absent: none). */
  groups?: LayoutGroup[];
  styles: StyleRule[];
  charts: ChartSpec[];
}

export const MAX_ROWS = 300;
/** A rate chart's y axis when the file doesn't say. */
export const Y_DEFAULT = { min: -1, max: 10, auto: true };

/** Each setting's choices, in the order editors offer them (the first is the default). */
export const CHART_TYPES: readonly ChartType[] = ["raster", "rate", "activity", "synchrony", "learning", "membrane", "weights", "network3d", "modulators", "overview", "body"];
export const GROUP_BY_CHOICES: readonly GroupBy[] = ["all", "none", "regex", "capture", "population"];
export const AGGREGATE_CHOICES: readonly Aggregate[] = ["mean", "sum", "count"];
export const RASTER_ORDER_CHOICES: readonly RasterOrder[] = ["index", "name", "population"];
export const COLORMAP_CHOICES: readonly Colormap[] = ["magma", "viridis", "inferno", "plasma", "cividis", "greys"];
/** An activity chart's defaults. */
export const ACTIVITY_DEFAULT = { rowsOf: 10, binMs: 50 };
export const LEARNING_SHOW_CHOICES: readonly LearningShow[] = ["mean", "turnover", "matrix"];
/** A learning chart's defaults (see learning.ts). */
export const LEARNING_DEFAULT = { binMs: 500, scaleMax: 2 };
/** A synchrony chart's defaults (see synchrony.ts). */
export const SYNCHRONY_CHART_DEFAULT = { binMs: 5, windowMs: 1000, stepMs: 250, sample: 300 };
/** How large the 3D view's neurons may be drawn, times the usual. */
export const MIN_NEURON_SIZE = 0.25;
export const MAX_NEURON_SIZE = 16;
/** What colors the 3D view's neurons: their type (excitatory or inhibitory), the color rules, their population, or the
 *  network's sets. */
export type ColorBy = "none" | "style" | "population" | "set";
export const COLOR_BY_CHOICES: readonly ColorBy[] = ["none", "style", "population", "set"];

/** Today's Run page as a view: the 3D view, the overview, the raster (its rows from the filter), the whole
 *  network's rate, the weights and the modulators. */
export const DEFAULT_VIEW: ChartView = {
  name: "Default",
  legend: false,
  stream: {},
  styles: [],
  charts: [
    { type: "network3d", colorBy: "none", shown: true, connections: true, shape: true, neuronSize: 1, bending: true, muscles: true },
    { type: "overview" },
    { type: "raster", neurons: null, maxRows: MAX_ROWS, order: "index" },
    { type: "rate", title: "Population rate (Hz per neuron)", groupBy: "all", groups: [], aggregate: "mean", binMs: 0, y: Y_DEFAULT },
    { type: "weights" },
    { type: "modulators" },
  ],
};

export class ViewError extends Error {}

// ----- reading -----

type Table = Record<string, unknown>;

/** Reads a view file (`what` names it in errors). */
export function parseView(text: string, what = "view"): ChartView {
  let toml: Table;
  try {
    toml = parse(text) as Table;
  } catch (e) {
    throw new ViewError(`${what}: ${e instanceof Error ? e.message : String(e)}`);
  }
  const r = new Reader(what);
  r.keys(toml, "", ["name", "window_s", "legend", "filter", "stream", "group", "style", "chart"]);
  const legend = r.legend(toml.legend, "legend");
  const stream = r.table(toml.stream, "stream");
  r.keys(stream, "stream", ["buffer_ms", "update_ms", "keep_s", "cadence"]);
  const groups = r.layoutGroups(toml.group);
  const styles = r.list(toml.style, "style").map((s, i) => {
    const at = `style[${i + 1}]`;
    const t = r.table(s, at);
    r.keys(t, at, ["prefix", "regex", "names", "color", "dark_color", "width"]);
    return {
      select: r.selector(t, at, true)!,
      ...opt("color", r.color(t.color, `${at}.color`)),
      ...opt("darkColor", r.color(t.dark_color, `${at}.dark_color`)),
      ...opt("width", r.number(t.width, `${at}.width`, (n) => n > 0)),
    };
  });
  const charts = r.list(toml.chart, "chart").map((c, i) => r.chart(r.table(c, `chart[${i + 1}]`), `chart[${i + 1}]`));
  let filter: NeuronMatch | undefined;
  if (toml.filter !== undefined) {
    const t = r.table(toml.filter, "filter");
    r.keys(t, "filter", ["prefix", "regex"]);
    filter = r.match(t, "filter");
  }
  const windowS = r.number(toml.window_s, "window_s", (n) => n > 0);
  const keepS = r.number(stream.keep_s, "stream.keep_s", (n) => n > 0);
  return {
    name: toml.name === undefined ? "Untitled" : r.string(toml.name, "name"),
    ...opt("windowMs", windowS === undefined ? undefined : windowS * 1000),
    legend: legend.show ?? false,
    ...opt("legendLayout", legend.layout),
    ...opt("legendPosition", legend.position),
    ...opt("filter", filter),
    stream: {
      ...opt("bufferMs", r.number(stream.buffer_ms, "stream.buffer_ms", (n) => n >= 0)),
      ...opt("updateMs", r.number(stream.update_ms, "stream.update_ms", (n) => n >= 16)),
      ...opt("keepMs", keepS === undefined ? undefined : keepS * 1000),
      ...opt("cadence", r.boolean(stream.cadence, "stream.cadence")),
    },
    ...opt("groups", groups.length ? groups : undefined),
    styles,
    charts: charts.length ? charts : DEFAULT_VIEW.charts,
  };
}

/** `{ [key]: value }`, or nothing when the value is absent (so optional fields stay absent). */
const opt = <K extends string, V>(key: K, value: V | undefined): { [P in K]?: V } => (value === undefined ? {} : ({ [key]: value } as { [P in K]: V }));

const COMMON = ["type", "title", "height", "legend", "bands"];

class Reader {
  /** The layout's groups, for the charts that name them. */
  private shared: LayoutGroup[] = [];

  constructor(private readonly what: string) {}

  fail(message: string): never {
    throw new ViewError(`${this.what}: ${message}`);
  }

  keys(t: Table, at: string, allowed: string[]) {
    for (const key of Object.keys(t)) if (!allowed.includes(key)) this.fail(`${at ? `${at}.` : ""}${key} isn't a setting here (expected one of ${allowed.join(", ")})`);
  }

  table(value: unknown, at: string): Table {
    if (value === undefined) return {};
    if (typeof value !== "object" || value === null || Array.isArray(value)) this.fail(`${at} must be a table`);
    return value as Table;
  }

  list(value: unknown, at: string): unknown[] {
    if (value === undefined) return [];
    if (!Array.isArray(value)) this.fail(`${at} must be a list (of [[${at}]] tables, or an inline [{ … }, …])`);
    return value;
  }

  string(value: unknown, at: string): string {
    if (typeof value !== "string") this.fail(`${at} must be text`);
    return value;
  }

  number(value: unknown, at: string, check: (n: number) => boolean): number | undefined {
    if (value === undefined) return undefined;
    if (typeof value !== "number" || !Number.isFinite(value) || !check(value)) this.fail(`${at} isn't valid (${String(value)})`);
    return value;
  }

  boolean(value: unknown, at: string): boolean | undefined {
    if (value === undefined) return undefined;
    if (typeof value !== "boolean") this.fail(`${at} must be true or false`);
    return value;
  }

  choice<T extends string>(value: unknown, at: string, choices: readonly T[], fallback: T): T {
    if (value === undefined) return fallback;
    if (typeof value !== "string" || !choices.includes(value as T)) this.fail(`${at} must be one of ${choices.join(", ")} (got ${String(value)})`);
    return value as T;
  }

  color(value: unknown, at: string): string | undefined {
    if (value === undefined) return undefined;
    const s = this.string(value, at);
    if (!/^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(s) && !/^[a-z]+$/i.test(s)) this.fail(`${at} must be a color like "#1f77b4" or "red" (got ${s})`);
    return s;
  }

  /** A regular expression that compiles (with the `u` flag, as neuron matches do) and is safe from catastrophic
   *  backtracking (it's tested against every name, on every redraw). */
  regex(pattern: string, at: string): string {
    const compiled = compileMatch({ mode: "regex", pattern });
    if ("error" in compiled) this.fail(`${at}: ${compiled.error}`);
    if (!isSafeRegex(pattern)) this.fail(`${at}: this regular expression could take exponential time on some names (nested repetition, like (a+)+); simplify it`);
    return pattern;
  }

  /** A `prefix` or a `regex` (checked), not both. */
  match(t: Table, at: string): NeuronMatch {
    if (t.regex !== undefined && t.prefix !== undefined) this.fail(`${at} has prefix and regex: give one`);
    if (t.regex !== undefined) return { mode: "regex", pattern: this.regex(this.string(t.regex, `${at}.regex`), `${at}.regex`) };
    if (t.prefix !== undefined) return { mode: "prefix", pattern: this.string(t.prefix, `${at}.prefix`) };
    this.fail(`${at} needs prefix or regex`);
  }

  /** `prefix`, `regex` or `names` in `t`. */
  selector(t: Table, at: string, required: boolean): NeuronSelector | undefined {
    const given = ["prefix", "regex", "names"].filter((k) => t[k] !== undefined);
    if (given.length > 1) this.fail(`${at} has ${given.join(" and ")}: give one`);
    if (given.length === 0) return required ? this.fail(`${at} needs prefix, regex or names`) : undefined;
    if (t.names !== undefined) {
      if (!Array.isArray(t.names) || !t.names.every((n) => typeof n === "string")) this.fail(`${at}.names must be a list of neuron names`);
      return { names: t.names as string[] };
    }
    return { match: this.match(t, at) };
  }

  /** A selector given as an inline table (e.g. `neurons = { prefix = "exc-" }`). */
  selectorTable(value: unknown, at: string): NeuronSelector | undefined {
    if (value === undefined) return undefined;
    const t = this.table(value, at);
    this.keys(t, at, ["prefix", "regex", "names"]);
    return this.selector(t, at, true);
  }

  /** `legend`: true or false, or a table { show, layout, position } (a table without `show` means shown). */
  legend(value: unknown, at: string): { show?: boolean; layout?: LegendLayout; position?: LegendPosition } {
    if (value === undefined || typeof value === "boolean") return { ...opt("show", value) };
    if (typeof value !== "object" || value === null || Array.isArray(value)) this.fail(`${at} must be true, false or a table { layout, position }`);
    const t = value as Table;
    this.keys(t, at, ["show", "layout", "position"]);
    return {
      show: this.boolean(t.show, `${at}.show`) ?? true,
      ...opt("layout", t.layout === undefined ? undefined : this.choice(t.layout, `${at}.layout`, LEGEND_LAYOUT_CHOICES, "row")),
      ...opt("position", t.position === undefined ? undefined : this.choice(t.position, `${at}.position`, LEGEND_POSITION_CHOICES, "below")),
    };
  }

  chartLegend(value: unknown, at: string): Pick<Common, "legend" | "legendLayout" | "legendPosition"> {
    const l = this.legend(value, at);
    return { ...opt("legend", l.show), ...opt("legendLayout", l.layout), ...opt("legendPosition", l.position) };
  }

  /** A group's table: { name, prefix, regex or names, color, dark_color }. */
  group(value: unknown, at: string): LayoutGroup {
    const t = this.table(value, at);
    this.keys(t, at, ["name", "prefix", "regex", "names", "color", "dark_color"]);
    return {
      name: this.string(t.name, `${at}.name`),
      select: this.selector(t, at, true)!,
      ...opt("color", this.color(t.color, `${at}.color`)),
      ...opt("darkColor", this.color(t.dark_color, `${at}.dark_color`)),
    };
  }

  /** `[[group]]`: the layout's groups, each name once (charts pick them by it). */
  layoutGroups(value: unknown): LayoutGroup[] {
    this.list(value, "group").forEach((g, i) => {
      const group = this.group(g, `group[${i + 1}]`);
      if (this.shared.some((x) => x.name === group.name)) this.fail(`group[${i + 1}].name: there is already a group named "${group.name}"`);
      this.shared.push(group);
    });
    return this.shared;
  }

  /** A chart's `groups`: the names of the layout's groups, or tables for groups of its own. */
  groups(value: unknown, at: string): GroupSpec[] {
    return this.list(value, at).map((g, i) => {
      const gat = `${at}[${i + 1}]`;
      if (typeof g !== "string") return this.group(g, gat);
      const group = this.shared.find((x) => x.name === g);
      if (!group) {
        const names = this.shared.map((x) => x.name).join(", ");
        this.fail(`${gat}: no [[group]] is named "${g}" (${names ? `there are ${names}` : "the layout has none"})`);
      }
      return { name: group.name, select: group.select, shared: true };
    });
  }

  /** A rate or synchrony chart's grouping: `group_by`, and the `groups`, `capture` or `neurons` it needs. */
  grouping(t: Table, at: string, fallback: GroupBy): Grouping {
    const groupBy = this.choice(t.group_by, `${at}.group_by`, GROUP_BY_CHOICES, fallback);
    const groups = this.groups(t.groups, `${at}.groups`);
    if (groupBy === "regex" && groups.length === 0) this.fail(`${at}: group_by = "regex" needs groups`);
    if (groupBy !== "regex" && t.groups !== undefined) this.fail(`${at}.groups is only for group_by = "regex" (group_by is "${groupBy}")`);
    if (groupBy !== "capture" && t.capture !== undefined) this.fail(`${at}.capture is only for group_by = "capture" (group_by is "${groupBy}")`);
    let capture: string | undefined;
    if (groupBy === "capture") {
      if (t.capture === undefined || t.capture === "") this.fail(`${at}: group_by = "capture" needs capture, a regular expression (e.g. "^(exc|inh)-")`);
      capture = this.regex(this.string(t.capture, `${at}.capture`), `${at}.capture`);
    }
    const neurons = this.selectorTable(t.neurons, `${at}.neurons`);
    if (groupBy === "none" && !neurons) this.fail(`${at}: group_by = "none" needs neurons (one line each)`);
    return { groupBy, groups, ...opt("capture", capture), ...opt("neurons", neurons) };
  }

  /** A body's settings, if the chart gives any. */
  private body(t: Table, at: string): BodySpec | undefined {
    const back = this.selectorTable(t.back, `${at}.back`);
    const belly = this.selectorTable(t.belly, `${at}.belly`);
    const bend = this.number(t.bend, `${at}.bend`, (n) => n > 0);
    if (!back && !belly && bend === undefined) return undefined;
    if (!back !== !belly) this.fail(`${at}: needs both back and belly, or neither (for the muscles of the network's own body)`);
    return { ...opt("back", back), ...opt("belly", belly), bend: bend ?? 1 };
  }

  chart(t: Table, at: string): ChartSpec {
    const type = this.choice(t.type, `${at}.type`, CHART_TYPES, "raster" as ChartType);
    if (t.type === undefined) this.fail(`${at}.type is missing (one of ${CHART_TYPES.join(", ")})`);
    const common: Common = {
      ...opt("title", t.title === undefined ? undefined : this.string(t.title, `${at}.title`)),
      ...opt("height", this.number(t.height, `${at}.height`, (n) => n >= 40)),
      ...this.chartLegend(t.legend, `${at}.legend`),
      ...opt("bands", this.boolean(t.bands, `${at}.bands`)),
    };
    switch (type) {
      case "raster":
        this.keys(t, at, [...COMMON, "neurons", "max_rows", "order"]);
        return {
          ...common,
          type,
          neurons: this.selectorTable(t.neurons, `${at}.neurons`) ?? null,
          maxRows: this.number(t.max_rows, `${at}.max_rows`, (n) => Number.isInteger(n) && n >= 1 && n <= 10_000) ?? MAX_ROWS,
          order: this.choice(t.order, `${at}.order`, RASTER_ORDER_CHOICES, "index"),
        };
      case "rate": {
        this.keys(t, at, [...COMMON, "group_by", "groups", "capture", "neurons", "aggregate", "bin_ms", "y"]);
        const grouping = this.grouping(t, at, "all");
        const y = this.table(t.y, `${at}.y`);
        this.keys(y, `${at}.y`, ["min", "max", "auto"]);
        const yMin = this.number(y.min, `${at}.y.min`, () => true) ?? Y_DEFAULT.min;
        // (Only a min given: max stays above it.)
        const yMax = this.number(y.max, `${at}.y.max`, () => true) ?? Math.max(Y_DEFAULT.max, yMin + 10);
        if (yMax <= yMin) this.fail(`${at}.y: max must be above min`);
        return {
          ...common,
          type,
          ...grouping,
          aggregate: this.choice(t.aggregate, `${at}.aggregate`, AGGREGATE_CHOICES, "mean"),
          binMs: this.number(t.bin_ms, `${at}.bin_ms`, (n) => n >= 0) ?? 0,
          y: { min: yMin, max: yMax, auto: this.boolean(y.auto, `${at}.y.auto`) ?? Y_DEFAULT.auto },
        };
      }
      case "activity": {
        this.keys(t, at, [...COMMON, "neurons", "groups", "rows_of", "order", "bin_ms", "scale_auto", "scale_max", "colormap"]);
        return {
          ...common,
          type,
          ...opt("neurons", this.selectorTable(t.neurons, `${at}.neurons`)),
          groups: this.groups(t.groups, `${at}.groups`),
          rowsOf: this.number(t.rows_of, `${at}.rows_of`, (n) => Number.isInteger(n) && n >= 1 && n <= 10_000) ?? ACTIVITY_DEFAULT.rowsOf,
          order: this.choice(t.order, `${at}.order`, RASTER_ORDER_CHOICES, "index"),
          binMs: this.number(t.bin_ms, `${at}.bin_ms`, (n) => n >= 1) ?? ACTIVITY_DEFAULT.binMs,
          scaleAuto: this.boolean(t.scale_auto, `${at}.scale_auto`) ?? true,
          ...opt("scaleMax", this.number(t.scale_max, `${at}.scale_max`, (n) => n > 0)),
          colormap: this.choice(t.colormap, `${at}.colormap`, COLORMAP_CHOICES, "magma"),
        };
      }
      case "learning": {
        this.keys(t, at, [...COMMON, "show", "groups", "bin_ms", "relative", "scale_max"]);
        const show = this.choice(t.show, `${at}.show`, LEARNING_SHOW_CHOICES, "mean");
        if (t.relative !== undefined && show !== "mean") this.fail(`${at}.relative is only for show = "mean" (show is "${show}")`);
        if (t.scale_max !== undefined && show !== "matrix") this.fail(`${at}.scale_max is only for show = "matrix" (show is "${show}")`);
        return {
          ...common,
          type,
          show,
          groups: this.groups(t.groups, `${at}.groups`),
          binMs: this.number(t.bin_ms, `${at}.bin_ms`, (n) => n >= 1) ?? LEARNING_DEFAULT.binMs,
          relative: this.boolean(t.relative, `${at}.relative`) ?? false,
          scaleMax: this.number(t.scale_max, `${at}.scale_max`, (n) => n > 0) ?? LEARNING_DEFAULT.scaleMax,
        };
      }
      case "synchrony": {
        this.keys(t, at, [...COMMON, "group_by", "groups", "capture", "neurons", "bin_ms", "window_ms", "step_ms", "sample"]);
        const binMs = this.number(t.bin_ms, `${at}.bin_ms`, (n) => n >= 0.1) ?? SYNCHRONY_CHART_DEFAULT.binMs;
        const windowMs = this.number(t.window_ms, `${at}.window_ms`, (n) => n > 0) ?? SYNCHRONY_CHART_DEFAULT.windowMs;
        if (windowMs < 2 * binMs) this.fail(`${at}.window_ms must be at least two bins (bin_ms is ${binMs})`);
        return {
          ...common,
          type,
          ...this.grouping(t, at, "population"),
          binMs,
          windowMs,
          stepMs: this.number(t.step_ms, `${at}.step_ms`, (n) => n > 0) ?? SYNCHRONY_CHART_DEFAULT.stepMs,
          sample: this.number(t.sample, `${at}.sample`, (n) => Number.isInteger(n) && n >= 2) ?? SYNCHRONY_CHART_DEFAULT.sample,
        };
      }
      case "membrane": {
        this.keys(t, at, [...COMMON, "neurons"]);
        const neurons = this.selectorTable(t.neurons, `${at}.neurons`);
        if (!neurons) this.fail(`${at}: a membrane chart needs neurons`);
        return { ...common, type, neurons };
      }
      case "network3d":
        this.keys(t, at, [...COMMON, "color_by", "shown", "connections", "shape", "neuron_size", "back", "belly", "bend", "bending", "muscles"]);
        return {
          ...common,
          type,
          colorBy: this.choice(t.color_by, `${at}.color_by`, COLOR_BY_CHOICES, "none"),
          shown: this.boolean(t.shown, `${at}.shown`) ?? true,
          connections: this.boolean(t.connections, `${at}.connections`) ?? true,
          shape: this.boolean(t.shape, `${at}.shape`) ?? true,
          neuronSize: this.number(t.neuron_size, `${at}.neuron_size`, (n) => n >= MIN_NEURON_SIZE && n <= MAX_NEURON_SIZE) ?? 1,
          ...opt("body", this.body(t, at)),
          bending: this.boolean(t.bending, `${at}.bending`) ?? true,
          muscles: this.boolean(t.muscles, `${at}.muscles`) ?? true,
        };
      case "overview":
        this.keys(t, at, [...COMMON, "cadence"]);
        return { ...common, type, ...opt("cadence", this.boolean(t.cadence, `${at}.cadence`)) };
      case "body": {
        this.keys(t, at, [...COMMON, "back", "belly", "bend"]);
        return { ...common, type, ...(this.body(t, at) ?? { bend: 1 }) };
      }
      case "weights":
      case "modulators":
        this.keys(t, at, COMMON);
        return { ...common, type };
    }
  }
}

// ----- writing -----

const selectorToml = (s: NeuronSelector): Table => ("names" in s ? { names: s.names } : s.match.mode === "regex" ? { regex: s.match.pattern } : { prefix: s.match.pattern });

const layoutGroupToml = (g: LayoutGroup): Table => ({ name: g.name, ...selectorToml(g.select), ...opt("color", g.color), ...opt("dark_color", g.darkColor) });
const bodyToml = (b: BodySpec): Table => ({
  ...(b.back && b.belly ? { back: selectorToml(b.back), belly: selectorToml(b.belly) } : {}),
  ...(b.bend !== 1 ? { bend: b.bend } : {}),
});
/** A chart's groups: the layout's by name, its own as tables. */
const groupsToml = (groups: GroupSpec[]) => groups.map((g) => (g.shared ? g.name : layoutGroupToml(g)));

/** `noGroups`: what to group by when the groups chosen have all gone (group_by = "regex" needs some). */
function groupingToml(c: Grouping, noGroups: GroupBy): Table {
  const t: Table = { group_by: c.groupBy === "regex" && c.groups.length === 0 ? noGroups : c.groupBy };
  if (c.groups.length) t.groups = groupsToml(c.groups);
  if (c.capture !== undefined) t.capture = c.capture;
  if (c.neurons) t.neurons = selectorToml(c.neurons);
  return t;
}

function chartToml(c: ChartSpec): Table {
  const t: Table = { type: c.type };
  if (c.title !== undefined) t.title = c.title;
  if (c.height !== undefined) t.height = c.height;
  const legend = legendToml(c.legend, c.legendLayout, c.legendPosition);
  if (legend !== undefined) t.legend = legend;
  if (c.bands !== undefined) t.bands = c.bands;
  switch (c.type) {
    case "raster":
      if (c.neurons) t.neurons = selectorToml(c.neurons);
      if (c.maxRows !== MAX_ROWS) t.max_rows = c.maxRows;
      if (c.order !== "index") t.order = c.order;
      break;
    case "rate":
      Object.assign(t, groupingToml(c, "all"));
      t.aggregate = c.aggregate;
      if (c.binMs) t.bin_ms = c.binMs;
      t.y = { min: c.y.min, max: c.y.max, auto: c.y.auto };
      break;
    case "learning":
      if (c.show !== "mean") t.show = c.show;
      if (c.groups.length) t.groups = groupsToml(c.groups);
      if (c.binMs !== LEARNING_DEFAULT.binMs) t.bin_ms = c.binMs;
      if (c.relative) t.relative = true;
      if (c.scaleMax !== LEARNING_DEFAULT.scaleMax) t.scale_max = c.scaleMax;
      break;
    case "synchrony":
      Object.assign(t, groupingToml(c, "population"));
      if (c.binMs !== SYNCHRONY_CHART_DEFAULT.binMs) t.bin_ms = c.binMs;
      if (c.windowMs !== SYNCHRONY_CHART_DEFAULT.windowMs) t.window_ms = c.windowMs;
      if (c.stepMs !== SYNCHRONY_CHART_DEFAULT.stepMs) t.step_ms = c.stepMs;
      if (c.sample !== SYNCHRONY_CHART_DEFAULT.sample) t.sample = c.sample;
      break;
    case "activity":
      if (c.neurons) t.neurons = selectorToml(c.neurons);
      if (c.groups.length) t.groups = groupsToml(c.groups);
      if (c.rowsOf !== ACTIVITY_DEFAULT.rowsOf) t.rows_of = c.rowsOf;
      if (c.order !== "index") t.order = c.order;
      if (c.binMs !== ACTIVITY_DEFAULT.binMs) t.bin_ms = c.binMs;
      if (!c.scaleAuto) t.scale_auto = false;
      if (c.scaleMax !== undefined) t.scale_max = c.scaleMax;
      if (c.colormap !== "magma") t.colormap = c.colormap;
      break;
    case "membrane":
      t.neurons = selectorToml(c.neurons);
      break;
    case "network3d":
      if (c.colorBy !== "none") t.color_by = c.colorBy;
      if (!c.shown) t.shown = false;
      if (!c.connections) t.connections = false;
      if (!c.shape) t.shape = false;
      if (c.neuronSize !== 1) t.neuron_size = c.neuronSize;
      if (c.body) Object.assign(t, bodyToml(c.body));
      if (!c.bending) t.bending = false;
      if (!c.muscles) t.muscles = false;
      break;
    case "overview":
      if (c.cadence !== undefined) t.cadence = c.cadence;
      break;
    case "body":
      Object.assign(t, bodyToml(c));
      break;
  }
  return t;
}

/** A legend as TOML: true or false, or (with a layout or position) a table, `show` only when false. */
function legendToml(show: boolean | undefined, layout?: LegendLayout, position?: LegendPosition): boolean | Table | undefined {
  if (layout === undefined && position === undefined) return show;
  return { ...(show === false ? { show: false } : {}), ...opt("layout", layout), ...opt("position", position) };
}

/** A chart's legend, as shown: whether, how and where (its own settings, else the view's, else row and below). */
export function legendOf(view: Pick<ChartView, "legend" | "legendLayout" | "legendPosition">, chart: Common): { show: boolean; layout: LegendLayout; position: LegendPosition } {
  return {
    show: chart.legend ?? view.legend,
    layout: chart.legendLayout ?? view.legendLayout ?? "row",
    position: chart.legendPosition ?? view.legendPosition ?? "below",
  };
}

/** Writes a view file. */
export function serializeView(v: ChartView): string {
  const toml: Table = { name: v.name };
  if (v.windowMs !== undefined) toml.window_s = v.windowMs / 1000;
  toml.legend = legendToml(v.legend, v.legendLayout, v.legendPosition)!;
  if (v.filter) toml.filter = v.filter.mode === "regex" ? { regex: v.filter.pattern } : { prefix: v.filter.pattern };
  const stream: Table = {};
  if (v.stream.bufferMs !== undefined) stream.buffer_ms = v.stream.bufferMs;
  if (v.stream.updateMs !== undefined) stream.update_ms = v.stream.updateMs;
  if (v.stream.keepMs !== undefined) stream.keep_s = v.stream.keepMs / 1000;
  if (v.stream.cadence !== undefined) stream.cadence = v.stream.cadence;
  if (Object.keys(stream).length) toml.stream = stream;
  if (v.groups?.length) toml.group = v.groups.map(layoutGroupToml);
  if (v.styles.length)
    toml.style = v.styles.map((s) => ({
      ...selectorToml(s.select),
      ...opt("color", s.color),
      ...opt("dark_color", s.darkColor),
      ...opt("width", s.width),
    }));
  toml.chart = v.charts.map(chartToml);
  return stringify(toml) + "\n";
}

// ----- resolving against a network -----

/** Tests a neuron (or series) name against a selector. */
export function selectorTest(s: NeuronSelector): (name: string) => boolean {
  if ("names" in s) {
    const names = new Set(s.names);
    return (name) => names.has(name);
  }
  const compiled = compileMatch(s.match);
  return "error" in compiled ? () => false : compiled.test;
}

/** The neurons a selector picks, in network order (for `names`, in the list's order). */
export function selectNeurons<N extends Pick<Neuron, "name">>(neurons: ListOf<N>, s: NeuronSelector): N[] {
  const test = selectorTest(s);
  const picked = neurons.filter((n) => test(n.name));
  if (!("names" in s)) return picked;
  const byName = new Map(picked.map((n) => [n.name, n]));
  return s.names.map((name) => byName.get(name)).filter((n): n is N => n !== undefined);
}

/** The first `most` neurons whose names pass `test`: in network order, or as sorted by `compare`. */
export function firstOf<N extends Pick<Neuron, "name">>(neurons: ListOf<N>, test: (name: string) => boolean, most: number, compare?: (a: N, b: N) => number): N[] {
  let first: N[] = [];
  if (most <= 0) return first;
  if (!compare) {
    neurons.find((n) => test(n.name) && first.push(n) >= most);
    return first;
  }
  // (Never keeps more than some at once, as a network can have millions.)
  let last: N | null = null;
  const sort = () => {
    first = first.sort(compare).slice(0, most);
    if (first.length === most) last = first[most - 1]!;
  };
  neurons.forEach((n) => {
    if (!test(n.name) || (last && compare(n, last) >= 0)) return;
    first.push(n);
    if (first.length >= 2 * most + 1000) sort();
  });
  sort();
  return first;
}

// (Made once: comparing with a collator is many times faster than `localeCompare`.)
const text = new Intl.Collator();
const numberedText = new Intl.Collator(undefined, { numeric: true });
const compareNames = (a: Pick<Neuron, "name">, b: Pick<Neuron, "name">) => numberedText.compare(a.name, b.name);
const comparePopulations = (a: Pick<Neuron, "population" | "index">, b: Pick<Neuron, "population" | "index">) =>
  (a.population === b.population ? 0 : text.compare(a.population, b.population)) || a.index - b.index;

/** A raster's rows: its neurons (or, with none given, the ones `filter` picks), ordered and capped. */
export function rasterRows<N extends Pick<Neuron, "name" | "index" | "population">>(
  neurons: ListOf<N>,
  chart: Extract<ChartSpec, { type: "raster" }>,
  filter: NeuronMatch,
): N[] {
  const select = chart.neurons ?? { match: filter };
  const compare = chart.order === "name" ? compareNames : chart.order === "population" ? comparePopulations : undefined;
  const pool = "names" in select ? selectNeurons(neurons, select) : neurons;
  return firstOf(pool, selectorTest(select), chart.maxRows, compare);
}

/** A rate chart's groups: each series' name, each group's size, and the groups of every neuron (regex groups may
 *  overlap, so a neuron can be in several): neuron n's are `groups[start[n]]` to `groups[start[n + 1] - 1]`. */
export interface RateGroups {
  names: string[];
  sizes: number[];
  start: Uint32Array;
  groups: Int32Array;
}

/** The groups neuron `n` is in. */
export function groupsOf(g: RateGroups, n: number): number[] {
  if (n < 0 || n + 1 >= g.start.length) return [];
  return Array.from(g.groups.subarray(g.start[n]!, g.start[n + 1]!));
}

/** The series of the whole-network rate (today's chart's). */
export const ALL_SERIES = "rate";

export function rateGroups(neurons: ListOf<Pick<Neuron, "name" | "index" | "population">>, chart: Grouping): RateGroups {
  const members = new Members();
  neurons.forEach((n) => members.reach(n.index));
  const names: string[] = [];
  const index = new Map<string, number>();
  const groupNamed = (name: string) => {
    let g = index.get(name);
    if (g === undefined) {
      g = names.length;
      names.push(name);
      index.set(name, g);
    }
    return g;
  };
  const counted = chart.neurons ? selectorTest(chart.neurons) : () => true;
  const pool = chart.groupBy === "none" && chart.neurons ? selectNeurons(neurons, chart.neurons) : neurons;
  const forEach = (add: (n: Pick<Neuron, "name" | "index" | "population">) => void) => pool.forEach((n) => counted(n.name) && add(n));
  switch (chart.groupBy) {
    case "all": {
      const g = groupNamed(chart.neurons ? "selected" : ALL_SERIES);
      forEach((n) => members.add(n.index, g));
      break;
    }
    case "none":
      forEach((n) => members.add(n.index, groupNamed(n.name)));
      break;
    case "population":
      forEach((n) => members.add(n.index, groupNamed(n.population || n.name)));
      break;
    case "regex": {
      // Groups listed (even if empty), in order; a neuron counts in every group it matches (assemblies overlap).
      const tests = chart.groups.map((g) => ({ g: groupNamed(g.name), test: selectorTest(g.select) }));
      forEach((n) => tests.forEach((t) => t.test(n.name) && members.add(n.index, t.g)));
      break;
    }
    case "capture": {
      const re = new RegExp(chart.capture ?? "", "u");
      forEach((n) => {
        const m = re.exec(n.name);
        if (m) members.add(n.index, groupNamed(m[1] ?? m[0]));
      });
      break;
    }
  }
  return members.pack(names);
}

/** Which neuron is in which group, one after another, to make {@link RateGroups} of. */
class Members {
  private readonly neurons: number[] = [];
  private readonly groups: number[] = [];
  private size = 0;

  /** There is such a neuron (in a group or not). */
  reach(neuron: number) {
    if (neuron >= this.size) this.size = neuron + 1;
  }

  /** The neuron is in this group (an index into the names), after the groups it already is in. */
  add(neuron: number, group: number) {
    this.neurons.push(neuron);
    this.groups.push(group);
  }

  pack(names: string[]): RateGroups {
    const { neurons, size } = this;
    const start = new Uint32Array(size + 1);
    for (const n of neurons) start[n + 1]! += 1;
    for (let n = 0; n < size; n++) start[n + 1]! += start[n]!;
    const next = start.slice(0, size);
    const groups = new Int32Array(neurons.length);
    const sizes = names.map(() => 0);
    neurons.forEach((n, k) => {
      const g = this.groups[k]!;
      groups[next[n]!++] = g;
      sizes[g]! += 1;
    });
    return { names, sizes, start, groups };
  }
}

/**
 * An activity chart's rows, as rate groups (one per row, each cell in one): its groups' cells first (each in the
 * first group it matches, by index), then the rest in its order; `rowsOf` cells to a row, a row never spanning two
 * groups (or, for the rest, two populations). A row is named by its group (or population) and the place of its cells
 * in it, e.g. "A 11–20"; with one cell to a row, by the cell's name.
 */
export function activityRows(neurons: ListOf<Pick<Neuron, "name" | "index" | "population">>, chart: Extract<ChartSpec, { type: "activity" }>): RateGroups {
  const members = new Members();
  neurons.forEach((n) => members.reach(n.index));
  const names: string[] = [];
  const taken = new Set<string>();
  // (Names are the rows' categories, so each must be distinct: a group may share a population's name.)
  const addRow = (name: string) => {
    let unique = name;
    for (let k = 2; taken.has(unique); k++) unique = `${name} (${k})`;
    taken.add(unique);
    names.push(unique);
  };
  const pool = chart.neurons ? selectNeurons(neurons, chart.neurons) : [...neurons];
  pool.sort((a, b) => a.index - b.index);
  const tests = chart.groups.map((g) => selectorTest(g.select));
  const grouped: Array<typeof pool> = chart.groups.map(() => []);
  const rest: typeof pool = [];
  for (const n of pool) {
    const g = tests.findIndex((test) => test(n.name));
    (g < 0 ? rest : grouped[g]!).push(n);
  }
  if (chart.order === "name") rest.sort(compareNames);
  else if (chart.order === "population") rest.sort(comparePopulations);
  const rows = (label: string, cells: typeof pool) => {
    for (let i = 0; i < cells.length; i += chart.rowsOf) {
      const chunk = cells.slice(i, i + chart.rowsOf);
      const row = names.length;
      addRow(chart.rowsOf === 1 ? chunk[0]!.name : chunk.length === 1 ? `${label} ${i + 1}` : `${label} ${i + 1}–${i + chunk.length}`);
      for (const n of chunk) members.add(n.index, row);
    }
  };
  chart.groups.forEach((g, k) => rows(g.name, grouped[k]!));
  // The rest: runs of one population (numbered within it, so a population split by the order keeps counting).
  const counted = new Map<string, number>();
  for (let i = 0; i < rest.length; ) {
    const label = rest[i]!.population || "cells";
    let j = i;
    while (j < rest.length && (rest[j]!.population || "cells") === label) j++;
    const before = counted.get(label) ?? 0;
    const run = rest.slice(i, j);
    for (let k = 0; k < run.length; k += chart.rowsOf) {
      const chunk = run.slice(k, k + chart.rowsOf);
      const from = before + k + 1;
      const row = names.length;
      addRow(chart.rowsOf === 1 ? chunk[0]!.name : chunk.length === 1 ? `${label} ${from}` : `${label} ${from}–${from + chunk.length - 1}`);
      for (const n of chunk) members.add(n.index, row);
    }
    counted.set(label, before + run.length);
    i = j;
  }
  return members.pack(names);
}

/** The simulated time a rate chart's point covers without a `bin_ms` (a 16 ms frame's, at speed ×1). */
const AUTO_BIN_MS = 16;

/**
 * Whether a rate chart's bin is complete: `spanMs` of simulated time gathered, the last `frameMs` of it by the latest
 * frame. Frames come at a wall-clock pace, so the slower the run, the less simulated time each covers: a point per
 * frame would make the same burst a higher peak at ×1/8 than at ×1. Without a bin (`binMs` 0), frames gather until
 * another would take them further from {@link AUTO_BIN_MS} (at ×1 and faster that's every frame).
 */
export const binComplete = (spanMs: number, frameMs: number, binMs: number): boolean =>
  spanMs > 0 && (binMs > 0 ? spanMs >= binMs : spanMs + frameMs / 2 >= AUTO_BIN_MS);

/**
 * Bins spikes into a rate chart's groups. Frames go in (their span, and the neuron of each spike); a point per group
 * comes out whenever a bin's worth of simulated time has gathered (see {@link binComplete}): the mean rate per neuron
 * (Hz), the total (spikes/s), or the number of the group's cells that spiked in the bin.
 */
export class GroupBinner {
  private counts: number[];
  private readonly seen: Uint8Array;
  private touched: number[] = [];
  private start: number | null = null;

  constructor(
    private readonly groups: RateGroups,
    private readonly aggregate: Aggregate,
    private readonly binMs: number,
  ) {
    this.counts = groups.names.map(() => 0);
    this.seen = new Uint8Array(aggregate === "count" ? groups.start.length - 1 : 0);
  }

  /** A frame from `t0Ms` to `t1Ms` with spikes from `neurons`: the bins it completes, as (time, a value per group). */
  add(t0Ms: number, t1Ms: number, neurons: ArrayLike<number>): Array<{ t: number; values: number[] }> {
    if (this.start === null || t0Ms < this.start) this.reset(t0Ms);
    const { start, groups } = this.groups;
    const last = start.length - 1;
    for (let i = 0; i < neurons.length; i++) {
      const n = neurons[i]!;
      if (n < 0 || n >= last || start[n] === start[n + 1]) continue;
      if (this.aggregate === "count") {
        if (this.seen[n]) continue;
        this.seen[n] = 1;
        this.touched.push(n);
      }
      for (let k = start[n]!; k < start[n + 1]!; k++) this.counts[groups[k]!]!++;
    }
    const span = t1Ms - this.start!;
    if (!binComplete(span, t1Ms - t0Ms, this.binMs)) return [];
    const values = this.counts.map((c, g) =>
      this.aggregate === "count" ? c : this.aggregate === "sum" ? (c * 1000) / span : this.groups.sizes[g]! > 0 ? ((c / this.groups.sizes[g]!) * 1000) / span : 0,
    );
    this.reset(t1Ms);
    return [{ t: t1Ms, values }];
  }

  private reset(start: number) {
    this.start = start;
    this.counts = this.counts.map(() => 0);
    for (const n of this.touched) this.seen[n] = 0;
    this.touched = [];
  }
}

// ----- styles -----

/** The style of a series: the first rule matching its name. */
export function styleOf(rules: StyleRule[], name: string, dark: boolean): { color?: string; width?: number } {
  const rule = rules.find((r) => selectorTest(r.select)(name));
  if (!rule) return {};
  return { ...opt("color", (dark && rule.darkColor) || rule.color), ...opt("width", rule.width) };
}

/** stream-charts' styles for these series: each rule's color and width, or the `fallback` colors. */
export function seriesStyles(names: string[], rules: StyleRule[], dark: boolean, fallback: { color: string; highlight: string }): Map<string, SeriesLineStyle> {
  const tests = rules.map((r) => ({ r, test: selectorTest(r.select) }));
  return new Map(
    names.map((name) => {
      const rule = tests.find((t) => t.test(name))?.r;
      const color = (rule && ((dark && rule.darkColor) || rule.color)) || fallback.color;
      const width = rule?.width ?? 1;
      return [name, { ...defaultLineStyle(), color, lineWidth: width, highlightColor: rule?.color ? color : fallback.highlight, highlightWidth: width + 2 }];
    }),
  );
}

// ----- the page's settings, as a view -----

/** What the Run page's own controls set, that a view also says: the window, filter, 3D view and stream settings. */
export interface PageSettings {
  windowMs: number;
  filter: NeuronMatch;
  show3d: boolean;
  /** The 3D view's colors: by type (none), the layout's color rules (style), population, or the network's sets. */
  colorBy: ColorBy;
  /** The 3D view draws the connections. */
  connections: boolean;
  /** The 3D view draws the network's shape. */
  shape: boolean;
  /** The size of its neurons, times the usual. */
  neuronSize: number;
  /** It bends with the body, if the layout gives its muscles. */
  bending: boolean;
  muscles: boolean;
  stream: Required<StreamSettings>;
}

/**
 * `view` with the page's settings in it (what Save layout writes): the window and stream settings always; the filter
 * when the view had one or the page has one; the 3D chart's `shown`, `color_by`, `connections`, `shape` and `neuron_size`. Its charts and styles are the
 * view's.
 */
export function withPageSettings(view: ChartView, page: PageSettings): ChartView {
  const { filter: _filter, ...rest } = view;
  const keepFilter = view.filter !== undefined || page.filter.pattern !== "";
  return {
    ...rest,
    windowMs: page.windowMs,
    ...(keepFilter ? { filter: page.filter } : {}),
    stream: { ...page.stream },
    charts: view.charts.map((c) => (c.type === "network3d" ? { ...c, shown: page.show3d, colorBy: page.colorBy, connections: page.connections, shape: page.shape, neuronSize: page.neuronSize, bending: page.bending, muscles: page.muscles } : c)),
  };
}

// ----- for editors -----

/** A new chart of a type, with that type's defaults (as a file giving only `type` reads). A membrane chart needs
 *  neurons: it starts with none listed. */
export function newChart(type: ChartType): ChartSpec {
  switch (type) {
    case "raster":
      return { type, neurons: null, maxRows: MAX_ROWS, order: "index" };
    case "rate":
      return { type, groupBy: "all", groups: [], aggregate: "mean", binMs: 0, y: { ...Y_DEFAULT } };
    case "synchrony":
      return { type, groupBy: "population", groups: [], ...SYNCHRONY_CHART_DEFAULT };
    case "learning":
      return { type, show: "mean", groups: [], relative: false, ...LEARNING_DEFAULT };
    case "activity":
      return { type, groups: [], rowsOf: ACTIVITY_DEFAULT.rowsOf, order: "index", binMs: ACTIVITY_DEFAULT.binMs, scaleAuto: true, colormap: "magma" };
    case "membrane":
      return { type, neurons: { names: [] } };
    case "body":
      return { type, bend: 1 };
    case "network3d":
      return { type, colorBy: "none", shown: true, connections: true, shape: true, neuronSize: 1, bending: true, muscles: true };
    case "weights":
    case "modulators":
    case "overview":
      return { type };
  }
}

/**
 * Where a view error is: parseView's messages are `<file>: <path> …` (e.g. `a.view.toml: chart[2].groups[1].regex:
 * not a regular expression`), so an editor can put the message by its field. `path` is null when the message names
 * none (a TOML syntax error, say).
 */
export function viewErrorPath(message: string, file?: string): { path: string | null; message: string } {
  const rest = file && message.startsWith(`${file}: `) ? message.slice(file.length + 2) : message.replace(/^[^:\s]+\.view\.toml: |^view: /, "");
  const m = /^((?:[a-z_]+(?:\[\d+\])?)(?:\.[a-z_]+(?:\[\d+\])?)*)(?::\s*|\s+)(.*)$/s.exec(rest);
  if (!m || !/[[.]|^(name|window_s|legend|filter|stream|group|style|chart)$/.test(m[1]!)) return { path: null, message: rest };
  return { path: m[1]!, message: m[2]! };
}

/** A selector in a few words: "starts with exc-", "/^inh/", "exc-0, exc-1" or "12 names". */
export function describeSelector(s: NeuronSelector): string {
  if ("names" in s) return s.names.length === 0 ? "no names" : s.names.length <= 3 ? s.names.join(", ") : `${s.names.length} names`;
  return s.match.mode === "regex" ? `/${s.match.pattern}/` : s.match.pattern ? `starts with ${s.match.pattern}` : "every neuron";
}
