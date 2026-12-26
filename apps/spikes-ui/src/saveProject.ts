// Saving the open project, shared by the Projects and Inputs pages.

import { pickFolder, writeProject } from "./files";
import { networkTextsNow, projectSaved, projectUnsaved, unsavedNetworks, useProject, useSession, writableProject } from "./store";

/** Whether the project (its settings, a network, or a listed input file) differs from what was saved or opened. */
export function useUnsaved(): boolean {
  const state = useProject();
  const description = useSession((s) => s.description);
  return unsavedNetworks(state, description).length > 0 || projectUnsaved(state);
}

/** The same, asked once. */
export function projectHasEdits(): boolean {
  const state = useProject.getState();
  return unsavedNetworks(state, useSession.getState().description).length > 0 || projectUnsaved(state);
}

/** Whether anything would be lost if the project made way for another. */
export function edited(): boolean {
  if (useProject.getState().folder !== null) return projectHasEdits();
  return useSession.getState().description.trim() !== ""; // (never saved: it counts once there's a network)
}

/** Writes the project into `dir`; returns where. In its own folder, only the networks that changed are written (the
 *  others may have been edited elsewhere since they were read). Input files outside the project aren't written. */
export async function saveProjectTo(dir: string): Promise<string> {
  const state = useProject.getState();
  const description = useSession.getState().description;
  const texts = networkTextsNow(state, description);
  const names = dir === state.folder ? unsavedNetworks(state, description) : Object.keys(texts);
  await writeProject(dir, writableProject(state), Object.fromEntries(names.map((n) => [n, texts[n]!])), state.inputFiles);
  projectSaved({ folder: dir, description });
  return dir;
}

/** Saves into the project's folder, asking for one if it has none yet; null if the choice was canceled. */
export async function saveProject(): Promise<string | null> {
  const dir = useProject.getState().folder ?? (await pickFolder("Choose a folder for the project"));
  return dir ? saveProjectTo(dir) : null;
}
