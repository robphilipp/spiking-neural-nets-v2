import { expect, test } from "@playwright/test";

test("the channel grid shows every channel, selects ranges, and describes the one hovered while its neuron lights up", async ({ page }) => {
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

  // Hovering a row describes its channel.
  const canvas = page.getByTestId("channel-grid-canvas");
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + (box.height * 4.5) / 9); // row 4 of the 9 shown
  const tip = page.getByTestId("channel-tip");
  await expect(tip).toContainText("Channel 5 of 10");
  await expect(tip).toContainText("Drives hidden-");
  await expect(page.getByTestId("targets-view")).toHaveAttribute("data-lit", /^\d+$/); // that neuron is lit in the 3D view
  await page.mouse.move(box.x + box.width / 2, box.y - 30);
  await expect(tip).toHaveCount(0);
  await expect(page.getByTestId("targets-view")).toHaveAttribute("data-lit", "");
});
