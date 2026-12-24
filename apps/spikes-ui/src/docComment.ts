// Documentation inside a file's comments (`#` in TOML, `//` in a network's .boo), written in Markdown between `# @doc[start]` and `# @doc[end]`:
//
//   # @doc[start]
//   # # Memory engrams
//   #
//   # Associates **letters** with *memories*.
//   # @doc[end]
//
// Each line loses its leading `#` (or `//`) and one space. Shown in the UI as rendered Markdown.

const START = /^\s*(#|\/\/)\s*@doc\[start\]\s*$/;
const END = /^\s*(#|\/\/)\s*@doc\[end\]\s*$/;
/** A comment line's marker and one space. In a `//` block, a `#` after it is Markdown (a heading). */
const HASH = /^\s*#\s?/;
const SLASHES = /^\s*\/\/\s?/;

/** The Markdown of the file's first `@doc` block; null when there is none (or it's empty). */
export function extractDoc(text: string): string | null {
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex((l) => START.test(l));
  if (start < 0) return null;
  const marker = START.exec(lines[start]!)![1] === "#" ? HASH : SLASHES;
  const body: string[] = [];
  for (const line of lines.slice(start + 1)) {
    if (END.test(line)) {
      const doc = body.join("\n").trim();
      return doc === "" ? null : doc;
    }
    body.push(line.replace(marker, ""));
  }
  return null; // never ended
}

/** The `@doc` comment block for some Markdown (empty text: nothing), ready to put at the top of a file. */
export function docComment(doc: string | undefined): string {
  const text = doc?.trim();
  if (!text) return "";
  const body = text.split("\n").map((l) => (l === "" ? "#" : `# ${l}`));
  return ["# @doc[start]", ...body, "# @doc[end]", "", ""].join("\n");
}

/** What a network's .boo file says about itself: its `@doc` block, else the `//` comment it opens with; null: nothing. */
export function networkDoc(text: string): string | null {
  const doc = extractDoc(text);
  if (doc !== null) return doc;
  const lines = text.split(/\r?\n/);
  const first = lines.findIndex((l) => l.trim() !== "");
  const body: string[] = [];
  for (const line of lines.slice(Math.max(first, 0))) {
    if (!SLASHES.test(line)) break;
    body.push(line.replace(SLASHES, ""));
  }
  return body.join("\n").trim() || null;
}

/** A documentation text in brief, for a list: its opening heading (if it has one) and its first paragraph, as plain text. */
export function docBrief(doc: string): { title: string | null; summary: string } {
  const plain = (t: string) => t.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/\*\*|`/g, "").replace(/\s+/g, " ").trim();
  const blocks = doc.trim().split(/\n\s*\n/);
  const [first = "", ...lines] = (blocks[0] ?? "").split("\n");
  const heading = /^#+\s+(.*)$/.exec(first);
  if (!heading) return { title: null, summary: plain(blocks[0] ?? "") };
  return { title: plain(heading[1]!), summary: plain(lines.join("\n") || (blocks[1] ?? "")) };
}
