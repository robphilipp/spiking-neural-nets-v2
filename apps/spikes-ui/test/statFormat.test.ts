import { describe, expect, it } from "vitest";
import { countText, fixedNumber, framesText, lagText, simTimeText, spikesText } from "../src/statFormat";

describe("the timing figures keep their width", () => {
  it("formats each figure as asked, right-aligned", () => {
    expect(simTimeText(12_345)).toBe("           12.3 s");
    expect(simTimeText(123_456_789_012)).toBe("  123,456,789.0 s");
    expect(lagText(3.4)).toBe("        3 ms");
    expect(lagText(1_234_567)).toBe("> 999,999 ms");
    expect(framesText(60)).toBe("    60 / s");
    expect(spikesText(48_213)).toBe("   48,213 / s");
    expect(countText(1_500)).toBe("    1,500");
  });
  it("never changes width, from 0 to past the largest", () => {
    for (const f of [simTimeText, lagText, framesText, spikesText, countText]) {
      const widths = new Set([0, 0.4, 7, 99, 12_345, 1e6, 1e9, 1e12, NaN, -5].map((v) => f(v).length));
      expect(widths.size, f.name).toBe(1);
    }
  });
  it("rounds and caps", () => {
    expect(fixedNumber(999.96, 3, { decimals: 1 }).trim()).toBe("> 999.9");
    expect(fixedNumber(9999, 4, { group: false }).trim()).toBe("9999");
    expect(fixedNumber(10_000, 4, { group: false }).trim()).toBe("> 9999");
  });
});
