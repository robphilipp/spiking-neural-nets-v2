import { expect, test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";

// Of a network of more than 50,000 neurons the engine sends the populations and some of the neurons: the page shows
// those, and still finds all the others.
test("a big network: some of its neurons are drawn, all can be found, inspected and driven", async ({ page, baseURL }) => {
  test.setTimeout(90_000);
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const client = await WebSocketClient.connect(baseURL!);
  const box = "random=(box=(corner=[0, 0, 0], size=[800, 800, 200]))";
  const { id } = await client.createSession(
    "big-one",
    `(neuron_types=[(name=cell, threshold=10 mV), (name=damper, extends=cell, inhibitory=true)], neurons=[(name=alone, type=cell, position=[5, 0, 0])],
      populations=[(name=few, type=damper, count=150, ${box}), (name=many, type=cell, count=120000, ${box})])`,
  );
  await client.build(id, { shards: 2 });
  try {
    await page.goto("/");
    await expect(page.getByTestId("connection")).toHaveText("connected");
    await page.getByTestId("session-picker").click();
    await page.getByRole("option", { name: /big-one/ }).click();
    await page.getByTestId("nav-run").click();
    await expect(page.getByText("120,151 neurons").first()).toBeVisible({ timeout: 20_000 });
    await expect(page.getByText(/Showing (49|50),\d{3} of 120,151 neurons, some of each population/)).toBeVisible();
    await page.getByTestId("network-3d").screenshot({ path: "test-results/big-network.png" });

    // One that isn't drawn: found by its name.
    const listed = new Set((await client.getNetwork(id)).listed.map((n) => n.index));
    const other = Array.from({ length: 100 }, (_, k) => 119_000 + k).find((k) => !listed.has(151 + k))!;
    await page.getByLabel(/Neurons \(up to/).fill(`many-${other}`);
    await page.getByRole("option", { name: `many-${other}`, exact: true }).click();
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("neuron-state")).toContainText(`many-${other}`);
    await expect(page.getByTestId("neuron-state")).toContainText("Threshold shift");

    // Channels by position: over neurons most of which came without theirs.
    await page.getByTestId("nav-inputs").click();
    await page.getByTestId("add-signal").click();
    await page.getByLabel("Target neurons", { exact: true }).fill("many-7");
    await expect(page.getByTestId("target-neurons-count")).toHaveText("· 11111");
    const editor = page.getByTestId("source-editor");
    await editor.getByLabel("Hz at 1").fill("300");
    await editor.getByLabel("mV per event").fill("15");
    await page.getByTestId("formula").fill("c == 3");
    await page.getByTestId("layout").click();
    await page.getByRole("option", { name: "axis (slabs by position)", exact: true }).click();
    await editor.getByLabel("Channels", { exact: true }).fill("8");
    await expect(page.getByTestId("channel-plan")).toHaveText("8 channels for 11111 target neurons");

    // Built with that input and run: only the fourth of the slabs is driven.
    await page.getByTestId("nav-run").click();
    await page.getByTestId("build").click();
    await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
    await page.getByLabel("Run for (s)").fill("0.1");
    await page.getByLabel("Run for (s)").blur();
    await page.getByTestId("start").click();
    await expect.poll(async () => (await client.listSessions()).find((s) => s.id === id), { timeout: 20_000 }).toMatchObject({ state: "ready", simMs: 100 });
    const targets = await client.getNeurons(id, Array.from({ length: 1000 }, (_, k) => 151 + 7000 + k));
    const inSlab = targets.filter((n) => n.position[0]! > 310 && n.position[0]! < 390).slice(0, 5);
    const outside = targets.filter((n) => n.position[0]! < 290 || n.position[0]! > 410).slice(0, 5);
    expect([inSlab.length, outside.length]).toEqual([5, 5]);
    for (const n of inSlab) expect((await client.queryNeuron(id, n.index)).spikes, n.name).toBeGreaterThan(3);
    for (const n of outside) expect((await client.queryNeuron(id, n.index)).spikes, n.name).toBe(0);

    await page.getByTestId("nav-deployment").click();
    await expect(page.getByTestId("deployment-hosts")).toContainText("120,151 (100%)");
    await expect(page.getByTestId("deployment-groups").locator("tbody tr").first()).toContainText("150 (100%)");
    expect(errors).toEqual([]);
  } finally {
    await client.closeSession(id);
    client.close();
  }
});
