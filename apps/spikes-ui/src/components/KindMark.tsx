import { cn } from "@/lib/utils";
import type { ChangeKind } from "../git";

const KINDS: Record<ChangeKind, { letter: string; title: string; className: string }> = {
  added: { letter: "A", title: "New", className: "text-success" },
  modified: { letter: "M", title: "Changed", className: "text-warning" },
  deleted: { letter: "D", title: "Deleted", className: "text-destructive" },
  conflicted: { letter: "!", title: "In conflict: two branches changed it", className: "text-destructive" },
  repository: { letter: "R", title: "A repository of its own: its files aren't committed here", className: "text-muted-foreground" },
};

/** How a file changed, as a letter (what it stands for shows on hovering it). */
export function KindMark({ kind }: { kind: ChangeKind }) {
  const { letter, title, className } = KINDS[kind];
  return (
    <span className={cn("w-4 shrink-0 text-center font-mono text-xs", className)} title={title} aria-label={title}>
      {letter}
    </span>
  );
}
