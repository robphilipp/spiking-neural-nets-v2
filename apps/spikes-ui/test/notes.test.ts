import { describe, expect, it } from "vitest";
import { docHeadings, normalizeDocPath, orderPages, pageTitle, resolveDocFile, resolveDocLink } from "../src/notes";

describe("doc paths", () => {
  it("are normalised, and refused outside the project", () => {
    expect(normalizeDocPath("docs/./a/../b.md")).toBe("docs/b.md");
    expect(normalizeDocPath("../x.md")).toBeNull();
    expect(normalizeDocPath("docs//img\\p.png")).toBe("docs/img/p.png");
  });
  it("resolve images against the page", () => {
    expect(resolveDocFile("docs/notes.md", "img/a.png")).toBe("docs/img/a.png");
    expect(resolveDocFile("docs/sub/p.md", "../img/a.png")).toBe("docs/img/a.png");
    expect(resolveDocFile("docs/notes.md", "https://x/y.png")).toBeNull();
    expect(resolveDocFile("docs/notes.md", "../../outside.png")).toBeNull();
  });
});

describe("doc links", () => {
  it("are told apart", () => {
    expect(resolveDocLink("docs/notes.md", "https://example.com")).toEqual({ kind: "external", href: "https://example.com" });
    expect(resolveDocLink("docs/notes.md", "#how-it-learns")).toEqual({ kind: "anchor", id: "how-it-learns" });
    expect(resolveDocLink("docs/notes.md", "extra.md#part")).toEqual({ kind: "page", path: "docs/extra.md", anchor: "part" });
    expect(resolveDocLink("docs/sub/p.md", "../notes.md")).toEqual({ kind: "page", path: "docs/notes.md", anchor: null });
    expect(resolveDocLink("docs/notes.md", "../network.boo")).toEqual({ kind: "other", href: "../network.boo" });
    expect(resolveDocLink("docs/notes.md", "../../x.md")).toEqual({ kind: "other", href: "../../x.md" });
  });
});

describe("headings", () => {
  const md = "# Title\n\nintro\n\n## The task\n\n```\n## not a heading\n```\n\n### Same\n\n### Same\n\n#### deep\n\n## **Bold** `code` [link](x)\n";
  it("are listed with GitHub's anchors, outside code, to a level", () => {
    expect(docHeadings(md).map((h) => [h.level, h.text, h.id])).toEqual([
      [1, "Title", "title"],
      [2, "The task", "the-task"],
      [3, "Same", "same"],
      [3, "Same", "same-1"],
      [2, "Bold code link", "bold-code-link"],
    ]);
  });
  it("keep underscores in code and inside words, as the rendered page's anchors do", () => {
    const page = "### `stdp_hard` and `stdp_soft`\n\n### snake_case and _emphasis_ and __strong__\n\n### `a*b` *x*\n";
    expect(docHeadings(page).map((h) => [h.text, h.id])).toEqual([
      ["stdp_hard and stdp_soft", "stdp_hard-and-stdp_soft"],
      ["snake_case and emphasis and strong", "snake_case-and-emphasis-and-strong"],
      ["a*b x", "ab-x"],
    ]);
  });
  it("give a page its title", () => {
    expect(pageTitle(md, "docs/x.md")).toBe("Title");
    expect(pageTitle("no heading", "docs/my-page.md")).toBe("my page");
  });
});

describe("page order", () => {
  it("puts the entry first, then the rest by path", () => {
    expect(orderPages(["docs/b.md", "docs/notes.md", "docs/a.md", "docs/10.md", "docs/2.md"], "docs/notes.md")).toEqual(["docs/notes.md", "docs/2.md", "docs/10.md", "docs/a.md", "docs/b.md"]);
  });
});

import { parseProject, serializeProject } from "../src/project";

describe("a project's notes entry", () => {
  it("is read from project.toml, kept on save, and must be inside the folder", () => {
    const { project } = parseProject('name = "p"\ndocs = "docs/notes.md"\n');
    expect(project.docs).toBe("docs/notes.md");
    expect(parseProject(serializeProject(project)).project.docs).toBe("docs/notes.md");
    expect(parseProject('name = "p"\n').project.docs).toBeUndefined();
    expect(() => parseProject('name = "p"\ndocs = "../notes.md"\n')).toThrow(/inside the project folder/);
  });
});
