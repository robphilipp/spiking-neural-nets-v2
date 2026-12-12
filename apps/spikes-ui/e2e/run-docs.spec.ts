import { expect, type Page, test } from "@playwright/test";

// Two project folders in a mocked desktop app (the Tauri file commands answer from this map): one with notes (`docs`)
// and a description (`@doc` comments), and one with neither.
const FILES: Record<string, string> = {
  "/p/documented/project.toml":
    '# @doc[start]\n# # A documented project\n#\n# It learns **two** patterns.\n# @doc[end]\nname = "documented"\nnetwork = "network.boo"\ndocs = "docs/notes.md"\n',
  "/p/documented/network.boo": "()",
  "/p/documented/docs/notes.md": "# Documented notes\n\nWhat was measured.\n",
  "/p/plain/project.toml": 'name = "plain"\nnetwork = "network.boo"\n',
  "/p/plain/network.boo": "()",
};

async function mockDesktop(page: Page) {
  await page.addInitScript(
    ({ files }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify(["/p/documented", "/p/plain"]));
      const dirs: Record<string, string[]> = { "/p/documented/docs": ["notes.md"] };
      (window as any).__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: any) => {
          if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
          if (cmd === "plugin:fs|exists") return args.path in files || args.path in dirs;
          if (cmd === "plugin:fs|read_text_file") return Array.from(new TextEncoder().encode(files[args.path] ?? ""));
          if (cmd === "plugin:fs|read_dir") {
            return (dirs[args.path] ?? []).map((name) => ({ name, isDirectory: false, isFile: true, isSymlink: false }));
          }
          return null;
        },
      };
    },
    { files: FILES },
  );
}

/** Opens a recent project (the nth), dismisses the run-or-edit question, and goes to the Run page. */
async function openOnRunPage(page: Page, nth: number) {
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("recent-project").nth(nth).click();
  const ask = page.getByTestId("open-project-dialog");
  await expect(ask).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  await page.getByTestId("nav-run").click();
}

test("the Run page's Notes and Description buttons open the project's notes and description", async ({ page }) => {
  await mockDesktop(page);
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto("/");

  // Only on the Run page.
  await expect(page.getByTestId("run-notes")).toHaveCount(0);
  await openOnRunPage(page, 0);
  const notesButton = page.getByTestId("run-notes");
  const descriptionButton = page.getByTestId("run-description");
  await expect(notesButton).toBeEnabled();
  await expect(descriptionButton).toBeEnabled();

  // Beside the session picker, Notes first.
  const picker = (await page.getByTestId("session-picker").boundingBox())!;
  const n = (await notesButton.boundingBox())!;
  const d = (await descriptionButton.boundingBox())!;
  expect(n.x).toBeGreaterThan(picker.x + picker.width - 1);
  expect(d.x).toBeGreaterThan(n.x + n.width - 1);

  // The description: as on the Project page, closed by Close, Escape, or a click outside it.
  await descriptionButton.click();
  const description = page.getByTestId("description-drawer");
  await expect.poll(async () => { const b = await description.boundingBox(); return b ? b.x + b.width : 0; }).toBe(1200); // (slid in)
  await expect(page.getByTestId("description-title")).toContainText("documented");
  await expect(page.getByTestId("description-body").getByRole("heading", { name: "A documented project" })).toBeVisible();
  await expect(page.getByTestId("description-body").locator("strong")).toHaveText("two");
  await page.getByTestId("description-close").click();
  await expect(description).toHaveCount(0);
  await descriptionButton.click();
  await expect(description).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(description).toHaveCount(0);
  await descriptionButton.click();
  await expect.poll(async () => { const b = await description.boundingBox(); return b ? b.x + b.width : 0; }).toBe(1200);
  await page.mouse.click(20, 400);
  await expect(description).toHaveCount(0);

  // The notes: as on the Project page, not closed by a click outside, but by Close or Escape.
  await notesButton.click();
  const notes = page.getByTestId("notes-drawer");
  await expect.poll(async () => { const b = await notes.boundingBox(); return b ? b.x + b.width : 0; }).toBe(1200);
  await expect(page.getByTestId("notes-title")).toContainText("documented");
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Documented notes" })).toBeVisible();
  await page.mouse.click(20, 400);
  await expect(notes).toBeVisible();
  await page.getByTestId("notes-close").click();
  await expect(notes).toHaveCount(0);
  await notesButton.click();
  await expect(notes).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(notes).toHaveCount(0);

  // A project with neither: both disabled.
  await openOnRunPage(page, 1);
  await expect(page.getByTestId("run-notes")).toBeDisabled();
  await expect(page.getByTestId("run-description")).toBeDisabled();
});
