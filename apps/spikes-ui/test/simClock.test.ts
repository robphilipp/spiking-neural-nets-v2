import { describe, expect, it } from "vitest";
import { SpeedMeter } from "../src/simClock";

/** Frames every 50 ms for `ms`, the simulation going at `actual` while the engine says `given`; the last speed told. */
function run(meter: SpeedMeter, from: { at: number; sim: number }, ms: number, actual: number, given: number) {
  let speed: number | null = null;
  for (let t = 50; t <= ms; t += 50) {
    from.at += 50;
    from.sim += 50 * actual;
    speed = meter.add(from.at + (t % 100 ? 4 : 0), from.sim, given); // frames don't arrive quite on time
  }
  return speed;
}

describe("the simulation's speed, for the charts' clock", () => {
  it("is exactly the one set while the run keeps up, from the first frame", () => {
    const meter = new SpeedMeter();
    expect(meter.add(0, 0, 1 / 8)).toBe(1 / 8);
    expect(run(meter, { at: 0, sim: 0 }, 3000, 1 / 8, 1 / 8)).toBe(1 / 8);
  });

  it("is what the run achieves when it can't keep up, and the one set again after", () => {
    const meter = new SpeedMeter();
    const now = { at: 0, sim: 0 };
    run(meter, now, 2000, 1, 1);
    expect(run(meter, now, 2000, 0.1, 1)).toBeCloseTo(0.1, 2);
    expect(run(meter, now, 2000, 1, 1)).toBe(1);
  });

  it("is steady when the engine's figure jumps about (Auto slowdown)", () => {
    const meter = new SpeedMeter();
    const now = { at: 0, sim: 0 };
    run(meter, now, 1500, 0.05, 0.2);
    expect(run(meter, now, 100, 0.05, 0.005)).toBeCloseTo(0.05, 2);
  });

  it("starts anew after a pause, and when time goes back", () => {
    const meter = new SpeedMeter();
    const now = { at: 0, sim: 0 };
    run(meter, now, 2000, 1, 1);
    expect(meter.add(now.at + 10, now.sim, 0)).toBeNull();
    // Ten seconds paused don't count.
    expect(meter.add(now.at + 10_000, now.sim + 5, 1)).toBe(1);
    expect(run(meter, { at: now.at + 10_000, sim: 0 }, 1000, 0.5, 0.5)).toBe(0.5);
  });
});
