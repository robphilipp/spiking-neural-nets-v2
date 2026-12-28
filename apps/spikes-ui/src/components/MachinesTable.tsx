import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Field, Notice, NumberField } from "@/components/kit";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { cn } from "@/lib/utils";
import { inUse, type Machine, nameProblem, PARTITIONS, parseMachines, percentOf, shareOut, withPercent, withShares } from "../machines";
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
  return text === "" || (Number.isInteger(n) && n >= 1 && n <= PARTITIONS) ? null : `A whole number from 1 to ${PARTITIONS}, or empty for as many as on this machine`;
};

/** How many partitions each of a machine's shards runs. */
function perShard(partitions: number, shards: number): string {
  const least = Math.floor(partitions / shards);
  return partitions % shards === 0 ? `${least} per shard` : `${least}–${least + 1} per shard`;
}

/** The machines networks are spread over, this one first: where they are, their shards, and how much of the network each
 *  runs. */
export function MachinesTable() {
  const mainShare = useSettings((s) => s.mainShare);
  const machines = useSettings((s) => s.machines);
  const server = useSettings((s) => s.server);
  const shards = useProject((s) => s.project.run.shards);
  const all = { mainShare, machines };
  const used = inUse(machines);
  const partitions = shareOut([mainShare, ...used.map((m) => m.share)]);
  const change = (i: number, to: Partial<Machine>) => updateSettings({ machines: machines.map((m, k) => (k === i ? { ...m, ...to } : m)) });
  /** An address, with the name before it (`name=host:port`) if given, or several, comma-separated. */
  const addressed = (i: number, text: string) => {
    const [first, ...more] = parseMachines(text, machines[i]!.share);
    const m = { ...machines[i]!, address: first?.address ?? "", name: first?.name || machines[i]!.name };
    updateSettings({ machines: machines.flatMap((old, k) => (k === i ? [m, ...more] : [old])) });
  };

  const rows = [
    { name: "main", shards, partitions: partitions[0]! },
    ...used.map((m, i) => ({ name: m.name || m.address, shards: m.shards ?? shards, partitions: partitions[i + 1]! })),
  ];
  const tooFew = rows.filter((r) => r.partitions < r.shards);
  const equal = used.every((m) => Math.abs(m.share - mainShare) < 1e-6 * mainShare);
  const share = (i: number, name: string, on: boolean) => {
    const field = { label: `Share of ${name} (%)`, hideLabel: true, "data-testid": "machine-share" };
    if (!on || used.length === 0) return <Field {...field} key="fixed" disabled value={on ? "100" : ""} />;
    return <NumberField {...field} key="share" min={0.1} max={99.9} decimals={1} value={percentOf(all, i)} onChange={(percent) => updateSettings(withPercent(all, i, percent))} />;
  };
  const division = (row: (typeof rows)[number] | undefined) => (
    <TableCell className={cn("text-sm whitespace-nowrap tabular-nums", row && row.partitions < row.shards ? "text-destructive" : "text-muted-foreground")} data-testid="machine-partitions">
      {row ? `${row.partitions} · ${perShard(row.partitions, row.shards)}` : "not used"}
    </TableCell>
  );

  return (
    <div className="flex flex-col gap-2">
      <Table data-testid="machines">
        <TableHeader>
          <TableRow>
            <TableHead title="Whether the next build uses it">Use</TableHead>
            <TableHead title="A network can pin neurons to a machine by its name (node=…)">Name</TableHead>
            <TableHead className="w-full min-w-44">Address</TableHead>
            <TableHead className="min-w-20" title="Worker threads. Empty: as many as on this machine">
              Shards
            </TableHead>
            <TableHead className="min-w-20" title="How much of the network it runs">
              Share (%)
            </TableHead>
            <TableHead title={`A network is divided into ${PARTITIONS} partitions of about equal work. A machine's shards get equal numbers of them, as far as they go: every shard waits for the busiest one, so numbers that divide evenly are best`}>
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
            <TableCell className="text-sm">main</TableCell>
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
            </TableCell>
            <TableCell>{share(-1, "main", true)}</TableCell>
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
                <TableCell className="min-w-28">
                  <TextField label={`Name of ${name}`} value={m.name} problem={nameProblem} onDone={(text) => change(i, { name: text })} placeholder="none" data-testid="machine-name" />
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
                    placeholder={String(shards)}
                    data-testid="machine-shards"
                  />
                </TableCell>
                <TableCell>{share(i, name, row !== undefined)}</TableCell>
                {division(row)}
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
          onClick={() => updateSettings({ machines: [...machines, { name: "", address: "", shards: null, share: (mainShare + used.reduce((sum, m) => sum + m.share, 0)) / (used.length + 1), on: true }] })}
          data-testid="add-machine"
        >
          <Plus data-icon="inline-start" />
          Add a machine
        </Button>
        {!equal && (
          <Button variant="outline" size="sm" onClick={() => updateSettings(withShares(all, [1, ...used.map(() => 1)]))} data-testid="equal-shares">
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
