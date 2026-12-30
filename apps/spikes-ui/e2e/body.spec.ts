import { expect, test } from "@playwright/test";
import { ASSEMBLIES_INPUTS, FOLDER, openAndBuild, sections, written } from "./viewFixtures";

// The body chart: a body that bends toward the side whose muscles fire more. Here half of the cells stand for the
// muscles of its back and half for those of its belly, and only the back's get input.
const VIEW = `name = "body"
[[chart]]
type = "body"
title = "The body"
back = { regex = "^exc-[0-7]$" }
belly = { regex = "^exc-([89]|1[0-5])$" }
`;
const BACK_ONLY = ASSEMBLIES_INPUTS.split("\n[[source]]")
  .slice(0, 2)
  .join("\n[[source]]")
  .replace("hz = 30", "hz = 80");
const files = (view = VIEW) => ({ [`${FOLDER}/views/assemblies.view.toml`]: view, [`${FOLDER}/assemblies.inputs.toml`]: BACK_ONLY });

test("a body chart bends toward the side that fires, and its strength is edited in the layout editor", async ({ page }) => {
  await openAndBuild(page, "assemblies", files());
  const section = sections(page).and(page.locator('[data-chart-type="body"]'));
  await expect(section.getByTestId("view-chart-title")).toHaveText("The body");
  const body = page.getByTestId("body-view");
  await expect(body).toHaveAttribute("data-most", "0.00"); // straight before the run
  await expect(section).toContainText("Back (8 muscles)");
  await page.getByTestId("start").click();
  // Toward the back: above 0.
  await expect.poll(async () => Number(await body.getAttribute("data-bend")), { timeout: 20_000 }).toBeGreaterThan(1);

  await section.getByTestId("view-chart-edit").click();
  await page.getByTestId("layout-body-bend").fill("2");
  await page.getByTestId("layout-body-bend").press("Tab");
  await page.getByTestId("layout-save").click();
  expect((await written(page, `${FOLDER}/views/assemblies.view.toml`)).chart[0]).toMatchObject({ type: "body", back: { regex: "^exc-[0-7]$" }, bend: 2 });
});

test("a body chart whose muscles aren't in the network says so", async ({ page }) => {
  await openAndBuild(page, "assemblies", files(VIEW.replace("^exc-[0-7]$", "^MD")));
  await expect(page.getByTestId("body-missing")).toContainText("back picks no neurons");
});
