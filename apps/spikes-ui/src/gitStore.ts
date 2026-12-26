// The chosen topic's version control: which topics use git (remembered on this computer), and the state of the chosen
// one's repository, read again when files are saved, when the window gets the focus back, and after a commit.

import { useEffect } from "react";
import { create } from "zustand";
import type { GitAction } from "./components/GitAction";
import { errorText, git, type GitStatus } from "./git";
import { recall, rememberIn, useProject } from "./store";
import { inTauri } from "./tauriClient";
import { topicOf } from "./topic";
import { topicSelected, useTopics } from "./topicFiles";

/** A topic's version control. */
export type VersionControl = "local" | "remote" | "none";

/** Whether a choice keeps versions. */
export const usesGit = (choice: VersionControl | undefined): boolean => choice === "local" || choice === "remote";

const KEY = "spikes.versionControl";
export const useVersionControl = create<{ choices: Record<string, VersionControl> }>()(() => ({ choices: recall<Record<string, VersionControl>>(KEY, {}) }));
rememberIn(useVersionControl, KEY, (s) => s.choices);

export function versionControlChosen(topic: string, choice: VersionControl) {
  useVersionControl.setState((s) => ({ choices: { ...s.choices, [topic]: choice } }));
}

export interface GitState {
  /** The topic that this is about; null when the chosen topic doesn't use git. */
  topic: string | null;
  status: GitStatus | null;
  error: string | null;
}
export const useGit = create<GitState>()(() => ({ topic: null, status: null, error: null }));

/** The topic whose repository is shown: the one chosen on the Topics page, if it uses git. */
export function gitTopic(): string | null {
  const { selected } = useTopics.getState();
  return selected !== null && usesGit(useVersionControl.getState().choices[selected]) ? selected : null;
}

/** What the Git page shows, and what's being confirmed (from there, or the top bar's menu). */
export interface GitView {
  tab: "changes" | "history" | "branches";
  /** The file or project whose history is shown. */
  path: string | null;
  action: GitAction | null;
}
export const useGitView = create<GitView>()(() => ({ tab: "changes", path: null, action: null }));
export const gitViewChanged = (change: Partial<GitView>) => useGitView.setState(change);

let turn = 0;
/** Reads the repository's state again. */
export async function refreshGit(): Promise<void> {
  const mine = ++turn; // (only the latest read counts)
  const topic = gitTopic();
  if (topic !== useGit.getState().topic) {
    useGit.setState({ topic, status: null, error: null });
    gitViewChanged({ path: null, action: null }); // (they were about the topic before)
  }
  if (topic === null) return;
  let next: Partial<GitState>;
  try {
    next = { status: await git.status(topic), error: null };
  } catch (e) {
    next = { status: null, error: errorText(e) };
  }
  if (mine === turn) useGit.setState(next);
}

/** Keeps the state current while the app is open. */
export function useGitHost() {
  const selected = useTopics((s) => s.selected);
  const choices = useVersionControl((s) => s.choices);
  const folder = useProject((s) => s.folder);
  const savedProject = useProject((s) => s.savedProject);
  const savedNetworks = useProject((s) => s.savedNetworks);
  const savedInputs = useProject((s) => s.savedInputs);
  // The open project's topic is the one shown.
  useEffect(() => {
    const topic = topicOf(folder, useTopics.getState().folders);
    if (topic !== null) topicSelected(topic);
  }, [folder]);
  useEffect(() => {
    if (inTauri()) void refreshGit();
  }, [selected, choices, savedProject, savedNetworks, savedInputs]);
  useEffect(() => {
    if (!inTauri()) return;
    const again = () => void refreshGit();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, []);
}
