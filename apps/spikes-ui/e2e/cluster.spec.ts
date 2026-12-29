import { expect, type Page, test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";
import { addBackground, setMachines } from "./helpers";

/** Builds the line-sensor network with background input, on these nodes (null: the machines set before); returns the
 *  spike count after a 1 s run. */
async function runLineSensor(page: Page, baseURL: string, nodes: string | null, nodeDelayMs = 0): Promise<number> {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-settings").click();
  if (nodes !== null) await setMachines(page, nodes);
  await page.getByTestId("node-delay").fill(String(nodeDelayMs));
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "line-sensor-layers-wta", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "input-", hz: 100 });
  await page.getByLabel("Shards").fill("2");
  await page.getByTestId("build").click();
  await expect(page.getByText("69 neurons")).toBeVisible({ timeout: 20_000 });
  await page.getByLabel("As fast as possible").check();
  await page.getByLabel("Run for (s)").fill("1");
  await page.getByLabel("Run for (s)").blur();
  await page.getByTestId("start").click();
  const session = Number(/session (\d+)/.exec(await page.getByTestId("session-picker").innerText())![1]);
  const client = await WebSocketClient.connect(baseURL);
  await expect
    .poll(async () => (await client.listSessions()).find((s) => s.id === session), { timeout: 20_000 })
    .toMatchObject({ state: "ready", simMs: 1000 });
  const network = await client.getNetwork(session);
  let spikes = 0;
  for (const n of network.neurons) spikes += (await client.queryNeuron(session, n.index)).spikes;
  client.close();
  return spikes;
}

/** How often the nodes checked in with each other. */
async function checkIns(page: Page): Promise<number> {
  const text = await page.getByTestId("cluster").innerText();
  return Number(/([\d,]+) check-ins/.exec(text)![1]!.replaceAll(",", ""));
}

test("a longer delay between nodes needs fewer check-ins, and keeps its results", async ({ page, baseURL }) => {
  test.setTimeout(120_000);
  const nodes = "127.0.0.1:17091, 127.0.0.1:17092";
  await runLineSensor(page, baseURL!, nodes);
  await expect(page.getByTestId("cluster-node-delay")).toHaveCount(0);
  await expect(page.getByTestId("cluster")).toContainText("check-ins");
  await expect(page.getByTestId("cluster-waited")).toHaveText(/^waited \d+\.\d\d s, \d+\.\d\d s of it for the network$/);
  const before = await checkIns(page);
  const spikes = await runLineSensor(page, baseURL!, nodes, 5);
  await expect(page.getByTestId("cluster-node-delay")).toHaveText("≥ 5 ms between nodes");
  expect(spikes).toBeGreaterThan(100);
  // At most one per 5 ms of the 1 s run (and one more at each end).
  expect(await checkIns(page)).toBeLessThanOrEqual(202);
  expect(before).toBeGreaterThan(400);
  expect(await runLineSensor(page, baseURL!, nodes, 5)).toBe(spikes);
});

test("a network spread over two node agents runs exactly as on the server alone, with the same screens", async ({ page, baseURL }) => {
  test.setTimeout(120_000);
  const alone = await runLineSensor(page, baseURL!, "");
  expect(alone).toBeGreaterThan(100);
  await expect(page.getByTestId("cluster")).toHaveCount(0);

  const spread = await runLineSensor(page, baseURL!, "127.0.0.1:17091, 127.0.0.1:17092");
  expect(spread).toBe(alone); // queried neuron by neuron: most live on the other nodes
  const panel = page.getByTestId("cluster");
  await expect(panel).toContainText("Cluster · 3 nodes");
  await expect(panel.getByTestId("cluster-node")).toHaveCount(3);
  await expect(panel).toContainText("127.0.0.1:17092");
  // Spikes crossed to the nodes (this network sends none back to the coordinator's neurons).
  await expect(panel.getByTestId("cluster-node").nth(2)).toContainText(/[1-9][\d,]+\s*\d/);
  // Every node says how busy it was.
  for (let i = 0; i < 3; i++) {
    await expect(panel.getByTestId("cluster-busy").nth(i)).toHaveText(/^\d+%$/);
    await expect(panel.getByTestId("cluster-busiest").nth(i)).toHaveText(/^\d+%$/);
  }
  // The usual views show the whole network: spikes from every node reach the raster.
  await expect(page.getByText("No spikes in the last second")).toHaveCount(0);

  // Best effort, at real time: each node follows its copy of the clock; the panel shows each link's timeliness, and how
  // far behind each node is.
  await expect(page.getByTestId("cluster-behind")).toHaveCount(0);
  await page.getByTestId("lockstep").uncheck();
  await page.getByLabel("As fast as possible").uncheck();
  await page.getByTestId("auto-slowdown").check();
  await page.getByLabel("Run for (s)").fill("1.5");
  await page.getByLabel("Run for (s)").blur();
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
  await expect(page.getByTestId("cluster-behind")).toHaveCount(3);
  await expect(page.getByTestId("cluster-behind").nth(2)).toHaveText(/^\d+ ms$/);
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 15_000 });
  await expect(page.getByTestId("cluster-behind").nth(2)).toHaveText("—");
  await expect(page.getByTestId("cluster-links")).toBeVisible({ timeout: 5000 });
  await expect(page.getByTestId("cluster-link").first()).toContainText("→");
  await expect(page.getByTestId("cluster-link").first()).toContainText("%");
  await page.screenshot({ path: "test-results/cluster.png", fullPage: true });
});

test("a faster machine gets a larger share, with the same results, and the panel suggests one", async ({ page, baseURL }) => {
  test.setTimeout(120_000);
  const alone = await runLineSensor(page, baseURL!, "");
  await page.getByTestId("nav-settings").click();
  await setMachines(page, "127.0.0.1:17091, slow=127.0.0.1:17092");
  const share = page.getByTestId("machine-share");
  const partitions = page.getByTestId("machine-partitions");
  const rest = page.getByTestId("main-share");
  await expect(rest).toHaveText("33.3 the rest");
  await expect(share.nth(0)).toHaveValue("33.3");
  await expect(partitions).toHaveText([/^22 /, /^21 /, /^21 /]);
  await expect(page.getByTestId("machine-name").nth(1)).toHaveValue("slow");
  // Changing one changes main's, and nobody else's.
  await share.nth(0).fill("12.5");
  await expect(rest).toHaveText("54.2 the rest");
  await expect(share.nth(1)).toHaveValue("33.3");
  await expect(page.getByTestId("machines-bar")).toHaveAttribute("aria-label", "main: 54.2%, 127.0.0.1:17091: 12.5%, slow: 33.3%");
  await expect(partitions.nth(1)).toHaveText("8 · 4 per shard");
  await expect(partitions.nth(2)).toHaveText("21 · 10–11 per shard (even at 31.3% or 34.4%)");
  await page.getByTestId("machines").locator("..").locator("..").screenshot({ path: "test-results/machines-table.png" });
  // One not in use leaves its own to main, and keeps its settings for later.
  await page.getByTestId("machine-use").nth(0).uncheck();
  await expect(rest).toHaveText("66.7 the rest");
  await expect(partitions.nth(1)).toHaveText("not used");
  await share.nth(1).fill("25");
  await expect(rest).toHaveText("75 the rest");
  await page.getByTestId("machine-shards").nth(2).fill("20");
  await page.getByTestId("machine-shards").nth(2).blur();
  await expect(page.getByText("slow gets 16 of the 64 partitions, too few for its 20 shards")).toBeVisible();
  await page.getByTestId("machine-shards").nth(2).fill("1");
  await page.getByTestId("machine-shards").nth(2).blur();
  await expect(partitions).toHaveText(["48 · 24 per shard", "not used", "16 · 16 per shard"]);
  await expect(page.locator("[aria-invalid=true]")).toHaveCount(0);
  await page.screenshot({ path: "test-results/machines.png", fullPage: true });
  // Remembered.
  await page.reload();
  await page.getByTestId("nav-settings").click();
  await expect(partitions).toHaveText([/^48 /, "not used", "16 · 16 per shard"]);
  await expect(share.nth(0)).toHaveValue("12.5");

  expect(await runLineSensor(page, baseURL!, null)).toBe(alone);
  await expect(page.getByTestId("cluster-share")).toHaveText(["75%", "25%"]);

  // Nearly everything on the slow one: the panel says how to divide it better after a run, and does it.
  await page.getByTestId("nav-settings").click();
  await share.nth(1).fill("90");
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "populations", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await page.getByTestId("nav-inputs").click();
  await page.getByTestId("source-row-background").click();
  await page.getByLabel("Target neurons", { exact: true }).fill("exc-");
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("4,000 neurons")).toBeVisible({ timeout: 20_000 });
  await expect(page.getByTestId("cluster-share")).toHaveText(["9.4%", "90.6%"]);
  const suggestion = page.getByTestId("cluster-suggestion");
  await expect(suggestion).toContainText("After a run, this says whether another split");
  await page.getByLabel("As fast as possible").check();
  await page.getByLabel("Run for (s)").fill("0.5");
  await page.getByLabel("Run for (s)").blur();
  await page.getByTestId("start").click();
  await expect(suggestion).toContainText("When the run has ended");
  await expect(suggestion).toContainText("Suggested split: ", { timeout: 30_000 });
  const [main, slow] = /split: ([\d.]+)% \/ ([\d.]+)%/.exec(await suggestion.innerText())!.slice(1).map(Number) as [number, number];
  expect(main + slow).toBeCloseTo(100, 0);
  expect(slow).toBeLessThan(75);
  await page.getByTestId("cluster").screenshot({ path: "test-results/suggestion.png" });
  await page.getByTestId("use-suggestion").click();
  await expect(suggestion).toContainText("Set: the next build uses it.");
  await page.getByTestId("build").click();
  await expect(page.getByTestId("cluster-share")).toHaveText([`${main}%`, `${slow}%`]);
  await expect(suggestion).toContainText("After a run, this says whether another split");
});

test("the settings say what the network to each machine allows, before anything is built on it", async ({ page, baseURL }) => {
  await page.goto(baseURL!);
  await page.getByTestId("nav-settings").click();
  await expect(page.getByTestId("network-check")).toHaveCount(0);
  await setMachines(page, "near=127.0.0.1:17091, gone=127.0.0.1:9");
  const trips = page.getByTestId("round-trip");
  await expect(trips).toHaveText([/^[\d.]+ ms \(up to [\d.]+ ms\)$/, "—"], { timeout: 10_000 });
  // Every message is a dot, which says what it was.
  expect(await page.getByTestId("ping").count()).toBeGreaterThanOrEqual(5);
  await page.getByTestId("ping").first().hover({ force: true });
  await expect(page.getByTestId("ping-tooltip")).toHaveText(/^[\d.]+ ms · message \d+ of \d+$/);
  await expect(page.getByTestId("machine-unreachable")).toContainText("gone can't be used now");
  const limit = page.getByTestId("network-limit");
  await expect(limit).toContainText("1,000 times per simulated second");
  await page.getByTestId("node-delay").fill("5");
  await expect(limit).toContainText("With a shortest delay of 5 ms between nodes, they check in with each other 200 times");
  await page.screenshot({ path: "test-results/network-check.png", fullPage: true });
  // Too many check-ins to keep up with real time: it says what helps.
  await expect(limit).not.toContainText("raises the limit");
  await page.getByTestId("node-delay").fill("0.001");
  await expect(limit).toContainText("A longer shortest delay (below) raises the limit");
  await limit.screenshot({ path: "test-results/network-limit.png" });
  await page.getByTestId("node-delay").fill("5");
  // Only the machines in use are checked.
  await page.getByTestId("machine-use").nth(1).uncheck();
  await expect(trips).toHaveCount(1);
  await expect(page.getByTestId("machine-unreachable")).toHaveCount(0);
  await page.getByTestId("check-again").click();
  await expect(trips).toHaveText(/^[\d.]+ ms/, { timeout: 10_000 });
});

test("a machine runs a shard per fast core, unless set", async ({ page, baseURL }) => {
  await page.goto(baseURL!);
  await page.getByTestId("nav-settings").click();
  await setMachines(page, "near=127.0.0.1:17091, gone=127.0.0.1:9", "");
  await expect(page.getByTestId("round-trip")).toHaveCount(2, { timeout: 10_000 });
  // It's the same machine as the engine's; one that doesn't answer gets the Run page's number.
  const shards = page.getByTestId("machine-shards");
  await expect(page.getByTestId("main-cores")).toHaveCount(0);
  await shards.nth(0).fill("50");
  await shards.nth(0).blur();
  const cores = /^(\d+) fast core/.exec(await page.getByTestId("main-cores").innerText())![1]!;
  await expect(shards.nth(1)).toHaveAttribute("placeholder", cores);
  await expect(shards.nth(2)).toHaveAttribute("placeholder", "50");
  await shards.nth(0).fill("");
  await shards.nth(0).blur();
  await expect(shards.nth(0)).toHaveAttribute("placeholder", cores);
  await page.getByTestId("machines").screenshot({ path: "test-results/cores.png" });
  // Never more than its partitions.
  await page.getByTestId("machine-share").nth(0).fill("1.6");
  await expect(shards.nth(1)).toHaveAttribute("placeholder", "1");
  await shards.nth(1).fill("3");
  await shards.nth(1).blur();
  await expect(page.getByText("near gets 1 of the 64 partitions, too few for its 3 shards")).toBeVisible();
  // Remembered with the machine.
  await shards.nth(1).fill("");
  await shards.nth(1).blur();
  await page.getByTestId("machine-share").nth(0).fill("50");
  await page.reload();
  await page.getByTestId("nav-settings").click();
  await expect(shards.nth(1)).toHaveAttribute("placeholder", cores);
});

test("a division that can't be built is refused, and the network there was still runs", async ({ page, baseURL }) => {
  test.setTimeout(60_000);
  await runLineSensor(page, baseURL!, "127.0.0.1:17091, slow=127.0.0.1:17092");
  await page.getByTestId("nav-settings").click();
  const shards = page.getByTestId("machine-shards").nth(1);
  const name = page.getByTestId("machine-name").nth(0);
  const share = page.getByTestId("machine-share").nth(0);
  const invalid = page.locator("[aria-invalid=true]");
  // What a field can't take is marked, and gone when it's left.
  for (const [field, text, before] of [[shards, "100", "2"], [share, "66", "33.3"], [share, "x", "33.3"], [name, "main", ""], [name, "a=b", ""]] as const) {
    await field.fill(text);
    await expect(invalid).toHaveCount(1);
    await field.blur();
    await expect(field).toHaveValue(before);
    await expect(invalid).toHaveCount(0);
  }
  // A share can be typed with more decimals than are shown.
  await share.fill("");
  await share.pressSequentially("12.556");
  await expect(share).toHaveValue("12.556");
  await share.blur();
  await expect(share).toHaveValue("12.6");
  await expect(page.getByTestId("machine-partitions").nth(1)).toHaveText("8 · 4 per shard");
  await share.fill("1.5");
  await expect(page.getByText("127.0.0.1:17091 gets 1 of the 64 partitions, too few for its 2 shards")).toBeVisible();
  await page.getByTestId("nav-run").click();
  await page.getByTestId("build").click();
  await expect(page.getByText("127.0.0.1:17091 gets 1 of the network's 64 partitions")).toBeVisible();
  await expect(page.getByTestId("cluster-share")).toHaveText(["34.4%", "32.8%", "32.8%"]);
  await page.getByTestId("start").click();
  await expect(page.getByTestId("timing")).toContainText(/Simulated time\s*2\.0/, { timeout: 20_000 });
  await expect(page.getByTestId("state")).toHaveText("ready");
});
