# Scripts

| File | What it does |
| --- | --- |
| `make_project.py` | **Generates the project:** `../network.boo`, the input files, the data tables in `../data/` and `design.json`. All the design choices and parameters are at its top. Edit it and run it again rather than editing the generated files. For parameter sweeps, environment variables override the weights (see `P` in the file) and `NET_OUT=path` writes only the network elsewhere. `SHORT=0` leaves out the short (2-cell) line detectors; `ENDS=0` the endpoint detectors; `BALANCED=0` draws the assemblies without balancing (some neurons then belong to many assemblies, some to none); `POOL`, `K` and `MAX_OVERLAP` set the pool and assembly sizes; `N_SYMBOLS` the number of symbols (up to 30, from an extended font when more than 16). `READOUT_LEARN=1` adds a learned readout with its own training phase and gate (an experiment that didn't work; see the notes). Training options: `TRAIN_MODE` (`whole`, or `alternate` for damaged examples in odd cycles), `TRAIN_NOISE_HZ`, `TRAIN_CYCLES`, `DURATION_S`; `PROJECT_OUT=dir` writes a whole variant project (network, input files, tables, `design.json`) there. |
| `design.json` | Written by `make_project.py`: the symbols, each one's assembly code, glyph cells and line features. The measurement and analysis read it. |
| `measure.spec.ts` | The measurement: a Playwright spec driving the engine through the repo's TypeScript client. It builds the network, sends the input file's sources and data tables (as the app does), steps 600 ms (one presentation) at a time, and records the spikes of each readout neuron and each memory neuron (and, with `FEATURES=1`, each feature) per presentation, and the mean learned weights every 16 presentations. |
| `run-measure.sh` | Runs that spec for one network and some input files (copies it into the app's test folder and removes it afterwards). For a variant written with `PROJECT_OUT`, pass `DESIGN=dir/design.json`. Also `EXTRA=prefix,…` records more neurons by name. |
| `analysis.py` | Shared helpers: load results, score presentations (readout right; pool decoded right; share of the most active neurons inside the shown symbol's assembly). |
| `diagrams.py` | Draws `../docs/img/*.png`: the network, the assemblies, the features, and the charts from `results/full.json`. Needs matplotlib. |
| `results/full.json` | The measurements in the notes: 240 s, seeds 1–4, the four input files. |
| `results/full-random-codes.json`, `full-pool96.json`, `full-pool128.json` | The same, with unbalanced random assemblies in 64, 96 and 128 neurons. |
| `results/full-24symbols.json`, `full-30symbols.json` (with `design-24symbols.json`, `design-30symbols.json`) | 24 symbols in 96 neurons and 30 in 120. |
| `results/full-no-endpoints.json` | The same, before endpoint detectors were added (`ENDS=0`). |
| `results/full-30symbols-endpoints.json` (with `design-30symbols-endpoints.json`) | 30 symbols in 120 neurons, with endpoint detectors. |
| `results/full-no-homeostasis.json` | The same, before damping homeostasis was added to the memory neurons (`HOMEO_TARGET=0`). |
| `results/full-long-features-only.json` | The same, for the network before the short detectors were added (`SHORT=0`, feature cap 2, learning +0.1/−0.06). |

## Reproducing

From this folder (the measurement needs the UI built once with `npm run build` in `apps/spikes-ui`):

```sh
python3 make_project.py
./run-measure.sh ../network.boo results/full.json ../learn-and-recall.inputs.toml ../learn-and-recall-noisy.inputs.toml \
    ../learn-and-recall-very-noisy.inputs.toml ../untrained.inputs.toml        # about 6 minutes
python3 diagrams.py

# a sweep: one parameter changed, seed 1, the first 168 s
INH_W=10 NET_OUT=/tmp/v.boo python3 make_project.py
SEEDS=1 SLOTS=280 ./run-measure.sh /tmp/v.boo /tmp/v.json ../learn-and-recall.inputs.toml

# a training variant (changes the input files too)
TRAIN_MODE=alternate TRAIN_CYCLES=16 DURATION_S=320 PROJECT_OUT=/tmp/alt16 python3 make_project.py
DESIGN=/tmp/alt16/design.json ./run-measure.sh /tmp/alt16/network.boo /tmp/alt16.json /tmp/alt16/learn-and-recall.inputs.toml
```
