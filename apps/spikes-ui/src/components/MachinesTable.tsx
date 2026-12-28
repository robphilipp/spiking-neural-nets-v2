import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Field, Notice, NumberField } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { cn } from "@/lib/utils";
import { colorOf, inUse, LEAST_MAIN, type Machine, mainShare, nameProblem, PARTITIONS, parseMachines, partitionsOf, shardsOf, withEqual, withRoom } from "../machines";
import { runSettingsChanged, updateSettings, useProject, useSettings } from "../store";
import { inTauri } from "../tauriClient";

/** Text that applies when it's done: on leaving the field, or with Enter. While `problem` finds something wrong with it, the
 *  field shows that; left like that, it goes back to what it was. */
function TextField({
  value,
  onDone,
  problem = () => null,
  ...field
}: {
  label: string;
  value: string;
  onDone: (value: string) => void;
  problem?: (value: string) => string | null;
  placeholder?: string;
  className?: string;
  "data-testid"?: string;
}) {
  const [text, setText] = useState(value);
  const [shown, setShown] = useState(value);
  if (value !== shown) {
    setShown(value);
    setText(value);
  }
  const wrong = problem(text.trim());
  return (
    <Field
      hideLabel
      value={text}
      error={wrong !== null}
      title={wrong ?? undefined}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => {
        // (What it's changed to comes back as `value`.)
        setText(value);
        if (wrong === null && text.trim() !== value) onDone(text.trim());
      }}
      onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      {...field}
    />
  );
}

const addressProblem = (text: string) => parseMachines(text).map((m) => nameProblem(m.name)).find((p) => p !== null) ?? null;

const shardsProblem = (text: string) => {
  const n = Number(text);
  return text === "" || (Number.isInteger(n) && n >= 1 && n <= PARTITIONS) ? null : `A whole number from 1 to ${PARTITIONS}, or empty for one per fast core`;
};

/** How many partitions each of a machine's shards runs. */
function perShard(partitions: number, shards: number): string {
  const least = Math.floor(partitions / shards);
  return partitions % shards === 0 ? `${least} per shard` : `${least}–${least + 1} per shard`;
}

const percent = (share: number) => Number(share.toFixed(1));

/** The nearest shares (%) of which a machine's shards get equal numbers of partitions, if this isn't one. */
function evenAt(partitions: number, shards: number, most: number): string | null {
  if (partitions % shards === 0) return null;
  const below = Math.floor(partitions / shards) * shards;
  return [below, below + shards].filter((n) => n >= shards && n <= most).map((n) => `${percent((100 * n) / PARTITIONS)}%`).join(" or ") || null;
}

const Swatch = ({ color }: { color: string | undefined }) => <span aria-hidden className="inline-block size-2.5 shrink-0 rounded-[2px]" style={{ background: color ?? "transparent" }} />;

/** The machines networks are spread over, this one first: where they are, their shards, and how much of the network each
 *  runs. `mainCores`: this one's fast cores, if known. */
export function MachinesTable({ mainCores }: { mainCores: number | null }) {
  const machines = useSettings((s) => s.machines);
  const server = useSettings((s) => s.server);
  const shards = useProject((s) => s.project.run.shards);
  const used = inUse(machines);
  const partitions = partitionsOf(machines);
  const change = (i: number, to: Partial<Machine>) => updateSettings({ machines: withRoom(machines.map((m, k) => (k === i ? { ...m, ...to } : m)), [i]) });
  /** An address, with the name before it (`name=host:port`) if given, or several, comma-separated. */
  const addressed = (i: number, text: string) => {
    const [first, ...more] = parseMachines(text);
    const m = { ...machines[i]!, address: first?.address ?? "", name: first?.name || machines[i]!.name, cores: null };
    updateSettings({ machines: withRoom(machines.flatMap((old, k) => (k === i ? [m, ...more] : [old])), [i]) });
  };

  const theirs = shardsOf(machines, shards);
  const rows = [
    { name: "main", shards, partitions: partitions[0]! },
    ...used.map((m, i) => ({ name: m.name || m.address, shards: theirs[i]!, partitions: partitions[i + 1]! })),
  ];
  const tooFew = rows.filter((r) => r.partitions < r.shards);
  const rest = mainShare(machines);
  const equal = used.every((m) => Math.abs(m.share - rest) < 0.2);
  const division = (row: (typeof rows)[number] | undefined, most?: number) => {
    const even = row && most !== undefined ? evenAt(row.partitions, row.shards, most) : null;
    return (
      <TableCell className={cn("text-sm whitespace-nowrap tabular-nums", row && row.partitions < row.shards ? "text-destructive" : "text-muted-foreground")} data-testid="machine-partitions">
        {row ? `${row.partitions} · ${perShard(row.partitions, row.shards)}` : "not used"}
        {even && ` (even at ${even})`}
      </TableCell>
    );
  };

  return (
    <div className="flex flex-col gap-2">
      {used.length > 0 && (
        <div className="flex h-3 w-full gap-px overflow-hidden rounded-sm" role="img" aria-label={rows.map((r, i) => `${r.name}: ${percent(i === 0 ? rest : used[i - 1]!.share)}%`).join(", ")} data-testid="machines-bar">
          {rows.map((r, i) => (
            <div key={i} title={`${r.name}: ${percent(i === 0 ? rest : used[i - 1]!.share)}%`} style={{ flexGrow: Math.max(0, r.partitions), flexBasis: 0, background: colorOf(i) }} />
          ))}
        </div>
      )}
      <Table data-testid="machines">
        <TableHeader>
          <TableRow>
            <TableHead title="Whether the next build uses it">Use</TableHead>
            <TableHead title="A network can pin neurons to a machine by its name (node=…)">Name</TableHead>
            <TableHead className="w-full min-w-44">Address</TableHead>
            <TableHead className="min-w-20" title="Worker threads. Empty: one per fast core of the machine (a Mac's efficiency cores don't count: every shard waits for the slowest)">
              Shards
            </TableHead>
            <TableHead className="min-w-24" title="How much of the network it runs. main runs what the other machines don't">
              Share (%)
            </TableHead>
            <TableHead title={`A network is divided into ${PARTITIONS} partitions of about equal work, and shares are rounded to whole ones. A machine's shards get equal numbers of them, as far as they go: every shard waits for the busiest one, so shares that divide evenly are best`}>
              Partitions
            </TableHead>
            <TableHead />
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow data-testid="machine">
            <TableCell>
              <Checkbox checked disabled aria-label="Use main" />
            </TableCell>
            <TableCell className="text-sm">
              <span className="flex items-center gap-2">
                <Swatch color={used.length > 0 ? colorOf(0) : undefined} />
                main
              </span>
            </TableCell>
            <TableCell className="text-sm text-muted-foreground">{inTauri() && !server ? "this computer" : "the engine"}</TableCell>
            <TableCell>
              <NumberField
                label="Shards of main"
                hideLabel
                integer
                min={1}
                max={PARTITIONS}
                value={shards}
                onChange={(v) => runSettingsChanged({ shards: v })}
                title="The Run page's shards"
                data-testid="machine-shards"
              />
              {mainCores !== null && mainCores !== shards && (
                <div className="mt-1 text-xs whitespace-nowrap text-muted-foreground" title="How many shards suit it: one per fast core" data-testid="main-cores">
                  {mainCores} fast {mainCores === 1 ? "core" : "cores"}
                </div>
              )}
            </TableCell>
            <TableCell className="text-sm whitespace-nowrap tabular-nums" title="What the other machines leave" data-testid="main-share">
              <span className="font-medium">{percent(rest)}</span> <span className="text-muted-foreground">{used.length > 0 ? "the rest" : "all"}</span>
            </TableCell>
            {division(rows[0])}
            <TableCell />
          </TableRow>
          {machines.map((m, i) => {
            const name = m.name || m.address || `machine ${i + 1}`;
            const row = used.includes(m) ? rows[used.indexOf(m) + 1] : undefined;
            return (
              <TableRow key={i} data-testid="machine">
                <TableCell>
                  <Checkbox checked={m.on} onCheckedChange={(on) => change(i, { on: on === true })} aria-label={`Use ${name}`} data-testid="machine-use" />
                </TableCell>
                <TableCell className="min-w-68">
                  <div className="flex items-center gap-2">
                    <Swatch color={row && colorOf(used.indexOf(m) + 1)} />
                    <TextField className="flex-1" label={`Name of ${name}`} value={m.name} problem={nameProblem} onDone={(text) => change(i, { name: text })} placeholder="none" data-testid="machine-name" />
                  </div>
                </TableCell>
                <TableCell>
                  <TextField label={`Address of ${name}`} value={m.address} problem={addressProblem} onDone={(text) => addressed(i, text)} placeholder="host:port" data-testid="machine-address" />
                </TableCell>
                <TableCell>
                  <TextField
                    label={`Shards of ${name}`}
                    value={m.shards === null ? "" : String(m.shards)}
                    problem={shardsProblem}
                    onDone={(text) => change(i, { shards: text === "" ? null : Number(text) })}
                    placeholder={String(row?.shards ?? m.cores ?? shards)}
                    data-testid="machine-shards"
                  />
                </TableCell>
                <TableCell>
                  {row ? (
                    <NumberField
                      label={`Share of ${name} (%)`}
                      hideLabel
                      min={1}
                      // (main keeps some.)
                      max={percent(m.share + rest - LEAST_MAIN)}
                      decimals={1}
                      value={m.share}
                      onChange={(share) => change(i, { share })}
                      data-testid="machine-share"
                    />
                  ) : (
                    <Field label={`Share of ${name} (%)`} hideLabel disabled value={m.share ? percent(m.share) : ""} data-testid="machine-share" />
                  )}
                </TableCell>
                {division(row, (row?.partitions ?? 0) + partitions[0]! - 1)}
                <TableCell>
                  <Button variant="ghost" size="icon" title={`Remove ${name}`} aria-label={`Remove ${name}`} onClick={() => updateSettings({ machines: machines.filter((_, k) => k !== i) })} data-testid="remove-machine">
                    <Trash2 />
                  </Button>
                </TableCell>
              </TableRow>
            );
          })}
        </TableBody>
      </Table>
      {tooFew.map((r) => (
        <Notice key={r.name} tone="warning">
          {r.name} gets {r.partitions} of the {PARTITIONS} partitions, too few for its {r.shards} shards: give it a larger share or fewer shards.
        </Notice>
      ))}
      <div className="flex gap-2">
        <Button
          variant="outline"
          size="sm"
          onClick={() => updateSettings({ machines: [...machines, { name: "", address: "", shards: null, cores: null, share: 0, on: true }] })}
          data-testid="add-machine"
        >
          <Plus data-icon="inline-start" />
          Add a machine
        </Button>
        {!equal && (
          <Button variant="outline" size="sm" onClick={() => updateSettings({ machines: withEqual(machines) })} data-testid="equal-shares">
            Equal shares
          </Button>
        )}
      </div>
      <p className="text-xs text-muted-foreground">
        Spreads networks over other machines: give the address of each one's node agent (spikes-server --node --listen host:port). Name one to run there the neurons a network pins to that node
        (node=camera). Give a faster machine a larger share: after a run, the cluster panel on the Run page suggests one. Results don't depend on the shares, unless there's a shortest delay between nodes or the network pins neurons. Applies at the next build.
      </p>
    </div>
  );
}
