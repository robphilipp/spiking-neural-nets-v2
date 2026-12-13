import { ChevronDown } from "lucide-react";
import { useMemo } from "react";
import { Button } from "@/components/ui/button";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { Textarea } from "@/components/ui/textarea";
import { cn } from "@/lib/utils";
import type { NeuronSelector } from "../../chartView";
import { describeSummary, familySelector, type Neurons, nameFamilies, populationSelector, summarize } from "../../layoutHelpers";
import { NeuronMatchField } from "../NeuronMatchField";
import { LabelText, Unlabelled } from "./formRow";

/** The network's populations, with their sizes, in network order. */
export function populationsOf(neurons: Neurons): { name: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const n of neurons) if (n.population) counts.set(n.population, (counts.get(n.population) ?? 0) + 1);
  return [...counts].map(([name, count]) => ({ name, count }));
}

/**
 * Which neurons: names starting with a prefix, matching a regular expression, or a list of names. Below it, what
 * the selector picks in the built network (`12 neurons: inh-0, inh-1, …`), and a Pick menu that fills it in from
 * the network's populations and numbered name families, so nobody has to write the regular expression.
 */
export function SelectorField({
  label,
  value,
  onChange,
  neurons,
  testId,
}: {
  label: string;
  value: NeuronSelector;
  onChange: (s: NeuronSelector) => void;
  /** The built network's neurons; null before a build (then there are no counts or picks). */
  neurons: Neurons | null;
  testId?: string;
}) {
  const summary = neurons ? summarize(neurons, value) : null;
  const pops = useMemo(() => (neurons ? populationsOf(neurons) : []), [neurons]);
  const families = useMemo(() => (neurons ? nameFamilies(neurons) : []), [neurons]);
  const byNames = "names" in value;
  return (
    <div className="grid gap-1" data-testid={testId}>
      {/* Aligned at the top, so the buttons stay on the input's line when an error shows below it. */}
      <div className="flex items-start gap-2">
        <div className="min-w-0 flex-1">
          {byNames ? (
            <label className="grid gap-1">
              <LabelText>{label}: these names, separated by commas</LabelText>
              <Textarea
                rows={2}
                spellCheck={false}
                className="font-mono text-xs"
                value={value.names.join(", ")}
                onChange={(e) => onChange({ names: e.target.value.split(/[,\s]+/).filter(Boolean) })}
                data-testid={testId && `${testId}-names`}
              />
            </label>
          ) : (
            <NeuronMatchField label={label} value={value.match} onChange={(match) => onChange({ match })} neurons={neurons ?? undefined} testId={testId && `${testId}-match`} />
          )}
        </div>
        <Unlabelled className="shrink-0">
        <Button
          variant="ghost"
          size="sm"
          title={byNames ? "Pick by a prefix or a regular expression instead" : "List the names instead"}
          onClick={() => onChange(byNames ? { match: { mode: "prefix", pattern: "" } } : { names: summary && !summary.error ? selectedNames(neurons!, value) : [] })}
        >
          {byNames ? "Match" : "Names"}
        </Button>
        {neurons && (pops.length > 0 || families.length > 0) && (
          <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="sm" data-testid={testId && `${testId}-pick`}>
                Pick
                <ChevronDown data-icon="inline-end" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="max-h-[60vh] overflow-y-auto">
              {pops.length > 0 && <DropdownMenuLabel>Populations</DropdownMenuLabel>}
              {pops.map((p) => (
                <DropdownMenuItem key={`p:${p.name}`} onSelect={() => onChange(populationSelector(p.name))}>
                  {p.name}
                  <span className="ml-auto pl-4 text-xs text-muted-foreground tabular-nums">{p.count}</span>
                </DropdownMenuItem>
              ))}
              {pops.length > 0 && families.length > 0 && <DropdownMenuSeparator />}
              {families.length > 0 && <DropdownMenuLabel>Numbered names</DropdownMenuLabel>}
              {families.map((f) => (
                <DropdownMenuItem key={`f:${f.stem}`} onSelect={() => onChange(familySelector(f))} className="font-mono text-xs">
                  {f.stem}
                  {f.from}…{f.to}
                  <span className="ml-auto pl-4 font-sans text-muted-foreground tabular-nums">{f.count}</span>
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}
        </Unlabelled>
      </div>
      {/* (A pattern's error shows in the match field itself.) */}
      {summary && !(summary.error && !byNames) && (
        <p
          className={cn("text-xs", summary.error || summary.count === 0 ? "text-destructive" : "text-muted-foreground")}
          data-testid={testId && `${testId}-summary`}
        >
          {describeSummary(summary)}
        </p>
      )}
    </div>
  );
}

function selectedNames(neurons: Neurons, value: NeuronSelector): string[] {
  const s = summarize(neurons, value, Number.MAX_SAFE_INTEGER);
  return s.count <= 50 ? s.sample : s.sample.slice(0, 50);
}
