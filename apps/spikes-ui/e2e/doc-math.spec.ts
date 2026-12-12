import { expect, test } from "@playwright/test";

// A project in a mocked desktop app (the Tauri file commands answer from this map) whose notes and description have
// LaTeX math.
const NOTES = [
  "# Math notes",
  "",
  "Inline: the offset is $\\alpha = 2 r_0 \\tau / (1 + r_0 \\tau)$, and $x = r\\tau$.",
  "",
  "$$",
  "\\Delta w = \\eta \\left( e^{-\\Delta t / \\tau} - \\alpha \\right)",
  "$$",
  "",
  "Code keeps its dollars: `echo $HOME` and",
  "",
  "```sh",
  "S=$HOME/x; echo $S",
  "```",
  "",
  "A broken formula: $\\frac{1}{$ stays readable.",
  "",
].join("\n");
const FILES: Record<string, string> = {
  "/p/math/project.toml":
    '# @doc[start]\n# # Math\n#\n# The rate is $r = 1/T$.\n# @doc[end]\nname = "math"\nnetwork = "network.boo"\ndocs = "docs/notes.md"\n',
  "/p/math/network.boo": "()",
  "/p/math/docs/notes.md": NOTES,
};

test("the notes and the description render LaTeX math with KaTeX", async ({ page }) => {
  await page.addInitScript(
    ({ files }) => {
      localStorage.setItem("spikes.recentProjects", JSON.stringify(["/p/math"]));
      const dirs: Record<string, string[]> = { "/p/math/docs": ["notes.md"] };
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
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto("/");

  // The notes: inline formulas, a displayed one, typeset (KaTeX's MathML is there for screen readers).
  await page.getByTestId("recent-notes").click();
  const body = page.getByTestId("doc-page");
  await expect(body.getByRole("heading", { name: "Math notes" })).toBeVisible();
  await expect(body.locator(".katex-display")).toHaveCount(1);
  await expect(body.locator(".katex")).toHaveCount(3); // two inline and the displayed one (the broken one is a .katex-error)
  await expect(body.locator(".katex-display annotation")).toHaveText("\\Delta w = \\eta \\left( e^{-\\Delta t / \\tau} - \\alpha \\right)");
  await expect(body.locator(".katex-display .katex-html")).toBeVisible();
  // KaTeX's fonts are bundled (the desktop app allows fonts only from itself): the formula's glyphs use them.
  await expect.poll(() => page.evaluate(() => document.fonts.check("16px KaTeX_Math"))).toBe(true);
  // Dollars in code are left alone.
  await expect(body.locator("code", { hasText: "echo $HOME" })).toHaveCount(1);
  await expect(body.locator("pre code")).toContainText("S=$HOME/x; echo $S");
  // A formula KaTeX can't read is shown as written, in its error colour, and the rest of the page is still there.
  await expect(body.locator(".katex-error")).toHaveCount(1);
  await expect(body.getByText("stays readable.")).toBeVisible();
  await page.getByTestId("notes-close").click();

  // The description drawer too.
  await page.getByTestId("recent-description").click();
  const description = page.getByTestId("description-body");
  await expect(description.locator(".katex")).toHaveCount(1);
  await expect(description.locator(".katex annotation")).toHaveText("r = 1/T");
});
