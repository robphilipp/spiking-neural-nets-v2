// Version control for a topic (desktop app only): the operations the app's Rust side offers (crates/spikes-git), and how
// the Git page groups files. Paths are from the topic's folder.

import { invoke } from "@tauri-apps/api/core";

/** Whether git is installed, and recent enough. */
export type GitCheck = { kind: "ready"; version: string } | { kind: "old"; version: string } | { kind: "missing" };

/** Where a topic's repository is ("uses"), or would be ("creates"). */
export type GitPlan = { kind: "uses" | "creates" | "ignored"; root: string } | { kind: "outside" };

export type ChangeKind = "added" | "modified" | "deleted" | "conflicted" | "repository";
export interface Change {
  path: string;
  kind: ChangeKind;
}

export interface GitStatus {
  /** The repository's top folder. */
  root: string;
  /** Null: a commit is checked out, not a branch. */
  branch: string | null;
  hasCommits: boolean;
  /** "merge", "rebase", …: half done, so nothing can be committed. */
  busy: string | null;
  /** Who commits are by; null when git doesn't know. */
  identity: { name: string; email: string } | null;
  changes: Change[];
}

export type Content = { kind: "missing" } | { kind: "text"; text: string } | { kind: "image"; mime: string; base64: string } | { kind: "binary" | "large"; size: number };
export interface Versions {
  /** In the last commit, and on disk. */
  old: Content;
  new: Content;
}

export interface Commit {
  id: string;
  /** The id's first characters. */
  short: string;
  author: string;
  /** Seconds since 1970. */
  time: number;
  merge: boolean;
  message: string;
}
export interface Log {
  /** Newest first. */
  commits: Commit[];
  /** Whether there are older ones. */
  more: boolean;
}

export const git = {
  check: () => invoke<GitCheck>("git_check"),
  plan: (topic: string, location: string) => invoke<GitPlan>("git_plan", { topic, location }),
  /** Uses the repository that's there, or creates one; its top folder. */
  setUp: (topic: string, location: string) => invoke<string>("git_set_up", { topic, location }),
  status: (topic: string) => invoke<GitStatus>("git_status", { topic }),
  versions: (topic: string, path: string) => invoke<Versions>("git_versions", { topic, path }),
  /** Commits these files as they are on disk; the commit's short id. */
  commit: (topic: string, paths: string[], message: string) => invoke<string>("git_commit", { topic, paths, message }),
  branches: (topic: string) => invoke<string[]>("git_branches", { topic }),
  /** The commits that changed the topic (or just `path`, a file or folder of it), on a branch (null: what's checked out). */
  log: (topic: string, filter: { branch: string | null; path: string | null; skip: number; limit: number }) => invoke<Log>("git_log", { topic, ...filter }),
  commitChanges: (topic: string, id: string) => invoke<Change[]>("git_commit_changes", { topic, id }),
  /** A file before a commit, and after it. */
  commitVersions: (topic: string, id: string, path: string) => invoke<Versions>("git_commit_versions", { topic, id, path }),
  /** Puts files back as in the last commit; new ones are deleted. */
  discard: (topic: string, paths: string[]) => invoke<void>("git_discard", { topic, paths }),
  /** Brings a file or folder back as it was in (or just before) a commit, uncommitted. */
  restore: (topic: string, path: string, id: string, before: boolean, overwrite: boolean) => invoke<void>("git_restore", { topic, path, id, before, overwrite }),
  /** Undoes a commit with a new one; its short id. */
  revert: (topic: string, id: string) => invoke<string>("git_revert", { topic, id }),
  setIdentity: (topic: string, name: string, email: string) => invoke<void>("git_set_identity", { topic, name, email }),
};

/** Whether a change can be committed from the Git page. */
export const committable = (c: Change): boolean => c.kind !== "conflicted" && c.kind !== "repository";

/** Whether any of these files or folders is `path`, in it, or around it. */
export const touches = (paths: string[], path: string): boolean => paths.some((p) => p === path || p.startsWith(`${path}/`) || path.startsWith(`${p}/`));

export interface ChangeGroup {
  /** The project's folder; null: the topic's own files. */
  project: string | null;
  changes: Change[];
}

/** The changes by project: the topic's own files first, then its projects in the order it shows them. A deleted project
 *  isn't among `projects` any more, so any other folder but docs counts as one too, after them. */
export function groupChanges(changes: Change[], projects: string[]): ChangeGroup[] {
  const groups = new Map<string | null, Change[]>([[null, []], ...projects.map((p) => [p, []] as [string, Change[]])]);
  for (const c of changes) {
    const folder = c.kind === "repository" || c.path.includes("/") ? c.path.split("/")[0]! : null;
    const project = folder === "docs" || folder?.startsWith(".") ? null : folder;
    groups.set(project, [...(groups.get(project) ?? []), c]);
  }
  return [...groups].filter(([, list]) => list.length > 0).map(([project, list]) => ({ project, changes: list }));
}

/** The top bar's words: "main · 3 changed". */
export const statusLabel = (s: GitStatus): string => `${s.branch ?? "no branch"} · ${s.changes.length ? `${s.changes.length} changed` : "no changes"}`;

/** A file's size in words. */
export const sizeText = (bytes: number): string => (bytes < 1000 ? `${bytes} bytes` : bytes < 1e6 ? `${(bytes / 1e3).toFixed(1)} kB` : `${(bytes / 1e6).toFixed(1)} MB`);

export const errorText = (e: unknown): string => (e instanceof Error ? e.message : String(e));
