import { expect, type Page, test } from "@playwright/test";

// The network's shape in the 3D view (the bent-tube example), and what the editor says about a neuron outside it.

test.setTimeout(60_000);

const shape = (page: Page) =>
  page.evaluate(() => (window as unknown as { __spikes3d?: { shape: () => { visible: boolean; min: number[]; max: number[] } | null } }).__spikes3d?.shape());

async function open(page: Page, example: string) {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: example, exact: true }).click();
}

test("the 3D view draws the network's shape, and can leave it out", async ({ page }) => {
  await open(page, "bent-tube");
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("174 neurons");
  await expect.poll(async () => (await shape(page))?.visible).toBe(true);
  // Around the whole tube: its ends are round, 14 µm beyond the line's.
  const { min, max } = (await shape(page))!;
  expect(min[0]).toBeCloseTo(-14, 0);
  expect(max[0]).toBeCloseTo(334, 0);
  expect(max[1]).toBeCloseTo(84, 0);
  await page.waitForTimeout(300);
  await page.getByTestId("network-view-panel").screenshot({ path: "test-results/shape-preview.png" });
  await page.getByTestId("network-view-shape").click();
  await expect.poll(async () => (await shape(page))?.visible).toBe(false);

  // On the Run page, with a switch that the layout has too.
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect.poll(async () => (await shape(page))?.visible).toBe(true);
  await page.waitForTimeout(300);
  await page.screenshot({ path: "test-results/shape-run.png" });
  await page.getByTestId("show-shape").click();
  await expect.poll(async () => (await shape(page))?.visible).toBe(false);
  await expect(page.getByTestId("view-layout")).toContainText("modified");
  await page.getByTestId("view-edit").click();
  await page.getByTestId("layout-editor").getByTestId("layout-section-chart").filter({ hasText: /3D view/ }).first().click();
  await page.getByTestId("layout-shape").click();
  await page.getByTestId("layout-shape").click();
  await page.screenshot({ path: "test-results/shape-layout.png" });
});

test("a network without a shape has no switch for it", async ({ page }) => {
  await open(page, "pinned-nodes");
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("220 neurons");
  await expect.poll(() => shape(page)).toBe(null);
  await expect(page.getByTestId("network-view-shape")).toHaveCount(0);
});

test("the editor names a neuron that is outside the shape, and where it is", async ({ page }) => {
  await open(page, "bent-tube");
  await page.locator(".monaco-editor").first().click();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.insertText("(\nshape=(tube=(points=[[0, 0, 0], [100, 0, 0]], radius=10)),\nneurons=[(name=stray, position=[50, 25, 0])],"); // (the editor adds the last parenthesis)
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("1 error(s)");
  // Where it's underlined (one character), the help says what's wrong.
  const underlined = (await page.locator(".monaco-editor .squiggly-error").first().boundingBox())!;
  const help = page.locator(".monaco-hover").filter({ hasText: "stray" }).first();
  await expect(async () => {
    await page.mouse.move(0, 0);
    await page.mouse.move(underlined.x + underlined.width / 2, underlined.y + underlined.height / 2, { steps: 3 });
    await expect(help).toContainText("neuron 'stray' at [50, 25, 0] µm is outside the shape, by 15 µm", { timeout: 1500 });
  }).toPass({ timeout: 10_000 });
  await page.screenshot({ path: "test-results/shape-error.png" });
});
