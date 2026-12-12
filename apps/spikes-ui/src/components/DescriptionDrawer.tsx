import { X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet";
import { docHeadings } from "../notes";
import { ContentsMenu } from "./ContentsMenu";
import { Markdown } from "./Markdown";

const EDGE = 32;

/** The drawer's width: half the window, but at least 360 px (or the window, less a margin, when that's narrower). */
const widthFor = (windowWidth: number) => Math.min(Math.max(360, Math.round(windowWidth / 2)), windowWidth - EDGE);

/**
 * A project's description (the `@doc` Markdown of its project.toml) in a drawer that opens on the right, like the
 * project's notes (see `NotesDrawer`). Unlike the notes, which are for reading at length, it also closes when you click
 * outside it, as well as by its Close button or Escape.
 */
export function DescriptionDrawer({ title, doc, onClose }: { title: string; doc: string; onClose: () => void }) {
  const [width, setWidth] = useState(() => widthFor(window.innerWidth));
  const body = useRef<HTMLDivElement>(null);
  const headings = useMemo(() => docHeadings(doc, 3), [doc]);
  const top = Math.min(...headings.map((h) => h.level));
  const scrollTo = (id: string) => body.current?.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "start" });
  useEffect(() => {
    const onResize = () => setWidth(widthFor(window.innerWidth));
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent
        side="right"
        showCloseButton={false}
        className="gap-0 p-0"
        style={{ width, maxWidth: "none" }}
        data-testid="description-drawer"
        aria-describedby={undefined}
      >
        <SheetTitle className="sr-only">Description: {title}</SheetTitle>
        <SheetDescription className="sr-only">The project's description</SheetDescription>
        <div className="flex items-center gap-1 border-b px-3 py-2">
          <ContentsMenu entries={headings.map((h) => ({ key: h.id, label: h.text, level: h.level - top + 1, onSelect: () => scrollTo(h.id) }))} testId="description" />
          <span className="min-w-0 flex-1 truncate px-2 text-sm font-medium" data-testid="description-title">
            {title}
            <span className="font-normal text-muted-foreground"> · Description</span>
          </span>
          <Button variant="outline" size="sm" onClick={onClose} data-testid="description-close">
            <X data-icon="inline-start" />
            Close
          </Button>
        </div>
        <div ref={body} className="min-h-0 flex-1 overflow-y-auto px-6 py-4 text-sm" data-testid="description-body">
          <Markdown>{doc}</Markdown>
        </div>
      </SheetContent>
    </Sheet>
  );
}
