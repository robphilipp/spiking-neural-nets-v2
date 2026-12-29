// The network at a glance (see the engine's `getOverview`): how many spikes each group of neighboring neurons made in each
// stretch of time, in the last while or from the run's start. The engine counts always; the page asks for as many columns
// and rows as it can draw, and while the run goes on, only for what is new.

import type { Overview, ProtocolClient, Spikes } from "@spikes/client";
import { useEffect, useRef, useState } from "react";
import { simClock } from "./simClock";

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

/** Up to so many spikes are shown one by one. */
export const MOST_SPIKES = 50_000;

/** The spikes in an overview (those of its first and last column may partly be from outside of what was asked for). */
export const spikesIn = (o: Overview) => o.counts.reduce((sum, c) => sum + c, 0);

/** What a drag from `a` to `b` (ms) chooses: in whole steps, and at least `least` long. */
export function chosen(a: number, b: number, { step, least }: { step: number; least: number }): Range {
  const middle = (a + b) / 2;
  const half = Math.max(Math.abs(b - a), least) / 2;
  // (Rounded, as steps below 1 ms aren't exact.)
  const at = (ms: number) => Math.round(ms * 1e6) / 1e6;
  return { fromMs: at(Math.max(0, Math.floor((middle - half) / step + 1e-6) * step)), toMs: at(Math.ceil((middle + half) / step - 1e-6) * step) };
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

/** `o` without the columns that end before `fromMs`. */
export function since(o: Overview, fromMs: number): Overview {
  const gone = Math.min(columnsOf(o), Math.floor((fromMs - o.fromMs) / o.binMs));
  return gone > 0 ? { ...o, fromMs: o.fromMs + gone * o.binMs, counts: o.counts.slice(gone * o.rows.length) } : o;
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
 *  rest dark. (Found by counting: sorting takes several times as long, and it's needed with every update.) */
export function topOf(rates: Float32Array): number {
  let most = 0;
  let above = 0;
  for (let i = 0; i < rates.length; i++) {
    const r = rates[i]!;
    if (r > 0) above++;
    if (r > most) most = r;
  }
  if (!above) return 1;
  const STEPS = 4096;
  const perHz = STEPS / most;
  // How many there are in each step up to the highest, and the highest of each.
  const count = new Uint32Array(STEPS);
  const highest = new Float32Array(STEPS);
  for (let i = 0; i < rates.length; i++) {
    const r = rates[i]!;
    if (r <= 0) continue;
    const step = Math.min(STEPS - 1, (r * perHz) | 0);
    count[step]!++;
    if (r > highest[step]!) highest[step] = r;
  }
  let step = 0;
  for (let below = count[0]!; below < above * 0.99; below += count[step]!) step++;
  return highest[step]!;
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
  /** A part of the run. */
  range: Range | null;
  /** Without a part: its last so long; null: all of it. */
  windowMs: number | null;
  /** With a time window: so much more from before it (for a chart that shows the run a little late), ms. */
  spareMs?: number;
  /** The most there is room for. */
  columns: number;
  rows: number;
  /** What was last known of the same. */
  before: Overview | null;
  /** How far the run is, as far as the page knows. */
  simMs: number;
}

/** Asks the engine for an overview; if what was known goes on in the same columns, only for the rest. */
export async function ask(client: Client, session: number, { range, windowMs, spareMs = 0, columns, rows, before, simMs }: Asked): Promise<Overview> {
  const get = (fromMs: number, binMs: number) => client.getOverview(session, { fromMs, toMs: range?.toMs ?? null, binMs, rows });
  // (Its last column may not have been full.)
  const lastOf = (o: Overview) => o.fromMs + Math.max(columnsOf(o) - 1, 0) * o.binMs;
  if (!range && windowMs !== null) {
    const binMs = columnMs(windowMs, columns);
    const start = (untilMs: number) => Math.max(0, Math.floor((untilMs - windowMs - spareMs) / binMs) * binMs);
    // (The run may be further than the page knows: then there is more than the window, to be cut off.)
    const from = start(Math.max(simMs, before?.untilMs ?? 0));
    const next = await get(before?.binMs === binMs ? Math.max(from, lastOf(before)) : from, binMs);
    const all = before ? extended(before, next) : next;
    return since(all ?? (await get(start(next.untilMs), binMs)), start(next.untilMs));
  }
  const fromMs = range?.fromMs ?? before?.beganMs ?? 0;
  const toMs = range?.toMs ?? Math.max(simMs, before?.untilMs ?? 0);
  const binMs = columnMs(toMs - fromMs, columns);
  if (before?.binMs === binMs) {
    const more = extended(before, await get(lastOf(before), binMs));
    if (more) return more;
  }
  const whole = await get(fromMs, binMs);
  // A saved run that goes on didn't begin at 0: there may be room for more detail.
  const better = range ? binMs : columnMs(whole.untilMs - whole.beganMs, columns);
  return better < binMs ? get(whole.beganMs, better) : whole;
}

/** The spikes of `range` one by one, once there are few enough of them in its overview; null while there are more, and if
 *  they aren't all kept any more (then `keptFromMs` says from when on they are). Those of the range before stay until
 *  these are there. While the run is within the range they are asked for again with each new overview. */
export function useSpikes(client: Pick<ProtocolClient, "getSpikes">, session: number, range: Range | null, overview: Overview | null): { spikes: Spikes | null; keptFromMs: number | null } {
  const [got, setGot] = useState<{ range: Range; spikes: Spikes } | null>(null);
  const few = range !== null && overview !== null && overview.fromMs <= range.fromMs && spikesIn(overview) <= MOST_SPIKES;
  const latest = useRef(got);
  latest.current = got;
  useEffect(() => {
    if (!few || !range) return setGot(null);
    const known = latest.current;
    if (known?.range === range && known.spikes.untilMs >= range.toMs) return;
    let gone = false;
    client.getSpikes(session, { ...range, most: MOST_SPIKES }).then(
      (spikes) => !gone && setGot({ range, spikes }),
      // (Being built again, or a node doesn't answer: the counts are still there.)
      () => !gone && setGot(null),
    );
    return () => {
      gone = true;
    };
  }, [client, session, range, few, overview]);
  if (!few || !got || got.spikes.count !== got.spikes.timesMs.length) return { spikes: null, keptFromMs: null };
  // Part of them isn't the whole picture.
  if (got.spikes.fromMs > Math.max(got.range.fromMs, overview.beganMs) + 0.001) return { spikes: null, keptFromMs: got.spikes.fromMs };
  return { spikes: got.spikes, keptFromMs: null };
}

/** The time that is shown: of the spikes one by one, if there are any; the time window, as long as the time charts', also
 *  if the run is shorter; else that of the overview, without what is in its first column from before the run or before what
 *  was asked for. A time window ends at `untilMs`, if given. */
export function timeOf(overview: Overview, spikes: Spikes | null, range: Range | null, windowMs: number | null = null, untilMs = overview.untilMs): Range {
  if (spikes) return { fromMs: spikes.fromMs, toMs: spikes.untilMs };
  if (windowMs !== null) {
    const toMs = Math.max(untilMs, windowMs);
    return { fromMs: toMs - windowMs, toMs };
  }
  // (Just after a part was chosen the overview is still that of before.)
  const asked = range && range.fromMs < overview.fromMs + overview.binMs ? range.fromMs : 0;
  return { fromMs: Math.max(overview.fromMs, overview.beganMs, asked), toMs: overview.untilMs };
}

/** How large to draw each of `count` spikes, px, on so much area: they take a part of it, but each can be seen. */
export const dotSize = (count: number, area: number) => Math.min(4, Math.max(1.5, Math.sqrt((0.04 * area) / Math.max(count, 1))));

/** The spike nearest to a point, if one is within `reach` of it: `at` is where each spike is. */
export function nearestSpike(spikes: Spikes, at: (i: number) => { x: number; y: number }, point: { x: number; y: number }, reach: number): number | null {
  let nearest: number | null = null;
  let closest = reach * reach;
  for (let i = 0; i < spikes.timesMs.length; i++) {
    const { x, y } = at(i);
    const distance = (x - point.x) ** 2 + (y - point.y) ** 2;
    if (distance <= closest) [nearest, closest] = [i, distance];
  }
  return nearest;
}

/** An overview, and the time window it's of (null: the whole run, or a part of it). */
export interface Shown {
  overview: Overview;
  windowMs: number | null;
}

/** The overview of a session's run, kept up to date while it runs: every `periodMs`, or a little later if the answers take
 *  longer. Frozen, it stays as it is, until something else is asked for. */
export function useOverview(
  client: Client,
  session: number,
  {
    range,
    windowMs,
    spareMs = 0,
    columns,
    rows,
    running,
    frozen,
    periodMs,
    simMs,
    network,
  }: { range: Range | null; windowMs: number | null; spareMs?: number; columns: number; rows: number; running: boolean; frozen: boolean; periodMs: number; simMs: number; network: unknown },
): Shown | null {
  const [shown, setShown] = useState<(Shown & { of: unknown }) | null>(null);
  const now = useRef(simMs);
  now.current = simMs;
  // While nothing runs, a step still moves the time.
  const at = running ? null : simMs;
  const latest = useRef<{ key: string; of: unknown; overview: Overview } | null>(null);
  const key = JSON.stringify([session, range, windowMs, spareMs, columns, rows]);
  useEffect(() => {
    if (!network || columns < 1 || rows < 1) return;
    let gone = false;
    let asking = false;
    const known = () => (latest.current?.key === key && latest.current.of === network ? latest.current.overview : null);
    const refresh = async () => {
      if (asking) return;
      const before = known();
      // (All of a part that is over is known already.)
      if (range && before && before.untilMs >= range.toMs) return;
      asking = true;
      try {
        const overview = await ask(client, session, { range, windowMs, spareMs, columns, rows, before, simMs: now.current });
        if (gone) return;
        latest.current = { key, of: network, overview };
        setShown({ of: network, overview, windowMs: range ? null : windowMs });
      } catch {
        // (Being built again, or a node doesn't answer: what is shown stays.)
      } finally {
        asking = false;
      }
    };
    if (!frozen || !known()) void refresh();
    const timer = running && !frozen ? setInterval(() => void refresh(), periodMs) : undefined;
    return () => {
      gone = true;
      clearInterval(timer);
    };
  }, [client, session, key, running, frozen, periodMs, at, network]);
  return shown && shown.of === network ? shown : null;
}

/** Where a smoothly scrolling time window ends next: `elapsedMs` further than `end`, and a bit nearer to `lagMs` behind the
 *  run, so that the updates' uneven arrival doesn't show. The run was at `untilMs` when last heard of, `ageMs` ago. It
 *  never goes back, nor past what is known; far off (the page was hidden, say), it goes there at once. (All in simulated
 *  time.) */
export function scrolled(end: number | null, elapsedMs: number, { untilMs, ageMs, lagMs }: { untilMs: number; ageMs: number; lagMs: number }): number {
  const aim = untilMs + ageMs - lagMs;
  const next = end === null ? aim : end + elapsedMs;
  const off = aim - next;
  if (end === null || Math.abs(off) > 10 * lagMs) return Math.min(aim, untilMs);
  return Math.min(Math.max(next + off * (1 - Math.exp(-elapsedMs / (4 * lagMs))), end), untilMs);
}

/** With cadence: the end of the time window, moved on every display frame by the simulation's clock, as the other charts'
 *  time axes. Null while it's off. While held, it stays where it is. */
export function useScroll({ on, held, untilMs, lagMs }: { on: boolean; held: boolean; untilMs: number | null; lagMs: number }): number | null {
  const [end, setEnd] = useState<number | null>(null);
  const heard = useRef<{ untilMs: number; at: number } | null>(null);
  useEffect(() => {
    heard.current = untilMs === null ? null : { untilMs, at: simClock(performance.now()) };
  }, [untilMs]);
  useEffect(() => {
    if (!on) return setEnd(null);
    if (held) return;
    let last = simClock(performance.now());
    const move = (at: number) => {
      frame = requestAnimationFrame(move);
      const now = simClock(at);
      // (A frame's time may be a little before the last one's end.)
      const elapsedMs = Math.max(0, now - last);
      last = now;
      const run = heard.current;
      if (run) setEnd((e) => scrolled(e, elapsedMs, { untilMs: run.untilMs, ageMs: now - run.at, lagMs }));
    };
    let frame = requestAnimationFrame(move);
    return () => cancelAnimationFrame(frame);
  }, [on, held, lagMs]);
  return on ? end : null;
}
