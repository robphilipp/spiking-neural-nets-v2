// The rate chart's group binner on the Run page's load: run with `npx vitest bench --run groupBinner`.
// 100k neurons (exc-0..79999, inh-0..19999) at ~5 Hz, 16 ms frames (~8k spike indices each, repeats possible),
// grouped two ways: three overlapping regex assemblies over exc, and a population split (exc, inh).
// Each add() call is one frame; the budget is well under 1 ms per frame (it runs on the main thread beside rendering).
import { test } from "vitest";
import { type Aggregate, type ChartSpec, GroupBinner, parseView, rateGroups } from "../src/chartView";

const EXC = 80_000;
const INH = 20_000;
const N = EXC + INH;
const NEURONS = [
  ...Array.from({ length: EXC }, (_, i) => ({ index: i, name: `exc-${i}`, population: "exc" })),
  ...Array.from({ length: INH }, (_, i) => ({ index: EXC + i, name: `inh-${i}`, population: "inh" })),
];

// A = exc-0..9999, B = exc-8000..17999, C = exc-16000..25999 (A∩B and B∩C overlap by 2000 cells).
const VIEW = `
[[chart]]
type = "rate"
group_by = "regex"
groups = [
  { name = "A", regex = "^exc-[0-9]{1,4}$" },
  { name = "B", regex = "^exc-(8[0-9]{3}|9[0-9]{3}|1[0-7][0-9]{3})$" },
  { name = "C", regex = "^exc-(1[6-9][0-9]{3}|2[0-5][0-9]{3})$" },
]

[[chart]]
type = "rate"
group_by = "population"
`;
type Rate = Extract<ChartSpec, { type: "rate" }>;
const [REGEX, POPULATION] = parseView(VIEW).charts as Rate[];

// Frames: 16 ms of spikes at ~5 Hz per neuron, uniformly random neurons (so repeats happen), a fixed seed.
const FRAME_MS = 16;
const SPIKES_PER_FRAME = Math.round(N * 5 * (FRAME_MS / 1000)); // 8000
let seed = 12345;
const random = () => ((seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) / 2 ** 32);
const FRAMES = Array.from({ length: 64 }, () => Array.from({ length: SPIKES_PER_FRAME }, () => Math.floor(random() * N)));

const groups = { regex: rateGroups(NEURONS, REGEX!), population: rateGroups(NEURONS, POPULATION!) };

/** Median and p95 per call, ms, from the retained samples. */
const summary = (name: string, r: { latency: { samples?: number[]; p50: number } }) => {
  const s = [...(r.latency.samples ?? [])].sort((a, b) => a - b);
  const at = (q: number) => s[Math.min(s.length - 1, Math.floor(q * s.length))] ?? NaN;
  console.log(`${name.padEnd(48)} median ${r.latency.p50.toFixed(4)} ms   p95 ${at(0.95).toFixed(4)} ms   (${s.length} samples)`);
};

test("rateGroups (once per build), 100k neurons", async ({ bench }) => {
  for (const [name, chart] of [["regex: 3 overlapping assemblies", REGEX!], ["population: exc, inh", POPULATION!]] as const)
    summary(`rateGroups ${name}`, await bench(name, () => void rateGroups(NEURONS, chart)).run({ time: 2000, retainSamples: true }));
});

for (const binMs of [50, 0]) {
  test(`GroupBinner.add, one 16 ms frame of ${SPIKES_PER_FRAME} spikes, bin_ms ${binMs}`, async ({ bench }) => {
    for (const kind of ["regex", "population"] as const) {
      for (const aggregate of ["mean", "count"] as Aggregate[]) {
        const binner = new GroupBinner(groups[kind], aggregate, binMs);
        let f = 0;
        let t = 0;
        const name = `add ${kind}, ${aggregate}, bin_ms ${binMs}`;
        const r = await bench(name, () => {
          binner.add(t, t + FRAME_MS, FRAMES[f]!);
          t += FRAME_MS;
          f = (f + 1) % FRAMES.length;
        }).run({ time: 1000, warmupTime: 200, retainSamples: true });
        summary(name, r);
      }
    }
  });
}
