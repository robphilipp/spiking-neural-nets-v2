import { expandTrials, isRealtime, type InputFile, type Source, type Trial } from "./inputFile";
import { instancesOf, spanOf } from "./inputPeriods";
import { compile, noiseKey, SignalError, type Signal } from "./signal";

/** A shaded stretch of the run's time axis (ms). */
export interface Band {
  fromMs: number;
  toMs: number;
  label: string;
  color?: string;
}

/**
 * The sub-periods of [from, to) where a signal source's formula is non-zero. Channel 0 only (a source's other channels
 * are assumed to share its schedule), sampled every min(1 ms, the source's `sample`); t counts from the span's start.
 * Runs separated by less than one step are merged.
 */
function activeRuns(signal: Signal, s: Extract<Source, { kind: "signal" }>, key: bigint, from: number, to: number): Array<{ from: number; to: number }> {
  const dt = Math.min(1, s.sample > 0 ? s.sample : 1);
  const n = s.channels ?? 1;
  const runs: Array<{ from: number; to: number }> = [];
  const steps = Math.ceil((to - from) / dt);
  for (let i = 0; i < steps; i++) {
    if (signal(i * dt, 0, n, { sample: i, key }) === 0) continue;
    const a = from + i * dt;
    const last = runs[runs.length - 1];
    if (last && a - last.to < dt + 1e-9) last.to = a + dt;
    else runs.push({ from: a, to: a + dt });
  }
  return runs.map((r) => ({ from: r.from, to: Math.min(r.to, to) }));
}

/**
 * The bands for a chart's `bands = true`: with `trials`, one per trial; else one per enabled source's on-period
 * (the Inputs timeline's periods, see inputPeriods.ts), labelled with the source name, open-ended ones cut at
 * `endMs`, overlapping periods of one source merged. Sorted by start. `seed` only matters for random settings.
 */
export function inputBands(file: InputFile, trials: Trial[] | null, endMs: number, seed = 0): Band[] {
  if (trials) {
    return trials.map((t) => ({ fromMs: t.startMs, toMs: t.endMs, label: t.condition ? `trial ${t.number}: ${t.condition}` : `trial ${t.number}` }));
  }
  const { file: expanded } = expandTrials(file, seed);
  const out: Band[] = [];
  for (const s of file.sources) {
    if (!s.enabled || isRealtime(s)) continue;
    let signal: Signal | null = null;
    if (s.kind === "signal") {
      try {
        signal = compile(s.formula);
      } catch (e) {
        if (!(e instanceof SignalError)) throw e; // a bad formula: the source's whole span
      }
    }
    const key = noiseKey(seed, s.name);
    const spans = instancesOf(s, expanded)
      .filter((x) => !(x.kind === "pulse" && x.at.length === 0))
      .map(spanOf)
      .flatMap((p) => {
        if (!signal || s.kind !== "signal") return [p];
        return activeRuns(signal, s, key, p.from, Math.min(p.to, endMs));
      })
      .map((p) => ({ from: p.from, to: Math.min(p.to, endMs) }))
      .filter((p) => p.from < endMs && p.to > p.from)
      .sort((a, b) => a.from - b.from);
    let cur: { from: number; to: number } | null = null;
    for (const p of spans) {
      if (cur && p.from <= cur.to) cur.to = Math.max(cur.to, p.to);
      else {
        if (cur) out.push({ fromMs: cur.from, toMs: cur.to, label: s.name });
        cur = { ...p };
      }
    }
    if (cur) out.push({ fromMs: cur.from, toMs: cur.to, label: s.name });
  }
  return out.sort((a, b) => a.fromMs - b.fromMs);
}
