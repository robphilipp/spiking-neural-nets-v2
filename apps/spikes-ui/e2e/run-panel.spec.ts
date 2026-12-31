import { expect, test } from "@playwright/test";
import { FOLDER, NETWORK, openAndBuild } from "./viewFixtures";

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

test("a time step applies to the next build, and the page says what the network does, or why it can't", async ({ page }) => {
  // (Neurons with membrane noise can't be computed in steps.)
  const quiet = NETWORK.replace("(name=pyramidal, ", "(name=pyramidal, membrane_noise=0 mV, ").replace("decay_time=10 ms, refractory_period=2 ms", "decay_time=10 ms, refractory_period=3 ms");
  await openAndBuild(page, "assemblies", { [`${FOLDER}/network.boo`]: quiet });
  const [step, build, steps] = [page.getByTestId("time-step"), page.getByTestId("build"), page.getByTestId("in-steps")];
  const choose = async (name: string) => {
    await step.click();
    await page.getByRole("option", { name, exact: true }).click();
  };
  await expect(step).toHaveText("As in the file");
  await expect(steps).toHaveCount(0);
  await choose("0.1 ms");
  await expect(build).toHaveText("Rebuild to apply");
  await build.click();
  await expect(steps).toHaveText("· steps of 0.1 ms");
  await expect(build).toHaveText("Build");
  await expect(page.getByTestId("not-in-steps")).toHaveCount(0);
  await choose("None (exact)");
  await build.click();
  await expect(steps).toHaveCount(0);
});

test("a network that can't use a time step says why", async ({ page }) => {
  await openAndBuild(page, "assemblies", { [`${FOLDER}/network.boo`]: NETWORK.replace("(\n", "(\ntime_step=0.1 ms,\n") });
  await expect(page.getByTestId("not-in-steps")).toHaveText("This network can't use a time step, so it runs exactly: 'exc' has membrane noise.");
  await expect(page.getByTestId("in-steps")).toHaveCount(0);
});
