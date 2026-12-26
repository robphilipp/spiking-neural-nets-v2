"""Prints the accuracy, lead and weight tables in docs/notes.md (Markdown), from the files in data/.

    python3 tables.py
"""
from analysis import load, stat, mean_weights, SLOT_S

NETS = [("`engrams`", "engrams.json"), ("`engram-soft-stdp`", "engram-soft-stdp.json"), ("**this project**", "learning-off.json")]
FILES = [("none", "learn-and-recall.inputs.toml"), ("2.5 Hz", "learn-and-recall-some-noise.inputs.toml"),
         ("5 Hz", "learn-and-recall-noisy.inputs.toml")]
BINS = [(60, 108), (108, 156), (156, 204), (204, 252), (252, 300), (300, 333)]   # 28.8 s bins
HEAD = " | ".join(f"{a * SLOT_S:.0f}–{b * SLOT_S:.0f} s" for a, b in BINS)
data = {name: load(f) for name, f in NETS}


def table(title, cell):
    print(f"\n{title}\n\n| Noise per pixel | Network | {HEAD} |\n| --- | --- |" + " --- |" * len(BINS))
    for noise, fn in FILES:
        for name, _ in NETS:
            print(f"| {noise} | {name} | " + " | ".join(cell(data[name][fn], a, b) for a, b in BINS) + " |")


table("Accuracy", lambda rs, a, b: f"{int(stat(rs, a, b)[0])}%")
table("Lead", lambda rs, a, b: f"{stat(rs, a, b)[1]:.0f}")
print("\nWeights (other / own)\n\n| Noise | Network | ~72 s | ~130 s | ~187 s |\n| --- | --- | --- | --- | --- |")
for noise, fn in FILES:
    for name, _ in NETS:
        cells = [mean_weights(data[name][fn], i) for i in (9, 17, 25)]
        print(f"| {noise} | {name} | " + " | ".join(f"{o:.2f} / {w:.2f}" for _, w, o in cells) + " |")
print("\nHigh noise\n\n| Noise per pixel | Network | 36–43 s | 43–50 s | " + HEAD + " |")
for hz in (10, 20):
    for name, f in [("`engrams`", "engrams-high-noise.json"), ("**this project**", "learning-off-high-noise.json")]:
        rs = load(f)[f"noise-{hz}hz.inputs.toml"]
        n = len(rs)
        w1 = round(stat(rs, 60, 72)[0] * 12 * n / 100); w2 = round(stat(rs, 72, 84)[0] * 12 * n / 100)
        print(f"| {hz} Hz | {name} | {w1} of {12 * n} | {w2} of {12 * n} | "
              + " | ".join(f"{int(stat(rs, a, b)[0])}%" for a, b in BINS) + " |")
