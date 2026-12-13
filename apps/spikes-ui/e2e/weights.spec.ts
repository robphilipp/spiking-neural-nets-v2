import { expect, test } from "@playwright/test";
import { addBackground } from "./helpers";

test("the weights panel follows learning across the whole network", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "line-sensor-layers-wta", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "input-", hz: 40 });
  await page.getByTestId("build").click();
  await expect(page.getByText("69 neurons")).toBeVisible();

  const panel = page.getByTestId("weights");
  await expect(panel).toContainText("Synapse weights");
  await expect(panel).toContainText("871"); // every synapse is listed
  await expect(panel).toContainText("No weight has changed yet");
  await expect(panel.getByTestId("weight-histogram")).toBeVisible();

  await page.getByTestId("start").click();
  // STDP changes weights as the network runs; the panel counts them and the histogram spreads.
  await expect(panel).not.toContainText("No weight has changed yet", { timeout: 10_000 });
  const changed = panel.getByText("Changed since build").locator("..");
  await expect(changed).toContainText(/[1-9]/);
  await expect(panel.getByTestId("weight-trend").locator("canvas, svg").first()).toBeVisible();
  // Its own header has the layout's edit button, which opens the editor at this chart.
  await panel.getByTestId("view-chart-edit").click();
  await expect(page.getByTestId("layout-editor")).toBeVisible();
  await page.getByTestId("layout-close").click();
  // The trend's legend: a row, one entry per line; hovering one highlights it (and its line), the others fade.
  const entries = panel.getByTestId("weight-legend").locator("[data-series]");
  await expect(entries).toHaveText(["mean", "median", "10th percentile", "90th percentile"]);
  await entries.nth(1).hover();
  await expect(entries.nth(1)).toHaveCSS("font-weight", "700");
  await expect(entries.nth(0)).toHaveCSS("opacity", "0.35");
  await page.mouse.move(0, 0);
  await expect(entries.nth(0)).toHaveCSS("opacity", "1");
  await page.waitForTimeout(1500);
  await page.screenshot({ path: "test-results/shadcn-run.png", fullPage: true });
  await page.getByTestId("stop").click();

  // Dark mode follows the setting.
  await page.getByTestId("nav-settings").click();
  await page.getByLabel("Dark").check();
  await expect(page.locator("html")).toHaveClass(/dark/);
  await page.getByTestId("nav-run").click();
  await page.getByTestId("start").click();
  await expect(page.getByTestId("raster").locator("canvas, svg").first()).toBeVisible();
  await page.waitForTimeout(1500);
  await page.screenshot({ path: "test-results/shadcn-run-dark.png", fullPage: true });
  await page.getByTestId("stop").click();
});
