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
  /** The remote branch it goes with, as of the last fetch: commits only here (`ahead`), and only there (`behind`). */
  upstream: { name: string; ahead: number; behind: number } | null;
  remote: Remote | null;
  changes: Change[];
}

/** Where commits are shared. */
export interface Remote {
  name: string;
  url: string;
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

export interface Branch {
  name: string;
  current: boolean;
  /** Its last commit: when (seconds since 1970), and its first line. */
  time: number;
  subject: string;
  /** Its commits that the current branch doesn't have. */
  ahead: number;
  /** Only on the remote so far: switching to it makes it here too. */
  remote: boolean;
}

export type Merged = { kind: "upToDate" } | { kind: "done"; id: string } | { kind: "conflicts"; paths: string[] };

/** A file in conflict: before the branches parted, in the current branch, in the one being merged, and on disk (git's
 *  attempt, with marks). */
export interface Conflict {
  base: Content;
  mine: Content;
  theirs: Content;
  now: Content;
}
export type Resolution = { kind: "mine" | "theirs" } | { kind: "text"; text: string };

export const git = {
  check: () => invoke<GitCheck>("git_check"),
  plan: (topic: string, location: string) => invoke<GitPlan>("git_plan", { topic, location }),
  /** Uses the repository that's there, or creates one; its top folder. */
  setUp: (topic: string, location: string) => invoke<string>("git_set_up", { topic, location }),
  status: (topic: string) => invoke<GitStatus>("git_status", { topic }),
  versions: (topic: string, path: string) => invoke<Versions>("git_versions", { topic, path }),
  /** Commits these files as they are on disk; the commit's short id. */
  commit: (topic: string, paths: string[], message: string) => invoke<string>("git_commit", { topic, paths, message }),
  branches: (topic: string) => invoke<Branch[]>("git_branches", { topic }),
  /** Makes a branch from what's checked out, and switches to it. */
  createBranch: (topic: string, name: string) => invoke<void>("git_create_branch", { topic, name }),
  switch: (topic: string, branch: string) => invoke<void>("git_switch", { topic, branch }),
  /** `force`: also when it has commits that the current branch doesn't. */
  deleteBranch: (topic: string, branch: string, force: boolean) => invoke<void>("git_delete_branch", { topic, branch, force }),
  merge: (topic: string, branch: string) => invoke<Merged>("git_merge", { topic, branch }),
  conflict: (topic: string, path: string) => invoke<Conflict>("git_conflict", { topic, path }),
  resolve: (topic: string, path: string, how: Resolution) => invoke<void>("git_resolve", { topic, path, how }),
  finishMerge: (topic: string) => invoke<string>("git_finish_merge", { topic }),
  cancelMerge: (topic: string) => invoke<void>("git_cancel_merge", { topic }),
  remote: (topic: string) => invoke<Remote | null>("git_remote", { topic }),
  /** Whether the keychain has a token for an address. (The token itself never comes back.) */
  hasToken: (url: string) => invoke<boolean>("git_has_token", { url }),
  removeToken: (url: string) => invoke<void>("git_remove_token", { url }),
  /** Sets the topic's remote, and keeps `token` for it (null: whatever there is stays). `whole`: even if a repository
   *  that holds more than the topic has another. */
  setRemote: (topic: string, url: string, token: string | null, whole: boolean) => invoke<void>("git_set_remote", { topic, url, token, whole }),
  /** Fails, with why, when the address can't be read (with this token, or the one kept for it). */
  tryRemote: (folder: string, url: string, token: string | null) => invoke<void>("git_try_remote", { folder, url, token }),
  fetch: (topic: string) => invoke<void>("git_fetch", { topic }),
  pull: (topic: string) => invoke<Merged>("git_pull", { topic }),
  push: (topic: string) => invoke<void>("git_push", { topic }),
  clone: (url: string, folder: string, token: string | null) => invoke<void>("git_clone", { url, folder, token }),
  openRemote: (topic: string) => invoke<void>("git_open_remote", { topic }),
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

/** Whether a text still has git's marks around places in conflict. (Not by the ======= between them: it underlines a heading
 *  in Markdown.) */
export const hasMarks = (text: string): boolean => /^(<{7}|>{7})([ \r]|$)/m.test(text);

/** The editor's language for a file. */
export const languageOf = (path: string): string => (path.endsWith(".boo") ? "spikes" : "plaintext");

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

/** The top bar's words: "main · 3 changed", and with a remote (`shared`) "↑2 ↓1": commits to push, and to pull. */
export function statusLabel(s: GitStatus, shared = false): string {
  const counts = shared && s.upstream ? [s.upstream.ahead && `↑${s.upstream.ahead}`, s.upstream.behind && `↓${s.upstream.behind}`].filter(Boolean) : [];
  return [`${s.branch ?? "no branch"} · ${s.changes.length ? `${s.changes.length} changed` : "no changes"}`, ...counts].join(" ");
}

/** Whether the branch follows its own copy on the remote. (One made from "origin/main" in a terminal may follow that.) */
export const followsItself = (s: GitStatus): boolean => s.upstream !== null && s.remote !== null && s.upstream.name === `${s.remote.name}/${s.branch}`;

/** Whether the remote has every commit of the branch, on a branch of the same name. */
export const allPushed = (s: GitStatus): boolean => followsItself(s) && s.upstream!.ahead === 0;

/** Whether an address is one that a token is for (while it's empty, it may become one). */
export const usesToken = (url: string): boolean => url === "" || "https://".startsWith(url.slice(0, 8));

/** Whether an address has a page in the browser. */
export const hasWebPage = (url: string): boolean => /^(https|ssh):\/\/|^[^/]+@[^/]+:/.test(url);

/** The folder a repository is cloned into: the last part of its address. */
export const repositoryName = (url: string): string =>
  url
    .replace(/[\\/]+$/, "")
    .replace(/\.git$/, "")
    .split(/[\\/:]/)
    .pop() ?? "";

/** A file's size in words. */
export const sizeText = (bytes: number): string => (bytes < 1000 ? `${bytes} bytes` : bytes < 1e6 ? `${(bytes / 1e3).toFixed(1)} kB` : `${(bytes / 1e6).toFixed(1)} MB`);

export const errorText = (e: unknown): string => (e instanceof Error ? e.message : String(e));
