import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";
import { mockDesktop } from "./viewFixtures";

test("the help about topics, projects and git opens from both pages, and its links lead somewhere", async ({ page }) => {
  await mockDesktop(page, { "/t/rings/topic.toml": 'name = "Rings"\n' });
  await page.goto("/");
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("topics-help").click();
  const drawer = page.getByTestId("help-drawer");
  await expect(drawer.getByRole("heading", { name: "Topics", level: 1 })).toBeVisible();
  // Every link: to a page there is, and a heading on it (once every page has been shown).
  const anchors: Array<[string, string]> = [];
  for (const [from, to] of [["README.md", "projects.md"], ["projects.md", "git.md"], ["git.md", "README.md"]] as const) {
    const source = readFileSync(new URL(`../../../docs/topics-and-git/${from}`, import.meta.url), "utf8");
    if (from === "projects.md") await page.screenshot({ path: "test-results/projects-help.png", animations: "disabled" });
    const links = [...source.matchAll(/\]\(([^)]+)\)/g)].map((m) => m[1]!);
    expect(links.length).toBeGreaterThan(0);
    await drawer.locator(`[data-help-page="${from}"] a[href^="${to}"]`).first().click();
    await expect(drawer.locator(`[data-help-page="${to}"]`)).toBeVisible();
    for (const link of links) {
      const [file, anchor] = link.split("#");
      expect(["", "README.md", "projects.md", "git.md"]).toContain(file);
      if (anchor) anchors.push([file || from, anchor]);
    }
  }
  expect(anchors.length).toBeGreaterThan(0);
  for (const [p, id] of anchors) await expect(drawer.locator(`[data-help-page="${p}"] [id="${id}"]`)).toHaveCount(1);
  await page.getByTestId("help-close").click();

  await page.getByTestId("nav-git").click();
  await page.getByTestId("topics-help").click();
  await expect(drawer.getByRole("heading", { name: "Versions with git", level: 1 })).toBeVisible();
  await page.screenshot({ path: "test-results/git-help.png", animations: "disabled" });
  await page.keyboard.press("Escape");
  await expect(drawer).toHaveCount(0);
});
