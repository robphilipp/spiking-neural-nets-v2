import { describe, expect, it } from "vitest";
import { formatChannelSelection, parseChannelSelection } from "../src/channelSelect";

describe("channel selection", () => {
  it("is every channel when empty or 'all'", () => {
    expect(parseChannelSelection("", 4)).toEqual({ channels: [0, 1, 2, 3] });
    expect(parseChannelSelection(" All ", 3)).toEqual({ channels: [0, 1, 2] });
  });
  it("can be none, and writes that back", () => {
    expect(parseChannelSelection("none", 4)).toEqual({ channels: [] });
    expect(formatChannelSelection([], 4)).toBe("none");
  });
  it("reads numbers and ranges, open-ended ones too", () => {
    expect(parseChannelSelection("0-2, 5, 8-", 10)).toEqual({ channels: [0, 1, 2, 5, 8, 9] });
    expect(parseChannelSelection("3 1 1,2-3", 6)).toEqual({ channels: [1, 2, 3] });
  });
  it("says what's wrong", () => {
    expect(parseChannelSelection("a", 4)).toEqual({ error: expect.stringContaining("'a'") });
    expect(parseChannelSelection("3-1", 4)).toEqual({ error: expect.stringContaining("backwards") });
    expect(parseChannelSelection("9", 4)).toEqual({ error: expect.stringContaining("doesn't exist") });
  });
  it("writes a selection as short text that reads back the same", () => {
    expect(formatChannelSelection([0, 1, 2, 5, 8, 9], 10)).toBe("0-2, 5, 8-");
    expect(formatChannelSelection([0, 1, 2, 3], 4)).toBe("");
    for (const sel of [[3], [0, 2, 4], [1, 2, 3, 7], [9]]) {
      expect(parseChannelSelection(formatChannelSelection(sel, 10), 10)).toEqual({ channels: sel });
    }
  });
});
