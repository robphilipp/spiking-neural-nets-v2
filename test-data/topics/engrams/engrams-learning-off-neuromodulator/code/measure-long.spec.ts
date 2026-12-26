// Measures an engrams network over a long run: steps the session 600 ms (one presentation) at a time and records,
// per presentation, the spikes of each engram, and every 7.2 s each engram's mean incoming weight from its own
// symbol's pixels and from the other pixels. Writes JSON: {inputFilePath: [{seed, slots, weights}]}, where
// slots[s] = [spikes of engram L, T, X, 2, 4, 7 in presentation s] and weights[i] = {slot, w: [[own, other] x 6]}.
//
// Don't run this file from here: `run-measure.sh` (beside it) copies it into apps/spikes-ui/e2e/ (it imports
// ../src/inputFile), runs it with Playwright and removes the copy. Playwright's webServer (playwright.config.ts)
// starts the engine server (spikes-server) itself.
//
// Environment: FILES (input files, comma separated, absolute), GLYPHS (glyphs.json), OUT (output JSON),
// SEEDS (default 1,2,3,4), SLOTS (presentations; 333 = 200 s), NET (the network .boo).
import { readFileSync, writeFileSync } from "node:fs";
import { test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";
import { engineSources, parseInputFile } from "../src/inputFile";

const dir = new URL("../../../test-data/topics/engrams/engrams/", import.meta.url);
const SYMS = ["L", "T", "X", "2", "4", "7"];
const GLYPHS: Record<string, number[]> = JSON.parse(readFileSync(process.env.GLYPHS!, "utf8"));
const SLOTS = Number(process.env.SLOTS ?? 333);
test.setTimeout(3_600_000);
test("long", async ({ baseURL }) => {
  const out: any = {};
  for (const file of (process.env.FILES ?? "").split(",")) {
    out[file] = [];
    for (const seed of (process.env.SEEDS ?? "1,2,3,4").split(",").map(Number)) {
      const client = await WebSocketClient.connect(baseURL!);
      const { id } = await client.createSession("e", readFileSync(process.env.NET ?? new URL("network.boo", dir), "utf8"));
      await client.build(id, { shards: 2, seed });
      const network = await client.getNetwork(id);
      const idx = (n: string) => network.neurons.find((x) => x.name === n)!.index;
      const eng = SYMS.map((s) => network.neurons.filter((n) => n.name.startsWith(`engram-${s}-`)).map((n) => n.index));
      const pix = [...Array(35).keys()].map((p) => idx(`pixel-${p}`));
      // The input file's sources, resolved against the built network (channels -> neuron indices) as the app does.
      await client.setInputs(id, engineSources(parseInputFile(readFileSync(file, "utf8"), "n"), network));
      const states = async (e: number) => Promise.all(eng[e]!.map((i) => client.queryNeuron(id, i)));
      // Cumulative spike counts: NeuronState.spikes from queryNeuron (a snapshot as of the query).
      const count = async () => Promise.all(eng.map(async (_, e) => (await states(e)).reduce((a, s) => a + s.spikes, 0)));
      let prev = await count();
      const slots: number[][] = [];
      const weights: any[] = [];
      for (let slot = 0; slot < SLOTS; slot++) {
        await client.step(id, 600); // runs 600 simulated ms, then pauses (the session is Ready)
        const now = await count();
        slots.push(now.map((v, i) => v - prev[i]!));
        prev = now;
        if (slot % 12 === 11) {
          const w: number[][] = [];
          for (let e = 0; e < 6; e++) {
            const st = await states(e);
            let own = 0, nOwn = 0, other = 0, nOther = 0;
            const set = new Set(GLYPHS[SYMS[e]!]!.map((p) => pix[p]!));
            // NeuronState.synapses: the INCOMING synapses [{pre, weight, eligibility}] of that engram neuron.
            for (const s of st) for (const syn of s.synapses) if (pix.includes(syn.pre)) {
              if (set.has(syn.pre)) { own += syn.weight; nOwn++; } else { other += syn.weight; nOther++; }
            }
            w.push([own / nOwn, other / nOther]);
          }
          weights.push({ slot, w });
        }
      }
      out[file].push({ seed, slots, weights });
      await client.closeSession(id);
    }
  }
  writeFileSync(process.env.OUT!, JSON.stringify(out));
});
