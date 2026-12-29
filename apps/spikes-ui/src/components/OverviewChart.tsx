import type { Network, Overview, ProtocolClient, Spikes } from "@spikes/client";
import { interpolateMagma, rgb, scaleLinear } from "d3";
import { Save } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { ColorBar } from "stream-charts";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useCadence, useChartSettings } from "../chartSettings";
import { useProject } from "../store";
import { type Block, chosen, columnsOf, dotSize, meanRate, nearestSpike, populationsOf, type Range, ratesOf, spanOf, timeOf, topOf, useOverview, useScroll, useSpikes } from "../overview";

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
/** A spike is pointed at from so close, px. */
const REACH = 8;
/** What a drag chooses, ms: whole columns, but any part of what is shown spike by spike. */
const BY_COLUMN = { step: 10, least: 20 };
const BY_SPIKE = { step: 0.1, least: 1 };
/** A part that the run is still in fills up; its spikes are asked for again so often, ms. */
const PART_PERIOD = 1000;
/** With cadence it shows the run this many updates late, so that the next one is there before it's needed. */
const LATE = 2;

/** The colors of 0 to 1, in 256 steps, as an image's pixels (red in the lowest byte). */
const COLORS = Uint32Array.from({ length: 256 }, (_, i) => {
  const { r, g, b } = rgb(interpolateMagma(i / 255));
  return ((255 << 24) | (b << 16) | (g << 8) | r) >>> 0;
});

const hz = (v: number) => `${v.toLocaleString(undefined, { maximumFractionDigits: v < 10 ? 2 : 1 })} Hz`;
/** A time, s, in as much detail as `stepMs` needs. */
const seconds = (ms: number, stepMs: number) => (ms / 1000).toFixed(stepMs >= 1000 ? 0 : stepMs >= 100 ? 1 : stepMs >= 10 ? 2 : stepMs >= 1 ? 3 : 4);

export interface OverviewChartProps {
  client: ProtocolClient;
  session: number;
  /** The built network: another one starts another overview. */
  network: Network;
  running: boolean;
  simMs: number;
  /** The time charts' time window, ms (a replay shows the whole recording), and whether to show the whole run instead. */
  windowMs: number;
  whole: boolean;
  onWhole: (whole: boolean) => void;
  /** Scroll the time window smoothly between updates (absent: as the other charts). */
  cadence?: boolean;
  /** For a replay: how long the recording is, and what a click does (nothing while it plays). */
  replayEndMs?: number;
  onSeek?: (ms: number) => void;
  /** Saves a part of the run (not of a replay). */
  onSave?: (range: Range) => void;
  width: number;
  height: number;
  /** The room for names, as the time charts', so they line up. */
  labelWidth: number;
}

/**
 * The network at a glance: a row per few neighboring neurons, population by population, colored by their mean rate in each
 * stretch of time. It shows the time window as the time charts do, keeping up with the run, or the whole run from its
 * start. Dragging across it looks at that part in more detail (as far back as the run goes), and once that is short enough,
 * at its spikes one by one (of the last while, as they aren't all kept). What is shown can be saved as a recording. In a
 * replay it shows the whole recording, and a click goes there.
 */
export function OverviewChart({ client, session, network, running, simMs, windowMs, whole, onWhole, cadence, replayEndMs, onSeek, onSave, width, height, labelWidth }: OverviewChartProps) {
  const { updateMs, frozen, zoomResets } = useChartSettings();
  const [range, setRange] = useState<Range | null>(null);
  useEffect(() => setRange(null), [network, zoomResets]);
  // (It holds still while a part is being chosen.)
  const [choosing, setChoosing] = useState(false);
  const replay = replayEndMs !== undefined;
  const w = Math.max(0, Math.floor(width - labelWidth - RIGHT));
  const h = Math.max(ROW, height - TOP - BOTTOM);
  const charts = useCadence();
  const speed = useProject((s) => s.project.run.speed) ?? 1;
  const scrolls = (cadence ?? charts.cadence) && charts.available && !whole && !replay;
  const lagMs = LATE * updateMs * speed;
  // (By fifties, so that the engine isn't asked anew at each step of a window's edge being dragged.)
  const shown = useOverview(client, session, {
    range,
    windowMs: whole || replay ? null : windowMs,
    // (Twice as much as it's late: it may be later for a while, as the updates come unevenly.)
    spareMs: scrolls ? 2 * lagMs : 0,
    columns: w - (w % 50),
    rows: Math.floor(h / ROW),
    running,
    frozen: frozen || choosing,
    periodMs: range ? PART_PERIOD : updateMs,
    simMs: replayEndMs ?? simMs,
    network,
  });
  const overview = shown?.overview ?? null;
  const { spikes, keptFromMs } = useSpikes(client, session, range, overview);
  const columns = overview ? columnsOf(overview) : 0;
  const end = useScroll({ on: scrolls && running && !range, held: frozen || choosing, untilMs: overview?.untilMs ?? null, lagMs });
  const time = overview && timeOf(overview, spikes, range, shown!.windowMs, end ?? undefined);
  return (
    <div className="relative grid gap-1" data-testid="overview" data-columns={columns} data-column-ms={overview?.binMs} data-from-ms={time?.fromMs} data-until-ms={time && Math.min(time.toMs, overview.untilMs)} data-spikes={spikes?.count} data-cadence={end !== null} data-known-from-ms={overview?.fromMs} style={{ width }}>
      {overview && time && columns > 0 ? (
        <Cells
          overview={overview}
          time={time}
          spikes={spikes}
          keptFromMs={keptFromMs}
          network={network}
          width={w}
          height={h}
          left={labelWidth}
          range={range}
          onRange={setRange}
          onChoosing={setChoosing}
          {...(replay ? { atMs: simMs } : { windowMs, whole, onWhole })}
          {...(onSeek ? { onSeek } : {})}
          {...(onSave ? { onSave } : {})}
        />
      ) : (
        <p className="text-sm text-muted-foreground" style={{ height }}>
          The network's activity, once it runs.
        </p>
      )}
    </div>
  );
}

function Cells({
  overview,
  time: { fromMs: from, toMs: until },
  spikes,
  keptFromMs,
  network,
  width,
  height,
  left,
  range,
  onRange,
  onChoosing,
  windowMs,
  whole,
  onWhole,
  atMs,
  onSeek,
  onSave,
}: {
  overview: Overview;
  /** The time that is shown. */
  time: Range;
  /** The spikes one by one, instead of the counts. */
  spikes: Spikes | null;
  /** They would be shown, but are kept only from here on. */
  keptFromMs: number | null;
  network: Network;
  width: number;
  height: number;
  left: number;
  range: Range | null;
  onRange: (range: Range | null) => void;
  /** A drag begins or ends. */
  onChoosing: (choosing: boolean) => void;
  /** The time window, and whether the whole run is shown instead (not in a replay). */
  windowMs?: number;
  whole?: boolean;
  onWhole?: (whole: boolean) => void;
  /** Where a replay is. */
  atMs?: number;
  onSeek?: (ms: number) => void;
  onSave?: (range: Range) => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const rates = useMemo(() => ratesOf(overview), [overview]);
  const top = useMemo(() => topOf(rates), [rates]);
  const blocks = useMemo(() => populationsOf(overview.rows), [overview]);
  const n = overview.rows.length;
  const neurons = useMemo(() => overview.rows.reduce((sum, r) => sum + r.neurons, 0), [overview]);
  const columns = columnsOf(overview);
  const x = scaleLinear().domain([from, until]).range([0, width]);
  // Each row takes the same room; but spike by spike, each neuron does.
  const before = useMemo(() => overview.rows.reduce<number[]>((sums, r) => [...sums, sums.at(-1)! + r.neurons], [0]), [overview]);
  const y = (row: number) => (spikes ? before[row]! / neurons : row / n) * height;

  // A pixel per cell.
  const cells = useMemo(() => {
    const cells = document.createElement("canvas");
    cells.width = columns;
    cells.height = n;
    const image = new ImageData(columns, n);
    const pixels = new Uint32Array(image.data.buffer);
    for (let c = 0; c < columns; c++) {
      for (let r = 0; r < n; r++) pixels[r * columns + c] = COLORS[Math.min(255, Math.round((rates[c * n + r]! / top) * 255))]!;
    }
    cells.getContext("2d")!.putImageData(image, 0, 0);
    return cells;
  }, [rates, top, columns, n]);

  // Drawn as large as there is room. (Before the display's next frame, along with the axis.)
  useLayoutEffect(() => {
    const target = canvas.current;
    if (!target) return;
    const scale = window.devicePixelRatio || 1;
    const [wide, high] = [Math.floor(width * scale), Math.floor(height * scale)];
    // (Setting a canvas's size takes time, and it may be drawn on every frame.)
    if (target.width !== wide || target.height !== high) [target.width, target.height] = [wide, high];
    const ctx = target.getContext("2d")!;
    const perMs = target.width / (until - from);
    if (spikes) {
      // One by one, on the color of silence: the fewer there are, the larger.
      ctx.fillStyle = interpolateMagma(0);
      ctx.fillRect(0, 0, target.width, target.height);
      ctx.fillStyle = interpolateMagma(0.85);
      const perNeuron = target.height / neurons;
      const size = dotSize(spikes.count, width * height) * scale;
      const [w, h] = [size, Math.max(size, 0.8 * perNeuron)];
      spikes.timesMs.forEach((t, i) => ctx.fillRect((t - from) * perMs - w / 2, (spikes.places[i]! + 0.5) * perNeuron - h / 2, w, h));
      return;
    }
    ctx.clearRect(0, 0, target.width, target.height);
    ctx.imageSmoothingEnabled = false;
    // (By whole pixels, counted from the run's start: so a column looks the same wherever it has moved to.)
    const start = Math.round(from * perMs);
    // (The first column may have begun before the run, and the last may not be full.)
    ctx.drawImage(cells, overview.fromMs * perMs - start, 0, columns * overview.binMs * perMs, target.height);
  }, [cells, columns, width, height, overview, from, until, spikes, neurons]);

  const [pointer, setPointer] = useState<{ px: number; py: number } | null>(null);
  // (It starts at a time, as the chart may still move on once.)
  const [drag, setDrag] = useState<{ startMs: number; start: number; to: number } | null>(null);
  const place = (e: React.PointerEvent) => {
    const box = e.currentTarget.getBoundingClientRect();
    return { px: Math.min(Math.max(e.clientX - box.left, 0), width), py: Math.min(Math.max(e.clientY - box.top, 0), height - 1) };
  };
  /** The cell there; none where the time window has nothing (yet). */
  const cellAt = ({ px, py }: { px: number; py: number }) => {
    const ms = x.invert(px);
    if (ms < overview.fromMs || ms > overview.untilMs) return null;
    return { column: Math.min(columns - 1, Math.floor((ms - overview.fromMs) / overview.binMs)), row: Math.min(n - 1, Math.floor((py / height) * n)) };
  };
  const placeOf = (list: Spikes, i: number) => ({ x: x(list.timesMs[i]!), y: ((list.places[i]! + 0.5) / neurons) * height });
  const release = () => {
    if (!drag) return;
    setDrag(null);
    onChoosing(false);
    if (Math.abs(drag.to - drag.start) < CLICK) return onSeek?.(x.invert(drag.to));
    const [a, b] = [drag.startMs, x.invert(drag.to)].sort((p, q) => p - q) as [number, number];
    // (Where the run hasn't been yet there is nothing to look at.)
    if (a < overview.untilMs) onRange(chosen(a, Math.min(b, overview.untilMs), spikes ? BY_SPIKE : BY_COLUMN));
  };

  const ticks = x.ticks(Math.max(2, Math.floor(width / 90)));
  const step = ticks.length > 1 ? ticks[1]! - ticks[0]! : 1000;
  const near = drag ? null : pointer;
  const cell = near && !spikes ? cellAt(near) : null;
  const spike = spikes && near ? nearestSpike(spikes, (i) => placeOf(spikes, i), { x: near.px, y: near.py }, REACH) : null;
  const busiest = useMemo(() => {
    let best = 0;
    for (let c = 1; c < columns; c++) if (meanRate(overview, c) > meanRate(overview, best)) best = c;
    return best;
  }, [overview, columns]);
  const label = `The run from ${seconds(Math.max(from, overview.beganMs), 100)} to ${seconds(Math.min(until, overview.untilMs), 100)} s: busiest at ${seconds(spanOf(overview, busiest).fromMs, overview.binMs)} s, with ${hz(meanRate(overview, busiest))} per neuron`;
  return (
    <>
      <div className="flex min-h-7 items-center justify-end gap-4 pr-5 text-muted-foreground">
        {keptFromMs !== null && (
          <span className="text-xs" data-testid="overview-kept">
            Single spikes are kept from {seconds(keptFromMs, 100)} s on
          </span>
        )}
        {range && onSave && (
          <Button variant="outline" size="sm" onClick={() => onSave(range)} title="Save this part of the run as a recording of its spikes, to replay or export it (see the Recordings page)" data-testid="overview-save">
            <Save data-icon="inline-start" />
            Save this part
          </Button>
        )}
        {range && !onWhole && (
          <Button variant="outline" size="sm" onClick={() => onRange(null)} data-testid="overview-whole">
            Whole recording
          </Button>
        )}
        {onWhole && (
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            value={range ? "" : whole ? "whole" : "window"}
            onValueChange={(v) => {
              if (!v) return;
              onRange(null);
              onWhole(v === "whole");
            }}
            aria-label="How much of the run to show"
          >
            <ToggleGroupItem value="window" title="The time window, as in the other charts" data-testid="overview-window">
              Last {windowMs! / 1000} s
            </ToggleGroupItem>
            <ToggleGroupItem value="whole" title="All of the run, from its start" data-testid="overview-whole">
              Whole run
            </ToggleGroupItem>
          </ToggleGroup>
        )}
        {spikes ? (
          <span className="flex items-center gap-2 text-xs tabular-nums">
            {spikes.count.toLocaleString()} spikes, {hz(spikes.count / neurons / ((spikes.untilMs - spikes.fromMs || 1) / 1000))} per neuron
          </span>
        ) : (
          <ColorBar colorInterpolator={interpolateMagma} label="Hz" range={[0, top]} format="5.1f" fixedWidthFont />
        )}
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
            {atMs !== undefined && atMs >= from && atMs <= until && (
              // (White on the dark cells, with a dark edge on the bright ones.)
              <g transform={`translate(${x(atMs)},0)`} data-testid="overview-now">
                <line y2={height} stroke="black" strokeWidth={4} strokeOpacity={0.6} />
                <line y2={height} stroke="white" strokeWidth={2} />
              </g>
            )}
            {cell && <rect x={x(spanOf(overview, cell.column).fromMs)} width={Math.max(1, x(spanOf(overview, cell.column).toMs) - x(spanOf(overview, cell.column).fromMs))} height={height} fill="white" fillOpacity={0.25} />}
            {spikes && spike !== null && <circle cx={placeOf(spikes, spike).x} cy={placeOf(spikes, spike).y} r={4} fill="none" stroke="white" strokeWidth={2} />}
            {drag && <rect x={Math.max(0, Math.min(x(drag.startMs), drag.to))} width={Math.abs(drag.to - Math.max(0, x(drag.startMs)))} height={height} fill="white" fillOpacity={0.35} data-testid="overview-drag" />}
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
            setDrag({ startMs: x.invert(px), start: px, to: px });
            onChoosing(true);
          }}
          onPointerMove={(e) => {
            const at = place(e);
            setPointer(at);
            if (drag) setDrag({ ...drag, to: at.px });
          }}
          onPointerUp={release}
          onPointerCancel={() => {
            setDrag(null);
            onChoosing(false);
          }}
          onPointerLeave={() => setPointer(null)}
          onDoubleClick={() => onRange(null)}
        />
        {cell && <CellTooltip overview={overview} rates={rates} blocks={blocks} column={cell.column} row={cell.row} at={left + x((spanOf(overview, cell.column).fromMs + spanOf(overview, cell.column).toMs) / 2)} right={x(spanOf(overview, cell.column).fromMs) > width / 2} />}
        {spikes && spike !== null && <SpikeTooltip spikes={spikes} spike={spike} network={network} at={left + placeOf(spikes, spike).x} right={placeOf(spikes, spike).x > width / 2} />}
      </div>
    </>
  );
}

/** Which spike is pointed at. */
function SpikeTooltip({ spikes, spike, network, at, right }: { spikes: Spikes; spike: number; network: Network; at: number; right: boolean }) {
  const index = spikes.neurons[spike]!;
  const neuron = network.neurons.at(index);
  return (
    <div
      className="pointer-events-none absolute z-10 rounded-md border bg-popover px-2 py-1 text-xs whitespace-nowrap text-popover-foreground shadow-sm tabular-nums"
      style={{ top: TOP + 4, ...(right ? { right: `calc(100% - ${at - 12}px)` } : { left: at + 12 }) }}
      data-testid="overview-spike"
    >
      <span className="font-medium">{neuron?.name ?? `neuron ${index}`}</span> at {(spikes.timesMs[spike]! / 1000).toFixed(6)} s
      {neuron?.population && <span className="text-muted-foreground"> · {neuron.population}</span>}
    </div>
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
