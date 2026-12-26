// Topic folders on disk (desktop app only), and the topics this computer knows.

import { join } from "@tauri-apps/api/path";
import { copyFile, exists, mkdir, readDir, readTextFile, writeTextFile } from "@tauri-apps/plugin-fs";
import { create } from "zustand";
import { PROJECT_FILE, readProjectInfo, writeProject } from "./files";
import { newProject } from "./project";
import { recall, rememberIn } from "./store";
import { baseName, orderProjects, parseTopic, serializeTopic, type Topic, TOPIC_FILE, TOPIC_NOTES, TopicError } from "./topic";

// ----- the topics opened on this computer -----

export interface TopicsState {
  /** Topic folders, in the order they were added. */
  folders: string[];
  /** The one whose projects are shown. */
  selected: string | null;
}

const TOPICS_KEY = "spikes.topics";
export const useTopics = create<TopicsState>()(() => ({ folders: [], selected: null, ...recall<Partial<TopicsState>>(TOPICS_KEY, {}) }));
rememberIn(useTopics, TOPICS_KEY, (s) => s);

/** Adds a topic (if it isn't there) and shows it. */
export function topicOpened(folder: string) {
  useTopics.setState((s) => ({ folders: s.folders.includes(folder) ? s.folders : [...s.folders, folder], selected: folder }));
}

export function topicSelected(folder: string) {
  useTopics.setState({ selected: folder });
}

/** Takes a topic off the list; its files stay. */
export function topicForgotten(folder: string) {
  useTopics.setState((s) => {
    const folders = s.folders.filter((f) => f !== folder);
    return { folders, selected: s.selected === folder ? (folders[0] ?? null) : s.selected };
  });
}

// ----- on disk -----

export interface TopicProject {
  /** Its folder's name, and full path. */
  name: string;
  folder: string;
  /** topic.toml lists it, but it isn't there. */
  missing: boolean;
  doc: string | null;
  docs: string | null;
}

export interface ReadTopic {
  topic: Topic;
  projects: TopicProject[];
}

/** Whether a folder has a topic.toml. */
export const isTopic = async (folder: string): Promise<boolean> => exists(await join(folder, TOPIC_FILE));

/** Whether a folder is a project: it has a project.toml, or a network. */
async function isProject(folder: string): Promise<boolean> {
  return (await readDir(folder)).some((e) => e.isFile && (e.name === PROJECT_FILE || e.name.toLowerCase().endsWith(".boo")));
}

/** The names of the project folders directly inside `folder`. */
export async function projectsIn(folder: string): Promise<string[]> {
  const dirs = (await readDir(folder)).filter((e) => e.isDirectory && !e.name.startsWith("."));
  const found = await Promise.all(dirs.map(async (e) => ((await isProject(await join(folder, e.name))) ? e.name : null)));
  return found.filter((n) => n !== null);
}

/** A topic's name, or its folder's when its topic.toml can't be read. */
export async function readTopicName(folder: string): Promise<string> {
  try {
    return parseTopic(await readTextFile(await join(folder, TOPIC_FILE))).name;
  } catch {
    return baseName(folder);
  }
}

export async function readTopic(folder: string): Promise<ReadTopic> {
  if (!(await isTopic(folder))) throw new TopicError(`${folder} has no ${TOPIC_FILE}`);
  const topic = parseTopic(await readTextFile(await join(folder, TOPIC_FILE)));
  const projects = await Promise.all(
    orderProjects(topic.projects, await projectsIn(folder)).map(async ({ name, missing }) => {
      const path = await join(folder, name);
      return { name, folder: path, missing, ...(missing ? { doc: null, docs: null } : await readProjectInfo(path)) };
    }),
  );
  return { topic, projects };
}

/** Makes `folder` a topic: its topic.toml, and a notes page to start from. Projects already in it become the topic's. */
export async function createTopic(folder: string, name: string, doc: string): Promise<void> {
  const file = await join(folder, TOPIC_FILE);
  if (await exists(file)) throw new TopicError(`${folder} is a topic already: open it instead`);
  const notes = await join(folder, ...TOPIC_NOTES.split("/"));
  await mkdir(await join(folder, "docs"), { recursive: true });
  if (!(await exists(notes))) await writeTextFile(notes, `# ${name}\n${doc.trim() ? `\n${doc.trim()}\n` : ""}`);
  // (topic.toml last: a folder that got only part of the way isn't a topic.)
  const projects = (await projectsIn(folder)).sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
  await writeTextFile(file, serializeTopic({ name, ...(doc.trim() ? { doc: doc.trim() } : {}), docs: TOPIC_NOTES, projects }));
}

/** Changes a topic's name and description. */
export async function updateTopic(folder: string, name: string, doc: string): Promise<void> {
  const file = await join(folder, TOPIC_FILE);
  const { doc: _doc, ...topic } = parseTopic(await readTextFile(file));
  await writeTextFile(file, serializeTopic({ ...topic, name, ...(doc.trim() ? { doc: doc.trim() } : {}) }));
}

/** The folder for a new project of a topic; throws when it's taken. */
async function freeFolder(topic: string, name: string): Promise<string> {
  const folder = await join(topic, name);
  if (await exists(folder)) throw new TopicError(`The topic already has a folder called ${name}`);
  return folder;
}

/** A new project in a topic, with an empty network; its folder. */
export async function createProjectIn(topic: string, name: string, folderName: string): Promise<string> {
  const folder = await freeFolder(topic, folderName);
  const project = newProject(name);
  await writeProject(folder, project, { [project.network]: "" });
  return folder;
}

/** Copies a project's folder into a topic (hidden files, such as a git repository's, aside); the copy's folder. */
export async function copyProjectInto(topic: string, source: string): Promise<string> {
  if (topic === source || topic.startsWith(`${source}/`) || topic.startsWith(`${source}\\`)) throw new TopicError("The topic is inside that folder, so it can't be copied into it");
  if (!(await isProject(source))) throw new TopicError(`${source} isn't a project: it has no ${PROJECT_FILE} and no network (.boo)`);
  const folder = await freeFolder(topic, baseName(source));
  const copy = async (from: string, to: string) => {
    await mkdir(to, { recursive: true });
    for (const e of await readDir(from)) {
      if (e.name.startsWith(".")) continue;
      const [a, b] = [await join(from, e.name), await join(to, e.name)];
      if (e.isDirectory) await copy(a, b);
      else if (e.isFile) await copyFile(a, b);
    }
  };
  await copy(source, folder);
  return folder;
}
