import { expect, it } from "vitest";
import { allPushed, followsItself, type Change, committable, groupChanges, hasMarks, hasWebPage, repositoryName, sizeText, statusLabel, touches, usesToken } from "../src/git";

const change = (path: string, kind: Change["kind"] = "modified"): Change => ({ path, kind });

it("groups changes by project: the topic's own files, its projects in order, then folders that were projects", () => {
  const changes = [change("docs/notes.md"), change("old/network.boo", "deleted"), change("ring-a/project.toml"), change("ring-b/views/a.view.toml"), change("topic.toml"), change(".github/x.yml"), change("nested", "repository")];
  expect(groupChanges(changes, ["ring-b", "ring-a", "ring-c"]).map((g) => [g.project, g.changes.map((c) => c.path)])).toEqual([
    [null, ["docs/notes.md", "topic.toml", ".github/x.yml"]],
    ["ring-b", ["ring-b/views/a.view.toml"]],
    ["ring-a", ["ring-a/project.toml"]],
    ["old", ["old/network.boo"]],
    ["nested", ["nested"]],
  ]);
  expect(groupChanges([], ["ring-a"])).toEqual([]);
});

it("knows which changes a commit can take", () => {
  expect((["added", "modified", "deleted", "conflicted", "repository"] as const).filter((kind) => committable(change("a", kind)))).toEqual(["added", "modified", "deleted"]);
});

it("puts the state and sizes in words", () => {
  const status = { root: "/t", branch: "main", hasCommits: true, busy: null, identity: null, upstream: null, remote: null, changes: [change("a"), change("b")] };
  expect(statusLabel(status)).toBe("main · 2 changed");
  expect(statusLabel({ ...status, branch: null, changes: [] })).toBe("no branch · no changes");
  const shared = { ...status, upstream: { name: "origin/main", ahead: 2, behind: 1 } };
  expect(statusLabel(shared, true)).toBe("main · 2 changed ↑2 ↓1");
  expect(statusLabel(shared)).toBe("main · 2 changed");
  expect(statusLabel({ ...shared, upstream: { ...shared.upstream, ahead: 0 } }, true)).toBe("main · 2 changed ↓1");
  expect([12, 1500, 2_345_678].map(sizeText)).toEqual(["12 bytes", "1.5 kB", "2.3 MB"]);
});

it("knows which paths are in, or around, another", () => {
  expect(touches(["ring-a/network.boo"], "ring-a")).toBe(true);
  expect(touches(["ring-a"], "ring-a/network.boo")).toBe(true);
  expect(touches(["ring-a"], "ring-a")).toBe(true);
  expect(touches(["ring-ab/network.boo", "topic.toml"], "ring-a")).toBe(false);
});

it("sees git's marks around conflicts, and not lines that look a little like them", () => {
  expect(hasMarks("a\n<<<<<<< HEAD\nb\n=======\nc\n>>>>>>> other\n")).toBe(true);
  expect(hasMarks("a\r\n>>>>>>>\r\nb")).toBe(true);
  expect(hasMarks("Heading\n=======\nText")).toBe(false);
  expect(hasMarks("# ======= title\n========\n<<<<<<<<\nx >>>>>>> y")).toBe(false);
});

it("knows addresses", () => {
  expect(["https://github.com/a/b.git", "git@github.com:a/rings.git", "/shared/c.git/", "https://x.org/d/", ""].map(repositoryName)).toEqual(["b", "rings", "c", "d", ""]);
  expect(["", "ht", "https://x.org/a"].every(usesToken)).toBe(true);
  expect(["git@x.org:a", "/shared", "ssh://x"].some(usesToken)).toBe(false);
  expect(["https://x.org/a", "git@x.org:a", "ssh://git@x.org/a"].every(hasWebPage)).toBe(true);
  expect(hasWebPage("/shared/a")).toBe(false);
});

it("tells a branch that follows itself from one that follows another", () => {
  const of = (upstream: string | null, ahead: number) => ({
    root: "/t",
    branch: "try",
    hasCommits: true,
    busy: null,
    identity: null,
    changes: [],
    remote: { name: "origin", url: "https://x.org/a" },
    upstream: upstream === null ? null : { name: upstream, ahead, behind: 0 },
  });
  expect([of("origin/try", 1), of("origin/main", 1), of(null, 0)].map(followsItself)).toEqual([true, false, false]);
  expect([of("origin/try", 0), of("origin/try", 1), of("origin/main", 0)].map(allPushed)).toEqual([true, false, false]);
});
