import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { networkDoc } from "../src/docComment";
import { describeTargets, parseInputFile } from "../src/inputFile";
import { parseProject } from "../src/project";

// The examples on the help page about projects are ones the app reads.
const page = readFileSync(new URL("../../../docs/topics-and-git/projects.md", import.meta.url), "utf8");
const blocks = [...page.matchAll(/```(?:\w*)\n([\s\S]*?)```/g)].map((m) => m[1]!);
const block = (has: string) => blocks.find((b) => b.includes(has))!;

it("has a project file with several networks", () => {
  const { project } = parseProject(block("selected_network"));
  expect(project.networks).toEqual(["network.boo", "network-uneven.boo"]);
  expect(project.selectedInputs).toBe("one-pulse.inputs.toml");
  expect(project.docs).toBe("docs/notes.md");
});

it("has an input source, and the message for one that finds no neurons", () => {
  const { sources } = parseInputFile(block("[[source]]"), "one-pulse.inputs.toml");
  expect(sources).toMatchObject([{ name: "start", kind: "pulse", at: [100], mv: 40 }]);
  expect(page.replace(/\s+/g, " ")).toContain(`input 'start': no neurons have ${describeTargets(sources[0]!.targets)}`);
});

it("has a network's description", () => {
  expect(networkDoc(block("// @doc[start]"))).toContain("# Uneven spacing");
});
