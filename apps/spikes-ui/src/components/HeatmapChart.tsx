import { interpolateCividis, interpolateGreys, interpolateInferno, interpolateMagma, interpolatePlasma, interpolateRdBu, interpolateViridis } from "d3";
import { useMemo } from "react";
import { AxisLocation, Chart, ContinuousAxis, OrdinalAxis, Tooltip, type TimeSeriesDataSource } from "stream-charts";
import { ZOOM } from "../chartSettings";
import type { Colormap } from "../chartView";
import { ColorBar, LiveColorBar } from "../stream-charts-next/legends/ColorBar";
import { RangeStore } from "../stream-charts-next/legends/rangeStore";
import { HeatmapPlot } from "../stream-charts-next/plots/HeatmapPlot";
import { HeatmapTooltipContent } from "../stream-charts-next/tooltips/HeatmapTooltipContent";
import type { ChartColors } from "../theme";

/** The colour scales an activity chart can use (low to high). */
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
  /** Changing it remounts the chart (the chart settings' key). */
  chartKey: string;
  bufferMs: number;
  cadence: boolean;
  chartId: number;
  /** The room for the row names (as the other time charts', so they line up). */
  labelWidth: number;
  /** The colours, low to high (stable: a module-level function). */
  colorInterpolator: (t: number) => string;
  /** The values at the bottom and top of the colours (absent: 0 to what the data reaches). */
  min?: number;
  max?: number;
  /** The values' unit (after the colour bar's top value), and how a value reads in the tooltip and the bar. */
  unit?: string;
  format?: (v: number) => string;
  barFormat?: (v: number) => string;
}

/**
 * A heatmap chart: a row per series, a cell per time bin coloured by its value, and a colour bar above it. Row names
 * show while they fit; the tooltip names a hovered row. (The activity chart's rates; the learning matrix's changes.)
 */
export function HeatmapChart(p: HeatmapChartProps) {
  const interpolator = p.colorInterpolator;
  const format = p.format ?? hz;
  const unit = p.unit ?? "Hz";
  // (stable, so the plot's draw function doesn't change with each render)
  const valueDomain = useMemo<[number, number] | undefined>(() => (p.max === undefined ? undefined : [p.min ?? 0, p.max]), [p.min, p.max]);
  const range = useMemo(() => new RangeStore(), []);
  const showNames = p.names.length <= 60;
  return (
    <div className="grid gap-1">
      <div className="flex justify-end pr-5 text-muted-foreground" data-testid="activity-color-bar">
        {valueDomain ? (
          <ColorBar colorInterpolator={interpolator} range={valueDomain} label={unit} {...(p.barFormat ? { formatter: p.barFormat } : {})} />
        ) : (
          <LiveColorBar colorInterpolator={interpolator} store={range} label={unit} {...(p.barFormat ? { formatter: p.barFormat } : {})} />
        )}
      </div>
      <Chart
        key={p.chartKey}
        chartId={p.chartId}
        width={p.width}
        height={p.height}
        dataSource={p.dataSource}
        color={p.colors.color}
        backgroundColor={p.colors.backgroundColor}
        windowingTime={p.bufferMs}
        dataUpdatePeriod={16}
        margin={{ left: p.labelWidth, right: 20, bottom: 48 }}
      >
        <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={p.timeDomain} label="t (ms)" />
        <OrdinalAxis
          axisId="y-axis-1"
          location={AxisLocation.Left}
          categories={p.names}
          label={showNames ? "" : `${p.names.length} rows`}
          font={showNames ? { size: 9 } : { color: "transparent" }}
        />
        <HeatmapPlot colorInterpolator={interpolator} valueDomain={valueDomain} onValueRangeChange={range.report} withCadence={p.cadence} {...ZOOM} />
        <Tooltip visible style={{ ...p.colors.tooltip, backgroundOpacity: 0.9 }}>
          <HeatmapTooltipContent xFormatter={ms} yFormatter={format} />
        </Tooltip>
      </Chart>
    </div>
  );
}
