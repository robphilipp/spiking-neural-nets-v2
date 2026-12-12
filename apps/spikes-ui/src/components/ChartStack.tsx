import type { ReactNode } from "react";
import type { ChartType } from "../chartView";
import { Heading, Panel } from "./kit";
import { ViewLegend } from "./ViewLegend";

/** One chart of a layout, ready to show: its content, and what its section says about it. */
export interface StackItem {
  key: string;
  type: ChartType;
  title?: string;
  /** The series it draws, in order, with their colours (rate and membrane charts): for its legend and its section's
   *  data-series and data-series-colors. */
  series?: Array<{ name: string; color: string; width?: number }>;
  legend?: boolean;
  /** Raster rows shown. */
  rows?: number;
  /** Whether the inputs' on-times are shaded behind it. */
  bands?: boolean;
  /** In a panel of its own (false: the content brings its own, e.g. the weights panel). */
  framed: boolean;
  content: ReactNode;
}

/**
 * A layout's charts, in its order (see chartView.ts). Each is a <section data-testid="view-chart"> saying what it
 * shows (data-chart-type, data-series, data-series-colors, data-rows, data-bands), with its title and, when on, its
 * legend.
 */
export function ChartStack({ items }: { items: StackItem[] }) {
  return (
    <>
      {items.map((item) => {
        const body = (
          <>
            {item.title && (
              <div data-testid="view-chart-title">
                <Heading>{item.title}</Heading>
              </div>
            )}
            {item.content}
            {item.legend && item.series && item.series.length > 0 && <ViewLegend items={item.series} />}
          </>
        );
        return (
          <section
            key={item.key}
            data-testid="view-chart"
            data-chart-type={item.type}
            data-series={item.series?.map((s) => s.name).join(",")}
            data-series-colors={item.series?.map((s) => s.color.toLowerCase()).join(",")}
            data-rows={item.rows}
            data-bands={item.bands ? "true" : undefined}
          >
            {/* (Nothing to show yet, e.g. before a build: no empty panel.) */}
            {item.framed && (item.content || item.title) ? <Panel>{body}</Panel> : body}
          </section>
        );
      })}
    </>
  );
}
