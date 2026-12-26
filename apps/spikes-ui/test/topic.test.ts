import { existsSync, readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { folderNameFor, orderProjects, parentOf, parseTopic, serializeTopic, TopicError, topicOf } from "../src/topic";

describe("topic.toml", () => {
  it("round-trips, with its description", () => {
    const t = { name: "Rings", doc: "# Rings\n\nWhat happens to **waves**?", docs: "docs/notes.md", projects: ["ring", "ring-jitter"] };
    expect(parseTopic(serializeTopic(t))).toEqual(t);
    expect(parseTopic(serializeTopic({ name: "Bare", projects: [] }))).toEqual({ name: "Bare", projects: [] });
  });

  it("says what's wrong", () => {
    const bad = (text: string, why: RegExp) => {
      expect(() => parseTopic(text)).toThrow(TopicError);
      expect(() => parseTopic(text)).toThrow(why);
    };
    bad("name = ", /topic\.toml/);
    bad("", /needs a name/);
    bad('name = "a"\nprojects = "ring"', /list of folder names/);
    bad('name = "a"\nprojects = ["../elsewhere"]', /in the topic's folder/);
    bad('name = "a"\ndocs = "../notes.md"', /inside the topic's folder/);
    bad('name = "a"\ndocs = "/etc/notes.md"', /inside the topic's folder/);
  });
});

describe("a topic's projects", () => {
  it("are those listed, in order, then the others by name; listed ones that aren't there are marked", () => {
    expect(orderProjects(["ring", "gone"], ["ring-10", "ring", "ring-2"])).toEqual([
      { name: "ring", missing: false },
      { name: "gone", missing: true },
      { name: "ring-2", missing: false },
      { name: "ring-10", missing: false },
    ]);
  });

  it("are the folders directly in it", () => {
    const topics = ["/t/rings", "/t/engrams/"];
    expect(topicOf("/t/rings/ring", topics)).toBe("/t/rings");
    expect(topicOf("/t/engrams/engram-ei/", topics)).toBe("/t/engrams/");
    expect(topicOf("/t/rings-2/ring", topics)).toBeNull();
    expect(topicOf("/t/rings/ring/variants", topics)).toBeNull();
    expect(topicOf(null, topics)).toBeNull();
    expect(topicOf("C:\\t\\rings\\ring", ["C:\\t\\rings"])).toBe("C:\\t\\rings");
  });
});

it("names folders after topics and projects", () => {
  expect(folderNameFor(" My Rings, 2! ")).toBe("my-rings-2");
  expect(folderNameFor("Épisodes")).toBe("épisodes");
  expect(folderNameFor("../..")).toBe("");
  expect(parentOf("/a/b/c/")).toBe("/a/b");
});

describe("the sample topics (test-data/samples)", () => {
  const root = new URL("../../../test-data/samples/", import.meta.url);
  for (const dir of readdirSync(root).filter((t) => t !== "README.md")) {
    it(`${dir} lists exactly its projects, and has its notes`, () => {
      const folder = new URL(`${dir}/`, root);
      const topic = parseTopic(readFileSync(new URL("topic.toml", folder), "utf8"));
      const found = readdirSync(folder, { withFileTypes: true }).filter((e) => e.isDirectory() && e.name !== "docs");
      expect([...topic.projects].sort()).toEqual(found.map((e) => e.name).sort());
      expect(topic.doc).toBeTruthy();
      expect(existsSync(new URL(topic.docs!, folder))).toBe(true);
    });
  }
});
