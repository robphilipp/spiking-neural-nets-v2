import { expect, type Page, test } from "@playwright/test";
import { FOLDER, mockDesktop, NETWORK } from "./viewFixtures";

// A project with several networks (`networks` in project.toml), each run with the same input files: choosing one when
// the project opens, and switching on the Run page.

const PROJECT = `name = "thoughts"
networks = ["network.boo", "variants/bigger.boo", "broken.boo", "gone.boo"]
selected_network = "network.boo"
inputs = ["assemblies.inputs.toml"]
selected_inputs = "assemblies.inputs.toml"

[run]
seed = 5
shards = 1

[[views]]
network = "variants/*"
file = "views/assemblies.view.toml"
`;
const BIGGER = `// @doc[start]
// # Bigger
//
// The same network with **20** excitatory neurons.
// @doc[end]
${NETWORK.replace("count=16", "count=20")}`;
const FILES = {
  [`${FOLDER}/project.toml`]: PROJECT,
  [`${FOLDER}/network.boo`]: `// The first network,\n// with 16 excitatory neurons.\n${NETWORK}`,
  [`${FOLDER}/variants/bigger.boo`]: BIGGER,
  [`${FOLDER}/broken.boo`]: "not a network",
};

const dialog = (page: Page) => page.getByTestId("open-project-dialog");
const written = (page: Page) => page.evaluate(() => (window as any).__written as Record<string, string>);

async function openProject(page: Page) {
  await page.goto("/");
  await expect(page.getByTestId("connection")).toHaveText("connected");
  await page.getByTestId("nav-projects").click();
  await page.getByTestId("recent-project").nth(0).click();
  await expect(dialog(page)).toBeVisible();
}

async function runWith(page: Page, network: string) {
  await dialog(page).getByTestId(`open-project-network-${network}`).click();
  await dialog(page).getByTestId("open-project-run").click();
  await expect(page.getByTestId("state")).toHaveText("ready", { timeout: 20_000 });
}

async function switchTo(page: Page, network: string) {
  await page.getByTestId("network-file").click();
  await page.getByRole("option", { name: network, exact: true }).click();
}

test.beforeEach(({ page }) => mockDesktop(page, FILES));

test("opening lists the networks with their descriptions, runs the one chosen, and remembers it", async ({ page }) => {
  await openProject(page);
  const description = dialog(page).getByTestId("open-project-network-description");
  await expect(dialog(page).getByTestId("open-project-network-network")).toBeChecked();
  await expect(description).toContainText("with 16 excitatory neurons"); // its opening comment
  await expect(dialog(page).getByTestId("open-project-network-gone")).toBeDisabled();
  await expect(dialog(page).getByTestId("open-project-networks")).toContainText("it isn't in");
  await dialog(page).getByTestId("open-project-network-variants/bigger").click();
  await expect(description.getByRole("heading", { name: "Bigger" })).toBeVisible(); // its @doc block
  await dialog(page).screenshot({ path: "test-results/several-networks-dialog.png" });
  await runWith(page, "variants/bigger");
  await expect(page.getByText("24 neurons")).toBeVisible();
  await page.getByTestId("nav-projects").click();
  await expect(page.getByTestId("unsaved")).toHaveCount(0); // project.toml still says network.boo

  // Next time it's chosen already, and Enter runs it.
  await openProject(page);
  await expect(dialog(page).getByTestId("open-project-network-variants/bigger")).toBeChecked();
  await page.keyboard.press("Enter");
  await expect(page.getByText("24 neurons")).toBeVisible();
});

test("the Run page switches networks, even during a run, with the same input file and seed", async ({ page }) => {
  await openProject(page);
  await runWith(page, "network");
  await expect(page.getByText("20 neurons")).toBeVisible();
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
  await switchTo(page, "variants/bigger");
  await expect(page.getByText("24 neurons")).toBeVisible();
  await expect(page.getByTestId("state")).toHaveText("ready");
  await expect(page.getByTestId("input-file")).toHaveText("assemblies");
  await expect(page.getByLabel("Seed")).toHaveValue("5");
  await expect(page.getByTestId("view-layout")).toContainText("views/assemblies.view.toml"); // [[views]] by network
  await expect(page.getByTestId("rebuild-hint")).toHaveCount(0);
  await page.screenshot({ path: "test-results/several-networks-run.png" });
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
});

test("a network with errors isn't switched to, and the one before still runs", async ({ page }) => {
  await openProject(page);
  await runWith(page, "network");
  await switchTo(page, "broken");
  await expect(page.getByText(/broken\.boo has errors, so network\.boo is still in use/)).toBeVisible();
  await expect(page.getByTestId("network-file")).toHaveText("network");
  await page.getByTestId("start").click();
  await expect(page.getByTestId("state")).toHaveText("running");
});

test("switching asks before losing changes to the layout", async ({ page }) => {
  await openProject(page);
  await runWith(page, "network");
  await page.getByTestId("color-by").click();
  await page.getByRole("option", { name: "Population" }).click();
  await expect(page.getByTestId("view-layout")).toContainText("modified");
  await switchTo(page, "variants/bigger");
  await page.getByTestId("switch-network-cancel").click();
  await expect(page.getByTestId("network-file")).toHaveText("network");
  await expect(page.getByTestId("view-layout")).toContainText("modified");
  await switchTo(page, "variants/bigger");
  await page.getByTestId("switch-network-confirm").click();
  await expect(page.getByText("24 neurons")).toBeVisible();
});

test("a network's edits survive switching, and Save writes only that network, to its own file", async ({ page }) => {
  await openProject(page);
  await runWith(page, "network");
  await page.getByTestId("nav-network").click();
  await page.locator(".monaco-editor .view-lines").click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("ControlOrMeta+Home");
  await page.keyboard.type("// Edited. ");
  await expect(page.getByTestId("network-status")).toHaveAttribute("data-status", "modified");
  await page.getByTestId("nav-run").click();
  await switchTo(page, "variants/bigger");
  await expect(page.getByText("24 neurons")).toBeVisible();
  await page.getByTestId("nav-projects").click();
  await expect(page.getByTestId("unsaved")).toBeVisible();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByTestId("unsaved")).toHaveCount(0);
  const files = await written(page);
  expect(files[`${FOLDER}/network.boo`]).toContain("// Edited. ");
  expect(files[`${FOLDER}/variants/bigger.boo`]).toBeUndefined();
  expect(files[`${FOLDER}/project.toml`]).toContain('selected_network = "network.boo"');
  expect(files[`${FOLDER}/project.toml`]!.split("[[views]]")[0]).not.toMatch(/^network =/m);
});
