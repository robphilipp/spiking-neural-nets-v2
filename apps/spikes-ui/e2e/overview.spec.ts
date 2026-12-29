import { expect, type Locator, type Page, test } from "@playwright/test";
import { addBackground } from "./helpers";

const number = async (chart: Locator, what: string) => Number(await chart.getAttribute(`data-${what}`));

/** Until when it shows the run, once it doesn't change any more. */
async function settled(chart: Locator): Promise<number> {
  let before = -1;
  await expect
    .poll(
      async () => {
        const now = await number(chart, "until-ms");
        const same = now === before;
        before = now;
        return same;
      },
      { intervals: [600] },
    )
    .toBe(true);
  return before;
}

/** Drags across a part of the overview's cells, from and to as shares of its width. */
async function drag(page: Page, from: number, to: number) {
  const box = (await page.getByTestId("overview-cells").boundingBox())!;
  await page.mouse.move(box.x + from * box.width, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + to * box.width, box.y + box.height / 2, { steps: 4 });
  await expect(page.getByTestId("overview-drag")).toBeVisible();
  await page.mouse.up();
}

/** How many pixels of the cells aren't the color of silence. */
const lit = (page: Page) =>
  page
    .getByTestId("overview")
    .locator("canvas")
    .first()
    .evaluate((c: HTMLCanvasElement) => {
      const { data } = c.getContext("2d")!.getImageData(0, 0, c.width, c.height);
      let n = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i]! + data[i + 1]! + data[i + 2]! > 40) n++;
      return n;
    });

test("the whole run at a glance: it grows with the run, shows any part closer, and moves a replay", async ({ page }) => {
  test.setTimeout(60_000);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "wta-learning", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "in-", hz: 60, mv: 10 });
  await page.getByTestId("build").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(page.getByTestId("overview")).toContainText("once it runs");

  // While it runs, it follows.
  await page.getByTestId("record").check();
  await page.getByTestId("start").click();
  const chart = page.getByTestId("overview");
  await expect.poll(() => number(chart, "until-ms"), { timeout: 10_000 }).toBeGreaterThan(300);
  const early = await number(chart, "until-ms");
  await expect.poll(() => number(chart, "until-ms"), { timeout: 10_000 }).toBeGreaterThan(early + 1_500);
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");

  // At its end, all of it.
  const until = await settled(chart);
  const columnMs = await number(chart, "column-ms");
  expect(await number(chart, "from-ms")).toBe(0);
  expect(await number(chart, "columns")).toBe(Math.ceil(until / columnMs));
  expect(await lit(page)).toBeGreaterThan(100);

  // A cell says what it is.
  await page.getByTestId("overview-cells").hover();
  await expect(page.getByTestId("overview-tooltip")).toContainText(/ s.*of.*Hz.*whole network.*Hz/);

  // Closer, and back.
  await drag(page, 0.5, 0.6);
  await expect.poll(() => number(chart, "from-ms")).toBeGreaterThan(0.45 * until);
  expect(await number(chart, "until-ms")).toBeLessThan(0.65 * until);
  expect(await number(chart, "column-ms")).toBe(10);
  await page.getByTestId("overview-whole").click();
  await expect.poll(() => number(chart, "from-ms")).toBe(0);
  await expect(page.getByTestId("overview-whole")).toHaveCount(0);

  // The recording: all of it from the start, and a click goes there.
  await page.getByTestId("nav-recordings").click();
  await page.getByTestId("recording").filter({ hasText: "wta-learning" }).first().getByTestId("replay").click();
  await page.getByTestId("build").click();
  await expect.poll(() => number(chart, "until-ms")).toBeGreaterThan(0.9 * until);
  await settled(chart);
  const box = (await page.getByTestId("overview-cells").boundingBox())!;
  await page.getByTestId("overview-cells").click({ position: { x: box.width / 2, y: 10 } });
  // (To a tenth of a second.)
  await expect
    .poll(async () => {
      const shown = /Simulated time\s*([\d.]+)/.exec((await page.getByTestId("timing").textContent())!)!;
      return Math.abs(Number(shown[1]) - until / 2000);
    })
    .toBeLessThan(0.11);
  const line = (await page.getByTestId("overview-now").boundingBox())!;
  expect(Math.abs(line.x + line.width / 2 - (box.x + box.width / 2))).toBeLessThan(6);
});

test("a reset starts the overview again", async ({ page }) => {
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
  await page.getByTestId("start").click();
  const chart = page.getByTestId("overview");
  await expect.poll(() => number(chart, "until-ms"), { timeout: 10_000 }).toBeGreaterThan(100);
  await page.getByTestId("stop").click();
  await page.getByRole("button", { name: "Reset", exact: true }).click();
  await expect(chart).toContainText("once it runs");
});
