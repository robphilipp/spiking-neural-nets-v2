"""The phase 1 figure in docs/notes.md: step 9 measures as cue - no-cue differences, one dot per seed.

    python phase1_figure.py [--out DIR] [name=NAME] [heldout=K] PANEL ...

Each PANEL is CSV:KEY:TITLE[:YLABEL], with CSV a file written by `honest_stats.py ... csv=FILE` and KEY one of its
columns (dA-, dB1, dC2, ...). Each label in the file is a column of dots, one per seed, with the mean and its 95%
confidence interval over seeds (Student's t). Seeds from index K on (default 3: seeds 4-6 when the file lists seeds
1-6) are drawn hollow: held out, never used to choose the networks' parameters. Written to docs/img/NAME.png
(default seq-phase1).
"""
import csv
import os
import sys

import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

from step9b_figures import COL, HERE, INK, MUTED
from honest_stats import ci


def panel(ax, path, key, title, ylabel, heldout):
    rows = list(csv.DictReader(open(path)))
    labels = list(dict.fromkeys(r["label"] for r in rows))
    for i, lab in enumerate(labels):
        vals = [(int(r["seed_index"]), float(r[key])) for r in rows if r["label"] == lab]
        v = np.array([x for _, x in vals])
        m, lo, hi = ci(v)
        ax.plot([i, i], [lo, hi], color=INK, lw=1.5, zorder=2)
        ax.plot([i - 0.15, i + 0.15], [m, m], color=INK, lw=2, zorder=2)
        jitter = (np.arange(len(vals)) - (len(vals) - 1) / 2) * 0.06
        for (k, x), dx in zip(vals, jitter):
            held = k >= heldout
            ax.plot(i + 0.25 + dx, x, "o", ms=5.5, color="white" if held else COL["A"], mec=COL["A"], mew=1.3,
                    zorder=3)
    ax.axhline(0, color=MUTED, lw=1, ls=":")
    ax.set_xticks(range(len(labels)), labels, fontsize=8, rotation=20, ha="right")
    ax.set_xlim(-0.6, len(labels) - 0.2)
    ax.set_title(title)
    ax.set_ylabel(ylabel)


def main():
    out = os.path.join(HERE, "..", "docs", "img")
    args = sys.argv[1:]
    if args[:1] == ["--out"]:
        out, args = args[1], args[2:]
    opts = dict(a.split("=", 1) for a in args if ":" not in a)
    panels = [a.split(":") for a in args if ":" in a]
    heldout = int(opts.get("heldout", 3))
    fig, axes = plt.subplots(1, len(panels), figsize=(3.2 * len(panels), 4.1))
    for ax, (path, key, title, *ylabel) in zip(np.atleast_1d(axes), panels):
        panel(ax, path, key, title, ylabel[0] if ylabel else "cue − no cue", heldout)
    axes = np.atleast_1d(axes)
    axes[0].plot([], [], "o", color=COL["A"], label="seeds 1–3 (tuned)")
    axes[0].plot([], [], "o", color="white", mec=COL["A"], mew=1.3, label="seeds 4–6 (held out)")
    fig.legend(*axes[0].get_legend_handles_labels(), fontsize=8, frameon=False, loc="lower center", ncol=2)
    fig.tight_layout(rect=(0, 0.06, 1, 1))
    fig.savefig(os.path.join(out, opts.get("name", "seq-phase1") + ".png"), dpi=150)


if __name__ == "__main__":
    main()
