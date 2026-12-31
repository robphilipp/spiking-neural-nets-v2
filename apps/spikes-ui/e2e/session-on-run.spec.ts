import { expect, test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";

// The Run page is there without a network at first: when a session is opened from it, and when a big network's details
// arrive after the page was opened.
test("a session can be opened and left while the Run page shows", async ({ page, baseURL }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const client = await WebSocketClient.connect(baseURL!);
  const { id } = await client.createSession("picked", "(populations=[(name=cell, count=7, line=(from=[0, 0, 0], to=[90, 0, 0]))])");
  await client.build(id);
  try {
    await page.goto("/");
    await expect(page.getByTestId("connection")).toHaveText("connected");
    await page.getByTestId("nav-run").click();
    const none = page.getByText("Open or write a network on the Network page and apply it first.");
    await expect(none).toBeVisible();
    for (let k = 0; k < 2; k++) {
      await page.getByTestId("session-picker").click();
      await page.getByRole("option", { name: /^picked/ }).click();
      await expect(page.getByText("7 neurons").first()).toBeVisible();
      await page.getByTestId("session-picker").click();
      await page.getByRole("option", { name: "New session" }).click();
      await expect(none).toBeVisible();
    }
    expect(errors).toEqual([]);
  } finally {
    await client.closeSession(id);
  }
});
