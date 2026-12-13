/**
 * A compact legend for a chart view: one entry per series, a short line in the series' colour (its thickness
 * follows the drawn width) and the series name. With onToggle, each entry is a button that calls it with the name,
 * so a click can hide or show that series. Renders nothing when there are no items.
 */
export function ViewLegend({
  items,
  onToggle,
  onHover,
  hovered = null,
}: {
  /** `ring`: the swatch is a ring (e.g. inhibitory neurons in the 3D view). */
  items: { name: string; color: string; width?: number; ring?: boolean }[];
  onToggle?: (name: string) => void;
  /** The entry under the pointer (null: none), e.g. to pick out what it stands for. */
  onHover?: (name: string | null) => void;
  /** The hovered entry: it's emphasised and the others fade, as in stream-charts' legends. */
  hovered?: string | null;
}) {
  if (items.length === 0) return null;
  return (
    <div data-testid="view-legend" className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      {items.map((item) => {
        const content = (
          <>
            {item.ring ? (
              <span aria-hidden="true" className="inline-block size-2.5 shrink-0 rounded-full border-2" style={{ borderColor: item.color }} />
            ) : (
              <span aria-hidden="true" className="inline-block w-4 shrink-0" style={{ height: item.width ?? 2, backgroundColor: item.color }} />
            )}
            {item.name}
          </>
        );
        const hover = {
          onMouseEnter: onHover && (() => onHover(item.name)),
          onMouseLeave: onHover && (() => onHover(null)),
          style: hovered === null ? undefined : { opacity: hovered === item.name ? 1 : 0.35 },
          "data-hovered": hovered === item.name ? "true" : undefined,
        };
        return onToggle ? (
          <button
            key={item.name}
            type="button"
            data-testid="view-legend-item"
            className={`inline-flex items-center gap-1.5 hover:text-foreground${hovered === item.name ? " font-medium text-foreground" : ""}`}
            onClick={() => onToggle(item.name)}
            {...hover}
          >
            {content}
          </button>
        ) : (
          <span
            key={item.name}
            data-testid="view-legend-item"
            className={`inline-flex items-center gap-1.5${onHover ? " cursor-default" : ""}${hovered === item.name ? " font-medium text-foreground" : ""}`}
            {...hover}
          >
            {content}
          </span>
        );
      })}
    </div>
  );
}
