// The engine (Rust) and the UI (TypeScript) both resolve an input file against a network into sources: the same
// targets, channels, trials and random draws. crates/spikes-session/tests/input_file.rs records what the engine
// resolves for each sample project's input files (tests/golden); this checks the UI's answer is the same.
import type { Network } from "@spikes/client";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { loadData } from "../src/inputData";
import { engineSources, expandTrials, parseInputFile } from "../src/inputFile";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const golden = join(root, "crates/spikes-session/tests/golden");

/** Same shape, numbers within rounding (the engine's are 32-bit where the protocol says so). */
function same(a: unknown, b: unknown, path: string): void {
  if (typeof a === "number" && typeof b === "number") {
    expect(Math.abs(a - b), `${path}: ${a} vs ${b}`).toBeLessThanOrEqual(1e-5 * Math.max(1, Math.abs(a), Math.abs(b)));
  } else if (Array.isArray(a) && Array.isArray(b)) {
    expect(a.length, `${path}: length`).toBe(b.length);
    a.forEach((x, i) => same(x, b[i], `${path}[${i}]`));
  } else if (a && b && typeof a === "object" && typeof b === "object") {
    // Optional fields: null and absent are the same.
    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const k of keys) same((a as Record<string, unknown>)[k] ?? null, (b as Record<string, unknown>)[k] ?? null, `${path}.${k}`);
  } else {
    expect(a, path).toEqual(b);
  }
}

/** The sample projects' folders (test-data/samples/<topic>/<project>), by project name. */
const topics = join(root, "test-data/samples");
const folderOf = Object.fromEntries(
  readdirSync(topics).filter((t) => t !== "README.md").flatMap((t) => readdirSync(join(topics, t)).map((p) => [p, join(topics, t, p)])),
);

const files = readdirSync(golden).filter((f) => f.endsWith(".json"));

describe("resolving input files: the UI agrees with the engine", () => {
  it("has golden files", () => expect(files.length).toBeGreaterThan(10));
  for (const f of files) {
    it(f.replace(/\.json$/, ""), () => {
      const g = JSON.parse(readFileSync(join(golden, f), "utf8"));
      const project = f.split("__")[0]!;
      const dir = folderOf[project]!;
      const network = {
        neurons: g.network.neurons,
        sets: g.network.sets,
      } as unknown as Network;
      const file = parseInputFile(readFileSync(join(dir, g.input), "utf8"), g.input);
      const bytes: Record<string, Uint8Array> = {};
      for (const d of file.data ?? []) bytes[d.file] = new Uint8Array(readFileSync(join(dir, d.file)));
      const { file: expanded, trials } = expandTrials(file, 1);
      const sources = engineSources(expanded, network, loadData(expanded, bytes).sets);
      same(JSON.parse(JSON.stringify(sources)), g.sources, "sources");
      same(JSON.parse(JSON.stringify(trials)), g.trials.map((t: Record<string, unknown>) => t), "trials");
    });
  }
});
