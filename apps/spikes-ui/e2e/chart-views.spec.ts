import { expect, type Locator, type Page, test } from "@playwright/test";
import { parse } from "smol-toml";

// Chart layouts ("views"): a `*.view.toml` sets the Run page's charts for a (network, input file) pair, and
// project.toml's `[[views]]` map pairs to files (see src/chartView.ts and src/project.ts). These tests were written
// before the implementation, phase by phase (the plan's phases 2 to 4), against this DOM contract:
//   - each chart is a `<section data-testid="view-chart" data-chart-type="...">`, in the file's order, with its
//     title in `view-chart-title`;
//   - a rate or membrane section has `data-series` (names) and `data-series-colors` (resolved colours), in order;
//   - a raster section has `data-rows`;
//   - the legend is `view-legend`, one `view-legend-item` per series;
//   - `view-layout` names the view file, and says "modified" when the page differs from it; `view-save`,
//     `view-revert`, and `view-name` (asked for when there is no view yet).
//
// The desktop app is mocked (the Tauri file commands answer from an in-memory map, and writes are recorded in
// `window.__written`), but its engine is a real spikes-server: the app's `server` setting points the connection at
// it, as in the web app.
//
// (The written view files are read back with smol-toml rather than `parseView`: chartView.ts imports stream-charts,
// which Playwright's Node loader can't resolve. So "parses back to the same layout" compares what the file says.)

const NETWORK = `(
neuron_types=[
    (name=pyramidal, threshold=10 mV, decay_time=20 ms, refractory_period=4 ms),
    (name=basket, extends=pyramidal, inhibitory=true, threshold=8 mV, decay_time=10 ms, refractory_period=2 ms),
],
synapse_types=[
    (name=excitatory, weight=uniform(0.2, 0.6), release=()),
    (name=inhibitory, weight=uniform(1, 2), release=()),
],
populations=[
    (name=exc, type=pyramidal, count=16, random=(box=(corner=[0, 0, 0], size=[100, 100, 100]))),
    (name=inh, type=basket, count=4, random=(box=(corner=[0, 0, 0], size=[100, 100, 100])), seed=2),
],
connections=[
    (from=exc, to=exc, pattern=fan_in, count=4, type=excitatory),
    (from=inh, to=exc, pattern=random, probability=0.3, type=inhibitory),
    (from=exc, to=inh, pattern=fan_in, count=4, type=excitatory),
],
)
`;

/** Two sources, one per assembly, as in engram-ei's three-assemblies. */
const ASSEMBLIES_INPUTS = `
[[source]]
name = "cue A"
kind = "poisson"
neurons = { regex = "^exc-[0-7]$" }
hz = 30
mv = 12

[[source]]
name = "cue B"
kind = "poisson"
neurons = { regex = "^exc-([89]|1[0-5])$" }
hz = 30
mv = 12
`;

/** The same two sources, each on for a while (start and duration): the bands' periods. */
const FULL_INPUTS = `
[[source]]
name = "cue A"
kind = "poisson"
neurons = { regex = "^exc-[0-7]$" }
hz = 30
mv = 12
start = "1 s"
duration = "2 s"

[[source]]
name = "cue B"
kind = "poisson"
neurons = { regex = "^exc-([89]|1[0-5])$" }
hz = 30
mv = 12
start = "4 s"
duration = "1 s"
`;

const OTHER_INPUTS = `
[[source]]
name = "background"
kind = "poisson"
neurons = { prefix = "exc-" }
hz = 20
mv = 12
`;

/** Two assemblies and the inhibitory cells, in their colours; a 20 s window and its own stream settings. */
const ASSEMBLIES_VIEW = `
name = "Three assemblies"
window_s = 20
legend = true

[stream]
buffer_ms = 40
update_ms = 32
keep_s = 60
cadence = false

[[style]]
names = ["A"]
color = "#1f77b4"

[[style]]
names = ["B"]
color = "#2ca02c"

[[style]]
regex = "^inh"
color = "#d62728"

[[chart]]
type = "raster"
title = "Excitatory cells"
neurons = { prefix = "exc-" }
max_rows = 300

[[chart]]
type = "rate"
title = "Assembly rates (Hz per neuron)"
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-[0-7]$" },
  { name = "B", regex = "^exc-([89]|1[0-5])$" },
  { name = "inh", prefix = "inh-" },
]
aggregate = "mean"
bin_ms = 50
`;

/** A second layout: the rate first, one series per population as a sum, then a raster of the inhibitory cells,
 *  without legends. */
const POPULATIONS_VIEW = `
name = "By population"
window_s = 1
legend = false

[stream]
buffer_ms = 100
update_ms = 64
keep_s = 30
cadence = true

[[chart]]
type = "rate"
title = "Spikes per second"
group_by = "population"
aggregate = "sum"

[[chart]]
type = "raster"
title = "Inhibitory cells"
neurons = { prefix = "inh-" }
`;

/** The other chart types, in a different order from today's page. */
const FULL_VIEW = `
name = "Everything"
window_s = 5

[[style]]
prefix = "exc-"
color = "#1f77b4"

[[style]]
prefix = "inh-"
color = "#d62728"

[[chart]]
type = "membrane"
title = "Membranes"
neurons = { names = ["exc-0", "exc-9", "inh-0"] }
bands = true

[[chart]]
type = "network3d"
title = "Tissue"
color_by = "style"

[[chart]]
type = "weights"
title = "Weights"

[[chart]]
type = "modulators"
`;

const PROJECT = `name = "layouts"
network = "network.boo"
inputs = ["assemblies.inputs.toml", "populations.inputs.toml", "full.inputs.toml", "other.inputs.toml"]
selected_inputs = "assemblies.inputs.toml"

[[views]]
network = "*"
inputs = "assemblies.inputs.toml"
file = "views/assemblies.view.toml"

[[views]]
network = "network.boo"
inputs = "populations.*"
file = "views/populations.view.toml"

[[views]]
network = "*"
inputs = "full.inputs.toml"
file = "views/full.view.toml"
`;

const FILES: Record<string, string> = {
  "/p/layouts/project.toml": PROJECT,
  "/p/layouts/network.boo": NETWORK,
  "/p/layouts/assemblies.inputs.toml": ASSEMBLIES_INPUTS,
  "/p/layouts/populations.inputs.toml": ASSEMBLIES_INPUTS,
  "/p/layouts/full.inputs.toml": FULL_INPUTS,
  "/p/layouts/other.inputs.toml": OTHER_INPUTS,
  "/p/layouts/views/assemblies.view.toml": ASSEMBLIES_VIEW,
  "/p/layouts/views/populations.view.toml": POPULATIONS_VIEW,
  "/p/layouts/views/full.view.toml": FULL_VIEW,
};
const FOLDER = "/p/layouts";

/** Today's layout, in order (chartView.ts's DEFAULT_VIEW). */
// (The modulators are controls: they sit with the run controls, above the charts, wherever the layout lists them.)
const DEFAULT_TYPES = ["modulators", "network3d", "raster", "rate", "weights"];

/** The desktop app with the project folder in memory, and a real server as its engine. Writes land in `files` and
 *  are recorded in `window.__written`. */
async function mockDesktop(page: Page, overrides: Record<string, string> = {}) {
  await page.addInitScript(
    ({ files, folder }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify([folder]));
      localStorage.setItem("spikes.settings", JSON.stringify({ server: location.origin, theme: "light" }));
      const written: Record<string, string> = {};
      const dirs = new Set<string>();
      for (const path of Object.keys(files)) for (let d = path.replace(/\/[^/]*$/, ""); d.length > 1; d = d.replace(/\/[^/]*$/, "")) dirs.add(d);
      (window as any).__written = written;
      (window as any).__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: any, options?: any) => {
          if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
          if (cmd === "plugin:fs|exists") return args.path in files || dirs.has(args.path);
          if (cmd === "plugin:fs|read_text_file") return Array.from(new TextEncoder().encode(files[args.path] ?? ""));
          if (cmd === "plugin:fs|mkdir") {
            dirs.add(args.path);
            return null;
          }
          if (cmd === "plugin:fs|write_text_file") {
            // invoke(cmd, bytes, { headers: { path: encodeURIComponent(path), options } })
            const path = decodeURIComponent(options.headers.path);
            const text = new TextDecoder().decode(args as Uint8Array);
            files[path] = text;
            written[path] = text;
            return null;
          }
          if (cmd === "plugin:fs|read_dir") {
            const prefix = args.path.replace(/\/$/, "") + "/";
            const names = new Set<string>();
            for (const path of Object.keys(files)) if (path.startsWith(prefix)) names.add(path.slice(prefix.length).split("/")[0]!);
            return [...names].map((name) => ({ name, isDirectory: dirs.has(prefix + name), isFile: prefix + name in files, isSymlink: false }));
          }
          return null;
        },
      };
    },
    { files: { ...FILES, ...overrides }, folder: FOLDER },
  );
}

/** Opens the project from the recent list, picks the input file, and runs (builds) it: on the Run page, ready. */
async function openAndBuild(page: Page, inputs: string, overrides: Record<string, string> = {}) {
  await mockDesktop(page, overrides);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("recent-project").nth(0).click();
  const dialog = page.getByTestId("open-project-dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByTestId(`open-project-input-${inputs}`).click();
  await dialog.getByTestId("open-project-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
  await expect(page.getByText("20 neurons")).toBeVisible();
}

/** Picks another input file on the Run page. */
async function pickInputs(page: Page, name: string) {
  await page.getByTestId("input-file").click();
  await page.getByRole("option", { name, exact: true }).click();
  await expect(page.getByTestId("input-file")).toHaveText(name);
}

const sections = (page: Page) => page.getByTestId("view-chart");

const chartTypes = (page: Page) => sections(page).evaluateAll((els) => els.map((e) => e.getAttribute("data-chart-type")));
const chartTitles = (page: Page) =>
  sections(page).evaluateAll((els) => els.map((e) => e.querySelector('[data-testid="view-chart-title"]')?.textContent?.trim() ?? null));
const rateOf = (page: Page) => sections(page).and(page.locator('[data-chart-type="rate"]')).first();

/** What the page's chart-controls show: buffering, update rate, keep and cadence. */
async function streamSettings(page: Page) {
  return {
    buffer: await page.getByTestId("buffering").inputValue(),
    update: await page.getByTestId("update-rate").inputValue(),
    keep: (await page.getByTestId("keep").textContent())?.trim(),
    cadence: await page.getByTestId("cadence").isChecked(),
  };
}


/** Written text, as TOML. */
async function written(page: Page, path: string): Promise<Record<string, any>> {
  await expect.poll(() => page.evaluate((p) => (window as any).__written[p] ?? null, path), { message: `${path} written` }).not.toBeNull();
  return parse(await page.evaluate((p) => (window as any).__written[p] as string, path)) as Record<string, any>;
}

test.describe("phase 2: raster and rate charts from the view", () => {
  test.setTimeout(90_000);

  // Plan phase 2: "Charts in order": the Run page shows the view file's charts, in its order, with its titles.
  test("a project with a view file shows its charts in the file's order, with its titles", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    await expect.poll(() => chartTypes(page)).toEqual(["raster", "rate"]);
    expect(await chartTitles(page)).toEqual(["Excitatory cells", "Assembly rates (Hz per neuron)"]);
    // The layout note names the file; the page matches it.
    await expect(page.getByTestId("view-layout")).toContainText("assemblies.view.toml");
    await expect(page.getByTestId("view-layout")).not.toContainText("modified");
  });

  test("the layout note's ? opens the help at the Chart layouts page", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    await page.getByTestId("view-help").click();
    await expect(page.getByTestId("help-drawer")).toBeVisible();
    await expect(page.getByTestId("help-drawer").getByRole("heading", { name: "Chart layouts", level: 1 })).toBeVisible();
  });

  test("a mapped view file that doesn't parse gives the default layout, and the note says why", async ({ page }) => {
    await openAndBuild(page, "full", { "/p/layouts/views/full.view.toml": '[[chart]]\ntype = "pie"\n' });
    await expect.poll(() => chartTypes(page)).toEqual(DEFAULT_TYPES);
    await expect(page.getByTestId("view-error")).toContainText("views/full.view.toml");
    await expect(page.getByTestId("view-error")).toContainText("chart[1].type must be one of");
  });

  // Plan item (6) legends, and (3) aggregation by group: one series per group, named, with a legend item each.
  test("legends show the group names", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    const rate = rateOf(page);
    await expect(rate).toHaveAttribute("data-series", "A,B,inh");
    const items = rate.getByTestId("view-legend").getByTestId("view-legend-item");
    await expect(items).toHaveText(["A", "B", "inh"]);
    // The raster has a legend only if it has series (the view's `legend = true` is every chart's default); and a
    // view with `legend = false` has none (the By population layout).
    await pickInputs(page, "populations");
    await expect(page.getByTestId("view-legend")).toHaveCount(0);
  });

  // Plan item (2): series styles, first matching rule wins; the rate series take the colours of the rules.
  test("rate series colours match the style rules", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    const rate = rateOf(page);
    await expect(rate).toHaveAttribute("data-series", "A,B,inh");
    await expect(rate).toHaveAttribute("data-series-colors", "#1f77b4,#2ca02c,#d62728");
  });

  // Plan item (4) and (5): the view's window_s and [stream] set the page's controls when it applies.
  test("the Time window and the chart controls start at the view's settings", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    await expect(page.getByTestId("time-window")).toHaveText("20 s");
    await expect.poll(() => streamSettings(page)).toEqual({ buffer: "40", update: "32", keep: "60 s", cadence: false });
  });

  // Plan phase 2: "Opening the project and selecting that input file sets up the charts": another file, another layout.
  test("switching the input file switches the layout", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    await expect.poll(() => chartTypes(page)).toEqual(["raster", "rate"]);

    await pickInputs(page, "populations");
    await expect.poll(() => chartTypes(page)).toEqual(["rate", "raster"]);
    expect(await chartTitles(page)).toEqual(["Spikes per second", "Inhibitory cells"]);
    await expect(rateOf(page)).toHaveAttribute("data-series", "exc,inh");
    await expect(page.getByTestId("view-layout")).toContainText("populations.view.toml");
    await expect(page.getByTestId("time-window")).toHaveText("1 s");
    await expect.poll(() => streamSettings(page)).toEqual({ buffer: "100", update: "64", keep: "30 s", cadence: true });

    await pickInputs(page, "assemblies");
    await expect.poll(() => chartTypes(page)).toEqual(["raster", "rate"]);
    await expect(page.getByTestId("time-window")).toHaveText("20 s");
  });

  // Plan: "Without a layout, the Run page looks as it does today": the default layout, in the same sections.
  test("an input file with no matching view gets the default layout", async ({ page }) => {
    await openAndBuild(page, "other");
    await expect.poll(() => chartTypes(page)).toEqual(DEFAULT_TYPES);
    expect(await chartTitles(page)).toContain("Population rate (Hz per neuron)");
    // Today's page: the raster of the "Show neurons" filter (all 20 neurons here), and the one whole-network rate.
    await expect(page.getByTestId("raster")).toBeVisible();
    await expect(page.getByTestId("rate")).toBeVisible();
    await expect(page.getByTestId("spikes-filter")).toBeVisible();
    await expect(page.getByTestId("view-legend")).toHaveCount(0);
    await expect(sections(page).and(page.locator('[data-chart-type="raster"]'))).toHaveAttribute("data-rows", "20");
    // The page's own settings: the window is one of today's choices.
    await expect(page.getByTestId("time-window")).toHaveText(/^(1|5|20|60|100) s$/);

    // And back from a layout: the default again.
    await pickInputs(page, "assemblies");
    await expect.poll(() => chartTypes(page)).toEqual(["raster", "rate"]);
    await pickInputs(page, "other");
    await expect.poll(() => chartTypes(page)).toEqual(DEFAULT_TYPES);
  });

  // Plan item (3): the raster's neurons come from the chart's spec; its rows are counted in data-rows.
  test("the raster's data-rows counts the neurons its chart selects", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    const raster = sections(page).and(page.locator('[data-chart-type="raster"]')).first();
    await expect(raster).toHaveAttribute("data-rows", "16"); // exc-
    await expect(raster.locator("[data-time-domain]").first()).toHaveAttribute("data-time-domain", /^[-\d.e]+,[-\d.e]+$/);
    await pickInputs(page, "populations");
    const inh = sections(page).and(page.locator('[data-chart-type="raster"]')).first();
    await expect(inh).toHaveAttribute("data-rows", "4"); // inh-
  });
});

test.describe("phase 3: membrane, weights, 3D and bands", () => {
  test.setTimeout(90_000);

  // Plan item (3): a membrane chart's series are the named neurons, coloured by the style rules.
  test("a membrane chart shows the named neurons", async ({ page }) => {
    await openAndBuild(page, "full");
    const membrane = sections(page).and(page.locator('[data-chart-type="membrane"]'));
    await expect(membrane).toHaveCount(1);
    await expect(membrane).toHaveAttribute("data-series", "exc-0,exc-9,inh-0");
    await expect(membrane).toHaveAttribute("data-series-colors", "#1f77b4,#1f77b4,#d62728");
  });

  // Plan phase 3: weights, network3d and modulators come from the view, in the file's order and with its titles.
  test("weights and 3D sections come in the file's order", async ({ page }) => {
    await openAndBuild(page, "full");
    await expect.poll(() => chartTypes(page)).toEqual(["modulators", "membrane", "network3d", "weights"]);
    expect((await chartTitles(page)).slice(1, 4)).toEqual(["Membranes", "Tissue", "Weights"]);
    await expect(page.getByTestId("view-layout")).toContainText("full.view.toml");
    await expect(page.getByTestId("time-window")).toHaveText("5 s");
    // The existing panels are inside their sections.
    await expect(sections(page).nth(3).getByTestId("weight-trend")).toBeAttached();
  });

  // Plan item (7), bands: a chart with `bands = true` shades each enabled source's on-period (FULL_INPUTS: cue A
  // 1 s to 3 s, cue B 5 s to 6 s); one without has no data-bands="true".
  test("bands shade the input sources' on-periods, only on charts that ask", async ({ page }) => {
    await openAndBuild(page, "full");
    const membrane = sections(page).and(page.locator('[data-chart-type="membrane"]'));
    await expect(membrane).toHaveAttribute("data-bands", "true");
    const bands = membrane.getByTestId("view-band");
    await expect(bands).toHaveCount(2);
    const periods = await bands.evaluateAll((els) => els.map((e) => [Number(e.getAttribute("data-from-ms")), Number(e.getAttribute("data-to-ms"))]));
    expect(periods).toEqual([
      [1000, 3000],
      [4000, 5000],
    ]);
    for (const type of ["weights", "network3d", "modulators"]) {
      const other = sections(page).and(page.locator(`[data-chart-type="${type}"]`));
      await expect(other).not.toHaveAttribute("data-bands", "true");
      await expect(other.getByTestId("view-band")).toHaveCount(0);
    }
  });
});

test.describe("phase 4: Save layout, Revert and new views", () => {
  test.setTimeout(90_000);

  // Plan item 5: "A 'Layout: assemblies.view.toml · modified' note": changing a setting marks the page as modified.
  test("editing a setting shows modified", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    const layout = page.getByTestId("view-layout");
    await expect(layout).toContainText("assemblies.view.toml");
    await expect(layout).not.toContainText("modified");
    await page.getByTestId("time-window").click();
    await page.getByRole("option", { name: "1 s", exact: true }).click();
    await expect(layout).toContainText("modified");
    // Changing it back is no change.
    await page.getByTestId("time-window").click();
    await page.getByRole("option", { name: "20 s", exact: true }).click();
    await expect(layout).not.toContainText("modified");
  });

  // Plan item 5: Revert puts the page back as the file says.
  test("Revert restores the file's settings", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    await page.getByTestId("time-window").click();
    await page.getByRole("option", { name: "1 s", exact: true }).click();
    await page.getByTestId("buffering").fill("90");
    await page.getByTestId("buffering").blur();
    await expect(page.getByTestId("view-layout")).toContainText("modified");
    await page.getByTestId("view-revert").click();
    await expect(page.getByTestId("time-window")).toHaveText("20 s");
    await expect(page.getByTestId("buffering")).toHaveValue("40");
    await expect(page.getByTestId("view-layout")).not.toContainText("modified");
    await expect.poll(() => chartTypes(page)).toEqual(["raster", "rate"]);
  });

  // Plan item 6: Save layout writes the matched view file; read back, it is the same layout with the edit.
  test("Save layout writes the view file, which reads back as the same layout", async ({ page }) => {
    await openAndBuild(page, "assemblies");
    await page.getByTestId("time-window").click();
    await page.getByRole("option", { name: "1 s", exact: true }).click();
    await expect(page.getByTestId("view-layout")).toContainText("modified");
    await page.getByTestId("view-save").click();

    const saved = await written(page, "/p/layouts/views/assemblies.view.toml");
    const original = parse(ASSEMBLIES_VIEW) as Record<string, any>;
    expect(saved.name).toBe("Three assemblies");
    expect(saved.window_s).toBe(1); // the edit
    expect(saved.legend).toBe(true);
    expect(saved.stream).toMatchObject({ buffer_ms: 40, update_ms: 32, keep_s: 60, cadence: false });
    expect(saved.style.map((s: any) => s.color)).toEqual(original.style.map((s: any) => s.color));
    expect(saved.chart.map((c: any) => [c.type, c.title])).toEqual(original.chart.map((c: any) => [c.type, c.title]));
    expect(saved.chart[1].groups.map((g: any) => g.name)).toEqual(["A", "B", "inh"]);
    expect(saved.chart[1].aggregate).toBe("mean");
    // project.toml is not rewritten (the mapping exists).
    expect(await page.evaluate(() => (window as any).__written["/p/layouts/project.toml"] ?? null)).toBeNull();
    // The page now matches the file.
    await expect(page.getByTestId("view-layout")).not.toContainText("modified");
    await expect(page.getByTestId("time-window")).toHaveText("1 s");
  });

  // Plan item 6: "No view yet: it asks for a name, creates views/<name>.view.toml, and adds a [[views]] entry".
  test("with no view, Save layout asks for a name, creates the file and adds the mapping", async ({ page }) => {
    await openAndBuild(page, "other");
    await page.getByTestId("time-window").click();
    await page.getByRole("option", { name: "20 s", exact: true }).click();
    await page.getByTestId("view-save").click();
    const name = page.getByTestId("view-name");
    await expect(name).toBeVisible();
    await name.fill("mine");
    await page.getByTestId("view-name-ok").click();

    const view = await written(page, "/p/layouts/views/mine.view.toml");
    expect(view.window_s).toBe(20);
    // The file keeps the layout's order (DEFAULT_VIEW's); the page shows the modulators with the run controls.
    expect((view.chart as any[]).map((c) => c.type)).toEqual(["network3d", "raster", "rate", "weights", "modulators"]);

    const project = await written(page, "/p/layouts/project.toml");
    const mappings = project.views as Array<{ network: string; inputs: string; file: string }>;
    expect(mappings).toHaveLength(4); // the three that were there, and the new one
    expect(mappings.slice(0, 3).map((m) => m.file)).toEqual(["views/assemblies.view.toml", "views/populations.view.toml", "views/full.view.toml"]);
    const added = mappings[3]!;
    expect(added).toMatchObject({ inputs: "other.inputs.toml", file: "views/mine.view.toml" });
    expect(["network.boo", "*"]).toContain(added.network);
    expect(project.inputs).toEqual(["assemblies.inputs.toml", "populations.inputs.toml", "full.inputs.toml", "other.inputs.toml"]);

    // The page now has that layout.
    await expect(page.getByTestId("view-layout")).toContainText("mine.view.toml");
    await expect(page.getByTestId("view-layout")).not.toContainText("modified");
  });
});
