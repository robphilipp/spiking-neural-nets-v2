import type { Cluster, ProtocolClient } from "@spikes/client";
import { type ReactNode, useEffect, useState } from "react";
import { type Busy, busyOf } from "@/busy";
import { Heading, Notice, Panel, Toggle } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { inUse, mainShards, PARTITIONS, partitionsOf, shardsOf, suggestSplit, withPartitions } from "@/machines";
import { updateSettings, useEngine, useProject, useSession, useSettings } from "@/store";

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 ** 2) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1)} MB`;
  return `${(n / 1024 ** 3).toFixed(2)} GB`;
}

/** Auto slowdown keeps nodes closer than this, but for the first moments of a burst of activity. */
const FAR_BEHIND_MS = 100;
const behindText = (ms: number | null) => (ms === null ? "—" : ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`);

const percent = (share: number | undefined) => (share === undefined ? "—" : `${Math.round(100 * share)}%`);

const shareText = (partitions: number) => `${Math.round((1000 * partitions) / PARTITIONS) / 10}%`;

const Advice = ({ children }: { children: ReactNode }) => (
  <p className="text-sm text-muted-foreground" data-testid="cluster-suggestion">
    {children}
  </p>
);

/** After a run: how the network could be divided better between the nodes, by where the activity was and how fast each
 *  is, and a button to do that at the next build. */
function Suggestion({ cluster }: { cluster: Cluster }) {
  const machines = useSettings((s) => s.machines);
  const shards = useProject((s) => s.project.run.shards);
  const cores = useEngine((s) => s.cores);
  const s = suggestSplit(cluster);
  if (!s) {
    return <Advice>{cluster.nodes.some((n) => n.runMs > 0) ? "The last run had too little to do to say whether another split between the nodes would be faster." : "After a run, this says whether another split between the nodes would be faster."}</Advice>;
  }
  if (s.kind !== "split") {
    return (
      <Advice>
        {s.kind === "fits"
          ? "The split fits where the activity was and how fast the nodes are."
          : s.kind === "alone"
            ? `Node 0 alone would be about as fast, or faster: ${
                s.waiting
                  ? `waiting for the network between the machines costs more than the other${cluster.nodes.length > 2 ? "s help" : " helps"}. A longer shortest delay between nodes (Settings › Cluster) needs less waiting.`
                  : `the other${cluster.nodes.length > 2 ? "s are" : " is"} too slow to help.`
              }`
            : `Another split would suit where the activity was, but the network pins ${Math.round(100 * cluster.nodes[s.node]!.pinned)}% of its work to node ${s.node}, and shares don't move pinned neurons. Take node=… out of the network to divide it by share.`}
      </Advice>
    );
  }
  const used = inUse(machines);
  const sameNodes = used.map((m) => m.address).join() === cluster.nodes.slice(1).map((n) => n.address).join();
  // Their shards may have been changed since: each needs a partition.
  const divided = withPartitions(machines, s.partitions);
  const main = mainShards(shards, divided, cores);
  const crowded = [main, ...shardsOf(divided, main)].findIndex((n, i) => n > (s.partitions[i] ?? 0));
  const set = sameNodes && partitionsOf(machines).join() === s.partitions.join();
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm" data-testid="cluster-suggestion">
      <span>
        <span className="font-medium">Suggested split: {s.partitions.map(shareText).join(" / ")}.</span> By where the activity was and how fast each node worked
        on it, this could run up to {s.faster.toFixed(1)}× as fast
        {cluster.flatOut ? "." : ", less what waiting for the network costs. (A run as fast as possible, without a pause, counts that too.)"}
        {s.unsure !== null && ` Node ${s.unsure} had too little to do to tell how fast it is, so this takes it to be as fast as the others: look again after the next run.`}
      </span>
      {sameNodes && crowded >= 0 ? (
        <span className="text-muted-foreground">
          Node {crowded} is set to more shards now than the {s.partitions[crowded]} partitions this gives it: give it fewer in Settings › Cluster.
        </span>
      ) : set ? (
        <span className="text-muted-foreground">Set: the next build uses it.</span>
      ) : (
        sameNodes && (
          <Button variant="outline" size="sm" onClick={() => updateSettings({ machines: withPartitions(machines, s.partitions) })} title="Sets the shares in Settings › Cluster" data-testid="use-suggestion">
            Use it at the next build
          </Button>
        )
      )}
    </div>
  );
}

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
  /** `cluster` is from after the run: the nodes have reported all of it. */
  const [ended, setEnded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const build = useSession((s) => s.build);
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
          setEnded(!running);
          setError(null);
        })
        .catch((e: unknown) => live && setError(e instanceof Error ? e.message : String(e)));
    void poll();
    const timer = running ? setInterval(poll, 1000) : undefined;
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [client, session, running, build]);

  if (error) return <Notice tone="warning">Cluster: {error}</Notice>;
  if (!cluster) return null;
  const muted = "text-sm text-muted-foreground";
  return (
    <Panel data-testid="cluster">
      <div className="flex flex-wrap items-center gap-x-6 gap-y-1">
        <Heading>Cluster · {cluster.nodes.length} nodes</Heading>
        <span className={muted} title="How often the nodes checked in with each other in this run, or the last one: once per shortest delay between them (Settings › Cluster can make it longer)">
          {cluster.rounds.toLocaleString()} check-ins
        </span>
        {cluster.nodeDelayMs > 0 && (
          <span className={muted} title="Connections between neurons on different nodes take at least this long (Settings › Cluster, when it was built)" data-testid="cluster-node-delay">
            ≥ {cluster.nodeDelayMs} ms between nodes
          </span>
        )}
        <span
          className={muted}
          title="How long the coordinator waited for the other nodes in this run, or the last one: for the network between them, and otherwise for them to finish their part"
          data-testid="cluster-waited"
        >
          waited {(cluster.waitedMs / 1000).toFixed(2)} s{cluster.lockstep && cluster.waitedMs > 0 && `, ${(Math.min(cluster.networkMs, cluster.waitedMs) / 1000).toFixed(2)} s of it for the network`}
        </span>
        <span className={muted} title="Spikes and other events from the other nodes, in this run or the last one">
          {cluster.received.toLocaleString()} events received
        </span>
        <span className={cluster.late > 0 ? "text-sm text-warning" : muted} title="Spikes that arrived after their time and were delivered late, since the network was built">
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
            <TableHead className="text-right" title="How much of the network it runs (Settings › Cluster, when it was built)">
              Share
            </TableHead>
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
              <TableCell className="text-right tabular-nums" title={`${n.partitions} of ${PARTITIONS} partitions, on ${n.shardsWaitedMs.length || "its"} shards`} data-testid="cluster-share">
                {shareText(n.partitions)}
              </TableCell>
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
      {running ? <Advice>When the run has ended (Stop ends a paused one), this says whether another split between the nodes would be faster.</Advice> : ended && <Suggestion cluster={cluster} />}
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
