// Documentation inside a TOML file's comments, written in Markdown between `# @doc[start]` and `# @doc[end]`:
//
//   # @doc[start]
//   # # Memory engrams
//   #
//   # Associates **letters** with *memories*.
//   # @doc[end]
//
// Each line loses its leading `#` and one space. Shown in the UI as rendered Markdown.

const START = /^\s*#\s*@doc\[start\]\s*$/;
const END = /^\s*#\s*@doc\[end\]\s*$/;

/** The Markdown of the file's first `@doc` block; null when there is none (or it's empty). */
export function extractDoc(text: string): string | null {
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex((l) => START.test(l));
  if (start < 0) return null;
  const body: string[] = [];
  for (const line of lines.slice(start + 1)) {
    if (END.test(line)) {
      const doc = body.join("\n").trim();
      return doc === "" ? null : doc;
    }
    body.push(line.replace(/^\s*#\s?/, ""));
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
