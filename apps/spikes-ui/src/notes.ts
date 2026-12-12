// A project's notes: Markdown pages in the project folder (`docs = "docs/notes.md"` in project.toml names the first;
// the others are the Markdown files beside it). This is the pure part: paths, links, headings and titles.

import { slug } from "github-slugger";

/** A path inside the project folder, with `/` separators and no `.` or `..` parts; null if it leaves the folder. */
export function normalizeDocPath(path: string): string | null {
  const out: string[] = [];
  for (const part of path.split(/[\\/]+/)) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      if (out.pop() === undefined) return null;
    } else out.push(part);
  }
  return out.join("/");
}

/** The folder part of a path inside the project ("docs/notes.md" → "docs"; "notes.md" → ""). */
export const docDir = (path: string): string => path.split("/").slice(0, -1).join("/");

/** What a link in a page goes to. */
export type DocLink =
  /** Outside the app (a web address, mail). */
  | { kind: "external"; href: string }
  /** A heading in the current page. */
  | { kind: "anchor"; id: string }
  /** Another Markdown page of the project (`path` from the project folder), maybe at a heading. */
  | { kind: "page"; path: string; anchor: string | null }
  /** Anything else (a file that isn't a page, or a path outside the project). */
  | { kind: "other"; href: string };

/** Classifies `href`, as written in the page at `from` (a path inside the project). */
export function resolveDocLink(from: string, href: string): DocLink {
  if (/^[a-z][a-z0-9+.-]*:/i.test(href) || href.startsWith("//")) return { kind: "external", href };
  if (href.startsWith("#")) return { kind: "anchor", id: decodeURIComponent(href.slice(1)) };
  const [file, fragment] = splitFragment(href);
  const path = normalizeDocPath(file.startsWith("/") ? file : `${docDir(from)}/${decodeURIComponent(file)}`);
  if (path === null || !/\.(md|markdown)$/i.test(path)) return { kind: "other", href };
  return { kind: "page", path, anchor: fragment === null ? null : decodeURIComponent(fragment) };
}

const splitFragment = (href: string): [string, string | null] => {
  const i = href.indexOf("#");
  return i < 0 ? [href, null] : [href.slice(0, i), href.slice(i + 1)];
};

/** Where an image named `src` in the page at `from` is, in the project; null if it isn't a project file. */
export function resolveDocFile(from: string, src: string): string | null {
  if (/^[a-z][a-z0-9+.-]*:/i.test(src) || src.startsWith("//")) return null;
  return normalizeDocPath(src.startsWith("/") ? src : `${docDir(from)}/${decodeURIComponent(src.split(/[?#]/)[0]!)}`);
}

export interface DocHeading {
  level: number;
  text: string;
  /** The heading's anchor, as the rendered page gives it (GitHub's rule). */
  id: string;
}

/** Emphasis markers removed: `*` and `~` anywhere, `_` only at a word's edge (GitHub doesn't read `snake_case` as
 *  emphasis, so its anchor keeps the underscore). */
const unemphasized = (s: string) => s.replace(/[*~]/g, "").replace(/(?<![\p{L}\p{N}])_+|_+(?![\p{L}\p{N}])/gu, "");

/** A heading's text as rendered: images and links reduced to their text, HTML tags dropped, emphasis markers removed,
 *  and code spans kept exactly as written (less their backticks). */
const plain = (s: string) =>
  s
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]+>/g, "")
    .split(/(`+[^`]*`+)/)
    .map((part, i) => (i % 2 === 1 ? part.replace(/^`+|`+$/g, "") : unemphasized(part)))
    .join("")
    .trim();

/** The headings of levels 1–`maxLevel` in a page's Markdown (not those inside code), in order, with their anchors. */
export function docHeadings(markdown: string, maxLevel = 3): DocHeading[] {
  const seen = new Map<string, number>();
  const out: DocHeading[] = [];
  let fence: string | null = null;
  for (const line of markdown.split(/\r?\n/)) {
    const f = /^\s*(```+|~~~+)/.exec(line);
    if (f) {
      if (fence === null) fence = f[1]![0]!;
      else if (f[1]![0] === fence) fence = null;
      continue;
    }
    if (fence !== null) continue;
    const m = /^(#{1,6})\s+(.*?)\s*#*\s*$/.exec(line);
    if (!m) continue;
    const text = plain(m[2]!);
    // GitHub's anchors: the slug, then -1, -2 … for repeats.
    const base = slug(text);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    if (m[1]!.length <= maxLevel) out.push({ level: m[1]!.length, text, id: n === 0 ? base : `${base}-${n}` });
  }
  return out;
}

/** A page's title: its first heading, else its file's name. */
export function pageTitle(markdown: string, path: string): string {
  const h = docHeadings(markdown, 6).find((x) => x.level === 1) ?? docHeadings(markdown, 6)[0];
  if (h) return h.text;
  const name = (path.split("/").pop() ?? path).replace(/\.(md|markdown)$/i, "");
  return name.replace(/[-_]+/g, " ");
}

/** The pages in reading order: the first page (`entry`), then the rest by path. */
export function orderPages(paths: string[], entry: string): string[] {
  return [entry, ...[...new Set(paths)].filter((p) => p !== entry).sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))];
}
