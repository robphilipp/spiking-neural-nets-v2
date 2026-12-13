import { expect, type Page, test } from "@playwright/test";
import { FOLDER, openAndBuild, rateOf, written } from "./viewFixtures";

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

test("the Text tab applies valid text, shows errors, and Save writes the text as typed", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await editor(page).getByTestId("layout-tab-text").click();
  const text = editor(page).getByTestId("layout-text");
  const original = await text.inputValue();
  await text.fill(original.replace(/window_s = [0-9.]+/, "window_s = 2"));
  await expect(page.getByTestId("time-window")).toHaveText("2 s");
  await text.fill(`${original}\n[[chart]]\ntype = "pie"\n`);
  await expect(editor(page).getByTestId("layout-text-error")).toContainText("must be one of");
  const mine = `${original.replace(/window_s = [0-9.]+/, "window_s = 2")}\n# kept as typed\n`;
  await text.fill(mine);
  await editor(page).getByTestId("layout-save").click();
  await expect.poll(() => page.evaluate((p) => (window as any).__written[p] ?? null, `${FOLDER}/views/assemblies.view.toml`)).toBe(mine);
  await expect(page.getByTestId("view-layout")).not.toContainText("modified");
});

test("Save from the form writes the charts and groups", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await openEditor(page);
  await rateSection(page);
  await editor(page).getByTestId("layout-add-populations").click();
  await editor(page).getByTestId("layout-save").click();
  const saved = await written(page, `${FOLDER}/views/assemblies.view.toml`);
  const rate = (saved.chart as any[]).find((c) => c.type === "rate");
  expect(rate.groups.map((g: any) => g.name)).toEqual(["A", "B", "inh", "exc"]);
  expect((saved.style as any[]).some((s) => String(s.regex ?? "").startsWith("^exc$|"))).toBe(true);
});

test("with no layout yet, Save from the editor asks for a name and creates it", async ({ page }) => {
  await openAndBuild(page, "other");
  await openEditor(page);
  await editor(page).getByTestId("layout-start").click();
  await page.getByTestId("layout-start-populations").click();
  // The editor asks for the name itself (the page's own prompt would be under the drawer).
  await editor(page).getByTestId("layout-save").click();
  await editor(page).getByTestId("layout-name-input").fill("mine");
  await editor(page).getByTestId("layout-name-ok").click();
  const saved = await written(page, `${FOLDER}/views/mine.view.toml`);
  expect((saved.chart as any[]).find((c) => c.type === "rate").group_by).toBe("regex");
  await expect(page.getByTestId("view-layout")).toContainText("mine.view.toml");
});
