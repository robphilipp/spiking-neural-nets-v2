import { ArrowLeft, ArrowRight, ListTree, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet";
import { type DocLink, docHeadings } from "../notes";
import { MarkdownDoc } from "./MarkdownDoc";
import { useDrawerWidth } from "./useDrawerWidth";

const STORAGE_KEY = "spikes.helpWidth";
const noImage = () => Promise.resolve(null);

/**
 * A help page bundled with the app (Markdown, as the notes are rendered), in a drawer that opens on the right like the
 * project's notes: 3/4 of the window wide to begin with, resizable by its left edge, closed by its Close button or
 * Escape. Its contents list the page's headings; links to headings go there, and Back and Forward retrace them.
 */
export function HelpDrawer({ title, source, onClose }: { title: string; source: string; onClose: () => void }) {
  const [width, drag] = useDrawerWidth(STORAGE_KEY);
  const [history, setHistory] = useState<Array<string | null>>([null]);
  const [at, setAt] = useState(0);
  const [tocOpen, setTocOpen] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  const anchor = history[at] ?? null;
  const headings = useMemo(() => docHeadings(source, 3).filter((h) => h.level > 1), [source]);

  // Arrived: at the heading asked for, or the top.
  useEffect(() => {
    if (!body.current) return;
    const el = anchor ? body.current.querySelector(`[id="${CSS.escape(anchor)}"]`) : null;
    if (el) el.scrollIntoView({ block: "start" });
    else body.current.scrollTo({ top: 0 });
  }, [anchor, at]);

  const go = useCallback(
    (to: string | null) => {
      setHistory((h) => [...h.slice(0, at + 1), to]);
      setAt((i) => i + 1);
    },
    [at],
  );
  const onLink = useCallback((link: DocLink) => link.kind === "anchor" && go(link.id), [go]);

  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent
        side="right"
        showCloseButton={false}
        className="gap-0 p-0"
        style={{ width, maxWidth: "none" }}
        data-testid="help-drawer"
        aria-describedby={undefined}
        onPointerDownOutside={(e) => e.preventDefault()}
        onInteractOutside={(e) => e.preventDefault()}
      >
        <SheetTitle className="sr-only">Help: {title}</SheetTitle>
        <SheetDescription className="sr-only">{title}</SheetDescription>
        <div className="flex items-center gap-1 border-b px-3 py-2">
          <Button variant="ghost" size="icon-sm" disabled={at === 0} onClick={() => setAt(at - 1)} aria-label="Back" data-testid="help-back">
            <ArrowLeft />
          </Button>
          <Button variant="ghost" size="icon-sm" disabled={at >= history.length - 1} onClick={() => setAt(at + 1)} aria-label="Forward" data-testid="help-forward">
            <ArrowRight />
          </Button>
          <Button variant={tocOpen ? "secondary" : "ghost"} size="sm" onClick={() => setTocOpen(!tocOpen)} aria-expanded={tocOpen} data-testid="help-contents">
            <ListTree data-icon="inline-start" />
            Contents
          </Button>
          <span className="min-w-0 flex-1 truncate px-2 text-sm font-medium" data-testid="help-title">
            {title}
          </span>
          <Button variant="outline" size="sm" onClick={onClose} data-testid="help-close">
            <X data-icon="inline-start" />
            Close
          </Button>
        </div>
        {tocOpen && (
          <nav className="max-h-[45%] overflow-y-auto border-b px-3 py-2" aria-label="Table of contents" data-testid="help-toc">
            <ul className="flex flex-col">
              {headings.map((h) => (
                <li key={h.id} style={{ paddingLeft: (h.level - 2) * 16 }}>
                  <button
                    type="button"
                    onClick={() => go(h.id)}
                    className={
                      h.level === 2
                        ? "w-full truncate rounded px-2 py-1 text-left text-sm font-medium hover:bg-muted"
                        : "w-full truncate rounded px-2 py-0.5 text-left text-xs text-muted-foreground hover:bg-muted hover:text-foreground"
                    }
                  >
                    {h.text}
                  </button>
                </li>
              ))}
            </ul>
          </nav>
        )}
        <div ref={body} className="min-h-0 flex-1 overflow-y-auto px-6 py-4" data-testid="help-body">
          <MarkdownDoc source={source} page="help.md" onLink={onLink} loadImage={noImage} />
        </div>
        {/* The handle on the left edge. */}
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize the help"
          onPointerDown={drag}
          className="absolute top-0 left-0 h-full w-2 cursor-col-resize hover:bg-primary/20 active:bg-primary/30"
          data-testid="help-resize"
        />
      </SheetContent>
    </Sheet>
  );
}
