import { expect, type Page, test } from "@playwright/test";
import { ASSEMBLIES_VIEW, FOLDER, NETWORK, openAndBuild, PROJECT, rateOf, written } from "./viewFixtures";

// The layout editor (docs/plans/app/06-layout-editor.md): a drawer beside the Run page that edits a draft of the
// chart layout, which the page draws from as it changes; a Text tab; starting points; Save and Discard. The project
// is viewFixtures' (exc 16, inh 4; the assemblies view has rate groups A, B and inh).

test.setTimeout(90_000);

const editor = (page: Page) => page.getByTestId("layout-editor");

async function openEditor(page: Page) {
  await page.getByTestId("view-edit").click();
  await expect(editor(page)).toBeVisible();
}

/** Opens the rate chart's section in the editor. */
async function rateSection(page: Page) {
  await editor(page).getByTestId("layout-section-chart").filter({ hasText: /rate/i }).first().click();
  await expect(editor(page).getByTestId("layout-groups")).toBeVisible();
}

test("Edit layout opens the editor; a chart's pencil opens it at that chart", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await expect(editor(page).getByTestId("layout-section-chart")).toHaveText(["Excitatory cells", /Assembly rates/]);
  await editor(page).getByTestId("layout-close").click();
  await expect(editor(page)).toHaveCount(0);
  await page.getByTestId("view-chart-edit").nth(1).click();
  await expect(editor(page).getByTestId("layout-groups")).toBeVisible();
});

test("the form says what each choice picks: counts, names and overlaps", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await rateSection(page);
  await expect(editor(page).getByTestId("layout-group-size")).toHaveText(["8 neurons", "8 neurons", "4 neurons"]);
  await expect(editor(page).getByTestId("layout-group-0-summary")).toHaveText(/^8 neurons: exc-0, exc-1, exc-2, exc-3, …$/);
  // A group over all of exc overlaps A and B, and the form says so.
  await editor(page).getByTestId("layout-add-populations").click();
  await expect(editor(page).getByTestId("layout-group-size")).toHaveText(["8 neurons", "8 neurons", "4 neurons", "16 neurons"]);
  await expect(editor(page).getByTestId("layout-overlap")).toHaveCount(2);
});

test("the page follows the draft as it changes; Discard puts it back", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await rateSection(page);
  await expect(rateOf(page)).toHaveAttribute("data-series", "A,B,inh");
  await editor(page).getByTestId("layout-add-populations").click();
  // "inh" is taken already, so only exc is added, in a colour the layout doesn't use yet.
  await expect(rateOf(page)).toHaveAttribute("data-series", "A,B,inh,exc");
  const colours = (await rateOf(page).getAttribute("data-series-colors"))!.split(",");
  expect(new Set(colours).size).toBe(4);
  await expect(editor(page).getByTestId("layout-overlap")).toHaveText(["A and exc share 8 neurons, which count in both lines.", "B and exc share 8 neurons, which count in both lines."]);
  await expect(page.getByTestId("view-layout")).toContainText("modified");
  await editor(page).getByTestId("layout-discard").click();
  await expect(rateOf(page)).toHaveAttribute("data-series", "A,B,inh");
  await expect(page.getByTestId("view-layout")).not.toContainText("modified");
});

test("Start from: by population gives a rate line per population", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await editor(page).getByTestId("layout-start").click();
  await page.getByTestId("layout-start-populations").click();
  await expect(rateOf(page)).toHaveAttribute("data-series", "exc,inh");
});

/** Replaces the Text tab's whole text: select all, then paste (typed newlines would be auto-indented). */
async function setText(page: Page, text: string) {
  const box = editor(page).getByTestId("layout-text");
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.evaluate((t) => navigator.clipboard.writeText(t), text);
  await box.locator(".view-lines").click();
  await expect(box.locator(".monaco-editor.focused")).toHaveCount(1);
  await page.keyboard.press("Escape"); // (any suggestions the click opened)
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.press("ControlOrMeta+V");
  // Pasted: a short text has as many lines (the old text could contain the new text's lines); the gutter
  // renders only the lines in view, so a long one is checked by its last line (in view: the cursor's there).
  const lines = text.split("\n").length;
  if (lines <= 20) await expect(box.locator(".line-numbers")).toHaveCount(lines);
  await expect(box.locator(".view-lines")).toContainText(text.trimEnd().split("\n").at(-1)!);
}

test("the Text tab applies valid text, marks errors at their key, and Save writes the text as typed", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await editor(page).getByTestId("layout-tab-text").click();
  const monacoBox = editor(page).getByTestId("layout-text").locator(".monaco-editor");
  await expect(monacoBox).toContainText("Three assemblies");

  const mine = `${ASSEMBLIES_VIEW.trim().replace("window_s = 20", "window_s = 2")}\n# kept as typed\n`;
  await setText(page, mine);
  await expect(page.getByTestId("time-window")).toHaveText("2 s");

  // An error: shown below, and marked (squiggled) at the line of the key it names.
  await setText(page, mine.replace("max_rows = 300", "max_rows = -3"));
  await expect(editor(page).getByTestId("layout-text-error")).toContainText("max_rows");
  await expect(monacoBox.locator(".squiggly-error")).toHaveCount(1);
  await expect(page.getByTestId("time-window")).toHaveText("2 s"); // the last valid text stays applied

  await setText(page, mine);
  await expect(editor(page).getByTestId("layout-text-error")).toHaveCount(0);
  await editor(page).getByTestId("layout-save").click();
  await expect.poll(() => page.evaluate((p) => (window as any).__written[p] ?? null, `${FOLDER}/views/assemblies.view.toml`)).toBe(mine);
  await expect(page.getByTestId("view-layout")).not.toContainText("modified");
});

test("the Text tab suggests what fits where the cursor is, and explains a key on hover", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await editor(page).getByTestId("layout-tab-text").click();
  const monacoBox = editor(page).getByTestId("layout-text").locator(".monaco-editor");
  await expect(monacoBox).toContainText("Three assemblies");
  // Typing the opening quote suggests the values (as `"`, `[`, `{`, `=` and space do).
  await setText(page, "[[chart]]\ntype = ");
  await page.keyboard.type('"');
  const suggest = page.locator(".suggest-widget");
  await expect(suggest).toContainText("network3d");
  // Escape closes the suggestions, not the drawer.
  await page.keyboard.press("Escape");
  await expect(suggest).toBeHidden();
  await expect(editor(page)).toBeVisible();
  // The network's populations, in a selector.
  await setText(page, "[[style]]\nprefix = ");
  await page.keyboard.type('"');
  await expect(suggest).toContainText("inh-");
  await page.keyboard.press("Escape");
  // Hover help.
  await setText(page, "window_s = 5\n");
  await monacoBox.locator(".view-line").first().getByText("window_s").hover();
  await expect(page.locator(".monaco-hover:not(.hidden)")).toContainText("time window");
});

test("Save from the form writes the charts and groups", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await rateSection(page);
  await editor(page).getByTestId("layout-add-populations").click();
  await editor(page).getByTestId("layout-save").click();
  const saved = await written(page, `${FOLDER}/views/assemblies.view.toml`);
  const rate = (saved.chart as any[]).find((c) => c.type === "rate");
  // The chart's own groups as they were; the one added is the layout's, with a colour, listed by name.
  expect(rate.groups.map((g: any) => g.name ?? g)).toEqual(["A", "B", "inh", "exc"]);
  expect(saved.group).toEqual([{ name: "exc", regex: expect.any(String), color: expect.stringMatching(/^#/) }]);
});

test("groups are the layout's: a change reaches every chart, and leaving one out of a chart leaves the others alone", async ({ page }) => {
  const VIEW = `
[[group]]
name = "A"
regex = "^exc-[0-7]$"
color = "#111111"
[[group]]
name = "inh"
prefix = "inh-"
color = "#222222"
[[chart]]
type = "rate"
group_by = "regex"
groups = ["A", "inh"]
[[chart]]
type = "synchrony"
group_by = "regex"
groups = ["A", { name = "own", prefix = "exc-", color = "#333333" }]
`;
  await openAndBuild(page, "assemblies", { [`${FOLDER}/views/assemblies.view.toml`]: VIEW });
  const colours = async () => (await rateOf(page).getAttribute("data-series-colors"))!.split(",");
  await expect(rateOf(page)).toHaveAttribute("data-series", "A,inh");
  expect(await colours()).toEqual(["#111111", "#222222"]);
  await openEditor(page);
  const charts = editor(page).getByTestId("layout-section-chart");
  await charts.nth(1).click();
  await expect(editor(page).getByTestId("layout-group-scope")).toHaveText(["shared by 2 charts", "this chart only"]);
  // Its colour, changed in one chart, changes in the other; the chart's own group's doesn't.
  await editor(page).getByTestId("layout-group-colour").nth(0).fill("#00ff00");
  await editor(page).getByTestId("layout-group-colour").nth(1).fill("#0000ff");
  await expect.poll(colours).toEqual(["#00ff00", "#222222"]);
  await editor(page).screenshot({ path: "test-results/layout-groups-chart.png" });
  // Out of this chart only: the other keeps it, and it can be put back.
  await editor(page).getByRole("button", { name: "Remove group A" }).click();
  await expect(rateOf(page)).toHaveAttribute("data-series", "A,inh");
  await expect(editor(page).getByTestId("layout-include-group")).toHaveText(["A", "inh"]);
  await editor(page).getByTestId("layout-include-group").first().click();
  // A name in use is refused; a new one is the group's everywhere.
  await editor(page).getByTestId("layout-section-groups").click();
  const name = editor(page).getByTestId("layout-group-name").first();
  await name.fill("inh");
  await expect(editor(page).getByText("already used")).toBeVisible();
  await name.fill("first");
  await expect(rateOf(page)).toHaveAttribute("data-series", "first,inh");
  await editor(page).screenshot({ path: "test-results/layout-groups.png" });
  await editor(page).getByTestId("layout-save").click();
  const saved = await written(page, `${FOLDER}/views/assemblies.view.toml`);
  expect((saved.group as any[]).map((g) => [g.name, g.color])).toEqual([["first", "#00ff00"], ["inh", "#222222"]]);
  expect((saved.chart as any[]).map((c) => c.groups.map((g: any) => g.name ?? g))).toEqual([["first", "inh"], ["own", "first"]]);
});

test("a project's first layout can be named and saved, on the page and in the editor", async ({ page }) => {
  // (With no [[views]] at all, opening the form once blanked the page.)
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await openAndBuild(page, "other", { [`${FOLDER}/project.toml`]: PROJECT.slice(0, PROJECT.indexOf("[[views]]")) });
  await openEditor(page);
  await editor(page).getByTestId("layout-save").click();
  await expect(editor(page).getByTestId("layout-new-name")).toBeVisible();
  await editor(page).getByRole("button", { name: "Cancel" }).click();
  await editor(page).getByTestId("layout-close").click();
  await page.getByTestId("view-save").click();
  // (One network: nothing to choose.)
  await expect(page.getByTestId("view-networks")).toHaveCount(0);
  await page.getByTestId("view-name").fill("first");
  await page.getByTestId("view-name-ok").click();
  await expect(page.getByTestId("view-layout")).toContainText("first.view.toml");
  expect((await written(page, `${FOLDER}/project.toml`)).views).toEqual([{ network: "network.boo", inputs: "other.inputs.toml", file: "views/first.view.toml" }]);
  expect(errors).toEqual([]);
});

test("in a project with several networks, a new layout is for any of them, one, or a pattern", async ({ page }) => {
  const project = PROJECT.slice(0, PROJECT.indexOf("[[views]]")).replace('network = "network.boo"', 'networks = ["network.boo", "network-2.boo", "big.boo"]');
  const files = { [`${FOLDER}/project.toml`]: project, [`${FOLDER}/network-2.boo`]: NETWORK, [`${FOLDER}/big.boo`]: NETWORK };
  await openAndBuild(page, "other", files);
  await page.getByTestId("view-save").click();
  await page.getByTestId("view-name").fill("all");
  const note = page.getByTestId("view-networks-note");
  await expect(note).toHaveText("On 3 networks: network.boo, network-2.boo, big.boo, and any added later.");
  await page.getByTestId("view-networks").click();
  await page.getByRole("option", { name: /networks like it/ }).click();
  await page.getByTestId("view-networks-pattern").fill("big*");
  await expect(note).toContainText("doesn't match network.boo");
  await expect(page.getByTestId("view-name-ok")).toBeDisabled();
  await page.getByTestId("view-networks-pattern").fill("network*");
  await expect(note).toHaveText("On 2 networks: network.boo, network-2.boo.");
  await page.getByTestId("view-networks").click();
  await page.getByRole("option", { name: "on any network" }).click();
  await page.getByTestId("view-name-ok").click();
  const saved = await written(page, `${FOLDER}/project.toml`);
  expect(saved.views).toEqual([{ network: "*", inputs: "other.inputs.toml", file: "views/all.view.toml" }]);
});

test("with no layout yet, Save from the editor asks for a name and creates it", async ({ page }) => {
  await openAndBuild(page, "other");
  await openEditor(page);
  await editor(page).getByTestId("layout-start").click();
  await page.getByTestId("layout-start-populations").click();
  // The editor asks for the name itself (the page's own prompt would be under the drawer).
  await editor(page).getByTestId("layout-save").click();
  await editor(page).getByTestId("layout-new-name").fill("mine");
  await editor(page).getByTestId("layout-new-name-ok").click();
  const saved = await written(page, `${FOLDER}/views/mine.view.toml`);
  expect((saved.chart as any[]).find((c) => c.type === "rate").group_by).toBe("regex");
  await expect(page.getByTestId("view-layout")).toContainText("mine.view.toml");
});

test("a layout file that doesn't load: Fix opens its own text with the error marked; fixing and saving it loads it", async ({ page }) => {
  const broken = '# my rate chart\n[[chart]]\ntype = "pie"\n';
  await openAndBuild(page, "full", { [`${FOLDER}/views/full.view.toml`]: broken });
  await expect(page.getByTestId("view-error")).toContainText("chart[1].type must be one of");
  await page.getByTestId("view-error-fix").click();
  // The Text tab, on the file's own text (its comment too), with the error below and squiggled at `type`.
  const box = editor(page).getByTestId("layout-text");
  await expect(box.locator(".view-lines")).toContainText("# my rate chart");
  await expect(editor(page).getByTestId("layout-text-error")).toContainText("must be one of");
  await expect(box.locator(".squiggly-error")).toHaveCount(1);
  const fixed = broken.replace('"pie"', '"rate"');
  await setText(page, fixed);
  await expect(editor(page).getByTestId("layout-text-error")).toHaveCount(0);
  await expect(rateOf(page)).toBeVisible();
  await editor(page).getByTestId("layout-save").click();
  await expect.poll(() => page.evaluate((p) => (window as any).__written[p] ?? null, `${FOLDER}/views/full.view.toml`)).toBe(fixed);
  await expect(page.getByTestId("view-error")).toHaveCount(0);
  await expect(editor(page)).toBeVisible();
});

test("a new layout's scope: this input file, a pattern, or any; the form says which files that is", async ({ page }) => {
  // "other" has no layout; assemblies, populations and full have theirs.
  await openAndBuild(page, "other");
  await page.getByTestId("view-save").click();
  await page.getByTestId("view-name").fill("everything");
  const note = page.getByTestId("view-scope-note");
  await expect(note).toHaveText("Applies to 1 input file: other.inputs.toml.");

  // A pattern: one that misses the selected input file can't be saved.
  await page.getByTestId("view-scope").click();
  await page.getByRole("option", { name: /like it/ }).click();
  await page.getByTestId("view-scope-pattern").fill("full*");
  await expect(note).toContainText("doesn't match other.inputs.toml");
  await expect(page.getByTestId("view-name-ok")).toBeDisabled();

  // Any input file: the others keep their layouts, and the form says so.
  await page.getByTestId("view-scope").click();
  await page.getByRole("option", { name: "for any input file" }).click();
  await expect(note).toContainText("Applies to 1 input file: other.inputs.toml, and any added later.");
  await expect(note).toContainText("assemblies.inputs.toml, populations.inputs.toml, full.inputs.toml keep their layout");
  await page.getByTestId("view-name-ok").click();
  const project = await written(page, `${FOLDER}/project.toml`);
  expect((project.views as any[]).at(-1)).toEqual({ network: "network.boo", inputs: "*", file: "views/everything.view.toml" });
  await expect(page.getByTestId("view-layout")).toContainText("everything.view.toml");
});

test("in every section, the controls side by side line up, whatever text a field has below it", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  // The rows' inputs, selects, colours and unlabelled cells: their vertical centres, per visual line, within 1 px.
  const spreads = () =>
    editor(page).evaluate((root) =>
      [...root.querySelectorAll(".items-start")].flatMap((row) => {
        const centres = [...row.querySelectorAll('input:not([type="checkbox"]), [data-slot="select-trigger"], .h-8')]
          .filter((el) => el.closest(".items-start") === row && (el as HTMLElement).offsetParent !== null && !(el.tagName === "INPUT" && el.closest(".h-8")))
          .map((el) => el.getBoundingClientRect())
          .map((b) => b.top + b.height / 2)
          .sort((a, b) => a - b);
        const lines: number[][] = [];
        for (const c of centres) {
          const line = lines.find((l) => Math.abs(l[0]! - c) < 12);
          if (line) line.push(c);
          else lines.push([c]);
        }
        return lines.map((l) => l.at(-1)! - l[0]!).filter((d) => d > 1);
      }),
    );
  const sections = editor(page).getByTestId(/^layout-section-/);
  for (let i = 0; i < (await sections.count()); i++) {
    await sections.nth(i).click();
    expect(await spreads(), (await sections.nth(i).textContent()) ?? "").toEqual([]);
  }
  // With a pattern's error under a group's selector, and a limit under Height.
  await rateSection(page);
  await editor(page).getByTestId("layout-group-0-match").locator("input").fill("(");
  await editor(page).getByLabel("Height (px)").fill("5");
  await expect(editor(page).getByText("a whole number, at least 40")).toBeVisible();
  expect(await spreads()).toEqual([]);
  // The error shows once (in the field, not again in the summary).
  await expect(editor(page).getByText(/not a regular expression/)).toHaveCount(1);
});

test("a chart's legend layout and position: chosen in the form, saved as a legend table", async ({ page }) => {
  await openAndBuild(page, "assemblies"); // its layout has legend = true
  await openEditor(page);
  // The layout's own, in General: the usual, row and below.
  await expect(editor(page).getByTestId("layout-legend-position")).toContainText("Below the chart (usual)");
  await rateSection(page);
  await editor(page).getByTestId("layout-chart-legend-layout").click();
  await page.getByRole("option", { name: "In a column", exact: true }).click();
  await editor(page).getByTestId("layout-chart-legend-position").click();
  await page.getByRole("option", { name: "Right of the chart", exact: true }).click();
  await editor(page).getByTestId("layout-save").click();
  const saved = await written(page, `${FOLDER}/views/assemblies.view.toml`);
  expect((saved.chart as any[]).find((c) => c.type === "rate").legend).toEqual({ layout: "column", position: "right" });
  expect(saved.legend).toBe(true);
});

test("the editor's Save is off while the page matches the layout file, and on once something changes", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  const save = editor(page).getByTestId("layout-save");
  await expect(save).toBeDisabled();
  await expect(save).toHaveAttribute("title", "No changes to save: the page matches views/assemblies.view.toml");
  await rateSection(page);
  await editor(page).getByTestId("layout-add-populations").click();
  await expect(save).toBeEnabled();
  await editor(page).getByTestId("layout-discard").click();
  await expect(save).toBeDisabled();
});
