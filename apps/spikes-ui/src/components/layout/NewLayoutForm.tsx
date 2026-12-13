import { useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { cn } from "@/lib/utils";
import { globMatches } from "../../project";
import { useProject } from "../../store";
import { coverage, describeCoverage, type ScopeKind, scopePattern, stem, suggestPattern } from "../../viewScope";

/**
 * A new layout's name, and what it applies to: this input file, input files like it (an editable pattern), or any
 * input file. Says which input files that is, and which keep a layout an earlier `[[views]]` entry gives them. Used
 * by the Run page's Save layout (`id` "view") and the layout editor's Save (`id` "layout-new").
 */
export function NewLayoutForm({
  id,
  onSave,
  onCancel,
  className,
}: {
  /** The test ids' prefix: `<id>-name`, `<id>-name-ok`, `<id>-scope`, `<id>-scope-pattern`, `<id>-scope-note`. */
  id: string;
  /** `inputs`: the `[[views]]` entry's input file pattern. */
  onSave: (name: string, inputs: string) => void;
  onCancel: () => void;
  className?: string;
}) {
  const network = useProject((s) => s.project.network);
  const views = useProject((s) => s.project.views ?? []);
  const inputs = useProject((s) => s.project.inputs);
  const selected = useProject((s) => s.project.selectedInputs);
  const suggested = useMemo(() => (selected ? suggestPattern(selected, inputs) : null), [selected, inputs]);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<ScopeKind>(selected ? "this" : "any");
  const [like, setLike] = useState(() => suggested ?? (selected ? `${stem(selected)}*` : "*"));

  const pattern = scopePattern(kind, selected, like);
  // A pattern that misses this input file would leave the page on its old layout after Save.
  const missesThis = selected !== null && !globMatches(pattern, selected);
  const { note, warning } = useMemo(() => describeCoverage(coverage(pattern, network, views, inputs), pattern), [pattern, network, views, inputs]);
  const ok = name.trim() !== "" && !missesThis;

  return (
    <form
      className={cn("flex flex-col gap-1", className)}
      onSubmit={(e) => {
        e.preventDefault();
        if (ok) onSave(name.trim(), pattern);
      }}
      onKeyDown={(e) => {
        // Escape cancels; not from the scope menu (in a portal, but its events bubble here), which it just closes.
        if (e.key === "Escape" && e.currentTarget.contains(e.target as Node)) onCancel();
      }}
      // The layout editor leaves Escape here to this form (see its onEscapeKeyDown).
      data-new-layout=""
    >
      <div className="flex flex-wrap items-center gap-1">
        <Input
          autoFocus
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="Layout name"
          aria-label="The new layout's name"
          className="h-8 w-44"
          data-testid={`${id}-name`}
        />
        {selected !== null && (
          <Select value={kind} onValueChange={(v) => setKind(v as ScopeKind)}>
            <SelectTrigger size="sm" className="h-8 w-auto" aria-label="What the layout applies to" data-testid={`${id}-scope`}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="this">for {selected}</SelectItem>
              <SelectItem value="like">for input files like it{suggested ? ` (${suggested})` : ""}</SelectItem>
              <SelectItem value="any">for any input file</SelectItem>
            </SelectContent>
          </Select>
        )}
        {kind === "like" && (
          <Input
            value={like}
            onChange={(e) => setLike(e.target.value)}
            aria-label="Input files the layout applies to: a pattern, * for any text"
            title="Input file names this layout applies to: * stands for any text"
            className="h-8 w-48 font-mono text-xs"
            data-testid={`${id}-scope-pattern`}
          />
        )}
        <Button type="submit" variant="outline" size="sm" disabled={!ok} data-testid={`${id}-name-ok`}>
          Save
        </Button>
        <Button type="button" variant="ghost" size="sm" onClick={onCancel}>
          Cancel
        </Button>
      </div>
      <p className={cn("text-xs", missesThis ? "text-destructive" : "text-muted-foreground")} data-testid={`${id}-scope-note`}>
        {missesThis ? `${pattern} doesn't match ${selected}, the input file selected: the layout wouldn't show here.` : note}
        {!missesThis && warning && <span className="text-amber-700 dark:text-amber-400"> {warning}</span>}
      </p>
    </form>
  );
}
