import { Palette, Plus, Trash2 } from "lucide-react";
import { useMemo } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Choice, Field, NumberField, Toggle } from "@/components/kit";
import type { ChartSpec, ChartView, GroupBy, GroupSpec, NeuronSelector, RasterOrder, StyleRule } from "../../chartView";
import { MAX_ROWS, styleOf } from "../../chartView";
import { checkGroups, escapeRegex, familySets, freshColors, groupStyleRule, type LayoutWarning, type Neurons, nameFamilies, paletteColor, populationSelector } from "../../layoutHelpers";
import { familyGroups } from "../../layoutTemplates";
import { populationsOf, SelectorField } from "./SelectorField";

export const CHART_TITLES: Record<ChartSpec["type"], string> = {
  raster: "Raster",
  rate: "Rates",
  membrane: "Membrane potentials",
  weights: "Weights",
  network3d: "3D view",
  modulators: "Modulators",
};

export const CHART_HELP: Record<ChartSpec["type"], string> = {
  raster: "A row per neuron, a dot per spike.",
  rate: "Firing rates over time: one line per group of neurons.",
  membrane: "The membrane potential of chosen neurons over time.",
  weights: "The weight histogram and synapse traces.",
  network3d: "The network in 3D, optionally coloured by the colour rules.",
  modulators: "The neuromodulator concentrations and the buttons that release them (shown with the run controls).",
};

const TIME_CHARTS = new Set(["raster", "rate", "membrane"]);

/** The style rules the editor wrote for a group (its name, or its neurons): they start `^<name>$|`. */
const isGroupRule = (r: StyleRule, name: string) => "match" in r.select && r.select.match.pattern.startsWith(`^${escapeRegex(name)}$|`);

/** The view with `group` coloured `color` (its line and its neurons), replacing any colour the editor gave it. */
export function colourGroup(view: ChartView, group: GroupSpec, color: string): ChartView {
  return { ...view, styles: [groupStyleRule(group, color), ...view.styles.filter((r) => !isGroupRule(r, group.name))] };
}

/** The form for one chart: its own settings, and the settings every chart has. */
export function ChartForm({
  view,
  index,
  onChange,
  neurons,
  warnings,
}: {
  view: ChartView;
  index: number;
  onChange: (v: ChartView) => void;
  neurons: Neurons | null;
  warnings: LayoutWarning[];
}) {
  const chart = view.charts[index]!;
  const set = (patch: Partial<ChartSpec>) => onChange({ ...view, charts: view.charts.map((c, i) => (i === index ? ({ ...c, ...patch } as ChartSpec) : c)) });
  const legend = chart.legend === undefined ? "layout" : chart.legend ? "on" : "off";
  return (
    <div className="grid gap-4" data-testid="layout-chart-form">
      <p className="text-sm text-muted-foreground">{CHART_HELP[chart.type]}</p>
      {warnings.map((w, i) => (
        <p key={i} className="rounded-md border border-warning/50 bg-warning/10 px-3 py-2 text-xs" data-testid="layout-warning">
          {w.message}
        </p>
      ))}
      <div className="flex flex-wrap gap-3">
        <Field label="Title" width={260} placeholder="the chart's usual title" value={chart.title ?? ""} onChange={(e) => set({ title: e.target.value || undefined })} data-testid="layout-title" />
        <NumberField label="Height (px)" width={110} integer min={0} value={chart.height ?? 0} onChange={(h) => set({ height: h >= 40 ? h : undefined })} help="0: the usual; at least 40" />
        {chart.type !== "modulators" && chart.type !== "weights" && chart.type !== "network3d" && (
          <Choice
            label="Legend"
            width={150}
            value={legend}
            options={[
              { value: "layout", label: `As the layout (${view.legend ? "on" : "off"})` },
              { value: "on", label: "On" },
              { value: "off", label: "Off" },
            ]}
            onChange={(v) => set({ legend: v === "layout" ? undefined : v === "on" })}
          />
        )}
        {TIME_CHARTS.has(chart.type) && (
          <div className="self-end pb-2">
            <Toggle label="Input bands" checked={!!chart.bands} onChange={(on) => set({ bands: on || undefined })} title="Shade when each input source is on, behind the time axis" />
          </div>
        )}
      </div>

      {chart.type === "raster" && (
        <>
          <Toggle
            label="Its own neurons (otherwise the page's Show neurons filter)"
            checked={chart.neurons !== null}
            onChange={(on) => set({ neurons: on ? { match: { mode: "prefix", pattern: "" } } : null })}
          />
          {chart.neurons && <SelectorField label="Rows" value={chart.neurons} onChange={(neurons) => set({ neurons })} neurons={neurons} testId="layout-raster-neurons" />}
          <div className="flex flex-wrap gap-3">
            <NumberField label="At most (rows)" width={130} integer min={1} value={chart.maxRows} onChange={(maxRows) => set({ maxRows })} help={`default ${MAX_ROWS}`} />
            <Choice<RasterOrder>
              label="Order"
              width={160}
              value={chart.order}
              options={[
                { value: "index", label: "Network order" },
                { value: "name", label: "By name" },
                { value: "population", label: "By population" },
              ]}
              onChange={(order) => set({ order })}
            />
          </div>
        </>
      )}

      {chart.type === "rate" && <RateForm view={view} index={index} onChange={onChange} neurons={neurons} />}

      {chart.type === "membrane" && <SelectorField label="Neurons (a line each)" value={chart.neurons} onChange={(n) => set({ neurons: n })} neurons={neurons} testId="layout-membrane-neurons" />}

      {chart.type === "network3d" && (
        <div className="flex flex-wrap items-end gap-3">
          <Choice
            label="Colour neurons"
            width={200}
            value={chart.colorBy}
            options={[
              { value: "none", label: "As usual" },
              { value: "style", label: "By the colour rules" },
              { value: "population", label: "By population" },
            ]}
            onChange={(colorBy) => set({ colorBy })}
          />
          <div className="pb-2">
            <Toggle label="Shown at first" checked={chart.shown} onChange={(shown) => set({ shown })} />
          </div>
        </div>
      )}
    </div>
  );
}

const GROUP_BY: { value: GroupBy; label: string; help: string }[] = [
  { value: "all", label: "One line for all", help: "One line: every neuron counted (or the ones below)." },
  { value: "population", label: "A line per population", help: "One line per population, named after it." },
  { value: "regex", label: "Groups I choose", help: "One line per group you list; groups may overlap." },
  { value: "capture", label: "By a name pattern", help: "One line per distinct value of the pattern's first (…) in the names." },
  { value: "none", label: "A line per neuron", help: "One line for each neuron picked below." },
];

function RateForm({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "rate" }>;
  const setChart = (patch: Partial<typeof chart>, v: ChartView = view) => onChange({ ...v, charts: v.charts.map((c, i) => (i === index ? { ...chart, ...patch } : c)) });
  const groupBy = GROUP_BY.find((g) => g.value === chart.groupBy)!;
  return (
    <>
      <div className="flex flex-wrap items-end gap-3">
        <Choice<GroupBy>
          label="Lines"
          width={220}
          value={chart.groupBy}
          options={GROUP_BY.map(({ value, label }) => ({ value, label }))}
          onChange={(g) =>
            setChart({
              groupBy: g,
              groups: g === "regex" ? chart.groups : [],
              capture: g === "capture" ? (chart.capture ?? "^([a-z]+)") : undefined,
              neurons: g === "none" ? (chart.neurons ?? { match: { mode: "prefix", pattern: "" } }) : chart.neurons,
            })
          }
        />
        <p className="pb-2 text-xs text-muted-foreground">{groupBy.help}</p>
      </div>
      {chart.groupBy === "regex" && <GroupsField view={view} index={index} onChange={onChange} neurons={neurons} />}
      {chart.groupBy === "capture" && (
        <Field label="Name pattern: each distinct value of its first (…) is a line" className="font-mono" value={chart.capture ?? ""} onChange={(e) => setChart({ capture: e.target.value })} />
      )}
      {(chart.groupBy === "none" || chart.neurons) && (
        <SelectorField
          label={chart.groupBy === "none" ? "Neurons (a line each)" : "Only these neurons count"}
          value={chart.neurons ?? { match: { mode: "prefix", pattern: "" } }}
          onChange={(n) => setChart({ neurons: n })}
          neurons={neurons}
          testId="layout-rate-neurons"
        />
      )}
      {chart.groupBy !== "none" && !chart.neurons && (
        <Button variant="ghost" size="sm" className="justify-self-start" onClick={() => setChart({ neurons: { match: { mode: "prefix", pattern: "" } } })}>
          Count only some neurons…
        </Button>
      )}
      <div className="flex flex-wrap gap-3">
        <Choice
          label="Each point"
          width={210}
          value={chart.aggregate}
          options={[
            { value: "mean", label: "Mean rate per neuron (Hz)" },
            { value: "sum", label: "Total spikes per second" },
            { value: "count", label: "Cells active in the bin" },
          ]}
          onChange={(aggregate) => setChart({ aggregate })}
        />
        <NumberField label="Bin (ms)" width={100} min={0} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help="0: every frame" />
        <NumberField label="y from" width={90} value={chart.y.min} onChange={(min) => setChart({ y: { ...chart.y, min } })} />
        <NumberField label="y to" width={90} value={chart.y.max} onChange={(max) => setChart({ y: { ...chart.y, max } })} />
        <div className="self-end pb-2">
          <Toggle label="Scale to the data" checked={chart.y.auto} onChange={(auto) => setChart({ y: { ...chart.y, auto } })} />
        </div>
      </div>
    </>
  );
}

/** A rate chart's groups: each with its name, neurons, size and colour; overlaps named; groups added in bulk. */
function GroupsField({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "rate" }>;
  const groups = chart.groups;
  const withGroups = (gs: GroupSpec[], v: ChartView = view): ChartView => ({ ...v, charts: v.charts.map((c, i) => (i === index ? { ...chart, groups: gs } : c)) });
  const check = useMemo(() => (neurons ? checkGroups(neurons, groups) : null), [neurons, groups]);
  const sets = useMemo(() => (neurons ? familySets(nameFamilies(neurons)) : []), [neurons]);
  const pops = useMemo(() => (neurons ? populationsOf(neurons) : []), [neurons]);
  const setGroup = (i: number, g: GroupSpec) => {
    // Keep the group's colour when its name or neurons change.
    const old = groups[i]!;
    const color = styleOf(view.styles, old.name, false).color;
    let v = withGroups(groups.map((x, j) => (j === i ? g : x)));
    if (color && view.styles.some((r) => isGroupRule(r, old.name))) v = colourGroup({ ...v, styles: v.styles.filter((r) => !isGroupRule(r, old.name)) }, g, color);
    onChange(v);
  };
  const addAll = (all: GroupSpec[]) => {
    // A group whose name is taken already is left out (two lines of one name can't be told apart).
    const taken = new Set(groups.map((g) => g.name));
    const gs = all.filter((g) => !taken.has(g.name));
    let v = withGroups([...groups, ...gs]);
    // Colours the layout doesn't use yet, so a new line doesn't look like an old one.
    const colours = freshColors(view.styles.map((r) => r.color), gs.length);
    gs.forEach((g, i) => (v = colourGroup(v, g, colours[i]!)));
    onChange(v);
  };
  return (
    <div className="grid gap-3" data-testid="layout-groups">
      {groups.map((g, i) => (
        <div key={i} className="grid gap-2 rounded-md border p-3" data-testid="layout-group">
          <div className="flex items-end gap-2">
            <label className="grid gap-1">
              <span className="text-xs text-muted-foreground">Name</span>
              <Input className="w-32" value={g.name} onChange={(e) => setGroup(i, { ...g, name: e.target.value })} data-testid="layout-group-name" />
            </label>
            <label className="grid gap-1" title="The colour of its line, and of its neurons in the raster and the 3D view">
              <span className="text-xs text-muted-foreground">Colour</span>
              <input
                type="color"
                className="h-9 w-12 cursor-pointer rounded-md border bg-transparent p-1"
                value={toHex(styleOf(view.styles, g.name, false).color) ?? "#888888"}
                onChange={(e) => onChange(colourGroup(view, g, e.target.value))}
                data-testid="layout-group-colour"
              />
            </label>
            {check && (
              <span className="pb-2 text-xs text-muted-foreground tabular-nums" data-testid="layout-group-size">
                {check.sizes[i]?.toLocaleString()} neurons
              </span>
            )}
            <Button
              variant="ghost"
              size="icon-sm"
              className="mb-1 ml-auto"
              aria-label={`Remove group ${g.name}`}
              onClick={() => onChange({ ...withGroups(groups.filter((_, j) => j !== i)), styles: view.styles.filter((r) => !isGroupRule(r, g.name)) })}
            >
              <Trash2 />
            </Button>
          </div>
          <SelectorField label="Neurons" value={g.select} onChange={(select: NeuronSelector) => setGroup(i, { ...g, select })} neurons={neurons} testId={`layout-group-${i}`} />
        </div>
      ))}
      {check?.overlaps.map((o) => (
        <p key={`${o.a}|${o.b}`} className="text-xs text-muted-foreground" data-testid="layout-overlap">
          {o.a} and {o.b} share {o.shared.toLocaleString()} neurons, which count in both lines.
        </p>
      ))}
      <div className="flex flex-wrap gap-2">
        <Button variant="outline" size="sm" onClick={() => addAll([{ name: `group ${groups.length + 1}`, select: { match: { mode: "prefix", pattern: "" } } }])} data-testid="layout-add-group">
          <Plus data-icon="inline-start" />
          Add a group
        </Button>
        {pops.length > 1 && (
          <Button variant="outline" size="sm" onClick={() => addAll(pops.map((p) => ({ name: p.name, select: populationSelector(p.name) })))} data-testid="layout-add-populations">
            <Plus data-icon="inline-start" />
            One per population
          </Button>
        )}
        {sets.map((s) => (
          <Button key={s.parent} variant="outline" size="sm" onClick={() => addAll(familyGroups(s))} data-testid={`layout-add-family-${s.parent}`}>
            <Plus data-icon="inline-start" />
            One per {s.parent}… ({s.members.length})
          </Button>
        ))}
        {groups.length > 0 && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => onChange(groups.reduce((v, g, i) => colourGroup(v, g, paletteColor(i)), view))}
            title="Give each group the next colour of a categorical palette"
            data-testid="layout-palette"
          >
            <Palette data-icon="inline-start" />
            Colour by palette
          </Button>
        )}
      </div>
    </div>
  );
}

/** A colour as `#rrggbb` for a colour input, if it's in a hex form (named colours can't be shown there). */
function toHex(c: string | undefined): string | undefined {
  if (!c) return undefined;
  if (/^#[0-9a-f]{6}$/i.test(c)) return c;
  if (/^#[0-9a-f]{3}$/i.test(c)) return `#${[...c.slice(1)].map((d) => d + d).join("")}`;
  if (/^#[0-9a-f]{8}$/i.test(c)) return c.slice(0, 7);
  return undefined;
}
