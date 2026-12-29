// Starting points for a new chart layout (the layout editor's "New layout"), built from the network's names: the
// default layout, a line and a color per population, or per member of a name family set (engram-L-, engram-T-, …).
// Each gives a whole ChartView; the editor shows it at once, and it can be changed from there.

import { type ChartSpec, type ChartView, DEFAULT_VIEW, type GroupSpec, type LayoutGroup, MAX_ROWS } from "./chartView";
import { type FamilySet, familySelector, familySets, type Neurons, nameFamilies, paletteColor, populationSelector } from "./layoutHelpers";

export interface Template {
  id: string;
  title: string;
  /** What it gives, in a sentence. */
  description: string;
  build: () => ChartView;
}

/** A rate chart of these groups: the mean rate per neuron, binned at 50 ms, with a legend. */
function groupRates(title: string, groups: GroupSpec[]): ChartSpec {
  return { type: "rate", title, groupBy: "regex", groups, aggregate: "mean", binMs: 50, y: { min: 0, max: 20, auto: true }, legend: true };
}

/** A layout of these groups, each with a color: a raster, a rate line per group, the weights and the 3D view. */
function grouped(name: string, title: string, specs: GroupSpec[]): ChartView {
  const groups: LayoutGroup[] = specs.map((g, i) => ({ name: g.name, select: g.select, color: paletteColor(i) }));
  return {
    name,
    legend: true,
    stream: {},
    groups,
    styles: [],
    charts: [
      { type: "raster", neurons: null, maxRows: MAX_ROWS, order: "index" },
      groupRates(title, specs.map((g) => ({ name: g.name, select: g.select, shared: true }))),
      { type: "weights" },
      { type: "network3d", colorBy: "style", shown: true, connections: true, neuronSize: 1 },
      { type: "modulators" },
    ],
  };
}

/** Populations with their size, in network order (single neurons outside a population are left out). */
function populations(neurons: Neurons): { name: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const n of neurons) if (n.population) counts.set(n.population, (counts.get(n.population) ?? 0) + 1);
  return [...counts].map(([name, count]) => ({ name, count }));
}

/** One rate group per member of a family set: `engram-L-0..7` → group L. */
export function familyGroups(set: FamilySet): GroupSpec[] {
  return set.members.map((m) => ({ name: m.name, select: familySelector(m.family) }));
}

/** The starting points this network offers, in order: the default, by population, and one per family set. */
export function templates(neurons: Neurons): Template[] {
  const out: Template[] = [
    {
      id: "default",
      title: "Default",
      description: "The Run page's usual charts: the 3D view, a raster, the whole network's rate, the weights.",
      build: () => structuredClone({ ...DEFAULT_VIEW, name: "New layout" }),
    },
  ];
  const pops = populations(neurons);
  if (pops.length >= 2) {
    out.push({
      id: "populations",
      title: "By population",
      description: `A rate line and a color for each of the ${pops.length} populations (${pops
        .slice(0, 4)
        .map((p) => p.name)
        .join(", ")}${pops.length > 4 ? ", …" : ""}).`,
      build: () => grouped("By population", "Rate per population (Hz per neuron)", pops.map((p) => ({ name: p.name, select: populationSelector(p.name) }))),
    });
  }
  for (const set of familySets(nameFamilies(neurons))) {
    const names = set.members.map((m) => m.name);
    out.push({
      id: `family:${set.parent}`,
      title: `By ${set.parent.replace(/[-_.]$/, "")}`,
      description: `A rate line and a color for each ${set.parent}… family: ${names.slice(0, 6).join(", ")}${names.length > 6 ? ", …" : ""}.`,
      build: () => grouped(`By ${set.parent.replace(/[-_.]$/, "")}`, `Rate per ${set.parent.replace(/[-_.]$/, "")} (Hz per neuron)`, familyGroups(set)),
    });
  }
  return out;
}
