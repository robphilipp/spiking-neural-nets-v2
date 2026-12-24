// The layout's groups (`[[group]]`): defined once, with a colour, and shared by the charts that list them. A chart's
// list holds a copy of each group it shares (`shared`), so what draws a chart needs only the chart; the functions
// here change a group in the layout and in every chart that has it. Pure functions, for the layout editor.

import type { ChartSpec, ChartView, GroupSpec, LayoutGroup, NeuronSelector, StyleRule } from "./chartView";
import { escapeRegex, freshColors, groupStyleRule } from "./layoutHelpers";

type Grouped = Extract<ChartSpec, { groups: GroupSpec[] }>;
const hasGroups = (c: ChartSpec): c is Grouped => "groups" in c;

/**
 * A group's colour as a rule: its line and its neurons. A group of every neuron (`prefix = ""`, as a new one starts)
 * colours only its line: it would hide every other colour.
 */
function groupRule(g: LayoutGroup): StyleRule {
  const every = "match" in g.select && g.select.match.pattern === "";
  return every ? { select: { names: [g.name] }, color: g.color, ...(g.darkColor ? { darkColor: g.darkColor } : {}) } : groupStyleRule(g, g.color!, g.darkColor);
}

/** What colours the series and neurons: the layout's colour rules, then its groups' colours (the first match wins). */
export function drawnStyles(view: Pick<ChartView, "styles" | "groups">): StyleRule[] {
  return [...view.styles, ...(view.groups ?? []).filter((g) => g.color).map(groupRule)];
}

const copyOf = (g: LayoutGroup): GroupSpec => ({ name: g.name, select: g.select, shared: true });

/** `view` with chart `index`'s groups replaced. */
export function withChartGroups(view: ChartView, index: number, groups: GroupSpec[]): ChartView {
  return { ...view, charts: view.charts.map((c, i) => (i === index && hasGroups(c) ? { ...c, groups } : c)) };
}

/** The layout's group `name` changed to `group`, in the layout and in every chart that shares it. */
export function setLayoutGroup(view: ChartView, name: string, group: LayoutGroup): ChartView {
  return {
    ...view,
    groups: (view.groups ?? []).map((g) => (g.name === name ? group : g)),
    charts: view.charts.map((c) => (hasGroups(c) ? { ...c, groups: c.groups.map((g) => (g.shared && g.name === name ? copyOf(group) : g)) } : c)),
  };
}

/** The layout without its group `name`, nor any chart's use of it. */
export function removeLayoutGroup(view: ChartView, name: string): ChartView {
  const { groups = [], ...rest } = view;
  const left = groups.filter((g) => g.name !== name);
  return {
    ...rest,
    ...(left.length ? { groups: left } : {}),
    charts: view.charts.map((c) => (hasGroups(c) ? { ...c, groups: c.groups.filter((g) => !(g.shared && g.name === name)) } : c)),
  };
}

/** The charts that list the layout's group `name`, by their places in the layout. */
export function chartsUsing(view: ChartView, name: string): number[] {
  return view.charts.flatMap((c, i) => (hasGroups(c) && c.groups.some((g) => g.shared && g.name === name) ? [i] : []));
}

/** The layout with these groups added, each in a colour it doesn't use yet; one whose name is taken is left out. */
export function addLayoutGroups(view: ChartView, specs: Pick<GroupSpec, "name" | "select">[]): ChartView {
  const have = view.groups ?? [];
  const taken = new Set(have.map((g) => g.name));
  const added = specs.filter((g) => !taken.has(g.name) && taken.add(g.name));
  const colours = freshColors([...have, ...view.styles].map((x) => x.color), added.length);
  return { ...view, groups: [...have, ...added.map((g, i) => ({ name: g.name, select: g.select, color: colours[i]! }))] };
}

/** Chart `index` listing the layout's groups `names` too (after the ones it has). */
export function includeGroups(view: ChartView, index: number, names: string[]): ChartView {
  const chart = view.charts[index];
  if (!chart || !hasGroups(chart)) return view;
  const has = new Set(chart.groups.map((g) => g.name));
  const more = names.filter((n) => !has.has(n)).flatMap((n) => (view.groups ?? []).filter((g) => g.name === n).map(copyOf));
  return more.length ? withChartGroups(view, index, [...chart.groups, ...more]) : view;
}

const sameSelect = (a: NeuronSelector, b: NeuronSelector) => JSON.stringify(a) === JSON.stringify(b);

/** Colour rules written for a group, matching its name or its neurons: they start `^<name>$|`. */
const isGroupRule = (r: StyleRule, name: string) => "match" in r.select && r.select.match.mode === "regex" && r.select.match.pattern.startsWith(`^${escapeRegex(name)}$|`);

/** Why chart `index`'s own groups can't be shared: a different group of the layout has the name. Null: they can. */
export function shareProblem(view: ChartView, index: number): string | null {
  const chart = view.charts[index];
  const own = chart && hasGroups(chart) ? chart.groups.filter((g) => !g.shared) : [];
  const clash = own.find((g) => (view.groups ?? []).some((s) => s.name === g.name && !sameSelect(s.select, g.select)));
  const twice = own.find((g, i) => own.some((x, j) => j < i && x.name === g.name));
  if (twice) return `Two of this chart's groups are named ${twice.name}`;
  return clash ? `The layout already has a different group named ${clash.name}` : null;
}

/**
 * Chart `index`'s own groups made the layout's: the chart lists them by name, and so does any other chart with the
 * same group (its name and its neurons). A group keeps its colour: its own, or a colour rule's written for it, which
 * the group's colour then replaces.
 */
export function shareGroups(view: ChartView, index: number): ChartView {
  const chart = view.charts[index];
  if (!chart || !hasGroups(chart) || shareProblem(view, index) !== null) return view;
  const have = view.groups ?? [];
  const own = chart.groups.filter((g) => !g.shared && !have.some((s) => s.name === g.name));
  const ruleFor = (g: GroupSpec) => view.styles.find((r) => isGroupRule(r, g.name));
  const styles = view.styles.filter((r) => !own.some((g) => isGroupRule(r, g.name)) || r.width !== undefined);
  const missing = own.filter((g) => !g.color && !ruleFor(g)?.color);
  const fresh = freshColors([...have, ...view.styles, ...own].map((x) => x.color), missing.length);
  const groups: LayoutGroup[] = [
    ...have,
    ...own.map((g) => {
      const from = g.color ? g : ruleFor(g);
      const color = from?.color ?? fresh[missing.indexOf(g)]!;
      return { name: g.name, select: g.select, color, ...(from?.darkColor ? { darkColor: from.darkColor } : {}) };
    }),
  ];
  const share = (g: GroupSpec): GroupSpec => {
    const s = groups.find((x) => x.name === g.name);
    return !g.shared && s && sameSelect(s.select, g.select) ? copyOf(s) : g;
  };
  return { ...view, groups, styles, charts: view.charts.map((c) => (hasGroups(c) ? { ...c, groups: c.groups.map(share) } : c)) };
}
