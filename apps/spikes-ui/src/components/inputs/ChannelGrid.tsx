import type { Network } from "@spikes/client";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { channelColor } from "../../channelLayout";
import { type DataSets } from "../../dataFile";
import { useWidth } from "../../hooks/useWidth";
import { useChartColors } from "../../theme";
import { placeTip } from "../../tipPlacement";
import { sampleChannels } from "./ChannelPreview";

/** The label column's width, px. */
const GUTTER = 44;
/** A row's height, px, however many channels there are (the grid scrolls past the tallest). */
const ROW = 10;
const MAX_HEIGHT = 360;

/**
 * Every selected channel of a signal source as a row, time running across (its first `windowMs`): the brighter a
 * cell, the larger the channel's value then. Hovering a row names it (`onHover`, so the neurons it drives can light up
 * elsewhere) and describes it in a tooltip.
 */
export function ChannelGrid({
  formula,
  name,
  seed,
  count,
  neurons,
  network,
  windowMs,
  data,
  selection,
  hovered,
  onHover,
}: {
  formula: string;
  name: string;
  seed: number;
  /** How many channels the source has. */
  count: number;
  /** The neurons each channel drives (null: no built network, or no mapping). */
  neurons: number[][] | null;
  network: Network | null;
  windowMs: number;
  data?: DataSets;
  /** The channels to show, in order. */
  selection: number[];
  hovered: number | null;
  onHover: (channel: number | null) => void;
}) {
  const colors = useChartColors();
  const [ref, width] = useWidth();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [pointer, setPointer] = useState<{ x: number; y: number; clientX: number; clientY: number } | null>(null);
  const sampled = useMemo(() => sampleChannels(formula, name, seed, count, windowMs, data), [formula, name, seed, count, windowMs, data]);
  const height = Math.min(MAX_HEIGHT, Math.max(ROW, selection.length * ROW));
  const rowHeight = selection.length > 0 ? height / selection.length : ROW;
  const plotWidth = Math.max(1, width - GUTTER);

  // Per channel: min, mean and max over the window.
  const stats = useMemo(() => {
    if ("error" in sampled) return null;
    const { values, steps, channels } = sampled;
    return Array.from({ length: channels }, (_, c) => {
      let min = Infinity, max = -Infinity, sum = 0;
      for (let s = 0; s < steps; s++) {
        const v = values[s * channels + c]!;
        min = Math.min(min, v);
        max = Math.max(max, v);
        sum += v;
      }
      return { min, max, mean: steps ? sum / steps : 0 };
    });
  }, [sampled]);

  useEffect(() => {
    const el = canvas.current;
    if (!el || "error" in sampled || !stats) return;
    const dpr = window.devicePixelRatio || 1;
    el.width = Math.floor(width * dpr);
    el.height = Math.floor(height * dpr);
    const g = el.getContext("2d")!;
    g.scale(dpr, dpr);
    g.fillStyle = colors.backgroundColor;
    g.fillRect(0, 0, width, height);
    const { values, steps, channels } = sampled;
    // Values are scaled to the whole signal's range, so rows compare.
    let lo = Infinity, hi = -Infinity;
    for (const s of stats) {
      lo = Math.min(lo, s.min);
      hi = Math.max(hi, s.max);
    }
    const span = hi > lo ? hi - lo : 1;
    const cell = plotWidth / Math.max(1, steps);
    g.font = "9px sans-serif";
    g.textBaseline = "middle";
    selection.forEach((c, row) => {
      const y = row * rowHeight;
      g.fillStyle = channelColor(c, count);
      for (let s = 0; s < steps; s++) {
        const a = (values[s * channels + c]! - lo) / span;
        if (a <= 0) continue;
        g.globalAlpha = Math.min(1, a);
        g.fillRect(GUTTER + s * cell, y, Math.ceil(cell), Math.max(1, rowHeight - 1));
      }
      g.globalAlpha = 1;
      if (c === hovered) {
        g.strokeStyle = colors.highlight;
        g.lineWidth = 1.5;
        g.strokeRect(0.75, y + 0.25, width - 1.5, Math.max(1, rowHeight - 1.5));
      }
      // A label for about every other pixel row it fits in (every row when rows are tall enough).
      if (rowHeight >= 9 || row % Math.ceil(9 / rowHeight) === 0) {
        g.fillStyle = c === hovered ? colors.highlight : colors.color;
        g.fillText(String(c), 4, y + rowHeight / 2);
      }
    });
  }, [sampled, stats, selection, hovered, width, height, rowHeight, plotWidth, colors, count]);

  if ("error" in sampled) return <p className="text-xs text-destructive">The formula has a mistake: {sampled.error}</p>;
  if (selection.length === 0) return <p className="text-xs text-muted-foreground">No channels selected.</p>;

  const rowAt = (y: number) => selection[Math.min(selection.length - 1, Math.max(0, Math.floor(y / rowHeight)))]!;
  const channel = pointer && hovered !== null ? hovered : null;
  const info = channel !== null && stats ? describeChannel(channel, count, stats[channel]!, neurons?.[channel] ?? null, network, pointer ? valueAt(sampled, channel, (pointer.x - GUTTER) / plotWidth) : null, windowMs) : null;
  return (
    <div ref={ref} data-testid="channel-grid">
      <div className="overflow-hidden rounded-md border" style={{ height }}>
        <canvas
          ref={canvas}
          style={{ width, height }}
          className="block cursor-default"
          data-testid="channel-grid-canvas"
          onPointerMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            const x = e.clientX - r.left, y = e.clientY - r.top;
            setPointer({ x, y, clientX: e.clientX, clientY: e.clientY });
            const c = rowAt(y);
            if (c !== hovered) onHover(c);
          }}
          onPointerLeave={() => {
            setPointer(null);
            onHover(null);
          }}
        />
      </div>
      {info && pointer && <ChannelTip at={pointer} info={info} />}
    </div>
  );
}

interface ChannelInfo {
  title: string;
  lines: string[];
}

const fmt = (v: number) => (Number.isFinite(v) ? Number(v.toPrecision(3)).toString() : "—");

function valueAt(s: Exclude<ReturnType<typeof sampleChannels>, { error: string }>, c: number, fraction: number): { value: number; ms: number } {
  const step = Math.min(s.steps - 1, Math.max(0, Math.floor(fraction * s.steps)));
  return { value: s.values[step * s.channels + c]!, ms: step * s.dt };
}

function describeChannel(
  c: number,
  count: number,
  st: { min: number; max: number; mean: number },
  neurons: number[] | null,
  network: Network | null,
  at: { value: number; ms: number } | null,
  windowMs: number,
): ChannelInfo {
  const lines: string[] = [];
  if (neurons === null || network === null) lines.push("Build the network to see the neuron this channel drives.");
  else if (neurons.length === 0) lines.push("Drives no neuron.");
  else {
    const shown = neurons.slice(0, 4).map((i) => {
      const n = network.neurons[i]!;
      return `${n.name} (#${i}${n.position ? ` at ${n.position.map((v) => Number(v.toFixed(1))).join(", ")}` : ""})`;
    });
    lines.push(`Drives ${shown.join("; ")}${neurons.length > 4 ? ` and ${neurons.length - 4} more` : ""}.`);
  }
  if (at) lines.push(`At ${fmt(at.ms)} ms: ${fmt(at.value)}.`);
  lines.push(`First ${fmt(windowMs)} ms: min ${fmt(st.min)}, mean ${fmt(st.mean)}, max ${fmt(st.max)}.`);
  return { title: `Channel ${c} of ${count}`, lines };
}

function ChannelTip({ at, info }: { at: { clientX: number; clientY: number }; info: ChannelInfo }) {
  const box = useRef<HTMLDivElement>(null);
  const [placed, setPlaced] = useState(() => placeTip({ x: at.clientX, y: at.clientY, width: 280, height: 80, vw: window.innerWidth, vh: window.innerHeight }));
  useEffect(() => {
    const h = box.current?.scrollHeight ?? 80;
    setPlaced(placeTip({ x: at.clientX, y: at.clientY, width: 280, height: h, vw: window.innerWidth, vh: window.innerHeight }));
  }, [at.clientX, at.clientY, info]);
  return createPortal(
    <div
      ref={box}
      role="tooltip"
      data-testid="channel-tip"
      style={{ position: "fixed", left: placed.left, top: placed.top, width: placed.width, maxHeight: placed.maxHeight, pointerEvents: "none" }}
      className="z-50 overflow-hidden rounded-md border bg-background px-3 py-2 text-xs text-foreground shadow-md"
    >
      <div className="font-medium">{info.title}</div>
      {info.lines.map((l, i) => (
        <div key={i} className="text-muted-foreground">
          {l}
        </div>
      ))}
    </div>,
    document.body,
  );
}
