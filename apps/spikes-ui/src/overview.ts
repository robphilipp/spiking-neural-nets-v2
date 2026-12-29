// The whole run at a glance (see the engine's `getOverview`): how many spikes each group of neighboring neurons made in
// each stretch of time, from the run's start. The engine counts always; the page asks for as many columns and rows as it
// can draw, and while the run goes on, only for what is new.

import type { Overview, ProtocolClient } from "@spikes/client";
import { useEffect, useRef, useState } from "react";

/** A stretch of simulated time, ms. */
export interface Range {
  fromMs: number;
  toMs: number;
}

/** The narrowest column that is 1, 2 or 5 times a power of ten wide (from 10 ms) with which `spanMs` takes at most
 *  `columns` of them. */
export function columnMs(spanMs: number, columns: number): number {
  for (let power = 10; ; power *= 10) {
    for (const width of [power, 2 * power, 5 * power]) if (spanMs / width <= columns) return width;
  }
}

/** The columns in an overview. */
export const columnsOf = (o: Overview) => (o.rows.length ? o.counts.length / o.rows.length : 0);

/** The simulated time a column stands for (the run may have begun, or be, within it). */
export function spanOf(o: Overview, column: number): Range {
  const fromMs = o.fromMs + column * o.binMs;
  return { fromMs: Math.max(fromMs, o.beganMs), toMs: Math.min(fromMs + o.binMs, o.untilMs) };
}

/** `before`, going on with `next`: the same rows and columns from one of its columns on. Null if they don't fit. */
export function extended(before: Overview, next: Overview): Overview | null {
  const kept = Math.round((next.fromMs - before.fromMs) / next.binMs);
  const fits = before.binMs === next.binMs && before.beganMs === next.beganMs && before.rows.length === next.rows.length;
  if (!fits || kept < 0 || kept > columnsOf(before)) return null;
  return { ...next, fromMs: before.fromMs, counts: before.counts.slice(0, kept * before.rows.length).concat(next.counts) };
}

/** Each row's mean rate in each column, Hz per neuron: all rows of the first column, then of the next. */
export function ratesOf(o: Overview): Float32Array {
  const rates = new Float32Array(o.counts.length);
  const n = o.rows.length;
  for (let c = 0; c < columnsOf(o); c++) {
    const { fromMs, toMs } = spanOf(o, c);
    // (Spikes are counted by 10 ms.)
    const s = Math.max(toMs - fromMs, 10) / 1000;
    for (let r = 0; r < n; r++) rates[c * n + r] = o.counts[c * n + r]! / (s * o.rows[r]!.neurons);
  }
  return rates;
}

/** The rate at the top of the colors: one that 99% of the rates above 0 don't exceed. So a short burst doesn't leave the
 *  rest dark. */
export function topOf(rates: Float32Array): number {
  const above = rates.filter((r) => r > 0).sort();
  return above.length ? above[Math.ceil(above.length * 0.99) - 1]! : 1;
}

/** Rows `first` to `end` (without it) that belong together: a population's. */
export interface Block {
  population: string;
  first: number;
  end: number;
  neurons: number;
}

export function populationsOf(rows: Overview["rows"]): Block[] {
  const blocks: Block[] = [];
  rows.forEach((row, i) => {
    const last = blocks.at(-1);
    if (last && last.population === row.population) {
      last.end = i + 1;
      last.neurons += row.neurons;
    } else blocks.push({ population: row.population, first: i, end: i + 1, neurons: row.neurons });
  });
  return blocks;
}

/** The mean rate of rows `first` to `end` (without it) in a column, Hz per neuron. */
export function meanRate(o: Overview, column: number, first = 0, end = o.rows.length): number {
  const { fromMs, toMs } = spanOf(o, column);
  let spikes = 0;
  let neurons = 0;
  for (let r = first; r < end; r++) {
    spikes += o.counts[column * o.rows.length + r]!;
    neurons += o.rows[r]!.neurons;
  }
  return neurons ? spikes / neurons / (Math.max(toMs - fromMs, 10) / 1000) : 0;
}

type Client = Pick<ProtocolClient, "getOverview">;

export interface Asked {
  /** Null: the whole run. */
  range: Range | null;
  /** The most there is room for. */
  columns: number;
  rows: number;
  /** What was last known of the same. */
  before: Overview | null;
  /** How far the run is, as far as the page knows. */
  simMs: number;
}

/** Asks the engine for an overview; if what was known goes on in the same columns, only for the rest. */
export async function ask(client: Client, session: number, { range, columns, rows, before, simMs }: Asked): Promise<Overview> {
  const get = (fromMs: number, binMs: number) => client.getOverview(session, { fromMs, toMs: range?.toMs ?? null, binMs, rows });
  const fromMs = range?.fromMs ?? before?.beganMs ?? 0;
  const toMs = range?.toMs ?? Math.max(simMs, before?.untilMs ?? 0);
  const binMs = columnMs(toMs - fromMs, columns);
  if (before?.binMs === binMs) {
    // (Its last column may not have been full.)
    const last = Math.max(columnsOf(before) - 1, 0);
    const more = extended(before, await get(before.fromMs + last * binMs, binMs));
    if (more) return more;
  }
  const whole = await get(fromMs, binMs);
  // A saved run that goes on didn't begin at 0: there may be room for more detail.
  const better = range ? binMs : columnMs(whole.untilMs - whole.beganMs, columns);
  return better < binMs ? get(whole.beganMs, better) : whole;
}

/** The overview of a session's run, kept up to date once a second while it runs. */
export function useOverview(
  client: Client,
  session: number,
  { range, columns, rows, running, simMs, network }: { range: Range | null; columns: number; rows: number; running: boolean; simMs: number; network: unknown },
): Overview | null {
  const [shown, setShown] = useState<{ of: unknown; overview: Overview } | null>(null);
  const now = useRef(simMs);
  now.current = simMs;
  // While nothing runs, a step still moves the time.
  const at = running ? null : simMs;
  const latest = useRef<{ key: string; of: unknown; overview: Overview } | null>(null);
  const key = JSON.stringify([session, range, columns, rows]);
  useEffect(() => {
    if (!network || columns < 1 || rows < 1) return;
    let gone = false;
    let asking = false;
    const refresh = async () => {
      if (asking) return;
      const before = latest.current?.key === key && latest.current.of === network ? latest.current.overview : null;
      // (All of a part that is over is known already.)
      if (range && before && before.untilMs >= range.toMs) return;
      asking = true;
      try {
        const overview = await ask(client, session, { range, columns, rows, before, simMs: now.current });
        if (gone) return;
        latest.current = { key, of: network, overview };
        setShown({ of: network, overview });
      } catch {
        // (Being built again, or a node doesn't answer: what is shown stays.)
      } finally {
        asking = false;
      }
    };
    void refresh();
    const timer = running ? setInterval(() => void refresh(), 1000) : undefined;
    return () => {
      gone = true;
      clearInterval(timer);
    };
  }, [client, session, key, running, at, network]);
  return shown && shown.of === network ? shown.overview : null;
}
