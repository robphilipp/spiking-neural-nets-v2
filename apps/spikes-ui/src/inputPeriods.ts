import type { InputFile, Source } from "./inputFile";

// The Inputs page timeline's period code (inputEdit.ts), shared with the run charts' input bands.

/** The concrete instances of source `s` in an expanded file (a trial source: one per trial it's on in). */
export function instancesOf(s: Source, expanded: InputFile): Source[] {
  if (s.scope !== "trial") return expanded.sources.filter((x) => x.name === s.name);
  const prefix = `${s.name} #`;
  return expanded.sources.filter((x) => x.name.startsWith(prefix) && /^\d+$/.test(x.name.slice(prefix.length)));
}

/** From and to (ms of the run) of an instance (a pulse source: from its first to its last pulse, both included). */
export function spanOf(s: Source): { from: number; to: number; closed: boolean } {
  if (s.kind === "pulse") return { from: s.start + Math.min(...s.at), to: s.start + Math.max(...s.at), closed: true };
  return { from: s.start, to: s.duration === null ? Infinity : s.start + s.duration, closed: false };
}
