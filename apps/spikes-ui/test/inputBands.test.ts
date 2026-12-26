import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { bandRects } from "../src/components/InputBands";
import { inputBands } from "../src/inputBands";
import { parseInputFile, type InputFile, type Source } from "../src/inputFile";

const real = parseInputFile(
  readFileSync(new URL("../../../test-data/samples/engrams/engram-ei/three-assemblies.inputs.toml", import.meta.url), "utf8"),
);
const src = (name: string, start: number, duration: number | null, extra: Partial<Source> = {}) =>
  ({ name, kind: "poisson", enabled: true, start, duration, neurons: { prefix: "a" }, hz: 1, mv: 1, ...extra }) as unknown as Source;
const file = (...sources: Source[]): InputFile => ({ description: "", sources });

describe("inputBands", () => {
  const of = (bands: ReturnType<typeof inputBands>, label: string) => bands.filter((b) => b.label === label);
  it("shows the signal sources where their formulas are on", () => {
    const bands = inputBands(real, null, 95_000);
    for (const [label, from] of [["encode-A", 0], ["encode-B", 20_000], ["encode-C", 40_000]] as const) {
      const bs = of(bands, label);
      expect(bs).toHaveLength(10);
      bs.forEach((b, i) => expect([b.fromMs, b.toMs]).toEqual([from + i * 2000, from + i * 2000 + 1000]));
    }
    const cue = of(bands, "cue-A-50");
    expect(cue).toHaveLength(10);
    cue.forEach((b, i) => expect([b.fromMs, b.toMs]).toEqual([65_000 + i * 500, 65_000 + i * 500 + 20]));
    expect(bands.map((b) => b.fromMs)).toEqual([...bands.map((b) => b.fromMs)].sort((x, y) => x - y));
  });
  it("falls back to the whole span for a bad formula", () => {
    const f = file({ ...src("s", 100, 500), kind: "signal", formula: "nope(", sample: 1, encoding: { type: "rate", maxHz: 1, mv: 1 } } as unknown as Source);
    expect(inputBands(f, null, 1000).map((b) => [b.fromMs, b.toMs])).toEqual([[100, 600]]);
  });
  it("is fast enough for three-assemblies", () => {
    const t0 = performance.now();
    inputBands(real, null, 95_000);
    const ms = performance.now() - t0;
    console.log(`inputBands(three-assemblies): ${ms.toFixed(0)} ms`);
    expect(ms).toBeLessThan(2000);
  });
  it("clips open-ended sources at endMs and drops later ones", () => {
    const f = file(src("bg", 0, null), src("late", 5000, 1000));
    expect(inputBands(f, null, 3000)).toEqual([{ fromMs: 0, toMs: 3000, label: "bg" }]);
    expect(inputBands(real, null, 60_000).every((b) => b.toMs <= 60_000)).toBe(true);
  });
  it("skips disabled sources", () => {
    expect(inputBands(file(src("x", 0, 10, { enabled: false })), null, 100)).toEqual([]);
  });
  it("merges overlapping periods of one source", () => {
    const f = file(src("a", 0, 100), src("b", 50, 100));
    expect(inputBands(f, null, 1000).map((b) => [b.label, b.fromMs, b.toMs])).toEqual([["a", 0, 100], ["b", 50, 150]]);
  });
  it("one band per trial in trials mode", () => {
    const trials = [
      { number: 1, condition: "", startMs: 0, endMs: 100 },
      { number: 2, condition: "go", startMs: 200, endMs: 300 },
    ];
    expect(inputBands(file(src("a", 0, null)), trials, 1000).map((b) => b.label)).toEqual(["trial 1", "trial 2: go"]);
  });
});

describe("bandRects", () => {
  const bands = [
    { fromMs: 0, toMs: 100, label: "a" },
    { fromMs: 150, toMs: 400, label: "b" },
    { fromMs: 500, toMs: 600, label: "c" },
  ];
  it("clips to the domain and drops outside bands", () => {
    const r = bandRects(bands, [50, 250], 200);
    expect(r.map((x) => x.band.label)).toEqual(["a", "b"]);
    expect([r[0]!.x, r[0]!.width]).toEqual([0, 50]);
    expect([r[1]!.x, r[1]!.width]).toEqual([100, 100]);
  });
});
