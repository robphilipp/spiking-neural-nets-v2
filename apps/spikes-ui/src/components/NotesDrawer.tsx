import { ArrowLeft, ArrowRight, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet";
import { listDocPages, pickFolder, readDocBytes, readDocText } from "../files";
import { type DocLink, docHeadings, orderPages, pageTitle } from "../notes";
import { type ContentsEntry, ContentsMenu } from "./ContentsMenu";
import { MarkdownDoc } from "./MarkdownDoc";
import { useDrawerWidth } from "./useDrawerWidth";

const STORAGE_KEY = "spikes.notesWidth";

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
  const [width, drag] = useDrawerWidth(STORAGE_KEY);
  const [history, setHistory] = useState<Place[]>([{ path: entry, anchor: null }]);
  const [at, setAt] = useState(0);
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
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

  const current = useMemo(() => pages.find((p) => p.path === place.path), [pages, place.path]);
  // The contents: every page, and the headings of the one being shown.
  const contents: ContentsEntry[] = pages.flatMap((p, i) => [
    { key: p.path, label: p.title, level: 1, number: `${i + 1}.`, aside: p.path, current: p.path === place.path, testId: `notes-toc-page-${p.path}`, onSelect: () => go({ path: p.path, anchor: null }) },
    ...(p.path === place.path ? p.headings.map((h) => ({ key: `${p.path}#${h.id}`, label: h.text, level: h.level, current: h.id === place.anchor, onSelect: () => go({ path: p.path, anchor: h.id }) })) : []),
  ]);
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
          <ContentsMenu entries={contents} testId="notes" />
          <span className="min-w-0 flex-1 truncate px-2 text-sm font-medium" data-testid="notes-title">
            {title}
            {current && <span className="font-normal text-muted-foreground"> · {current.title}</span>}
          </span>
          <Button variant="outline" size="sm" onClick={onClose} data-testid="notes-close">
            <X data-icon="inline-start" />
            Close
          </Button>
        </div>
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
