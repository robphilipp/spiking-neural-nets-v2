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

type Point = [number, number, number];
interface View {
  hoverLines: () => Point[][];
  projectPoint: (p: Point) => { x: number; y: number };
  pieces: () => [number, number];
  project: (neuron: number) => { x: number; y: number };
}

test("connections bend to stay inside the shape, and pointing at one tells its length and delay", async ({ page }) => {
  await open(page, "bent-tube");
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("624 connections");
  await page.getByTestId("network-view-panel").scrollIntoViewIfNeeded();
  // More pieces than connections: some are bent.
  const pieces = () => page.evaluate(() => (window as unknown as { __spikes3d: View }).__spikes3d.pieces());
  await expect.poll(async () => (await pieces())[0]).toBeGreaterThan(624);
  const box = (await page.getByTestId("network-3d").boundingBox())!;

  // The ways out of start-0: one goes all along the tube to the end, by some corners.
  const at = await page.evaluate(() => (window as unknown as { __spikes3d: View }).__spikes3d.project(0));
  await page.mouse.move(box.x + at.x, box.y + at.y);
  await expect(page.getByTestId("neuron-tooltip")).toBeVisible();
  const lines = () => page.evaluate(() => (window as unknown as { __spikes3d: View }).__spikes3d.hoverLines());
  await expect.poll(async () => (await lines()).some((l) => l.at(-1)![0] === 320 && l.length > 2)).toBe(true);
  await page.screenshot({ path: "test-results/shape-ways.png" });
  const way = (await lines()).find((l) => l.at(-1)![0] === 320)!;

  // Pick the neuron, so only its connections are pointed at; and point at places along the way.
  await page.mouse.click(box.x + at.x, box.y + at.y);
  await expect.poll(async () => (await pieces())[1]).toBeGreaterThan(0);
  const tooltip = page.getByTestId("connection-tooltip");
  await expect(async () => {
    for (const f of [0.35, 0.5, 0.65]) {
      const k = Math.min(way.length - 2, Math.floor(f * (way.length - 1)));
      const [a, b] = [way[k]!, way[k + 1]!];
      const middle = a.map((x, d) => (x + b[d]!) / 2) as Point;
      const p = await page.evaluate((m) => (window as unknown as { __spikes3d: View }).__spikes3d.projectPoint(m), middle);
      await page.mouse.move(box.x + p.x, box.y + p.y);
      if (await tooltip.isVisible()) break;
      await page.waitForTimeout(100);
    }
    await expect(tooltip).toBeVisible({ timeout: 500 });
  }).toPass({ timeout: 10_000 });
  await expect(tooltip).toContainText(/start-\d+ → end-\d+/);
  await expect(tooltip).toContainText(/Length\s*3[2-9]\d\.\d µm/);
  await expect(tooltip).toContainText(/Straight line\s*3\d\d\.\d µm/);
  await expect(tooltip).toContainText(/Delay\s*1\.[12]\d\d ms/); // 0.5 ms, and some 350 µm at 0.5 m/s
  expect(await lines()).toHaveLength(1);
  await page.screenshot({ path: "test-results/shape-connection.png" });
  await page.mouse.move(box.x + 5, box.y + 5);
  await expect(tooltip).toBeHidden();
});

test("a network without a shape has no switch for it", async ({ page }) => {
  await open(page, "pinned-nodes");
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("220 neurons");
  await expect.poll(() => shape(page)).toBe(null);
  await expect(page.getByTestId("network-view-shape")).toHaveCount(0);
});

test("a body written as formulas is drawn, and a mistake in one is marked where it is", async ({ page }) => {
  await open(page, "wavy-body");
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("160 neurons");
  await expect.poll(async () => (await shape(page))?.visible).toBe(true);
  // 600 µm long, and a little beyond (its ends are blunt); the wave and the body's width reach some 100 µm to each side.
  const { min, max } = (await shape(page))!;
  expect(min[0]).toBeLessThan(-3);
  expect(min[0]).toBeGreaterThan(-12);
  expect(max[0]! - 600).toBeCloseTo(-min[0]!, 1);
  expect(max[1]).toBeGreaterThan(90);
  expect(max[1]).toBeLessThan(101);
  await page.waitForTimeout(300);
  await page.screenshot({ path: "test-results/shape-formulas.png" });

  await page.locator(".monaco-editor").first().click();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.insertText('(\nshape=(tube=(x="600*s", y="60*sine(s)", radius=20)),\nneurons=[(name=a, position=[0, 0, 0])],'); // (the editor adds the last parenthesis)
  await page.getByTestId("network-view-update").click();
  await expect(page.getByTestId("network-view-status")).toContainText("1 error(s)");
  const underlined = (await page.locator(".monaco-editor .squiggly-error").first().boundingBox())!;
  const help = page.locator(".monaco-hover").filter({ hasText: "sine" }).first();
  await expect(async () => {
    await page.mouse.move(0, 0);
    await page.mouse.move(underlined.x + underlined.width / 2, underlined.y + underlined.height / 2, { steps: 3 });
    await expect(help).toContainText("unknown name 'sine' (use s, pi, or a function like sin", { timeout: 1500 });
  }).toPass({ timeout: 10_000 });
  await page.screenshot({ path: "test-results/shape-formula-error.png" });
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
