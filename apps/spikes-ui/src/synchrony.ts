// Synchrony, live: Golomb's χ for each group of a chart, over a sliding window of the spikes.
//
// For N cells whose spike counts in bins of `binMs` over a window of B bins are c_ib, the population signal is
// m_b = (1/N) Σ_i c_ib, and
//
//   χ² = Var_b(m_b) / ((1/N) Σ_i Var_b(c_ib))
//
// (Golomb & Rinzel 1993; Golomb 2007, Scholarpedia "Neuronal synchrony measures"). χ is 1 when the cells fire in
// lockstep and falls as 1/√N when they fire independently, so it is comparable between groups only of similar size.
// Silent cells count (with no variance), as in the definition.

import type { RateGroups } from "./chartView";

export interface SynchronySettings {
  /** The bin the spikes are counted in, ms (a few ms: the time scale of "together"). */
  binMs: number;
  /** The window χ is measured over, ms. */
  windowMs: number;
  /** How often a point comes out, ms of simulated time. */
  stepMs: number;
  /** At most this many cells of each group (an even spread over the group, by network order). */
  sample: number;
}

/** How far back a frame must start, before the last, to be a new run (frames can overlap a little), ms. */
export const RESTART_MS = 100;

export const SYNCHRONY_DEFAULT: SynchronySettings = { binMs: 5, windowMs: 1000, stepMs: 250, sample: 300 };

/** A bin as kept: each group's spike count, and the sampled cells that spiked (their slots) with their counts. */
interface Bin {
  groupCounts: Float64Array;
  slots: number[];
  counts: number[];
}

/**
 * Measures χ for each of a chart's groups (as rate groups: each neuron's groups, see `rateGroups`), from frames of
 * spikes. Like {@link GroupBinner}, frames go in and points come out: a value per group every `stepMs`, once a whole
 * window has gathered, at the end of the window's last bin. When time goes back (a new run: a frame starting more
 * than {@link RESTART_MS} before the last ended; consecutive frames overlap a little) it starts over. A spike in
 * such an overlap counts in the bin being gathered.
 */
export class SynchronyMeter {
  /** It needs each spike's time (not just its frame's). */
  readonly needsTimes = true;
  /** Each neuron's slots (sampled cells, one per group it's sampled in): `slots[slotStart[n]..slotStart[n+1]]`. */
  private readonly slotStart: Uint32Array;
  private readonly slots: Int32Array;
  /** Each slot's group, and each group's number of slots. */
  private readonly slotGroup: Int32Array;
  private readonly groupSize: Int32Array;
  private readonly binsPerWindow: number;
  private readonly binsPerStep: number;
  private readonly window: Bin[] = [];
  private current: Bin;
  /** The start of the bin being gathered (null before the first frame). */
  private binStart: number | null = null;
  private closedSinceEmit = 0;
  // scratch, for each slot: its sum and sum of squares over the window
  private readonly sum: Float64Array;
  private readonly sumSq: Float64Array;

  constructor(
    private readonly groups: RateGroups,
    private readonly settings: SynchronySettings = SYNCHRONY_DEFAULT,
  ) {
    const G = groups.names.length;
    const size = groups.start.length - 1;
    // Each group's members, in network order, then an even spread of at most `sample` of them.
    const members: number[][] = groups.names.map(() => []);
    for (let n = 0; n < size; n++) for (let k = groups.start[n]!; k < groups.start[n + 1]!; k++) members[groups.groups[k]!]!.push(n);
    const of: number[][] = Array.from({ length: size }, () => []);
    const slotGroup: number[] = [];
    this.groupSize = new Int32Array(G);
    members.forEach((list, g) => {
      const take = Math.min(list.length, Math.max(1, settings.sample));
      for (let j = 0; j < take; j++) {
        const n = list[Math.floor((j * list.length) / take)]!;
        of[n]!.push(slotGroup.length);
        slotGroup.push(g);
      }
      this.groupSize[g] = list.length === 0 ? 0 : take;
    });
    this.slotStart = new Uint32Array(size + 1);
    for (let n = 0; n < size; n++) this.slotStart[n + 1] = this.slotStart[n]! + of[n]!.length;
    this.slots = new Int32Array(of.flat());
    this.slotGroup = Int32Array.from(slotGroup);
    this.sum = new Float64Array(slotGroup.length);
    this.sumSq = new Float64Array(slotGroup.length);
    this.binsPerWindow = Math.max(2, Math.round(settings.windowMs / settings.binMs));
    this.binsPerStep = Math.max(1, Math.round(settings.stepMs / settings.binMs));
    this.current = this.emptyBin();
  }

  /**
   * A frame from `t0Ms` to `t1Ms`, with the neuron of each spike and (if known) its time: the points it completes,
   * as (time, a χ per group). Without times, the frame's spikes count in the bin its end falls in.
   */
  add(t0Ms: number, t1Ms: number, neurons: ArrayLike<number>, times?: ArrayLike<number>): Array<{ t: number; values: number[] }> {
    if (this.binStart === null || t0Ms < this.binStart - RESTART_MS) this.reset(t0Ms);
    const out: Array<{ t: number; values: number[] }> = [];
    const last = this.slotStart.length - 1;
    // (In time order: a frame's spikes normally are, but don't rely on it.)
    let order: ArrayLike<number> | null = null;
    if (times) {
      for (let i = 1; i < times.length; i++) {
        if (times[i]! < times[i - 1]!) {
          order = Array.from({ length: times.length }, (_, k) => k).sort((a, b) => times[a]! - times[b]!);
          break;
        }
      }
    }
    for (let j = 0; j < neurons.length; j++) {
      const i = order ? order[j]! : j;
      const t = times ? times[i]! : t1Ms;
      this.closeBinsBefore(t, out);
      const n = neurons[i]!;
      if (n < 0 || n >= last) continue;
      for (let k = this.slotStart[n]!; k < this.slotStart[n + 1]!; k++) {
        const slot = this.slots[k]!;
        this.current.groupCounts[this.slotGroup[slot]!]! += 1;
        this.current.slots.push(slot);
        this.current.counts.push(1);
      }
    }
    // (Bins that end by the frame's end are complete.)
    this.closeBinsBefore(t1Ms + 1e-9, out);
    return out;
  }

  /** Closes the bins that end at or before `t`, in order, emitting a point each `binsPerStep` once the window is full. */
  private closeBinsBefore(t: number, out: Array<{ t: number; values: number[] }>) {
    const { binMs } = this.settings;
    while (this.binStart! + binMs <= t) {
      this.window.push(this.current);
      if (this.window.length > this.binsPerWindow) this.window.shift();
      this.current = this.emptyBin();
      this.binStart! += binMs;
      this.closedSinceEmit += 1;
      if (this.window.length === this.binsPerWindow && this.closedSinceEmit >= this.binsPerStep) {
        this.closedSinceEmit = 0;
        out.push({ t: this.binStart!, values: this.chi() });
      }
    }
  }

  /** χ of each group over the window. */
  private chi(): number[] {
    const B = this.window.length;
    const G = this.groupSize.length;
    this.sum.fill(0);
    this.sumSq.fill(0);
    const popSum = new Float64Array(G);
    const popSumSq = new Float64Array(G);
    for (const bin of this.window) {
      // (A cell's spikes in one bin are separate entries: add them up before squaring.)
      const seen = new Map<number, number>();
      for (let k = 0; k < bin.slots.length; k++) seen.set(bin.slots[k]!, (seen.get(bin.slots[k]!) ?? 0) + bin.counts[k]!);
      for (const [slot, c] of seen) {
        this.sum[slot]! += c;
        this.sumSq[slot]! += c * c;
      }
      for (let g = 0; g < G; g++) {
        const N = this.groupSize[g]!;
        if (N === 0) continue;
        const m = bin.groupCounts[g]! / N;
        popSum[g]! += m;
        popSumSq[g]! += m * m;
      }
    }
    const cellVar = new Float64Array(G);
    for (let slot = 0; slot < this.slotGroup.length; slot++) {
      const mean = this.sum[slot]! / B;
      cellVar[this.slotGroup[slot]!]! += this.sumSq[slot]! / B - mean * mean;
    }
    return Array.from({ length: G }, (_, g) => {
      const N = this.groupSize[g]!;
      if (N === 0) return 0;
      const meanCellVar = cellVar[g]! / N;
      const popMean = popSum[g]! / B;
      const popVar = Math.max(0, popSumSq[g]! / B - popMean * popMean);
      return meanCellVar > 1e-12 ? Math.min(1, Math.sqrt(popVar / meanCellVar)) : 0;
    });
  }

  private emptyBin(): Bin {
    return { groupCounts: new Float64Array(this.groups.names.length), slots: [], counts: [] };
  }

  private reset(start: number) {
    this.binStart = start;
    this.window.length = 0;
    this.current = this.emptyBin();
    this.closedSinceEmit = 0;
  }
}
