import { type ChildProcess, spawn } from "node:child_process";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";
import { addBackground, setMachines } from "./helpers";

const SERVER = process.env.SPIKES_SERVER ?? "../../target/debug/spikes-server";
const PORT = 17093;

/** A node agent of its own, to be ended in the middle of a run. */
async function machine(): Promise<ChildProcess> {
  const agent = spawn(SERVER, ["--node", "--listen", `127.0.0.1:${PORT}`, "--recordings", join(tmpdir(), "spikes-e2e-going-on")], { stdio: "ignore" });
  await expect
    .poll(
      () =>
        new Promise((there) => {
          const socket = connect(PORT, "127.0.0.1", () => (socket.end(), there(true)));
          socket.on("error", () => there(false));
        }),
    )
    .toBe(true);
  return agent;
}

async function buildReward(page: Page, machines: string) {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-settings").click();
  await setMachines(page, machines);
  await page.getByTestId("nav-network").click();
  await page.getByLabel("Open an example").click();
  await page.getByRole("option", { name: "reward", exact: true }).click();
  await page.getByTestId("apply").click();
  await expect(page.getByTestId("network-status")).toHaveText("Applied");
  await addBackground(page, { neurons: "in-", hz: 20, mv: 6 });
  await page.getByTestId("build").click();
  await expect(page.getByText("3 neurons")).toBeVisible();
}

test("a machine is lost during a run, which goes on from its last save without it", async ({ page, baseURL }) => {
  test.setTimeout(90_000);
  const agent = await machine();
  try {
    await buildReward(page, `127.0.0.1:17091, lab=127.0.0.1:${PORT}`);
    await expect(page.getByTestId("cluster")).toContainText("Cluster · 3 nodes");
    await page.getByLabel("Record").check();
    await page.getByTestId("start").click();
    await page.waitForTimeout(700);
    await page.getByTestId("save-run").click();
    await expect(page.getByTestId("saved-note")).toContainText(/Saved at \d+\.\d\d s/);
    const savedAt = Number((await page.getByTestId("saved-note").textContent())!.match(/Saved at (\d+\.\d\d) s/)![1]);
    await page.waitForTimeout(700);

    agent.kill("SIGKILL");
    const failed = page.getByTestId("failed-run");
    await expect(failed).toContainText(`The run failed: the machine lab (127.0.0.1:${PORT}) is lost`, { timeout: 15_000 });
    await expect(page.getByTestId("state")).toHaveText("failed");
    await expect(page.getByTestId("start")).toBeDisabled();
    await expect(page.getByText("The engine reported an error")).toBeHidden(); // (the recording goes on, too)
    await page.screenshot({ path: "test-results/failed-run.png" });

    // Also for somebody who opens the session now.
    await page.getByTestId("session-picker").click();
    await page.getByRole("option", { name: /failed/ }).last().click();
    const goOn = failed.getByTestId("go-on");
    const from = Number((await goOn.textContent())!.match(/^Go on from (\d+\.\d) s$/)![1]);
    expect(Math.abs(from - savedAt)).toBeLessThan(0.06); // (each rounded)

    await goOn.click();
    await expect(page.getByTestId("state")).toHaveText("running");
    await expect(failed).toBeHidden();
    await expect(page.getByText(/^Without lab \(127\.0\.0\.1:17093\): Connection refused/)).toBeVisible();
    await expect(page.getByTestId("cluster")).toContainText("Cluster · 2 nodes");
    await expect(page.getByTestId("timing")).toContainText(/Spikes\s*[1-9][\d,]*\s*\/\s*s/, { timeout: 5000 });
    await page.screenshot({ path: "test-results/gone-on.png" });
    await page.getByTestId("stop").click();
    await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 15_000 });

    // One recording, from the beginning.
    const client = await WebSocketClient.connect(baseURL!);
    const [recording] = await client.listRecordings();
    client.close();
    expect(recording!.files.map((f) => f.name)).not.toContain("incomplete.txt");
    expect(recording!.files.map((f) => f.name)).toContain("spikes.parquet");
  } finally {
    agent.kill("SIGKILL");
  }
});

test("a failed run with no save says so", async ({ page }) => {
  test.setTimeout(60_000);
  const agent = await machine();
  try {
    await buildReward(page, `127.0.0.1:${PORT}`);
    await page.getByTestId("start").click();
    await page.waitForTimeout(300);
    agent.kill("SIGKILL");
    const failed = page.getByTestId("failed-run");
    await expect(failed).toContainText("There's no save of it to go on from", { timeout: 15_000 });
    await expect(failed.getByTestId("go-on")).toBeHidden();
    // Building starts again.
    await page.getByTestId("nav-settings").click();
    await setMachines(page, "");
    await page.getByTestId("nav-run").click();
    await page.getByTestId("build").click();
    await expect(page.getByTestId("state")).toHaveText("ready");
    await expect(failed).toBeHidden();
  } finally {
    agent.kill("SIGKILL");
  }
});
