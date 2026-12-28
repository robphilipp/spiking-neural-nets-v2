import type { NodeCheck } from "@spikes/client";
import { RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";
import { Notice } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { useConnection } from "../connection";
import { inUse, networkLimit, withCores } from "../machines";
import { updateSettings, useSettings } from "../store";
import { PingChart } from "./PingChart";

const times = (x: number) => `${x < 0.1 ? x.toFixed(3) : x < 10 ? x.toFixed(2) : Math.round(x)}×`;

/** Measures the network to each machine in use, whenever they change, and says how much waiting for it slows a run down:
 *  whether a machine can help at all shows before anything is built on it. The machines also say how many fast cores they
 *  have, which is remembered with them; `onMainCores` gets the engine's own. */
export function NetworkCheck({ onMainCores }: { onMainCores: (cores: number) => void }) {
  const { client } = useConnection();
  const machines = useSettings((s) => s.machines);
  const nodeDelayMs = useSettings((s) => s.nodeDelayMs);
  const used = inUse(machines);
  const addresses = used.map((m) => m.address).join();
  /** The checks, of these machines. */
  const [found, setFound] = useState<{ addresses: string; checks: NodeCheck[] } | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    if (!client || addresses === "") return;
    let live = true;
    setChecking(true);
    setFailed(null);
    client
      .checkNodes(addresses.split(","))
      .then(({ checks, cores }) => {
        if (!live) return;
        setFound({ addresses, checks });
        onMainCores(cores);
        const at = addresses.split(",");
        const known = new Map(checks.flatMap((c, i) => (c.cores === null ? [] : [[at[i]!, c.cores] as const])));
        const { machines } = useSettings.getState();
        const now = withCores(machines, known);
        if (now !== machines) updateSettings({ machines: now });
      })
      .catch((e: unknown) => live && setFailed(e instanceof Error ? e.message : String(e)))
      .finally(() => live && setChecking(false));
    return () => {
      live = false;
    };
  }, [client, addresses, again, onMainCores]);

  if (!client || used.length === 0) return null;
  const checks = found?.addresses === addresses ? found.checks : [];
  const trips = checks.flatMap((c) => (c.roundTripMs === null ? [] : [c.roundTripMs]));
  // Every check-in waits for the slowest to reach.
  const slowest = trips.length > 0 ? Math.max(...trips) : null;
  // Without a floor, it's up to the network: 1 ms is an example.
  const delay = nodeDelayMs > 0 ? nodeDelayMs : 1;
  const limit = slowest === null ? null : networkLimit(slowest, delay);
  const name = (i: number) => used[i]!.name || used[i]!.address;
  return (
    <div className="flex flex-col gap-2" data-testid="network-check">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
        <span title="How long a message to the machine and its answer take, on average (and the slowest), from the engine's machine. Each dot is one message, the first at the top; the line is the average">
          Network round trip
        </span>
        {checking && <span className="text-muted-foreground">measuring…</span>}
        <Button variant="ghost" size="sm" disabled={checking} onClick={() => setAgain(again + 1)} data-testid="check-again">
          <RefreshCw data-icon="inline-start" />
          Measure again
        </Button>
      </div>
      {checks.length > 0 && <PingChart nodes={checks.map((check, i) => ({ name: name(i), check }))} />}
      {failed !== null && <Notice tone="warning">The network couldn't be measured: {failed}</Notice>}
      {checks.map(
        (c, i) =>
          c.error !== null && (
            <Notice key={i} tone="warning" data-testid="machine-unreachable">
              {name(i)} can't be used now: {c.error}.{!c.error.includes("version") && " Is its node agent running there (spikes-server --node --listen host:port)?"}
            </Notice>
          ),
      )}
      {limit && (
        <Notice tone={limit.speed < 1 ? "warning" : "info"} data-testid="network-limit">
          {nodeDelayMs > 0 ? `With a shortest delay of ${nodeDelayMs} ms between nodes` : "With a network whose shortest delay between nodes is 1 ms"}, they check in with each other{" "}
          {Math.round(limit.checkIns).toLocaleString()} times per simulated second. Over this network, a run in lockstep can then go at {times(limit.speed)} real time at most, however fast the machines are.
          If main alone runs it faster than that, adding a machine makes it slower.
          {limit.speed < 1 && ` ${delay < 10 ? "A longer shortest delay (below) raises the limit; so does a faster connection, such as a cable instead of Wi-Fi." : "A faster connection, such as a cable instead of Wi-Fi, raises the limit."}`} This counts only the network: a slow machine can hold the others back too, which the cluster panel on the Run page shows after a run.
        </Notice>
      )}
    </div>
  );
}
