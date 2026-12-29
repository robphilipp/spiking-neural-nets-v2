import type { ListOf } from "@spikes/client";
import { useId, useMemo } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";
import { compileMatch, type MatchMode, type NeuronMatch } from "../neuronMatch";

/** The match modes, as the toggle inside the input shows them: short marks, with their names for screen readers and
 *  their meanings on hover. */
const MODES: Array<{ mode: MatchMode; mark: string; label: string; title: string }> = [
  { mode: "prefix", mark: "abc…", label: "Starts with", title: "Starts with: neurons whose names start with this text" },
  {
    mode: "regex",
    mark: ".*",
    label: "Regex",
    title: "Regex: neurons whose names match this regular expression (anywhere in the name: use ^ and $ to anchor), e.g. ^AS[HK]",
  },
];

/**
 * Picks neurons by name: names starting with some text, or matching a regular expression. Which, is a toggle inside the
 * input, on its right. Shows how many of `neurons` match (when given), and says so when a regular expression is
 * invalid.
 */
export function NeuronMatchField({
  label,
  value,
  onChange,
  neurons,
  width,
  placeholder,
  testId,
}: {
  label: string;
  value: NeuronMatch;
  onChange: (match: NeuronMatch) => void;
  /** The network's neuron names, to count the matches. */
  neurons?: ListOf<{ name: string }>;
  width?: number;
  placeholder?: string;
  testId?: string;
}) {
  const id = useId();
  const { mode, pattern } = value;
  const compiled = useMemo(() => compileMatch({ mode, pattern }), [mode, pattern]);
  const error = "error" in compiled ? compiled.error : null;
  const count = useMemo(() => {
    if (!neurons || "error" in compiled) return null;
    let matching = 0;
    neurons.forEach((n) => compiled.test(n.name) && matching++);
    return matching;
  }, [neurons, compiled]);
  return (
    <div className="grid gap-1" style={width ? { width } : undefined} data-testid={testId}>
      <div className="flex items-center gap-1.5 whitespace-nowrap">
        <Label htmlFor={id} className="text-xs font-normal whitespace-nowrap text-muted-foreground">
          {label}
        </Label>
        {count !== null && (
          <span
            className={cn("text-xs tabular-nums", count === 0 ? "text-destructive" : "text-muted-foreground")}
            data-testid={testId && `${testId}-count`}
            title={`${count} neuron${count === 1 ? "" : "s"} match`}
          >
            · {count}
          </span>
        )}
      </div>
      <div className="relative">
        <Input
          id={id}
          value={value.pattern}
          placeholder={placeholder ?? (value.mode === "regex" ? "e.g. ^AS[HK]" : undefined)}
          spellCheck={false}
          aria-invalid={error ? true : undefined}
          title={error ?? undefined}
          className={cn("pr-[4.75rem]", value.mode === "regex" && "font-mono")}
          onChange={(e) => onChange({ ...value, pattern: e.target.value })}
        />
        {/* The match mode, inside the input on the right. */}
        <div
          className="absolute top-1/2 right-1 flex -translate-y-1/2 overflow-hidden rounded-md border text-[11px]"
          role="radiogroup"
          aria-label={`${label}: match by`}
        >
          {MODES.map((m) => (
            <button
              key={m.mode}
              type="button"
              role="radio"
              aria-checked={value.mode === m.mode}
              aria-label={m.label}
              title={m.title}
              className={cn(
                "px-1.5 leading-5 whitespace-nowrap",
                m.mode === "regex" && "font-mono",
                value.mode === m.mode ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:bg-muted",
              )}
              onClick={() => onChange({ ...value, mode: m.mode })}
            >
              {m.mark}
            </button>
          ))}
        </div>
      </div>
      {error && <p className="text-xs text-destructive">{error}</p>}
    </div>
  );
}
