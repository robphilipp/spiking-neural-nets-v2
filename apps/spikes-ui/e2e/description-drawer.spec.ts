import { expect, test } from "@playwright/test";

// Two project folders in a mocked desktop app (the Tauri file commands answer from this map): one whose project.toml
// has a description (`@doc` comments), and one without.
const FILES: Record<string, string> = {
  "/p/described/project.toml":
    '# @doc[start]\n# # A described project\n#\n# It learns **two** patterns, then recalls them.\n# @doc[end]\nname = "described"\nnetwork = "network.boo"\n',
  "/p/described/network.boo": "()",
  "/p/plain/project.toml": 'name = "plain"\nnetwork = "network.boo"\n',
  "/p/plain/network.boo": "()",
};

test("a recent project's Description button opens its description in a right-hand drawer", async ({ page }) => {
  await page.addInitScript(
    ({ files }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify(["/p/described", "/p/plain"]));
      (window as any).__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: any) => {
          if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
          if (cmd === "plugin:fs|exists") return args.path in files;
          if (cmd === "plugin:fs|read_text_file") return Array.from(new TextEncoder().encode(files[args.path] ?? ""));
          if (cmd === "plugin:fs|read_dir") return [];
          return null;
        },
      };
    },
    { files: FILES },
  );
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto("/");

  // To the right of each project's Notes button; enabled only where project.toml has a description.
  const buttons = page.getByTestId("recent-description");
  await expect(buttons).toHaveCount(2);
  await expect(buttons.nth(0)).toBeEnabled();
  await expect(buttons.nth(1)).toBeDisabled();
  const notes = (await page.getByTestId("recent-notes").nth(0).boundingBox())!;
  expect((await buttons.nth(0).boundingBox())!.x).toBeGreaterThan(notes.x + notes.width - 1);

  // Hovering a project no longer shows its description.
  await page.getByTestId("recent-project").nth(0).hover();
  await expect(page.getByRole("tooltip")).toHaveCount(0);

  // Opens on the right, with the project's name and its description, as Markdown.
  await buttons.nth(0).click();
  const drawer = page.getByTestId("description-drawer");
  await expect(drawer).toBeVisible();
  await expect.poll(async () => { const b = (await drawer.boundingBox())!; return b.x + b.width; }).toBe(1200); // (after it has slid in)
  await expect(page.getByTestId("description-title")).toContainText("described");
  await expect(page.getByTestId("description-body").getByRole("heading", { name: "A described project" })).toBeVisible();
  await expect(page.getByTestId("description-body").locator("strong")).toHaveText("two");
  // Its Contents dropdown lists its headings, and picking one closes it.
  await page.getByTestId("description-contents").click();
  await page.getByTestId("description-toc").getByRole("menuitem", { name: "A described project" }).click();
  await expect(page.getByTestId("description-toc")).toHaveCount(0);
  await expect(drawer).toBeVisible();

  // Closed by its Close button, by Escape, and by clicking outside it (unlike the notes).
  await page.getByTestId("description-close").click();
  await expect(drawer).toHaveCount(0);
  await buttons.nth(0).click();
  await expect(drawer).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(drawer).toHaveCount(0);
  await buttons.nth(0).click();
  await expect.poll(async () => { const b = await drawer.boundingBox(); return b ? b.x + b.width : 0; }).toBe(1200); // (once it has slid in)
  await page.mouse.click(20, 400);
  await expect(drawer).toHaveCount(0);
});
