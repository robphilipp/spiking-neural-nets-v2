import { expect, type Page, test } from "@playwright/test";
import { mockDesktop, NETWORK } from "./viewFixtures";

// Version control for topics, against the fake desktop's stand-in git (viewFixtures.ts).

const project = (name: string) => `name = "${name}"\nnetwork = "network.boo"\n`;
const PNG = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const FILES = {
  "/t/rings/topic.toml": 'name = "Rings"\nprojects = ["ring-b", "ring-a"]\n',
  "/t/rings/ring-a/project.toml": project("ring-a"),
  "/t/rings/ring-a/network.boo": NETWORK,
  "/t/rings/ring-b/project.toml": project("ring-b"),
  "/t/rings/ring-b/network.boo": NETWORK,
  "/t/rings/ring-b/plot.png": PNG,
  "/t/rings/ring-b/data.arrow": "12345",
  "/elsewhere/x.txt": "x",
  "/new/x.txt": "x",
};
const fake = <T>(page: Page, f: (git: any) => T) => page.evaluate(`(${f.toString()})(window.__git)`) as Promise<T>;
const pick = (page: Page, folder: string) => page.evaluate((f) => ((window as any).__pick = f), folder);
const edit = (page: Page, path: string, text: string | null) =>
  page.evaluate(
    ([p, t]) => {
      if (t === null) delete (window as any).__files[p!];
      else (window as any).__files[p!] = t;
      window.dispatchEvent(new Event("focus")); // back from another program
    },
    [path, text],
  );
const row = (page: Page, path: string) => page.getByRole("checkbox", { name: `Commit ${path}`, exact: true });

let problems: string[] = [];
test.beforeEach(async ({ page }) => {
  problems = [];
  page.on("pageerror", (e) => problems.push(e.message));
  await mockDesktop(page, FILES);
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
});
test.afterEach(() => expect(problems).toEqual([]));

async function openRings(page: Page) {
  await pick(page, "/t/rings");
  await page.getByTestId("topic-open").click();
  await expect(page.getByTestId("topic-name")).toHaveText("Rings");
}

/** The topic with a repository, and its Git page. */
async function setUp(page: Page) {
  await openRings(page);
  await page.getByTestId("nav-git").click();
  await page.getByTestId("git-set-up").click();
  await expect(page.getByTestId("vc-plan")).toHaveText("Creates a repository in /t/rings");
  await page.getByTestId("vc-ok").click();
  await page.getByTestId("git-who").getByLabel("Name").fill("Test");
  await page.getByTestId("git-who").getByLabel("Email").fill("test@example.com");
  await page.getByRole("button", { name: "Use these" }).click();
}

async function commitAll(page: Page) {
  await page.getByTestId("git-message").fill("First");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-clean")).toBeVisible();
}

test("a topic gets a repository, a name for its commits, and a first commit", async ({ page }) => {
  await openRings(page);
  await expect(page.getByTestId("git-button")).toHaveCount(0);
  await setUp(page);
  await expect(page.getByTestId("git-button")).toHaveText("main · 7 changed");
  await expect(page.getByTestId("git-group")).toHaveCount(3);
  await expect(page.getByTestId("git-group").nth(0)).toContainText("The topic itself");
  await expect(page.getByTestId("git-group").nth(1)).toContainText("ring-b"); // in the topic's order
  await expect(page.getByTestId("git-commit")).toBeDisabled(); // no message yet
  await commitAll(page);
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes");
  await page.getByTestId("nav-projects").click();
  await expect(page.getByTestId("topic-versions")).toHaveText("Local git");
});

test("shows each change old against new, and commits only the ticked files", async ({ page }) => {
  await setUp(page);
  await commitAll(page);
  await edit(page, "/t/rings/ring-a/network.boo", NETWORK.replace("threshold=10 mV", "threshold=11 mV"));
  await edit(page, "/t/rings/ring-a/project.toml", null);
  await edit(page, "/t/rings/ring-b/notes.md", "new");
  await edit(page, "/t/rings/ring-b/plot.png", PNG.replace("mNk", "mNg"));
  await edit(page, "/t/rings/ring-b/data.arrow", "123456");
  await expect(page.getByTestId("git-button")).toHaveText("main · 5 changed");

  await page.getByTestId("git-file").filter({ hasText: "network.boo" }).click();
  const diff = page.getByTestId("diff-text");
  await expect(diff.locator(".original-in-monaco-diff-editor")).toContainText("threshold=10");
  await expect(diff.locator(".modified-in-monaco-diff-editor")).toContainText("threshold=11");
  await page.screenshot({ path: "test-results/git-changes.png" });
  await page.getByTestId("git-file").filter({ hasText: "plot.png" }).click();
  await expect(page.getByTestId("diff-sides").locator("img")).toHaveCount(2);
  await page.getByTestId("git-file").filter({ hasText: "data.arrow" }).click();
  await expect(page.getByTestId("diff-sides")).toContainText("Not text: 5 bytes");
  await expect(page.getByTestId("diff-sides")).toContainText("Not text: 6 bytes");

  // Leave out one project, then take one of its files back.
  await page.getByRole("checkbox", { name: "Every file of ring-b" }).click();
  await expect(page.getByTestId("git-commit")).toHaveText("Commit 2 files");
  await row(page, "ring-b/notes.md").click();
  await expect(page.getByRole("checkbox", { name: "Every file of ring-b" })).toHaveAttribute("data-state", "indeterminate");
  await page.getByTestId("git-message").fill("Higher threshold");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · 2 changed");
  const last = await fake(page, (g) => g.repos["/t/rings"].log[1]);
  expect(last).toEqual({ paths: ["ring-a/network.boo", "ring-a/project.toml", "ring-b/notes.md"].sort(), message: "Higher threshold" });
});

test("a refused commit says why and keeps the message; a merge under way blocks committing", async ({ page }) => {
  await setUp(page);
  await fake(page, (g) => void (g.refuse = "the hook says no"));
  await page.getByTestId("git-message").fill("First");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-commit-error")).toContainText("the hook says no");
  await expect(page.getByTestId("git-message")).toHaveValue("First");
  await expect(page.getByTestId("git-button")).toHaveText("main · 7 changed");
  await fake(page, (g) => void (g.repos["/t/rings"].busy = "merge"));
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(page.getByTestId("git-busy")).toContainText("A merge is under way");
  await expect(page.getByTestId("git-commit")).toBeDisabled();
});

test("unsaved edits in the open project are pointed out, and saved from there", async ({ page }) => {
  await setUp(page);
  await commitAll(page);
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("topic-project").first().click();
  await page.getByTestId("open-project-edit").click();
  await page.getByTestId("nav-projects").click();
  await page.getByLabel("Project name").fill("ring-b, renamed");
  await page.getByTestId("git-button").click();
  await expect(page.getByTestId("git-unsaved")).toContainText("ring-b has unsaved edits");
  await page.getByTestId("git-unsaved").getByRole("button", { name: "Save" }).click();
  await expect(page.getByTestId("git-unsaved")).toHaveCount(0);
  await expect(page.getByTestId("git-changes")).toContainText("project.toml");
});

test("without git, only None can be chosen, until it's installed", async ({ page }) => {
  await fake(page, (g) => void (g.installed = false));
  await page.getByTestId("topic-new").click();
  await page.getByTestId("topic-dialog-name").fill("Waves");
  await pick(page, "/new");
  await page.getByTestId("topic-dialog-location").click();
  await expect(page.getByTestId("git-missing")).toContainText("Git isn't installed");
  await expect(page.getByTestId("vc-local")).toBeDisabled();
  await expect(page.getByTestId("vc-remote")).toBeDisabled();
  await expect(page.getByTestId("vc-none")).toBeChecked();
  await expect(page.getByTestId("topic-dialog-ok")).toBeEnabled();
  await fake(page, (g) => void (g.installed = true));
  await page.getByTestId("git-recheck").click();
  await expect(page.getByTestId("vc-local")).toBeChecked();
  await expect(page.getByTestId("vc-plan")).toHaveText("Creates a repository in /new/waves");
  await page.getByTestId("topic-dialog").screenshot({ path: "test-results/topic-dialog-git.png" });
  await page.getByTestId("topic-dialog-ok").click();
  await expect(page.getByTestId("topic-versions")).toHaveText("Local git");
  expect(await fake(page, (g) => Object.keys(g.repos))).toEqual(["/new/waves"]);
});

test("the repository can be a folder around the topic, one that's there is used, and None leaves it alone", async ({ page }) => {
  await openRings(page);
  await page.getByTestId("topic-versions").click();
  await pick(page, "/elsewhere");
  await page.getByTestId("vc-choose").click();
  await expect(page.getByTestId("vc-plan")).toContainText("The topic isn't in /elsewhere");
  await expect(page.getByTestId("vc-ok")).toBeDisabled();
  await pick(page, "/t");
  await page.getByTestId("vc-choose").click();
  await expect(page.getByTestId("vc-plan")).toHaveText("Creates a repository in /t");
  await page.getByTestId("vc-ok").click();
  await expect(page.getByTestId("topic-versions")).toHaveText("Local git");
  await page.getByTestId("topic-versions").click();
  await expect(page.getByTestId("vc-plan")).toHaveText("Uses the repository that's there: /t");
  await page.getByTestId("vc-none").click();
  await page.getByTestId("vc-ok").click();
  await expect(page.getByTestId("topic-versions")).toHaveText("No git");
  await expect(page.getByTestId("git-button")).toHaveCount(0);
  expect(await fake(page, (g) => Object.keys(g.repos))).toEqual(["/t"]);
});
