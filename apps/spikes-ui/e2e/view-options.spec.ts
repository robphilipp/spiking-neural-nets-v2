import { expect, type Page, test } from "@playwright/test";
import { addBackground } from "./helpers";

// Two of the Run page's display options: the 3D view's connections, and the overview's cadence.

test.setTimeout(90_000);

async function ring(page: Page) {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "hidden", hz: 60, mv: 10 });
  await page.getByTestId("build").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
}

/** Opens the layout editor at a chart. */
async function edit(page: Page, chart: RegExp) {
  await page.getByTestId("view-edit").click();
  await page.getByTestId("layout-editor").getByTestId("layout-section-chart").filter({ hasText: chart }).first().click();
}

test("the 3D view's connections can be turned off, on the page and in the layout", async ({ page }) => {
  await ring(page);
  const shown = () => page.evaluate(() => (window as unknown as { __spikes3d?: { connectionsShown: () => boolean[] } }).__spikes3d?.connectionsShown());
  const toggle = page.getByTestId("show-connections");
  await expect.poll(shown).toEqual([true, true]);
  await page.screenshot({ path: "test-results/connections-on.png" });
  await toggle.click();
  await expect.poll(shown).toEqual([false, false]);
  await page.screenshot({ path: "test-results/connections-off.png" });
  await expect(page.getByTestId("view-layout")).toContainText("modified");

  // The full-window view has the same switch, and is without them too.
  await page.getByTestId("full-window").click();
  await expect(page.getByTestId("show-connections-full")).not.toBeChecked();
  await expect.poll(shown).toEqual([false, false]);
  await page.getByTestId("show-connections-full").click();
  await expect.poll(shown).toEqual([true, true]);
  await page.keyboard.press("Escape");
  await expect(toggle).toBeChecked();

  // The layout's setting moves the page's.
  await edit(page, /3D view/);
  await page.getByTestId("layout-connections").click();
  await expect.poll(shown).toEqual([false, false]);
  await expect(toggle).not.toBeChecked();
});

test("the 3D view's neurons can be drawn larger or smaller, on the page and in the layout", async ({ page }) => {
  await ring(page);
  const size = () => page.evaluate(() => (window as unknown as { __spikes3d?: { neuronSize: () => number } }).__spikes3d?.neuronSize());
  /** How much of the 3D view isn't its background. */
  const drawn = () =>
    page.locator("canvas[data-engine]").evaluate((c: HTMLCanvasElement) => {
      const flat = document.createElement("canvas");
      [flat.width, flat.height] = [c.width, c.height];
      const g = flat.getContext("2d")!;
      g.drawImage(c, 0, 0);
      const { data } = g.getImageData(0, 0, c.width, c.height);
      let n = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i] !== data[0] || data[i + 1] !== data[1] || data[i + 2] !== data[2]) n++;
      return n;
    });
  await page.getByTestId("show-connections").click();
  await expect.poll(size).toBe(1);
  await page.waitForTimeout(300);
  const usual = await drawn();
  await page.getByTestId("neuron-size").getByRole("slider").focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect.poll(size).toBe(2);
  await expect.poll(drawn).toBeGreaterThan(1.5 * usual);
  await expect(page.getByTestId("view-layout")).toContainText("modified");

  await edit(page, /3D view/);
  await expect(page.getByTestId("layout-neuron-size")).toHaveValue("1");
  await page.getByTestId("layout-neuron-size").fill("0.5");
  await expect.poll(size).toBe(0.5);
  await expect.poll(drawn).toBeLessThan(usual);
});

test("the overview scrolls smoothly with cadence, by itself or with the other charts", async ({ page }) => {
  await ring(page);
  await page.getByTestId("time-window").click();
  await page.getByRole("option", { name: "1 s", exact: true }).click();
  const chart = page.getByTestId("overview");
  const until = async () => Number(await chart.getAttribute("data-until-ms"));
  await page.getByTestId("start").click();
  await expect.poll(until, { timeout: 15_000 }).toBeGreaterThan(1_300);
  await expect(chart).toHaveAttribute("data-cadence", "false");

  // On in the layout, though it's off for the others.
  await edit(page, /Overview/);
  await page.getByTestId("layout-overview-cadence").click();
  await page.getByRole("option", { name: "On", exact: true }).click();
  await page.screenshot({ path: "test-results/overview-cadence-editor.png" });
  await expect(chart).toHaveAttribute("data-cadence", "true");
  await expect(page.getByTestId("cadence")).not.toBeChecked();
  await page.waitForTimeout(1_000);
  /** For each frame of a second: when, and the time shown. */
  const watch = () =>
    chart.evaluate(
      (c: HTMLElement) =>
        new Promise<Array<{ at: number; from: number; until: number; known: number }>>((done) => {
          const all: Array<{ at: number; from: number; until: number; known: number }> = [];
          const begin = performance.now();
          const look = () => {
            const at = performance.now();
            all.push({ at, from: Number(c.dataset.fromMs), until: Number(c.dataset.untilMs), known: Number(c.dataset.knownFromMs) });
            if (at < begin + 1_000) requestAnimationFrame(look);
            else done(all);
          };
          requestAnimationFrame(look);
        }),
    );
  const seen = await watch();
  const moves = seen.slice(1).filter((s, i) => s.until !== seen[i]!.until).length;
  // It moves with (nearly) every frame, never back, and always shows the whole window.
  expect(moves).toBeGreaterThan(0.8 * (seen.length - 1));
  seen.slice(1).forEach((s, i) => expect(s.until).toBeGreaterThanOrEqual(seen[i]!.until));
  for (const s of seen) expect(s.until - s.from).toBeCloseTo(1_000, 3);
  // Nor is it blank at its start.
  for (const s of seen) expect(s.known).toBeLessThanOrEqual(s.from);

  // Frozen, it holds still.
  await page.getByLabel("Freeze charts").check();
  await page.waitForTimeout(200);
  const frozen = await until();
  await page.waitForTimeout(400);
  expect(await until()).toBe(frozen);
  await page.getByLabel("Freeze charts").uncheck();
  await expect.poll(until).toBeGreaterThan(frozen + 500);

  // As the others: off, then on with them; all of the run has none.
  await page.getByTestId("layout-overview-cadence").click();
  await page.getByRole("option", { name: "As the other charts (off)" }).click();
  await expect(chart).toHaveAttribute("data-cadence", "false");
  await page.getByTestId("layout-close").click();
  await page.getByTestId("cadence").click();
  await expect(chart).toHaveAttribute("data-cadence", "true");
  await page.getByTestId("overview-whole").click();
  await expect(chart).toHaveAttribute("data-cadence", "false");
  await page.getByTestId("overview-window").click();
  await expect(chart).toHaveAttribute("data-cadence", "true");

  // Stopped, it shows all there is, and stays.
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(chart).toHaveAttribute("data-cadence", "false");
  await page.waitForTimeout(500);
  const end = await until();
  await page.waitForTimeout(500);
  expect(await until()).toBe(end);
});
