import { expect, test } from "@playwright/test";

test("the channel chart selects channels; hovering a line lights its neuron, and hovering a neuron in the 3D view highlights its line", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByTestId("state")).toHaveText("ready");

  await page.getByTestId("nav-inputs").click();
  await page.getByTestId("add-signal").click();
  await page.getByTestId("target-neurons").getByRole("radio", { name: "Regex" }).click();
  await page.getByLabel("Target neurons", { exact: true }).fill("^hidden-[34]");
  await expect(page.getByTestId("channel-count")).toHaveText("10 of 10");

  // Ranges and lists.
  await page.getByTestId("channel-select").fill("0-2, 7");
  await expect(page.getByTestId("channel-count")).toHaveText("4 of 10");
  await page.getByTestId("channel-select").fill("x");
  await expect(page.getByText("isn't a channel or a range")).toBeVisible();
  // The pick-list rewrites the text.
  await page.getByTestId("channel-select").fill("");
  await page.getByTestId("channel-pick").click();
  await page.getByTestId("channel-pick-list").getByRole("checkbox").nth(3).click();
  await expect(page.getByTestId("channel-select")).toHaveValue("0-2, 4-");
  await page.keyboard.press("Escape");

  // Hovering a line describes its channel and lights the neuron it drives.
  const preview = page.getByTestId("preview").locator("canvas").first();
  await preview.scrollIntoViewIfNeeded();
  const box = (await preview.boundingBox())!;
  const tip = page.getByTestId("channel-tip");
  // The signal is constant over most of the window, so a vertical scan finds a line.
  for (let y = box.y + 10; y < box.y + box.height - 40 && !(await tip.count()); y += 3) {
    await page.mouse.move(box.x + box.width * 0.6, y);
    await page.waitForTimeout(30);
  }
  await expect(tip).toContainText(/Channel \d+ of 10/);
  await expect(tip).toContainText("Drives hidden-");
  await expect(page.getByTestId("targets-view")).toHaveAttribute("data-lit", /^\d+$/);
  await page.mouse.move(box.x + box.width / 2, box.y - 30);
  await expect(tip).toHaveCount(0);
  await expect(page.getByTestId("targets-view")).toHaveAttribute("data-lit", "");

  // And the other way: hovering a neuron in the 3D view draws its channel's line thicker and names the channel.
  const view = page.getByTestId("targets-view").getByTestId("network-3d");
  await view.scrollIntoViewIfNeeded();
  const vb = (await view.boundingBox())!;
  const neuronTip = page.getByTestId("neuron-tooltip");
  let found = false;
  for (let i = 0; i < 120 && !found; i++) {
    const at = await page.evaluate((n) => (window as unknown as { __spikes3d: { project: (i: number) => { x: number; y: number } } }).__spikes3d.project(n), i);
    await page.mouse.move(vb.x + at.x, vb.y + at.y);
    await page.waitForTimeout(40);
    found = (await neuronTip.count()) > 0 && ((await neuronTip.textContent()) ?? "").includes("Driven by channel");
  }
  expect(found).toBe(true);
  await expect(page.getByTestId("preview")).toHaveAttribute("data-hovered", /^\d+$/);
  await page.mouse.move(vb.x + vb.width / 2, vb.y + vb.height + 200);
  await expect(page.getByTestId("preview")).toHaveAttribute("data-hovered", "");
});
