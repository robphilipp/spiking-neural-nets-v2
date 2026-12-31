import { History } from "lucide-react";
import { Button } from "@/components/ui/button";
import { inUse } from "../machines";
import { type RunFailure, useSettings } from "../store";

/** After a failure: what happened, and going on from the run's last save, on `shards` shards here (and the machines in
 *  use). */
export function FailedRun({ failure, shards, busy, onGoOn }: { failure: RunFailure; shards: number; busy: boolean; onGoOn: () => void }) {
  const { message, goOnFromMs } = failure;
  const machines = useSettings((s) => inUse(s.machines).length);
  const on = `on ${shards} shard${shards === 1 ? "" : "s"}${machines ? ` here and ${machines} other machine${machines === 1 ? "" : "s"}` : ""}`;
  return (
    <div role="alert" data-testid="failed-run" className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-md border border-destructive/50 bg-destructive/10 px-3 py-2 text-sm">
      <span className="min-w-0 flex-1 wrap-anywhere">
        The run failed: {message}
        {goOnFromMs === null && (
          <span className="text-muted-foreground"> There's no save of it to go on from, so it has to start again: build the network. (A run can save itself: Save every … min, below.)</span>
        )}
      </span>
      {goOnFromMs !== null && (
        <Button
          size="sm"
          disabled={busy}
          data-testid="go-on"
          onClick={onGoOn}
          title={`Goes on from the run's last save ${on} (the Run page's and Settings' choices), without those that don't answer. What it did after that it does again, and its recording goes on from there, too. Input from sensors isn't repeated`}
        >
          <History data-icon="inline-start" />
          Go on from {(goOnFromMs / 1000).toFixed(1)} s
        </Button>
      )}
    </div>
  );
}
