// After git changed files on disk: the open project is read again, if it's among them.

import { toast } from "sonner";
import { errorText, touches } from "./git";
import { reloadProject } from "./openProject";
import { useProject } from "./store";
import { baseName, topicOf } from "./topic";

/** The open project's folder name, if these files or folders of the topic (null: any of them) are in it. */
export function openProjectAmong(folder: string | null, topic: string, paths: string[] | null): string | null {
  if (topicOf(folder, [topic]) === null) return null;
  const open = baseName(folder!);
  return paths === null || touches(paths, open) ? open : null;
}

export async function filesChanged(topic: string, paths: string[] | null): Promise<void> {
  const open = openProjectAmong(useProject.getState().folder, topic, paths);
  if (open === null) return;
  try {
    await reloadProject();
  } catch (e) {
    toast.error(`${open} couldn't be read again, so the app still has it as it was`, { description: errorText(e), duration: 10_000 });
  }
}
