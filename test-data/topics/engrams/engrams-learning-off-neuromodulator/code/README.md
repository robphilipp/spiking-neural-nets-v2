# Measurement and chart scripts

The scripts behind the tables and charts in [`../docs/notes.md`](../docs/notes.md).

| File | What it does |
| --- | --- |
| `measure-long.spec.ts` | The measurement: a Playwright spec that drives the engine through the repo's TypeScript client. For each input file and seed it builds the network, sets the file's sources (resolved by the app's own `parseInputFile` / `engineSources`), steps 600 ms (one presentation) at a time, and records each engram's spikes per presentation and, every 7.2 s, the mean weights from own and other pixels. Written by the session that made the `engrams` notes; unchanged apart from its header. |
| `run-measure.sh` | Runs that spec for one network and some input files, without leaving it in the app's test folder. |
| `make-noise-inputs.sh` | Makes copies of `learn-and-recall-noisy` with another noise rate (used for 10 and 20 Hz). |
| `analysis.py` | Shared helpers: load a data file, score presentations (right / lead), bin them, average weights. |
| `tables.py` | Prints the Markdown tables in the notes. |
| `figs.py` | Draws the data charts in `../docs/img/` (`recall-over-time`, `weights`, `noise-tolerance`, `high-noise`, `gate`). Needs matplotlib. |
| `diagrams.py` | Draws the network diagrams in `../docs/img/` (`network-overview`, `engram-detail`, `gate-mechanism`, `stdp-window`), in the style of the `engrams` figures. Needs matplotlib. `glyphs.png` is copied from `engrams`. |
| `glyphs.json` | Which pixels make up each symbol (for own vs other weights). |
| `data/` | The measurements the notes use: 200 s, seeds 1–4. |

## The data

Each file is `{input file name: [run per seed]}`, and each run is `{seed, slots, weights}`. `slots[s]` holds the spikes
of engrams L, T, X, 2, 4, 7 in presentation `s` (symbol `s % 6`, 600 ms each, training in slots 0–59). `weights[i]` is
`{slot, w}` with `w[e] = [mean own-pixel weight, mean other-pixel weight]` for engram `e`.

| File | Network | Input files |
| --- | --- | --- |
| `learning-off.json` | this project's `network.boo` | the project's `learn-and-recall`, `-some-noise` (2.5 Hz), `-noisy` (5 Hz) |
| `learning-off-high-noise.json` | this project's `network.boo` | `noise-10hz`, `noise-20hz` (from `make-noise-inputs.sh`) |
| `engrams.json` | `../../engrams/network.boo` | the three `engrams` input files (from the `engrams` notes' runs) |
| `engrams-high-noise.json` | `../../engrams/network.boo` | `noise-10hz`, `noise-20hz` made from `engrams`' noisy file |
| `engram-soft-stdp.json` | `../../engram-soft-stdp/network.boo` | the three `engrams` input files |

## Reproducing

From this folder. The measurement needs the UI built once (`npm run build` in `apps/spikes-ui`) and the repo's npm
dependencies; Playwright starts the engine server itself. Each set of 12 runs (3 files × 4 seeds × 200 s) takes about
1 minute for the networks without a modulator and about 6 minutes for this one.

```sh
# this project, the three input files
./run-measure.sh ../network.boo data/learning-off.json \
    ../learn-and-recall.inputs.toml ../learn-and-recall-some-noise.inputs.toml ../learn-and-recall-noisy.inputs.toml

# 10 and 20 Hz
./make-noise-inputs.sh .. /tmp/learning-off-noise 10 20
./run-measure.sh ../network.boo data/learning-off-high-noise.json \
    /tmp/learning-off-noise/noise-10hz.inputs.toml /tmp/learning-off-noise/noise-20hz.inputs.toml

# the other networks (same pattern)
./run-measure.sh ../../engram-soft-stdp/network.boo data/engram-soft-stdp.json \
    ../../engrams/learn-and-recall.inputs.toml ../../engrams/learn-and-recall-some-noise.inputs.toml \
    ../../engrams/learn-and-recall-noisy.inputs.toml

# tables, charts and diagrams
python3 tables.py
python3 figs.py
python3 diagrams.py
```

Results depend on the seed, so compare runs over the same seeds (1–4 here). `SEEDS` and `SLOTS` (presentations;
333 = 200 s) can be set in the environment of `run-measure.sh`.
