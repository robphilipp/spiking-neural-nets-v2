import { expect, type Page, test } from "@playwright/test";
import { ASSEMBLIES_INPUTS, FOLDER, NETWORK, openAndBuild, sections, written } from "./viewFixtures";

// The body chart: a body that bends toward the side whose muscles fire more. Here half of the cells stand for the
// muscles of its back and half for those of its belly, and only the back's get input.
const VIEW = `name = "body"
[[chart]]
type = "body"
title = "The body"
back = { regex = "^exc-[0-7]$" }
belly = { regex = "^exc-([89]|1[0-5])$" }
`;
const BACK_ONLY = ASSEMBLIES_INPUTS.split("\n[[source]]")
  .slice(0, 2)
  .join("\n[[source]]")
  .replace("hz = 30", "hz = 80");
const files = (view = VIEW) => ({ [`${FOLDER}/views/assemblies.view.toml`]: view, [`${FOLDER}/assemblies.inputs.toml`]: BACK_ONLY });

test("a body chart bends toward the side that fires, and its strength is edited in the layout editor", async ({ page }) => {
  await openAndBuild(page, "assemblies", files());
  const section = sections(page).and(page.locator('[data-chart-type="body"]'));
  await expect(section.getByTestId("view-chart-title")).toHaveText("The body");
  const body = page.getByTestId("body-view");
  await expect(body).toHaveAttribute("data-most", "0.00"); // straight before the run
  await expect(section).toContainText("Back (8 muscles)");
  await page.getByTestId("start").click();
  // Toward the back: above 0.
  await expect.poll(async () => Number(await body.getAttribute("data-bend")), { timeout: 20_000 }).toBeGreaterThan(1);

  await section.getByTestId("view-chart-edit").click();
  await page.getByTestId("layout-body-bend").fill("2");
  await page.getByTestId("layout-body-bend").press("Tab");
  await page.getByTestId("layout-save").click();
  expect((await written(page, `${FOLDER}/views/assemblies.view.toml`)).chart[0]).toMatchObject({ type: "body", back: { regex: "^exc-[0-7]$" }, bend: 2 });
});

test("a body chart whose muscles aren't in the network says so", async ({ page }) => {
  await openAndBuild(page, "assemblies", files(VIEW.replace("^exc-[0-7]$", "^MD")));
  await expect(page.getByTestId("body-missing")).toContainText("back picks no neurons");
});

interface View3D {
  moved: () => number;
  project: (neuron: number) => { x: number; y: number };
}
const view3d = <T>(page: Page, f: "moved") => page.evaluate((k) => (window as unknown as { __spikes3d?: View3D }).__spikes3d?.[k]() as T, f);

test("the 3D view bends with the body's muscles, and can be held straight", async ({ page }) => {
  const layout = VIEW.replace('type = "body"', 'type = "network3d"');
  await openAndBuild(page, "assemblies", files(layout));
  const toggle = page.getByTestId("show-bending");
  await expect(toggle).toBeChecked();
  await expect.poll(() => view3d<number>(page, "moved")).toBeLessThan(0.01); // nothing pulls yet
  await page.getByTestId("start").click();
  await expect.poll(() => view3d<number>(page, "moved"), { timeout: 20_000 }).toBeGreaterThan(5);

  // Pointing at a neuron finds it where it's drawn now.
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  expect(await view3d<number>(page, "moved")).toBeGreaterThan(5);
  const canvas = page.locator("canvas[data-engine]");
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  let found = 0;
  for (let i = 0; i < 16; i++) {
    const at = await page.evaluate((n) => (window as unknown as { __spikes3d: View3D }).__spikes3d.project(n), i);
    await page.mouse.move(box.x + at.x, box.y + at.y);
    // (Drawn, hovered and shown over a few pictures.)
    await page.waitForTimeout(150);
    const text = (await page.getByTestId("neuron-tooltip").count()) ? await page.getByTestId("neuron-tooltip").textContent() : "";
    if (new RegExp(`^exc-${i}(?!\\d)`).test(text!)) found++;
  }
  // (Not all: some are behind another one, 5 seen like this and 6 unbent.)
  expect(found).toBeGreaterThanOrEqual(9);
  await page.screenshot({ path: "test-results/bend-3d.png" });

  await toggle.click();
  await expect.poll(() => view3d<number>(page, "moved")).toBeLessThan(0.01);
  await expect(page.getByTestId("view-layout")).toContainText("modified");
  await page.getByTestId("view-save").click();
  expect((await written(page, `${FOLDER}/views/assemblies.view.toml`)).chart[0]).toMatchObject({ type: "network3d", back: { regex: "^exc-[0-7]$" }, bending: false });
});

test("a network file's own body needs no muscles in the layout, which can choose others", async ({ page }) => {
  // The excitatory cells are the back's muscles, the inhibitory ones the belly's.
  const network = NETWORK.replace("neuron_types=[", "body=(follow_time=60 ms),\nneuron_types=[")
    .replace("name=exc, type=pyramidal,", "name=exc, type=pyramidal, muscle=(side=back),")
    .replace("name=inh, type=basket,", "name=inh, type=basket, muscle=(side=belly),");
  const layout = 'name = "body"\n[[chart]]\ntype = "network3d"\n[[chart]]\ntype = "body"\n';
  await openAndBuild(page, "assemblies", { ...files(layout), [`${FOLDER}/network.boo`]: network });
  const section = sections(page).and(page.locator('[data-chart-type="body"]'));
  await expect(section).toContainText("Back (16 muscles)");
  await expect(section).toContainText("Belly (4 muscles)");
  await expect(page.getByTestId("show-bending")).toBeChecked();
  await page.getByTestId("start").click();
  await expect.poll(() => view3d<number>(page, "moved"), { timeout: 20_000 }).toBeGreaterThan(5);
  await expect.poll(async () => Number(await section.getByTestId("body-view").getAttribute("data-most"))).toBeGreaterThan(1);

  // Muscles that the layout chooses take their place.
  await page.getByTestId("view-edit").click();
  await page.getByTestId("layout-editor").getByTestId("layout-section-chart").filter({ hasText: "body" }).first().click();
  const own = page.getByTestId("layout-body-own");
  await expect(own).toBeChecked();
  await own.click();
  await expect(section.getByTestId("body-missing")).toContainText("back picks no neurons");
  await own.click();
  await expect(section.getByTestId("body-view")).toBeVisible();
});

test("a body chart of a network without a body asks for the muscles", async ({ page }) => {
  await openAndBuild(page, "assemblies", files('name = "body"\n[[chart]]\ntype = "body"\n[[chart]]\ntype = "network3d"\n'));
  await expect(page.getByTestId("body-missing")).toContainText("The network file has no body");
  await expect(page.getByTestId("show-shape").or(page.getByTestId("show-connections")).first()).toBeVisible();
  await expect(page.getByTestId("show-bending")).toHaveCount(0);
});

test("the 3D view draws the body's muscles, stronger as they pull, also when it doesn't bend", async ({ page }) => {
  const layout = VIEW.replace('type = "body"', 'type = "network3d"\nbending = false');
  await openAndBuild(page, "assemblies", files(layout));
  const toggle = page.getByTestId("show-muscles");
  await expect(toggle).toBeChecked();
  const muscles = () => page.evaluate(() => (window as unknown as { __spikes3d: { muscles: () => [number[], number[]] | null } }).__spikes3d.muscles());
  const strongest = async () => Math.max(...((await muscles()) ?? []).flat());
  expect(await strongest()).toBe(0); // nothing pulls yet
  expect((await muscles())!.every((side) => side.length > 0)).toBe(true);
  await page.getByTestId("start").click();
  await expect.poll(strongest, { timeout: 20_000 }).toBeGreaterThan(0.3);
  expect(await view3d<number>(page, "moved")).toBeLessThan(0.01);
  await toggle.click();
  expect(await muscles()).toBeNull();
  await toggle.click();
  await expect.poll(strongest).toBeGreaterThan(0.1);

  // Off in the layout: the switch follows, and it's saved.
  await page.getByTestId("view-edit").click();
  await page.getByTestId("layout-editor").getByTestId("layout-section-chart").first().click();
  await page.getByTestId("layout-muscles").click();
  await expect(toggle).not.toBeChecked();
  expect(await muscles()).toBeNull();
});

test("pressing the mouse on the body touches it: the neurons that feel the place get input", async ({ page }) => {
  // `head` feels the start of the body only, and drives a muscle. (The file's inputs go to the `exc` cells, which drive nothing.)
  const at = (x: number, y: number) => `position=[${x}, ${y}, 0]`;
  const network = `(
    body=(),
    shape=(tube=(points=[[0, 0, 0], [400, 0, 0]], radius=30)),
    neuron_types=[(name=feels, touch=(behind=100 µm)), (name=up, muscle=(side=back)), (name=down, muscle=(side=belly))],
    neurons=[(name=head, type=feels, ${at(20, 0)}), (name=b1, type=up, ${at(50, 15)}), (name=b2, type=up, ${at(350, 15)}),
      (name=v1, type=down, ${at(50, -15)}), (name=v2, type=down, ${at(350, -15)})],
    populations=[(name=exc, count=15, line=(from=[10, 0, 0], to=[390, 0, 0]))],
    connections=[(from=head, to=b1, weight=5)],
  )`;
  const layout = 'name = "body"\n[[chart]]\ntype = "network3d"\nbending = false\n';
  await openAndBuild(page, "assemblies", { [`${FOLDER}/views/assemblies.view.toml`]: layout, [`${FOLDER}/network.boo`]: network });
  const canvas = page.locator("canvas[data-engine]");
  const toggle = page.getByTestId("show-touch");
  await expect(toggle).not.toBeChecked();
  await toggle.click();
  const note = page.getByTestId("touch-note");
  await expect(note).toHaveText("Start a run to touch the body");
  await page.getByTestId("start").click();
  await expect(note).toHaveCount(0);

  await canvas.scrollIntoViewIfNeeded();
  const place = async (um: number) => {
    const box = (await canvas.boundingBox())!;
    const p = await page.evaluate((n) => (window as unknown as { __spikes3d: { bodyAt: (at: number) => { x: number; y: number } } }).__spikes3d.bodyAt(n), um);
    return [box.x + p.x, box.y + p.y] as const;
  };
  // How hard the muscles pull: the one of the back that the touched neuron drives.
  const pull = () => page.evaluate(() => Math.max(...(window as unknown as { __spikes3d: { muscles: () => [number[], number[]] } }).__spikes3d.muscles()[0]));
  const shown = () => page.evaluate(() => (window as unknown as { __spikes3d: { project: (n: number) => { x: number; y: number } } }).__spikes3d.project(4));
  const before = await shown();

  // Where nothing feels it.
  await page.mouse.move(...(await place(300)));
  await expect(note).toHaveText("Nothing feels a touch here");
  expect(await pull()).toBe(0);
  await page.mouse.move(...(await place(80)));
  await expect(note).toHaveText("Felt here by: head");
  await expect(note).toHaveAttribute("data-held", "false");
  await page.mouse.down();
  await expect(note).toHaveText("Touching: head");
  await expect.poll(pull, { timeout: 5000 }).toBeGreaterThan(0.2);
  await page.screenshot({ path: "test-results/touch-3d.png" });
  // Held beyond the body, it goes on, and the view doesn't turn.
  const [x, y] = await place(80);
  await page.mouse.move(x, y + 90, { steps: 3 });
  await expect(note).toHaveText("Touching: head");
  await page.mouse.up();
  await expect(note).toHaveAttribute("data-held", "false");
  const after = await shown();
  expect(Math.hypot(after.x - before.x, after.y - before.y)).toBeLessThan(1);

  // It's over once it's let go, and it isn't shown as a sensor.
  await expect.poll(pull, { timeout: 5000 }).toBeLessThan(0.05);
  await page.mouse.move(0, 0);
  await expect(note).toHaveCount(0);
  await expect(page.getByTestId("sensor-legend")).toHaveCount(0);

  // Beside the body, dragging turns the view as usual.
  await page.mouse.move(x, y + 90);
  await page.mouse.down();
  await page.mouse.move(x + 80, y + 120, { steps: 4 });
  await page.mouse.up();
  const turned = await shown();
  expect(Math.hypot(turned.x - after.x, turned.y - after.y)).toBeGreaterThan(10);
});

test("a stopped run's bend stays in the full window and back, and on another page and back", async ({ page }) => {
  await openAndBuild(page, "assemblies", files(`${VIEW}\n${VIEW.replace(/^name.*\n/, "").replace('type = "body"', 'type = "network3d"')}`));
  await page.getByTestId("start").click();
  await expect.poll(() => view3d<number>(page, "moved"), { timeout: 20_000 }).toBeGreaterThan(5);
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await page.waitForTimeout(300);
  const [bent, chart] = [await view3d<number>(page, "moved"), await page.getByTestId("body-view").getAttribute("data-bend")];
  expect(bent).toBeGreaterThan(5);
  expect(Math.abs(Number(chart))).toBeGreaterThan(0.5);

  await page.getByTestId("full-window").click();
  await expect(page.getByTestId("full-window-view")).toBeVisible();
  await expect.poll(() => view3d<number>(page, "moved")).toBeCloseTo(bent, 3);
  await page.getByTestId("exit-full-window").click();
  await expect(page.getByTestId("full-window-view")).toHaveCount(0);
  await expect.poll(() => view3d<number>(page, "moved")).toBeCloseTo(bent, 3);

  await page.getByTestId("nav-inputs").click();
  await expect(page.getByTestId("body-view")).toHaveCount(0);
  await page.getByTestId("nav-run").click();
  await expect.poll(() => view3d<number>(page, "moved")).toBeCloseTo(bent, 3);
  await expect(page.getByTestId("body-view")).toHaveAttribute("data-bend", chart!);
});
