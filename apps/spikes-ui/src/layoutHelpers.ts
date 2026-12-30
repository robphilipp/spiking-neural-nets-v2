// Help for building chart layouts (the layout editor): what a selector picks in this network, the network's name
// families (engram-L-0..7, exc-0..999), regular expressions for picked names and ranges, how rate groups overlap,
// colors from a palette, and warnings about a layout. Pure functions over the network's neuron names; the format
// itself is chartView.ts's.

import { BENDS_UP_TO } from "./body";
import { type ListOf, type Neuron, populationsOf } from "@spikes/client";
import { isSafeRegex } from "stream-charts";
import { type ChartSpec, type ChartView, type GroupSpec, type NeuronSelector, type StyleRule, selectNeurons, selectorTest } from "./chartView";
import { compileMatch } from "./neuronMatch";

export type Neurons = ListOf<Pick<Neuron, "name" | "index" | "population">>;

// ----- what a selector picks -----

export interface SelectorSummary {
  /** How many neurons it picks. */
  count: number;
  /** The first few names, in network order. */
  sample: string[];
  /** Why it picks nothing useful: an invalid or slow regular expression. */
  error?: string;
}

/** What a selector picks in this network: its count and first few names (`12 neurons: inh-0, inh-1, …`). */
export function summarize(neurons: Neurons, select: NeuronSelector, sample = 4): SelectorSummary {
  if ("match" in select) {
    const compiled = compileMatch(select.match);
    if ("error" in compiled) return { count: 0, sample: [], error: compiled.error };
    if (select.match.mode === "regex" && select.match.pattern && !isSafeRegex(select.match.pattern)) {
      return { count: 0, sample: [], error: "this regular expression could take exponential time on some names; simplify it" };
    }
  }
  if ("names" in select) {
    const picked = selectNeurons(neurons, select);
    return { count: picked.length, sample: picked.slice(0, sample).map((n) => n.name) };
  }
  const summary: SelectorSummary = { count: 0, sample: [] };
  const test = selectorTest(select);
  neurons.forEach((n) => {
    if (!test(n.name)) return;
    summary.count++;
    if (summary.sample.length < sample) summary.sample.push(n.name);
  });
  return summary;
}

/** A summary as one line: "12 neurons: inh-0, inh-1, inh-2, inh-3, …", "no neurons", or the error. */
export function describeSummary(s: SelectorSummary): string {
  if (s.error) return s.error;
  if (s.count === 0) return "no neurons";
  const names = s.sample.join(", ") + (s.count > s.sample.length ? ", …" : "");
  return `${s.count.toLocaleString()} ${s.count === 1 ? "neuron" : "neurons"}: ${names}`;
}

// ----- regular expressions -----

export function escapeRegex(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&");
}

/**
 * A regular expression (without anchors) matching exactly the whole numbers `from` … `to`, written without leading
 * zeros: `range(0, 79)` → `[0-9]|[1-7][0-9]`, `range(140, 219)` → `1[4-9][0-9]|2[01][0-9]`.
 */
export function numberRange(from: number, to: number): string {
  if (!Number.isInteger(from) || !Number.isInteger(to) || from < 0 || to < from) throw new Error(`not a range: ${from}..${to}`);
  const parts: string[] = [];
  // Split into spans of equal digit count, then each span into blocks that share a prefix and end in full digits.
  for (let digits = String(from).length; digits <= String(to).length; digits++) {
    const lo = Math.max(from, digits === 1 ? 0 : 10 ** (digits - 1));
    const hi = Math.min(to, 10 ** digits - 1);
    if (lo <= hi) parts.push(...sameLength(String(lo), String(hi)));
  }
  return parts.join("|");
}

/** Patterns for lo … hi, both with the same number of digits. */
function sameLength(lo: string, hi: string): string[] {
  if (lo === hi) return [lo];
  if (lo.length === 1) return [digitClass(lo, hi)];
  // Shared leading digits.
  let i = 0;
  while (lo[i] === hi[i]) i++;
  if (i > 0) return sameLength(lo.slice(i), hi.slice(i)).map((p) => lo.slice(0, i) + p);
  const rest = lo.length - 1;
  const allZero = /^0*$/.test(lo.slice(1));
  const allNine = /^9*$/.test(hi.slice(1));
  const full = "[0-9]".repeat(rest);
  if (allZero && allNine) return [digitClass(lo[0]!, hi[0]!) + full];
  const out: string[] = [];
  let first = Number(lo[0]);
  let last = Number(hi[0]);
  if (!allZero) {
    out.push(...sameLength(lo.slice(1), "9".repeat(rest)).map((p) => lo[0] + p));
    first++;
  }
  const lastPart: string[] = [];
  if (!allNine) {
    lastPart.push(...sameLength("0".repeat(rest), hi.slice(1)).map((p) => hi[0] + p));
    last--;
  }
  if (first <= last) out.push(digitClass(String(first), String(last)) + full);
  return [...out, ...lastPart];
}

function digitClass(a: string, b: string): string {
  if (a === b) return a;
  return Number(b) - Number(a) === 1 ? `[${a}${b}]` : `[${a}-${b}]`;
}

/** A regular expression for `stem` followed by a number in from … to: `^exc-([0-9]|[1-7][0-9])$`. */
export function rangeRegex(stem: string, from: number, to: number): string {
  const r = numberRange(from, to);
  return `^${escapeRegex(stem)}${r.includes("|") ? `(${r})` : r}$`;
}

/** Exactly these names, as one regular expression: `^(A|B|C)$`. */
export function namesRegex(names: string[]): string {
  return names.length === 1 ? `^${escapeRegex(names[0]!)}$` : `^(${names.map(escapeRegex).join("|")})$`;
}

/** A population's neurons (named `<population>-<index>`), and nothing else: not `engram-L-0` for `engram`. */
export function populationSelector(population: string): NeuronSelector {
  return { match: { mode: "regex", pattern: `^${escapeRegex(population)}-[0-9]+$` } };
}

/**
 * One style rule for a rate group's line and its neurons in the raster and 3D view: a regular expression matching
 * the group's name or any name the group's selector picks.
 */
export function groupStyleRule(group: GroupSpec, color: string, darkColor?: string): StyleRule {
  const own = `^${escapeRegex(group.name)}$`;
  const s = group.select;
  const members =
    "names" in s ? namesRegex(s.names) : s.match.mode === "prefix" ? `^${escapeRegex(s.match.pattern)}` : s.match.pattern;
  return { select: { match: { mode: "regex", pattern: `${own}|${members}` } }, color, ...(darkColor === undefined ? {} : { darkColor }) };
}

// ----- name families -----

/** Numbered names sharing a stem: `exc-0` … `exc-999`. */
export interface Family {
  stem: string;
  from: number;
  to: number;
  count: number;
  /** Network index of its first member, for ordering. */
  first: number;
}

/** A set of families that differ in one part: `engram-L-`, `engram-T-`, … → parent `engram-`, members L, T, …. */
export interface FamilySet {
  parent: string;
  members: { name: string; family: Family }[];
}

/** The network's numbered name families (at least two names each), in network order. */
export function nameFamilies(neurons: Neurons): Family[] {
  let families = familiesKnown.get(neurons);
  if (!families) familiesKnown.set(neurons, (families = findFamilies(neurons)));
  return families;
}

/** (Several fields of the layout editor want them.) */
const familiesKnown = new WeakMap<object, Family[]>();

function findFamilies(neurons: Neurons): Family[] {
  const byStem = new Map<string, Family>();
  for (const n of neurons) {
    const m = /^(.*\D)(\d+)$/.exec(n.name);
    if (!m) continue;
    const [, stem, digits] = m as unknown as [string, string, string];
    if (digits.length > 1 && digits.startsWith("0")) continue;
    const k = Number(digits);
    const f = byStem.get(stem);
    if (f) {
      f.from = Math.min(f.from, k);
      f.to = Math.max(f.to, k);
      f.count++;
    } else byStem.set(stem, { stem, from: k, to: k, count: 1, first: n.index });
  }
  return [...byStem.values()].filter((f) => f.count >= 2).sort((a, b) => a.first - b.first);
}

/** Families that differ only in their last part before the number (`engram-L-`, `engram-T-`), two or more each. */
export function familySets(families: Family[]): FamilySet[] {
  const byParent = new Map<string, FamilySet>();
  for (const family of families) {
    const m = /^(.*[-_.])([^-_.]+)[-_.]$/.exec(family.stem);
    if (!m) continue;
    const [, parent, name] = m as unknown as [string, string, string];
    const set = byParent.get(parent) ?? { parent, members: [] };
    set.members.push({ name, family });
    byParent.set(parent, set);
  }
  return [...byParent.values()].filter((s) => s.members.length >= 2);
}

/** A family's selector: its numbers from first to last, exactly (not, say, `exc-10` for `exc-1`'s family). */
export function familySelector(f: Family): NeuronSelector {
  return { match: { mode: "regex", pattern: rangeRegex(f.stem, f.from, f.to) } };
}

// ----- groups -----

export interface GroupCheck {
  sizes: number[];
  /** Pairs of groups sharing neurons, with how many. */
  overlaps: { a: string; b: string; shared: number }[];
  /** Groups that pick no neuron. */
  empty: string[];
}

/** Each group's size, which groups share neurons, and which are empty. */
export function checkGroups(neurons: Neurons, groups: GroupSpec[]): GroupCheck {
  const members = groups.map((g) => new Set(selectNeurons(neurons, g.select).map((n) => n.index)));
  const overlaps: GroupCheck["overlaps"] = [];
  for (let i = 0; i < groups.length; i++) {
    for (let j = i + 1; j < groups.length; j++) {
      let shared = 0;
      for (const n of members[i]!) if (members[j]!.has(n)) shared++;
      if (shared > 0) overlaps.push({ a: groups[i]!.name, b: groups[j]!.name, shared });
    }
  }
  return { sizes: members.map((m) => m.size), overlaps, empty: groups.filter((_, i) => members[i]!.size === 0).map((g) => g.name) };
}

// ----- colors -----

/** A categorical palette (Tableau 10), distinguishable in both themes. */
export const PALETTE = ["#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd", "#8c564b", "#e377c2", "#7f7f7f", "#bcbd22", "#17becf"];

/** The palette's color for the i-th series, cycling. */
export const paletteColor = (i: number) => PALETTE[i % PALETTE.length]!;

/** The next `n` palette colors not in `used` (cycling through the palette once they've all been used). */
export function freshColors(used: Iterable<string | undefined>, n: number): string[] {
  const taken = new Set([...used].filter(Boolean).map((c) => c!.toLowerCase()));
  const free = PALETTE.filter((c) => !taken.has(c));
  return Array.from({ length: n }, (_, i) => (i < free.length ? free[i]! : paletteColor(i - free.length)));
}

/**
 * A lighter color for the dark theme: mixes a `#rrggbb` color 35% toward white. Other forms come back unchanged
 * (the dark theme then uses the color as it is).
 */
export function darkVariant(color: string): string {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color);
  if (!m) return color;
  return `#${m
    .slice(1, 4)
    .map((h) => Math.round(parseInt(h!, 16) + (255 - parseInt(h!, 16)) * 0.35).toString(16).padStart(2, "0"))
    .join("")}`;
}

// ----- warnings -----

export interface LayoutWarning {
  /** The chart it's about (index in the view's charts), or null for the whole layout. */
  chart: number | null;
  /** About the layout's groups (`chart` null), rather than its color rules. */
  groups?: true;
  message: string;
}

/** Networks above this many neurons may be sent as per-region counts, which grouped rates can't use. */
export const LARGE_NETWORK = 100_000;

/** What might surprise in a layout, for this network: rows cut off, empty groups, rates that will show nothing. */
export function layoutWarnings(view: ChartView, neurons: Neurons, filterRows?: number): LayoutWarning[] {
  const out: LayoutWarning[] = [];
  view.charts.forEach((c: ChartSpec, i) => {
    if (c.type === "raster") {
      const total = c.neurons ? summarize(neurons, c.neurons).count : (filterRows ?? neurons.length);
      if (total > c.maxRows) {
        out.push({ chart: i, message: `picks ${total.toLocaleString()} neurons but shows at most ${c.maxRows} rows: only the first ${c.maxRows} are drawn` });
      }
      if (c.neurons && total === 0) out.push({ chart: i, message: "picks no neurons" });
    }
    if ((c.type === "rate" || c.type === "synchrony") && c.groupBy === "regex" && c.groups.length === 0) {
      out.push({ chart: i, message: `has no groups, so it draws nothing: choose some (saved like this, it has ${c.type === "rate" ? "one line for all" : "a line per population"})` });
    }
    if (c.type === "rate") {
      if (c.groupBy === "regex") for (const name of checkGroups(neurons, c.groups.filter((g) => !g.shared)).empty) out.push({ chart: i, message: `group ${name} picks no neurons` });
      const wholeNetwork = c.groupBy === "all" && !c.neurons && c.aggregate === "mean" && c.binMs === 0;
      if (!wholeNetwork && neurons.length > LARGE_NETWORK) {
        out.push({ chart: i, message: `this network is large: if the engine sends only per-region spike counts, this rate chart gets no points (a whole-network mean rate always works)` });
      }
    }
    if (c.type === "membrane" && summarize(neurons, c.neurons).count === 0) out.push({ chart: i, message: "picks no neurons" });
    const body = c.type === "body" ? c : c.type === "network3d" ? c.body : undefined;
    if (body) for (const side of ["back", "belly"] as const) if (body[side] && summarize(neurons, body[side]).count === 0) out.push({ chart: i, message: `its ${side} picks no neurons` });
    if (c.type === "network3d" && c.body && neurons.length > BENDS_UP_TO) out.push({ chart: i, message: `this network is too large to bend (more than ${BENDS_UP_TO.toLocaleString()} neurons)` });
    if (c.type === "membrane" && summarize(neurons, c.neurons).count > 20) out.push({ chart: i, message: "draws more than 20 traces, which are hard to tell apart" });
  });
  for (const name of checkGroups(neurons, view.groups ?? []).empty) out.push({ chart: null, groups: true, message: `group ${name} picks no neurons` });
  // A color rule goes before the groups' colors, so one that matches a group's line or its neurons hides its color.
  const rules = view.styles.map((r) => ({ colors: r.color !== undefined, test: selectorTest(r.select) }));
  const ruled = (name: string) => rules.find((r) => r.test(name))?.colors ?? false;
  for (const g of view.groups ?? []) {
    if (!g.color) continue;
    const cells = selectNeurons(neurons, g.select);
    const hidden = cells.length > 0 && cells.every((n) => ruled(n.name));
    if (ruled(g.name) || hidden) {
      const what = ruled(g.name) ? (hidden ? "its line and neurons" : "its line") : "its neurons";
      out.push({ chart: null, groups: true, message: `group ${g.name}: a color rule colors ${what} instead (Colors go before the groups' colors)` });
    }
  }
  // A color rule may name neurons or a rate chart's lines (its groups, populations, "rate", "selected").
  const lines = new Set<string>(["rate", "selected", ...populationsOf(neurons).map((p) => p.name)]);
  for (const c of view.charts) if (c.type === "rate") for (const g of c.groups) lines.add(g.name);
  view.styles.forEach((r, i) => {
    const test = selectorTest(r.select);
    if (summarize(neurons, r.select).count === 0 && ![...lines].some(test)) {
      out.push({ chart: null, message: `color rule ${i + 1} matches no neuron and no rate line` });
    }
  });
  return out;
}
