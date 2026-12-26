// Measures the engram-assemblies project: steps the session one presentation (600 ms) at a time and records, per
// presentation, the spikes of each readout neuron, of each memory neuron and (FEATURES=1) of each feature neuron, and
// every 16 presentations the mean learned weights. Writes JSON: {inputFile: [{seed, out, mem, feat, weights}]}.
//
// Adapted from the engrams projects' measure-long.spec.ts, plus the input files' data tables (as the app sends them).
// Don't run it from here: `run-measure.sh` copies it into apps/spikes-ui/e2e/ (it imports ../src/…), runs it with
// Playwright (which starts the engine server) and removes the copy.
//
// Environment: FILES (input files, comma separated, absolute), DESIGN (code/design.json), OUT (output JSON),
// NET (network.boo), SEEDS (default 1,2,3,4), SLOTS (default: the whole run), FEATURES (1 to record features),
// PIXELS (1 to record pixels), EXTRA (more neuron-name prefixes to record, comma separated: rec.extra, rec.extraNames).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "@playwright/test";
import { WebSocketClient } from "@spikes/client";
import { engineSources, parseInputFile } from "../src/inputFile";
import { loadData, requestData } from "../src/inputData";

const design = JSON.parse(readFileSync(process.env.DESIGN!, "utf8"));
const SYMS: string[] = design.symbols;
const CODES: number[][] = design.codes;
const SLOTS = Number(process.env.SLOTS ?? Math.floor((design.duration_s * 1000) / design.slot_ms));
const FEATURES = process.env.FEATURES === "1";
const PIXELS = process.env.PIXELS === "1";   // debugging: also record every pixel's spikes
const EXTRA = (process.env.EXTRA ?? "").split(",").filter(Boolean);   // more name prefixes to record, e.g. inhibitory-,gate
test.setTimeout(6 * 3_600_000);

test("measure", async ({ baseURL }) => {
  const out: any = {};
  const net = readFileSync(process.env.NET!, "utf8");
  for (const file of (process.env.FILES ?? "").split(",")) {
    out[file] = [];
    const text = readFileSync(file, "utf8");
    const parsed = parseInputFile(text, "n");
    // The data tables, read from the input file's folder (paths in [[data]] are relative to the project).
    const bytes: Record<string, Uint8Array> = {};
    for (const d of parsed.data ?? []) bytes[d.file] = new Uint8Array(readFileSync(join(dirname(file), d.file)));
    for (const seed of (process.env.SEEDS ?? "1,2,3,4").split(",").map(Number)) {
      const client = await WebSocketClient.connect(baseURL!);
      const { id } = await client.createSession("e", net);
      await client.build(id, { shards: 2, seed });
      const network = await client.getNetwork(id);
      const idx = new Map(network.neurons.map((n) => [n.name, n.index]));
      const ix = (n: string) => idx.get(n)!;
      const outIdx = SYMS.map((s) => ix(`out-${s}`));
      const memIdx = [...Array(design.pool).keys()].map((i) => ix(`mem-${i}`));
      const featNames: string[] = Object.keys(design.feature_cells);
      const featIdx = featNames.map(ix);
      const loaded = loadData(parsed, bytes);
      if (loaded.errors.size) throw new Error([...loaded.errors.values()].join("; "));
      await client.setInputs(id, engineSources(parsed, network, loaded.sets), [], requestData(parsed, bytes));
      const counts = async (ids: number[]) => (await Promise.all(ids.map((i) => client.queryNeuron(id, i)))).map((s) => s.spikes);
      let prevOut = await counts(outIdx), prevMem = await counts(memIdx), prevFeat = FEATURES ? await counts(featIdx) : [];
      const rec: any = { seed, out: [], mem: [], feat: [], pix: [], weights: [] };
      const pixIdx = [...Array(140).keys()].map((i) => ix(`pixel-${i}`));
      let prevPix = PIXELS ? await counts(pixIdx) : [];
      const extraIdx = network.neurons.filter((n) => EXTRA.some((p) => n.name.startsWith(p)));
      rec.extraNames = extraIdx.map((n) => n.name); rec.extra = [];
      let prevExtra = await counts(extraIdx.map((n) => n.index));
      const featOf = new Map(featIdx.map((i, k) => [i, featNames[k]!]));
      for (let slot = 0; slot < SLOTS; slot++) {
        await client.step(id, design.slot_ms);
        const o = await counts(outIdx), m = await counts(memIdx);
        rec.out.push(o.map((v, i) => v - prevOut[i]!)); rec.mem.push(m.map((v, i) => v - prevMem[i]!));
        prevOut = o; prevMem = m;
        if (FEATURES) { const f = await counts(featIdx); rec.feat.push(f.map((v, i) => v - prevFeat[i]!)); prevFeat = f; }
        if (extraIdx.length) { const x = await counts(extraIdx.map((n) => n.index)); rec.extra.push(x.map((v, i) => v - prevExtra[i]!)); prevExtra = x; }
        if (PIXELS) { const p = await counts(pixIdx); rec.pix.push(p.map((v, i) => v - prevPix[i]!)); prevPix = p; }
        if (slot % 16 === 15) {
          // Mean weights onto each symbol's assembly: from its own features and from the others (association), and
          // from its own assembly and from the rest of the pool (recurrent).
          const states = await Promise.all(memIdx.map((i) => client.queryNeuron(id, i)));
          const memOf = new Map(memIdx.map((i, k) => [i, k]));
          const w = SYMS.map((s, k) => {
            const own = new Set<string>(design.features[s]); const code = new Set(CODES[k]);
            const acc = { fo: 0, nfo: 0, fx: 0, nfx: 0, ro: 0, nro: 0, rx: 0, nrx: 0 };
            for (const n of CODES[k]!) for (const syn of states[n]!.synapses) {
              const f = featOf.get(syn.pre), mm = memOf.get(syn.pre);
              if (f !== undefined) { if (own.has(f)) { acc.fo += syn.weight; acc.nfo++; } else { acc.fx += syn.weight; acc.nfx++; } }
              else if (mm !== undefined) { if (code.has(mm)) { acc.ro += syn.weight; acc.nro++; } else { acc.rx += syn.weight; acc.nrx++; } }
            }
            const d = (a: number, n: number) => (n ? a / n : 0);
            return [d(acc.fo, acc.nfo), d(acc.fx, acc.nfx), d(acc.ro, acc.nro), d(acc.rx, acc.nrx)];
          });
          rec.weights.push({ slot, w });
        }
      }
      // At the end: each readout neuron's mean incoming weight from its own assembly and from the other memory neurons.
      const memSet = new Map(memIdx.map((i, k) => [i, k]));
      rec.readoutWeights = await Promise.all(outIdx.map(async (oi, k) => {
        const st = await client.queryNeuron(id, oi);
        const code = new Set(CODES[k]); let own = 0, no = 0, oth = 0, nt = 0;
        for (const syn of st.synapses) { const m = memSet.get(syn.pre); if (m === undefined) continue;
          if (code.has(m)) { own += syn.weight; no++; } else { oth += syn.weight; nt++; } }
        return [no ? own / no : 0, nt ? oth / nt : 0];
      }));
      out[file].push(rec);
      await client.closeSession(id);
    }
  }
  writeFileSync(process.env.OUT!, JSON.stringify(out));
});
