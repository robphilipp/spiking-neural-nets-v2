import { expect, type Page, test } from "@playwright/test";
import { FOLDER, openAndBuild, written } from "./viewFixtures";

// The 3D view's colors (viewFixtures' project: exc 16, inh 4). "Color" in its header: Type (excitatory and
// inhibitory in their own colors), Layout (the layout's color rules, the first that matches; others gray),
// Population or Sets (the network's); in all but the first, inhibitory neurons are rings. It starts from the layout's network3d color_by, counts
// towards "modified", and Save layout writes it back.

test.setTimeout(90_000);

const colorBy = (page: Page) => page.getByTestId("color-by");

async function pick(page: Page, label: string) {
  await colorBy(page).click();
  await page.getByRole("option", { name: label, exact: true }).click();
  await expect(colorBy(page)).toHaveText(label);
}

test("the 3D view takes the layout's colors, and the choice is a page setting the layout saves", async ({ page }) => {
  // The "full" layout colors its 3D view by its rules (exc- blue, inh- red).
  await openAndBuild(page, "full");
  await expect(colorBy(page)).toHaveText("Layout");
  const key = page.getByTestId("color-key");
  await expect(key).toContainText("excitatory");
  await expect(key).toContainText("inhibitory");
  // An entry per color rule (named by the series it colors, else by its selector); every neuron here matches one,
  // so there's no "no color rule" entry.
  await expect(key.getByTestId("view-legend-item")).toHaveText(["starts with exc-", "starts with inh-", "excitatory", "inhibitory"]);
  await expect(page.getByTestId("view-layout")).not.toContainText("modified");

  // By type: the usual colors, no key; the page differs from the layout.
  await pick(page, "Type");
  await expect(key).toHaveCount(0);
  await expect(page.getByTestId("view-layout")).toContainText("modified");

  // By population: a key naming each.
  await pick(page, "Population");
  const items = key.getByTestId("view-legend-item");
  await expect(items).toHaveText(["exc", "inh", "excitatory", "inhibitory"]);
  // Hovering an entry picks out its neurons in the view; the key fades the other entries.
  await items.nth(1).hover();
  await expect(items.nth(1)).toHaveAttribute("data-hovered", "true");
  await expect(items.nth(0)).toHaveCSS("opacity", "0.35");
  await page.mouse.move(0, 0);
  await expect(items.nth(1)).not.toHaveAttribute("data-hovered", "true");

  // Revert goes back to the layout's; Save writes the page's choice.
  await page.getByTestId("view-revert").click();
  await expect(colorBy(page)).toHaveText("Layout");
  await pick(page, "Population");
  await page.getByTestId("view-save").click();
  const saved = await written(page, `${FOLDER}/views/full.view.toml`);
  expect((saved.chart as any[]).find((c) => c.type === "network3d")).toMatchObject({ color_by: "population" });
  await expect(page.getByTestId("view-layout")).not.toContainText("modified");
});

test("without color rules, Layout can't be chosen", async ({ page }) => {
  await openAndBuild(page, "other"); // the default layout: no color rules
  await expect(colorBy(page)).toHaveText("Type");
  await expect(page.getByTestId("color-key")).toHaveCount(0);
  await colorBy(page).click();
  await expect(page.getByRole("option", { name: "Layout", exact: true })).toBeDisabled();
});

test("the full-window 3D view has the same Color choice and key", async ({ page }) => {
  await openAndBuild(page, "full");
  await page.getByTestId("full-window").click();
  const full = page.getByTestId("full-window-view");
  await expect(full).toBeVisible();
  const choice = full.getByTestId("color-by-full");
  await expect(choice).toHaveText("Layout");
  await expect(full.getByTestId("color-key-full")).toContainText("excitatory");
  // Changing it there changes the page's choice (one setting, both views).
  await choice.click();
  await page.getByRole("option", { name: "Population", exact: true }).click();
  await expect(choice).toHaveText("Population");
  await expect(full.getByTestId("color-key-full").getByTestId("view-legend-item")).toHaveText(["exc", "inh", "excitatory", "inhibitory"]);
  await choice.click();
  await page.getByRole("option", { name: "Type", exact: true }).click();
  await expect(full.getByTestId("color-key-full")).toHaveCount(0);
  await page.getByTestId("exit-full-window").click();
  await expect(colorBy(page)).toHaveText("Type");
});

test("the 3D view can be colored by the network's sets", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "nemotode", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await pick(page, "Sets");
  // Its sets overlap (nociceptive neurons are sensory, too): every set colors some neuron, and is in the key.
  const items = page.getByTestId("color-key").getByTestId("view-legend-item");
  for (const name of ["sensory", "nociceptive", "command_interneurons", "forward_motor", "backward_motor", "pharynx"]) await expect(items.getByText(name, { exact: true })).toHaveCount(1);
  await expect(items.last()).toHaveText("inhibitory");
  await items.getByText("motor", { exact: true }).hover();
  await expect(items.getByText("motor", { exact: true })).toHaveAttribute("data-hovered", "true");
  await page.mouse.move(0, 0);

  // In the full window, the key has room, though it takes several lines.
  await page.getByTestId("show-connections").click();
  await page.getByTestId("full-window").click();
  const key = page.getByTestId("color-key-full");
  await expect(key).toBeVisible();
  const box = (await key.boundingBox())!;
  expect(box.y + box.height).toBeLessThanOrEqual(page.viewportSize()!.height);
  await page.screenshot({ path: "test-results/sets-full.png" });
});

test("without sets, Sets can't be chosen", async ({ page }) => {
  await openAndBuild(page, "other");
  await colorBy(page).click();
  await expect(page.getByRole("option", { name: "Sets", exact: true })).toBeDisabled();
});
