import type { Network } from "@spikes/client";
import { Choice, NumberField, Row, Toggle } from "@/components/kit";
import { ANY_POPULATION, LEAST_AFTER, LEAST_HZ, type MomentSettings, type MomentsSaved, momentsText } from "../moments";

/** The choice of the whole network (not a name that a population can have, nor empty, which a select can't have). */
const WHOLE = "**";

/** Has runs save moments by themselves: when, and how much of them; and what the run has saved. */
export function MomentsRow({ settings, saved, network, onChange }: { settings: MomentSettings; saved: MomentsSaved; network: Network | null; onChange: (settings: MomentSettings) => void }) {
  const populations = [...new Set(network?.neurons.map((n) => n.population).filter(Boolean))];
  // (The one that is set may be of another network of the project.)
  const chosen = settings.population;
  if (chosen !== null && chosen !== ANY_POPULATION && !populations.includes(chosen)) populations.push(chosen);
  const change = (part: Partial<MomentSettings>) => onChange({ ...settings, ...part });
  const text = momentsText(saved);
  return (
    <Row data-testid="moments">
      <Toggle
        label="Save bursts"
        checked={settings.on}
        onChange={(on) => change({ on })}
        testId="save-bursts"
        title="Save a recording of the spikes around each burst (when neurons begin to fire fast), without recording the whole run. See the Recordings page"
      />
      {settings.on && (
        <>
          <NumberField
            label="Above (Hz)"
            width={90}
            min={LEAST_HZ}
            value={settings.aboveHz}
            onChange={(aboveHz) => change({ aboveHz })}
            title="A burst begins when the mean rate per neuron, over 100 ms, gets this high. The next one can begin after a second below it"
          />
          <Choice
            label="Rate of"
            width={170}
            value={chosen ?? WHOLE}
            options={[{ value: WHOLE, label: "whole network" }, { value: ANY_POPULATION, label: "any population" }, ...populations.map((p) => ({ value: p, label: p }))]}
            onChange={(p) => change({ population: p === WHOLE ? null : p })}
            testId="moments-population"
          />
          <NumberField label="From before it (s)" width={110} min={0} value={settings.beforeS} onChange={(beforeS) => change({ beforeS })} title="How much to save from before the burst" />
          <NumberField label="To after it (s)" width={110} min={LEAST_AFTER} value={settings.afterS} onChange={(afterS) => change({ afterS })} title="How much to save from its beginning on" />
        </>
      )}
      {text && (
        <span className="pb-2 text-xs text-muted-foreground tabular-nums" data-testid="moments-saved">
          {text}
        </span>
      )}
    </Row>
  );
}
