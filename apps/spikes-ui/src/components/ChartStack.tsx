import { Pencil } from "lucide-react";
import type { ReactNode } from "react";
import type { ChartType, LegendPosition } from "../chartView";
import { Heading, Panel } from "./kit";
import { ViewLegend } from "./ViewLegend";

/** One chart of a layout, ready to show: its content, and what its section says about it. */
export interface StackItem {
  key: string;
  /** Its place in the layout. */
  index: number;
  type: ChartType;
  title?: string;
  /** The series it draws, in order, with their colours (rate and membrane charts): for its legend and its section's
   *  data-series and data-series-colors. */
  series?: Array<{ name: string; color: string; width?: number }>;
  legend?: boolean;
  /** Receives the element the chart draws its legend into (stream-charts' Legend, inside the chart, so hovering
   *  highlights; see ChartLegend). Without it, a legend is ViewLegend, which doesn't highlight. */
  legendHost?: (element: HTMLElement | null) => void;
  /** Where the legend goes (see chartView.ts's LegendPosition): its host above, below or right of the chart; a
   *  corner draws it over the plot. */
  legendPosition?: LegendPosition;
  /** Raster rows shown. */
  rows?: number;
  /** Whether the inputs' on-times are shaded behind it. */
  bands?: boolean;
  /** In a panel of its own (false: the content brings its own, e.g. the weights panel). */
  framed: boolean;
  /** The content draws its own header row: its title (with data-testid="view-chart-title" when the layout gives one)
   *  and a ChartEditButton. The stack then draws neither (e.g. the 3D view, whose header has its own controls). */
  ownHeader?: boolean;
  content: ReactNode;
}

/** The pencil that opens the layout editor at a chart: in its header, beside its title, never over the chart. */
export function ChartEditButton({ type, onClick }: { type: ChartType; onClick: () => void }) {
  return (
    <button
      type="button"
      className="shrink-0 rounded-md p-1 text-muted-foreground opacity-60 hover:bg-muted hover:text-foreground hover:opacity-100"
      title="Edit this chart in the layout"
      aria-label={`Edit the ${type} chart in the layout`}
      onClick={onClick}
      data-testid="view-chart-edit"
    >
      <Pencil className="size-3.5" />
    </button>
  );
}

/**
 * A layout's charts, in its order (see chartView.ts). Each is a <section data-testid="view-chart"> saying what it
 * shows (data-chart-type, data-series, data-series-colors, data-rows, data-bands), with its title and, when on, its
 * legend.
 */
export function ChartStack({ items, onEdit }: { items: StackItem[]; onEdit?: (index: number) => void }) {
  return (
    <>
      {items.map((item) => {
        const edit = onEdit && item.framed && !item.ownHeader && <ChartEditButton type={item.type} onClick={() => onEdit(item.index)} />;
        const body = (
          <>
            {!item.ownHeader && (item.title || edit) && (
              <div className="flex items-center gap-2">
                {item.title ? (
                  <div className="flex-1" data-testid="view-chart-title">
                    <Heading>{item.title}</Heading>
                  </div>
                ) : (
                  <div className="flex-1" />
                )}
                {edit}
              </div>
            )}
            {(() => {
              const shown = item.legend && item.series && item.series.length > 0;
              if (!shown) return item.content;
              if (!item.legendHost) return (
                <>
                  {item.content}
                  <ViewLegend items={item.series!} />
                </>
              );
              // stream-charts' legend draws into this host, placed as the layout says (over the plot: no host).
              const position = item.legendPosition ?? "below";
              const host = <div ref={item.legendHost} className={position === "right" ? "w-44 shrink-0 pt-2" : "relative"} data-testid="view-legend" data-position={position} />;
              if (position === "above") return <>{host}{item.content}</>;
              if (position === "right") return <div className="flex items-start gap-3"><div className="min-w-0">{item.content}</div>{host}</div>;
              if (position === "below") return <>{item.content}{host}</>;
              return <div className="relative" data-testid="view-legend" data-position={position}>{item.content}</div>;
            })()}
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
