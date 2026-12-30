import type { Network } from "@spikes/client";
import { ListChecks } from "lucide-react";
import { useMemo } from "react";
import { formatChannelSelection, parseChannelSelection } from "../../channelSelect";
import { type DataSets } from "../../dataFile";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useViews, viewSetter } from "../../views";
import { ChannelPreview } from "./ChannelPreview";

/**
 * A signal or file source's channels over time, one line each (a choice of which to show: a list of numbers and ranges,
 * or picked from a list). Hover a line to light up the neuron it drives, shown beside, and for a tooltip about it. `channels`: the neurons each channel drives, null without a built network.
 */
export function ChannelsPanel({
  formula,
  name,
  seed,
  channels,
  network,
  windowMs,
  data,
  hovered,
  onHover,
}: {
  formula: string;
  name: string;
  seed: number;
  channels: number[][] | null;
  network: Network | null;
  windowMs: number;
  data?: DataSets;
  hovered: number | null;
  onHover: (channel: number | null) => void;
}) {
  const count = channels?.length ?? 0;
  // The selection, kept in the store (see `useViews`), so it outlives the page.
  const text = useViews((s) => s.inputs.channels);
  const setText = viewSetter("inputs", "channels");
  const parsed = useMemo(() => parseChannelSelection(text, count), [text, count]);
  const selection = "channels" in parsed ? parsed.channels : [];
  // Names for the lines' legends: the neuron a channel drives (several: the first and a count).
  const names = useMemo(() => {
    if (!channels || !network) return null;
    return channels.map((list) => (list.length === 0 ? "(no neuron)" : list.length === 1 ? network.neurons.at(list[0]!)!.name : `${network.neurons.at(list[0]!)!.name} +${list.length - 1}`));
  }, [channels, network]);

  // What a channel drives, for the line's tooltip.
  const describe = (c: number): string[] => {
    const list = channels?.[c];
    if (!list || !network) return [];
    if (list.length === 0) return ["Drives no neuron."];
    const shown = list.slice(0, 4).map((i) => {
      const n = network.neurons.at(i)!;
      return `${n.name} (#${i}${n.position ? ` at ${n.position.map((v) => Number(v.toFixed(1))).join(", ")}` : ""})`;
    });
    return [`Drives ${shown.join("; ")}${list.length > 4 ? ` and ${list.length - 4} more` : ""}.`];
  };
  if (!channels || !network) {
    return (
      <>
        <ChannelPreview formula={formula} name={name} seed={seed} names={null} windowMs={windowMs} data={data} />
        <p className="text-xs text-muted-foreground" data-testid="channels-hint">
          Build the network (on the Run page) to see every channel, and the neuron each drives.
        </p>
      </>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex items-center gap-2 text-xs text-muted-foreground">
          Show channels
          <Input
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder={`all ${count} (or 0-7, 12, 20-, none)`}
            aria-label="Channels to show"
            aria-invalid={"error" in parsed}
            className="h-7 w-56 text-xs"
            data-testid="channel-select"
          />
        </label>
        <Popover>
          <PopoverTrigger asChild>
            <Button variant="outline" size="sm" data-testid="channel-pick">
              <ListChecks data-icon="inline-start" />
              Pick…
            </Button>
          </PopoverTrigger>
          <PopoverContent align="start" className="flex w-64 flex-col gap-2 p-2">
            <div className="flex gap-2">
              <Button size="xs" variant="outline" onClick={() => setText("")}>
                All
              </Button>
              <Button size="xs" variant="outline" onClick={() => setText("none")}>
                None
              </Button>
            </div>
            <ul className="max-h-60 overflow-y-auto" data-testid="channel-pick-list">
              {channels.map((_, c) => (
                <li key={c}>
                  <label className="flex cursor-pointer items-center gap-2 rounded px-1 py-0.5 text-xs hover:bg-muted">
                    <Checkbox
                      checked={selection.includes(c)}
                      onCheckedChange={(on) => {
                        const next = on ? [...selection, c] : selection.filter((x) => x !== c);
                        setText(formatChannelSelection(next, count));
                      }}
                    />
                    <span className="w-6 text-right tabular-nums">{c}</span>
                    <span className="truncate text-muted-foreground">{names?.[c]}</span>
                  </label>
                </li>
              ))}
            </ul>
          </PopoverContent>
        </Popover>
        <span className="text-xs text-muted-foreground" data-testid="channel-count">
          {selection.length} of {count}
        </span>
      </div>
      {"error" in parsed && <p className="text-xs text-destructive">{parsed.error}</p>}
      <ChannelPreview formula={formula} name={name} seed={seed} names={names} windowMs={windowMs} data={data} show={selection} hovered={hovered} onHover={onHover} describe={describe} />
    </div>
  );
}
