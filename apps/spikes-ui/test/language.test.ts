import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { applicableKeys, hover, scan, schema, suggestions } from "../src/language/spikes";

const at = (text: string) => {
  const offset = text.indexOf("|");
  return { text: text.replace("|", ""), offset };
};
const labels = (text: string) => {
  const { text: t, offset } = at(text);
  return suggestions(t, offset).map((s) => s.label);
};

describe("context", () => {
  it("finds the record and what is being written", () => {
    const { text, offset } = at("(synapse_types=[(name=s, weight=1, limits=(min=0, |");
    const ctx = scan(text, offset);
    expect(ctx.mode).toBe("key");
    expect(ctx.node?.record).toBe("limits");
    expect(ctx.node?.parent?.values.get("name")).toBe("s");
  });

  it("knows a value is being written", () => {
    const { text, offset } = at("(neurons=[(name=a, dynamics=bi|");
    const ctx = scan(text, offset);
    expect(ctx).toMatchObject({ mode: "value", key: "dynamics", prefix: "bi" });
  });

  it("reads points, calls and lists of names as single values", () => {
    const neuron = "(neurons=[(name=a, position=[0, 10 µm, 2], |";
    const first = scan(at(neuron).text, at(neuron).offset);
    expect(first.mode).toBe("key");
    expect(first.node?.record).toBe("neuron");
    expect(first.node?.values.get("position")).toBe("[0, 10 µm, 2]");
    const text =
      "(neurons=[(name=a, position=[0, 0, 0]), (name=b, position=(r=40, phi=2.1, z=0))], connections=[(from=[a, b{1:2:1}], to=a, weight=uniform(0, 2), ";
    const ctx = scan(text);
    expect(ctx.mode).toBe("key");
    expect(ctx.node?.record).toBe("connection");
    expect(ctx.node?.values.get("weight")).toBe("uniform(0, 2)");
    expect(ctx.node?.values.get("from")).toBe("[a, b{1:2:1}]");
  });

  it("skips comments and id sets", () => {
    const { text, offset } = at("(\n// neurons=[( not real\n/* sets=[(\n */ connections=[(from={a, b}, to=c, |");
    expect(scan(text, offset).node?.record).toBe("connection");
  });

  it("scans every example network to the end without getting lost", () => {
    for (const sub of ["networks", "examples"]) {
      const dir = join(__dirname, "..", "..", "..", "test-data", sub);
      for (const file of readdirSync(dir).filter((f) => f.endsWith(".boo"))) {
        const text = readFileSync(join(dir, file), "utf8");
        expect(scan(text).mode, file).toBe("outside");
        expect(scan(text).root?.children.length, file).toBeGreaterThan(0);
      }
    }
  });
});

describe("suggestions", () => {
  it("offer the keys that apply and aren't written yet", () => {
    const keys = labels("(neurons=[(name=a, threshold=1 mV, |");
    expect(keys).toContain("refractory_period");
    expect(keys).toContain("position");
    expect(keys).toContain("type");
    expect(keys).not.toContain("threshold");
  });

  it("follow the record's kind", () => {
    expect(labels("(neurons=[(name=a, dynamics=bistable_integrator, |")).toContain("tonic_on_threshold");
    expect(labels("(neurons=[(name=a, dynamics=bistable_integrator, |")).not.toContain("threshold");
    expect(labels("(learning_rules=[(name=x, rule=stdp_alpha, |")).toEqual(expect.arrayContaining(["baseline", "time", "rate"]));
    expect(labels("(learning_rules=[(name=x, rule=stdp_alpha, |")).not.toContain("depression");
  });

  it("offer choices, booleans and names defined in the document", () => {
    expect(labels("(neurons=[(name=a, dynamics=|")).toEqual([
      "monostable_integrator",
      "bistable_integrator",
      "monostable_resonator",
      "bistable_resonator",
    ]);
    expect(labels("(neurons=[(name=a, inhibitory=|")).toEqual(["true", "false"]);
    const doc = "(neurons=[(name=in-1), (name=out-1)], populations=[(name=exc)], sets=[(name=inputs)], connections=[(from=|";
    expect(labels(doc)).toEqual(["in-1", "out-1", "exc", "inputs"]);
    const rules = "(neurons=[(name=a)], learning_rules=[(name=fast, rule=stdp_hard)], connections=[(from=a, to=a, learning=|";
    expect(labels(rules)).toEqual(["fast", "flat"]);
    const types = "(synapse_types=[(name=plastic), (name=fixed)], connections=[(from=a, to=a, type=|";
    expect(labels(types)).toEqual(["plastic", "fixed"]);
    expect(labels("(nodes=[(name=camera)], neurons=[(name=a, node=|")).toEqual(["camera", "main"]);
  });

  it("offer a new record inside a list, with its required keys", () => {
    const { text, offset } = at("(neurons=[|");
    const [s] = suggestions(text, offset);
    expect(s?.insert).toMatch(/^\(name=.*position=/);
  });
});

describe("hover", () => {
  it("explains a key", () => {
    const text = "(neurons=[(name=a, decay_time=250 ms)])";
    const h = hover(text, text.indexOf("decay_time") + 1);
    expect(h?.markdown).toContain("decay time constant");
    expect(h?.markdown).toContain("default 250 ms");
  });

  it("gives the details: equations, what it applies to and when it's ignored", () => {
    const text = "(neurons=[(name=a, decay_time=250 ms)])";
    const md = hover(text, text.indexOf("decay_time") + 1)!.markdown;
    expect(md).toContain("u(t + Δ) = u(t) × e^(−Δ/τ)");
    expect(md).toContain("for resonators, which use");
    // Keys inherited from shared settings get the same details (a population's threshold is a neuron setting).
    const pop = "(populations=[(name=p, count=2, line=(from=[0,0,0], to=[1,0,0]), threshold=10 mV)])";
    expect(hover(pop, pop.indexOf("threshold") + 1)!.markdown).toContain("u + η + b + m ≥ θ × g");
  });

  it("defines the symbols in its equations", () => {
    const text = "(learning_rules=[(name=l, rule=stdp_hard, potentiation=0.01, potentiation_time=20 ms)])";
    const md = hover(text, text.indexOf("potentiation") + 1)!.markdown;
    expect(md).toContain("potentiation × Σ e^(−d/potentiation_time)");
    expect(md).toMatch(/- `d`: .*how long before the receiver's new spike it arrived/);
    expect(md).toMatch(/- `Σ`: a sum over every spike/);
  });

  it("every key has details", () => {
    for (const r of schema) for (const k of r.keys) expect(k.details, `${r.name}.${k.key}`).toBeTruthy();
  });

  it("knows which record a key belongs to", () => {
    // `time` means different things in a weight decay and in a learning rule (stdp_alpha's or istdp's timing window).
    const text = "(synapse_types=[(name=s, decay=(time=1 s))], learning_rules=[(name=x, rule=stdp_alpha, time=5 ms)])";
    expect(hover(text, text.indexOf("time") + 1)?.markdown).toContain("Decay time constant");
    expect(hover(text, text.lastIndexOf("time") + 1)?.markdown).toContain("Time constant of the timing window");
  });

  it("ignores values and unknown words", () => {
    const text = "(neurons=[(name=alpha)])";
    expect(hover(text, text.indexOf("alpha") + 1)).toBeNull();
  });
});

describe("a network's shape", () => {
  it("is suggested with what a tube needs", () => {
    const text = "(\n  ";
    const shape = suggestions(text, text.length).find((s) => s.label === "shape")!;
    expect(shape.insert).toMatch(/^shape=\(tube=\(points=.*, radius=\$\{2:10 µm\}/);
    const inside = "(shape=(tube=(";
    expect(suggestions(inside, inside.length).map((s) => s.label)).toEqual(["points", "x", "y", "z", "radius"]);
    expect(suggestions(inside, inside.length)[4]!.detail).toBe("length (µm), a list [a, b, …] or a formula of s in quotes, required");
  });

  it("can have formulas in quotes, whatever is in them", () => {
    const text = '(shape=(tube=(x="min(100*s, 50) // ) (", y=';
    const inside = scan(text, text.length);
    expect([inside.node!.record, inside.key, inside.node!.values.get("x")]).toEqual(["tube", "y", '"min(100*s, 50) // ) ("']);
    expect(suggestions(text, text.length).map((s) => s.insert)).toEqual(['"100*s"']);
    // Within a formula, nothing of the language is suggested; and one that isn't closed ends with its line.
    const writing = '(shape=(tube=(x="sin(';
    expect(suggestions(writing, writing.length)).toEqual([]);
    const open = '(shape=(tube=(x="sin(\n, ';
    expect(scan(open, open.length).mode).toBe("key");
  });
});

describe("applicable keys", () => {
  it("all of a record's keys before its kind is written", () => {
    const text = "(neurons=[(name=a, ";
    const ctx = scan(text, text.length);
    expect(applicableKeys(ctx.node!).map((k) => k.key)).toEqual(expect.arrayContaining(["threshold", "tonic_on_threshold"]));
  });
});
