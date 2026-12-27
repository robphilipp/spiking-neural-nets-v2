// The simulation's clock for the live charts: with cadence, their time axes move by it between the data's arrivals, so
// they keep to the data at any speed. It runs at the speed the simulation achieves, as its frames show: the one set,
// or less when the machine can't keep up (with Auto slowdown or without).

import { scaledClock } from "stream-charts";

/** Every live chart's `clock`: one, for good (a running chart mustn't be handed another). */
export const simClock = scaledClock(1);

/** How long the speed is measured over, wall ms. */
const OVER_MS = 1000;
/** Over less than this, frames' irregular arrival says more than the simulation's progress. */
const AT_LEAST_MS = 300;
/** Measured this close to the speed the engine gives (a share of it), the run goes at that speed. */
const CLOSE = 0.1;

/** Measures the simulation's speed from the frames that arrive. */
export class SpeedMeter {
  private frames: Array<{ at: number; simMs: number }> = [];

  /**
   * A frame arrived at wall time `at` (ms), up to `simMs`, from an engine that gives its speed as `speed` (0 when
   * paused, infinite as fast as possible). Returns the simulation's speed, or null while there's no telling.
   */
  add(at: number, simMs: number, speed: number): number | null {
    const last = this.frames.at(-1);
    // Time went back (a new build), or stood still (paused): start anew.
    if (speed === 0 || (last && simMs < last.simMs)) this.frames = [];
    if (speed === 0) return null;
    this.frames.push({ at, simMs });
    // Kept: the last frame at least that old, and those since.
    while (this.frames.length > 2 && this.frames[1]!.at <= at - OVER_MS) this.frames.shift();
    const first = this.frames[0]!;
    const given = Number.isFinite(speed) ? speed : null;
    if (at - first.at < AT_LEAST_MS) return given;
    const measured = (simMs - first.simMs) / (at - first.at);
    return given !== null && Math.abs(measured - given) <= CLOSE * given ? given : measured;
  }
}
