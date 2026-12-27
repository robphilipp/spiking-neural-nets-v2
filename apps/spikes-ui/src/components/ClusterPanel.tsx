import type { Cluster, ProtocolClient } from "@spikes/client";
import { useEffect, useState } from "react";
import { type Busy, busyOf } from "@/busy";
import { Heading, Notice, Panel, Toggle } from "@/components/kit";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";

function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

/** Auto slowdown keeps nodes closer than this, but for the first moments of a burst of activity. */
const FAR_BEHIND_MS = 100;
const behindText = (ms: number | null) => (ms === null ? "—" : ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`);

const percent = (share: number | undefined) => (share === undefined ? "—" : `${Math.round(100 * share)}%`);

/** A session built on node agents: its nodes, how busy they are, their traffic and how timely spikes are between them, refreshed every
 *  second; and whether runs keep the nodes in lockstep. */
export function ClusterPanel({
  client,
  session,
  running,
  lockstep,
  onLockstep,
}: {
  client: ProtocolClient;
  session: number;
  running: boolean;
  lockstep: boolean;
  onLockstep: (lockstep: boolean) => void;
}) {
  const [cluster, setCluster] = useState<Cluster | null>(null);
  /** How busy each node is: over the last second or so while running, over the whole run once it has ended. */
  const [busy, setBusy] = useState<(Busy | null)[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    let last: Cluster["nodes"] = [];
    let shown: (Busy | null)[] = [];
    const poll = () =>
      client
        .getCluster(session)
        .then((c) => {
          if (!live) return;
          shown = c.nodes.map((n, i) => busyOf(n, running ? last[i] : undefined) ?? (running ? (shown[i] ?? null) : null));
          last = c.nodes;
          setCluster(c);
          setBusy(shown);
          setError(null);
        })
        .catch((e: unknown) => live && setError(e instanceof Error ? e.message : String(e)));
    void poll();
    const timer = running ? setInterval(poll, 1000) : undefined;
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [client, session, running]);

  if (error) return <Notice tone="warning">Cluster: {error}</Notice>;
  if (!cluster) return null;
  const muted = "text-sm text-muted-foreground";
  return (
    <Panel data-testid="cluster">
      <div className="flex flex-wrap items-center gap-x-6 gap-y-1">
        <Heading>Cluster · {cluster.nodes.length} nodes</Heading>
        <span className={muted} title="How often the nodes have checked in with each other: once per shortest delay between them (Settings › Cluster can make it longer)">
          {cluster.rounds.toLocaleString()} check-ins
        </span>
        {cluster.nodeDelayMs > 0 && (
          <span className={muted} title="Connections between neurons on different nodes take at least this long (Settings › Cluster, when it was built)" data-testid="cluster-node-delay">
            ≥ {cluster.nodeDelayMs} ms between nodes
          </span>
        )}
        <span className={muted} title="Wall time the coordinator waited for the other nodes">
          waited {(cluster.waitedMs / 1000).toFixed(2)} s
        </span>
        <span className={muted}>{cluster.received.toLocaleString()} events received</span>
        <span className={cluster.late > 0 ? "text-sm text-warning" : muted} title="Spikes that arrived after their time and were delivered late">
          {cluster.late.toLocaleString()} late
        </span>
        <div className="flex-1" />
        <Toggle
          label="Lockstep (exact)"
          checked={lockstep}
          disabled={running}
          onChange={onLockstep}
          testId="lockstep"
          title="On: the nodes wait for each other, so no spike is late and runs repeat exactly. Off: each node follows its copy of the clock (faster over a network); spikes that arrive late are delivered late and counted below. Use Auto slowdown with it, unless every node can keep up. Runs as fast as possible always use lockstep."
        />
      </div>
      {cluster.failure && <Notice tone="error">The cluster failed: {cluster.failure}</Notice>}
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Node</TableHead>
            <TableHead>Address</TableHead>
            <TableHead className="text-right" title="How much of the time the node's shards worked, on average, rather than waiting for other shards or nodes, or for the clock">
              Busy
            </TableHead>
            <TableHead className="text-right" title="The shard that worked the most: everyone waits for it">
              Busiest shard
            </TableHead>
            {!cluster.lockstep && (
              <TableHead className="text-right" title="How far the node is behind the clock, in real time. If it keeps growing, the node can't keep up, and spikes between it and the others are later and later: Auto slowdown slows them all down to it">
                Behind
              </TableHead>
            )}
            <TableHead className="text-right">Events sent to it</TableHead>
            <TableHead className="text-right">Data sent to it</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {cluster.nodes.map((n, i) => (
            <TableRow key={i} data-testid="cluster-node">
              <TableCell>{i}</TableCell>
              <TableCell>{n.address}</TableCell>
              <TableCell className="text-right tabular-nums" data-testid="cluster-busy">
                {percent(busy[i]?.average)}
              </TableCell>
              <TableCell className="text-right tabular-nums" data-testid="cluster-busiest">
                {percent(busy[i]?.busiest)}
              </TableCell>
              {!cluster.lockstep && (
                <TableCell className={(n.behindMs ?? 0) > FAR_BEHIND_MS ? "text-right tabular-nums text-warning" : "text-right tabular-nums"} data-testid="cluster-behind">
                  {behindText(n.behindMs)}
                </TableCell>
              )}
              <TableCell className="text-right">{i === 0 ? "—" : n.eventsSent.toLocaleString()}</TableCell>
              <TableCell className="text-right">{i === 0 ? "—" : bytes(n.bytesSent)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <p className="text-xs text-muted-foreground">
        {running ? "Busy: over the last second." : "Busy: over the whole run."} The node with the busiest shard holds the others back. If none is close to 100%, the
        nodes are mostly waiting for the network or the clock.
      </p>
      {!cluster.lockstep && cluster.links.length > 0 && (
        <div>
          <Heading className="mb-1">Timeliness (best effort)</Heading>
          <Table data-testid="cluster-links">
            <TableHeader>
              <TableRow>
                <TableHead>Link</TableHead>
                <TableHead className="text-right">Spikes</TableHead>
                <TableHead className="text-right">Late</TableHead>
                <TableHead className="text-right">p99 lateness</TableHead>
                <TableHead className="text-right">Max lateness</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {cluster.links
                .filter((l) => l.events > 0)
                .map((l) => (
                  <TableRow key={`${l.from}-${l.to}`} data-testid="cluster-link">
                    <TableCell>
                      {l.from} → {l.to}
                    </TableCell>
                    <TableCell className="text-right">{l.events.toLocaleString()}</TableCell>
                    <TableCell className={l.late > 0 ? "text-right text-warning" : "text-right"}>{((100 * l.late) / l.events).toFixed(1)}%</TableCell>
                    <TableCell className="text-right">{l.p99LateMs.toFixed(2)} ms</TableCell>
                    <TableCell className="text-right">{l.maxLateMs.toFixed(2)} ms</TableCell>
                  </TableRow>
                ))}
            </TableBody>
          </Table>
          <p className="text-xs text-muted-foreground">Slower runs give spikes more time to cross: lateness falls as the speed drops. A shortest delay between nodes (Settings › Cluster) helps too.</p>
        </div>
      )}
    </Panel>
  );
}
