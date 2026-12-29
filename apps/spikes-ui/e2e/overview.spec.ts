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
  await page.getByTestId("overview-cells").scrollIntoViewIfNeeded();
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

  // A cell says what it is. (The run is shorter than the time window, so there is room after it: all of the run, then.)
  await page.getByTestId("overview-whole").click();
  await page.getByTestId("overview-cells").hover();
  await expect(page.getByTestId("overview-tooltip")).toContainText(/ s.*of.*Hz.*whole network.*Hz/);

  // Closer, and back.
  await drag(page, 0.5, 0.6);
  await expect.poll(() => number(chart, "from-ms")).toBeGreaterThan(0.45 * until);
  expect(await number(chart, "until-ms")).toBeLessThan(0.65 * until);
  expect(await number(chart, "column-ms")).toBe(10);
  await page.getByTestId("overview-whole").click();
  await expect.poll(() => number(chart, "from-ms")).toBe(0);
  await expect(page.getByTestId("overview-whole")).toHaveAttribute("data-state", "on");
  await expect(page.getByTestId("overview-save")).toHaveCount(0);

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

test("the overview keeps to the time window, and up with the run", async ({ page }) => {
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
  await page.getByTestId("time-window").click();
  await page.getByRole("option", { name: "1 s", exact: true }).click();
  await page.getByTestId("start").click();
  const chart = page.getByTestId("overview");
  await expect.poll(() => number(chart, "until-ms"), { timeout: 10_000 }).toBeGreaterThan(1_300);
  // Once the run is longer, its last second; new several times a second.
  const seen = await chart.evaluate(
    (c: HTMLElement) =>
      new Promise<Array<[number, number]>>((done) => {
        const all: Array<[number, number]> = [];
        const watch = new MutationObserver(() => all.push([Number(c.dataset.fromMs), Number(c.dataset.untilMs)]));
        watch.observe(c, { attributes: true, attributeFilter: ["data-until-ms"] });
        setTimeout(() => (watch.disconnect(), done(all)), 1_000);
      }),
  );
  expect(seen.length).toBeGreaterThan(5);
  for (const [from, until] of seen) expect(until - from).toBeCloseTo(1_000, 3);

  // Frozen, it stays, as the other charts do.
  await page.getByLabel("Freeze charts").check();
  await page.waitForTimeout(200);
  const frozen = await number(chart, "until-ms");
  await page.waitForTimeout(500);
  expect(await number(chart, "until-ms")).toBe(frozen);
  await page.getByLabel("Freeze charts").uncheck();
  await expect.poll(() => number(chart, "until-ms")).toBeGreaterThan(frozen + 500);

  // A part of it (0.2 s, and an update more if one just came) stays while the run goes on; Reset zoom goes back.
  await drag(page, 0.2, 0.4);
  await expect.poll(async () => (await number(chart, "until-ms")) - (await number(chart, "from-ms"))).toBeLessThan(500);
  await page.getByRole("button", { name: "Reset zoom" }).click();
  await expect.poll(async () => (await number(chart, "until-ms")) - (await number(chart, "from-ms"))).toBeCloseTo(1_000, 3);

  // Or all of the run.
  await page.getByTestId("overview-whole").click();
  await expect.poll(() => number(chart, "from-ms")).toBe(0);
  await page.getByTestId("stop").click();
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

test("a part of a run spike by spike, and saved after it happened", async ({ page }) => {
  test.setTimeout(60_000);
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
  await page.getByLabel("As fast as possible").check();
  await page.getByLabel("Run for (s)").fill("4");
  await page.getByLabel("Run for (s)").blur();
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
  const chart = page.getByTestId("overview");
  await expect.poll(() => number(chart, "until-ms")).toBe(4_000);

  // Not all of the run at once, but a part of it. (The run wasn't recorded.)
  await page.getByTestId("overview-whole").click();
  await expect(chart).not.toHaveAttribute("data-spikes");
  await drag(page, 0.5, 0.6);
  await expect.poll(() => number(chart, "spikes")).toBeGreaterThan(20);
  const some = await number(chart, "spikes");
  expect(await lit(page)).toBeGreaterThan(some);

  // Closer still: less than the 100 ms that a column of the whole run may take, down to single spikes.
  await drag(page, 0.4, 0.5);
  const shown = async () => ({ from: await number(chart, "from-ms"), to: await number(chart, "until-ms") });
  await expect.poll(async () => (await shown()).to - (await shown()).from).toBeLessThan(60);
  const { from, to } = await shown();
  expect(to - from).toBeGreaterThan(30);
  expect(await number(chart, "spikes")).toBeGreaterThan(0);
  expect(await number(chart, "spikes")).toBeLessThan(some);

  // The one that is pointed at says what it is: going over the cells row by row, one is found.
  const box = (await page.getByTestId("overview-cells").boundingBox())!;
  const tip = page.getByTestId("overview-spike");
  await expect(async () => {
    for (let y = 5; y < box.height; y += 8) {
      for (let x = 4; x < box.width; x += 12) {
        await page.mouse.move(box.x + x, box.y + y);
        if (await tip.isVisible()) return;
      }
    }
    throw new Error("no spike found");
  }).toPass({ timeout: 20_000 });
  await expect(tip).toHaveText(/^hidden-\d+ at 2\.\d{6} s/);

  // It's saved as a recording, that begins and ends with it.
  await page.getByTestId("overview-save").click();
  await expect(page.getByTestId("saved-note")).toContainText(/Saved 2\.\d+.2\.\d+ s \(\d+ spikes\)/);
  const saved = Number(/\((\d+) spikes/.exec((await page.getByTestId("saved-note").textContent())!)![1]);
  expect(saved).toBe(await number(chart, "spikes"));
  await page.getByTestId("nav-recordings").click();
  await page.getByTestId("recording").filter({ hasText: "ring-at-" }).first().getByTestId("replay").click();
  await page.getByTestId("build").click();
  await expect.poll(() => number(chart, "until-ms")).toBeCloseTo(to, 3);
  const slider = page.getByTestId("seek").getByRole("slider");
  expect(Number(await slider.getAttribute("aria-valuemin"))).toBeCloseTo(from, 3);
  expect(Number(await slider.getAttribute("aria-valuemax"))).toBeCloseTo(to, 3);
  // (All of it is short enough to be shown spike by spike when any part is chosen. There's nothing more to save.)
  await drag(page, 0.02, 0.98);
  await expect.poll(() => number(chart, "spikes")).toBeGreaterThan(0);
  await expect(page.getByTestId("overview-save")).toHaveCount(0);
});
