import { describe, expect, it } from "vitest";
import { coverage, describeCoverage, describeNetworks, scopePattern, suggestPattern } from "../src/viewScope";

// The engrams project's input files.
const INPUTS = ["learn-and-recall.inputs.toml", "learn-and-recall-noisy.inputs.toml", "learn-and-recall-some-noise.inputs.toml", "untrained.inputs.toml"];
const NET = "network.boo";

describe("suggestPattern", () => {
  it("finds the family a name shares the longest start with, cut at a word boundary", () => {
    expect(suggestPattern("learn-and-recall-noisy.inputs.toml", INPUTS)).toBe("learn-and-recall-*");
    expect(suggestPattern("learn-and-recall.inputs.toml", INPUTS)).toBe("learn-and-recall*");
    expect(suggestPattern("untrained.inputs.toml", INPUTS)).toBeNull();
  });
  it("doesn't cut a word in two", () => {
    expect(suggestPattern("cue-alpha.inputs.toml", ["cue-alpha.inputs.toml", "cue-alps.inputs.toml"])).toBe("cue-*");
    expect(suggestPattern("ab.inputs.toml", ["ab.inputs.toml", "ab-x.inputs.toml"])).toBeNull(); // under 3 characters
  });
});

describe("scopePattern", () => {
  it("gives the file, the edited family glob, or *", () => {
    expect(scopePattern("this", "a.inputs.toml", "x*")).toBe("a.inputs.toml");
    expect(scopePattern("like", "a.inputs.toml", " x* ")).toBe("x*");
    expect(scopePattern("like", "a.inputs.toml", "")).toBe("a.inputs.toml");
    expect(scopePattern("any", "a.inputs.toml", "x*")).toBe("*");
    expect(scopePattern("this", null, "")).toBe("*");
  });
});

describe("coverage", () => {
  const views = [{ network: NET, inputs: "learn-and-recall-noisy.inputs.toml", file: "views/noise.view.toml" }];
  it("lists the input files a new entry applies to, and those an earlier entry keeps", () => {
    const c = coverage("learn-and-recall*", NET, views, INPUTS);
    expect(c.applies).toEqual(["learn-and-recall.inputs.toml", "learn-and-recall-some-noise.inputs.toml"]);
    expect(c.claimed).toEqual([{ inputs: "learn-and-recall-noisy.inputs.toml", file: "views/noise.view.toml" }]);
    const { note, warning } = describeCoverage(c, "learn-and-recall*");
    expect(note).toBe("Applies to 2 input files: learn-and-recall.inputs.toml, learn-and-recall-some-noise.inputs.toml.");
    expect(warning).toBe("learn-and-recall-noisy.inputs.toml keeps its layout (views/noise.view.toml): an earlier [[views]] entry matches it first.");
  });
  it("says * also covers input files added later; another network's entries don't count", () => {
    const other = [{ network: "other.boo", inputs: "*", file: "views/o.view.toml" }];
    const c = coverage("*", NET, other, INPUTS);
    expect(c.applies).toHaveLength(4);
    expect(describeCoverage(c, "*").note).toBe(`Applies to 4 input files: ${INPUTS.join(", ")}, and any added later.`);
  });
});

describe("describeNetworks", () => {
  const nets = ["network-5-s1.boo", "network-5-s2.boo", "network-10-s1.boo"];
  it("lists the networks a pattern applies to, and those that keep the layout they have", () => {
    expect(describeNetworks("*", nets, [], "a.inputs.toml")).toEqual({ note: `On 3 networks: ${nets.join(", ")}, and any added later.`, warning: null });
    const views = [{ network: "network-10-*", inputs: "a.inputs.toml", file: "views/ten.view.toml" }];
    expect(describeNetworks("*", nets, views, "a.inputs.toml")).toEqual({
      note: "On 2 networks: network-5-s1.boo, network-5-s2.boo, and any added later.",
      warning: "network-10-s1.boo keeps its layout (views/ten.view.toml).",
    });
    expect(describeNetworks("*", nets, views, "b.inputs.toml").warning).toBeNull(); // that layout is for another input file
    expect(describeNetworks("network-5-s1.boo", nets, [], null).note).toBe("On 1 network: network-5-s1.boo.");
  });
});
