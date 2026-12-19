import { Palette, Plus, Trash2 } from "lucide-react";
import { useMemo } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Choice, Field, NumberField, Toggle } from "@/components/kit";
import type { ChartSpec, ChartView, Colormap, GroupBy, LearningShow, GroupSpec, NeuronSelector, RasterOrder, StyleRule } from "../../chartView";
import { ACTIVITY_DEFAULT, COLORMAP_CHOICES, LEARNING_DEFAULT, legendOf, MAX_ROWS, styleOf, SYNCHRONY_CHART_DEFAULT } from "../../chartView";
import { checkGroups, escapeRegex, familySets, freshColors, groupStyleRule, type LayoutWarning, type Neurons, nameFamilies, paletteColor, populationSelector } from "../../layoutHelpers";
import { familyGroups } from "../../layoutTemplates";
import { populationsOf, SelectorField } from "./SelectorField";
import { LabelText, OptionalNumberField, Row, Unlabelled } from "./formRow";
import { LegendFields } from "./LegendFields";

export const CHART_TITLES: Record<ChartSpec["type"], string> = {
  raster: "Raster",
  rate: "Rates",
  activity: "Activity heatmap",
  synchrony: "Synchrony",
  learning: "Learning",
  membrane: "Membrane potentials",
  weights: "Weights",
  network3d: "3D view",
  modulators: "Modulators",
};

export const CHART_HELP: Record<ChartSpec["type"], string> = {
  raster: "A row per neuron, a dot per spike.",
  rate: "Firing rates over time: one line per group of neurons.",
  activity: "The whole network's activity at a glance: a row per few cells, coloured by their mean rate in each time bin.",
  learning:
    "Learning and unlearning: the weights by class of synapse (within and between groups, into and out of them, the rest, inhibitory), as each class's mean, its turnover, or a matrix of each block's change.",
  synchrony: "How much each group's cells fire together (Golomb's χ over a sliding window): 1 in lockstep, about 1/√N for N independent cells.",
  membrane: "The membrane potential of chosen neurons over time.",
  weights: "The weight histogram and synapse traces.",
  network3d: "The network in 3D, optionally coloured by the colour rules.",
  modulators: "The neuromodulator concentrations and the buttons that release them (shown with the run controls).",
};

const TIME_CHARTS = new Set(["raster", "rate", "activity", "synchrony", "learning", "membrane"]);

/** The style rules the editor wrote for a group (its name, or its neurons): they start `^<name>$|`. */
const isGroupRule = (r: StyleRule, name: string) => "match" in r.select && r.select.match.pattern.startsWith(`^${escapeRegex(name)}$|`);

/** The view with `group` coloured `color` (its line and its neurons), replacing any colour the editor gave it. */
export function colourGroup(view: ChartView, group: GroupSpec, color: string): ChartView {
  return { ...view, styles: [groupStyleRule(group, color), ...view.styles.filter((r) => !isGroupRule(r, group.name))] };
}

/** What each 3D colouring does (as the 3D view's Colour choice explains it). */
const COLOR_BY_HELP: Record<"none" | "style" | "population", string> = {
  none: "Type: excitatory and inhibitory neurons in their own colours.",
  style: "Layout: the layout's colour rules (the first that matches; others grey), with inhibitory neurons as rings.",
  population: "Population: a colour per population, with inhibitory neurons as rings.",
};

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
  const hasLegend = chart.type !== "modulators" && chart.type !== "weights" && chart.type !== "network3d" && chart.type !== "activity";
  // The layout's legend, which an unset layout or position here follows.
  const layoutLegend = legendOf(view, {});
  return (
    <div className="grid gap-4" data-testid="layout-chart-form">
      <p className="text-sm text-muted-foreground">{CHART_HELP[chart.type]}</p>
      {warnings.map((w, i) => (
        <p key={i} className="rounded-md border border-warning/50 bg-warning/10 px-3 py-2 text-xs" data-testid="layout-warning">
          {w.message}
        </p>
      ))}
      <Row>
        <Field label="Title" width={260} placeholder="the chart's usual title" value={chart.title ?? ""} onChange={(e) => set({ title: e.target.value || undefined })} data-testid="layout-title" />
        <OptionalNumberField label="Height (px)" width={110} integer min={40} placeholder="usual" value={chart.height} onChange={(height) => set({ height })} />
        {hasLegend && (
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
          <Unlabelled>
            <Toggle label="Input bands" checked={!!chart.bands} onChange={(on) => set({ bands: on || undefined })} title="Shade when each input source is on, behind the time axis" />
          </Unlabelled>
        )}
      </Row>
      {hasLegend && legendOf(view, chart).show && (
        <Row>
          <LegendFields
            layout={chart.legendLayout}
            position={chart.legendPosition}
            inherited={{ layout: layoutLegend.layout, position: layoutLegend.position }}
            inheritedFrom="as the layout"
            onChange={(patch) => set(patch)}
            testId="layout-chart-legend"
          />
        </Row>
      )}

      {chart.type === "raster" && (
        <>
          <Toggle
            label="Its own neurons (otherwise the page's Show neurons filter)"
            checked={chart.neurons !== null}
            onChange={(on) => set({ neurons: on ? { match: { mode: "prefix", pattern: "" } } : null })}
          />
          {chart.neurons && <SelectorField label="Rows" value={chart.neurons} onChange={(neurons) => set({ neurons })} neurons={neurons} testId="layout-raster-neurons" />}
          <Row>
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
          </Row>
        </>
      )}

      {(chart.type === "rate" || chart.type === "synchrony") && <RateForm view={view} index={index} onChange={onChange} neurons={neurons} />}

      {chart.type === "learning" && <LearningForm view={view} index={index} onChange={onChange} neurons={neurons} />}

      {chart.type === "activity" && <ActivityForm view={view} index={index} onChange={onChange} neurons={neurons} />}

      {chart.type === "membrane" && <SelectorField label="Neurons (a line each)" value={chart.neurons} onChange={(n) => set({ neurons: n })} neurons={neurons} testId="layout-membrane-neurons" />}

      {chart.type === "network3d" && (
        <Row>
          <Choice
            label="Colour"
            width={160}
            value={chart.colorBy}
            // As the 3D view's own Colour choice names them.
            options={[
              { value: "none", label: "Type" },
              { value: "style", label: "Layout" },
              { value: "population", label: "Population" },
            ]}
            onChange={(colorBy) => set({ colorBy })}
          />
          <Unlabelled>
            <Toggle label="Shown at first" checked={chart.shown} onChange={(shown) => set({ shown })} />
          </Unlabelled>
        </Row>
      )}
      {chart.type === "network3d" && (
        <p className="text-xs text-muted-foreground" data-testid="layout-color-by-help">
          {COLOR_BY_HELP[chart.colorBy]} The 3D view's own Colour choice starts from this, and Save layout keeps what it's set to.
        </p>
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

/** A rate chart's form, or a synchrony chart's (the same grouping, then its own settings). */
function RateForm({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "rate" | "synchrony" }>;
  // (A patch of either type's settings: only the chart's own are given.)
  type Patch = Partial<Omit<Extract<ChartSpec, { type: "rate" }>, "type"> & Omit<Extract<ChartSpec, { type: "synchrony" }>, "type">>;
  const setChart = (patch: Patch, v: ChartView = view) => onChange({ ...v, charts: v.charts.map((c, i) => (i === index ? ({ ...chart, ...patch } as ChartSpec) : c)) });
  const groupBy = GROUP_BY.find((g) => g.value === chart.groupBy)!;
  return (
    <>
      <Row>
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
        <Unlabelled className="min-w-0 flex-1">
          <p className="text-xs text-muted-foreground">{groupBy.help}</p>
        </Unlabelled>
      </Row>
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
      {chart.type === "synchrony" && (
        <Row>
          <NumberField label="Window (ms)" width={110} min={1} value={chart.windowMs} onChange={(windowMs) => setChart({ windowMs })} help={`default ${SYNCHRONY_CHART_DEFAULT.windowMs}`} />
          <NumberField label="Step (ms)" width={100} min={1} value={chart.stepMs} onChange={(stepMs) => setChart({ stepMs })} help={`default ${SYNCHRONY_CHART_DEFAULT.stepMs}`} />
          <NumberField label="Bin (ms)" width={90} min={0.1} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help={`default ${SYNCHRONY_CHART_DEFAULT.binMs}`} />
          <NumberField label="Cells per group" width={120} integer min={2} value={chart.sample} onChange={(sample) => setChart({ sample })} help={`at most; default ${SYNCHRONY_CHART_DEFAULT.sample}`} />
        </Row>
      )}
      {chart.type === "rate" && (
      <Row>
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
        <NumberField label="Bin (ms)" width={100} min={0} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help="0: a point per frame" />
        <NumberField label="y from" width={90} value={chart.y.min} onChange={(min) => setChart({ y: { ...chart.y, min } })} />
        <NumberField label="y to" width={90} value={chart.y.max} onChange={(max) => setChart({ y: { ...chart.y, max } })} />
        <Unlabelled>
          <Toggle label="Scale to the data" checked={chart.y.auto} onChange={(auto) => setChart({ y: { ...chart.y, auto } })} />
        </Unlabelled>
      </Row>
      )}
    </>
  );
}

const LEARNING_SHOW: { value: LearningShow; label: string; help: string }[] = [
  { value: "mean", label: "Mean weight per class", help: "A line per class: its mean weight (or, relative, its mean over its starting mean)." },
  { value: "turnover", label: "Turnover per class", help: "Two lines per class: potentiation (+) and depression (−), per synapse per second." },
  { value: "matrix", label: "Change per block", help: "A row per block (A→B), coloured by log₂ of its mean weight over its start: red learned, blue unlearned." },
];

function LearningForm({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "learning" }>;
  const setChart = (patch: Partial<typeof chart>) => onChange({ ...view, charts: view.charts.map((c, i) => (i === index ? { ...chart, ...patch } : c)) });
  const show = LEARNING_SHOW.find((s) => s.value === chart.show)!;
  return (
    <>
      <Row>
        <Choice<LearningShow> label="Shows" width={220} value={chart.show} options={LEARNING_SHOW.map(({ value, label }) => ({ value, label }))} onChange={(s) => setChart({ show: s })} />
        <Unlabelled className="min-w-0 flex-1">
          <p className="text-xs text-muted-foreground">{show.help}</p>
        </Unlabelled>
      </Row>
      <p className="text-xs text-muted-foreground">Groups (e.g. assemblies): a cell goes in the first group it matches. Without groups, the classes are the populations' pairs.</p>
      <GroupsField view={view} index={index} onChange={onChange} neurons={neurons} />
      <Row>
        <NumberField label="Bin (ms)" width={100} min={1} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help={`default ${LEARNING_DEFAULT.binMs}`} />
        {chart.show === "mean" && (
          <Unlabelled>
            <Toggle label="Relative to the start" checked={chart.relative} onChange={(relative) => setChart({ relative })} />
          </Unlabelled>
        )}
        {chart.show === "matrix" && (
          <NumberField label="Colours span ± (log₂)" width={150} min={0.1} value={chart.scaleMax} onChange={(scaleMax) => setChart({ scaleMax })} help={`default ${LEARNING_DEFAULT.scaleMax} (×${2 ** LEARNING_DEFAULT.scaleMax})`} />
        )}
      </Row>
    </>
  );
}

function ActivityForm({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "activity" }>;
  const setChart = (patch: Partial<typeof chart>) => onChange({ ...view, charts: view.charts.map((c, i) => (i === index ? { ...chart, ...patch } : c)) });
  return (
    <>
      <Toggle
        label="Only some neurons (otherwise all)"
        checked={chart.neurons !== undefined}
        onChange={(on) => setChart({ neurons: on ? { match: { mode: "prefix", pattern: "" } } : undefined })}
      />
      {chart.neurons && <SelectorField label="Neurons" value={chart.neurons} onChange={(n) => setChart({ neurons: n })} neurons={neurons} testId="layout-activity-neurons" />}
      <p className="text-xs text-muted-foreground">Groups (e.g. assemblies) come first, in order: a cell goes in the first group it matches. The other cells follow.</p>
      <GroupsField view={view} index={index} onChange={onChange} neurons={neurons} />
      <Row>
        <NumberField label="Cells per row" width={120} integer min={1} value={chart.rowsOf} onChange={(rowsOf) => setChart({ rowsOf })} help={`default ${ACTIVITY_DEFAULT.rowsOf}`} />
        <Choice<RasterOrder>
          label="Then"
          width={160}
          value={chart.order}
          options={[
            { value: "index", label: "Network order" },
            { value: "name", label: "By name" },
            { value: "population", label: "By population" },
          ]}
          onChange={(order) => setChart({ order })}
        />
        <NumberField label="Bin (ms)" width={100} min={1} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help={`default ${ACTIVITY_DEFAULT.binMs}`} />
        <OptionalNumberField label="Top colour (Hz)" width={130} min={0} placeholder="the data's" value={chart.scaleMax} onChange={(scaleMax) => setChart({ scaleMax })} />
        <Choice<Colormap> label="Colours" width={130} value={chart.colormap} options={COLORMAP_CHOICES.map((c) => ({ value: c, label: c }))} onChange={(colormap) => setChart({ colormap })} />
      </Row>
    </>
  );
}

/** A rate (or activity) chart's groups: each with its name, neurons, size and colour; overlaps named; groups added in bulk. */
function GroupsField({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "rate" | "synchrony" | "activity" | "learning" }>;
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
          <Row className="gap-2">
            <label className="grid gap-1">
              <LabelText>Name</LabelText>
              <Input className="w-32" value={g.name} onChange={(e) => setGroup(i, { ...g, name: e.target.value })} data-testid="layout-group-name" />
            </label>
            <label className="grid gap-1" title="The colour of its line, and of its neurons in the raster and the 3D view">
              <LabelText>Colour</LabelText>
              <input
                type="color"
                className="h-8 w-12 cursor-pointer rounded-md border bg-transparent p-1"
                value={toHex(styleOf(view.styles, g.name, false).color) ?? "#888888"}
                onChange={(e) => onChange(colourGroup(view, g, e.target.value))}
                data-testid="layout-group-colour"
              />
            </label>
            {check && (
              <Unlabelled>
                <span className="text-xs text-muted-foreground tabular-nums" data-testid="layout-group-size">
                  {check.sizes[i]?.toLocaleString()} neurons
                </span>
              </Unlabelled>
            )}
            <Unlabelled className="ml-auto">
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`Remove group ${g.name}`}
              onClick={() => onChange({ ...withGroups(groups.filter((_, j) => j !== i)), styles: view.styles.filter((r) => !isGroupRule(r, g.name)) })}
            >
              <Trash2 />
            </Button>
            </Unlabelled>
          </Row>
          <SelectorField label="Neurons" value={g.select} onChange={(select: NeuronSelector) => setGroup(i, { ...g, select })} neurons={neurons} testId={`layout-group-${i}`} />
        </div>
      ))}
      {check?.overlaps.map((o) => (
        <p key={`${o.a}|${o.b}`} className="text-xs text-muted-foreground" data-testid="layout-overlap">
          {o.a} and {o.b} share {o.shared.toLocaleString()} neurons, {chart.type === "activity" || chart.type === "learning" ? `which go in ${o.a}` : "which count in both lines"}.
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
