import { expect, type Page, test } from "@playwright/test";
import { addPulse } from "./helpers";

// Bursts that a run saves by itself.

const moments = (page: Page) => page.getByTestId("moments-saved");

test("a run saves its bursts by itself, as recordings", async ({ page }) => {
  test.setTimeout(60_000);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addPulse(page, { name: "tap", neurons: "hidden", mv: 25 });
  await page.getByTestId("build").click();
  await expect(page.getByTestId("state")).toHaveText("ready");

  // Off, it asks for nothing more.
  await expect(page.getByLabel("Above (Hz)")).toHaveCount(0);
  await page.getByTestId("save-bursts").check();
  // (One spike in 100 ms is 10 Hz.)
  await page.getByLabel("Above (Hz)").fill("5");
  await page.getByTestId("moments-population").click();
  await page.getByRole("option", { name: "any population" }).click();
  await page.getByLabel("From before it (s)").fill("0.3");
  await page.getByLabel("To after it (s)").fill("1");
  await page.getByTestId("start").click();
  await expect(moments(page)).toHaveCount(0);
  await expect(page.getByTestId("state")).toHaveText("running");
  await page.waitForTimeout(600);
  await page.getByTestId("fire-tap").click();
  await expect(moments(page)).toContainText(/The burst at \d\.\d s is saved once the run is at \d\.\d s\./, { timeout: 10_000 });
  await expect(moments(page)).toContainText(/^Saved \d\.\d.\d\.\d s\.$/, { timeout: 10_000 });

  // Changed while it runs: nothing is saved any more.
  await page.getByTestId("save-bursts").uncheck();
  await expect(page.getByLabel("Above (Hz)")).toHaveCount(0);
  await page.waitForTimeout(1_200);
  await page.getByTestId("fire-tap").click();
  await page.waitForTimeout(1_500);
  await expect(moments(page)).toContainText(/^Saved \d\.\d.\d\.\d s\.$/);

  // And on again: the end of the run is the end of the moment.
  await page.getByTestId("save-bursts").check();
  await page.waitForTimeout(300);
  await page.getByTestId("fire-tap").click();
  await expect(moments(page)).toContainText("; the burst at", { timeout: 10_000 });
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(moments(page)).toContainText(/^Saved 2 moments, the last \d+\.\d+.\d+\.\d+ s\.$/);

  await page.getByTestId("nav-recordings").click();
  const saved = page.getByTestId("recording").filter({ hasText: "ring-at-" });
  await expect(saved.first()).toBeVisible();
  // It's as it was set after leaving the page.
  await page.getByTestId("nav-run").click();
  await expect(page.getByLabel("Above (Hz)")).toHaveValue("5");
});
