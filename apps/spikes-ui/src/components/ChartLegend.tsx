import { Legend, type LegendStyle } from "stream-charts";
import type { LegendLayout, LegendPosition } from "../chartView";
import type { ChartColors } from "../theme";
import { ChartLegendHorizontal } from "./ChartLegendHorizontal";

/** The page's legend style: its text colour and size; no box beside the chart, a translucent one over the plot. */
export const legendStyle = (colors: ChartColors, overPlot = false) =>
  ({
    fontSize: 12,
    fontFamily: "inherit",
    fontColor: colors.color,
    backgroundColor: colors.backgroundColor,
    backgroundOpacity: overPlot ? 0.85 : 0,
    borderColor: colors.color,
    borderWidth: 0,
    borderOpacity: 0.3,
    borderRadius: 4,
    padding: overPlot ? 6 : 0,
    rowGap: 4,
    swatchWidth: 16,
    swatchHeight: 3,
    swatchLabelGap: 6,
  }) satisfies Partial<LegendStyle>;

/** Positions that draw the legend over the plot, in a corner (the others go in a host beside the chart). */
export const overPlot = (position: LegendPosition) => position.includes("-");

/**
 * A chart's legend, inside the <Chart> (so hovering an entry highlights its series in the plot, and hovering a series
 * highlights its entry), in the page's colours and type: in a row (ChartLegendHorizontal) or a column (stream-charts'
 * Legend); drawn into `host` (an element above, below or beside the chart: see ChartStack's `legendHost`), or, for a
 * corner `position`, over the plot. `seriesNames`: the chart's series, when its styles map holds others too.
 */
export function ChartLegend({
  host,
  colors,
  layout = "row",
  position = "below",
  seriesNames,
}: {
  host: HTMLElement | null;
  colors: ChartColors;
  layout?: LegendLayout;
  position?: LegendPosition;
  seriesNames?: readonly string[];
}) {
  const corner = overPlot(position);
  if (!corner && !host) return null;
  const placement = corner
    ? { location: position as "top-left" | "top-right" | "bottom-left" | "bottom-right", offset: { x: 8, y: 8 } }
    : { container: { current: host } };
  const style = legendStyle(colors, corner);
  return layout === "row" ? (
    <ChartLegendHorizontal visible {...placement} style={style} seriesNames={seriesNames} />
  ) : (
    <Legend visible {...placement} style={style} />
  );
}
