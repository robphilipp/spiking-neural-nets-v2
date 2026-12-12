import { expect, test } from "@playwright/test";

// A project folder in a mocked desktop app (the Tauri file commands answer from this map).
const PNG = [137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 255, 255, 63, 0, 5, 254, 2, 254, 167, 53, 129, 132, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
const FILES: Record<string, string> = {
  "/p/demo/project.toml": 'name = "demo"\nnetwork = "network.boo"\ndocs = "docs/notes.md"\n',
  "/p/demo/network.boo": "()",
  "/p/demo/docs/notes.md":
    "# Demo notes\n\nIntro with an image: ![pic](img/pic.png)\n\nSee [the extra page](extra.md#details) or [jump](#later), or [the web](https://example.com), or [a file](../network.boo).\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\n" +
    Array.from({ length: 60 }, (_, i) => `Filler line ${i}.\n`).join("\n") +
    "\n## Later\n\nThe end.\n",
  "/p/demo/docs/extra.md": "# Extra page\n\nSome text.\n\n## Details\n\nMore details.\n\n[back to the notes](notes.md)\n",
  "/p/plain/project.toml": 'name = "plain"\nnetwork = "network.boo"\n',
  "/p/plain/network.boo": "()",
};

test("the Notes button opens the project's notes in a resizable right-hand drawer with a table of contents and working links", async ({ page }) => {
  await page.addInitScript(
    ({ files, png }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify(["/p/demo", "/p/plain"]));
      const dirs: Record<string, string[]> = { "/p/demo/docs": ["notes.md", "extra.md", "img"], "/p/demo/docs/img": ["pic.png"] };
      (window as any).__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: any) => {
          if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
          if (cmd === "plugin:fs|exists") return args.path in files || args.path in dirs || args.path.endsWith("pic.png");
          if (cmd === "plugin:fs|read_text_file") return Array.from(new TextEncoder().encode(files[args.path] ?? ""));
          if (cmd === "plugin:fs|read_file") return png;
          if (cmd === "plugin:fs|read_dir") {
            return (dirs[args.path] ?? []).map((name) => ({ name, isDirectory: !name.includes("."), isFile: name.includes("."), isSymlink: false }));
          }
          return null;
        },
      };
    },
    { files: FILES, png: PNG },
  );
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto("/");

  // Enabled only where project.toml has a docs entry.
  const buttons = page.getByTestId("recent-notes");
  await expect(buttons).toHaveCount(2);
  await expect(buttons.nth(0)).toBeEnabled();
  await expect(buttons.nth(1)).toBeDisabled();

  // Opens at 3/4 of the window, on the right.
  await buttons.nth(0).click();
  const drawer = page.getByTestId("notes-drawer");
  await expect(drawer).toBeVisible();
  await expect.poll(async () => { const b = (await drawer.boundingBox())!; return b.x + b.width; }).toBe(1200); // (after it has slid in)
  expect(Math.abs((await drawer.boundingBox())!.width - 900)).toBeLessThan(3);
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Demo notes" })).toBeVisible();
  await expect(page.getByTestId("doc-mermaid")).toBeVisible({ timeout: 15_000 });
  await expect.poll(() => page.getByTestId("doc-page").locator("img").evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0);

  // Resizable by its left edge.
  const handle = (await page.getByTestId("notes-resize").boundingBox())!;
  await page.mouse.move(handle.x + 1, handle.y + 200);
  await page.mouse.down();
  await page.mouse.move(600, handle.y + 200, { steps: 5 }); // the left edge at 600: 600 wide
  await page.mouse.up();
  expect(Math.abs((await drawer.boundingBox())!.width - 600)).toBeLessThan(4);

  // The Contents dropdown lists the pages in the docs folder (by their titles), with the current page's headings.
  await page.getByTestId("notes-contents").click();
  const toc = page.getByTestId("notes-toc");
  await expect(toc).toContainText("Demo notes");
  await expect(toc).toContainText("Extra page");
  await expect(toc).toContainText("Later");

  // Links: to another page at a heading, and back; to a heading in the page; external and non-page links.
  await page.getByTestId("notes-toc-page-docs/extra.md").click();
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Extra page" })).toBeVisible();
  await page.getByTestId("doc-page").getByRole("link", { name: "back to the notes" }).click();
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Demo notes" })).toBeVisible();
  await page.getByTestId("notes-back").click();
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Extra page" })).toBeVisible();
  await page.getByTestId("notes-forward").click();
  await page.getByTestId("doc-page").getByRole("link", { name: "the extra page" }).click();
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Details" })).toBeInViewport();
  await page.getByTestId("notes-back").click();
  await page.getByTestId("doc-page").getByRole("link", { name: "jump" }).click();
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Later" })).toBeInViewport();
  // Picking a heading of the current page from the contents goes there, and closes the dropdown.
  await page.getByTestId("notes-body").evaluate((e) => e.scrollTo({ top: 0 }));
  await page.getByTestId("notes-contents").click();
  await page.getByTestId("notes-toc").getByRole("menuitem", { name: "Later" }).click();
  await expect(page.getByTestId("notes-toc")).toHaveCount(0);
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Later" })).toBeInViewport();
  await expect(page.getByRole("link", { name: "the web" })).toHaveAttribute("href", "https://example.com");
  await expect(page.getByText("a file")).not.toHaveAttribute("href", /./); // not a page: no link

  // Clicking outside the drawer leaves it open; the Close button closes it.
  await page.mouse.click(20, 400);
  await expect(drawer).toBeVisible();
  await page.getByTestId("notes-close").click();
  await expect(drawer).toHaveCount(0);
});

test("when the app may not read the project's subfolders, the drawer says so and picking the folder again fixes it", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem("spikes.recentProjects", JSON.stringify(["/p/demo"]));
    let allowed = false;
    (window as any).__TAURI_INTERNALS__ = {
      transformCallback: () => 1,
      invoke: async (cmd: string, args: any) => {
        if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
        if (cmd === "plugin:dialog|open") {
          allowed = args.options?.recursive === true;
          return "/p/demo";
        }
        if (cmd === "plugin:fs|exists") return true;
        if (cmd === "plugin:fs|read_text_file") {
          if (args.path.endsWith("project.toml")) return Array.from(new TextEncoder().encode('name = "demo"\ndocs = "docs/notes.md"\n'));
          if (!allowed) throw `forbidden path: ${args.path}, maybe it is not allowed on the scope for \`allow-read-text-file\` permission in your capability file`;
          return Array.from(new TextEncoder().encode("# Allowed now\n"));
        }
        if (cmd === "plugin:fs|read_dir") return allowed ? [{ name: "notes.md", isFile: true, isDirectory: false, isSymlink: false }] : [];
        return null;
      },
    };
  });
  await page.goto("/");
  await page.getByTestId("recent-notes").click();
  await expect(page.getByTestId("notes-error")).toContainText("forbidden path");
  await page.getByTestId("notes-allow").click(); // asks for the folder, with its subfolders (recursive)
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Allowed now" })).toBeVisible();
  await expect(page.getByTestId("notes-error")).toHaveCount(0);
});

test("an opened project's dialog has a Notes button that opens the notes over it, and the dialog is back when they close", async ({ page }) => {
  await page.addInitScript(
    ({ files }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify(["/p/demo", "/p/plain"]));
      (window as any).__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (cmd: string, args: any) => {
          if (cmd === "plugin:path|join") return args.paths.join("/").replace(/\/+/g, "/");
          if (cmd === "plugin:fs|exists") return args.path in files;
          if (cmd === "plugin:fs|read_text_file") return Array.from(new TextEncoder().encode(files[args.path] ?? ""));
          if (cmd === "plugin:fs|read_dir") {
            if (args.path === "/p/demo/docs") return [{ name: "notes.md", isFile: true, isDirectory: false, isSymlink: false }];
            return [];
          }
          return null;
        },
      };
    },
    { files: FILES },
  );
  await page.goto("/");
  // A project with notes: the button is there.
  await page.getByTestId("recent-project").nth(0).click();
  const dialog = page.getByTestId("open-project-dialog");
  await expect(dialog).toBeVisible();
  await page.getByTestId("open-project-docs").click();
  await expect(page.getByTestId("notes-drawer")).toBeVisible();
  await expect(page.getByTestId("doc-page").getByRole("heading", { name: "Demo notes" })).toBeVisible();
  await expect(dialog).toHaveCount(0); // out of the way while the notes are open
  await page.getByTestId("notes-close").click();
  await expect(page.getByTestId("notes-drawer")).toHaveCount(0);
  await expect(dialog).toBeVisible(); // and back, as it was
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);

  // A project without notes: no button.
  await page.getByTestId("recent-project").nth(1).click();
  await expect(dialog).toBeVisible();
  await expect(page.getByTestId("open-project-docs")).toHaveCount(0);
});
