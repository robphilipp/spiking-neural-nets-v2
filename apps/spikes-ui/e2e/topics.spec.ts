import { expect, type Page, test } from "@playwright/test";
import { mockDesktop, NETWORK } from "./viewFixtures";

// Topics on the desktop app's Topics page: folders of projects, with a topic.toml and notes of their own.

const project = (name: string, doc = "") => `${doc ? `# @doc[start]\n# ${doc}\n# @doc[end]\n` : ""}name = "${name}"\nnetwork = "network.boo"\n`;
const FILES = {
  "/t/rings/topic.toml": '# @doc[start]\n# # Rings\n#\n# What happens to **waves** on a ring?\n# @doc[end]\n\nname = "Rings"\ndocs = "docs/notes.md"\nprojects = ["ring-b", "gone"]\n',
  "/t/rings/docs/notes.md": "# Waves that go round\n\nStart with [ring-b](../ring-b/docs/more.md).\n",
  "/t/rings/ring-a/project.toml": project("ring-a", "The first ring."),
  "/t/rings/ring-a/network.boo": NETWORK,
  "/t/rings/ring-b/project.toml": project("ring-b", "The second ring."),
  "/t/rings/ring-b/network.boo": NETWORK,
  "/t/rings/ring-b/docs/more.md": "# More about ring b\n",
  "/loose/alpha/network.boo": NETWORK,
  "/loose/beta/project.toml": project("beta"),
  "/loose/beta/network.boo": NETWORK,
  "/loose/beta/views/a.view.toml": 'name = "a"\n',
  "/loose/beta/.git/config": "secret",
};

const written = (page: Page) => page.evaluate(() => (window as any).__written as Record<string, string>);
const pick = (page: Page, folder: string) => page.evaluate((f) => ((window as any).__pick = f), folder);
const projects = (page: Page) => page.getByTestId("topic-projects").getByTestId("topic-project");

test.beforeEach(async ({ page }) => {
  await mockDesktop(page, FILES);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
});

async function openRings(page: Page) {
  await pick(page, "/t/rings");
  await page.getByTestId("topic-open").click();
  await expect(page.getByTestId("topic-name")).toHaveText("Rings");
}

test("a topic shows its description, notes and projects, in its order, and is there after a restart", async ({ page }) => {
  await expect(page.getByTestId("nav-projects")).toHaveText("Topics");
  await openRings(page);
  await expect(page.getByTestId("topic-summary")).toHaveText("What happens to waves on a ring?");
  await expect(projects(page)).toHaveCount(3);
  await expect(projects(page).nth(0)).toContainText("ring-b");
  await expect(projects(page).nth(0)).toContainText("The second ring.");
  await expect(projects(page).nth(1)).toContainText("isn't there");
  await expect(projects(page).nth(1)).toBeDisabled();
  await expect(projects(page).nth(2)).toContainText("ring-a"); // not listed in topic.toml, but there
  await page.screenshot({ path: "test-results/topics.png" });

  // The topic's notes link to its projects' pages.
  await page.getByTestId("topic-own-notes").click();
  await expect(page.getByTestId("notes-body")).toContainText("Waves that go round");
  await page.getByTestId("notes-body").getByRole("link", { name: "ring-b" }).click();
  await expect(page.getByTestId("notes-body")).toContainText("More about ring b");
  await page.getByTestId("notes-close").click();
  await page.getByTestId("topic-own-description").click();
  await expect(page.getByTestId("description-body")).toContainText("What happens to waves on a ring?");
  await page.getByTestId("description-close").click();

  await page.reload();
  await expect(page.getByTestId("topic-entry")).toHaveText("Rings");
  await expect(projects(page)).toHaveCount(3);
});

test("a topic's project opens and runs; projects outside topics stay listed apart", async ({ page }) => {
  await openRings(page);
  await projects(page).nth(0).click();
  await page.getByTestId("open-project-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
  await page.getByTestId("nav-projects").click();
  await expect(page.getByTestId("project-topic")).toHaveText("In the topic rings: ");
  await expect(page.getByTestId("recent-project")).toHaveCount(1); // layouts: ring-b is under its topic
  await expect(page.getByTestId("recent-project")).toContainText("layouts");
});

test("a new topic, a new project in it, and a copy of an existing one", async ({ page }) => {
  await page.getByTestId("topic-new").click();
  await page.getByTestId("topic-dialog-name").fill("My Attractors!");
  await page.getByTestId("topic-dialog-doc").fill("States that **stay**.");
  await expect(page.getByTestId("topic-dialog-ok")).toBeDisabled(); // nowhere to put it yet
  await pick(page, "/t");
  await page.getByTestId("topic-dialog-location").click();
  await expect(page.getByTestId("topic-dialog-target")).toHaveText("/t/my-attractors");
  await page.getByTestId("topic-dialog").screenshot({ path: "test-results/topic-dialog.png" });
  await page.getByTestId("topic-dialog-ok").click();
  await expect(page.getByTestId("topic-name")).toHaveText("My Attractors!");
  await expect(page.getByTestId("topic-summary")).toHaveText("States that stay.");
  expect((await written(page))["/t/my-attractors/docs/notes.md"]).toContain("# My Attractors!");

  // A copy: every file but the hidden ones, and the original is left alone.
  await pick(page, "/loose/beta");
  await page.getByTestId("topic-copy-project").click();
  await expect(projects(page)).toHaveCount(1);
  const files = Object.keys(await written(page));
  expect(files).toContain("/t/my-attractors/beta/views/a.view.toml");
  expect(files.filter((f) => f.includes(".git") || f.startsWith("/loose"))).toEqual([]);
  // The same one again: refused, nothing overwritten.
  await page.getByTestId("topic-copy-project").click();
  await expect(page.getByTestId("topic-error")).toContainText("already has a folder called beta");
  // Something that isn't a project.
  await pick(page, "/loose");
  await page.getByTestId("topic-copy-project").click();
  await expect(page.getByTestId("topic-error")).toContainText("isn't a project");

  await page.getByTestId("topic-new-project").click();
  await page.getByTestId("topic-project-name").fill("Two States");
  await page.getByTestId("topic-project-ok").click();
  await expect(page.locator(".monaco-editor").first()).toBeVisible(); // straight to its (empty) network
  expect((await written(page))["/t/my-attractors/two-states/project.toml"]).toContain('name = "Two States"');
  await page.getByTestId("nav-projects").click();
  await expect(projects(page)).toHaveCount(2);
});

test("a folder of projects becomes a topic, its projects untouched; its name can be changed", async ({ page }) => {
  await pick(page, "/loose");
  await page.getByTestId("topic-open").click();
  await expect(page.getByTestId("topic-dialog")).toContainText("has no topic.toml");
  await page.getByTestId("topic-dialog-ok").click();
  await expect(projects(page)).toHaveCount(2);
  expect(Object.keys(await written(page)).sort()).toEqual(["/loose/docs/notes.md", "/loose/topic.toml"]);
  await page.getByTestId("topic-edit").click();
  await page.getByTestId("topic-dialog-name").fill("Odds and ends");
  await page.getByTestId("topic-dialog-ok").click();
  await expect(page.getByTestId("topic-name")).toHaveText("Odds and ends");
  await expect(page.getByTestId("topic-entry")).toHaveText("Odds and ends");
  expect((await written(page))["/loose/topic.toml"]).toMatch(/projects = \[\s*"alpha",\s*"beta"\s*\]/);
});

test("a project opens only once it's chosen what for, and can be closed", async ({ page }) => {
  await openRings(page);
  const mark = page.getByTestId("topic-project-open");
  await projects(page).nth(0).click();
  await expect(page.getByTestId("open-project-dialog")).toContainText("Open ring-b");
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("open-project-dialog")).toHaveCount(0);
  await expect(mark).toHaveCount(0);
  await expect(page.getByLabel("Project name")).toHaveValue("untitled");
  await projects(page).nth(0).click();
  await page.getByTestId("open-project-edit").click();
  await page.getByTestId("nav-projects").click();
  await expect(mark).toHaveCount(1);
  await page.screenshot({ path: "test-results/topics-open.png", animations: "disabled" });

  // Unsaved edits: closing it, or opening another, asks.
  await page.getByLabel("Project name").fill("renamed");
  await projects(page).nth(2).click();
  await expect(page.getByTestId("leave-project")).toContainText("Save the changes to renamed?");
  await page.keyboard.press("Escape");
  await expect(page.getByLabel("Project name")).toHaveValue("renamed");
  await page.getByTestId("topic-project-close").click();
  await page.getByTestId("leave-project-save").click();
  await expect(mark).toHaveCount(0);
  await expect(page.getByLabel("Project name")).toHaveValue("untitled");
  expect((await written(page))["/t/rings/ring-b/project.toml"]).toContain('name = "renamed"');

  // Giving them up, and going on to the other project.
  await projects(page).nth(0).click();
  await page.getByTestId("open-project-edit").click();
  await page.getByTestId("nav-projects").click();
  await page.getByLabel("Project name").fill("again");
  await projects(page).nth(2).click();
  await page.getByTestId("leave-project-discard").click();
  await page.getByTestId("open-project-edit").click();
  await page.getByTestId("nav-projects").click();
  await expect(page.getByLabel("Project name")).toHaveValue("ring-a");
  await page.getByTestId("project-close").click(); // nothing to ask
  await expect(mark).toHaveCount(0);
  expect((await written(page))["/t/rings/ring-b/project.toml"]).not.toContain("again");
});

test("a project is removed from its topic: moved elsewhere, or to the Trash", async ({ page }) => {
  await openRings(page);
  const remove = (i: number) => page.getByTestId("topic-project-remove").nth(i).click();
  const dialog = page.getByTestId("remove-project");
  await remove(1); // the one that isn't there: only off the list
  await expect(projects(page)).toHaveCount(2);
  expect((await written(page))["/t/rings/topic.toml"]).toMatch(/projects = \[\s*"ring-b"\s*\]/);

  // An open one with unsaved edits has to be settled first.
  await projects(page).nth(0).click();
  await page.getByTestId("open-project-edit").click();
  await page.getByTestId("nav-projects").click();
  await page.getByLabel("Project name").fill("renamed");
  await remove(0);
  await expect(page.getByTestId("remove-project-unsaved")).toBeVisible();
  await expect(page.getByTestId("remove-project-trash")).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await remove(0);
  await dialog.screenshot({ path: "test-results/remove-project.png" });
  await pick(page, "/t/rings");
  await page.getByTestId("remove-project-move").click();
  await expect(page.getByTestId("remove-project-error")).toContainText("the topic's own folder");
  await pick(page, "/loose");
  await page.getByTestId("remove-project-move").click();
  await expect(dialog).toHaveCount(0);
  await expect(projects(page)).toHaveCount(1);
  await expect(page.getByTestId("topic-project-open")).toHaveCount(0);
  await expect(page.getByLabel("Project name")).toHaveValue("untitled");
  await expect(page.getByTestId("recent-project").first()).toContainText("/loose/ring-b"); // still easy to find
  expect((await written(page))["/t/rings/topic.toml"]).not.toContain("ring-b");

  await remove(0);
  await page.getByTestId("remove-project-trash").click();
  await expect(projects(page)).toHaveCount(0);
});

test("removing a project says which others use its files", async ({ page }) => {
  await page.evaluate(() => {
    const invoke = (window as any).__TAURI_INTERNALS__.invoke;
    const text = 'name = "ring-a"\nnetwork = "../ring-b/network.boo"\n';
    return invoke("plugin:fs|write_text_file", new TextEncoder().encode(text), { headers: { path: encodeURIComponent("/t/rings/ring-a/project.toml") } });
  });
  await openRings(page);
  await page.getByTestId("topic-project-remove").nth(0).click();
  await expect(page.getByTestId("remove-project-used")).toContainText("ring-a uses its files");
  await page.keyboard.press("Escape");
  await page.getByTestId("topic-project-remove").nth(2).click();
  await expect(page.getByTestId("remove-project")).toContainText("It uses files of other projects");
});
