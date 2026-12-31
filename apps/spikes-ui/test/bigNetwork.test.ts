// What the app picks out of a network that comes without most of its neurons (see the client's `networkOf`).

import type { ListedNeuron, Network } from "@spikes/client";
import { networkOf } from "@spikes/client";
import { describe, expect, it, vi } from "vitest";
import { channelTargets, type ChannelSource } from "../src/channelLayout";
import { activityRows, type ChartSpec, firstOf, groupsOf, rasterRows, rateGroups, selectNeurons } from "../src/chartView";
import { parseInputFile } from "../src/inputFile";
import { checkGroups, nameFamilies, summarize } from "../src/layoutHelpers";
import { locateNeurons, positionTargets } from "../src/positions";
import { templates } from "../src/layoutTemplates";

const EXC = 700_000;
const INH = 300_000;
const neuron = (index: number, name: string, population: string): ListedNeuron => ({
  index,
  name,
  population,
  kind: "integrator",
  inhibitory: population === "inh",
  spikeMv: 1,
  position: [index % 100, 0, 0],
  cell: 0,
});

/** A million neurons, of which three are listed. */
const big = (): Network =>
  networkOf({
    neuronCount: EXC + INH,
    neurons: [neuron(0, "exc-0", "exc"), neuron(500_000, "exc-500000", "exc"), neuron(EXC, "inh-0", "inh")],
    populations: [
      { name: "exc", first: 0, count: EXC, names: null, kind: "integrator", inhibitory: false, spikeMv: 1 },
      { name: "inh", first: EXC, count: INH, names: null, kind: "integrator", inhibitory: true, spikeMv: 1 },
    ],
    synapses: [],
    synapseCount: 0,
    modulators: [],
    learningRules: [],
    timeStepMs: null,
    notInSteps: null,
    sets: [],
    shape: null,
    body: null,
    background: [],
  });
const everyone = { mode: "prefix" as const, pattern: "" };
const raster = (more: object = {}) => ({ type: "raster", neurons: null, maxRows: 5, order: "index", ...more }) as Extract<ChartSpec, { type: "raster" }>;
const { neurons } = big();
const names = (list: Array<{ name: string }>) => list.map((n) => n.name);

describe("a raster's rows", () => {
  it("are the first ones, and no more are made than needed", () => {
    const looked = vi.fn((name: string) => name.startsWith("exc"));
    expect(names(firstOf(neurons, looked, 3))).toEqual(["exc-0", "exc-1", "exc-2"]);
    expect(looked).toHaveBeenCalledTimes(3);
    expect(firstOf(neurons, looked, 0)).toEqual([]);
    expect(names(rasterRows(neurons, raster(), everyone))).toEqual(["exc-0", "exc-1", "exc-2", "exc-3", "exc-4"]);
    expect(names(rasterRows(neurons, raster(), { mode: "prefix", pattern: "inh" }))[4]).toBe("inh-4");
  });

  it("are the first ones in the chart's order, as sorting them all gives", () => {
    const small = Array.from({ length: 5000 }, (_, i) => neuron(i, `n${(i * 7919) % 5003}`, `p${i % 7}`));
    const text = new Intl.Collator(undefined, { numeric: true });
    const byName = [...small].sort((a, b) => text.compare(a.name, b.name));
    expect(rasterRows(small, raster({ order: "name", maxRows: 50 }), everyone)).toEqual(byName.slice(0, 50));
    const byPopulation = [...small].sort((a, b) => a.population.localeCompare(b.population) || a.index - b.index);
    expect(rasterRows(small, raster({ order: "population", maxRows: 900 }), everyone)).toEqual(byPopulation.slice(0, 900));
  });
});

describe("a million neurons", () => {
  it("are selected and grouped by name", () => {
    expect(selectNeurons(neurons, { names: ["inh-7", "exc-650000", "nobody"] }).map((n) => n.index)).toEqual([EXC + 7, 650_000]);
    const groups = rateGroups(neurons, { groupBy: "population", groups: [] } as never);
    expect([groups.names, groups.sizes]).toEqual([["exc", "inh"], [EXC, INH]]);
    expect([groupsOf(groups, 0), groupsOf(groups, EXC - 1), groupsOf(groups, EXC), groupsOf(groups, EXC + INH - 1)]).toEqual([[0], [0], [1], [1]]);
    expect(summarize(neurons, { match: { mode: "prefix", pattern: "inh-29" } })).toEqual({ count: 11_111, sample: ["inh-29", "inh-290", "inh-291", "inh-292"] });
    expect(checkGroups(neurons, [{ name: "few", select: { names: ["exc-1", "inh-1"] } }]).sizes).toEqual([2]);
  });

  it("are put in rows of an activity chart", () => {
    const rows = activityRows(neurons, { type: "activity", groups: [], order: "index", rowsOf: 1000, binMs: 50 } as never);
    expect(rows.names).toHaveLength(1000);
    expect(rows.names[701]).toBe("inh 1001–2000");
    expect(groupsOf(rows, EXC + 1000)).toEqual([701]);
  });

  it("make name families and layouts", () => {
    expect(nameFamilies(neurons).map((f) => [f.stem, f.from, f.to, f.count])).toEqual([["exc-", 0, EXC - 1, EXC], ["inh-", 0, INH - 1, INH]]);
    expect(templates(neurons).length).toBeGreaterThan(1);
  });
});

describe("channels by position", () => {
  const file = parseInputFile(`
[[source]]
name = "tone"
kind = "signal"
neurons = { regex = "^exc-7[0-9]$" }
formula = "c"
encoding = { kind = "rate", max_hz = 1, mv = 1 }
channels = 2
layout = "axis"
axis = "x"

[[source]]
name = "background"
kind = "poisson"
neurons = { prefix = "" }
hz = 5
mv = 1
`);
  const source = file.sources[0] as ChannelSource;

  it("need the positions of their targets, which are asked for", async () => {
    const network = big();
    const targets = positionTargets(file, network);
    expect(targets).toEqual([70, 71, 72, 73, 74, 75, 76, 77, 78, 79]);
    expect(channelTargets(source, network, targets)).toMatchObject({ ok: false, error: expect.stringContaining("aren't known yet") });
    const getNeurons = vi.fn(async (_: number, asked: number[]) => asked.map((i) => neuron(i, `exc-${i}`, "exc")));
    await locateNeurons({ getNeurons }, 1, network, targets);
    expect(channelTargets(source, network, targets)).toMatchObject({ ok: true, channels: [[70, 71, 72, 73, 74], [75, 76, 77, 78, 79]] });
    await locateNeurons({ getNeurons }, 1, network, targets);
    expect(getNeurons).toHaveBeenCalledTimes(1);
  });
});
