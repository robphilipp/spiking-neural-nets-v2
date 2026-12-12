import { expect, test } from "@playwright/test";

test("the Network page's Language help button opens the language's help pages in a drawer", async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await page.goto("/");
  await page.getByTestId("nav-network").click();
  await page.getByTestId("network-help").click();

  const drawer = page.getByTestId("help-drawer");
  const body = page.getByTestId("help-body");
  const title = page.getByTestId("help-title");
  await expect(drawer).toBeVisible();
  await expect(title).toHaveText("The network language");
  await expect(body.getByRole("heading", { name: "The network language", level: 1 })).toBeVisible();
  // It opens 3/4 of the window wide (the notes drawer's width, which it shares).
  expect(Math.round((await drawer.boundingBox())!.width)).toBe(1050);

  const open = async (testId: string) => {
    await page.getByTestId("help-contents").click();
    await page.getByTestId(testId).click();
    await expect(page.getByTestId("help-toc")).toHaveCount(0); // picking closes the dropdown
  };
  const heading = async (name: string) => {
    await page.getByTestId("help-contents").click();
    await page.getByTestId("help-toc").getByRole("menuitem", { name, exact: true }).click();
    await expect(page.getByTestId("help-toc")).toHaveCount(0); // (a click while it's closing would be ignored)
    await expect(body.getByRole("heading", { name })).toBeInViewport();
  };

  // The contents list every page in order; picking one shows it, with its equations typeset.
  await page.getByTestId("help-contents").click();
  const pages = page.getByTestId("help-toc").locator('[data-testid^="help-toc-page-"]');
  await expect(pages).toHaveText([
    /The network language/,
    /Neurons/,
    /Synapses and learning/,
    /Neuromodulation/,
    /Chart layouts/,
    /Reference: the network and placement/,
    /Reference: neuron settings/,
    /Reference: synapses, connections and learning/,
  ]);
  // Escape closes the dropdown, not the drawer.
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("help-toc")).toHaveCount(0);
  await expect(drawer).toBeVisible();
  await open("help-toc-page-neurons.md");
  await expect(title).toHaveText("The network language · Neurons");
  expect(await body.locator(".katex-display").count()).toBeGreaterThan(5);
  await expect(body.locator(".katex-error")).toHaveCount(0);

  // The current page's headings, those with code and underscores in them too (their anchors must match the page's).
  await open("help-toc-page-synapses.md");
  for (const name of ["stdp_hard and stdp_soft", "stdp_alpha", "istdp", "The learning rules"]) await heading(name);

  // A generated reference page: each record explained, with a table of its keys and their defaults.
  await open("help-toc-page-reference-neuron-settings.md");
  await expect(body.locator("h2", { hasText: "Record: neuronSettings" })).toHaveCount(1);
  await expect(body.locator("table").filter({ hasText: "refractory_period" })).toContainText("20 ms");
  await expect(body.locator(".katex-error")).toHaveCount(0);
  // A link to a record on another reference page goes there.
  await body.getByRole("link", { name: "population" }).first().click(); // (visible links only: pages visited before are kept, hidden)
  await expect(title).toHaveText("The network language · Reference: the network and placement");
  await expect(body.locator("h2", { hasText: "Record: population" })).toBeInViewport();

  // A link from the first page into the reference, and Back.
  await open("help-toc-page-README.md");
  await body.getByRole("link", { name: "the reference", exact: true }).click();
  await expect(body.locator("h2", { hasText: "Record: neuronSettings" })).toBeInViewport();
  await page.getByTestId("help-back").click();
  await expect(title).toHaveText("The network language");

  // Clicking outside doesn't close it (it's for reading alongside the editor); Close does.
  await page.mouse.click(100, 450);
  await expect(drawer).toBeVisible();
  await page.getByTestId("help-close").click();
  await expect(drawer).toHaveCount(0);
});
