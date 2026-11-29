import { describe, expect, it } from "vitest";
import { placeTip } from "../src/tipPlacement";

const base = { width: 400, height: 300, vw: 1000, vh: 800 };

describe("placeTip", () => {
  it("puts the top-left corner just right of and below the pointer when there is room", () => {
    expect(placeTip({ ...base, x: 100, y: 100 })).toEqual({ left: 112, top: 112, width: 400, maxHeight: 680 });
  });
  it("moves left to fit at the right edge", () => {
    const t = placeTip({ ...base, x: 900, y: 100 });
    expect(t.left + t.width).toBe(992);
  });
  it("moves up to fit at the bottom edge", () => {
    const t = placeTip({ ...base, x: 100, y: 700 });
    expect(t.top + 300).toBe(792);
    expect(t.maxHeight).toBe(300 + 0);
  });
  it("narrows and shortens to fit a small window", () => {
    const t = placeTip({ x: 50, y: 50, width: 400, height: 900, vw: 300, vh: 400 });
    expect(t).toEqual({ left: 8, top: 8, width: 284, maxHeight: 384 });
  });
});
