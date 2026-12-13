import { ArrowLeft, ArrowRight, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet";
import { type DocLink, docHeadings, pageTitle } from "../notes";
import { type ContentsEntry, ContentsMenu } from "./ContentsMenu";
import { MarkdownDoc } from "./MarkdownDoc";
import { useDrawerWidth } from "./useDrawerWidth";

// The same width as the notes drawer (dragging either sets both).
const STORAGE_KEY = "spikes.notesWidth";
const noImage = () => Promise.resolve(null);

interface Place {
  path: string;
  anchor: string | null;
}

/**
 * Help pages bundled with the app (Markdown, rendered as the notes are), in a drawer that opens on the right like the
 * project's notes and as wide (dragging either sets both), closed by its Close button or Escape. It shows one page at a
 * time, starting with `initialPath` (the first page if it's absent or not one of them); links between the pages and to headings work, and Back and Forward retrace them. Its
 * Contents dropdown lists the pages, with the headings of the one being shown.
 */
export function HelpDrawer({
  title,
  pages,
  initialPath,
  initialAnchor,
  onClose,
}: {
  title: string;
  pages: Array<{ path: string; source: string }>;
  /** The page to show first (read on mount only). */
  initialPath?: string;
  /** A heading on that page to scroll to first (its id, as the page's anchors give it). */
  initialAnchor?: string;
  onClose: () => void;
}) {
  const [width, drag] = useDrawerWidth(STORAGE_KEY);
  const [history, setHistory] = useState<Place[]>(() => [{ path: pages.find((p) => p.path === initialPath)?.path ?? pages[0]?.path ?? "", anchor: initialAnchor ?? null }]);
  const [at, setAt] = useState(0);
  const body = useRef<HTMLDivElement>(null);
  const place = history[at]!;
  const page = pages.find((p) => p.path === place.path) ?? pages[0];
  // Every page visited stays rendered (hidden when it isn't the one shown), so going back to one is instant: typesetting
  // a page's math is the slow part.
  const [visited, setVisited] = useState<string[]>(() => (page ? [page.path] : []));
  if (page && !visited.includes(page.path)) setVisited([...visited, page.path]);
  const outline = useMemo(
    () => pages.map((p) => ({ ...p, title: pageTitle(p.source, p.path), headings: docHeadings(p.source, 3).filter((h) => h.level > 1) })),
    [pages],
  );

  // Arrived: at the heading asked for, or the top of the page.
  useEffect(() => {
    if (!body.current) return;
    const shown = body.current.querySelector(`[data-help-page="${CSS.escape(place.path)}"]`);
    const el = place.anchor && shown ? shown.querySelector(`[id="${CSS.escape(place.anchor)}"]`) : null;
    if (el) el.scrollIntoView({ block: "start" });
    else body.current.scrollTo({ top: 0 });
  }, [place, at]);

  const go = useCallback(
    (to: Place) => {
      setHistory((h) => [...h.slice(0, at + 1), to]);
      setAt((i) => i + 1);
    },
    [at],
  );
  const onLink = useCallback(
    (link: DocLink) => {
      if (link.kind === "anchor") go({ path: place.path, anchor: link.id });
      else if (link.kind === "page" && pages.some((p) => p.path === link.path)) go({ path: link.path, anchor: link.anchor });
    },
    [go, place.path, pages],
  );
  const contents: ContentsEntry[] = outline.flatMap((p, i) => [
    { key: p.path, label: p.title, level: 1, number: `${i + 1}.`, current: p.path === place.path, testId: `help-toc-page-${p.path}`, onSelect: () => go({ path: p.path, anchor: null }) },
    ...(p.path === place.path ? p.headings.map((h) => ({ key: `${p.path}#${h.id}`, label: h.text, level: h.level, current: h.id === place.anchor, onSelect: () => go({ path: p.path, anchor: h.id }) })) : []),
  ]);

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
          <ContentsMenu entries={contents} testId="help" />
          <span className="min-w-0 flex-1 truncate px-2 text-sm font-medium" data-testid="help-title">
            {title}
            {page && page.path !== pages[0]?.path && <span className="font-normal text-muted-foreground"> · {pageTitle(page.source, page.path)}</span>}
          </span>
          <Button variant="outline" size="sm" onClick={onClose} data-testid="help-close">
            <X data-icon="inline-start" />
            Close
          </Button>
        </div>
        <div ref={body} className="min-h-0 flex-1 overflow-y-auto px-6 py-4" data-testid="help-body">
          {pages
            .filter((p) => visited.includes(p.path))
            .map((p) => (
              <div key={p.path} data-help-page={p.path} hidden={p.path !== page?.path}>
                <MarkdownDoc source={p.source} page={p.path} onLink={onLink} loadImage={noImage} />
              </div>
            ))}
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
