import { expect, type Page, test } from "@playwright/test";
import { NETWORK, openAndBuild, sections } from "./viewFixtures";

// The large-scale views: the activity heatmap, synchrony, and learning (mean, turnover, matrix), on the layouts
// fixture's network made plastic (its excitatory synapses learn by STDP), with its two assemblies' cues.

const PLASTIC = NETWORK.replace(
  "(name=excitatory, weight=uniform(0.2, 0.6), release=())",
  "(name=excitatory, weight=uniform(0.2, 0.6), learning=stdp, limits=(min=0, max=3), release=())",
).replace(
  "\n)\n",
  "\nlearning_rules=[(name=stdp, rule=stdp_hard, depression=0.012, depression_time=30 ms, potentiation=0.01, potentiation_time=20 ms)],\n)\n",
);

const GROUPS = `groups = [
  { name = "A", regex = "^exc-[0-7]$" },
  { name = "B", regex = "^exc-([89]|1[0-5])$" },
]`;

const VIEW = `
name = "Large-scale views"
window_s = 5
legend = true

[[style]]
names = ["A", "within", "within +", "within −"]
color = "#1f77b4"

[[style]]
names = ["B", "between", "between +", "between −"]
color = "#2ca02c"

[[style]]
regex = "^inh"
color = "#d62728"

[[chart]]
type = "activity"
${GROUPS}
rows_of = 2
bin_ms = 50

[[chart]]
type = "synchrony"
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-[0-7]$" },
  { name = "B", regex = "^exc-([89]|1[0-5])$" },
  { name = "inh", prefix = "inh-" },
]
window_ms = 500
step_ms = 100

[[chart]]
type = "learning"
${GROUPS}
bin_ms = 200

[[chart]]
type = "learning"
show = "turnover"
${GROUPS}
bin_ms = 200

[[chart]]
type = "learning"
show = "matrix"
${GROUPS}
bin_ms = 200
scale_max = 1
`;

/** How many distinct colours a chart's canvas has drawn (a blank plot has its background and axes only). */
const colours = (page: Page, testId: string) =>
  page.getByTestId(testId).locator("canvas").first().evaluate((canvas: HTMLCanvasElement) => {
    const { data } = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height);
    const seen = new Set<number>();
    for (let i = 0; i < data.length; i += 4) if (data[i + 3]! > 0) seen.add((data[i]! << 16) | (data[i + 1]! << 8) | data[i + 2]!);
    return seen.size;
  });

test("the activity, synchrony and learning charts draw a plastic network's run", async ({ page }) => {
  test.setTimeout(90_000);
  await openAndBuild(page, "assemblies", { "/p/layouts/network.boo": PLASTIC, "/p/layouts/views/assemblies.view.toml": VIEW });
  await expect.poll(() => sections(page).evaluateAll((els) => els.map((e) => e.getAttribute("data-chart-type")))).toEqual(["activity", "synchrony", "learning", "learning", "learning"]);

  // The rows and lines, before any data: the groups' rows first, then the rest by population.
  const activity = sections(page).nth(0);
  await expect(activity).toHaveAttribute("data-rows", "10");
  await expect(sections(page).nth(1)).toHaveAttribute("data-series", "A,B,inh");
  await expect(sections(page).nth(2)).toHaveAttribute("data-series", "within,between,out of groups,inhibitory");
  await expect(sections(page).nth(3)).toHaveAttribute("data-series", "within +,within −,between +,between −,out of groups +,out of groups −,inhibitory +,inhibitory −");
  await expect(sections(page).nth(4)).toHaveAttribute("data-rows", /^\d+$/);

  await page.getByTestId("start").click();
  await page.waitForTimeout(6_000);
  await page.getByTestId("pause").click();

  // Each chart has drawn: the heatmaps' cells in many colours, a colour bar, and the lines.
  await expect.poll(() => colours(page, "activity")).toBeGreaterThan(20);
  await expect(page.getByTestId("activity").getByTestId("activity-color-bar")).toContainText("Hz");
  await expect.poll(() => colours(page, "learning-matrix")).toBeGreaterThan(5);
  // (The synchrony chart's lines: more colours than its axes', and its time axis moved on with the data.)
  await expect.poll(() => colours(page, "synchrony")).toBeGreaterThan(6);

  // Hovering a cell of the heatmap names its row and its bin.
  const box = (await page.getByTestId("activity").locator("canvas").first().boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.6, box.y + 40);
  await expect(page.getByText(/ Hz$/).first()).toBeVisible();

  await page.screenshot({ path: test.info().outputPath("learning-views.png"), fullPage: true });
});
