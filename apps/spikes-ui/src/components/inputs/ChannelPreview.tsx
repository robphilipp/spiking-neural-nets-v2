import { useMemo } from "react";
import { NEVER } from "rxjs";
import { AxisLocation, Chart, ContinuousAxis, type Datum, defaultLineStyle, ScatterPlot, type SeriesLineStyle, seriesFrom, TimeSeriesDataSource } from "stream-charts";
import { ZOOM, ZOOM_HELP, useChartSettings } from "../../chartSettings";
import { type DataSets } from "../../dataFile";
import { compile, noiseKey, sample, SignalError } from "../../signal";
import { useChartColors } from "../../theme";
import { useWidth } from "../../hooks/useWidth";

const PALETTE = ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#56B4E9", "#D55E00", "#F0E442", "#999999"];
/** Channels shown (the rest are summarised in the caption). */
const MAX_SHOWN = 8;
/** The most channels drawn as lines, whatever is selected (the grid above shows them all). */
const MAX_DRAWN = 24;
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
    // Every channel is sampled (the formula's `n` is the channel count), but only those shown are drawn.
    const series = drawn.map((c, k) =>
      seriesFrom<Datum>(names?.[c] ?? `channel ${c + 1}`, Array.from({ length: steps }, (_, s) => ({ x: s * dt, y: values[s * channels + c]! + k * 1.2 }))),
    );
    const styles = new Map<string, SeriesLineStyle>(series.map((s, i) => [s.name, { ...defaultLineStyle(), color: PALETTE[i % PALETTE.length]!, lineWidth: 1.5 }]));
    return { source: new TimeSeriesDataSource({ initialData: series, generator: () => NEVER }), styles, shown: drawn.length };
  }, [formula, name, seed, names, channels, windowMs, data, show]);

  if ("error" in result) return <p className="text-xs text-destructive">The formula has a mistake: {result.error}</p>;
  if ("empty" in result) return <p className="text-xs text-muted-foreground">No neurons match this source's targets.</p>;
  return (
    <div ref={ref} data-testid="preview">
      <p className="mb-1 text-xs text-muted-foreground">
        First {windowMs / 1000} s of {result.shown < channels ? `${result.shown} of ${channels}` : "all"} channels
        {names ? "" : " (no network built: showing 4)"}, offset for clarity. {ZOOM_HELP}{" "}
        <button type="button" className="underline" onClick={resetZoom} data-testid="reset-zoom">
          Reset zoom
        </button>
      </p>
      <Chart
        key={`${zoomResets}|${formula}|${channels}|${windowMs}|${seed}|${name}|${width}|${show?.join(",")}`}
        chartId={10}
        width={width}
        height={200}
        dataSource={result.source}
        color={colors.color}
        backgroundColor={colors.backgroundColor}
        seriesStyles={result.styles}
      >
        <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={[0, windowMs]} label="t (ms)" />
        <ContinuousAxis axisId="y-axis-1" location={AxisLocation.Left} domain={[-0.2, result.shown * 1.2]} label="value" />
        <ScatterPlot {...ZOOM} />
      </Chart>
    </div>
  );
}
