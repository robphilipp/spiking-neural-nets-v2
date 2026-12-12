import { ChevronDown, ListTree } from "lucide-react";
import { cn } from "cn";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";

/** One line of a drawer's table of contents. */
export interface ContentsEntry {
  key: string;
  /** What the line says. */
  label: string;
  /** 1 for a page (or a page's top), 2 and 3 for its headings: deeper lines are indented and smaller. */
  level: number;
  /** Shown before the label (a page's number). */
  number?: string;
  /** Shown at the right (a page's path). */
  aside?: string;
  /** The page or heading being shown. */
  current?: boolean;
  testId?: string;
  onSelect: () => void;
}

/**
 * A drawer's table of contents, as a dropdown from its Contents button: picking a line goes there and closes the menu.
 * Disabled when there's nothing to list.
 */
export function ContentsMenu({ entries, testId }: { entries: ContentsEntry[]; testId: string }) {
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild disabled={entries.length === 0}>
        <Button variant="ghost" size="sm" data-testid={`${testId}-contents`}>
          <ListTree data-icon="inline-start" />
          Contents
          <ChevronDown data-icon="inline-end" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        className="max-h-[70vh] w-[min(36rem,80vw)]"
        aria-label="Table of contents"
        data-testid={`${testId}-toc`}
      >
        {entries.map((e) => (
          <DropdownMenuItem
            key={e.key}
            onSelect={e.onSelect}
            aria-current={e.current ? "location" : undefined}
            data-testid={e.testId}
            className={cn(
              "flex items-baseline gap-2",
              e.level === 1 && "font-medium",
              e.level > 1 && "py-0.5 text-xs text-muted-foreground",
              e.current && e.level === 1 && "font-semibold",
            )}
            style={{ paddingLeft: e.level > 1 ? 8 + (e.level - 1) * 14 : undefined }}
          >
            {e.number !== undefined && <span className="w-5 shrink-0 text-right text-muted-foreground tabular-nums">{e.number}</span>}
            <span className="truncate">{e.label}</span>
            {e.aside !== undefined && <span className="ml-auto shrink-0 pl-3 text-xs text-muted-foreground">{e.aside}</span>}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
