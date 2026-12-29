// Moments of a run, saved as recordings after they happened: by themselves when neurons fire fast (the engine watches, see
// its `setTrigger`), or a stretch chosen in the chart of the whole run (`saveMoment`).

import type { Moment, Trigger } from "@spikes/client";

export interface MomentSettings {
  /** Whether runs save moments by themselves. */
  on: boolean;
  /** When the mean rate, over 100 ms, gets this high, Hz per neuron. */
  aboveHz: number;
  /** Whose rate: a population's, `*` for that of any, or null for that of the whole network. */
  population: string | null;
  /** How much to save from before that, and after it, s. */
  beforeS: number;
  afterS: number;
}

export const DEFAULT_MOMENTS: MomentSettings = { on: false, aboveHz: 50, population: null, beforeS: 2, afterS: 2 };

/** The least that can be set: a rate, Hz, and how much to save from after it, s. */
export const LEAST_HZ = 0.1;
export const LEAST_AFTER = 0.1;

/** Any population (not a name one can have). */
export const ANY_POPULATION = "*";

/** The settings in a project.toml's `[run.moments]`; what is missing there is as usual. `number` checks one. */
export function momentsFrom(toml: unknown, number: (value: unknown, what: string, check: (n: number) => boolean) => number): MomentSettings {
  const t = (typeof toml === "object" && toml !== null ? toml : {}) as Record<string, unknown>;
  const least = (key: string, usual: number, min: number) => (t[key] === undefined ? usual : number(t[key], `run.moments.${key}`, (n) => Number.isFinite(n) && n >= min));
  return {
    on: t.on === true,
    aboveHz: least("above_hz", DEFAULT_MOMENTS.aboveHz, LEAST_HZ),
    population: typeof t.population === "string" ? t.population : null,
    beforeS: least("before_s", DEFAULT_MOMENTS.beforeS, 0),
    afterS: least("after_s", DEFAULT_MOMENTS.afterS, LEAST_AFTER),
  };
}

export const momentsToml = ({ on, aboveHz, population, beforeS, afterS }: MomentSettings) => ({
  on,
  above_hz: aboveHz,
  ...(population === null ? {} : { population }),
  before_s: beforeS,
  after_s: afterS,
});

/** What the engine is to look for; null: nothing. */
export function triggerFrom({ on, aboveHz, population, beforeS, afterS }: MomentSettings): Trigger | null {
  if (!on) return null;
  const of: Trigger["of"] = population === null ? { type: "network" } : population === ANY_POPULATION ? { type: "anyPopulation" } : { type: "population", name: population };
  return { aboveHz, of, beforeMs: beforeS * 1000, afterMs: afterS * 1000 };
}

/** A stretch of simulated time as text, in as much detail as it needs. */
export function stretchText(fromMs: number, toMs: number): string {
  const digits = toMs - fromMs >= 1000 ? 1 : toMs - fromMs >= 100 ? 2 : 3;
  return `${(fromMs / 1000).toFixed(digits)}\u2013${(toMs / 1000).toFixed(digits)} s`;
}

/** What to say of a stretch that was saved. `fromMs`: from when on it was to be. */
export function savedText(moment: Moment, fromMs: number): string {
  const earlier = moment.fromMs > fromMs + 0.5 ? ` The spikes before ${(moment.fromMs / 1000).toFixed(1)} s weren't kept any more.` : "";
  return `Saved ${stretchText(moment.fromMs, moment.untilMs)} (${moment.spikes.toLocaleString()} spikes).${earlier} Replay or export it from the Recordings page.`;
}

/** What a run has saved by itself so far. */
export interface MomentsSaved {
  /** What it's going to save, once it gets to `untilMs`. */
  due: Array<{ atMs: number; untilMs: number }>;
  saved: Moment[];
  /** No more are saved in this run. */
  full: boolean;
}

export const NONE_SAVED: MomentsSaved = { due: [], saved: [], full: false };

export const withDue = (m: MomentsSaved, { atMs, untilMs }: { atMs: number; untilMs: number }): MomentsSaved => ({ ...m, due: [...m.due, { atMs, untilMs }] });

export const withSaved = (m: MomentsSaved, atMs: number, moment: Moment, last: boolean): MomentsSaved => ({
  due: m.due.filter((d) => d.atMs !== atMs),
  saved: [...m.saved, moment],
  full: last,
});

export const withoutDue = (m: MomentsSaved, atMs: number): MomentsSaved => ({ ...m, due: m.due.filter((d) => d.atMs !== atMs) });

/** The same once the session's state has changed: a run that is over saves no more, and another one starts anew. */
export function momentsAt(m: MomentsSaved, before: string | null, state: string): MomentsSaved {
  if (state === "running") return before === "paused" || !m.full ? m : { ...m, full: false };
  return state === "paused" || !m.due.length ? m : { ...m, due: [] };
}

/** What a run has saved by itself, as text; null for nothing yet. */
export function momentsText({ due, saved, full }: MomentsSaved): string | null {
  const last = saved.at(-1);
  const parts = [
    ...(last ? [saved.length === 1 ? `Saved ${stretchText(last.fromMs, last.untilMs)}` : `Saved ${saved.length} moments, the last ${stretchText(last.fromMs, last.untilMs)}`] : []),
    ...(due.length ? [`${last ? "the" : "The"} burst at ${(due[0]!.atMs / 1000).toFixed(1)} s is saved once the run is at ${(due.at(-1)!.untilMs / 1000).toFixed(1)} s`] : []),
  ];
  return parts.length ? `${parts.join("; ")}.${full ? " This run saves no more." : ""}` : null;
}
