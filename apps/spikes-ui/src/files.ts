// Project folders on disk (desktop app only: a web page can't open folders).

import { extractDoc } from "./docComment";
import { join } from "@tauri-apps/api/path";
import { open, save } from "@tauri-apps/plugin-dialog";
import { exists, mkdir, readDir, readFile, readTextFile, rename, writeTextFile } from "@tauri-apps/plugin-fs";
import { emptyInputFile, type InputFile, parseInputFile, serializeInputFile } from "./inputFile";
import { MIGRATED_INPUTS, newProject, parseProject, type Project, ProjectError, serializeProject } from "./project";

export const PROJECT_FILE = "project.toml";

/** Asks for a folder (starting at `defaultPath`). Its subfolders are allowed too (`recursive`): a project has a docs
 *  folder, and perhaps more. */
export async function pickFolder(title: string, defaultPath?: string): Promise<string | null> {
  const folder = await open({ directory: true, multiple: false, recursive: true, title, ...(defaultPath ? { defaultPath } : {}) });
  return typeof folder === "string" ? folder : null;
}

/** A project folder, read. */
export type ReadProject =
  | {
      kind: "project";
      project: Project;
      /** The text of the network in use (`project.network`). */
      description: string;
      /** The text of each of the project's networks, by file name (those that could be read). */
      networkTexts: Record<string, string>;
      /** Networks the project lists that couldn't be read, with why. */
      networkErrors: Record<string, string>;
      /** Its input files, by name. */
      inputFiles: Record<string, InputFile>;
      /** Whether the folder has project.toml (without it, the project is made from the folder and its network). */
      /** The data files its input files refer to, by path in the folder (those that are there). */
      dataFiles: Record<string, Uint8Array>;
      /** Input files in the folder that the project doesn't list (read, so they can be added to it). */
      looseFiles: Record<string, InputFile>;
      /** Unlisted input files that couldn't be read, with why. */
      skipped: string[];
      /** The chart layouts project.toml's [[views]] name, as text, by file name (those that are there; one that isn't
       *  is reported when it's used). */
      viewTexts: Record<string, string>;
      saved: boolean;
    }
  /** No project.toml, and several network descriptions: which is the project's? */
  | { kind: "choose"; networks: string[] };

/** The network descriptions (`.boo`) in a folder, by name. */
async function networksIn(folder: string): Promise<string[]> {
  const entries = await readDir(folder);
  return entries
    .filter((e) => e.isFile && e.name.toLowerCase().endsWith(".boo"))
    .map((e) => e.name)
    .sort((a, b) => a.localeCompare(b));
}

/**
 * Reads a project folder: its settings (project.toml) and network description. A folder without project.toml (a
 * folder of .boo files, say) becomes a project named after the folder, with its network: the folder's one .boo file,
 * or `network` (asked for when there are several); with none, an empty network (Save writes both files).
 */
export async function readProject(folder: string, network?: string): Promise<ReadProject> {
  const file = await join(folder, PROJECT_FILE);
  if (await exists(file)) {
    const { project, migrated } = parseProject(await readTextFile(file));
    const networkTexts: Record<string, string> = {};
    const networkErrors: Record<string, string> = {};
    for (const name of project.networks ?? [project.network]) {
      try {
        const path = await inProject(folder, name);
        if (await exists(path)) networkTexts[name] = await readTextFile(path);
        else networkErrors[name] = `it isn't in ${folder}`;
      } catch (e) {
        networkErrors[name] = e instanceof Error ? e.message : String(e);
      }
    }
    // One that can't be read doesn't keep the others from being used.
    if (!(project.network in networkTexts)) {
      const other = project.networks?.find((n) => n in networkTexts);
      if (other === undefined) throw new ProjectError(`${PROJECT_FILE} names the network ${project.network}, but ${networkErrors[project.network]}`);
      project.network = other;
    }
    const inputFiles: Record<string, InputFile> = {};
    for (const name of project.inputs) {
      if (name === MIGRATED_INPUTS && migrated) {
        inputFiles[name] = migrated;
        continue;
      }
      const inputPath = await join(folder, name);
      if (!(await exists(inputPath))) throw new ProjectError(`${PROJECT_FILE} lists the input file ${name}, but it isn't in ${folder}`);
      inputFiles[name] = parseInputFile(await readTextFile(inputPath), name);
    }
    // Data files are read-only references; one that isn't there is left out (a source using it says so).
    const dataFiles: Record<string, Uint8Array> = {};
    for (const ref of Object.values(inputFiles).flatMap((f) => f.data ?? [])) {
      const dataPath = await join(folder, ref.file);
      if (!(ref.file in dataFiles) && (await exists(dataPath))) dataFiles[ref.file] = await readFile(dataPath);
    }
    const { looseFiles, skipped } = await unlistedInputs(folder, project.inputs);
    for (const ref of Object.values(looseFiles).flatMap((f) => f.data ?? [])) {
      const dataPath = await join(folder, ref.file);
      if (!(ref.file in dataFiles) && (await exists(dataPath))) dataFiles[ref.file] = await readFile(dataPath);
    }
    const viewTexts: Record<string, string> = {};
    for (const name of new Set((project.views ?? []).map((v) => v.file))) {
      const viewPath = await join(folder, name);
      if (await exists(viewPath)) viewTexts[name] = await readTextFile(viewPath);
    }
    // A project from before input files is unsaved until its background input is written out as one.
    return { kind: "project", project, description: networkTexts[project.network]!, networkTexts, networkErrors, inputFiles, dataFiles, looseFiles, skipped, viewTexts, saved: migrated === null };
  }
  const project = newProject(folder.split(/[\\/]/).pop() || "untitled");
  const networks = await networksIn(folder);
  if (network === undefined) {
    if (networks.length > 1) return { kind: "choose", networks };
    network = networks[0];
  }
  const inputFiles = Object.fromEntries(project.inputs.map((f) => [f, emptyInputFile()]));
  const { looseFiles, skipped } = await unlistedInputs(folder, project.inputs);
  if (network === undefined) return { kind: "project", project, description: "", networkTexts: {}, networkErrors: {}, inputFiles, dataFiles: {}, looseFiles, skipped, viewTexts: {}, saved: false };
  if (!networks.includes(network)) throw new ProjectError(`${network} isn't in ${folder}`);
  project.network = network;
  const description = await readTextFile(await join(folder, network));
  return { kind: "project", project, description, networkTexts: { [network]: description }, networkErrors: {}, inputFiles, dataFiles: {}, looseFiles, skipped, viewTexts: {}, saved: false };
}

/** What a project folder's project.toml says about its documentation: the `@doc` Markdown (shown in tooltips) and the
 *  notes page (`docs`, from the folder). Both null when there's none, or no project.toml. */
export async function readProjectInfo(folder: string): Promise<{ doc: string | null; docs: string | null }> {
  try {
    const file = await join(folder, PROJECT_FILE);
    if (!(await exists(file))) return { doc: null, docs: null };
    const text = await readTextFile(file);
    let docs: string | null = null;
    try {
      docs = parseProject(text).project.docs ?? null;
    } catch {
      // A project that doesn't read has no notes to offer.
    }
    return { doc: extractDoc(text), docs };
  } catch {
    return { doc: null, docs: null };
  }
}

/** The `@doc` Markdown of a project folder's project.toml; null when there's none (or no project.toml). */
export async function readProjectDoc(folder: string): Promise<string | null> {
  return (await readProjectInfo(folder)).doc;
}

const inProject = (folder: string, path: string) => join(folder, ...path.split("/"));

/** The Markdown pages of a project's notes: the folder of the `entry` page (a path from the project folder) and the
 *  folders under it, as paths from the project folder, with `/` separators. */
export async function listDocPages(folder: string, entry: string): Promise<string[]> {
  const root = entry.split("/").slice(0, -1).join("/");
  const found: string[] = [];
  const walk = async (dir: string, depth: number) => {
    let entries;
    try {
      entries = await readDir(await inProject(folder, dir));
    } catch {
      return;
    }
    for (const e of entries) {
      const path = dir === "" ? e.name : `${dir}/${e.name}`;
      if (e.isFile && /\.(md|markdown)$/i.test(e.name)) found.push(path);
      else if (e.isDirectory && depth < 3 && !e.name.startsWith(".")) await walk(path, depth + 1);
    }
  };
  await walk(root, 0);
  return found;
}

/** A page's Markdown (`path` from the project folder). */
export async function readDocText(folder: string, path: string): Promise<string> {
  return readTextFile(await inProject(folder, path));
}

/** A file of the project as bytes (an image in the notes). */
export async function readDocBytes(folder: string, path: string): Promise<Uint8Array> {
  return readFile(await inProject(folder, path));
}

/** The input files (`*.inputs.toml`) in a folder that `listed` doesn't have: read, or (those that can't be) skipped. */
async function unlistedInputs(folder: string, listed: string[]): Promise<{ looseFiles: Record<string, InputFile>; skipped: string[] }> {
  const looseFiles: Record<string, InputFile> = {};
  const skipped: string[] = [];
  for (const e of await readDir(folder)) {
    if (!e.isFile || !e.name.endsWith(".inputs.toml") || listed.includes(e.name)) continue;
    try {
      looseFiles[e.name] = parseInputFile(await readTextFile(await join(folder, e.name)), e.name);
    } catch (err) {
      skipped.push(`${e.name}: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
  return { looseFiles, skipped };
}

/** Asks where to save an input file (starting at `defaultPath`); null if cancelled. */
export async function pickSavePath(defaultPath: string): Promise<string | null> {
  return (await save({ title: "Save the input file", defaultPath, filters: [{ name: "Input file", extensions: ["toml"] }] })) ?? null;
}

/** Asks for an input file to open: its path and text. */
export async function pickInputFile(): Promise<{ path: string; text: string } | null> {
  const picked = await open({ directory: false, multiple: false, title: "Open an input file", filters: [{ name: "Input file", extensions: ["toml"] }] });
  return typeof picked === "string" ? { path: picked, text: await readTextFile(picked) } : null;
}

export async function writeTextAt(path: string, text: string): Promise<void> {
  await writeTextFile(path, text);
}

export const pathExists = (path: string): Promise<boolean> => exists(path);

/** Makes a folder (and its parents), if it isn't there. */
export async function makeFolder(path: string): Promise<void> {
  if (!(await exists(path))) await mkdir(path, { recursive: true });
}

export async function renameFileOnDisk(from: string, to: string): Promise<void> {
  await rename(from, to);
}

/** `name` inside `folder`. */
export const inFolderPath = (folder: string, name: string): Promise<string> => join(folder, name);

/** Writes project.toml alone (the network and input files are left as they are). */
export async function writeProjectFile(folder: string, project: Project): Promise<void> {
  await writeTextFile(await join(folder, PROJECT_FILE), serializeProject(project));
}

/** Writes a project's settings, the given networks (text by file name) and its input files into its folder (creating
 *  the folder if needed). */
export async function writeProject(
  folder: string,
  project: Project,
  networks: Record<string, string>,
  inputFiles: Record<string, InputFile> = {},
): Promise<void> {
  if (!(await exists(folder))) await mkdir(folder, { recursive: true });
  await writeTextFile(await join(folder, PROJECT_FILE), serializeProject(project));
  for (const [name, text] of Object.entries(networks)) {
    if (name.includes("/")) await makeFolder(await inProject(folder, name.replace(/\/[^/]*$/, "")));
    await writeTextFile(await inProject(folder, name), text);
  }
  for (const name of project.inputs) {
    await writeTextFile(await join(folder, name), serializeInputFile(inputFiles[name] ?? emptyInputFile()));
  }
}

/** Asks for a data file inside the project folder; its path relative to the folder, and its bytes. Throws a
 *  ProjectError for a file outside it. */
export async function pickDataFile(folder: string): Promise<{ path: string; bytes: Uint8Array } | null> {
  const picked = await open({ directory: false, multiple: false, defaultPath: folder, title: "Open a data file (CSV or WAV) from the project folder", filters: [{ name: "Data", extensions: ["csv", "tsv", "txt", "wav"] }] });
  if (typeof picked !== "string") return null;
  const root = folder.replace(/[\\/]+$/, "");
  if (!picked.startsWith(root + "/") && !picked.startsWith(root + "\\")) {
    throw new ProjectError(`${picked} isn't inside the project folder ${root}: copy it there first (data files are references into the folder)`);
  }
  return { path: picked.slice(root.length + 1).replace(/\\/g, "/"), bytes: await readFile(picked) };
}
