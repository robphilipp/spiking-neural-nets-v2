import { NumberField, Toggle } from "@/components/kit";
import { LEAST_SAVE_EVERY_MIN } from "../project";

/** Has runs save themselves every so many minutes (`everyMin`; null: they don't, and it would be `usual`); and when this one
 *  last did, in simulated ms. */
export function AutoSave({ everyMin, usual, savedMs, onChange }: { everyMin: number | null; usual: number; savedMs: number | null; onChange: (everyMin: number | null) => void }) {
  const on = everyMin !== null;
  return (
    <>
      <Toggle
        label={on ? "Save every" : `Save every ${usual} min`}
        checked={on}
        onChange={(on) => onChange(on ? usual : null)}
        testId="auto-save"
        title="The run saves itself so often, and goes on: if a machine fails, the run can go on from its last save, and if the app does, you can continue from there (on the Recordings page). The run waits while it's saved. The last two of these saves are kept"
      />
      {on && (
        <NumberField label="Minutes" width={80} min={LEAST_SAVE_EVERY_MIN} value={everyMin} onChange={onChange} title="How long the run goes on from one save to the next, in real time" />
      )}
      {savedMs !== null && (
        <span className="pb-2 text-xs text-muted-foreground tabular-nums" data-testid="saved-itself">
          Saved at {(savedMs / 1000).toFixed(2)} s
        </span>
      )}
    </>
  );
}
