// Save layout writes a view with serializeView: what it writes must read back as the same layout. For every view file
// in test-data/samples and every view example on the Chart layouts help page (the ```toml blocks without a `[[views]]` table,
// the rule chartLayoutsDoc.test.ts uses), parse → write → parse gives what the first parse gave, and writing that
// again gives the same text.

import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { DEFAULT_VIEW, parseView, serializeView } from "../src/chartView";

const root = fileURLToPath(new URL("../../../", import.meta.url));

const viewFiles = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? viewFiles(join(dir, e.name)) : e.name.endsWith(".view.toml") ? [join(dir, e.name)] : [],
  );

const page = readFileSync(join(root, "docs/network-language/chart-layouts.md"), "utf8");
const docViews = [...page.matchAll(/^```toml\n([\s\S]*?)^```$/gm)].map((m) => m[1]!).filter((b) => !/^\[\[views\]\]/m.test(b));

// Every key the format has, each set away from its default, so a key the writer forgot shows up here.
const EVERY_KEY = `
name = "Every key"
window_s = 2.5
legend = true
filter = { regex = "^exc-" }

[stream]
buffer_ms = 40
update_ms = 32
keep_s = 60
cadence = false

[[style]]
regex = "^(A|exc-[0-9])$"
color = "#257de0"
dark_color = "#6fb0ff"
width = 2
[[style]]
names = ["inh-0", "inh-1"]
color = "#abc"
[[style]]
prefix = "exc-"
color = "grey"

[[chart]]
type = "raster"
title = "Some cells"
height = 240
legend = false
bands = true
neurons = { prefix = "exc-" }
max_rows = 50
order = "name"

[[chart]]
type = "rate"
title = "Assemblies"
height = 180
bands = true
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-[0-9]$" },
  { name = "B", names = ["exc-10", "exc-11"] },
  { name = "inh", prefix = "inh-" },
]
neurons = { regex = "^(exc|inh)-" }
aggregate = "count"
bin_ms = 50
y = { min = 0, max = 30, auto = false }

[[chart]]
type = "rate"
group_by = "capture"
capture = "^(exc|inh)-"
aggregate = "sum"

[[chart]]
type = "rate"
group_by = "none"
neurons = { names = ["exc-0", "exc-1"] }

[[chart]]
type = "rate"
group_by = "population"

[[chart]]
type = "membrane"
title = "Traces"
bands = true
neurons = { names = ["exc-0", "inh-0"] }

[[chart]]
type = "weights"
height = 200

[[chart]]
type = "network3d"
color_by = "population"
shown = false

[[chart]]
type = "modulators"
legend = true
`;

const samples: Array<[string, string]> = [
  ["every key", EVERY_KEY],
  ["the default layout", serializeView(DEFAULT_VIEW)],
  ...viewFiles(join(root, "test-data/samples")).map((p): [string, string] => [relative(root, p), readFileSync(p, "utf8")]),
  ...docViews.map((b, i): [string, string] => [`chart-layouts.md, view example ${i + 1}`, b]),
];

describe("a view written by serializeView reads back as the same layout", () => {
  it("has samples from test-data and the help page", () => {
    expect(samples.filter(([name]) => name.startsWith("test-data")).length).toBeGreaterThanOrEqual(2);
    expect(docViews.length).toBeGreaterThanOrEqual(2);
  });

  it("the default layout reads back as itself", () => {
    expect(parseView(serializeView(DEFAULT_VIEW))).toEqual(DEFAULT_VIEW);
  });

  it.each(samples)("%s", (name, text) => {
    const view = parseView(text, name);
    const written = serializeView(view);
    expect(parseView(written, `${name} (written)`)).toEqual(view);
    expect(serializeView(parseView(written))).toBe(written);
  });
});
