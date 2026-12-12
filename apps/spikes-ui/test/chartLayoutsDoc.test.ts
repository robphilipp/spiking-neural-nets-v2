// The Chart layouts help page's examples are real: every ```toml block in docs/network-language/chart-layouts.md
// must load. The rule: a block with a `[[views]]` table is a project.toml (read with parseProject); every other
// ```toml block is a view file (read with parseView). Messages and partial snippets go in other fences (```text).

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { parseView } from "../src/chartView";
import { parseProject } from "../src/project";

const page = readFileSync(fileURLToPath(new URL("../../../docs/network-language/chart-layouts.md", import.meta.url)), "utf8");
const blocks = [...page.matchAll(/^```toml\n([\s\S]*?)^```$/gm)].map((m) => m[1]!);
const isProject = (block: string) => /^\[\[views\]\]/m.test(block);

describe("the Chart layouts page's examples", () => {
  it("are there: view files and a project.toml", () => {
    expect(blocks.filter((b) => !isProject(b)).length).toBeGreaterThanOrEqual(2);
    expect(blocks.filter(isProject).length).toBeGreaterThanOrEqual(1);
  });

  it.each(blocks.map((b, i) => [i + 1, b] as const))("block %i loads", (_, block) => {
    if (isProject(block)) expect(parseProject(block).project.views?.length).toBeGreaterThan(0);
    else expect(parseView(block, "chart-layouts.md").charts.length).toBeGreaterThan(0);
  });
});
