import { type CSSProperties, useMemo } from "react";
import { createPortal } from "react-dom";
import * as d3 from "d3";
import { defaultLegendStyle, type LegendProps, type LegendStyle, useChart, useHoveredSeries, usePlotDimensions } from "stream-charts";

/**
 * stream-charts' Legend, laid out in a row (wrapping) instead of a column. Same props, same behaviour: placed among
 * a <Chart>'s children; drawn into `container` when given, else over the plot at `location` (+ `offset`); its series
 * are the chart's, through the chart's `seriesFilter`, coloured by its `seriesStyles`; hovering an entry highlights
 * its series in the plot (through the chart's shared hovered-series state), and hovering a series highlights its
 * entry, fading the others.
 *
 * One difference: stream-charts doesn't export the hook its Legend reads the chart's series from (`useInitialData`),
 * so this takes them from `seriesStyles`' keys, in order. When a chart's styles map holds more than its own series,
 * pass them as `seriesNames`.
 */
export function ChartLegendHorizontal(props: LegendProps & { seriesNames?: readonly string[] }) {
  const { visible, location = "top-right", offset = { x: 10, y: 10 }, style, container, seriesNames } = props;
  const { canvas, color, seriesStyles, seriesFilter } = useChart();
  const { hoveredSeriesName, setHoveredSeriesName } = useHoveredSeries();
  const { margin } = usePlotDimensions();
  const s: LegendStyle = { ...defaultLegendStyle, ...style };

  const names = useMemo(
    () => (seriesNames ?? [...seriesStyles.keys()]).filter((name) => seriesFilter.test(name)),
    [seriesNames, seriesStyles, seriesFilter],
  );
  if (!visible || names.length === 0) return null;
  const target = container?.current ?? canvas?.parentElement ?? null;
  if (!target) return null;

  const withOpacity = (c: string, opacity: number) => {
    const rgb = d3.color(c)?.rgb();
    return rgb ? `rgba(${rgb.r},${rgb.g},${rgb.b},${opacity})` : c;
  };
  // Over the plot (no container): anchored to a corner of the plot area, as stream-charts' Legend is.
  const anchor: CSSProperties = container
    ? {}
    : {
        position: "absolute",
        ...(location.startsWith("top") ? { top: margin.top + offset.y } : { bottom: margin.bottom + offset.y }),
        ...(location.endsWith("left") ? { left: margin.left + offset.x } : { right: margin.right + offset.x }),
        maxWidth: `calc(100% - ${margin.left + margin.right + 2 * offset.x}px)`,
      };
  const box: CSSProperties = {
    ...anchor,
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    columnGap: 12,
    rowGap: s.rowGap,
    backgroundColor: withOpacity(s.backgroundColor, s.backgroundOpacity),
    border: `${s.borderWidth}px solid ${withOpacity(s.borderColor, s.borderOpacity)}`,
    borderRadius: s.borderRadius,
    padding: s.padding,
    fontFamily: s.fontFamily,
    fontSize: s.fontSize,
    color: s.fontColor,
    boxSizing: "border-box",
    zIndex: 10,
    transition: `opacity ${s.transitionDuration}ms ease-in-out`,
  };
  const anyHovered = hoveredSeriesName !== null;
  return createPortal(
    <div style={box} data-legend="horizontal">
      {names.map((name) => {
        const hovered = name === hoveredSeriesName;
        return (
          <div
            key={name}
            data-series={name}
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: s.swatchLabelGap,
              whiteSpace: "nowrap",
              cursor: "default",
              opacity: anyHovered && !hovered ? 0.35 : 1,
              fontWeight: hovered ? "bold" : "normal",
              transition: "opacity 0.15s, font-weight 0s",
            }}
            onMouseEnter={() => setHoveredSeriesName(name)}
            onMouseLeave={() => setHoveredSeriesName(null)}
          >
            <span
              style={{
                display: "inline-block",
                width: s.swatchWidth,
                height: s.swatchHeight,
                backgroundColor: seriesStyles.get(name)?.color ?? color,
                borderRadius: s.swatchHeight / 2,
                flexShrink: 0,
              }}
            />
            <span>{name}</span>
          </div>
        );
      })}
    </div>,
    target,
  );
}
