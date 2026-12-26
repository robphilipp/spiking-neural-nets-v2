// The activity heatmap's data: the spikes themselves, each at its own time. stream-charts' HeatmapPlot bins them.

import type { Datum } from "stream-charts";
import type { RateGroups } from "./chartView";
import { RESTART_MS } from "./synchrony";

/**
 * Turns frames of spikes into points whose sum over a time bin is a row's mean rate per neuron (Hz) in it: each spike
 * is worth 1000 / (the row's cells × `binMs`), at its own time. Every row also has a 0 in each bin the frames reach, so
 * that a silent bin is 0 Hz: the plot takes a bin without points for one without data (as where the stream lost frames).
 */
export class SpikeRates {
  private lastT: number | null = null;
  /** The last bin that has its zeros. */
  private zeroed = -Infinity;

  constructor(
    private readonly groups: RateGroups,
    private readonly binMs: number,
  ) {}

  /** A frame from `t0Ms` to `t1Ms`, with the neuron of each spike and (if known) its time: the points of each row. */
  add(t0Ms: number, t1Ms: number, neurons: ArrayLike<number>, times?: ArrayLike<number>): Map<string, Datum[]> {
    const { binMs } = this;
    const { names, sizes, start, groups } = this.groups;
    // (Time going back is a new run; consecutive frames overlap a little, which isn't.)
    if (this.lastT !== null && t0Ms < this.lastT - RESTART_MS) {
      this.lastT = null;
      this.zeroed = -Infinity;
    }
    // (A row's points must be in time order, so a spike in the overlap moves to its end.)
    const from = Math.max(t0Ms, this.lastT ?? t0Ms);
    const to = Math.max(from, t1Ms);
    this.lastT = to;
    const rows: Datum[][] = names.map(() => []);
    for (let b = Math.max(this.zeroed + 1, Math.floor(from / binMs + 1e-9)); b * binMs < to; b++) {
      const x = Math.max(from, b * binMs);
      for (const row of rows) row.push({ x, y: 0 });
      this.zeroed = b;
    }
    const last = start.length - 1;
    for (let i = 0; i < neurons.length; i++) {
      const n = neurons[i]!;
      if (n < 0 || n >= last) continue;
      // (Without times, at a coarser level of detail, a frame's spikes are spread over it: golden-ratio steps, which
      // are about even for any run of them, such as one row's.)
      const t = times ? times[i]! : from + ((i * 0.618034) % 1) * (to - from);
      const x = Math.min(to, Math.max(from, t));
      for (let k = start[n]!; k < start[n + 1]!; k++) {
        const g = groups[k]!;
        rows[g]!.push({ x, y: 1000 / (sizes[g]! * binMs) });
      }
    }
    return new Map(rows.flatMap((row, g) => (row.length > 0 ? [[names[g]!, row.sort((a, b) => a.x - b.x)] as const] : [])));
  }
}
