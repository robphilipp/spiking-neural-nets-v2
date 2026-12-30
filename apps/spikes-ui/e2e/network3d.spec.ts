import { expect, test } from "@playwright/test";
import { addBackground } from "./helpers";

test("the 3D view draws the network, flashes spikes, and selects a region for the raster", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "hidden-1", hz: 20, mv: 10 });
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();

  const view = page.getByTestId("network-3d");
  await expect(view.locator("canvas")).toBeVisible();
  await page.waitForTimeout(300);
  await view.screenshot({ path: "test-results/network-3d-idle.png" });
  await page.getByTestId("start").click();
  await page.waitForTimeout(1500);
  await view.screenshot({ path: "test-results/network-3d.png" });

  // Shift-drag across the whole view: every neuron is in the region, and becomes a raster row.
  const b = (await view.boundingBox())!;
  await page.keyboard.down("Shift");
  await page.mouse.move(b.x + 2, b.y + 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 5 });
  await page.mouse.move(b.x + b.width - 2, b.y + b.height - 2, { steps: 5 });
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect(page.getByTestId("region")).toContainText("Region: 25 neurons");
  await expect(page.getByText("Spikes (")).toHaveCount(0); // all 25 shown, not "(n of 25)"

  // Clearing the region goes back to the name filter.
  await page.getByRole("button", { name: "Clear the region" }).click();
  await expect(page.getByTestId("region")).toHaveCount(0);
  await page.getByTestId("stop").click();
});

test("hovering a neuron highlights it and shows its name, position and state", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();

  // The pointer over the first neuron.
  const view = page.getByTestId("network-3d");
  const b = (await view.boundingBox())!;
  const tooltip = page.getByTestId("neuron-tooltip");
  const at = (await page.evaluate(
    () => (window as unknown as { __spikes3d: { project: (i: number) => { x: number; y: number } } }).__spikes3d.project(0),
  ))!;
  await page.mouse.move(b.x + at.x, b.y + at.y);
  await expect(tooltip).toBeVisible();
  await expect(tooltip).toContainText(/hidden-10\d/); // (or a neighbor in front of it)
  await expect(tooltip).toContainText("µm");
  await expect(tooltip).toContainText(/excitatory|inhibitory/);
  await expect(page.getByTestId("neuron-tooltip-state")).toContainText(/Membrane\s*-?\d+\.\d\d mV/);
  await expect(page.getByTestId("neuron-tooltip-state")).toContainText(/Spikes\s*\d+/);
  await page.screenshot({ path: "test-results/neuron-tooltip.png" });

  // Its outgoing connections are highlighted: one line from it to each neuron it connects to (in the ring, the next one).
  const hoverLines = () =>
    page.evaluate(() => (window as unknown as { __spikes3d: { hoverLines: () => Array<[number[], number[]]> } }).__spikes3d.hoverLines());
  await expect.poll(async () => (await hoverLines()).length).toBeGreaterThan(0);
  const lines = await hoverLines();
  const hovered = lines[0]![0].join(",");
  expect(lines.every(([from]) => from.join(",") === hovered)).toBe(true); // all from the hovered neuron
  // The other connections are dimmed meanwhile (all of them, and the selection's), but still drawn.
  const dimmed = () => page.evaluate(() => (window as unknown as { __spikes3d: { dimmed: () => number[] } }).__spikes3d.dimmed());
  const [faintHovered, selectionHovered] = await dimmed();
  expect(faintHovered).toBeGreaterThan(0);
  expect(faintHovered).toBeLessThan(0.18);
  expect(selectionHovered).toBeLessThan(0.7);
  const direction = () =>
    page.evaluate(() => (window as unknown as { __spikes3d: { hoverDirection: () => string } }).__spikes3d.hoverDirection());

  // Shift held: no tooltip, just the outgoing connections; released, the tooltip is back.
  await page.keyboard.down("Shift");
  await expect(tooltip).toBeHidden();
  await expect.poll(direction).toBe("outgoing");
  expect(await hoverLines()).toEqual(lines);
  await page.screenshot({ path: "test-results/neuron-outgoing.png" });
  await page.keyboard.up("Shift");
  await expect(tooltip).toBeVisible();

  // Ctrl held: no tooltip, and the incoming connections instead, each from a sender to the hovered neuron.
  await page.keyboard.down("Control");
  await expect(tooltip).toBeHidden();
  await expect.poll(direction).toBe("incoming");
  await expect.poll(async () => (await hoverLines()).length).toBeGreaterThan(0);
  const incoming = await hoverLines();
  expect(incoming.every(([, to]) => to.join(",") === hovered)).toBe(true);
  expect(incoming.some(([from]) => from.join(",") === hovered)).toBe(false); // (the ring has no self-connections)
  await page.screenshot({ path: "test-results/neuron-incoming.png" });
  await page.keyboard.up("Control");
  await expect(tooltip).toBeVisible();
  await expect.poll(direction).toBe("outgoing");
  expect(await hoverLines()).toEqual(lines);

  // Away from the view: gone, and so are its connections' highlights.
  await page.mouse.move(b.x + b.width / 2, b.y + b.height + 200);
  await expect(tooltip).toBeHidden();
  await expect.poll(async () => (await hoverLines()).length).toBe(0);
  expect(await dimmed()).toEqual([0.18, 0.7]); // (back to how they were)

  // Tooltips off (on by default): hovering shows nothing, until they're on again.
  const toggle = page.getByTestId("show-tooltips");
  await expect(toggle).toBeChecked();
  await toggle.click();
  await expect(toggle).not.toBeChecked();
  await page.mouse.move(b.x + at.x, b.y + at.y);
  await page.waitForTimeout(300);
  await expect(tooltip).toBeHidden();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height + 200);
  await toggle.click();
  await page.mouse.move(b.x + at.x, b.y + at.y);
  await expect(tooltip).toBeVisible();
});

test("coming back to the Run page, the 3D view is drawn at its full width from the first frame", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();
  await expect(page.getByTestId("network-3d").locator("canvas")).toBeVisible();

  for (let i = 0; i < 3; i++) {
    await page.getByTestId("nav-network").click();
    // The canvas's width in the first frame the Run page paints.
    const widths = await page.evaluate(
      () =>
        new Promise<[number, number]>((resolve) => {
          (document.querySelector('[data-testid="nav-run"]') as HTMLElement).click();
          const look = () => {
            const view = document.querySelector('[data-testid="network-3d"]');
            const canvas = view?.querySelector("canvas");
            if (!view || !canvas) return requestAnimationFrame(look);
            resolve([canvas.getBoundingClientRect().width, document.querySelector('[data-testid="raster"]')!.getBoundingClientRect().width]);
          };
          requestAnimationFrame(look);
        }),
    );
    expect(Math.abs(widths[0] - widths[1])).toBeLessThan(2);
  }
});

test("the 3D view keeps its rotation, position and zoom when leaving the page and coming back", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();
  const view = page.getByTestId("network-3d");
  await expect(view.locator("canvas")).toBeVisible();

  const where = () =>
    page.evaluate(() => {
      const s = (window as unknown as { __spikes3d: { project: (i: number) => { x: number; y: number } } }).__spikes3d;
      return [s.project(0), s.project(12), s.project(24)];
    });
  const fresh = await where();

  // Scrolling alone leaves the view as it is (it scrolls the page); shift-scroll zooms: neurons spread apart.
  const b = (await view.boundingBox())!;
  const spread = (p: Array<{ x: number; y: number }>) => Math.hypot(p[0]!.x - p[2]!.x, p[0]!.y - p[2]!.y);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.wheel(0, -300);
  await page.waitForTimeout(200);
  expect(await where()).toEqual(fresh);
  await page.keyboard.down("Shift");
  await page.mouse.wheel(0, -300);
  await page.keyboard.up("Shift");
  await page.waitForTimeout(200);
  const zoomed = spread(await where());
  expect(zoomed).toBeGreaterThan(spread(fresh) * 1.2);
  // Ctrl-scroll (and a trackpad pinch, which arrives as one) zooms too: back out.
  await page.keyboard.down("Control");
  await page.mouse.wheel(0, 200);
  await page.keyboard.up("Control");
  await page.waitForTimeout(200);
  expect(spread(await where())).toBeLessThan(zoomed * 0.8);
  await expect(view.locator("..").getByText(/shift- or ctrl-scroll \(or pinch\) to zoom/)).toBeVisible();

  // Orbit (drag), pan (right-drag) and zoom (shift-scroll).
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2 + 120, b.y + b.height / 2 + 40, { steps: 8 });
  await page.mouse.up();
  await page.mouse.down({ button: "right" });
  await page.mouse.move(b.x + b.width / 2 + 60, b.y + b.height / 2 + 80, { steps: 8 });
  await page.mouse.up({ button: "right" });
  await page.keyboard.down("Shift");
  await page.mouse.wheel(0, -300);
  await page.keyboard.up("Shift");
  await page.waitForTimeout(300);
  const moved = await where();
  expect(moved).not.toEqual(fresh);

  // Away and back: just as it was left.
  await page.getByTestId("nav-network").click();
  await expect(view).toHaveCount(0);
  await page.getByTestId("nav-run").click();
  await expect(view.locator("canvas")).toBeVisible();
  const back = await where();
  for (let i = 0; i < back.length; i++) {
    expect(back[i]!.x).toBeCloseTo(moved[i]!.x, 0);
    expect(back[i]!.y).toBeCloseTo(moved[i]!.y, 0);
  }
});

test("the 3D view can fill the window, with the run's main numbers at its top", async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "hidden-1", hz: 20, mv: 10 });
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();
  await page.getByTestId("start").click();

  await page.getByTestId("full-window").click();
  const full = page.getByTestId("full-window-view");
  await expect(full).toBeVisible();
  // Over the whole window, and the view (one, not one here and one in the page) nearly as large.
  expect(await full.boundingBox()).toEqual({ x: 0, y: 0, width: 1400, height: 900 });
  await expect(page.getByTestId("network-3d")).toHaveCount(1);
  await expect.poll(async () => (await full.locator("canvas").boundingBox())?.width ?? 0).toBeGreaterThan(1300);
  expect((await full.locator("canvas").boundingBox())!.height).toBeGreaterThan(700);

  // The strip: the run's state, the network and the input file, and the numbers, which keep moving while it runs.
  const strip = page.getByTestId("full-window-stats");
  await expect(strip).toContainText("running");
  await expect(page.getByTestId("strip-network")).toHaveText("ring");
  await expect(strip).toContainText("25 neurons · 125 synapses");
  await expect(page.getByTestId("strip-input")).toContainText("inputs");
  for (const label of ["Simulated", "Speed", "Behind", "Frames", "Spikes", "Detail", "Dropped"]) await expect(strip).toContainText(label);
  const simulated = async () => Number((await page.getByTestId("strip-sim-time").innerText()).match(/([\d.]+) s/)![1]);
  const before = await simulated();
  await expect.poll(simulated, { timeout: 5000 }).toBeGreaterThan(before);
  await page.screenshot({ path: "test-results/network-3d-full-window.png" });

  // Back by the button, and by Escape.
  await page.getByTestId("exit-full-window").click();
  await expect(full).toHaveCount(0);
  await expect(page.getByTestId("network-3d").locator("canvas")).toBeVisible();
  await page.getByTestId("full-window").click();
  await expect(full).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(full).toHaveCount(0);
  await page.getByTestId("stop").click();
});

test("connections are colored by their sign, and a hovered neuron's more intensely", async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "simple-wta", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByTestId("network-3d").locator("canvas")).toBeVisible();

  type Hook = {
    __spikes3d: {
      project: (i: number) => { x: number; y: number } | null;
      hoverLines: () => unknown[];
      hoverColors: () => string[];
      highlightColors: () => { excitatory: string; inhibitory: string };
    };
  };
  const hook = <T,>(fn: (h: Hook["__spikes3d"], arg: number) => T, arg = 0) =>
    page.evaluate(([source, a]) => new Function("h", "a", `return (${source})(h, a)`)((window as unknown as Hook).__spikes3d, a), [fn.toString(), arg] as const) as Promise<T>;
  const { excitatory, inhibitory } = await hook((h) => h.highlightColors());
  expect(excitatory).not.toBe(inhibitory);

  // Hover each neuron in turn: every highlighted connection is in its sign's color, and the network has both.
  const view = page.getByTestId("network-3d");
  const b = (await view.boundingBox())!;
  const count = Number((await page.getByText(/\d+ neurons/).first().innerText()).match(/(\d+) neurons/)![1]);
  const seen = new Set<string>();
  for (let i = 0; i < count; i++) {
    const at = await hook((h, a) => h.project(a), i);
    if (!at) continue;
    await page.mouse.move(b.x + at.x, b.y + at.y);
    await page.waitForTimeout(60);
    for (const color of await hook((h) => h.hoverColors())) {
      expect([excitatory, inhibitory]).toContain(color);
      seen.add(color);
    }
    if (seen.size === 2 && i > 0) {
      await page.screenshot({ path: "test-results/network-3d-signs.png" });
      break;
    }
  }
  expect([...seen].sort()).toEqual([excitatory, inhibitory].sort());
});

test("the 3D view starts zoomed to the network, and again when its size changes, unless it was moved", async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();
  const view = page.getByTestId("network-3d");
  /** How much of the view the neurons take up, from its middle to its edge: of the width or the height, whichever is more. */
  const filled = async () => {
    const b = (await view.locator("canvas").boundingBox())!;
    const at = await page.evaluate(() => {
      const s = (window as unknown as { __spikes3d: { project: (i: number) => { x: number; y: number } } }).__spikes3d;
      return Array.from({ length: 25 }, (_, i) => s.project(i));
    });
    return Math.max(...at.flatMap((p) => [Math.abs((2 * p.x) / b.width - 1), Math.abs((2 * p.y) / b.height - 1)]));
  };
  const fits = async () => {
    await expect.poll(filled).toBeGreaterThan(0.7);
    expect(await filled()).toBeLessThan(0.95);
  };
  await fits();
  // A click doesn't count as moving it.
  const b = (await view.boundingBox())!;
  await page.mouse.click(b.x + 5, b.y + 5);
  await page.getByTestId("full-window").click();
  await expect.poll(async () => (await view.locator("canvas").boundingBox())!.height).toBeGreaterThan(700);
  await fits();
  // Zoomed out by hand, it stays that way.
  await page.mouse.move(700, 500);
  await page.keyboard.down("Shift");
  await page.mouse.wheel(0, 300);
  await page.keyboard.up("Shift");
  await expect.poll(filled).toBeLessThan(0.5);
  await page.getByTestId("exit-full-window").click();
  await expect(page.getByTestId("full-window-view")).toHaveCount(0);
  await page.waitForTimeout(300);
  expect(await filled()).toBeLessThan(0.5);
});
