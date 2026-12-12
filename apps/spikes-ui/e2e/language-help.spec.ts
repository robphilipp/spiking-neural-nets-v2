import { expect, test } from "@playwright/test";

test("the Network page's Language help button opens the language reference in a drawer", async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await page.goto("/");
  await page.getByTestId("nav-network").click();
  await page.getByTestId("network-help").click();

  const drawer = page.getByTestId("help-drawer");
  const body = page.getByTestId("help-body");
  await expect(drawer).toBeVisible();
  await expect(page.getByTestId("help-title")).toHaveText("The network language");
  await expect(body.getByRole("heading", { name: "The network language", level: 1 })).toBeVisible();
  // It opens 3/4 of the window wide.
  expect(Math.round((await drawer.boundingBox())!.width)).toBe(1050);

  // The model's equations are typeset.
  expect(await body.locator(".katex-display").count()).toBeGreaterThan(20);
  await expect(body.locator(".katex-error")).toHaveCount(0);

  // The generated reference: a table for each record, with defaults.
  const neuron = body.locator("h3", { hasText: "Record: neuronSettings" });
  await expect(neuron).toHaveCount(1);
  await expect(body.locator("table").filter({ hasText: "refractory_period" })).toContainText("20 ms");

  // The contents go to a heading; a link in the page goes to its target; Back returns.
  await page.getByTestId("help-contents").click();
  await page.getByTestId("help-toc").getByRole("button", { name: "Learning rules", exact: true }).click();
  await expect(body.getByRole("heading", { name: "Learning rules", level: 2 })).toBeInViewport();
  // Headings with code and underscores in them too (the contents' anchors must match the page's).
  for (const name of ["stdp_hard and stdp_soft", "stdp_alpha", "istdp"]) {
    await page.getByTestId("help-toc").getByRole("button", { name, exact: true }).click();
    await expect(body.getByRole("heading", { name, level: 3 })).toBeInViewport();
  }
  await page.getByTestId("help-toc").getByRole("button", { name: "Learning rules", exact: true }).click();
  await body.locator('a[href="#record-neuronsettings"]').first().click();
  await expect(neuron).toBeInViewport();
  await page.getByTestId("help-back").click();
  await expect(body.getByRole("heading", { name: "Learning rules", level: 2 })).toBeInViewport();

  // Clicking outside doesn't close it (it's for reading alongside the editor); Close does.
  await page.mouse.click(100, 450);
  await expect(drawer).toBeVisible();
  await page.getByTestId("help-close").click();
  await expect(drawer).toHaveCount(0);
});
