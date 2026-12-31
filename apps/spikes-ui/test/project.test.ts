import { existsSync, readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { parseInputFile } from "../src/inputFile";
import { DEFAULT_MOMENTS } from "../src/moments";
import { MIGRATED_INPUTS, newProject, parseProject, ProjectError, serializeProject } from "../src/project";

describe("project.toml", () => {
  it("round-trips, with its input files and the selected one", () => {
    const p = {
      ...newProject("ring"),
      run: { seed: 7, shards: 4, timeStepMs: null, speed: null, autoSlowdown: false, saveEveryMin: null, durationS: 30 },
      inputs: ["baseline.inputs.toml", "touch.inputs.toml"],
      selectedInputs: "touch.inputs.toml",
    };
    const text = serializeProject(p);
    expect(text).toContain('selected_inputs = "touch.inputs.toml"');
    expect(parseProject(text)).toEqual({ project: p, migrated: null });
  });

  it("has auto slowdown off unless it says so, and writes it only when on", () => {
    expect(parseProject('network = "a.boo"').project.run.autoSlowdown).toBe(false);
    const p = newProject("ring");
    expect(serializeProject(p)).not.toContain("auto_slowdown");
    const on = { ...p, run: { ...p.run, autoSlowdown: true } };
    expect(serializeProject(on)).toContain("auto_slowdown = true");
    expect(parseProject(serializeProject(on)).project).toEqual(on);
  });

  it("has runs save themselves only when it says how often", () => {
    const p = newProject("ring");
    expect(p.run.saveEveryMin).toBe(null);
    expect(serializeProject(p)).not.toContain("save_every_min");
    const set = { ...p, run: { ...p.run, saveEveryMin: 2.5 } };
    expect(serializeProject(set)).toContain("save_every_min = 2.5");
    expect(parseProject(serializeProject(set)).project).toEqual(set);
    expect(() => parseProject("[run]\nsave_every_min = 0")).toThrow("run.save_every_min isn't valid (0)");
  });

  it("leaves the time step to the network file unless it says so", () => {
    expect(parseProject('network = "a.boo"').project.run.timeStepMs).toBe(null);
    const p = newProject("ring");
    expect(serializeProject(p)).not.toContain("time_step_ms");
    for (const timeStepMs of [0, 0.1]) {
      const set = { ...p, run: { ...p.run, timeStepMs } };
      expect(serializeProject(set)).toContain(`time_step_ms = ${timeStepMs}`);
      expect(parseProject(serializeProject(set)).project).toEqual(set);
    }
    expect(() => parseProject("[run]\ntime_step_ms = 5")).toThrow("run.time_step_ms isn't valid (5)");
  });

  it("saves no bursts unless it says so, and has what it doesn't say as usual", () => {
    const p = newProject("ring");
    expect(p.run.moments).toBeUndefined();
    expect(serializeProject(p)).not.toContain("moments");
    for (const population of [null, "*", "exc"]) {
      const on = { ...p, run: { ...p.run, moments: { on: true, aboveHz: 12.5, population, beforeS: 0, afterS: 3 } } };
      expect(parseProject(serializeProject(on)).project).toEqual(on);
    }
    expect(parseProject('network = "a.boo"\n[run.moments]\non = true\nabove_hz = 20').project.run.moments).toEqual({ ...DEFAULT_MOMENTS, on: true, aboveHz: 20 });
    expect(() => parseProject('network = "a.boo"\n[run.moments]\nabove_hz = 0')).toThrow(ProjectError);
    expect(() => parseProject('network = "a.boo"\n[run.moments]\nafter_s = "2"')).toThrow("run.moments.after_s isn't valid");
  });

  it("round-trips several networks, whichever is in use", () => {
    const p = { ...newProject("thoughts"), network: "b.boo", networks: ["a.boo", "variants/c.boo", "b.boo"], selectedNetwork: "b.boo" };
    const text = serializeProject(p);
    expect(text).not.toMatch(/^network =/m);
    expect(parseProject(text).project).toEqual(p);
    // Using another network doesn't change what's written.
    expect(serializeProject({ ...p, network: "a.boo" })).toBe(text);
  });

  it("starts with the first network, and reads a list of one as a single network", () => {
    expect(parseProject('networks = ["a.boo", "b.boo"]').project).toMatchObject({ network: "a.boo", selectedNetwork: "a.boo" });
    const one = parseProject('networks = ["a.boo"]').project;
    expect(one.network).toBe("a.boo");
    expect(one.networks).toBeUndefined();
    expect(serializeProject(one)).toMatch(/^network = "a.boo"/m);
  });

  it("rejects networks that don't make sense, saying which key", () => {
    expect(() => parseProject('network = "a.boo"\nnetworks = ["a.boo"]')).toThrow(/network or networks, not both/);
    expect(() => parseProject("networks = []")).toThrow(/networks must be a list/);
    expect(() => parseProject('networks = "a.boo"')).toThrow(/networks must be a list/);
    expect(() => parseProject('networks = ["../a.boo"]')).toThrow(/inside the project folder/);
    expect(() => parseProject('networks = ["a.boo", "a.boo"]')).toThrow(/'a.boo' twice/);
    expect(() => parseProject('networks = ["a.boo"]\nselected_network = "b.boo"')).toThrow(/selected_network 'b.boo'/);
    expect(() => parseProject('selected_network = "b.boo"')).toThrow(/needs a networks list/);
  });

  it("fills in defaults", () => {
    expect(parseProject('name = "x"').project).toEqual({ ...newProject("x"), inputs: [], selectedInputs: null });
  });

  it("turns a [background] table into a selected input file with a Poisson source", () => {
    const { project, migrated } = parseProject('name = "old"\n[background]\nrate_hz = 5\nmv = 12\nneurons = "^AS"\nmatch = "regex"');
    expect(project.inputs).toEqual([MIGRATED_INPUTS]);
    expect(project.selectedInputs).toBe(MIGRATED_INPUTS);
    expect(migrated?.sources).toEqual([
      { name: "background", kind: "poisson", targets: { regex: "^AS" }, start: 0, duration: null, enabled: true, hz: 5, mv: 12 },
    ]);
    expect(parseProject('[background]\nrate_hz = 5\nmv = 12\nneurons = "in-"').migrated?.sources[0]?.targets).toEqual({ prefix: "in-" });
  });

  it("needn't say how many shards: then it's up to the machine", () => {
    const p = parseProject('network = "ring.boo"').project;
    expect(p.run.shards).toBeNull();
    expect(serializeProject(p)).not.toContain("shards");
    expect(parseProject(serializeProject({ ...p, run: { ...p.run, shards: 2 } })).project.run.shards).toBe(2);
  });

  it("rejects bad values and files outside the project", () => {
    expect(() => parseProject("[run]\nshards = 0")).toThrow(ProjectError);
    expect(() => parseProject("[run]\nspeed = -1")).toThrow(ProjectError);
    expect(() => parseProject('network = "../../etc/passwd"')).toThrow(ProjectError);
    expect(() => parseProject('inputs = ["../x.inputs.toml"]')).toThrow(ProjectError);
    expect(() => parseProject('inputs = ["a.inputs.toml"]\nselected_inputs = "b.inputs.toml"')).toThrow(ProjectError);
    expect(() => parseProject('[background]\nrate_hz = 5\nmv = 12\nmatch = "glob"')).toThrow(ProjectError);
    expect(() => parseProject("not toml = = =")).toThrow(ProjectError);
  });
});

describe("the sample projects (test-data/samples)", () => {
  const root = new URL("../../../test-data/samples/", import.meta.url);
  const dirs = readdirSync(root).filter((t) => t !== "README.md").flatMap((t) => readdirSync(new URL(`${t}/`, root)).map((p) => `${t}/${p}`));
  for (const dir of dirs) {
    it(`${dir} reads, with its input files`, () => {
      const folder = new URL(`${dir}/`, root);
      if (!existsSync(new URL("project.toml", folder))) return;
      const { project, migrated } = parseProject(readFileSync(new URL("project.toml", folder), "utf8"));
      expect(migrated).toBeNull();
      for (const network of project.networks ?? [project.network]) expect(existsSync(new URL(network, folder))).toBe(true);
      for (const name of project.inputs) parseInputFile(readFileSync(new URL(name, folder), "utf8"), name);
    });
  }
});
