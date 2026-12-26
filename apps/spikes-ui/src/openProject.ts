// Putting a project read from its folder into the app: opening one, and reading the open one again after its files
// changed on disk.

import { inFolderPath, readProject, type ReadProject } from "./files";
import { forget, inputFileSaved, inputsSelected, newProjectStarted, projectOpened, setDescription, useProject } from "./store";

type Read = Extract<ReadProject, { kind: "project" }>;

/** Makes a project that was read from `folder` the open one. */
export async function projectLoaded(folder: string, read: Read): Promise<void> {
  const paths = await Promise.all(Object.keys(read.looseFiles).map(async (name) => [name, await inFolderPath(folder, name)] as const));
  const { project, description, inputFiles, dataFiles, looseFiles, viewTexts, networkTexts, networkErrors, saved } = read;
  projectOpened({ folder, project, description, inputFiles, dataFiles, looseFiles, viewTexts, networkTexts, networkErrors, saved });
  for (const [name, path] of paths) inputFileSaved(name, path);
  setDescription({ name: project.name, description });
}

/** Closes the open project (its unsaved edits are lost: ask first), leaving an empty one with no folder. */
export function projectClosed() {
  forget();
  newProjectStarted();
  setDescription({ name: "untitled", description: "" });
}

/**
 * Reads the open project again: its files changed on disk. The network and input file in use stay so, if they're still
 * there, and a running simulation goes on with what it was built from. Edits to the project's files are lost (ask
 * first); input files outside the project keep theirs.
 */
export async function reloadProject(): Promise<void> {
  const before = useProject.getState();
  const { folder } = before;
  if (folder === null) return;
  const { network, selectedInputs } = before.project;
  const read = await readProject(folder, network);
  if (read.kind !== "project") return; // (not with a network named)
  const text = read.networkTexts[network];
  await projectLoaded(folder, text === undefined ? read : { ...read, project: { ...read.project, network }, description: text });

  const inside = (path: string | undefined) => path === undefined || path.startsWith(`${folder}/`) || path.startsWith(`${folder}\\`);
  const edited = (name: string) => JSON.stringify(before.inputFiles[name]) !== before.savedFile[name];
  const kept = before.loose.filter((name) => !(name in read.inputFiles) && (edited(name) || !inside(before.inputPaths[name])));
  const pick = <T>(all: Record<string, T>) => Object.fromEntries(kept.filter((n) => n in all).map((n) => [n, all[n]!]));
  useProject.setState((s) => {
    const more = kept.filter((n) => !s.loose.includes(n));
    return {
      project: { ...s.project, inputs: [...s.project.inputs, ...more] },
      loose: [...s.loose, ...more],
      inputFiles: { ...s.inputFiles, ...pick(before.inputFiles) },
      savedFile: { ...s.savedFile, ...pick(before.savedFile) },
      inputPaths: { ...s.inputPaths, ...pick(before.inputPaths) },
    };
  });
  if (selectedInputs !== null && useProject.getState().loose.includes(selectedInputs)) inputsSelected(selectedInputs);
}
