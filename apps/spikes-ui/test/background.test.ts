import { describe, expect, it } from "vitest";
import type { Network } from "@spikes/client";
import { backgroundLines } from "../src/background";

const neurons = Array.from({ length: 2_000 }, (_, index) => ({ index, name: `n${index}` })) as unknown as Network["neurons"];

describe("a network's own random input", () => {
  it("says who gets it, and what", () => {
    const background = [
      { rateHz: 1440, inputMv: 0.25, members: [[3, 4], [7, 8]] as Array<[number, number]> },
      { rateHz: 20, inputMv: -3, members: [[0, 1_500]] as Array<[number, number]> },
      { rateHz: 0.5, inputMv: 12, members: [[9, 10]] as Array<[number, number]> },
    ];
    expect(backgroundLines({ neurons, background })).toEqual([
      "n3, n7: 1,440 Hz of 0.25 mV each",
      "n0, n1, n2, n3 and 1,496 more: 20 Hz of −3 mV each",
      "n9: 0.5 Hz of 12 mV",
    ]);
  });

  it("is nothing without any", () => {
    expect(backgroundLines({ neurons, background: [] })).toEqual([]);
    expect(backgroundLines({ neurons })).toEqual([]);
  });
});
