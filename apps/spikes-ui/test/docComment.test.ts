import { describe, expect, it } from "vitest";
import { docComment, extractDoc } from "../src/docComment";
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
