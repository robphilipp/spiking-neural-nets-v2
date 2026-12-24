import { ArrowDown, ArrowUp, Plus, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NumberField, Toggle } from "@/components/kit";
import type { ChartView, StyleRule } from "../../chartView";
import { darkVariant, type Neurons, paletteColor } from "../../layoutHelpers";
import { NeuronMatchField } from "../NeuronMatchField";
import { LabelText, OptionalNumberField, Row, Unlabelled } from "./formRow";
import { LegendFields } from "./LegendFields";
import { SelectorField } from "./SelectorField";

/**
 * The layout's colour rules: each names some series (neurons, or a rate chart's groups) and gives them a colour.
 * The first rule that matches a name wins, so more specific rules go first.
 */
export function StylesForm({ view, onChange, neurons }: { view: ChartView; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const setRules = (styles: StyleRule[]) => onChange({ ...view, styles });
  const setRule = (i: number, patch: Partial<StyleRule>) => setRules(view.styles.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  const move = (i: number, by: number) => {
    const rules = [...view.styles];
    const [r] = rules.splice(i, 1);
    rules.splice(i + by, 0, r!);
    setRules(rules);
  };
  return (
    <div className="grid gap-3" data-testid="layout-styles">
      <p className="text-sm text-muted-foreground">
        Each rule colours the series whose names it matches: neurons in the raster and the 3D view, and a rate chart's lines by their group's name. The first matching rule wins,
        so put the more specific ones first. The layout's groups have their own colours (in Groups), which these rules override.
      </p>
      {view.styles.map((r, i) => (
        <div key={i} className="grid gap-2 rounded-md border p-3" data-testid="layout-style">
          <Row className="gap-2">
            <label className="grid gap-1">
              <LabelText>Colour</LabelText>
              <input
                type="color"
                className="h-8 w-12 cursor-pointer rounded-md border bg-transparent p-1"
                value={/^#[0-9a-f]{6}$/i.test(r.color ?? "") ? r.color : "#888888"}
                onChange={(e) => setRule(i, { color: e.target.value })}
              />
            </label>
            <label className="grid gap-1" title="The colour in the dark theme (empty: the same colour)">
              <LabelText>Dark theme</LabelText>
              <div className="flex gap-1">
                <Input className="w-24 font-mono text-xs" placeholder="same" value={r.darkColor ?? ""} onChange={(e) => setRule(i, { darkColor: e.target.value || undefined })} />
                {r.color && !r.darkColor && (
                  <Button variant="ghost" size="sm" onClick={() => setRule(i, { darkColor: darkVariant(r.color!) })} title="A lighter version, for a dark background">
                    Suggest
                  </Button>
                )}
              </div>
            </label>
            <OptionalNumberField label="Line width" width={90} positive placeholder="usual" value={r.width} onChange={(width) => setRule(i, { width })} title="Line width in px (rate and membrane lines); empty: the chart's usual" />
            <Unlabelled className="ml-auto">
              <Button variant="ghost" size="icon-sm" disabled={i === 0} aria-label="Move up" onClick={() => move(i, -1)}>
                <ArrowUp />
              </Button>
              <Button variant="ghost" size="icon-sm" disabled={i === view.styles.length - 1} aria-label="Move down" onClick={() => move(i, 1)}>
                <ArrowDown />
              </Button>
              <Button variant="ghost" size="icon-sm" aria-label="Remove the rule" onClick={() => setRules(view.styles.filter((_, j) => j !== i))}>
                <Trash2 />
              </Button>
            </Unlabelled>
          </Row>
          <SelectorField label="Series" value={r.select} onChange={(select) => setRule(i, { select })} neurons={neurons} testId={`layout-style-${i}`} />
        </div>
      ))}
      <Button
        variant="outline"
        size="sm"
        className="justify-self-start"
        onClick={() => setRules([...view.styles, { select: { match: { mode: "prefix", pattern: "" } }, color: paletteColor(view.styles.length) }])}
        data-testid="layout-add-style"
      >
        <Plus data-icon="inline-start" />
        Add a colour rule
      </Button>
    </div>
  );
}

/** The layout's own settings: name, time window, legends, the starting filter, and how the charts take in data. */
export function GeneralForm({ view, onChange, neurons }: { view: ChartView; onChange: (v: ChartView) => void; neurons: Neurons | null }) {
  const stream = (patch: Partial<ChartView["stream"]>) => onChange({ ...view, stream: { ...view.stream, ...patch } });
  return (
    <div className="grid gap-4" data-testid="layout-general">
      <Row>
        <label className="grid gap-1">
          <LabelText>Name</LabelText>
          <Input className="w-64" value={view.name} onChange={(e) => onChange({ ...view, name: e.target.value })} data-testid="layout-name" />
        </label>
        <OptionalNumberField
          label="Time window (s)"
          width={130}
          positive
          placeholder="the page's"
          value={view.windowMs === undefined ? undefined : view.windowMs / 1000}
          onChange={(s) => onChange({ ...view, windowMs: s === undefined ? undefined : s * 1000 })}
          title="The time charts' window; empty: not set, so the Run page keeps the window it has"
        />
        <Unlabelled>
          <Toggle label="Legends" checked={view.legend} onChange={(legend) => onChange({ ...view, legend })} title="Whether charts show a legend; a chart can say otherwise" />
        </Unlabelled>
      </Row>
      {view.legend && (
        // Where the charts' legends go, unless a chart says otherwise.
        <Row>
          <LegendFields
            layout={view.legendLayout}
            position={view.legendPosition}
            inherited={{ layout: "row", position: "below" }}
            inheritedFrom="usual"
            onChange={(patch) => onChange({ ...view, ...patch })}
            testId="layout-legend"
          />
        </Row>
      )}
      <div className="grid gap-1">
        <Toggle label="Set the page's Show neurons filter" checked={!!view.filter} onChange={(on) => onChange({ ...view, filter: on ? { mode: "prefix", pattern: "" } : undefined })} />
        {view.filter && <NeuronMatchField label="Show neurons" value={view.filter} onChange={(filter) => onChange({ ...view, filter })} neurons={neurons ?? undefined} width={320} />}
        <p className="text-xs text-muted-foreground">For a raster that doesn't choose its own neurons.</p>
      </div>
      <div className="grid gap-2">
        <h3 className="text-sm font-medium">How the charts take in data</h3>
        <p className="text-xs text-muted-foreground">An empty setting isn't set: the Run page keeps the value it has.</p>
        <Row>
          <OptionalNumberField label="Buffering (ms)" width={120} min={0} placeholder="the page's" value={view.stream.bufferMs} onChange={(bufferMs) => stream({ bufferMs })} />
          <OptionalNumberField label="Update rate (ms)" width={130} min={16} placeholder="the page's" value={view.stream.updateMs} onChange={(updateMs) => stream({ updateMs })} />
          <OptionalNumberField
            label="Keep (s)"
            width={100}
            positive
            placeholder="the page's"
            value={view.stream.keepMs === undefined ? undefined : view.stream.keepMs / 1000}
            onChange={(s) => stream({ keepMs: s === undefined ? undefined : s * 1000 })}
          />
          <Unlabelled>
            <Toggle label="Cadence" checked={!!view.stream.cadence} onChange={(cadence) => stream({ cadence })} title="Move the time axes every display frame, so charts scroll smoothly" />
          </Unlabelled>
        </Row>
      </div>
    </div>
  );
}
