import { interpolateCividis, interpolateGreys, interpolateInferno, interpolateMagma, interpolatePlasma, interpolateRdBu, interpolateViridis } from "d3";
import { useMemo } from "react";
import {
  AxisLocation,
  Chart,
  ColorBar,
  ContinuousAxis,
  HeatmapPlot,
  HeatmapTooltipContent,
  LiveColorBar,
  OrdinalAxis,
  RangeStore,
  Tooltip,
  type TimeSeriesDataSource,
} from "stream-charts";
import { simClock } from "../simClock";
import { Checkbox } from "@/components/ui/checkbox";
import { ZOOM } from "../chartSettings";
import type { Colormap } from "../chartView";
import type { Band } from "../inputBands";
import type { ChartColors } from "../theme";
import { InputBands } from "./InputBands";

/** The color scales an activity chart can use (low to high). */
export const COLORMAPS: Record<Colormap, (t: number) => string> = {
  magma: interpolateMagma,
  viridis: interpolateViridis,
  inferno: interpolateInferno,
  plasma: interpolatePlasma,
  cividis: interpolateCividis,
  // (white to black: high is dark, as on paper)
  greys: interpolateGreys,
};

/** A diverging scale for changes: blue down, white none, red up. */
export const DIVERGING = (t: number) => interpolateRdBu(1 - t);

/** The room above the cells, px, and in it the strip of the input bands (the cells would cover bands behind them). */
const TOP = 30;
const STRIP = { top: 18, height: 8 };

const ms = (v: number) => `${v.toLocaleString(undefined, { maximumFractionDigits: 1 })} ms`;
const hz = (v: number) => `${v.toLocaleString(undefined, { maximumFractionDigits: 1 })} Hz`;

export interface HeatmapChartProps {
  dataSource: TimeSeriesDataSource;
  /** The rows (the data source's series), top to bottom. */
  names: string[];
  colors: ChartColors;
  width: number;
  height: number;
  timeDomain: [number, number];
  /** The cells' time bin, ms, and what a cell shows of the points in its bin: their sum, or the latest one. */
  binMs: number;
  aggregation: "sum" | "latest";
  /** Bins without points: hatched (the default), or a value between their neighbors' (for a level, not for events). */
  missingData?: "hatch" | "interpolate";
  /** Changing it remounts the chart (the chart settings' key). */
  chartKey: string;
  /** The inputs' on-times, as a strip above the cells. */
  bands?: Band[];
  bufferMs: number;
  cadence: boolean;
  chartId: number;
  /** The room for the row names (as the other time charts', so they line up). */
  labelWidth: number;
  /** The colors, low to high (stable: a module-level function). */
  colorInterpolator: (t: number) => string;
  /** The values at the bottom and top of the colors (absent: 0 to what the data reaches). */
  min?: number;
  max?: number;
  /** Shows a checkbox for the colors' top following the data (checked without a `max`); `top` is where it is now. */
  onFollow?: (on: boolean, top: number) => void;
  /** The values' unit (after the color bar's top value), and how a value reads in the tooltip and the bar. */
  unit?: string;
  format?: (v: number) => string;
  barFormat?: (v: number) => string;
}

/**
 * A heatmap chart: a row per series, a cell per time bin colored by its value, and a color bar above it. Row names
 * show while they fit; the tooltip names a hovered row. (The activity chart's rates; the learning matrix's changes.)
 */
export function HeatmapChart(p: HeatmapChartProps) {
  const interpolator = p.colorInterpolator;
  const format = p.format ?? hz;
  const unit = p.unit ?? "Hz";
  // (stable, so the plot's draw function doesn't change with each render)
  const valueDomain = useMemo<[number, number] | undefined>(() => (p.max === undefined ? undefined : [p.min ?? 0, p.max]), [p.min, p.max]);
  const range = useMemo(() => new RangeStore(), []);
  // (The same width whatever the value, so the bar holds still as its range follows the data.)
  const bar = { colorInterpolator: interpolator, label: unit, ...(p.barFormat ? { formatter: p.barFormat } : { format: "5.1f", fixedWidthFont: true }) };
  const showNames = p.names.length <= 60;
  return (
    <div className="grid gap-1">
      <div className="flex items-center justify-end gap-4 pr-5 text-muted-foreground">
        {p.onFollow && (
          <label className="flex items-center gap-1.5 text-xs" title="The top of the colors follows the rates in view; off, it stays where it is">
            <Checkbox checked={!valueDomain} onCheckedChange={(on) => p.onFollow?.(on === true, valueDomain?.[1] ?? range.current()?.[1] ?? 1)} data-testid="scale-to-data" />
            Scale to the data
          </label>
        )}
        <span data-testid="activity-color-bar">{valueDomain ? <ColorBar {...bar} range={valueDomain} /> : <LiveColorBar {...bar} store={range} />}</span>
      </div>
      <div className="relative">
        <Chart
          key={p.chartKey}
          chartId={p.chartId}
          width={p.width}
          height={p.height}
          dataSource={p.dataSource}
          color={p.colors.color}
          backgroundColor={p.colors.backgroundColor}
          clock={simClock}
          windowingTime={p.bufferMs}
          dataUpdatePeriod={16}
          margin={{ left: p.labelWidth, right: 20, top: TOP, bottom: 48 }}
        >
          <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={p.timeDomain} label="t (ms)" />
          <OrdinalAxis
            axisId="y-axis-1"
            location={AxisLocation.Left}
            categories={p.names}
            label={showNames ? "" : `${p.names.length} rows`}
            font={showNames ? { size: 9 } : { color: "transparent" }}
          />
          <HeatmapPlot
            timeBinSize={p.binMs}
            aggregation={p.aggregation}
            missingData={p.missingData ?? "hatch"}
            colorInterpolator={interpolator}
            valueDomain={valueDomain}
            onValueRangeChange={range.report}
            withCadence={p.cadence}
            {...ZOOM}
          />
          <Tooltip visible style={{ ...p.colors.tooltip, backgroundOpacity: 0.9 }}>
            <HeatmapTooltipContent xFormatter={ms} yFormatter={format} />
          </Tooltip>
        </Chart>
        {/* (After the chart: its canvas is opaque.) */}
        {p.bands && (
          <InputBands bands={p.bands} timeDomain={p.timeDomain} width={p.width} height={STRIP.top + STRIP.height} margin={{ left: p.labelWidth, right: 20, top: STRIP.top, bottom: 0 }} opacity={0.5} />
        )}
      </div>
    </div>
  );
}
