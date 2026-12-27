import {
  AxisLocation,
  Chart,
  ContinuousAxis,
  defaultLineStyle,
  ScatterPlot,
  ScatterPlotTooltipContent,
  Tooltip,
  type SeriesLineStyle,
  type TimeSeriesDataSource,
} from "stream-charts";
import { simClock } from "../simClock";
import { ZOOM } from "../chartSettings";
import type { LegendLayout, LegendPosition } from "../chartView";
import type { ChartColors } from "../theme";
import { ChartLegend } from "./ChartLegend";

const ms = (v: number) => `${v.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })} ms`;

/** One line style per name, in order: the given style, or the default series color when there is none. */
export function membraneSeriesStyles(names: string[], styles: Map<string, SeriesLineStyle>, colors: ChartColors): Map<string, SeriesLineStyle> {
  return new Map(
    names.map((name) => [name, styles.get(name) ?? { ...defaultLineStyle(), color: colors.series, highlightColor: colors.highlight }]),
  );
}

export interface MembraneChartProps {
  dataSource: TimeSeriesDataSource;
  names: string[];
  styles: Map<string, SeriesLineStyle>;
  colors: ChartColors;
  width: number;
  height: number;
  timeDomain: [number, number];
  /** Changing it remounts the chart (the chart settings' key). */
  chartKey: string;
  bufferMs: number;
  cadence: boolean;
  /** stream-charts' id for this chart, unique among the charts on screen (the Inspector's membrane chart is 3); with
   *  several membrane charts in a layout, give each its own. */
  chartId?: number;
  /** Where to draw its legend (stream-charts': hovering an entry highlights its trace); absent or null: none. */
  legendHost?: HTMLElement | null;
  /** Its legend's layout and place (see ChartLegend); a corner draws it over the plot, without a host. */
  legendLayout?: LegendLayout;
  legendPosition?: LegendPosition;
}

/** Membrane potential (mV) traces, one series per name. No legend: that is a separate component. */
export function MembraneChart(p: MembraneChartProps) {
  return (
    <Chart
      key={p.chartKey}
      chartId={p.chartId ?? 20}
      width={p.width}
      height={p.height}
      dataSource={p.dataSource}
      color={p.colors.color}
      backgroundColor={p.colors.backgroundColor}
      seriesStyles={membraneSeriesStyles(p.names, p.styles, p.colors)}
      clock={simClock}
      windowingTime={p.bufferMs}
      dataUpdatePeriod={16}
      margin={{ left: 48, right: 20, bottom: 48 }}
    >
      <ContinuousAxis axisId="x-axis-1" location={AxisLocation.Bottom} domain={p.timeDomain} label="t (ms)" />
      <ContinuousAxis axisId="y-axis-1" location={AxisLocation.Left} domain={[-1, 15]} label="mV" autoScale />
      <ScatterPlot withCadence={p.cadence} {...ZOOM} />
      <Tooltip visible style={{ ...p.colors.tooltip, backgroundOpacity: 0.9 }}>
        <ScatterPlotTooltipContent
          xLabel="t (ms)"
          yLabel="mV"
          xValueFormatter={ms}
          xChangeFormatter={(a, b) => ms(b - a)}
          yValueFormatter={(v) => v.toFixed(2)}
          yChangeFormatter={(a, b) => `${b - a >= 0 ? "+" : ""}${(b - a).toFixed(2)} mV`}
        />
      </Tooltip>
      <ChartLegend
        host={p.legendHost ?? null}
        colors={p.colors}
        layout={p.legendLayout}
        position={p.legendPosition}
        seriesNames={p.names}
      />
    </Chart>
  );
}
