import { expect, test } from "@playwright/test";
import { openAndBuild } from "./viewFixtures";

// The Run page's run panel: collapsed at first (the config opens it for the other tests), and remembered.
test.use({ storageState: { cookies: [], origins: [] } });

test("the run panel starts collapsed, showing only the run controls; expanded, it shows the rest and remembers", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  const panel = page.getByTestId("run-panel");
  for (const id of ["start", "pause", "stop", "reset", "save-run"]) await expect(panel.getByTestId(id)).toBeVisible();
  for (const id of ["record", "input-file", "view-layout"]) await expect(page.getByTestId(id)).toHaveCount(0);

  await page.getByTestId("run-panel-toggle").click();
  for (const id of ["record", "input-file", "view-layout", "view-edit"]) await expect(panel.getByTestId(id)).toBeVisible();
  // Run for, speed and Record are on a line below Start.
  const start = (await panel.getByTestId("start").boundingBox())!;
  const record = (await panel.getByTestId("record").boundingBox())!;
  expect(record.y).toBeGreaterThan(start.y + start.height);

  // Remembered: after a reload, still expanded.
  await page.reload();
  await expect(page.getByTestId("connection")).toHaveText("connected");
  expect(await page.evaluate(() => localStorage.getItem("spikes.runPanelCollapsed"))).toBe("false");
});

test("collapsed, a modified layout is noted on the run controls' line; the note opens the panel", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await page.getByTestId("run-panel-toggle").click();
  await page.getByTestId("time-window").click();
  await page.getByRole("option", { name: "5 s", exact: true }).click();
  await expect(page.getByTestId("view-layout")).toContainText("modified");
  await page.getByTestId("run-panel-toggle").click();
  await expect(page.getByTestId("run-panel-layout-note")).toHaveText("layout modified");
  await page.getByTestId("run-panel-layout-note").click();
  await expect(page.getByTestId("view-layout")).toBeVisible();
});

test("Auto slowdown is off at first, and goes with a set speed; cadence goes with it", async ({ page }) => {
  await openAndBuild(page, "assemblies");
  await page.getByTestId("run-panel-toggle").click();
  const auto = page.getByTestId("auto-slowdown");
  await expect(auto).not.toBeChecked();
  await expect(page.getByTestId("cadence")).toBeEnabled();
  await auto.check();
  await expect(page.getByTestId("cadence")).toBeEnabled();

  // As fast as possible, there's no speed to keep up with.
  const fast = page.getByLabel("As fast as possible");
  await fast.check();
  await expect(auto).toBeDisabled();
  await expect(page.getByTestId("cadence")).toBeDisabled();
  await fast.uncheck();
  await expect(auto).toBeEnabled();

  // It can be changed while the network runs.
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
  await auto.uncheck();
  await auto.check();
  await expect(page.getByTestId("state")).toHaveText("running");
  await page.getByTestId("stop").click();
});
