// Help for editing a view file (`*.view.toml`) as text, for the layout editor's Text tab: what each key means, what
// may be typed where the cursor is (keys of the table it's in, a key's allowed values, the network's names in a
// selector), and where in the text an error's key path is (parseView names keys, not lines). Pure functions over
// the text; the Monaco hook-up is language/viewLanguage.ts.

import { AGGREGATE_CHOICES, CHART_TYPES, COLOR_BY_CHOICES, COLORMAP_CHOICES, GROUP_BY_CHOICES, LEARNING_SHOW_CHOICES, LEGEND_LAYOUT_CHOICES, LEGEND_POSITION_CHOICES, RASTER_ORDER_CHOICES } from "./chartView";

/** How many of the network's names are offered at most. */
export const COMPLETED_NAMES = 500;

/** Which table a key belongs to: its meaning there. */
type Docs = Record<string, string>;

const SELECTOR: Docs = {
  prefix: "Names starting with this text (`\"\"` picks every name).",
  regex: "Names matching this regular expression, anywhere in the name unless `^` and `$` anchor it.",
  names: "Exactly these names, as a list.",
};

const LEGEND_TABLE = "`true`, `false`, or a table `{ show, layout, position }`, where a table without `show` means shown";

const COMMON: Docs = {
  type: `The chart: ${CHART_TYPES.map((t) => `\`${t}\``).join(", ")}. Required.`,
  title: "The chart's title (default: its usual one).",
  height: "Height in px, at least 40 (default: its usual one).",
  legend: `This chart's legend: ${LEGEND_TABLE}. What it leaves out is the layout's \`legend\`.`,
  bands: "Shade the input sources' on-times (or the trials) behind the time axis (`raster`, `rate`, `activity`, `synchrony`, `learning`, `membrane`).",
};

/** Each table's keys and what they mean. Chart keys depend on the chart's type. */
export const KEYS: Record<string, Docs> = {
  "": {
    name: "The layout's name.",
    window_s: "The time window of the time charts, in s (default: the page's own).",
    legend: `The charts' legends: ${LEGEND_TABLE}. Default false. A chart's own \`legend\` overrides it.`,
    filter: "The Run page's \"Show neurons\" filter to start with: `{ prefix = \"…\" }` or `{ regex = \"…\" }`.",
  },
  stream: {
    buffer_ms: "How long a chart gathers data before drawing it, in wall-clock ms.",
    update_ms: "How often the engine sends the charts' data, in wall-clock ms; at least 16.",
    keep_s: "How much simulated time the charts keep, in s.",
    cadence: "Move the time axes every display frame, so charts scroll smoothly between updates.",
  },
  group: {
    name: "The group's name, each used once: charts list the group by it (`groups = [\"A\"]`), and it names the group's line.",
    ...SELECTOR,
    color: "The group's color in every chart: its lines, and its neurons in the raster and the 3D view. `[[style]]` rules go first.",
    dark_color: "The color in the dark theme (default: `color`).",
  },
  style: {
    ...SELECTOR,
    color: "The color: `#rgb`, `#rrggbb`, `#rrggbbaa`, or a word such as `red`.",
    dark_color: "The color in the dark theme (default: `color`).",
    width: "Line width in px (rate and membrane lines).",
  },
  "chart.raster": {
    ...COMMON,
    neurons: "Which neurons are rows: a selector (default: the page's \"Show neurons\" filter).",
    max_rows: "At most this many rows (default 300).",
    order: `Row order: ${RASTER_ORDER_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`index\`, network order).`,
  },
  "chart.rate": {
    ...COMMON,
    group_by: `How neurons are grouped into lines: ${GROUP_BY_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`all\`).`,
    groups: "With `group_by = \"regex\"`: the groups, each the name of a `[[group]]`, or `{ name = \"A\", prefix | regex | names = … }` for one of this chart's own. Groups may overlap.",
    capture: "With `group_by = \"capture\"`: a regular expression; each distinct value of its first `(…)` is a line.",
    neurons: "Only these neurons count (with `group_by = \"none\"`: one line each).",
    aggregate: `Each point: ${AGGREGATE_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`mean\`, Hz per neuron).`,
    bin_ms: "The bin length in simulated ms; 0 picks about 16 ms (longer when the run is faster than ×1).",
    y: "The y axis: `{ min = …, max = …, auto = true }`.",
  },
  "chart.learning": {
    ...COMMON,
    show: `What it shows: ${LEARNING_SHOW_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`mean\`): each class's mean weight, its potentiation and depression per synapse per s, or each block's log₂ change from its start.`,
    groups: "Groups (e.g. assemblies), each the name of a `[[group]]` or `{ name = \"A\", prefix | regex | names = … }`; a cell goes in the first it matches. Without groups, classes are population pairs.",
    bin_ms: "The bin, in simulated ms (default 500).",
    relative: "With `show = \"mean\"`: each class's mean over its starting mean (default false).",
    scale_max: "With `show = \"matrix\"`: the colors span ± this log₂ change (default 2, ×4).",
  },
  "chart.synchrony": {
    ...COMMON,
    group_by: `How neurons are grouped into lines, as a rate chart's: ${GROUP_BY_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`population\`).`,
    groups: "With `group_by = \"regex\"`: the groups, each the name of a `[[group]]`, or `{ name = \"A\", prefix | regex | names = … }` for one of this chart's own. Groups may overlap.",
    capture: "With `group_by = \"capture\"`: a regular expression; each distinct value of its first `(…)` is a line.",
    neurons: "Only these neurons count (with `group_by = \"none\"`: one line each).",
    window_ms: "The window χ is measured over, in simulated ms (default 1000); at least two bins.",
    step_ms: "The time between points, in simulated ms (default 250).",
    bin_ms: "The bin spikes are counted in, in ms (default 5): the time scale of \"together\".",
    sample: "At most this many cells of each group, spread evenly over it (default 300).",
  },
  "chart.activity": {
    ...COMMON,
    neurons: "Which cells: a selector (default: every neuron).",
    groups: "Groups shown first, in order, each the name of a `[[group]]` or `{ name = \"A\", prefix | regex | names = … }`; a cell goes in the first group it matches.",
    rows_of: "Cells per row (default 10).",
    order: `The order of the cells in no group: ${RASTER_ORDER_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`index\`).`,
    bin_ms: "Each cell's time bin, in simulated ms (default 50).",
    scale_auto: "Whether the top of the colors follows the data (default `true`); `false` keeps it at `scale_max`.",
    scale_max: "The rate (Hz) at the top of the colors when `scale_auto` is `false`.",
    colormap: `The colors, low to high: ${COLORMAP_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`magma\`).`,
  },
  "chart.membrane": { ...COMMON, neurons: "Whose membrane potentials to draw, a line each. Required." },
  "chart.weights": { ...COMMON },
  "chart.modulators": { ...COMMON },
  "chart.network3d": {
    ...COMMON,
    color_by:
      "How neurons are colored, and the 3D view's Color choice to start with: `none` (Type: excitatory and inhibitory in their own colors, the default), `style` (Layout: the color rules, the first that matches, others gray; inhibitory neurons as rings) `population` (a color per population; inhibitory as rings) or `set` (a color per set in the network file, each neuron's smallest; those in none gray; inhibitory as rings).",
    shown: "Whether the 3D view starts shown (default true).",
    connections: "Whether the 3D view starts with lines for the connections (default true). Without them, a hovered neuron's are still drawn.",
    shape: "Whether the 3D view starts with the network's shape drawn around it, if the network file gives one (default true).",
    neuron_size: "How large the 3D view draws the neurons to start with, times their usual size: 0.25 to 16 (default 1).",
    back: "To bend with other muscles than those of the network file's `body`: the ones along the back, a selector. Needs `belly` too.",
    belly: "The muscles along its belly: a selector.",
    bend: "How strongly the body bends, times the usual (default 1).",
    bending: "Whether the 3D view starts bending with the body, if there is one: the network file's, or by `back` and `belly` (default true).",
    muscles: "Whether the 3D view starts with the body's muscles drawn, if there is one: strips that get stronger in color, shorter and thicker as they pull (default true).",
  },
  "chart.overview": {
    ...COMMON,
    cadence: "Whether the overview scrolls smoothly between updates while it shows the time window (default: as the other charts, `[stream]`'s `cadence`).",
  },
  "chart.body": {
    ...COMMON,
    back: "The muscles along the body's back: a selector. Needs `belly` too. Left out: the muscles of the network file's `body`.",
    belly: "The muscles along its belly: a selector. With `back`.",
    bend: "How strongly the body bends, times the usual (default 1).",
  },
  "chart.groups": {
    name: "The group's name: its line's name, in the legend and for color rules.",
    ...SELECTOR,
    color: "Its line's color, in this chart only (default: as the color rules say).",
    dark_color: "The color in the dark theme (default: `color`).",
  },
  selector: SELECTOR,
  legend: {
    show: "Whether the legend is shown (default true, in a table).",
    layout: `Its entries ${LEGEND_LAYOUT_CHOICES.map((c) => `\`${c}\``).join(" or ")}: side by side, or one under another (default \`row\`).`,
    position: `Where it goes: ${LEGEND_POSITION_CHOICES.map((c) => `\`${c}\``).join(", ")} (default \`below\`). \`right\` narrows the chart; the corners draw it over the plot.`,
  },
  "chart.y": { min: "The axis's lower end (default −1).", max: "Its upper end (default the larger of 10 and min + 10).", auto: "Scale the axis to the data (default true)." },
};

/** The tables a view file has, for `[…]` and `[[…]]` headers. */
const HEADERS = ["[stream]", "[[group]]", "[[style]]", "[[chart]]", "[[chart.groups]]", "[chart.neurons]", "[chart.back]", "[chart.belly]", "[chart.y]"];

/** Allowed values of a key, by key. */
const VALUES: Record<string, readonly string[]> = {
  type: CHART_TYPES,
  group_by: GROUP_BY_CHOICES,
  aggregate: AGGREGATE_CHOICES,
  order: RASTER_ORDER_CHOICES,
  color_by: COLOR_BY_CHOICES,
  colormap: COLORMAP_CHOICES,
  show: LEARNING_SHOW_CHOICES,
  layout: LEGEND_LAYOUT_CHOICES,
  position: LEGEND_POSITION_CHOICES,
};
const BOOLEANS = new Set(["legend", "bands", "cadence", "shown", "connections", "shape", "bending", "muscles", "auto", "show", "relative", "scale_auto"]);
const SELECTOR_KEYS = new Set(["prefix", "regex", "names"]);

export interface Completion {
  label: string;
  /** What's inserted. */
  insert: string;
  kind: "key" | "value" | "name" | "table";
  /** Its meaning, as markdown. */
  doc?: string;
}

/** The names of the layout's groups, as written: each `[[group]]` table's `name`. */
function layoutGroupNames(lines: string[]): string[] {
  return lines.flatMap((l, i) => {
    const m = /^\s*name\s*=\s*"([^"]+)"/.exec(l);
    return m && tableAt(lines, i).table === "group" ? [m[1]!] : [];
  });
}

/** The table the line is in: the last header above it ("" for the top), and for a chart, its type. */
export function tableAt(lines: string[], line: number): { table: string; chartType: string | null } {
  let table = "";
  let at = -1;
  for (let i = line; i >= 0; i--) {
    const m = /^\s*\[\[?\s*([a-z_.]+)\s*\]\]?/.exec(lines[i] ?? "");
    if (m) {
      table = m[1]!;
      at = i;
      break;
    }
  }
  if (!table.startsWith("chart")) return { table, chartType: null };
  // The chart's type: from its [[chart]] header down to the next [[chart]].
  let start = at;
  while (start >= 0 && !/^\s*\[\[\s*chart\s*\]\]/.test(lines[start] ?? "")) start--;
  for (let i = start + 1; i < lines.length && !/^\s*\[\[\s*chart\s*\]\]/.test(lines[i] ?? ""); i++) {
    const m = /^\s*type\s*=\s*"([a-z0-9]+)"/.exec(lines[i] ?? "");
    if (m) return { table, chartType: m[1]! };
  }
  return { table, chartType: null };
}

/** The keys' docs for a table (a chart's depend on its type; with no type yet, every chart key). */
function docsFor(table: string, chartType: string | null): Docs {
  if (table === "chart") {
    if (chartType && KEYS[`chart.${chartType}`]) return KEYS[`chart.${chartType}`]!;
    return Object.assign({}, ...CHART_TYPES.map((t) => KEYS[`chart.${t}`]));
  }
  if (table === "chart.neurons" || table === "chart.back" || table === "chart.belly") return KEYS.selector!;
  if (table === "legend" || table === "chart.legend") return KEYS.legend!;
  return KEYS[table] ?? {};
}

/** The inline table the cursor is in (`neurons = { |`), by its key; `"group"` for a `{` in a groups list. */
function inlineTable(lines: string[], line: number, before: string): string | null {
  const open = before.lastIndexOf("{");
  if (open < 0 || before.lastIndexOf("}") > open) return null;
  const key = /([a-z_]+)\s*=\s*$/.exec(before.slice(0, open));
  if (key) return key[1]!;
  // `{` on its own: a group in a `groups = [` list above.
  for (let i = line; i >= 0; i--) {
    if (/groups\s*=\s*\[/.test(lines[i] ?? "")) return "group";
    if (/\]\s*$/.test(lines[i] ?? "") && i < line) return null;
  }
  return null;
}

/**
 * What may be typed at a position (0-based line, column), and the word being typed: a table's keys, a key's
 * allowed values, or, inside a selector's string, the network's names and populations.
 */
export function completionsAt(text: string, line: number, column: number, names: { neurons: string[]; populations: string[] } = { neurons: [], populations: [] }): Completion[] {
  const lines = text.split("\n");
  const before = (lines[line] ?? "").slice(0, column);
  if (/^\s*\[/.test(before)) return HEADERS.map((h) => ({ label: h, insert: h.replace(/^\s*\[+/, ""), kind: "table" }));
  if (before.includes("#")) return [];

  // Typing a value: after a key's `=`, and not past it (a `,` ends it, except inside a list).
  const value = /([a-z_]+)\s*=\s*(\[?\s*(?:"[^"]*",\s*)*)?"?([^"={]*)$/.exec(before);
  const tail = before.slice(before.lastIndexOf("=") + 1);
  if (value && before.lastIndexOf("=") > before.lastIndexOf("{") && (!tail.includes(",") || tail.trim().startsWith("["))) {
    const key = value[1]!;
    const quoted = /"[^"]*$/.test(before);
    // (`show` is a learning chart's choice, but in a legend's inline table, true or false.)
    const legendShow = key === "show" && (before.lastIndexOf("{") > before.lastIndexOf("}") || tableAt(lines, line).table === "legend");
    if (VALUES[key] && !legendShow) return VALUES[key]!.map((v) => ({ label: v, insert: quoted ? v : `"${v}"`, kind: "value" }));
    if (BOOLEANS.has(key)) return quoted ? [] : ["true", "false"].map((v) => ({ label: v, insert: v, kind: "value" }));
    // A chart's groups: the layout's, by name.
    if (key === "groups") return layoutGroupNames(lines).map((n) => ({ label: n, insert: quoted ? n : `"${n}"`, kind: "name", doc: "One of the layout's groups" }));
    if (SELECTOR_KEYS.has(key) && quoted) {
      if (key === "prefix") return [...names.populations.map((p) => ({ label: `${p}-`, insert: `${p}-`, kind: "name" as const, doc: `Population ${p}` }))];
      if (key === "names") return names.neurons.slice(0, COMPLETED_NAMES).map((n) => ({ label: n, insert: n, kind: "name" }));
      return names.populations.map((p) => ({ label: `^${p}-`, insert: `^${p}-`, kind: "name" as const, doc: `Population ${p}` }));
    }
    return [];
  }

  const inline = inlineTable(lines, line, before);
  const docs =
    inline === "group" ? KEYS["chart.groups"]! : inline === "y" ? KEYS["chart.y"]! : inline === "legend" ? KEYS.legend! : inline !== null ? KEYS.selector! : (() => {
      const { table, chartType } = tableAt(lines, line);
      return docsFor(table, chartType);
    })();
  return Object.entries(docs).map(([key, doc]) => ({ label: key, insert: inline !== null ? `${key} = ` : `${key} = `, kind: "key", doc }));
}

/** What a key means where it is (for hover help), or null. */
export function keyDoc(text: string, line: number, key: string): string | null {
  const lines = text.split("\n");
  const before = (lines[line] ?? "").slice(0, (lines[line] ?? "").indexOf(key));
  const inline = inlineTable(lines, line, before);
  if (inline === "group") return KEYS["chart.groups"]![key] ?? null;
  if (inline === "y") return KEYS["chart.y"]![key] ?? null;
  if (inline === "legend") return KEYS.legend![key] ?? null;
  if (inline !== null) return KEYS.selector![key] ?? null;
  const { table, chartType } = tableAt(lines, line);
  return docsFor(table, chartType)[key] ?? KEYS[""]![key] ?? null;
}

/**
 * The line (0-based) an error's key path points at: `chart[3].groups[2].regex` → the third `[[chart]]`, its second
 * group (a `[[chart.groups]]` table or a `{ … }` in its `groups` list), and the `regex` key there. As close as the
 * text allows: the table's header when the key isn't written. A TOML syntax error's own line wins.
 */
export function lineOfError(text: string, path: string | null, message: string): number {
  const syntax = /line (\d+)/i.exec(message);
  if (syntax) return Math.max(0, Number(syntax[1]) - 1);
  if (!path) return 0;
  const lines = text.split("\n");
  let from = 0;
  let to = lines.length;
  let at = 0;
  for (const part of path.split(".")) {
    const m = /^([a-z_]+)(?:\[(\d+)\])?$/.exec(part);
    if (!m) break;
    const [, key, index] = m as unknown as [string, string, string | undefined];
    if (index !== undefined) {
      // Paths count from 1: chart[1] is the first chart.
      const n = Number(index) - 1;
      // `[[key]]` tables (or `[[parent.key]]`), else the n-th `{` after `key = [`.
      const header = new RegExp(`^\\s*\\[\\[\\s*(?:[a-z_]+\\.)?${key}\\s*\\]\\]`);
      const tables = range(from, to).filter((i) => header.test(lines[i]!));
      if (tables.length > n) {
        at = tables[n]!;
        from = at + 1;
        to = range(from, to).find((i) => /^\s*\[/.test(lines[i]!) && !new RegExp(`^\\s*\\[\\[?\\s*${key}\\.`).test(lines[i]!)) ?? to;
        continue;
      }
      const list = range(from, to).find((i) => new RegExp(`^\\s*${key}\\s*=\\s*\\[`).test(lines[i]!));
      if (list === undefined) return at;
      const items = range(list, to).filter((i) => lines[i]!.slice(i === list ? lines[i]!.indexOf("[") : 0).includes("{"));
      at = items[n] ?? list;
      from = at;
      to = at + 1;
      continue;
    }
    const header = new RegExp(`^\\s*\\[\\s*(?:[a-z_]+\\.)?${key}\\s*\\]`);
    const table = range(from, to).find((i) => header.test(lines[i]!));
    if (table !== undefined) {
      at = table;
      from = at + 1;
      to = range(from, to).find((i) => /^\s*\[/.test(lines[i]!)) ?? to;
      continue;
    }
    const own = range(from, to).find((i) => new RegExp(`(^|[{,\\s])${key}\\s*=`).test(lines[i]!) && !/^\s*\[/.test(lines[i]!));
    if (own !== undefined) at = own;
    break;
  }
  return at;
}

const range = (from: number, to: number) => Array.from({ length: Math.max(0, to - from) }, (_, i) => from + i);
