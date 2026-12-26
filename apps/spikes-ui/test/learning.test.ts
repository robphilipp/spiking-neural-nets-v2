import { describe, expect, it } from "vitest";
import { type ChartSpec, newChart, parseView, serializeView } from "../src/chartView";
import { LearningMeter, learningClasses, learningSeries } from "../src/learning";

type Learning = Extract<ChartSpec, { type: "learning" }>;
// Cells 0–3 in A, 4–5 in B, 6–7 excitatory in neither, 8 inhibitory.
const neurons = Array.from({ length: 9 }, (_, i) => ({ name: i < 8 ? `exc-${i}` : "inh-0", index: i, population: i < 8 ? "exc" : "inh", inhibitory: i === 8 }));
const syn = (pre: number, post: number, weight = 1, inhibitory = false) => ({ pre, post, synapse: 0, weight, inhibitory });
const synapses = [
  syn(0, 1, 2), // within A
  syn(4, 5, 2), // within B
  syn(0, 4), // between
  syn(6, 0), // into groups
  syn(1, 7), // out of groups
  syn(6, 7), // rest
  syn(8, 0, 1, true), // inhibitory
];
const groups = [
  { name: "A", select: { names: ["exc-0", "exc-1", "exc-2", "exc-3"] } },
  { name: "B", select: { names: ["exc-4", "exc-5"] } },
];
const chart = (patch: Partial<Learning> = {}): Learning => ({ ...(newChart("learning") as Learning), groups, ...patch });

describe("learning classes", () => {
  it("sort synapses into within, between, into and out of groups, the rest, and inhibitory", () => {
    const c = learningClasses(neurons, synapses, chart());
    expect(c.names).toEqual(["within", "between", "into groups", "out of groups", "rest", "inhibitory"]);
    expect([...c.classOf]).toEqual([0, 0, 1, 2, 3, 4, 5]);
    expect(c.sizes).toEqual([2, 1, 1, 1, 1, 1]);
  });

  it("leave out empty classes", () => {
    const c = learningClasses(neurons, synapses.slice(0, 2), chart());
    expect(c.names).toEqual(["within"]);
  });

  it("go by population pairs without groups", () => {
    const c = learningClasses(neurons, synapses, chart({ groups: [] }));
    expect(c.names).toEqual(["exc→exc", "inh→exc"]);
    expect(c.sizes).toEqual([6, 1]);
  });

  it("make a block per pair of groups for the matrix, a cell in none in its population", () => {
    const c = learningClasses(neurons, synapses, chart({ show: "matrix" }));
    expect(c.names).toEqual(["A→A", "A→B", "A→exc", "B→B", "exc→A", "exc→exc", "inh→A"]);
    expect(c.names[c.classOf[6]!]).toBe("inh→A");
  });

  it("name turnover's lines in pairs", () => {
    expect(learningSeries({ names: ["within"], classOf: new Int32Array(0), sizes: [1] }, "turnover")).toEqual(["within +", "within −"]);
  });
});

describe("the learning meter", () => {
  const classes = learningClasses(neurons, synapses, chart());
  const initial = synapses.map((s) => s.weight);

  it("gives each class's mean weight, a point per bin", () => {
    const m = new LearningMeter(classes, initial, "mean", 100);
    expect(m.tick(0, 50)).toEqual([]);
    m.change(0, 2); // within: 2 + 2 + 2 over 2 synapses
    const [p] = m.tick(50, 100);
    expect(p!.t).toBe(100);
    expect(p!.values.slice(0, 2)).toEqual([3, 1]);
  });

  it("gives means over the start, with relative", () => {
    const m = new LearningMeter(classes, initial, "mean", 10, true);
    m.change(2, -0.5);
    expect(m.tick(0, 10)[0]!.values.slice(0, 2)).toEqual([1, 0.5]);
  });

  it("gives potentiation and depression per synapse per second, for turnover, each bin's own", () => {
    const m = new LearningMeter(classes, initial, "turnover", 500);
    m.change(0, 1);
    m.change(1, -0.5);
    m.change(1, 0.25);
    const [p] = m.tick(0, 500);
    // within: up 1.25 and down 0.5, over 2 synapses and 0.5 s
    expect(p!.values.slice(0, 2)).toEqual([1.25, -0.5]);
    expect(m.tick(500, 1000)[0]!.values.slice(0, 2)).toEqual([0, -0]);
  });

  it("gives log2 of each block's mean over its start, for the matrix", () => {
    const blocks = learningClasses(neurons, synapses, chart({ show: "matrix" }));
    const m = new LearningMeter(blocks, initial, "matrix", 10);
    m.change(0, 6); // A→A: 2 → 8
    m.change(2, -0.5); // A→B: 1 → 0.5
    const values = m.tick(0, 10)[0]!.values;
    expect(values[0]).toBeCloseTo(2);
    expect(values[1]).toBeCloseTo(-1);
    expect(values[3]).toBe(0);
  });

  it("gives the matrix a point per frame, for its heatmap to bin", () => {
    const m = new LearningMeter(learningClasses(neurons, synapses, chart({ show: "matrix" })), initial, "matrix", 50);
    expect([m.tick(0, 16), m.tick(16, 32)].flat().map((p) => p.t)).toEqual([16, 32]);
  });

  it("keeps a frame's changes when it overlaps the last a little", () => {
    const m = new LearningMeter(classes, initial, "turnover", 100);
    m.tick(0, 100);
    m.change(0, 1);
    expect(m.tick(99.7, 150)).toEqual([]);
    expect(m.tick(149.8, 200)[0]!.values[0]).toBeCloseTo((1 * 1000) / (2 * 100));
  });

  it("starts its bins over when time goes back", () => {
    const m = new LearningMeter(classes, initial, "mean", 100);
    m.tick(0, 1000);
    expect(m.tick(1000, 1050)).toEqual([]);
    expect(m.tick(0, 50)).toEqual([]);
    expect(m.tick(50, 100)[0]!.t).toBe(100);
  });
});

describe("learning charts", () => {
  it("read with their defaults, and round-trip", () => {
    expect(parseView('[[chart]]\ntype = "learning"\n').charts[0]).toEqual(newChart("learning"));
    const text = '[[chart]]\ntype = "learning"\nshow = "matrix"\ngroups = [{ name = "A", prefix = "a-" }]\nbin_ms = 250\nscale_max = 1\n';
    expect(parseView(serializeView(parseView(text)))).toEqual(parseView(text));
    expect((parseView(text).charts[0] as Learning).scaleMax).toBe(1);
  });

  it("reject settings for another show", () => {
    expect(() => parseView('[[chart]]\ntype = "learning"\nshow = "turnover"\nrelative = true\n')).toThrow(/relative/);
    expect(() => parseView('[[chart]]\ntype = "learning"\nscale_max = 1\n')).toThrow(/scale_max/);
    expect(() => parseView('[[chart]]\ntype = "learning"\nshow = "pie"\n')).toThrow(/show/);
  });
});
