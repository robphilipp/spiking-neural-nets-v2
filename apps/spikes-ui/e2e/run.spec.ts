import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";
import { addBackground, addPulse } from "./helpers";

/** An example network (the tests run from apps/spikes-ui). */
const example = (name: string) => join(process.cwd(), "..", "..", "test-data", "networks", name);

test("open an example, build, stimulate and run it, and watch it live", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click(); // the app opens on the Project page

  // Network page: open the ring example and apply it.
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await expect(page.locator(".monaco-editor")).toContainText("hidden-101");
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");

  // A pulse source for group 1 (on the Inputs page); on the Run page: build, fire it, run at real time.
  await addPulse(page, { name: "stim", neurons: "hidden-10" });
  await page.getByTestId("build").click();
  await expect(page.getByText("25 neurons")).toBeVisible();
  await page.getByTestId("fire-stim").click();
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
  await expect(page.getByTestId("raster").locator("canvas")).toBeVisible();
  await expect(page.getByTestId("timing")).toContainText(/Frames\s*[1-9]\d\s*\/\s*s/, { timeout: 5000 });
  await page.screenshot({ path: "test-results/run-page.png", fullPage: true });

  await page.getByTestId("pause").click();
  await expect(page.getByTestId("state")).toHaveText("paused");
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  expect(errors).toEqual([]);
});

test("parse errors are shown in the editor", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click(); // the app opens on the Project page
  await page.locator(".monaco-editor").click();
  await page.keyboard.type("(neurons=[(name=a, threshold=1 parsec, position=[0, 0, 0])])");
  await page.getByTestId("apply").click();
  await expect(page.locator("[data-sonner-toast]").filter({ hasText: /errors? in the description/ })).toBeVisible();
  await expect(page.locator(".monaco-editor .squiggly-error").first()).toBeAttached();
});

test("the editor suggests keys and explains them", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click(); // the app opens on the Project page
  await page.locator(".monaco-editor").click();
  await page.keyboard.type("(neurons=[(name=a, dynamics=bistable_integrator, thresh");
  await page.keyboard.press("Control+Space");
  const widget = page.locator(".suggest-widget");
  await expect(widget).toBeVisible();
  // The bistable thresholds, offered because of its dynamics; not the plain threshold (threshold_adaptation is another key).
  await expect(widget).toContainText("tonic_on_threshold");
  await expect(widget.getByRole("option", { name: /^threshold(?!_)/ })).toHaveCount(0);
  await page.screenshot({ path: "test-results/editor.png" });
  await page.keyboard.press("Escape");
  for (let i = 0; i < "thresh".length; i++) await page.keyboard.press("Backspace");
  // Hover help on a key.
  await page.keyboard.type("decay_time=250 ms, position=[0, 0, 0])])");
  // Monaco shows hover help after a delay; hover again if the first one landed while the editor was settling.
  const help = page.locator(".monaco-hover").filter({ hasText: "decay time constant" });
  await expect(async () => {
    await page.mouse.move(0, 0);
    await page.getByText("decay_time", { exact: true }).hover();
    await expect(help).toBeVisible({ timeout: 1500 });
  }).toPass({ timeout: 10_000 });
  // With the details: the equation, and when it doesn't apply.
  await expect(help).toContainText("u(t + Δ) = u(t) × e^(−Δ/τ)");
  await expect(help).toContainText("for resonators, which use");
  await page.screenshot({ path: "test-results/editor-hover.png" });
  // A longer one, with a list.
  const dynamics = page.locator(".monaco-hover").filter({ hasText: "leaky integrate-and-fire" });
  await expect(async () => {
    await page.mouse.move(0, 0);
    await page.getByText("dynamics", { exact: true }).hover();
    await expect(dynamics).toBeVisible({ timeout: 1500 });
  }).toPass({ timeout: 10_000 });
  await page.screenshot({ path: "test-results/editor-hover-dynamics.png" });
  // An equation's symbols are defined under it.
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.type("(learning_rules=[(name=l, rule=stdp_hard, potentiation=0.01, potentiation_time=20 ms)])");
  const potentiation = page.locator(".monaco-hover").filter({ hasText: "how long before the receiver's new spike it arrived" });
  await expect(async () => {
    await page.mouse.move(0, 0);
    await page.getByText("potentiation", { exact: true }).hover();
    await expect(potentiation).toBeVisible({ timeout: 1500 });
  }).toPass({ timeout: 10_000 });
  await page.screenshot({ path: "test-results/editor-hover-symbols.png" });
});

test("open a .boo file and download it again (browser projects)", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("file-input").setInputFiles(example("ring.boo"));
  await page.getByTestId("open-project-edit").click(); // opened: edit it (not run)
  await expect(page.locator(".monaco-editor")).toContainText("hidden-101"); // switched to the editor
  await page.getByTestId("nav-projects").click();
  await expect(page.getByLabel("Project name")).toHaveValue("ring");
  const [download] = await Promise.all([page.waitForEvent("download"), page.getByTestId("download-network").click()]);
  expect(readFileSync(await download.path(), "utf8")).toBe(readFileSync(example("ring.boo"), "utf8"));
});

test("a quiet network explains itself; background input on its inputs brings it to life", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "line-sensor-layers-wta", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("69 neurons")).toBeVisible();

  // Nothing drives the input layer: no spikes, and the page says why.
  await page.getByTestId("start").click();
  await expect(page.getByText("No spikes in the last second")).toBeVisible({ timeout: 5000 });
  await page.getByTestId("stop").click();

  // Background input on the input layer, then build and run again.
  await addBackground(page, { neurons: "input-", hz: 20, mv: 6 });
  await page.getByTestId("build").click();
  await page.getByTestId("start").click();
  await expect(page.getByTestId("timing")).toContainText(/Spikes\s*[1-9][\d,]*\s*\/\s*s/, { timeout: 5000 });
  await expect(page.getByText("No spikes in the last second")).toBeHidden();
  await page.waitForTimeout(1500);
  await page.screenshot({ path: "test-results/line-sensor.png", fullPage: true });
  await page.getByTestId("stop").click();
});

test("number fields can be emptied and retyped", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click(); // the app opens on the Project page
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "ring", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-inputs").click();
  await page.getByTestId("add-poisson").click();
  const rate = page.getByLabel("Hz per neuron", { exact: true });
  await rate.click();
  await rate.press("ControlOrMeta+a");
  await rate.press("Backspace");
  await expect(rate).toHaveValue(""); // empty, not a minimum like 0.001
  await expect(rate).toHaveAttribute("aria-invalid", "true");
  await rate.pressSequentially("0.5");
  await expect(rate).toHaveValue("0.5");
  await expect(rate).not.toHaveAttribute("aria-invalid");

  // Emptied and left: the last valid value comes back.
  await rate.press("ControlOrMeta+a");
  await rate.press("Backspace");
  await expect(rate).toHaveValue("");
  await page.getByLabel("Description").click();
  await expect(rate).toHaveValue("0.5");

  // The same on the Run page.
  await page.getByTestId("nav-run").click();
  const seed = page.getByLabel("Seed", { exact: true });
  const shards = page.getByLabel("Shards", { exact: true });
  await seed.fill("3");
  await seed.fill("");
  await expect(seed).toHaveValue("");
  await shards.click();
  await expect(seed).toHaveValue("3");

  // Shards can stay empty: one per fast core, which it shows.
  await shards.fill("3");
  await seed.click();
  await expect(shards).toHaveValue("3");
  await shards.fill("");
  await seed.click();
  await expect(shards).toHaveValue("");
  await expect(shards).toHaveAttribute("placeholder", /^\d+$/);
});

test("the no-spikes toast waits for a simulated second of silence: 8 wall seconds at ×1/8", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "line-sensor-layers-wta", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("69 neurons")).toBeVisible();
  const slider = page.getByRole("slider").first();
  await slider.focus();
  for (let i = 0; i < 3; i++) await page.keyboard.press("ArrowLeft"); // ×1 → ×1/8
  await expect(page.getByText(/Speed ×(1\/8|0\.125)/)).toBeVisible();

  await page.getByTestId("start").click();
  const toast = page.getByText("No spikes in the last second");
  await page.waitForTimeout(4000); // at ×1 it would have shown after about a second
  await expect(toast).toBeHidden();
  await expect(toast).toBeVisible({ timeout: 8000 });
  await page.getByTestId("stop").click();
  await expect(toast).toBeHidden();
});

test("a session on the engine can be picked while on the Run page", async ({ page, baseURL }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const client = await WebSocketClient.connect(baseURL!);
  const { id } = await client.createSession("elsewhere", "(neurons=[(name=one, position=[0, 0, 0]), (name=two, position=[50, 0, 0])])");
  try {
    await client.build(id, {});
    await page.goto("/");
    await expect(page.getByTestId("connection")).toHaveText("connected");
    await page.getByTestId("nav-run").click();
    await expect(page.getByText("Open or write a network on the Network page")).toBeVisible();
    await page.getByTestId("session-picker").click();
    await page.getByRole("option", { name: /elsewhere/ }).click();
    await expect(page.getByTestId("state")).toHaveText("ready");
    await expect(page.getByText("2 neurons").first()).toBeVisible();
    expect(errors).toEqual([]);
  } finally {
    await client.closeSession(id);
    client.close();
  }
});
