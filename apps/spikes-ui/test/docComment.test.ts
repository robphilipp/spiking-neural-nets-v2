import { describe, expect, it } from "vitest";
import { docBrief, docComment, extractDoc, networkDoc } from "../src/docComment";
import { parseInputFile, serializeInputFile } from "../src/inputFile";
import { parseProject, serializeProject } from "../src/project";

const DOC = "# Title\n\nSome **bold** text.\n\n- a\n- b";

describe("@doc comments", () => {
  it("are read as Markdown, without the comment markers", () => {
    const text = `# unrelated\n# @doc[start]\n# # Title\n#\n# Some **bold** text.\n#\n# - a\n# - b\n# @doc[end]\nname = "x"\n`;
    expect(extractDoc(text)).toBe(DOC);
  });
  it("are absent when missing, empty or unterminated", () => {
    expect(extractDoc('name = "x"')).toBeNull();
    expect(extractDoc("# @doc[start]\n# @doc[end]")).toBeNull();
    expect(extractDoc("# @doc[start]\n# text")).toBeNull();
  });
  it("round-trip through writing", () => {
    expect(extractDoc(docComment(DOC) + 'name = "x"')).toBe(DOC);
    expect(docComment(undefined)).toBe("");
  });
  it("survive an input file's save", () => {
    const file = parseInputFile(docComment(DOC) + 'description = "d"\n');
    expect(file.doc).toBe(DOC);
    expect(parseInputFile(serializeInputFile(file)).doc).toBe(DOC);
    expect(parseInputFile('description = "d"\n').doc).toBeUndefined();
  });
  it("survive a project's save", () => {
    const { project } = parseProject(docComment(DOC) + 'name = "p"\n');
    expect(project.doc).toBe(DOC);
    expect(parseProject(serializeProject(project)).project.doc).toBe(DOC);
  });
});

describe("a network's documentation", () => {
  it("is its // @doc block, keeping Markdown headings", () => {
    const text = '// A network.\n// @doc[start]\n// # Linked thoughts\n//\n// Weak links.\n// @doc[end]\n(\nneurons=[],\n)';
    expect(networkDoc(text)).toBe("# Linked thoughts\n\nWeak links.");
  });

  it("is otherwise the comment the file opens with", () => {
    expect(networkDoc("\n// A ring,\n// with links.\n(\n// not this\n)")).toBe("A ring,\nwith links.");
    expect(networkDoc("(\n// not this\n)")).toBeNull();
    expect(networkDoc("")).toBeNull();
  });
});

describe("a documentation text in brief", () => {
  it("is its heading and first paragraph, as plain text", () => {
    expect(docBrief("# Linked thoughts\n\nWeak **links** from `k`\nto [k+3](x.md).\n\nMore.")).toEqual({ title: "Linked thoughts", summary: "Weak links from k to k+3." });
    expect(docBrief("A ring,\nwith links.\n\nMore.")).toEqual({ title: null, summary: "A ring, with links." });
    expect(docBrief("# Only a heading")).toEqual({ title: "Only a heading", summary: "" });
  });
});
