// Fetching, pulling and pushing the chosen topic, one at a time.

import { toast } from "sonner";
import { create } from "zustand";
import type { GitAction } from "./components/GitAction";
import { filesChanged, openProjectAmong } from "./diskChange";
import { errorText, followsItself, git, type GitStatus } from "./git";
import { gitViewChanged, refreshGit } from "./gitStore";
import { projectHasEdits } from "./saveProject";
import { useProject } from "./store";

export type SyncKind = "fetch" | "pull" | "push";
export const useSync = create<{ busy: SyncKind | null }>()(() => ({ busy: null }));

const commits = (n: number) => `${n} ${n === 1 ? "commit" : "commits"}`;

async function pulled(topic: string, branch: string): Promise<string | { warning: string }> {
  const merged = await git.pull(topic);
  if (merged.kind === "conflicts") {
    gitViewChanged({ tab: "changes" });
    return { warning: `Your commits and the remote's changed the same places in ${merged.paths.length === 1 ? "a file" : `${merged.paths.length} files`}: settle them to finish` };
  }
  return merged.kind === "done" ? `Pulled into ${branch}` : `${branch} is up to date`;
}

async function perform(topic: string, kind: SyncKind, status: GitStatus): Promise<string | { warning: string }> {
  const branch = status.branch ?? "";
  if (kind === "pull") return pulled(topic, branch);
  if (kind === "push") {
    await git.push(topic);
    return `Pushed ${branch}`;
  }
  await git.fetch(topic);
  await refreshGit();
  const { upstream } = await git.status(topic);
  return upstream?.behind ? `The remote has ${commits(upstream.behind)} to pull` : "Nothing new on the remote";
}

/** Does it, or asks first: a pull when the open project has unsaved edits, and the first push of a branch. */
export async function sync(topic: string, kind: SyncKind, status: GitStatus): Promise<void> {
  if (useSync.getState().busy !== null) return;
  const action = asking(topic, kind, status);
  if (action) return gitViewChanged({ action });
  useSync.setState({ busy: kind });
  try {
    const said = await perform(topic, kind, status);
    if (typeof said === "string") toast.success(said);
    else toast.warning(said.warning, { duration: 10_000 });
    if (kind === "pull") await filesChanged(topic, null);
  } catch (e) {
    toast.error({ fetch: "Not fetched", pull: "Not pulled", push: "Not pushed" }[kind], { description: errorText(e), duration: 15_000 });
  }
  useSync.setState({ busy: null });
  await refreshGit();
}

function asking(topic: string, kind: SyncKind, status: GitStatus): GitAction | null {
  if (kind === "push" && !followsItself(status)) {
    return {
      title: `Push ${status.branch} to the remote?`,
      about: `As far as is known here, it isn't there yet. Its commits, with everything in them, go to ${status.remote?.url}, where whoever can see that repository can read them.`,
      ...(topic.replace(/[\\/]+$/, "") === status.root ? {} : { note: `The repository holds more than this topic, and all of it goes: ${status.root}` }),
      button: "Push",
      paths: [],
      run: () => perform(topic, "push", status),
    };
  }
  if (kind === "pull" && openProjectAmong(useProject.getState().folder, topic, null) !== null && projectHasEdits()) {
    return {
      title: `Pull into ${status.branch}?`,
      about: "The remote's commits are merged in, so files may change.",
      button: "Pull",
      paths: null,
      run: () => perform(topic, "pull", status),
    };
  }
  return null;
}
