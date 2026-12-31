import { expect, test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";
import { FOLDER, openAndBuild } from "./viewFixtures";

// Random input that belongs to the network's neurons (`background`): they fire without any input file, and the Inputs page says so.

test("the Inputs page shows the input that the network gives its neurons by itself", async ({ page, baseURL }) => {
  const at = (x: number) => `position=[${x}, 0, 0]`;
  const network = `(
    neuron_types=[(name=busy, membrane_noise=0 mV, decay_time=50 ms, background=[(rate=1000 Hz, input=0.5 mV)])],
    neurons=[(name=rest, type=busy, ${at(0)}), (name=also, type=busy, ${at(10)}), (name=quiet, ${at(20)})],
    populations=[(name=exc, count=17, line=(from=[30, 0, 0], to=[200, 0, 0]))],
  )`;
  const layout = 'name = "raster"\n[[chart]]\ntype = "raster"\n';
  await openAndBuild(page, "assemblies", { [`${FOLDER}/views/assemblies.view.toml`]: layout, [`${FOLDER}/network.boo`]: network });
  await page.getByTestId("nav-inputs").click();
  const note = page.getByTestId("own-background");
  await expect(note).toContainText("random input by itself in every run");
  await expect(note.getByRole("listitem")).toHaveText(["rest, also: 1,000 Hz of 0.5 mV each"]);
  await page.screenshot({ path: "test-results/own-background.png" });
  await page.getByTestId("nav-run").click();
  await page.getByTestId("start").click();
  const client = await WebSocketClient.connect(baseURL!);
  const id = Number(/session (\d+)/.exec(await page.getByTestId("session-picker").innerText())![1]);
  const spikes = async (neuron: number) => (await client.queryNeuron(id, neuron)).spikes;
  await expect.poll(() => spikes(1), { timeout: 15_000 }).toBeGreaterThan(20);
  client.close();
});
