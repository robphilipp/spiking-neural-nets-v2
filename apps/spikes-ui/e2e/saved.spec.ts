import { expect, test } from "@playwright/test";
import { addBackground } from "./helpers";

test("save a run while it goes on or is paused, then continue it from the Recordings page", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "reward", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");

  // Run with background input for a while; save it as it goes on, and where it waits.
  await addBackground(page, { neurons: "in-", hz: 20, mv: 6 });
  await page.getByTestId("build").click();
  await expect(page.getByText("3 neurons")).toBeVisible();
  await expect(page.getByTestId("save-run")).toBeEnabled();
  await page.getByTestId("start").click();
  const note = async () => Number((await page.getByTestId("saved-note").textContent())!.match(/Saved at (\d+\.\d\d) s/)![1]);
  await page.waitForTimeout(500);
  await page.getByTestId("save-run").click();
  await expect(page.getByTestId("saved-note")).toContainText(/Saved at \d+\.\d\d s/);
  await expect(page.getByTestId("state")).toHaveText("running");
  const savedRunning = await note();
  await page.waitForTimeout(500);
  await page.getByTestId("pause").click();
  await expect(page.getByTestId("state")).toHaveText("paused");
  await page.getByTestId("save-run").click(); // saved where it waits; it stays paused
  await expect(page.getByTestId("state")).toHaveText("paused");
  await expect.poll(note).toBeGreaterThan(savedRunning + 0.3);
  const savedAt = await note();
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");

  // It's listed with the recordings; continue it: a new session, ready at the saved time.
  await page.getByTestId("nav-recordings").click();
  const saved = page.getByTestId("saved-run").first();
  await expect(saved).toContainText(`at ${savedAt.toFixed(2)} s`);
  await saved.getByTestId("continue-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(page.getByText("3 neurons")).toBeVisible();
  const simulated = async () => Number((await page.getByTestId("timing").textContent())!.match(/Simulated time\s*([\d.]+) s/)![1]);
  // (Shown to 0.1 s here, and to 0.01 s above.)
  await expect.poll(async () => Math.abs((await simulated()) - savedAt), { timeout: 5000 }).toBeLessThan(0.056);
  await page.getByTestId("start").click();
  await expect(page.getByTestId("timing")).toContainText(/Spikes\s*[1-9][\d,]*\s*\/\s*s/, { timeout: 5000 });
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
});

test("a run saves itself every so often, and goes on", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "reward", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "in-", hz: 20, mv: 6 });
  await page.getByTestId("build").click();
  await expect(page.getByText("3 neurons")).toBeVisible();

  // Off at first. Switched on during a run, it applies at once.
  const minutes = page.getByTestId("moments").getByLabel("Minutes");
  await expect(page.getByTestId("moments")).toContainText("Save every 10 min");
  await expect(minutes).toBeHidden();
  await page.getByTestId("start").click();
  await page.getByTestId("auto-save").click();
  await expect(minutes).toHaveValue("10");
  await minutes.fill("0.1"); // 6 s
  const at = async () => Number((await page.getByTestId("saved-itself").textContent({ timeout: 100 }).catch(() => ""))?.match(/Saved at (\d+\.\d\d) s/)?.[1] ?? 0);
  await expect.poll(at, { timeout: 20_000 }).toBeGreaterThan(1);
  await expect(page.getByTestId("state")).toHaveText("running");
  const first = await at();
  await expect.poll(at, { timeout: 20_000 }).toBeGreaterThan(first + 3);
  const last = await at();
  await page.getByTestId("auto-save").click();
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");

  // They're listed as made by the run itself; the last can be continued.
  await page.getByTestId("nav-recordings").click();
  const saved = page.getByTestId("saved-run").first();
  await expect(saved).toContainText(`at ${last.toFixed(2)} s`);
  await expect(saved.getByTestId("saved-automatically")).toBeVisible();
  await saved.getByTestId("continue-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(page.getByText("3 neurons")).toBeVisible();
});
