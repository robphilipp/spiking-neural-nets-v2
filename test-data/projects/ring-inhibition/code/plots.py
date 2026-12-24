"""Draws docs/figures: spacing.png (runs the even ring), states.png and phase.png (from docs/data).

  python3 code/plots.py [spacing|states|phase ...]
"""
import os
import sys
import tempfile

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib.patches import Patch, Rectangle  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import inhibition as I  # noqa: E402

DATA, FIG = os.path.join(HERE, "..", "docs", "data"), os.path.join(HERE, "..", "docs", "figures")
LOOK = {("none", "0"): ("#333333", "no inhibition"), ("local", "1"): ("#2e9e5b", "local inhibition (1 mV)"),
        ("lateral", "0.5"): ("#6fb1f5", "lateral inhibition (0.5 mV)"), ("lateral", "1"): ("#1b5fb0", "lateral inhibition (1 mV)")}


def rows(name):
    for line in open(os.path.join(DATA, name + ".txt")):
        if line[0] != "#":
            head, *v = line.split("|")
            yield head.split(), [x.split() for x in v]


def spacing():
    """The gap between two waves over time, and the raster of the first and last second."""
    fig, axs = plt.subplots(2, 3, figsize=(16, 8.5), height_ratios=[1.25, 1])
    work = tempfile.mkdtemp()
    cases = [("none", 0, "No inhibition: the gap stays about as it was"),
             ("local", 1, "Local inhibition: the waves push each other apart"),
             ("lateral", 1, "Lateral inhibition: they lock a third of a lap apart")]
    starts = list(range(35, 126, 15))
    for ax, low, (w, g, title) in zip(axs[0], axs[1], cases):
        res = I.all_runs(work, [dict(seconds=60, wiring=w, g=g, waves=(0, d), sim=2) for d in starts])
        for d, (t, who) in zip(starts, res):
            v = I.volleys(t, who)
            gap = np.minimum(np.diff(v)[:-1], np.diff(v)[1:]) * 1000
            n = len(gap) // 8 * 8
            ax.plot(v[1:-1][:n].reshape(-1, 8).mean(1), gap[:n].reshape(-1, 8).mean(1), c=plt.cm.viridis((d - 35) / 100), lw=1.4)
        for y, lab in [(I.LAP / 2 * 1000, "half a lap"), (I.LAP / 3 * 1000, "a third")]:
            ax.axhline(y, c="#aaaaaa", ls=":", lw=1)
            ax.text(60, y + 1, lab, ha="right", va="bottom", fontsize=8, color="#777777")
        ax.set(title=title, xlabel="seconds", ylim=(20, 135), xlim=(0, 60))
        t, who = res[1]
        s = (t > 59.2) & (who < 25)
        low.scatter(t[s], who[s] + 1, s=9, c=[["#257de0", "#e07b25", "#2e9e5b", "#9a4fc4", "#c8452d"][k // 5] for k in who[s]])
        i = (t > 59.2) & (who > 24)
        low.scatter(t[i], who[i] + 3, s=9, c="#111111", marker="|")
        low.set(xlabel="seconds (the run started 50 ms apart)", yticks=[3, 8, 13, 18, 23] + ([30] if i.any() else []),
                yticklabels=[f"column {c}" for c in range(1, 6)] + (["inhibitory"] if i.any() else []), xlim=(59.2, 60))
    axs[0][0].set_ylabel("shorter gap between the two waves (ms)")
    fig.suptitle("Two waves on the even ring, started 35-125 ms apart, with the realistic learning rule", fontsize=12)
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "spacing.png"), dpi=120)
    plt.close(fig)


def states():
    fig, axs = plt.subplots(1, 3, figsize=(17, 5))
    d = {}
    for (w, g, a, k), (v,) in rows("strength"):
        if a == "10" and k == "7":
            d.setdefault(w, []).append((float(g), [float(x) for x in v]))
    for w, c in (("local", "#2e9e5b"), ("lateral", "#1b5fb0")):
        x = d["none"] + d[w]
        axs[0].plot([g for g, _ in x], [np.mean(v) for _, v in x], "o-", c=c, label=w)
        axs[0].fill_between([g for g, _ in x], [min(v) for _, v in x], [max(v) for _, v in x], color=c, alpha=.12, lw=0)
    axs[0].set(title="±10 rings started with seven waves, after 100 s", xlabel="inhibition per interneuron spike (mV)",
               ylabel="waves left: mean and range of 10 rings", ylim=(-.2, 8))
    axs[0].legend()
    d = {}
    for (w, g, a, k), (v,) in rows("count"):
        if a == "0":
            d.setdefault((w, g), []).append((int(k), [float(x) for x in v]))
    for i, (case, x) in enumerate(d.items()):
        axs[1].plot([k + (i - 1.5) * .07 for k, _ in x], [np.mean(v) for _, v in x], "o-", c=LOOK[case][0], label=LOOK[case][1])
    axs[1].set(title="Even ring: waves given and waves kept (200 s)", xlabel="waves started", ylabel="waves left (mean of 10 runs)")
    axs[1].legend(fontsize=8)
    for (w, g, a, s), (v,) in rows("long"):
        if a == "15" and (w, g) in (("none", "0"), ("local", "1"), ("lateral", "0.5")):
            axs[2].plot([(i * 50 + 25) / 60 for i in range(24)], [float(x) for x in v], c=LOOK[(w, g)][0], lw=1.1, alpha=.8,
                        label=LOOK[(w, g)][1] if s == "1" else None)
    axs[2].set(title="Eight ±15 rings over 20 minutes, started with four waves", xlabel="minutes", ylabel="waves", ylim=(-.2, 9.5))
    axs[2].legend(fontsize=8, loc="upper right")
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "states.png"), dpi=120)
    plt.close(fig)


def phase():
    colours = {"silent": "#d9dce1", "one wave": "#257de0", "a few waves (2-4)": "#f2b84b", "saturated (5 or more)": "#c8452d"}
    names = list(colours)
    cells = {(w, g, float(c), int(a)): [float(x) for x in v] for (w, g, c, a), (v,) in rows("phase")}
    ws, sizes = sorted({k[2] for k in cells}), sorted({k[3] for k in cells})
    fig, axs = plt.subplots(1, 4, figsize=(19, 5.6), sharey=True)
    for ax, case in zip(axs, LOOK):
        for i, a in enumerate(sizes):
            for j, c in enumerate(ws):
                for s, n in enumerate(cells[(*case, c, a)]):
                    col = colours[names[0 if n < .25 else 1 if n <= 1.5 else 2 if n < 4.9 else 3]]
                    ax.add_patch(Rectangle((i - .45 + s % 3 * .3, j - .45 + s // 3 * .45), .3, .45, fc=col, ec="white", lw=.4))
        ax.set(xlim=(-.5, len(sizes) - .5), ylim=(-.5, len(ws) - .5), xlabel="jitter (degrees and mm)", title=LOOK[case][1])
        ax.set_xticks(range(len(sizes)), ["even"] + [f"±{a}" for a in sizes[1:]])
        ax.set_yticks(range(len(ws)), [f"{c:g}" for c in ws])
        ax.tick_params(length=0)
        for sp in ax.spines.values():
            sp.set_visible(False)
    axs[0].set_ylabel("initial weight per synapse (mV)")
    fig.legend(handles=[Patch(color=c, label=n) for n, c in colours.items()], loc="lower center", ncol=4, frameon=False)
    fig.suptitle("After 120 s, started with one wave, realistic learning. Each small square is one run", fontsize=12)
    fig.tight_layout(rect=(0, .06, 1, .97))
    fig.savefig(os.path.join(FIG, "phase.png"), dpi=120)
    plt.close(fig)


if __name__ == "__main__":
    for name in sys.argv[1:] or ["spacing", "states", "phase"]:
        {"spacing": spacing, "states": states, "phase": phase}[name]()
