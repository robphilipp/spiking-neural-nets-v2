// A topic: a folder of related projects, with a topic.toml, notes of its own, and a subfolder per project:
//
//   # @doc[start]
//   # What happens to waves going round a ring?
//   # @doc[end]
//
//   name = "Rings"
//   docs = "docs/notes.md"                  # the topic's notes page
//   projects = ["ring", "ring-jitter"]      # the order they're shown in
//
// Any subfolder with a project in it belongs to the topic, listed or not: `projects` only sets the order.

import { parse, stringify } from "smol-toml";
import { docComment, extractDoc } from "./docComment";

export const TOPIC_FILE = "topic.toml";
/** A new topic's notes page. */
export const TOPIC_NOTES = "docs/notes.md";

export interface Topic {
  name: string;
  /** Markdown from topic.toml's `@doc` comments (absent: none). */
  doc?: string;
  /** The topic's notes: a Markdown page in its folder. */
  docs?: string;
  /** Project folders, in the order shown. */
  projects: string[];
}

export class TopicError extends Error {}

/** Whether a name can be a folder directly inside another. */
const isFolderName = (name: string) => name !== "" && !name.startsWith(".") && !/[\\/]/.test(name);

/** Reads `topic.toml`. */
export function parseTopic(text: string): Topic {
  let toml: Record<string, unknown>;
  try {
    toml = parse(text) as Record<string, unknown>;
  } catch (e) {
    throw new TopicError(`${TOPIC_FILE}: ${e instanceof Error ? e.message : String(e)}`);
  }
  if (typeof toml.name !== "string" || !toml.name.trim()) throw new TopicError(`${TOPIC_FILE}: the topic needs a name`);
  const projects = toml.projects ?? [];
  if (!Array.isArray(projects) || !projects.every((p): p is string => typeof p === "string" && isFolderName(p))) {
    throw new TopicError(`${TOPIC_FILE}: projects must be a list of folder names in the topic's folder`);
  }
  if (toml.docs !== undefined && (typeof toml.docs !== "string" || toml.docs.includes("..") || /^[\\/]|\\/.test(toml.docs))) {
    throw new TopicError(`${TOPIC_FILE}: docs must be a page inside the topic's folder`);
  }
  const doc = extractDoc(text);
  return { name: toml.name, ...(doc ? { doc } : {}), ...(toml.docs ? { docs: toml.docs as string } : {}), projects: [...new Set(projects)] };
}

/** Writes `topic.toml`. */
export function serializeTopic(t: Topic): string {
  const toml: Record<string, unknown> = { name: t.name };
  if (t.docs) toml.docs = t.docs;
  if (t.projects.length) toml.projects = t.projects;
  return docComment(t.doc) + stringify(toml) + "\n";
}

/** The topic's projects as shown: those listed, in order, then the other folders found, by name. A listed one that
 *  isn't there is `missing`. */
export function orderProjects(listed: string[], found: string[]): Array<{ name: string; missing: boolean }> {
  const there = new Set(found);
  const rest = found.filter((f) => !listed.includes(f)).sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
  return [...listed, ...rest].map((name) => ({ name, missing: !there.has(name) }));
}

/** A folder name for a topic or project called `name` ("My rings!" → "my-rings"); empty when nothing is left of it. */
export const folderNameFor = (name: string): string =>
  name
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, "-")
    .replace(/^-+|-+$/g, "");

const trimmed = (path: string) => path.replace(/[\\/]+$/, "");

/** The last part of a path. */
export const baseName = (path: string): string => trimmed(path).split(/[\\/]/).pop() ?? path;

/** The folder a path is in. */
export const parentOf = (path: string): string => trimmed(path).replace(/[\\/][^\\/]*$/, "");

/** The topic (one of these folders) that a project folder belongs to: the one it's directly in; null if none. */
export const topicOf = (project: string | null, topics: string[]): string | null =>
  project === null ? null : (topics.find((t) => trimmed(t) === parentOf(project)) ?? null);
