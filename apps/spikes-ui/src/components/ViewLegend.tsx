/**
 * A compact legend for a chart view: one entry per series, a short line in the series' colour (its thickness
 * follows the drawn width) and the series name. With onToggle, each entry is a button that calls it with the name,
 * so a click can hide or show that series. Renders nothing when there are no items.
 */
export function ViewLegend({
  items,
  onToggle,
}: {
  items: { name: string; color: string; width?: number }[];
  onToggle?: (name: string) => void;
}) {
  if (items.length === 0) return null;
  return (
    <div data-testid="view-legend" className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
      {items.map((item) => {
        const content = (
          <>
            <span
              aria-hidden="true"
              className="inline-block w-4 shrink-0"
              style={{ height: item.width ?? 2, backgroundColor: item.color }}
            />
            {item.name}
          </>
        );
        return onToggle ? (
          <button
            key={item.name}
            type="button"
            data-testid="view-legend-item"
            className="inline-flex items-center gap-1.5 hover:text-foreground"
            onClick={() => onToggle(item.name)}
          >
            {content}
          </button>
        ) : (
          <span key={item.name} data-testid="view-legend-item" className="inline-flex items-center gap-1.5">
            {content}
          </span>
        );
      })}
    </div>
  );
}
