import { Button } from "@/components/ui/button";
import { Choice, Field, NumberField, Toggle } from "@/components/kit";
import type { BodySpec, ChartSpec, ChartView, ColorBy, Colormap, GroupBy, LearningShow, RasterOrder } from "../../chartView";
import { ACTIVITY_DEFAULT, COLORMAP_CHOICES, LEARNING_DEFAULT, legendOf, MAX_NEURON_SIZE, MAX_ROWS, MIN_NEURON_SIZE, SYNCHRONY_CHART_DEFAULT } from "../../chartView";
import { useChartSettings } from "../../chartSettings";
import type { LayoutWarning, Neurons } from "../../layoutHelpers";
import { OptionalNumberField, Row, Unlabeled } from "./formRow";
import { GroupsField } from "./GroupFields";
import { LegendFields } from "./LegendFields";
import { SelectorField } from "./SelectorField";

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
  overview: "Overview",
  body: "Body",
};

export const CHART_HELP: Record<ChartSpec["type"], string> = {
  raster: "A row per neuron, a dot per spike.",
  rate: "Firing rates over time: one line per group of neurons.",
  activity: "The whole network's activity at a glance: a row per few cells, colored by their mean rate in each time bin.",
  learning:
    "Learning and unlearning: the weights by class of synapse (within and between groups, into and out of them, the rest, inhibitory), as each class's mean, its turnover, or a matrix of each block's change.",
  synchrony: "How much each group's cells fire together (Golomb's χ over a sliding window): 1 in lockstep, about 1/√N for N independent cells.",
  membrane: "The membrane potential of chosen neurons over time.",
  weights: "The weight histogram and synapse traces.",
  network3d: "The network in 3D, optionally colored by the color rules.",
  modulators: "The neuromodulator concentrations and the buttons that release them (shown with the run controls).",
  overview:
    "The whole network at a glance: a row per few neighboring neurons, colored by their mean rate, in the time window or over the whole run. Drag across it to look closer, however long ago it was.",
  body: "A body that bends as the muscles along its back and its belly pull: toward the side that fires more.",
};

const TIME_CHARTS = new Set(["raster", "rate", "activity", "synchrony", "learning", "membrane"]);

/** What each 3D coloring does (as the 3D view's Color choice explains it). */
const COLOR_BY_HELP: Record<ColorBy, string> = {
  none: "Type: excitatory and inhibitory neurons in their own colors.",
  style: "Layout: the layout's color rules, then its groups' colors (the first that matches; others gray), with inhibitory neurons as rings.",
  population: "Population: a color per population, with inhibitory neurons as rings.",
  set: "Sets: a color per set in the network file, with inhibitory neurons as rings. A neuron in several sets has its smallest one's color; those in none are gray.",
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
  const pageCadence = useChartSettings((s) => s.cadence);
  const set = (patch: Partial<ChartSpec>) => onChange({ ...view, charts: view.charts.map((c, i) => (i === index ? ({ ...c, ...patch } as ChartSpec) : c)) });
  const legend = chart.legend === undefined ? "layout" : chart.legend ? "on" : "off";
  const hasLegend = chart.type !== "modulators" && chart.type !== "weights" && chart.type !== "network3d" && chart.type !== "activity" && chart.type !== "overview" && chart.type !== "body";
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
          <Unlabeled>
            <Toggle label="Input bands" checked={!!chart.bands} onChange={(on) => set({ bands: on || undefined })} title="Shade when each input source is on, behind the time axis" />
          </Unlabeled>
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

      {chart.type === "body" && (
        <>
          <BodyFields body={chart} view={view} onChange={set} neurons={neurons} />
        </>
      )}

      {chart.type === "network3d" && (
        <Row>
          <Choice
            label="Color"
            width={160}
            value={chart.colorBy}
            // As the 3D view's own Color choice names them.
            options={[
              { value: "none", label: "Type" },
              { value: "style", label: "Layout" },
              { value: "population", label: "Population" },
              { value: "set", label: "Sets" },
            ]}
            onChange={(colorBy) => set({ colorBy })}
          />
          <NumberField label="Neuron size" width={110} min={MIN_NEURON_SIZE} max={MAX_NEURON_SIZE} value={chart.neuronSize} onChange={(neuronSize) => set({ neuronSize })} help="times the usual" data-testid="layout-neuron-size" />
          <Unlabeled>
            <Toggle label="Shown at first" checked={chart.shown} onChange={(shown) => set({ shown })} />
          </Unlabeled>
          <Unlabeled>
            <Toggle label="Connections" checked={chart.connections} onChange={(connections) => set({ connections })} title="Draw a line for each connection (a hovered neuron's are drawn either way)" testId="layout-connections" />
          </Unlabeled>
          <Unlabeled>
            <Toggle label="Shape" checked={chart.shape} onChange={(shape) => set({ shape })} title="Draw the network's shape around it, if the network file gives one" testId="layout-shape" />
          </Unlabeled>
        </Row>
      )}
      {chart.type === "network3d" && (
        <>
          <Toggle label="Bend with the body" checked={chart.bending} onChange={(bending) => set({ bending })} title="Bend the network as its muscles pull, if it has a body" testId="layout-bending" />
          <Toggle label="Draw the body's muscles" checked={chart.muscles} onChange={(muscles) => set({ muscles })} title="Strips along the back and the belly, stronger in color the harder they pull" testId="layout-muscles" />
          {(chart.bending || chart.muscles) && (
            <BodyFields
              body={chart.body ?? { bend: 1 }}
              view={view}
              onChange={(patch) => {
                const body = { ...(chart.body ?? { bend: 1 }), ...patch };
                set({ body: body.back || body.bend !== 1 ? body : undefined });
              }}
              neurons={neurons}
            />
          )}
        </>
      )}
      {chart.type === "overview" && (
        <Row>
          <Choice
            label="Cadence"
            width={210}
            value={chart.cadence === undefined ? "charts" : chart.cadence ? "on" : "off"}
            options={[
              { value: "charts", label: `As the other charts (${pageCadence ? "on" : "off"})` },
              { value: "on", label: "On" },
              { value: "off", label: "Off" },
            ]}
            onChange={(v) => set({ cadence: v === "charts" ? undefined : v === "on" })}
            testId="layout-overview-cadence"
          />
        </Row>
      )}
      {chart.type === "overview" && (
        <p className="text-xs text-muted-foreground">
          With cadence, the time window scrolls smoothly between updates, a moment behind the run. (Not for the whole run, nor as fast as possible.)
        </p>
      )}
      {chart.type === "network3d" && (
        <p className="text-xs text-muted-foreground" data-testid="layout-color-by-help">
          {COLOR_BY_HELP[chart.colorBy]} The 3D view's own Color choice starts from this, and Save layout keeps what it's set to.
        </p>
      )}
    </div>
  );
}

/** Muscles to start choosing from: those that another chart of the layout has, if one does. */
function firstMuscles(view: ChartView): Pick<BodySpec, "back" | "belly"> {
  for (const c of view.charts) {
    const body = c.type === "body" ? c : c.type === "network3d" ? c.body : undefined;
    if (body?.back && body.belly) return { back: body.back, belly: body.belly };
  }
  return { back: { names: [] }, belly: { names: [] } };
}

/** A body's settings: its muscles, and how strongly it bends. */
function BodyFields({ body, view, onChange, neurons }: { body: BodySpec; view: ChartView; onChange: (patch: Partial<BodySpec>) => void; neurons: Neurons | null }) {
  return (
    <>
      <Toggle
        label="The muscles of the network file's body"
        checked={!body.back}
        onChange={(on) => onChange(on ? { back: undefined, belly: undefined } : firstMuscles(view))}
        title="The neurons that the network file makes muscles. Off: choose them here"
        testId="layout-body-own"
      />
      {body.back && <SelectorField label="Muscles along the back" value={body.back} onChange={(back) => onChange({ back })} neurons={neurons} testId="layout-body-back" />}
      {body.belly && <SelectorField label="Muscles along the belly" value={body.belly} onChange={(belly) => onChange({ belly })} neurons={neurons} testId="layout-body-belly" />}
      <Row>
        <NumberField label="Bend" width={110} min={0.05} value={body.bend} onChange={(bend) => onChange({ bend })} help="times the usual" data-testid="layout-body-bend" />
      </Row>
    </>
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
              // (The layout's groups to start with, if it has any.)
              groups: g !== "regex" ? [] : chart.groups.length ? chart.groups : (view.groups ?? []).map((x) => ({ name: x.name, select: x.select, shared: true })),
              capture: g === "capture" ? (chart.capture ?? "^([a-z]+)") : undefined,
              neurons: g === "none" ? (chart.neurons ?? { match: { mode: "prefix", pattern: "" } }) : chart.neurons,
            })
          }
        />
        <Unlabeled className="min-w-0 flex-1">
          <p className="text-xs text-muted-foreground">{groupBy.help}</p>
        </Unlabeled>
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
        <NumberField label="Bin (ms)" width={100} min={0} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help="0: about 16 ms" />
        <NumberField label="y from" width={90} value={chart.y.min} onChange={(min) => setChart({ y: { ...chart.y, min } })} />
        <NumberField label="y to" width={90} value={chart.y.max} onChange={(max) => setChart({ y: { ...chart.y, max } })} />
        <Unlabeled>
          <Toggle label="Scale to the data" checked={chart.y.auto} onChange={(auto) => setChart({ y: { ...chart.y, auto } })} />
        </Unlabeled>
      </Row>
      )}
    </>
  );
}

const LEARNING_SHOW: { value: LearningShow; label: string; help: string }[] = [
  { value: "mean", label: "Mean weight per class", help: "A line per class: its mean weight (or, relative, its mean over its starting mean)." },
  { value: "turnover", label: "Turnover per class", help: "Two lines per class: potentiation (+) and depression (−), per synapse per second." },
  { value: "matrix", label: "Change per block", help: "A row per block (A→B), colored by log₂ of its mean weight over its start: red learned, blue unlearned." },
];

function LearningForm({ view, index, onChange, neurons }: { view: ChartView; index: number; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const chart = view.charts[index] as Extract<ChartSpec, { type: "learning" }>;
  const setChart = (patch: Partial<typeof chart>) => onChange({ ...view, charts: view.charts.map((c, i) => (i === index ? { ...chart, ...patch } : c)) });
  const show = LEARNING_SHOW.find((s) => s.value === chart.show)!;
  return (
    <>
      <Row>
        <Choice<LearningShow> label="Shows" width={220} value={chart.show} options={LEARNING_SHOW.map(({ value, label }) => ({ value, label }))} onChange={(s) => setChart({ show: s })} />
        <Unlabeled className="min-w-0 flex-1">
          <p className="text-xs text-muted-foreground">{show.help}</p>
        </Unlabeled>
      </Row>
      <p className="text-xs text-muted-foreground">Groups (e.g. assemblies): a cell goes in the first group it matches. Without groups, the classes are the populations' pairs.</p>
      <GroupsField view={view} index={index} onChange={onChange} neurons={neurons} />
      <Row>
        <NumberField label="Bin (ms)" width={100} min={1} value={chart.binMs} onChange={(binMs) => setChart({ binMs })} help={`default ${LEARNING_DEFAULT.binMs}`} />
        {chart.show === "mean" && (
          <Unlabeled>
            <Toggle label="Relative to the start" checked={chart.relative} onChange={(relative) => setChart({ relative })} />
          </Unlabeled>
        )}
        {chart.show === "matrix" && (
          <NumberField label="Colors span ± (log₂)" width={150} min={0.1} value={chart.scaleMax} onChange={(scaleMax) => setChart({ scaleMax })} help={`default ${LEARNING_DEFAULT.scaleMax} (×${2 ** LEARNING_DEFAULT.scaleMax})`} />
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
        <OptionalNumberField label="Top color (Hz)" width={130} min={0} placeholder="the data's" value={chart.scaleMax} onChange={(scaleMax) => setChart({ scaleMax })} />
        <Unlabeled>
          <Toggle label="Scale to the data" checked={chart.scaleAuto || chart.scaleMax === undefined} onChange={(scaleAuto) => setChart({ scaleAuto, scaleMax: chart.scaleMax ?? (scaleAuto ? undefined : 50) })} />
        </Unlabeled>
        <Choice<Colormap> label="Colors" width={130} value={chart.colormap} options={COLORMAP_CHOICES.map((c) => ({ value: c, label: c }))} onChange={(colormap) => setChart({ colormap })} />
      </Row>
    </>
  );
}
