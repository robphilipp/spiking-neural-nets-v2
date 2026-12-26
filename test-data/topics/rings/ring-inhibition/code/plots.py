"""Draws docs/figures: spacing.png and third.png (these run rings), states.png, phase.png and
how_many.png (from docs/data).

  python3 code/plots.py [spacing|states|phase|third|how_many ...]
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
            ax.axhline(y, c="#aaaaaa", ls=":", lw=1, zorder=0)
            ax.text(60, y + 1, lab, ha="right", va="bottom", fontsize=8, color="#777777")
        ax.set(title=title, xlabel="seconds", ylim=(20, 135), xlim=(0, 60))
        t, who = res[1]
        s = (t > 59.2) & (who < 25)
        low.scatter(t[s], who[s] + 1, s=9, c=[["#257de0", "#e07b25", "#2e9e5b", "#9a4fc4", "#c8452d"][k // 5] for k in who[s]])
        i = (t > 59.2) & (who > 24)
        low.scatter(t[i], who[i] + 3, s=9, c="#111111", marker="|")
        low.set(xlabel="seconds (the run started 50 ms apart)", yticks=[3, 8, 13, 18, 23] + ([30] if i.any() else []),
                yticklabels=[f"column {c}" for c in range(1, 6)] + (["inhibitory"] if i.any() else []), xlim=(59.2, 60))
    axs[0][2].legend([plt.Line2D([], [], c=plt.cm.viridis((d - 35) / 100)) for d in starts], [f"{d} ms" for d in starts],
                     title="gap at the start", fontsize=8, ncol=4, loc="lower right")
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
    colors = {"silent": "#d9dce1", "one wave": "#257de0", "a few waves (2-4)": "#f2b84b", "saturated (5 or more)": "#c8452d"}
    names = list(colors)
    cells = {(w, g, float(c), int(a)): [float(x) for x in v] for (w, g, c, a), (v,) in rows("phase")}
    ws, sizes = sorted({k[2] for k in cells}), sorted({k[3] for k in cells})
    fig, axs = plt.subplots(1, 4, figsize=(19, 5.6), sharey=True)
    for ax, case in zip(axs, LOOK):
        for i, a in enumerate(sizes):
            for j, c in enumerate(ws):
                for s, n in enumerate(cells[(*case, c, a)]):
                    col = colors[names[0 if n < .25 else 1 if n <= 1.5 else 2 if n < 4.9 else 3]]
                    ax.add_patch(Rectangle((i - .45 + s % 3 * .3, j - .45 + s // 3 * .45), .3, .45, fc=col, ec="white", lw=.4))
        ax.set(xlim=(-.5, len(sizes) - .5), ylim=(-.5, len(ws) - .5), xlabel="jitter (degrees and mm)", title=LOOK[case][1])
        ax.set_xticks(range(len(sizes)), ["even"] + [f"±{a}" for a in sizes[1:]])
        ax.set_yticks(range(len(ws)), [f"{c:g}" for c in ws])
        ax.tick_params(length=0)
        for sp in ax.spines.values():
            sp.set_visible(False)
    axs[0].set_ylabel("initial weight per synapse (mV)")
    fig.legend(handles=[Patch(color=c, label=n) for n, c in colors.items()], loc="lower center", ncol=4, frameon=False)
    fig.suptitle("After 120 s, started with one wave, realistic learning. Each small square is one run", fontsize=12)
    fig.tight_layout(rect=(0, .06, 1, .97))
    fig.savefig(os.path.join(FIG, "phase.png"), dpi=120)
    plt.close(fig)



def third():
    """The model of third.py against the runs."""
    import third as T
    work = tempfile.mkdtemp()
    lap, f = T.trail(work)
    grid, tr = f(0)
    fig, axs = plt.subplots(2, 2, figsize=(15, 10))
    ax = axs[0][0]
    ax.fill_between(grid, tr, color="#1b5fb0", alpha=.25, lw=0)
    ax.plot(grid, tr, c="#1b5fb0", label="inhibition left behind by one wave")
    h = np.fft.rfft(tr) / len(tr)
    ax.plot(grid, h[0].real + 2 * np.real(h[3] * np.exp(6j * np.pi * grid / lap)), c="#e07b25", ls="--",
            label="its strongest component: three cycles per lap")
    for x in (lap / 3, 2 * lap / 3):
        ax.axvline(x, c="#aaaaaa", ls=":")
        ax.text(x, 1.08, "a third" if x < 100 else "two thirds", ha="center", fontsize=8, color="#777777")
    ax.set(title="One wave leaves three bumps of inhibition around the lap", xlabel="ms after the wave has passed a column",
           ylabel="how far a cell is held down (mV)", ylim=(0, 1.15), xlim=(0, lap))
    ax.legend(fontsize=8, loc="upper right", bbox_to_anchor=(1, .93))
    ax = axs[0][1]
    rows = [[float(x) for x in line.replace("|", " ").split()] for line in open(os.path.join(DATA, "third-drift.txt"))
            if line[0] not in "#t"]
    a = float(open(os.path.join(DATA, "third-drift.txt")).readline().split("a = ")[1].split()[0])
    p = T.push(grid, tr, lap)
    keep = (grid > 25) & (grid < lap / 2)
    ax.plot(grid[keep], a * p[keep], c="#1b5fb0", label="model (one wave's trail; height fitted)")
    r = np.array(rows)
    ax.errorbar(r[:, 0], r[:, 1], yerr=[r[:, 1] - r[:, 2], r[:, 3] - r[:, 1]], fmt="o", c="#111111", ms=4, lw=1,
                label="runs with two waves (median, quartiles)")
    ax.axhline(0, c="#aaaaaa", lw=1)
    ax.set(title="Below a third the gap grows, above it shrinks", xlabel="gap between the waves (ms)",
           ylabel="change of the gap per lap (ms)", ylim=(-1.2, 2.5))
    ax.legend(fontsize=8)
    ax = axs[1][0]
    xs = np.arange(0, 121, 2)
    m = np.array([T.push(grid, f(x)[1], lap)[keep] for x in xs]).T
    ax.pcolormesh(xs, grid[keep], np.sign(m), cmap="PiYG", vmin=-2.6, vmax=2.6, shading="nearest", rasterized=True)
    rng = np.random.default_rng(0)
    for line in open(os.path.join(DATA, "third-delays.txt")):
        if line[0] != "#":
            x, _, v = line.split("|")
            v = [float(y) for y in v.replace(",", " ").split() if y[-1] != "w"]
            ax.scatter(float(x) + rng.uniform(-1.8, 1.8, len(v)), v, s=14, c="#111111", zorder=3)
    ax.set(title="Delaying the inhibition: the lock jumps, it doesn't slide", xlabel="extra delay of the inhibition (ms)",
           ylabel="gap (ms)")
    ax.text(.02, .03, "Model: green = gap grows, pink = gap shrinks,\nstable where green lies below pink.  Dots: gaps after 60 s.",
            transform=ax.transAxes, fontsize=8, bbox=dict(fc="white", ec="none", alpha=.85))
    ax = axs[1][1]
    for line in open(os.path.join(DATA, "third-sizes.txt")):
        if line[0] != "#":
            head, model, v = line.split("|")
            n, lp = (float(x) for x in head.split())
            v = [float(y) for part in v.split(",") for y in part.split(":")[1].split() if y[-1] != "w"]
            ax.scatter(n + rng.uniform(-.13, .13, len(v)), v, s=14, c="#111111", zorder=3)
            for y in model.split():
                ax.plot([n - .33, n + .33], [float(y)] * 2, c="#1b5fb0", lw=3)
            ax.plot([n - .33, n + .33], [lp / 2] * 2, c="#aaaaaa", ls=":")
    ax.plot([], [], c="#1b5fb0", lw=3, label="model: stable gaps")
    ax.scatter([], [], s=14, c="#111111", label="runs: gap after 90 s")
    ax.plot([], [], c="#aaaaaa", ls=":", label="half a lap")
    ax.set(title="Other ring sizes have other locks, sometimes several", xlabel="number of columns", ylabel="gap (ms)")
    ax.legend(fontsize=8, loc="upper left")
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "third.png"), dpi=120)
    plt.close(fig)



def waves_left(name):
    """{(columns, g, extra delay): [mean number left of 1, 2, ... waves]}"""
    out = {}
    for head, (v,) in rows(name):
        key = (int(head[0]), float(head[1]), int(head[2]) if len(head) == 4 else 0)
        out.setdefault(key, []).append(np.mean([float(x) for x in v]))
    return out


def capacity(left):
    """The largest number up to which every number of waves is kept (0.3 of a wave may be lost on average)."""
    k = 0
    while k < len(left) and left[k] >= k + 1 - .3:
        k += 1
    return k


def how_many():
    """The number of waves that fit: how_many.py against the runs."""
    runs = {**waves_left("third-count"), **waves_left("how-many-runs")}
    model = {**waves_left("how-many-model"), **waves_left("how-many-fresh")}
    fading, fresh = waves_left("how-many-fading"), waves_left("how-many-fresh")
    fig = plt.figure(figsize=(16, 9.5))
    gs = fig.add_gridspec(2, 4, height_ratios=[1, 1], hspace=.45)
    ax = fig.add_subplot(gs[0, :])
    keys = list(runs)
    for i, k in enumerate(keys):
        ax.bar(i, capacity(runs[k]), width=.7, color="#d9dce1")
        ax.plot([i - .35, i + .35], [capacity(model[k])] * 2, c="#1b5fb0", lw=4, solid_capstyle="butt")
    ax.axvline(len(keys) - len(fresh) - .5, c="#777777", ls=":")
    ax.text(len(keys) - len(fresh) - .4, 6.35, "predicted before the runs", fontsize=9, color="#555555")
    ax.set_xticks(range(len(keys)), [f"{n} col\n{g:g} mV" + (f"\n+{x} ms" if x else "") for n, g, x in keys], fontsize=8)
    ax.bar(0, 0, color="#d9dce1", label="runs")
    ax.plot([], [], c="#1b5fb0", lw=4, label="model (nothing fitted)")
    ax.set(title="The ring's capacity: the largest number of waves it keeps as given", ylabel="waves", ylim=(0, 7),
           xlim=(-.6, len(keys) - .4))
    ax.legend(fontsize=9, loc="upper center")
    for i, (k, title) in enumerate([((5, 1.0, 0), "5 columns"), ((5, 1.0, 60), "5 columns, inhibition 60 ms later"),
                                    ((6, 1.0, 0), "6 columns"), ((8, 1.0, 0), "8 columns")]):
        ax = fig.add_subplot(gs[1, i])
        x = np.arange(1, len(runs[k]) + 1)
        ax.plot([0, 6], [0, 6], c="#cccccc", lw=1)
        ax.plot(x, runs[k], "o-", c="#111111", ms=5, label="runs")
        ax.plot(x, model[k], "-", c="#1b5fb0", lw=2, label="model")
        ax.plot(x, fading[k], "--", c="#e07b25", lw=2, label="model, dying waves inhibit less")
        ax.set(title=title, xlabel="waves started", ylim=(-.2, 6), xlim=(0, len(x) + .5))
        if i == 0:
            ax.set_ylabel("waves left after 100 s")
            ax.legend(fontsize=8, loc="upper right")
    fig.savefig(os.path.join(FIG, "how_many.png"), dpi=120, bbox_inches="tight")
    plt.close(fig)


if __name__ == "__main__":
    for name in sys.argv[1:] or ["spacing", "states", "phase", "third", "how_many"]:
        {"spacing": spacing, "states": states, "phase": phase, "third": third, "how_many": how_many}[name]()
