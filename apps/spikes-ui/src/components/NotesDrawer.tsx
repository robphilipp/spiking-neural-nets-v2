import { ArrowLeft, ArrowRight, ListTree, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { cn } from "cn";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet";
import { listDocPages, pickFolder, readDocBytes, readDocText } from "../files";
import { type DocLink, docHeadings, orderPages, pageTitle } from "../notes";
import { MarkdownDoc } from "./MarkdownDoc";

const MIN_WIDTH = 360;
const EDGE = 32;
const STORAGE_KEY = "spikes.notesWidth";

/** The drawer's width: what the user last dragged it to, else 3/4 of the window; kept inside the window. */
const clampWidth = (w: number) => Math.max(Math.min(MIN_WIDTH, window.innerWidth - EDGE), Math.min(w, window.innerWidth - EDGE));
function initialWidth(): number {
  try {
    const saved = Number(localStorage.getItem(STORAGE_KEY));
    if (Number.isFinite(saved) && saved > 0) return clampWidth(saved);
  } catch {
    // no storage: the default
  }
  return clampWidth(Math.round(window.innerWidth * 0.75));
}

const MIME: Record<string, string> = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", svg: "image/svg+xml", webp: "image/webp" };

interface Place {
  path: string;
  anchor: string | null;
}

/**
 * A project's notes in a drawer that opens on the right (closed by its Close button or Escape, not by clicking outside it), 3/4 of the window wide to begin with and resizable by its left
 * edge. It shows `entry` (a Markdown page of the project) and follows links to the project's other pages; the table of
 * contents is made from the Markdown pages in the entry's folder.
 */
export function NotesDrawer({ folder, entry, title, onClose }: { folder: string; entry: string; title: string; onClose: () => void }) {
  const [width, setWidth] = useState(initialWidth);
  const [history, setHistory] = useState<Place[]>([{ path: entry, anchor: null }]);
  const [at, setAt] = useState(0);
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tocOpen, setTocOpen] = useState(false);
  /** Bumped to read everything again (after the folder's access was granted). */
  const [retry, setRetry] = useState(0);
  const [forbidden, setForbidden] = useState(false);
  const [pages, setPages] = useState<Array<{ path: string; title: string; headings: ReturnType<typeof docHeadings> }>>([]);
  const body = useRef<HTMLDivElement>(null);
  const images = useRef(new Map<string, Promise<string | null>>());
  const place = history[at]!;

  // The pages of the notes (from the folder), with their titles and headings.
  useEffect(() => {
    let live = true;
    void (async () => {
      const paths = orderPages(await listDocPages(folder, entry), entry);
      const read = await Promise.all(
        paths.map(async (path) => {
          try {
            const md = await readDocText(folder, path);
            return { path, title: pageTitle(md, path), headings: docHeadings(md, 3).filter((h) => h.level > 1) };
          } catch {
            return { path, title: path, headings: [] };
          }
        }),
      );
      if (live) setPages(read);
    })();
    return () => {
      live = false;
    };
  }, [folder, entry, retry]);

  // The page being shown.
  useEffect(() => {
    let live = true;
    setError(null);
    setForbidden(false);
    readDocText(folder, place.path).then(
      (t) => live && setText(t),
      (e: unknown) => {
        if (!live) return;
        const why = e instanceof Error ? e.message : String(e);
        setText(null);
        setError(`${place.path} can't be read: ${why}`);
        // The app may read only the folders the user has picked, and a folder picked before the notes existed doesn't
        // include its subfolders: picking it again does.
        setForbidden(/forbidden|not allowed|scope/i.test(why));
      },
    );
    return () => {
      live = false;
    };
  }, [folder, place.path, retry]);

  // Arrived: at the heading asked for, or the top.
  useEffect(() => {
    if (text === null || !body.current) return;
    const el = place.anchor ? body.current.querySelector(`[id="${CSS.escape(place.anchor)}"]`) : null;
    if (el) el.scrollIntoView({ block: "start" });
    else body.current.scrollTo({ top: 0 });
  }, [text, place]);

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
      else if (link.kind === "page") go({ path: link.path, anchor: link.anchor });
    },
    [go, place.path],
  );
  const loadImage = useCallback(
    (path: string) => {
      let p = images.current.get(path);
      if (!p) {
        p = readDocBytes(folder, path).then(
          (bytes) => URL.createObjectURL(new Blob([bytes as BlobPart], { type: MIME[path.split(".").pop()!.toLowerCase()] ?? "application/octet-stream" })),
          () => null,
        );
        images.current.set(path, p);
      }
      return p;
    },
    [folder],
  );
  useEffect(() => {
    const cache = images.current;
    return () => {
      for (const p of cache.values()) void p.then((u) => u && URL.revokeObjectURL(u));
      cache.clear();
    };
  }, [folder]);

  // Dragging the right edge sets the width.
  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => setWidth(clampWidth(window.innerWidth - m.clientX));
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      setWidth((w) => {
        try {
          localStorage.setItem(STORAGE_KEY, String(w));
        } catch {
          // not kept
        }
        return w;
      });
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  };
  useEffect(() => {
    const onResize = () => setWidth((w) => clampWidth(w));
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const current = useMemo(() => pages.find((p) => p.path === place.path), [pages, place.path]);
  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent side="right" showCloseButton={false} className="gap-0 p-0" style={{ width, maxWidth: "none" }} data-testid="notes-drawer" aria-describedby={undefined} onPointerDownOutside={(e) => e.preventDefault()} onInteractOutside={(e) => e.preventDefault()}>
        <SheetTitle className="sr-only">Notes: {title}</SheetTitle>
        <SheetDescription className="sr-only">The project's notes</SheetDescription>
        <div className="flex items-center gap-1 border-b px-3 py-2">
          <Button variant="ghost" size="icon-sm" disabled={at === 0} onClick={() => setAt(at - 1)} aria-label="Back" data-testid="notes-back">
            <ArrowLeft />
          </Button>
          <Button variant="ghost" size="icon-sm" disabled={at >= history.length - 1} onClick={() => setAt(at + 1)} aria-label="Forward" data-testid="notes-forward">
            <ArrowRight />
          </Button>
          <Button variant={tocOpen ? "secondary" : "ghost"} size="sm" onClick={() => setTocOpen(!tocOpen)} aria-expanded={tocOpen} data-testid="notes-contents">
            <ListTree data-icon="inline-start" />
            Contents
          </Button>
          <span className="min-w-0 flex-1 truncate px-2 text-sm font-medium" data-testid="notes-title">
            {title}
            {current && <span className="font-normal text-muted-foreground"> · {current.title}</span>}
          </span>
          <Button variant="outline" size="sm" onClick={onClose} data-testid="notes-close">
            <X data-icon="inline-start" />
            Close
          </Button>
        </div>
        {tocOpen && (
          <nav className="max-h-[45%] overflow-y-auto border-b px-3 py-2" aria-label="Table of contents" data-testid="notes-toc">
            <ol className="flex flex-col gap-0.5">
              {pages.map((p, i) => (
                <li key={p.path}>
                  <button
                    type="button"
                    onClick={() => go({ path: p.path, anchor: null })}
                    aria-current={p.path === place.path ? "page" : undefined}
                    className={cn("flex w-full items-baseline gap-2 rounded px-2 py-1 text-left text-sm hover:bg-muted", p.path === place.path && "font-semibold")}
                    data-testid={`notes-toc-page-${p.path}`}
                  >
                    <span className="w-5 shrink-0 text-right text-muted-foreground tabular-nums">{i + 1}.</span>
                    <span className="truncate">{p.title}</span>
                    <span className="ml-auto shrink-0 text-xs text-muted-foreground">{p.path}</span>
                  </button>
                  {p.path === place.path && p.headings.length > 0 && (
                    <ul className="mb-1 ml-9 flex flex-col">
                      {p.headings.map((h) => (
                        <li key={h.id} style={{ paddingLeft: (h.level - 2) * 12 }}>
                          <button type="button" onClick={() => go({ path: p.path, anchor: h.id })} className="w-full truncate rounded px-2 py-0.5 text-left text-xs text-muted-foreground hover:bg-muted hover:text-foreground">
                            {h.text}
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </li>
              ))}
            </ol>
          </nav>
        )}
        <div ref={body} className="min-h-0 flex-1 overflow-y-auto px-6 py-4" data-testid="notes-body">
          {error && (
            <div className="flex flex-col items-start gap-2 text-sm" data-testid="notes-error">
              <p className="text-destructive">{error}</p>
              {forbidden && (
                <>
                  <p className="text-muted-foreground">
                    The app can only read project folders you have picked, and this one was picked before its subfolders were allowed. Pick it again to give the app access to the notes.
                  </p>
                  <Button
                    size="sm"
                    onClick={() =>
                      void pickFolder(`Allow access to ${title}`, folder).then((picked) => picked !== null && setRetry((n) => n + 1))
                    }
                    data-testid="notes-allow"
                  >
                    Pick the project folder…
                  </Button>
                </>
              )}
            </div>
          )}
          {text !== null && <MarkdownDoc source={text} page={place.path} onLink={onLink} loadImage={loadImage} />}
        </div>
        {/* The handle on the left edge. */}
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize the notes"
          onPointerDown={drag}
          className="absolute top-0 left-0 h-full w-2 cursor-col-resize hover:bg-primary/20 active:bg-primary/30"
          data-testid="notes-resize"
        />
      </SheetContent>
    </Sheet>
  );
}
