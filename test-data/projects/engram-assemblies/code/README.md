# Scripts

| File | What it does |
| --- | --- |
| `make_project.py` | **Generates the project:** `../network.boo`, the input files, the data tables in `../data/` and `design.json`. All the design choices and parameters are at its top. Edit it and run it again rather than editing the generated files. For parameter sweeps, environment variables override the weights (see `P` in the file) and `NET_OUT=path` writes the network elsewhere. |
| `design.json` | Written by `make_project.py`: the symbols, each one's assembly code, glyph cells and line features. The measurement and analysis read it. |
| `measure.spec.ts` | The measurement: a Playwright spec driving the engine through the repo's TypeScript client. It builds the network, sends the input file's sources and data tables (as the app does), steps 600 ms (one presentation) at a time, and records the spikes of each readout neuron and each memory neuron (and, with `FEATURES=1`, each feature) per presentation, and the mean learned weights every 16 presentations. |
| `run-measure.sh` | Runs that spec for one network and some input files (copies it into the app's test folder and removes it afterwards). |
| `analysis.py` | Shared helpers: load results, score presentations (readout right; pool decoded right; share of the most active neurons inside the shown symbol's assembly). |
| `diagrams.py` | Draws `../docs/img/*.png`: the network, the assemblies, the features, and the charts from `results/full.json`. Needs matplotlib. |
| `results/full.json` | The measurements in the notes: 240 s, seeds 1–4, the four input files. |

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
```
