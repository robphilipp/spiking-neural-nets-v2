import { expect, test } from "@playwright/test";

test("errors the engine reports outside any request are shown, counted and dismissable", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await expect(page.getByTestId("engine-error")).toHaveCount(0);

  // A malformed input batch, sent as the Inputs page sends its batches: the engine rejects it without a request id.
  const sendBad = () =>
    page.evaluate(() => {
      const client = (
        window as unknown as {
          __spikesClient: { sendBinary(data: ArrayBuffer): void };
        }
      ).__spikesClient;
      client.sendBinary(new Uint8Array([1, 2, 3]).buffer);
    });
  await sendBad();
  const banner = page.getByTestId("engine-error");
  await expect(banner).toContainText("The engine reported an error");
  await sendBad();
  await expect(banner).toContainText("(2 times)");

  // Visible on every page, until dismissed.
  await page.getByTestId("nav-inputs").click();
  await expect(banner).toBeVisible();
  await banner.getByRole("button").click();
  await expect(banner).toHaveCount(0);
});

test("a recording's way from the other machines, and what it lacks in the end, are shown", async ({ page }) => {
  // The engine's messages, and two of our own between them: a small run's recording would come too fast to be seen.
  let send = (_: object) => {};
  await page.routeWebSocket(/\/api\/ws/, (ws) => {
    ws.connectToServer();
    send = (message) => ws.send(JSON.stringify(message));
  });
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
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
  const session = Number(/session (\d+)/.exec(await page.getByTestId("session-picker").innerText())![1]);
  const notice = (n: object) => send({ type: "notice", session, notice: n });

  notice({ type: "collecting", doneBytes: 0, totalBytes: 0 });
  await expect(page.getByTestId("collecting")).toContainText("from the other machines…");
  await expect(page.getByTestId("pause")).toBeDisabled();
  notice({ type: "collecting", doneBytes: 3 << 20, totalBytes: 12 << 20 });
  await expect(page.getByTestId("collecting")).toContainText("3.0 MB of 12.0 MB");
  notice({ type: "recordingFailed", message: "it lacks what these machines recorded: …" });
  await page.getByTestId("stop").click();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(page.getByTestId("collecting")).toHaveCount(0);
  await expect(page.getByTestId("engine-error")).toContainText("the recording: it lacks what these machines recorded");
});
