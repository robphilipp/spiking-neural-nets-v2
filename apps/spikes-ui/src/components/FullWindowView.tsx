import { Minimize2 } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { cn } from "cn";
import { Button } from "@/components/ui/button";

/** Room left under the view for the 3D view's help line. */
const CAPTION = 40;

/** One item of the strip of run data: a label and its value (in the warning colour when `warn`). */
export interface StripItem {
  label: string;
  value: ReactNode;
  warn?: boolean;
  testId?: string;
}

/**
 * A view filling the whole window (over the sidebar and the page), with a compact strip at its top: `title` (e.g. the
 * run's state and what's running) and `items` (the run's most important numbers), and a button to go back. Escape
 * goes back, too. `children` draws the view at the size it's given.
 */
export function FullWindowView({
  title,
  items,
  actions,
  onExit,
  children,
}: {
  title: ReactNode;
  items: StripItem[];
  /** More controls for the strip's right end, before the exit button (e.g. a toggle). */
  actions?: ReactNode;
  onExit: () => void;
  children: (width: number, height: number) => ReactNode;
}) {
  // The size the view gets: the room under the strip, less its help line.
  const [size, setSize] = useState({ width: window.innerWidth, height: Math.max(200, window.innerHeight - 120) });
  const observer = useRef<ResizeObserver | null>(null);
  const area = useCallback((element: HTMLElement | null) => {
    observer.current?.disconnect();
    if (!element) return;
    const measure = (width: number, height: number) =>
      setSize({ width: Math.max(200, Math.floor(width)), height: Math.max(200, Math.floor(height) - CAPTION) });
    const box = element.getBoundingClientRect();
    measure(box.width, box.height);
    observer.current = new ResizeObserver(([entry]) => entry && measure(entry.contentRect.width, entry.contentRect.height));
    observer.current.observe(element);
  }, []);
  useEffect(() => () => observer.current?.disconnect(), []);

  // Escape goes back (unless something on top of the view, e.g. a menu, takes it first).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.defaultPrevented) onExit();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onExit]);

  return createPortal(
    <div className="fixed inset-0 z-40 flex flex-col bg-background" data-testid="full-window-view">
      <div className="grid gap-1 border-b px-4 py-1.5 text-xs" data-testid="full-window-stats">
        {/* The title (state, network, size) and the actions; below them, the figures. */}
        <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <div className="flex min-w-0 items-center gap-2 text-sm font-medium">{title}</div>
          <div className="ml-auto flex items-center gap-3">
            {actions}
            <Button variant="outline" size="sm" onClick={onExit} title="Back to the page (Escape)" data-testid="exit-full-window">
              <Minimize2 data-icon="inline-start" />
              Exit full window
            </Button>
          </div>
        </div>
        <div className="flex flex-wrap items-start gap-x-6 gap-y-1">
          {items.map((item) => (
            // As the timing panel's: the label above, the figure below, both right-aligned; the figure monospace with
            // its spaces kept, so a fixed-width figure (statFormat.ts) keeps its place.
            <div key={item.label} className="grid justify-items-end whitespace-nowrap" data-testid={item.testId}>
              <span className="text-muted-foreground">{item.label}</span>
              <span className={cn("font-mono whitespace-pre", item.warn && "text-warning")}>{item.value}</span>
            </div>
          ))}
        </div>
      </div>
      <div ref={area} className="min-h-0 flex-1 px-4 pt-2">
        {children(size.width, size.height)}
      </div>
    </div>,
    document.body,
  );
}
