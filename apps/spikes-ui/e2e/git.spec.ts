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

/** The Git page's changes, from the top bar's menu. */
async function openGit(page: Page) {
  await page.getByTestId("git-button").click();
  await page.getByTestId("git-menu-changes").click();
}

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
  expect(last).toMatchObject({ paths: ["ring-a/network.boo", "ring-a/project.toml", "ring-b/notes.md"], message: "Higher threshold" });
});

test("a refused commit says why and keeps the message; a rebase under way blocks committing", async ({ page }) => {
  await setUp(page);
  await fake(page, (g) => void (g.refuse = "the hook says no"));
  await page.getByTestId("git-message").fill("First");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-commit-error")).toContainText("the hook says no");
  await expect(page.getByTestId("git-message")).toHaveValue("First");
  await expect(page.getByTestId("git-button")).toHaveText("main · 7 changed");
  await fake(page, (g) => void (g.repos["/t/rings"].busy = "rebase"));
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(page.getByTestId("git-busy")).toContainText("A rebase is under way");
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
  await openGit(page);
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

// ----- history, and undoing -----

const A = "/t/rings/ring-a/network.boo";
const SECOND = NETWORK.replace("threshold=10 mV", "threshold=11 mV");
const onDisk = (page: Page, path: string) => page.evaluate((p) => (window as any).__files[p] as string | undefined, path);

/** Two commits: everything, then ring-a's network changed. */
async function twoCommits(page: Page) {
  await setUp(page);
  await commitAll(page);
  await edit(page, A, SECOND);
  await expect(page.getByTestId("git-button")).toHaveText("main · 1 changed");
  await page.getByTestId("git-message").fill("Higher threshold\n\nIt fired too often.");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-clean")).toBeVisible();
}

test("the history lists commits by project, file and branch, each with its files", async ({ page }) => {
  await setUp(page);
  await page.getByTestId("git-tab-history").click();
  await expect(page.getByTestId("history-empty")).toBeVisible();
  await page.getByTestId("git-tab-changes").click();
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("nav-git").click();
  await commitAll(page);
  await edit(page, A, SECOND);
  await page.getByTestId("git-message").fill("Higher threshold\n\nIt fired too often.");
  await page.getByTestId("git-commit").click();
  await page.getByTestId("git-tab-history").click();
  const commits = page.getByTestId("history-commit");
  await expect(commits).toHaveCount(2);
  await expect(commits.first()).toContainText("Higher threshold");
  await expect(page.getByTestId("history-path")).toHaveText("Anything in the topic");
  await expect(page.getByTestId("history-branch")).toHaveText("main (current)");
  await expect(page.getByTestId("history-panel").getByTestId("git-where")).toHaveText("On main · /t/rings");
  await expect(page.getByTestId("commit")).toContainText("It fired too often.");
  await expect(page.getByTestId("diff-text").locator(".original-in-monaco-diff-editor")).toContainText("threshold=10");
  await expect(page.getByTestId("diff-text").locator(".modified-in-monaco-diff-editor")).toContainText("threshold=11");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "test-results/git-history.png", animations: "disabled" });
  await commits.nth(1).click();
  await expect(page.getByTestId("commit-file")).toHaveCount(7);

  await page.getByTestId("history-path").click();
  await page.getByRole("option", { name: "ring-b" }).click();
  await expect(commits).toHaveCount(1);
  await expect(commits).toContainText("First");
  // One file's: from the commit it's in.
  await page.getByTestId("commit-file").filter({ hasText: "network.boo" }).last().click();
  await page.getByTestId("commit-file-history").click();
  await expect(commits).toHaveCount(2);
  await expect(page.getByTestId("history-path")).toContainText("ring-a/network.boo");
  await fake(page, (g) => {
    const r = g.repos["/t/rings"];
    r.others.older = { head: r.log[0].after, base: r.log[0].after, log: r.log.slice(0, 1) };
  });
  await edit(page, "/elsewhere/x.txt", "y"); // (looks again)
  await page.getByTestId("history-branch").click();
  await page.getByRole("option", { name: "older" }).click();
  await expect(commits).toHaveCount(1);
});

test("discarding asks first, deletes new files, and leaves the others", async ({ page }) => {
  await twoCommits(page);
  await edit(page, A, NETWORK);
  await edit(page, "/t/rings/ring-a/new.txt", "new");
  await edit(page, "/t/rings/topic.toml", 'name = "Rings"\n');
  await expect(page.getByTestId("git-button")).toHaveText("main · 3 changed");
  await page.getByTestId("git-file").filter({ hasText: "network.boo" }).click();
  await page.getByTestId("git-discard").click();
  await expect(page.getByTestId("git-action")).toContainText("ring-a/network.boo");
  await page.getByRole("button", { name: "Cancel" }).click();
  expect(await onDisk(page, A)).toBe(NETWORK);
  await page.getByTestId("git-discard").click();
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · 2 changed");
  expect(await onDisk(page, A)).toBe(SECOND);
  await row(page, "topic.toml").click();
  await page.getByTestId("git-discard-ticked").click();
  await expect(page.getByTestId("git-action")).toContainText("New files are deleted");
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · 1 changed");
  expect(await onDisk(page, "/t/rings/ring-a/new.txt")).toBeUndefined();
  expect(await onDisk(page, "/t/rings/topic.toml")).toBe('name = "Rings"\n');
});

test("restoring saves the open project's edits first, reads it again, and leaves the built network alone", async ({ page }) => {
  await twoCommits(page);
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("topic-project").nth(1).click(); // ring-a
  await page.getByTestId("open-project-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
  await page.getByTestId("nav-projects").click();
  await page.getByLabel("Project name").fill("ring-a, renamed");
  await openGit(page);
  await page.getByTestId("git-tab-history").click();
  await page.getByTestId("history-commit").nth(1).click();
  await page.getByTestId("commit-file").filter({ hasText: "network.boo" }).last().click();
  await page.getByTestId("restore-file").click();
  await expect(page.getByTestId("git-action-unsaved")).toContainText("ring-a is open, and has unsaved edits");
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-action")).toHaveCount(0);
  expect(await onDisk(page, A)).toBe(NETWORK); // as in the first commit, uncommitted
  expect(await onDisk(page, "/t/rings/ring-a/project.toml")).toContain("ring-a, renamed");
  await expect(page.getByTestId("git-button")).toHaveText("main · 2 changed");
  // The editor has the old version; the run still has the network it was built from.
  await page.getByTestId("nav-network").click();
  await expect(page.locator(".monaco-editor").first()).toContainText("threshold=10");
  await page.getByTestId("nav-projects").click();
  await expect(page.getByTestId("unsaved")).toHaveCount(0);
  await expect(page.getByLabel("Project name")).toHaveValue("ring-a, renamed");
  await page.getByTestId("nav-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready");

  // Again, over a change that isn't committed: it says what's lost.
  await page.getByTestId("nav-git").click();
  await page.getByTestId("git-tab-history").click();
  await page.getByTestId("restore-project").first().click();
  await expect(page.getByTestId("git-action-loses")).toContainText("ring-a/network.boo, ring-a/project.toml");
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes");
  expect(await onDisk(page, A)).toBe(SECOND);
});

test("reverting a commit makes a new one, or says why it can't", async ({ page }) => {
  await twoCommits(page);
  await page.getByTestId("git-tab-history").click();
  await fake(page, (g) => void (g.refuse = "Later commits changed the same places"));
  await page.getByTestId("commit-revert").click();
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-action-error")).toContainText("Later commits changed");
  await fake(page, (g) => void (g.refuse = null));
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("history-commit")).toHaveCount(3);
  await expect(page.getByTestId("history-commit").first()).toContainText('Revert "Higher threshold');
  expect(await onDisk(page, A)).toBe(NETWORK);
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes");
});

test("the arrows go through the commits, a commit's files, and the changed files", async ({ page }) => {
  await twoCommits(page);
  await page.getByTestId("git-tab-history").click();
  const commits = page.getByTestId("history-commit");
  await commits.first().click();
  await expect(commits.first()).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(commits.nth(1)).toBeFocused();
  await expect(commits.nth(1)).toHaveAttribute("aria-current", "true");
  await expect(page.getByTestId("commit-file")).toHaveCount(7);
  await page.keyboard.press("ArrowDown"); // the last one: it stays
  await expect(commits.nth(1)).toBeFocused();

  // A file chosen: now the arrows are that list's.
  const files = page.getByTestId("commit-file");
  await files.nth(1).click();
  await expect(files.nth(1)).toBeFocused();
  const second = await files.nth(2).textContent();
  await page.keyboard.press("ArrowDown");
  await expect(files.nth(2)).toBeFocused();
  await expect(files.nth(2)).toHaveAttribute("aria-current", "true");
  expect(await files.nth(2).textContent()).toBe(second);
  await page.keyboard.press("End");
  await expect(files.nth(6)).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("Home");
  await expect(files.first()).toHaveAttribute("aria-current", "true");
  await expect(commits.nth(1)).toHaveAttribute("aria-current", "true");

  await page.getByTestId("git-tab-changes").click();
  await edit(page, A, NETWORK);
  await edit(page, "/t/rings/topic.toml", 'name = "Rings"\n');
  const changed = page.getByTestId("git-file");
  await expect(changed).toHaveCount(2);
  await changed.first().click();
  await page.keyboard.press("ArrowDown");
  await expect(changed.nth(1)).toBeFocused();
  await expect(changed.nth(1)).toHaveAttribute("aria-current", "true");
});

test("going from one commit or file to the next never blanks the page", async ({ page }) => {
  await twoCommits(page);
  await edit(page, A, NETWORK.replace("threshold=10 mV", "threshold=12 mV"));
  await page.getByTestId("git-message").fill("Third");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-clean")).toBeVisible();
  await page.getByTestId("git-tab-history").click();
  const right = page.getByTestId("diff-text").locator(".modified-in-monaco-diff-editor");
  await expect(right).toContainText("threshold=12");
  await expect(right).toContainText("mV");
  await expect(page.getByTestId("diff-text")).toContainText("hidden lines");
  // Every frame from here on: what's on the page while git takes its time.
  await fake(page, (g) => void (g.delay = 60));
  await page.evaluate(() => {
    const w = window as any;
    w.__blanks = [];
    w.__editor = document.querySelector('[data-testid="diff-text"]');
    const look = () => {
      const diff = document.querySelector('[data-testid="diff-text"]');
      const text = diff?.querySelector(".modified-in-monaco-diff-editor .view-lines")?.textContent ?? "";
      const why = !document.querySelector('[data-testid="commit-file"]') ? "no files" : diff !== w.__editor ? "another editor" : !text ? "no text" : !diff?.textContent?.includes("hidden lines") ? "not folded yet" : null;
      if (why) w.__blanks.push(why);
      w.__looks = (w.__looks ?? 0) + 1;
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.getByTestId("history-commit").first().click();
  await page.keyboard.press("ArrowDown");
  await expect(right).toContainText("threshold=11");
  await page.keyboard.press("ArrowUp");
  await expect(right).toContainText("threshold=12");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp"); // back before the other was read
  await page.keyboard.press("ArrowDown");
  await expect(right).toContainText("threshold=11");
  const { blanks, looks } = await page.evaluate(() => ({ blanks: (window as any).__blanks, looks: (window as any).__looks }));
  expect(looks).toBeGreaterThan(10);
  expect(blanks).toEqual([]);
});

// ----- branches -----

/** The branch "faster", with ring-a's threshold at 11 (and a new file), and `main` checked out, with it at `main`. */
async function parted(page: Page, main: string) {
  await setUp(page);
  await commitAll(page);
  await page.getByTestId("git-tab-branches").click();
  await page.getByTestId("branch-name").fill("faster");
  await page.getByTestId("branch-create").click();
  await expect(page.getByTestId("git-button")).toHaveText("faster · no changes");
  const save = async (path: string, text: string, message: string) => {
    await edit(page, path, text);
    await page.getByTestId("git-tab-changes").click();
    await page.getByTestId("git-message").fill(message);
    await page.getByTestId("git-commit").click();
    await expect(page.getByTestId("git-clean")).toBeVisible();
  };
  await save(A, SECOND, "Threshold 11");
  await save("/t/rings/ring-a/new.txt", "new", "A file");
  await page.getByTestId("git-tab-branches").click();
  await page.getByTestId("branch-switch").click();
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes");
  if (main !== NETWORK) await save(A, main, "Another threshold");
  await page.getByTestId("git-tab-branches").click();
}
const row2 = (page: Page, name: string) => page.getByTestId("branch").filter({ hasText: name });

test("branches are made, switched between, merged and deleted", async ({ page }) => {
  await parted(page, NETWORK);
  expect(await onDisk(page, A)).toBe(NETWORK); // main's
  await expect(row2(page, "main")).toContainText("current");
  await expect(page.getByTestId("branches").getByTestId("git-where")).toHaveText("On main · /t/rings");
  await expect(row2(page, "faster")).toContainText("2 commits ahead");
  await page.screenshot({ path: "test-results/git-branches.png" });
  await page.getByTestId("branch-name").fill("faster");
  await page.getByTestId("branch-create").click();
  await expect(page.getByTestId("branches")).toContainText("There's a branch faster already");

  // Deleting one that isn't merged says what goes.
  await row2(page, "faster").getByTestId("branch-delete").click();
  await expect(page.getByTestId("git-action-loses")).toContainText("2 commits");
  await page.getByRole("button", { name: "Cancel" }).click();
  await row2(page, "faster").getByTestId("branch-merge").click();
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-action")).toHaveCount(0);
  expect(await onDisk(page, A)).toBe(SECOND);
  await expect(row2(page, "faster").getByTestId("branch-merge")).toBeDisabled();
  await row2(page, "faster").getByTestId("branch-delete").click();
  await expect(page.getByTestId("git-action-loses")).toHaveCount(0);
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("branch")).toHaveCount(1);
});

test("the top bar's menu switches branches, wherever one is, and the open project follows", async ({ page }) => {
  await parted(page, NETWORK);
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("topic-project").nth(1).click(); // ring-a
  await page.getByTestId("open-project-edit").click();
  await expect(page.locator(".monaco-editor").first()).toContainText("threshold=10");
  await page.getByTestId("git-button").click();
  await page.getByRole("menuitemradio", { name: "faster" }).click();
  await expect(page.getByTestId("git-action")).toContainText("Switch to faster?");
  await fake(page, (g) => void (g.refuse = "Your local changes would be overwritten"));
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-action-error")).toContainText("would be overwritten");
  await fake(page, (g) => void (g.refuse = null));
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-button")).toHaveText("faster · no changes");
  await expect(page.locator(".monaco-editor").first()).toContainText("threshold=11");
});

test("a merge's conflict is settled by a side or by editing, or the merge is canceled", async ({ page }) => {
  const mine = NETWORK.replace("threshold=10 mV", "threshold=12 mV");
  await parted(page, mine);
  const merge = async () => {
    await page.getByTestId("git-tab-branches").click();
    await page.getByTestId("branch-merge").click();
    await page.getByTestId("git-action-ok").click();
    await expect(page.getByTestId("git-merge")).toContainText("1 file is in conflict"); // on the Changes tab
  };
  await merge();
  await expect(page.getByTestId("merge-finish")).toBeDisabled();
  await expect(page.getByTestId("git-commit")).toHaveCount(0);
  await expect(page.getByTestId("git-changes").getByRole("checkbox")).toHaveCount(0); // (a merge is committed whole)
  const conflict = page.getByTestId("conflict");
  await expect(conflict.locator(".original-in-monaco-diff-editor")).toContainText("threshold=12");
  await expect(conflict.locator(".modified-in-monaco-diff-editor")).toContainText("threshold=11");
  await page.screenshot({ path: "test-results/git-conflict.png" });

  // Canceled: as before.
  await page.getByTestId("merge-cancel").click();
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-clean")).toBeVisible();
  expect(await onDisk(page, A)).toBe(mine);
  expect(await onDisk(page, "/t/rings/ring-a/new.txt")).toBeUndefined();

  // Edited: not while the marks are in it.
  await merge();
  await page.getByTestId("conflict-edit").click();
  await expect(page.getByTestId("conflict-use")).toBeDisabled();
  await page.getByTestId("conflict-text").locator(".view-lines").click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.insertText("both");
  await page.getByTestId("conflict-use").click();
  await expect(page.getByTestId("git-merge")).toContainText("Every conflict is settled");
  expect(await onDisk(page, A)).toBe("both");
  await page.getByTestId("merge-cancel").click();
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-clean")).toBeVisible();

  // Theirs, and finished.
  await merge();
  await page.getByTestId("conflict-theirs").click();
  await page.getByTestId("merge-finish").click();
  await expect(page.getByTestId("git-clean")).toBeVisible();
  expect(await onDisk(page, A)).toBe(SECOND);
  expect(await onDisk(page, "/t/rings/ring-a/new.txt")).toBe("new");
  await page.getByTestId("git-tab-history").click();
  await expect(page.getByTestId("history-commit").first()).toContainText("Merge branch 'faster'");
});

// ----- a remote -----

const URL = "https://github.com/someone/rings.git";

test("a remote is set with a token that goes to the keychain, and commits are pushed, fetched and pulled", async ({ page }) => {
  await setUp(page);
  await commitAll(page);
  await expect(page.getByTestId("sync")).toHaveCount(0); // local only: nothing that could send anything
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("topic-versions").click();
  await page.getByTestId("vc-remote").click();
  await expect(page.getByTestId("vc-ok")).toBeDisabled(); // no address yet
  await page.getByTestId("remote-url").fill(URL);
  await page.getByTestId("remote-test").click();
  await expect(page.getByTestId("remote-tried")).toContainText("The remote refused");
  await page.getByTestId("remote-token").fill("good");
  await expect(page.getByTestId("remote-token")).toHaveAttribute("type", "password");
  await page.getByTestId("remote-test").click();
  await expect(page.getByTestId("remote-tried")).toContainText("It can be read");
  await page.getByTestId("vc-dialog").screenshot({ path: "test-results/git-remote.png" });
  expect(await fake(page, (g) => g.tokens)).toEqual({}); // trying it doesn't keep it
  await page.getByTestId("vc-ok").click();
  await expect(page.getByTestId("topic-versions")).toHaveText("Git, with a remote");
  expect(await fake(page, (g) => g.tokens)).toEqual({ [URL]: "good" });
  // Nowhere on this side: neither what the app remembers, nor a file.
  expect(await page.evaluate(() => JSON.stringify(localStorage) + JSON.stringify((window as any).__written))).not.toContain("good");

  // The first push of a branch asks, and says where it goes.
  await openGit(page);
  // (Also one that follows another branch, as "git switch -c try origin/other" makes it.)
  await fake(page, (g) => void (g.repos["/t/rings"].upstream = { name: "origin/other", ahead: 0, behind: 0 }));
  await page.getByRole("button", { name: "Refresh" }).click();
  await page.getByTestId("sync-push").click();
  await expect(page.getByTestId("git-action")).toContainText(URL);
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("sync-push")).toBeDisabled();
  await edit(page, A, SECOND);
  await page.getByTestId("git-message").fill("Second");
  await page.getByTestId("git-commit").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes ↑1");
  await fake(page, (g) => void (g.incoming = { "ring-b/from-afar.txt": "hello" }));
  await page.getByTestId("sync-push").click();
  await expect(page.getByText("The remote has commits that aren't here: pull first.")).toBeVisible();
  await page.getByTestId("sync-fetch").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes ↑1 ↓1");
  await page.mouse.move(0, 0);
  await page.screenshot({ path: "test-results/git-sync.png", animations: "disabled" });
  expect(await onDisk(page, "/t/rings/ring-b/from-afar.txt")).toBeUndefined();
  await page.getByTestId("sync-pull").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes ↑1");
  expect(await onDisk(page, "/t/rings/ring-b/from-afar.txt")).toBe("hello");
  // From the top bar's menu, without asking: the branch is there already.
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("git-button").click();
  await page.getByTestId("git-menu-push").click();
  await expect(page.getByTestId("git-button")).toHaveText("main · no changes");
  await page.getByTestId("nav-git").click();
  await page.getByTestId("remote-open").click();
  await expect.poll(() => fake(page, (g) => g.opened)).toBe(1);

  // The token isn't shown again, and can be removed.
  await page.getByTestId("remote-settings").click();
  await expect(page.getByTestId("remote-url")).toHaveValue(URL);
  await expect(page.getByTestId("remote-token")).toHaveAttribute("placeholder", /One is kept/);
  await expect(page.getByTestId("remote-token")).toHaveValue("");
  await page.getByTestId("remote-remove-token").click();
  await expect(page.getByTestId("remote-remove-token")).toHaveCount(0);
  expect(await fake(page, (g) => g.tokens)).toEqual({});
  // Local again: the remote stays in the repository, and its buttons go.
  await page.getByTestId("vc-local").click();
  await page.getByTestId("vc-ok").click();
  await expect(page.getByTestId("sync")).toHaveCount(0);
  expect(await fake(page, (g) => g.repos["/t/rings"].remote)).toBe(URL);
});

test("a pull with unsaved edits in the open project asks to save them first", async ({ page }) => {
  await setUp(page);
  await commitAll(page);
  await fake(page, (g) => {
    const r = g.repos["/t/rings"];
    r.remote = "git@github.com:someone/rings.git";
    r.upstream = { name: "origin/main", ahead: 0, behind: 0 };
  });
  await page.getByRole("button", { name: "Refresh" }).click();
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("topic-versions").click();
  await page.getByTestId("vc-remote").click();
  await expect(page.getByTestId("remote-url")).toHaveValue("git@github.com:someone/rings.git");
  await expect(page.getByTestId("remote-fields")).toContainText("SSH uses the keys you have");
  await page.getByTestId("vc-ok").click();
  await page.getByTestId("topic-project").first().click();
  await page.getByTestId("open-project-edit").click();
  await page.getByTestId("nav-projects").click();
  await page.getByLabel("Project name").fill("ring-b, renamed");
  await fake(page, (g) => void (g.incoming = { "ring-b/network.boo": "(neuron_types=[])" }));
  await openGit(page);
  await page.getByTestId("sync-pull").click();
  await expect(page.getByTestId("git-action-unsaved")).toContainText("ring-b is open");
  await page.getByTestId("git-action-ok").click();
  await expect(page.getByTestId("git-action")).toHaveCount(0);
  expect(await onDisk(page, "/t/rings/ring-b/project.toml")).toContain("ring-b, renamed");
  await page.getByTestId("nav-network").click();
  await expect(page.locator(".monaco-editor").first()).toContainText("(neuron_types=[])");
});

test("a topic is cloned from a remote, and one that isn't a topic yet becomes one", async ({ page }) => {
  await fake(page, (g) => void (g.incoming = { "topic.toml": 'name = "Shared rings"\n', "ring/project.toml": 'name = "ring"\nnetwork = "network.boo"\n', "ring/network.boo": "()" }));
  const clone = async (folder: string | null) => {
    await page.getByTestId("topic-clone").click();
    await pick(page, "/new");
    await page.getByTestId("clone-location").click();
    await page.getByTestId("remote-url").fill(URL);
    await expect(page.getByTestId("clone-name")).toHaveValue("rings");
    if (folder) await page.getByTestId("clone-name").fill(folder);
    await page.getByTestId("clone-ok").click();
  };
  await clone(null);
  await expect(page.getByTestId("clone-error")).toContainText("The remote refused");
  await page.getByTestId("remote-token").fill("good");
  await page.getByTestId("clone-ok").click();
  await expect(page.getByTestId("topic-name")).toHaveText("Shared rings");
  await expect(page.getByTestId("topic-project")).toHaveCount(1);
  await expect(page.getByTestId("topic-versions")).toHaveText("Git, with a remote");
  await fake(page, (g) => void (g.incoming = { "ring/project.toml": 'name = "ring"\nnetwork = "network.boo"\n', "ring/network.boo": "()" }));
  await clone("plain");
  await expect(page.getByTestId("topic-dialog")).toContainText("/new/plain has no topic.toml");
  await expect(page.getByTestId("vc-remote")).toBeChecked();
  await expect(page.getByTestId("remote-url")).toHaveValue(URL);
  await page.getByTestId("topic-dialog-ok").click();
  await expect(page.getByTestId("topic-name")).toHaveText("plain");
  await expect(page.getByTestId("topic-versions")).toHaveText("Git, with a remote");
});

test("a remote that more than the topic uses is changed only when that's agreed to", async ({ page }) => {
  const [mine, all] = ["https://github.com/someone/rings.git", "https://github.com/someone/everything.git"];
  await fake(page, (g) => {
    g.repos["/t"] = { head: null, identity: null, log: [], busy: null, branch: "main", others: {}, conflicts: {}, merging: null, remote: "https://github.com/someone/everything.git", upstream: null };
  });
  await openRings(page);
  await page.getByTestId("topic-versions").click();
  await expect(page.getByTestId("vc-plan")).toHaveText("Uses the repository that's there: /t");
  await page.getByTestId("vc-remote").click();
  await expect(page.getByTestId("remote-url")).toHaveValue(all);
  await expect(page.getByTestId("remote-takes-over")).toHaveCount(0); // (as it is)
  await expect(page.getByTestId("vc-ok")).toBeEnabled();
  await page.getByTestId("remote-url").fill(mine);
  await expect(page.getByTestId("remote-takes-over")).toContainText(all);
  await expect(page.getByTestId("vc-ok")).toBeDisabled();
  await page.getByTestId("vc-dialog").screenshot({ path: "test-results/git-takes-over.png" });
  await page.getByTestId("remote-take-over").click();
  await page.getByTestId("remote-url").fill(`${mine}2`); // another address: asked again
  await expect(page.getByTestId("vc-ok")).toBeDisabled();
  await page.getByTestId("remote-take-over").click();
  await page.getByTestId("vc-ok").click();
  await expect(page.getByTestId("vc-dialog")).toHaveCount(0);
  expect(await fake(page, (g) => g.repos["/t"].remote)).toBe(`${mine}2`);
});
