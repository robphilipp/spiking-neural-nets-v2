import type { Overview, ProtocolClient } from "@spikes/client";
import { interpolateMagma, rgb, scaleLinear } from "d3";
import { useEffect, useMemo, useRef, useState } from "react";
import { ColorBar } from "stream-charts";
import { Button } from "@/components/ui/button";
import { type Block, columnsOf, meanRate, populationsOf, type Range, ratesOf, spanOf, topOf, useOverview } from "../overview";

/** The room around the cells, px: on the right as the time charts', below for the axis. */
const RIGHT = 20;
const TOP = 4;
const BOTTOM = 36;
/** A row takes at least so many px. */
const ROW = 2;
/** A population's name fits beside rows this high, px. */
const NAME = 12;
/** A drag shorter than this is a click, px. */
const CLICK = 4;

/** The colors of 0 to 1, in 256 steps, as an image's pixels (red in the lowest byte). */
const COLORS = Uint32Array.from({ length: 256 }, (_, i) => {
  const { r, g, b } = rgb(interpolateMagma(i / 255));
  return ((255 << 24) | (b << 16) | (g << 8) | r) >>> 0;
});

const hz = (v: number) => `${v.toLocaleString(undefined, { maximumFractionDigits: v < 10 ? 2 : 1 })} Hz`;
/** A time, s, in as much detail as `stepMs` needs. */
const seconds = (ms: number, stepMs: number) => (ms / 1000).toFixed(stepMs >= 1000 ? 0 : stepMs >= 100 ? 1 : 2);

export interface OverviewChartProps {
  client: ProtocolClient;
  session: number;
  /** The built network: another one starts another overview. */
  network: unknown;
  running: boolean;
  simMs: number;
  /** For a replay: how long the recording is, and what a click does (nothing while it plays). */
  replayEndMs?: number;
  onSeek?: (ms: number) => void;
  width: number;
  height: number;
  /** The room for names, as the time charts', so they line up. */
  labelWidth: number;
}

/**
 * The whole run at a glance, from its start: a row per few neighboring neurons, population by population, colored by
 * their mean rate in each stretch of time. Dragging across it looks at that part in more detail (as far back as the run
 * goes). In a replay it shows the whole recording, and a click goes there.
 */
export function OverviewChart({ client, session, network, running, simMs, replayEndMs, onSeek, width, height, labelWidth }: OverviewChartProps) {
  const [range, setRange] = useState<Range | null>(null);
  useEffect(() => setRange(null), [network]);
  const w = Math.max(0, Math.floor(width - labelWidth - RIGHT));
  const h = Math.max(ROW, height - TOP - BOTTOM);
  // (By fifties, so that the engine isn't asked anew at each step of a window's edge being dragged.)
  const overview = useOverview(client, session, { range, columns: w - (w % 50), rows: Math.floor(h / ROW), running, simMs: replayEndMs ?? simMs, network });
  const replay = replayEndMs !== undefined;
  const columns = overview ? columnsOf(overview) : 0;
  return (
    <div className="relative grid gap-1" data-testid="overview" data-columns={columns} data-column-ms={overview?.binMs} data-from-ms={overview?.fromMs} data-until-ms={overview?.untilMs} style={{ width }}>
      {overview && columns > 0 ? (
        <Cells overview={overview} width={w} height={h} left={labelWidth} range={range} onRange={setRange} {...(replay ? { atMs: simMs } : {})} {...(onSeek ? { onSeek } : {})} />
      ) : (
        <p className="text-sm text-muted-foreground" style={{ height }}>
          The run from its start, once it runs.
        </p>
      )}
    </div>
  );
}

function Cells({
  overview,
  width,
  height,
  left,
  range,
  onRange,
  atMs,
  onSeek,
}: {
  overview: Overview;
  width: number;
  height: number;
  left: number;
  range: Range | null;
  onRange: (range: Range | null) => void;
  /** Where a replay is. */
  atMs?: number;
  onSeek?: (ms: number) => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const rates = useMemo(() => ratesOf(overview), [overview]);
  const top = useMemo(() => topOf(rates), [rates]);
  const blocks = useMemo(() => populationsOf(overview.rows), [overview]);
  const n = overview.rows.length;
  const columns = columnsOf(overview);
  const from = Math.max(overview.fromMs, overview.beganMs);
  const x = scaleLinear().domain([from, overview.untilMs]).range([0, width]);
  const y = (row: number) => (row / n) * height;

  // A pixel per cell, drawn as large as there is room.
  useEffect(() => {
    const target = canvas.current;
    if (!target) return;
    const cells = document.createElement("canvas");
    cells.width = columns;
    cells.height = n;
    const image = new ImageData(columns, n);
    const pixels = new Uint32Array(image.data.buffer);
    for (let c = 0; c < columns; c++) {
      for (let r = 0; r < n; r++) pixels[r * columns + c] = COLORS[Math.min(255, Math.round((rates[c * n + r]! / top) * 255))]!;
    }
    cells.getContext("2d")!.putImageData(image, 0, 0);
    const scale = window.devicePixelRatio || 1;
    target.width = width * scale;
    target.height = height * scale;
    const ctx = target.getContext("2d")!;
    ctx.imageSmoothingEnabled = false;
    // (The first column may have begun before the run, and the last may not be full.)
    const perMs = target.width / (overview.untilMs - from);
    ctx.drawImage(cells, (overview.fromMs - from) * perMs, 0, columns * overview.binMs * perMs, target.height);
  }, [rates, top, columns, n, width, height, overview, from]);

  const [near, setNear] = useState<{ column: number; row: number } | null>(null);
  const [drag, setDrag] = useState<{ start: number; to: number } | null>(null);
  const place = (e: React.PointerEvent) => {
    const box = e.currentTarget.getBoundingClientRect();
    return { px: Math.min(Math.max(e.clientX - box.left, 0), width), py: Math.min(Math.max(e.clientY - box.top, 0), height - 1) };
  };
  const cellAt = ({ px, py }: { px: number; py: number }) => ({
    column: Math.min(columns - 1, Math.floor((x.invert(px) - overview.fromMs) / overview.binMs)),
    row: Math.min(n - 1, Math.floor((py / height) * n)),
  });
  const release = () => {
    if (!drag) return;
    setDrag(null);
    const [a, b] = [drag.start, drag.to].sort((p, q) => p - q) as [number, number];
    if (b - a < CLICK) return onSeek?.(x.invert(drag.to));
    // (No less than ten of the narrowest columns.)
    const middle = x.invert((a + b) / 2);
    const half = Math.max(x.invert(b) - x.invert(a), 100) / 2;
    onRange({ fromMs: Math.max(0, Math.floor((middle - half) / 10) * 10), toMs: Math.ceil((middle + half) / 10) * 10 });
  };

  const ticks = x.ticks(Math.max(2, Math.floor(width / 90)));
  const step = ticks.length > 1 ? ticks[1]! - ticks[0]! : 1000;
  // (A new network's overview can be smaller than where the pointer last was.)
  const shown = near && near.column < columns && near.row < n && !drag ? near : null;
  const busiest = useMemo(() => {
    let best = 0;
    for (let c = 1; c < columns; c++) if (meanRate(overview, c) > meanRate(overview, best)) best = c;
    return best;
  }, [overview, columns]);
  const label = `The run from ${seconds(from, 100)} to ${seconds(overview.untilMs, 100)} s: busiest at ${seconds(spanOf(overview, busiest).fromMs, overview.binMs)} s, with ${hz(meanRate(overview, busiest))} per neuron`;
  return (
    <>
      <div className="flex min-h-7 items-center justify-end gap-4 pr-5 text-muted-foreground">
        {range && (
          <Button variant="outline" size="sm" onClick={() => onRange(null)} data-testid="overview-whole">
            Whole run
          </Button>
        )}
        <ColorBar colorInterpolator={interpolateMagma} label="Hz" range={[0, top]} format="5.1f" fixedWidthFont />
      </div>
      <div className="relative" style={{ height: height + TOP + BOTTOM }}>
        <canvas ref={canvas} className="absolute" style={{ left, top: TOP, width, height }} role="img" aria-label={label} />
        <svg className="absolute inset-0 size-full overflow-visible text-[11px]" aria-hidden>
          <g transform={`translate(${left},${TOP})`}>
            {blocks.slice(1).map((b) => (
              <line key={b.first} x1={0} x2={width} y1={y(b.first)} y2={y(b.first)} stroke="var(--card)" strokeWidth={1} />
            ))}
            {blocks.filter((b) => y(b.end) - y(b.first) >= NAME).map((b) => (
              <text key={b.first} x={-6} y={(y(b.first) + y(b.end)) / 2} dy="0.35em" textAnchor="end" className="fill-muted-foreground" data-testid="overview-population">
                {b.population}
              </text>
            ))}
            {ticks.map((t) => (
              <g key={t} transform={`translate(${x(t)},${height})`}>
                <line y2={4} className="stroke-muted-foreground" />
                <text y={15} textAnchor="middle" className="fill-muted-foreground tabular-nums">
                  {seconds(t, step)}
                </text>
              </g>
            ))}
            <text x={width / 2} y={height + 30} textAnchor="middle" className="fill-muted-foreground">
              t (s)
            </text>
            {atMs !== undefined && atMs >= from && atMs <= overview.untilMs && (
              // (White on the dark cells, with a dark edge on the bright ones.)
              <g transform={`translate(${x(atMs)},0)`} data-testid="overview-now">
                <line y2={height} stroke="black" strokeWidth={4} strokeOpacity={0.6} />
                <line y2={height} stroke="white" strokeWidth={2} />
              </g>
            )}
            {shown && <rect x={x(spanOf(overview, shown.column).fromMs)} width={Math.max(1, x(spanOf(overview, shown.column).toMs) - x(spanOf(overview, shown.column).fromMs))} height={height} fill="white" fillOpacity={0.25} />}
            {drag && <rect x={Math.min(drag.start, drag.to)} width={Math.abs(drag.to - drag.start)} height={height} fill="white" fillOpacity={0.35} data-testid="overview-drag" />}
          </g>
        </svg>
        <div
          className="absolute cursor-crosshair touch-none"
          style={{ left, top: TOP, width, height }}
          title={onSeek ? "Click to go there; drag to look closer" : undefined}
          data-testid="overview-cells"
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            const { px } = place(e);
            setDrag({ start: px, to: px });
          }}
          onPointerMove={(e) => {
            const at = place(e);
            setNear(cellAt(at));
            if (drag) setDrag({ ...drag, to: at.px });
          }}
          onPointerUp={release}
          onPointerCancel={() => setDrag(null)}
          onPointerLeave={() => setNear(null)}
          onDoubleClick={() => onRange(null)}
        />
        {shown && <CellTooltip overview={overview} rates={rates} blocks={blocks} {...shown} at={left + x((spanOf(overview, shown.column).fromMs + spanOf(overview, shown.column).toMs) / 2)} right={x(spanOf(overview, shown.column).fromMs) > width / 2} />}
      </div>
    </>
  );
}

/** What the hovered cell, its population and the whole network did then. */
function CellTooltip({ overview, rates, blocks, column, row, at, right }: { overview: Overview; rates: Float32Array; blocks: Block[]; column: number; row: number; at: number; right: boolean }) {
  const { fromMs, toMs } = spanOf(overview, column);
  const n = overview.rows.length;
  const block = blocks.find((b) => row < b.end)!;
  const { neurons } = overview.rows[row]!;
  const place = overview.rows.slice(block.first, row).reduce((sum, r) => sum + r.neurons, 0);
  return (
    <div
      className="pointer-events-none absolute z-10 grid grid-cols-[auto_auto] gap-x-3 rounded-md border bg-popover px-2 py-1 text-xs whitespace-nowrap text-popover-foreground shadow-sm tabular-nums"
      style={{ top: TOP + 4, ...(right ? { right: `calc(100% - ${at - 12}px)` } : { left: at + 12 }) }}
      data-testid="overview-tooltip"
    >
      <span className="col-span-2 font-medium">
        {seconds(fromMs, overview.binMs)}–{seconds(toMs, overview.binMs)} s
      </span>
      <span className="text-muted-foreground">
        {block.population} {neurons === 1 ? place + 1 : `${place + 1}–${place + neurons}`} of {block.neurons.toLocaleString()}
      </span>
      <span className="text-right">{hz(rates[column * n + row]!)}</span>
      {blocks.length > 1 && (
        <>
          <span className="text-muted-foreground">{block.population ? `all of ${block.population}` : "all without a population"}</span>
          <span className="text-right">{hz(meanRate(overview, column, block.first, block.end))}</span>
        </>
      )}
      <span className="text-muted-foreground">whole network</span>
      <span className="text-right">{hz(meanRate(overview, column))}</span>
    </div>
  );
}
