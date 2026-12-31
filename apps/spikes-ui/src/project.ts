// A project: a folder with `project.toml`, the network description it names, and its input files.
//
//   name = "ring experiments"
//   network = "network.boo"
//   inputs = ["baseline.inputs.toml", "touch.inputs.toml"]   # input files (see inputFile.ts)
//   selected_inputs = "touch.inputs.toml"                    # the one runs use (optional: none)
//   docs = "docs/notes.md"                                   # the project's notes, Markdown (optional)
//
// Several networks, each of which works with all the input files, are listed instead of `network`:
//
//   networks = ["network.boo", "network-linked.boo"]
//   selected_network = "network.boo"                         # the usual one (optional: the first)
//
//   [[views]]            # chart layouts (see chartView.ts): the first whose network and inputs match (* matches any
//   network = "*"        # run of characters) sets up the Run page's charts
//   inputs = "three-assemblies.inputs.toml"
//   file = "views/assemblies.view.toml"
//
//   [run]
//   seed = 1
//   shards = 2                  (left out: one per fast core)
//   time_step_ms = 0.1   # neurons computed together in steps; 0: each signal at its exact time (omit: as the network says)
//   speed = 1.0          # simulated s per wall s; "max" for as fast as possible
//   auto_slowdown = true    # slow down when the run can't keep up (omit for off)
//   save_every_min = 10  # the run saves itself so often, in minutes of real time (omit for never)
//   duration_s = 10      # omit to run until stopped
//
// A project from before input files, with a `[background]` table (rate_hz, mv, neurons, match), is read as one with
// a `background.inputs.toml` holding a Poisson source, selected (saving writes it out).

import { docComment, extractDoc } from "./docComment";
import { parse, stringify } from "smol-toml";
import type { InputFile } from "./inputFile";
import { type MomentSettings, momentsFrom, momentsToml } from "./moments";

export interface RunSettings {
  seed: number;
  /** Worker threads; null: one per fast core of the engine's machine (see `mainShards`). */
  shards: number | null;
  /** Neurons are computed together in steps of this length, ms; 0: each signal at its exact time; null: as the network file
   *  says (`time_step`). */
  timeStepMs: number | null;
  /** Simulated seconds per wall second; null: as fast as possible. */
  speed: number | null;
  /** Slow down to what the machine can manage when the run can't keep up with its speed. */
  autoSlowdown: boolean;
  /** The run saves itself so often, in minutes of real time; null: it doesn't. */
  saveEveryMin: number | null;
  /** Seconds; null: until stopped. */
  durationS: number | null;
  /** Saving moments by themselves (absent: as `DEFAULT_MOMENTS`, off). */
  moments?: MomentSettings;
}

export interface Project {
  name: string;
  /** Markdown from project.toml's `@doc` comments (absent: none). */
  doc?: string;
  /** The project's notes: a Markdown page in the project folder (the others in its folder are read too), e.g. `docs/notes.md`. */
  docs?: string;
  /** The file of the network in use, relative to the project folder (one of `networks`, when there are several). */
  network: string;
  /** The project's networks, in order, when it has more than one. Each works with every input file. */
  networks?: string[];
  /** With `networks`: the usual one, as project.toml says (using another doesn't change it). */
  selectedNetwork?: string;
  run: RunSettings;
  /** Input files, relative to the project folder. */
  inputs: string[];
  /** The input file runs use, if any (one of `inputs`). */
  selectedInputs: string | null;
  /** Chart layouts for (network, input file) pairs, in order: the first match applies (see `viewFor`). Absent: none. */
  views?: ViewMapping[];
}

/** A chart layout for the (network, input file) pairs its patterns match (`*`: any run of characters). */
export interface ViewMapping {
  network: string;
  inputs: string;
  /** The layout's file (a `.view.toml`), relative to the project folder. */
  file: string;
}

/** A file-name pattern, `*` matching any run of characters (and nothing else special). */
export function globMatches(pattern: string, name: string): boolean {
  const escape = (part: string) => part.replace(/[.+?^$|()[\]{}\\]/g, (c) => "\\" + c);
  return new RegExp("^" + pattern.split("*").map(escape).join(".*") + "$").test(name);
}

/** The layout file for this network and input file: the first of the project's views that matches; null if none. */
export function viewFor(project: Pick<Project, "views">, network: string, inputs: string | null): string | null {
  return project.views?.find((v) => globMatches(v.network, network) && globMatches(v.inputs, inputs ?? ""))?.file ?? null;
}

/** A network's name as shown: its file, without `.boo`. */
export const networkLabel = (file: string): string => file.replace(/\.boo$/i, "");

export const DEFAULT_RUN: RunSettings = { seed: 1, shards: null, timeStepMs: null, speed: 1, autoSlowdown: false, saveEveryMin: null, durationS: null };

/** How often runs save themselves, in minutes, when that's switched on, and at the most. */
export const SAVE_EVERY_MIN = 10;
export const LEAST_SAVE_EVERY_MIN = 0.1;

/** A new project's input file. */
export const DEFAULT_INPUTS = "inputs.inputs.toml";

export const newProject = (name: string): Project => ({
  name,
  network: "network.boo",
  run: { ...DEFAULT_RUN },
  inputs: [DEFAULT_INPUTS],
  selectedInputs: DEFAULT_INPUTS,
});

export class ProjectError extends Error {}

const number = (value: unknown, what: string, check: (n: number) => boolean): number => {
  if (typeof value !== "number" || !check(value)) throw new ProjectError(`project.toml: ${what} isn't valid (${String(value)})`);
  return value;
};

/** A file name inside the project folder. */
const inFolder = (file: string, what: string): string => {
  if (file.includes("..") || file.startsWith("/") || file.includes("\\")) throw new ProjectError(`project.toml: ${what} must be inside the project folder`);
  return file;
};

/** The input file made from a `[background]` table. */
export const MIGRATED_INPUTS = "background.inputs.toml";

/** What `project.toml` holds: the project, and (for a project from before input files) the input file made from
 *  its `[background]`. */
export interface ParsedProject {
  project: Project;
  migrated: InputFile | null;
}

/** The project's networks, and the one it starts with: `network`, or `networks` with `selected_network`. */
function parseNetworks(toml: Record<string, unknown>): { network: string; networks: string[] } {
  if (toml.networks === undefined) {
    if (toml.selected_network !== undefined) throw new ProjectError("project.toml: selected_network needs a networks list");
    const network = inFolder(typeof toml.network === "string" ? toml.network : "network.boo", "the network file");
    return { network, networks: [network] };
  }
  if (toml.network !== undefined) throw new ProjectError("project.toml: give network or networks, not both");
  if (!Array.isArray(toml.networks) || !toml.networks.length || !toml.networks.every((f) => typeof f === "string" && f)) {
    throw new ProjectError("project.toml: networks must be a list of file names, with at least one");
  }
  const networks = (toml.networks as string[]).map((f) => inFolder(f, "a network file"));
  const twice = networks.find((f, i) => networks.indexOf(f) !== i);
  if (twice !== undefined) throw new ProjectError(`project.toml: networks lists '${twice}' twice`);
  const selected = toml.selected_network ?? networks[0]!;
  if (typeof selected !== "string" || !networks.includes(selected)) {
    throw new ProjectError(`project.toml: selected_network '${String(selected)}' isn't one of networks`);
  }
  return { network: selected, networks };
}

/** Reads `project.toml`. */
export function parseProject(text: string): ParsedProject {
  let toml: Record<string, unknown>;
  try {
    toml = parse(text) as Record<string, unknown>;
  } catch (e) {
    throw new ProjectError(`project.toml: ${e instanceof Error ? e.message : String(e)}`);
  }
  const name = typeof toml.name === "string" ? toml.name : "untitled";
  const { network, networks } = parseNetworks(toml);
  const run = (toml.run ?? {}) as Record<string, unknown>;
  const speed = run.speed === undefined ? DEFAULT_RUN.speed : run.speed === "max" ? null : number(run.speed, "run.speed", (n) => n > 0);
  let inputs: string[] = [];
  if (toml.inputs !== undefined) {
    if (!Array.isArray(toml.inputs) || !toml.inputs.every((f) => typeof f === "string")) {
      throw new ProjectError("project.toml: inputs must be a list of file names");
    }
    inputs = (toml.inputs as string[]).map((f) => inFolder(f, "an input file"));
  }
  let selectedInputs: string | null = typeof toml.selected_inputs === "string" ? toml.selected_inputs : null;
  if (selectedInputs !== null && !inputs.includes(selectedInputs)) {
    throw new ProjectError(`project.toml: selected_inputs '${selectedInputs}' isn't one of inputs`);
  }
  let views: ViewMapping[] = [];
  if (toml.views !== undefined) {
    if (!Array.isArray(toml.views)) throw new ProjectError("project.toml: views must be a list of [[views]] tables");
    views = toml.views.map((v: Record<string, unknown>, i: number) => {
      const field = (key: string, fallback?: string): string => {
        const value = v[key] ?? fallback;
        if (typeof value !== "string" || !value) throw new ProjectError(`project.toml: views[${i + 1}].${key} must be ${key === "file" ? "a file name" : "a file name or pattern"}`);
        return value;
      };
      return { network: field("network", "*"), inputs: field("inputs", "*"), file: inFolder(field("file"), `views[${i + 1}].file`) };
    });
  }
  let migrated: InputFile | null = null;
  const background = toml.background as Record<string, unknown> | undefined;
  if (background) {
    const pattern = typeof background.neurons === "string" ? background.neurons : "";
    if (background.match !== undefined && background.match !== "prefix" && background.match !== "regex") {
      throw new ProjectError(`project.toml: background.match must be "prefix" or "regex" (got ${String(background.match)})`);
    }
    migrated = {
      description: "Background input (from project.toml's [background])",
      sources: [
        {
          name: "background",
          kind: "poisson",
          targets: background.match === "regex" ? { regex: pattern } : { prefix: pattern },
          start: 0,
          duration: null,
          enabled: true,
          hz: number(background.rate_hz, "background.rate_hz", (n) => n > 0),
          mv: number(background.mv, "background.mv", Number.isFinite),
        },
      ],
    };
    if (!inputs.includes(MIGRATED_INPUTS)) inputs = [...inputs, MIGRATED_INPUTS];
    selectedInputs = MIGRATED_INPUTS;
  }
  return {
    project: {
      name,
      ...(extractDoc(text) ? { doc: extractDoc(text)! } : {}),
      ...(typeof toml.docs === "string" && toml.docs.trim() ? { docs: inFolder(toml.docs, "the notes file") } : {}),
      network,
      ...(networks.length > 1 ? { networks, selectedNetwork: network } : {}),
      run: {
        seed: run.seed === undefined ? DEFAULT_RUN.seed : number(run.seed, "run.seed", Number.isInteger),
        shards: run.shards === undefined ? DEFAULT_RUN.shards : number(run.shards, "run.shards", (n) => Number.isInteger(n) && n >= 1),
        timeStepMs: run.time_step_ms === undefined ? null : number(run.time_step_ms, "run.time_step_ms", (n) => n === 0 || (n >= 0.02 && n <= 1)),
        speed,
        autoSlowdown: run.auto_slowdown === true,
        saveEveryMin: run.save_every_min === undefined ? null : number(run.save_every_min, "run.save_every_min", (n) => n >= LEAST_SAVE_EVERY_MIN),
        durationS: run.duration_s === undefined ? null : number(run.duration_s, "run.duration_s", (n) => n > 0),
        ...(run.moments === undefined ? {} : { moments: momentsFrom(run.moments, number) }),
      },
      inputs,
      selectedInputs,
      ...(views.length ? { views } : {}),
    },
    migrated,
  };
}

/** Writes `project.toml`. */
export function serializeProject(p: Project): string {
  const run: Record<string, unknown> = { seed: p.run.seed, ...(p.run.shards === null ? {} : { shards: p.run.shards }), speed: p.run.speed ?? "max" };
  if (p.run.timeStepMs !== null) run.time_step_ms = p.run.timeStepMs;
  if (p.run.autoSlowdown) run.auto_slowdown = true;
  if (p.run.saveEveryMin !== null) run.save_every_min = p.run.saveEveryMin;
  if (p.run.durationS !== null) run.duration_s = p.run.durationS;
  if (p.run.moments) run.moments = momentsToml(p.run.moments);
  const toml: Record<string, unknown> = { name: p.name };
  if (p.networks && p.networks.length > 1) {
    toml.networks = p.networks;
    toml.selected_network = p.selectedNetwork ?? p.networks[0]!;
  } else toml.network = p.network;
  if (p.docs) toml.docs = p.docs;
  if (p.inputs.length) toml.inputs = p.inputs;
  if (p.selectedInputs !== null) toml.selected_inputs = p.selectedInputs;
  toml.run = run;
  if (p.views?.length) toml.views = p.views.map((v) => ({ network: v.network, inputs: v.inputs, file: v.file }));
  return docComment(p.doc) + stringify(toml) + "\n";
}
