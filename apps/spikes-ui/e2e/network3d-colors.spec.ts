import { expect, type Page, test } from "@playwright/test";
import { FOLDER, openAndBuild, written } from "./viewFixtures";

// The 3D view's colours (viewFixtures' project: exc 16, inh 4). "Colour" in its header: Type (excitatory and
// inhibitory in their own colours), Layout (the layout's colour rules, the first that matches; others grey) or
// Population; in the last two, inhibitory neurons are rings. It starts from the layout's network3d color_by, counts
// towards "modified", and Save layout writes it back.

test.setTimeout(90_000);

const colorBy = (page: Page) => page.getByTestId("color-by");

async function pick(page: Page, label: string) {
  await colorBy(page).click();
  await page.getByRole("option", { name: label, exact: true }).click();
  await expect(colorBy(page)).toHaveText(label);
}

test("the 3D view takes the layout's colours, and the choice is a page setting the layout saves", async ({ page }) => {
  // The "full" layout colours its 3D view by its rules (exc- blue, inh- red).
  await openAndBuild(page, "full");
  await expect(colorBy(page)).toHaveText("Layout");
  const key = page.getByTestId("color-key");
  await expect(key).toContainText("excitatory");
  await expect(key).toContainText("inhibitory");
  // An entry per colour rule (named by the series it colours, else by its selector); every neuron here matches one,
  // so there's no "no colour rule" entry.
  await expect(key.getByTestId("view-legend-item")).toHaveText(["starts with exc-", "starts with inh-", "excitatory", "inhibitory"]);
  await expect(page.getByTestId("view-layout")).not.toContainText("modified");

  // By type: the usual colours, no key; the page differs from the layout.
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

test("without colour rules, Layout can't be chosen", async ({ page }) => {
  await openAndBuild(page, "other"); // the default layout: no colour rules
  await expect(colorBy(page)).toHaveText("Type");
  await expect(page.getByTestId("color-key")).toHaveCount(0);
  await colorBy(page).click();
  await expect(page.getByRole("option", { name: "Layout", exact: true })).toBeDisabled();
});
