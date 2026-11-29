import { useEffect, useMemo } from "react";
import { NEVER } from "rxjs";
import { AxisLocation, Chart, ContinuousAxis, type Datum, defaultLineStyle, ScatterPlot, type SeriesLineStyle, seriesFrom, Tooltip, TooltipContent, TimeSeriesDataSource, useChart } from "stream-charts";
import { channelColor } from "../../channelLayout";
import { ZOOM, ZOOM_HELP, useChartSettings } from "../../chartSettings";
import { type DataSets } from "../../dataFile";
import { compile, noiseKey, sample, SignalError } from "../../signal";
import { useChartColors } from "../../theme";
import { useWidth } from "../../hooks/useWidth";

/** Channels shown (the rest are summarised in the caption). */
const MAX_SHOWN = 8;
/** The most channels drawn as lines, whatever is selected (so the lines stay readable). */
const MAX_DRAWN = 64;
/** The chart's height: room for each line, within limits. */
const chartHeight = (lines: number) => Math.min(520, Math.max(200, 80 + 10 * lines));
/** Channels assumed when there's no built network to count targets in. */
const UNKNOWN_CHANNELS = 4;

export type Sampled = { values: Float32Array; steps: number; dt: number; channels: number } | { error: string };

/** A signal source's formula sampled over its first `windowMs` (about 200 samples): `values[s * channels + c]`. The
 *  noise is keyed as the engine keys it, so `rand()` and `gauss()` look as they will run. */
export function sampleChannels(formula: string, name: string, seed: number, channels: number, windowMs: number, data?: DataSets): Sampled {
  try {
    const signal = compile(formula, data);
    const dt = Math.max(1, windowMs / 200);
    const steps = Math.floor(windowMs / dt);
    return { values: sample(signal, channels, dt, 0, steps, noiseKey(seed, name)), steps, dt, channels };
  } catch (e) {
    return { error: e instanceof SignalError ? `${e.message} (at character ${e.position + 1})` : String(e) };
  }
}

/**
 * The channels of a signal source over time: its formula sampled for the first `windowMs` of the source (t counts from
 * its start), one line per target neuron (offset for clarity). The noise is keyed as the engine keys it (the run's
 * seed and the source's name), so `rand()` and `gauss()` look as they will run.
 */
export function ChannelPreview({
  formula,
  name,
  seed,
  names,
  windowMs,
  data,
  show,
  hovered = null,
  onHover,
  describe,
}: {
  formula: string;
  name: string;
  seed: number;
  /** The target neurons' names (channel i is the i-th), or null without a built network. */
  names: string[] | null;
  windowMs: number;
  /** The data files `data(…)` looks up. */
  data?: DataSets;
  /** The channels to draw (default: the first few). */
  show?: number[];
  /** The channel whose line the pointer is on (drawn thicker). */
  hovered?: number | null;
  /** Told which channel's line the pointer is over (null: none). */
  onHover?: (channel: number | null) => void;
  /** What a channel drives, for its tooltip (a line each). */
  describe?: (channel: number) => string[];
}) {
  const colors = useChartColors();
  const { zoomResets, resetZoom } = useChartSettings();
  const [ref, width] = useWidth();
  const channels = names ? names.length : UNKNOWN_CHANNELS;
  const result = useMemo(() => {
    if (channels === 0) return { empty: true as const };
    const sampled = sampleChannels(formula, name, seed, channels, windowMs, data);
    if ("error" in sampled) return sampled;
    const { values, steps, dt } = sampled;
    const drawn = (show ?? Array.from({ length: Math.min(channels, MAX_SHOWN) }, (_, c) => c)).filter((c) => c < channels).slice(0, MAX_DRAWN);
    // Every channel is sampled (the formula's `n` is the channel count), but only those shown are drawn. A line's series
    // is named by its channel, so a hover says which it is.
    const series = drawn.map((c, k) =>
      seriesFrom<Datum>(`channel ${c}`, Array.from({ length: steps }, (_, s) => ({ x: s * dt, y: values[s * channels + c]! + k * 1.2 }))),
    );
    // Each channel's min, mean and max over the window.
    const stats = new Map(
      drawn.map((c) => {
        let min = Infinity, max = -Infinity, sum = 0;
        for (let s = 0; s < steps; s++) {
          const v = values[s * channels + c]!;
          min = Math.min(min, v);
          max = Math.max(max, v);
          sum += v;
        }
        return [c, { min, max, mean: steps ? sum / steps : 0 }] as const;
      }),
    );
    return { source: new TimeSeriesDataSource({ initialData: series, generator: () => NEVER }), drawn, shown: drawn.length, sampled, stats };
  }, [formula, name, seed, names, channels, windowMs, data, show]);
  const styles = useMemo(() => {
    if ("error" in result || "empty" in result) return null;
    return new Map<string, SeriesLineStyle>(
      result.drawn.map((c) => [`channel ${c}`, { ...defaultLineStyle(), color: channelColor(c, channels), lineWidth: c === hovered ? 3.5 : 1.5 }]),
    );
  }, [result, channels, hovered]);

  if ("error" in result) return <p className="text-xs text-destructive">The formula has a mistake: {result.error}</p>;
  if ("empty" in result) return <p className="text-xs text-muted-foreground">No neurons match this source's targets.</p>;
  return (
    <div ref={ref} data-testid="preview" data-hovered={hovered ?? ""}>
      <p className="mb-1 text-xs text-muted-foreground">
        First {windowMs / 1000} s of {result.shown < channels ? `${result.shown} of ${channels}` : "all"} channels
        {names ? "" : " (no network built: showing 4)"}, offset for clarity. Hover a line for its neuron. {ZOOM_HELP}{" "}
        <button type="button" className="underline" onClick={resetZoom} data-testid="reset-zoom">
          Reset zoom
        </button>
      </p>
      <Chart
        key={`${zoomResets}|${formula}|${channels}|${windowMs}|${seed}|${name}|${width}|${show?.join(",")}`}
        chartId={10}
        width={width}
        height={chartHeight(result.shown)}
        dataSource={result.source}
        color={colors.color}
        backgroundColor={colors.backgroundColor}
        seriesStyles={styles!}
      >
        <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={[0, windowMs]} label="t (ms)" />
        <ContinuousAxis axisId="y-axis-1" location={AxisLocation.Left} domain={[-0.2, result.shown * 1.2]} label="value" />
        <ScatterPlot {...ZOOM} />
        <HoverClear onLeave={() => onHover?.(null)} />
        <Tooltip visible style={{ ...colors.tooltip, backgroundOpacity: 0.95 }}>
          <TooltipContent<Datum, unknown, { channel: number; ms: number; value: number; min: number; mean: number; max: number }>
            capture={(seriesName, time) => {
              const c = Number(seriesName.replace("channel ", ""));
              const sampled = result.sampled;
              if ("error" in sampled || !result.stats.has(c)) return undefined;
              const step = Math.min(sampled.steps - 1, Math.max(0, Math.round(time / sampled.dt)));
              onHover?.(c);
              return { channel: c, ms: step * sampled.dt, value: sampled.values[step * sampled.channels + c]!, ...result.stats.get(c)! };
            }}
          >
            {(t) => (
              <div data-testid="channel-tip" style={{ maxWidth: 300 }}>
                <div style={{ fontWeight: 600 }}>
                  Channel {t.channel} of {channels}
                </div>
                {describe?.(t.channel).map((l, i) => (
                  <div key={i}>{l}</div>
                ))}
                <div>
                  At {fmt(t.ms)} ms: {fmt(t.value)}
                </div>
                <div>
                  Over {fmt(windowMs)} ms: min {fmt(t.min)}, mean {fmt(t.mean)}, max {fmt(t.max)}
                </div>
              </div>
            )}
          </TooltipContent>
        </Tooltip>
      </Chart>
    </div>
  );
}

const fmt = (v: number) => (Number.isFinite(v) ? Number(v.toPrecision(3)).toString() : "—");

/** Calls `onLeave` when the pointer leaves a line (or the chart). Rendered inside a `<Chart>`. */
function HoverClear({ onLeave }: { onLeave: () => void }) {
  const { chartId, mouse } = useChart();
  const { registerMouseLeaveHandler, unregisterMouseLeaveHandler } = mouse;
  useEffect(() => {
    const id = `channel-hover-leave-${chartId}`;
    registerMouseLeaveHandler(id, onLeave);
    return () => void unregisterMouseLeaveHandler(id);
  }, [chartId, registerMouseLeaveHandler, unregisterMouseLeaveHandler, onLeave]);
  return null;
}
