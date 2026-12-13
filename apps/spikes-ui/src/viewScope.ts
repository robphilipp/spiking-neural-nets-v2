// What a new layout applies to: the `inputs` pattern of the `[[views]]` entry that saving it adds. This input file
// only, input files like it (a glob over a family of names, such as `learn-and-recall*`), or any. Saving appends the
// entry, and the first matching entry wins, so input files an earlier entry already claims keep their layout.

import { globMatches, type ViewMapping, viewFor } from "./project";

export type ScopeKind = "this" | "like" | "any";

/** An input file's name without its `.inputs.toml` (or other) extension. */
export const stem = (file: string) => file.replace(/\.inputs\.toml$/, "").replace(/\.[^.]*$/, "");

/**
 * A glob for input files like this one: the longest name start it shares with another input file, cut back to a
 * word boundary (`-`, `_`, `.` or a space), then `*`. Null when it shares none (at least 3 characters) with any.
 * `learn-and-recall-noisy` among `learn-and-recall`, `…-noisy` and `…-some-noise` gives `learn-and-recall-*`.
 */
export function suggestPattern(selected: string, inputs: string[]): string | null {
  const own = stem(selected);
  let best = "";
  for (const other of inputs) {
    if (other === selected) continue;
    const theirs = stem(other);
    let n = 0;
    while (n < own.length && n < theirs.length && own[n] === theirs[n]) n++;
    let prefix = own.slice(0, n);
    // A whole name (learn-and-recall, before learn-and-recall-noisy) is a boundary; else back to the last one.
    if (n < own.length && n < theirs.length) prefix = prefix.replace(/[^-_. ]*$/, "");
    else if (n < own.length && !/[-_. ]$/.test(prefix) && !/[-_. ]/.test(own[n]!)) prefix = prefix.replace(/[^-_. ]*$/, "");
    if (prefix.length > best.length) best = prefix;
  }
  return best.length >= 3 ? `${best}*` : null;
}

/** The pattern a scope saves: the input file itself, a family's glob (`like`), or `*`. */
export function scopePattern(kind: ScopeKind, selected: string | null, like: string): string {
  if (kind === "any" || selected === null) return "*";
  return kind === "like" ? like.trim() || selected : selected;
}

export interface Coverage {
  /** The input files the new layout will apply to. */
  applies: string[];
  /** Input files the pattern matches that an earlier entry already gives a layout (which they keep). */
  claimed: { inputs: string; file: string }[];
}

/** Which of the project's input files a new entry `pattern` (for `network`, appended after `views`) applies to. */
export function coverage(pattern: string, network: string, views: ViewMapping[], inputs: string[]): Coverage {
  const applies: string[] = [];
  const claimed: Coverage["claimed"] = [];
  for (const f of inputs) {
    if (!globMatches(pattern, f)) continue;
    const file = viewFor({ views }, network, f);
    if (file === null) applies.push(f);
    else claimed.push({ inputs: f, file });
  }
  return { applies, claimed };
}

/** Coverage in words, for the form: "Applies to 2 input files: a, b." and what an earlier entry keeps. */
export function describeCoverage({ applies, claimed }: Coverage, pattern: string): { note: string; warning: string | null } {
  const list = (xs: string[]) => (xs.length <= 4 ? xs.join(", ") : `${xs.slice(0, 3).join(", ")} and ${xs.length - 3} more`);
  const note =
    pattern === "*" && applies.length === 0
      ? "Applies to this network with any input file."
      : applies.length === 0
        ? `Matches no input file without a layout: ${pattern} applies to none yet.`
        : `Applies to ${applies.length === 1 ? "1 input file" : `${applies.length} input files`}: ${list(applies)}${pattern === "*" ? ", and any added later" : ""}.`;
  const files = [...new Set(claimed.map((c) => c.file))];
  const warning =
    claimed.length === 0
      ? null
      : `${list(claimed.map((c) => c.inputs))} ${claimed.length === 1 ? "keeps its" : "keep their"} layout (${list(files)}): an earlier [[views]] entry matches ${claimed.length === 1 ? "it" : "them"} first.`;
  return { note, warning };
}
