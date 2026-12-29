import { describe, expect, it } from "vitest";
import { busyOf } from "../src/busy";

describe("busyOf", () => {
  it("is the share of the run the shards didn't wait", () => {
    const busy = busyOf({ runMs: 1000, shardsWaitedMs: [100, 700] })!;
    expect(busy.average).toBeCloseTo(0.6);
    expect(busy.busiest).toBeCloseTo(0.9);
  });

  it("counts only what happened since an earlier reading of the same run", () => {
    const busy = busyOf({ runMs: 3000, shardsWaitedMs: [1100, 1500] }, { runMs: 2000, shardsWaitedMs: [1000, 1000] })!;
    expect(busy.average).toBeCloseTo(0.7);
    expect(busy.busiest).toBeCloseTo(0.9);
  });

  it("starts over with a new run", () => {
    expect(busyOf({ runMs: 500, shardsWaitedMs: [250] }, { runMs: 2000, shardsWaitedMs: [100] })!.average).toBeCloseTo(0.5);
  });

  it("is null without a (new) report", () => {
    expect(busyOf({ runMs: 0, shardsWaitedMs: [] })).toBeNull();
    const same = { runMs: 500, shardsWaitedMs: [100] };
    expect(busyOf(same, same)).toBeNull();
  });
});
