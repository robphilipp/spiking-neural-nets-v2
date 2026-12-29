import type { Moment } from "@spikes/client";
import { describe, expect, it } from "vitest";
import { DEFAULT_MOMENTS, momentsAt, momentsText, NONE_SAVED, savedText, stretchText, triggerFrom, withDue, withoutDue, withSaved } from "../src/moments";

const moment = (fromMs: number, untilMs: number, spikes = 1_234): Moment => ({ recording: "r", fromMs, untilMs, spikes });

describe("moments of a run", () => {
  it("asks the engine for what is set", () => {
    expect(triggerFrom(DEFAULT_MOMENTS)).toBeNull();
    const on = { ...DEFAULT_MOMENTS, on: true, beforeS: 0.5 };
    expect(triggerFrom(on)).toEqual({ aboveHz: 50, of: { type: "network" }, beforeMs: 500, afterMs: 2_000 });
    expect(triggerFrom({ ...on, population: "*" })!.of).toEqual({ type: "anyPopulation" });
    expect(triggerFrom({ ...on, population: "exc" })!.of).toEqual({ type: "population", name: "exc" });
  });

  it("says what was saved, in as much detail as it needs", () => {
    expect(stretchText(1_000, 3_500)).toBe("1.0\u20133.5 s");
    expect(stretchText(1_000, 1_250)).toBe("1.00\u20131.25 s");
    expect(stretchText(1_000.2, 1_004.6)).toBe("1.000\u20131.005 s");
    expect(savedText(moment(1_000, 3_500), 1_000)).toMatch(/^Saved 1\.0.3\.5 s \(1,234 spikes\)\. Replay/);
    expect(savedText(moment(1_000, 3_500), 200)).toContain("The spikes before 1.0 s weren't kept any more.");
  });

  it("follows what a run saves by itself", () => {
    expect(momentsText(NONE_SAVED)).toBeNull();
    const one = withDue(NONE_SAVED, { atMs: 5_000, untilMs: 7_000 });
    expect(momentsText(one)).toBe("The burst at 5.0 s is saved once the run is at 7.0 s.");
    const two = withDue(one, { atMs: 6_100, untilMs: 8_100 });
    const saved = withSaved(two, 5_000, moment(3_000, 7_000), false);
    expect(momentsText(saved)).toBe("Saved 3.0\u20137.0 s; the burst at 6.1 s is saved once the run is at 8.1 s.");
    expect(momentsText(withoutDue(saved, 6_100))).toBe("Saved 3.0\u20137.0 s.");
    const full = withSaved(saved, 6_100, moment(4_100, 8_100), true);
    expect(momentsText(full)).toBe("Saved 2 moments, the last 4.1\u20138.1 s. This run saves no more.");

    // The next run starts anew; and what a run was going to save when it failed isn't.
    expect(momentsAt(full, "ready", "running").full).toBe(false);
    expect(momentsAt(full, "paused", "running")).toBe(full);
    expect(momentsAt(saved, "running", "paused")).toBe(saved);
    expect(momentsAt(saved, "running", "failed").due).toEqual([]);
  });
});
