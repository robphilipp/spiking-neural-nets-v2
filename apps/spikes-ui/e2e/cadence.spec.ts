import { expect, type Locator, type Page, test } from "@playwright/test";
import { addBackground } from "./helpers";

const look = async (chart: Locator) => (await chart.screenshot({ animations: "disabled" })).toString("base64");

/** Every live chart holds still: two pictures a second apart are the same. */
async function still(page: Page) {
  await page.mouse.move(0, 0);
  for (const id of ["raster", "rate", "weight-trend"]) {
    const chart = page.getByTestId(id);
    await expect
      .poll(async () => {
        const a = await look(chart);
        await page.waitForTimeout(1000);
        return a === (await look(chart));
      }, { message: id, timeout: 10_000 })
      .toBe(true);
  }
}

test("with cadence on, the charts stop scrolling when the run stops or pauses, and keep their zoom", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.addStyleTag({ content: "header { position: static !important; }" });
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "pinned-nodes", exact: true }).click();
  await page.getByTestId("apply").click();
  await addBackground(page, { neurons: "sensors-", hz: 50 });
  await page.getByTestId("build").click();
  await expect(page.getByText("220 neurons")).toBeVisible();
  await page.getByTestId("cadence").check();
  // A window shorter than the run, so that the axes scroll.
  await page.getByLabel("Time window").click();
  await page.getByRole("option", { name: "1 s", exact: true }).click();

  // Running: the charts move.
  await page.getByTestId("start").click();
  await page.waitForTimeout(2500);
  const rate = page.getByTestId("rate");
  const moving = await look(rate);
  await page.waitForTimeout(500);
  expect(await look(rate)).not.toBe(moving);

  // The charts' canvases, marked: a chart drawn anew (losing its zoom) would have a new one.
  const mark = () =>
    page.evaluate(() => {
      for (const id of ["raster", "rate", "weight-trend"]) (document.querySelector(`[data-testid="${id}"] canvas`) as HTMLElement).dataset.mark = "kept";
    });
  const kept = () =>
    page.evaluate(() =>
      ["raster", "rate", "weight-trend"].every((id) => (document.querySelector(`[data-testid="${id}"] canvas`) as HTMLElement | null)?.dataset.mark === "kept"),
    );
  await mark();

  await page.getByTestId("pause").click();
  await expect(page.getByTestId("state")).toHaveText("paused");
  await still(page);

  // A step while paused shows its data, then the charts hold still again.
  const raster = page.getByTestId("raster");
  const before = await look(raster);
  await page.getByRole("button", { name: "Step 10 ms" }).click();
  await expect.poll(() => look(raster)).not.toBe(before);
  await still(page);

  await page.getByRole("button", { name: "Resume" }).click();
  await expect(page.getByTestId("state")).toHaveText("running");
  await page.waitForTimeout(2000);
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await still(page);
  expect(await kept()).toBe(true);
  await page.getByTestId("weights").screenshot({ path: "test-results/cadence-stopped.png" });
});

test("at ×1/4 with cadence on, the time axes keep to the simulated time", async ({ page }) => {
  test.setTimeout(90_000);
  // The time axes' labels, as they're drawn: the canvas keeps no text.
  await page.addInitScript(() => {
    const w = window as unknown as { __ticks: number[] };
    w.__ticks = [];
    const draw = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (text: string, ...rest: [number, number, number?]) {
      const canvas = this.canvas as HTMLCanvasElement;
      const n = Number(String(text).replace(/,/g, ""));
      if (canvas.closest?.('[data-testid="rate"]') && n >= 100) w.__ticks.push(n);
      return draw.call(this, text, ...rest);
    };
  });
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "pinned-nodes", exact: true }).click();
  await page.getByTestId("apply").click();
  await addBackground(page, { neurons: "sensors-", hz: 50 });
  await page.getByTestId("build").click();
  await expect(page.getByText("220 neurons")).toBeVisible();
  await page.getByTestId("run-panel").getByRole("slider").first().focus();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByText("Speed ×1/4")).toBeVisible();
  await page.getByTestId("cadence").check();
  await page.getByLabel("Time window").click();
  await page.getByRole("option", { name: "1 s", exact: true }).click();

  await page.getByTestId("start").click();
  await page.waitForTimeout(9000);
  // About 2.2 s simulated in 9. By the wall clock, the axes would have run on to 9 s.
  const simulated = async () => Number(/Simulated time\s*([\d.]+)\s*s/.exec(await page.getByTestId("timing").innerText())![1]) * 1000;
  await page.evaluate(() => ((window as unknown as { __ticks: number[] }).__ticks = []));
  await page.waitForTimeout(500);
  const latest = await page.evaluate(() => Math.max(...(window as unknown as { __ticks: number[] }).__ticks));
  const now = await simulated();
  expect(now).toBeGreaterThan(1500);
  expect(latest).toBeGreaterThan(now - 600);
  expect(latest).toBeLessThan(now + 200);
  await page.getByTestId("stop").click();
});
