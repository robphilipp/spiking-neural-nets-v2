"""Draws docs/figures from docs/data: dial.png, noise.png, phase.png, rescue.png, scaling.png.

  python3 code/plots.py [dial|noise|phase|rescue|scaling ...]
"""
import os
import sys
from collections import defaultdict

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib.patches import Patch, Rectangle  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
DATA, FIG = os.path.join(HERE, "..", "docs", "data"), os.path.join(HERE, "..", "docs", "figures")
LOOK = {("None", "0"): ("#333333", "no inhibition"), ("None", "0.5"): ("#e07b25", "fixed at 0.5 mV"),
        ("None", "1"): ("#c8452d", "fixed at 1 mV"), ("13", "0.5"): ("#1b5fb0", "learning, target 13 Hz"),
        ("18", "0.5"): ("#6fb1f5", "learning, target 18 Hz")}


def rows(name):
    for line in open(os.path.join(DATA, name + ".txt")):
        if line[0] != "#":
            head, *v = line.split("|")
            yield head.split(), [np.array([float(y) for y in x.split()]) for x in v]


def save(fig, name):
    fig.savefig(os.path.join(FIG, name + ".png"), dpi=120, bbox_inches="tight")
    plt.close(fig)


def dial():
    """The balance points, and the number of waves for each target."""
    fig, (ax, bx, cx) = plt.subplots(1, 3, figsize=(17, 5))
    for wiring, c in (("lateral", "#1b5fb0"), ("local", "#2e9e5b")):
        v = [(int(h[1]), x[0][0], x[1][0]) for h, x in rows("drift") if h[0] == wiring]
        k, model, run = zip(*v)
        ax.plot(k, model, "-", c=c, lw=2, label=f"{wiring}: from one wave's wake")
        ax.plot(k, run, "o", c=c, ms=7, label=f"{wiring}: runs")
    ax.set(title="Where inhibition stops changing", xlabel="waves in the ring", ylabel="target rate at the balance (Hz)",
           xticks=[1, 2, 3, 4], ylim=(0, 27))
    ax.legend(fontsize=9)
    ends = defaultdict(list)
    for h, (k, w) in rows("dial"):
        ends[h[1], float(h[0])].append((k[6:].mean(), w[-1]))
    lateral = [x[1][0] for h, x in rows("drift") if h[0] == "lateral"]
    for start, c, m in (("1", "#111111", "o"), ("7", "#e07b25", "s")):
        x = sorted(t for s, t in ends if s == start)
        for a, i in ((bx, 0), (cx, 1)):
            y = np.array([[v[i] for v in ends[start, t]] for t in x])
            a.plot(x, y.mean(1), "-", marker=m, c=c, ms=5, label=f"started with {start} wave{'s' * (start != '1')}")
            a.vlines(x, y.min(1), y.max(1), color=c, lw=1)
    for a in (bx, cx):
        a.set(xscale="log", xlabel="target rate (Hz)", xticks=[4, 6, 8, 10, 14, 18, 27, 50])
        a.set_xticklabels([4, 6, 8, 10, 14, 18, 27, 50])
        a.minorticks_off()
        for y in lateral:
            a.axvline(y, c="#bbbbbb", ls=":", lw=1, zorder=0)
    bx.set(title="With noise, the target sets the number of waves", ylabel="waves, mean of 300-600 s")
    cx.set(title="The inhibition that the ring finds", ylabel="mean inhibitory weight at 600 s (mV)")
    bx.legend(fontsize=9)
    bx.text(lateral[0], 7.1, " balance points\n of 1, 2, 3, 4 waves", fontsize=8, color="#777777", va="top", ha="right")
    save(fig, "dial")


def noise():
    """More noise: the number of waves at the end, and a step in time."""
    fig = plt.figure(figsize=(17, 6))
    gs = fig.add_gridspec(2, 2, width_ratios=[1, 1.7], wspace=.15)
    ax, bx, cx = fig.add_subplot(gs[:, 0]), fig.add_subplot(gs[0, 1]), fig.add_subplot(gs[1, 1])
    g = defaultdict(list)
    for h, (k, w) in rows("noise"):
        g[h[0], h[1], int(h[2])].append(k[6:].mean())
    for key in [("None", "0.5"), ("None", "1"), ("18", "0.5"), ("13", "0.5")]:
        x = sorted(n for a, b, n in g if (a, b) == key)
        y = np.array([g[(*key, n)] for n in x])
        ax.plot(x, y.mean(1), "o-", c=LOOK[key][0], label=LOOK[key][1], lw=2, ms=5)
        ax.vlines(x, y.min(1), y.max(1), color=LOOK[key][0], lw=1)
    ax.set(title="Steady noise", xlabel="noise events per second and neuron", ylabel="waves, mean of 300-600 s", ylim=(0, 7.5))
    ax.legend(fontsize=9)
    g = defaultdict(list)
    for h, v in rows("steps"):
        g[h[0], h[1]].append(v)
    t = np.arange(len(v[0])) * 10 + 5
    for key, v in g.items():
        for a, i in ((bx, 0), (cx, 1)):
            y = np.array([x[i] for x in v])
            if i == 0 or key[0] != "None":
                a.fill_between(t, y.min(0), y.max(0), color=LOOK[key][0], alpha=.15, lw=0)
            a.plot(t + 5 * i, y.mean(0), c=LOOK[key][0], lw=2, label=LOOK[key][1])
    for a in (bx, cx):
        a.axvspan(200, 400, color="#dddddd", alpha=.45, zorder=0, lw=0)
        a.set_xlim(0, 600)
    bx.set(title="The noise triples from 200 to 400 s (mean and range of 6 seeds)", ylabel="waves", ylim=(0, 8.4))
    cx.set(xlabel="seconds", ylabel="inhibitory weight (mV)", ylim=(0, 3.6))
    save(fig, "noise")


def phase():
    """Coupling against jitter: each ring's state."""
    cells = {}
    for h, (k, w) in rows("phase"):
        cells[h[0], h[1], float(h[2]), float(h[3])] = np.sort(k)
    keys = [("None", "0"), ("None", "0.5"), ("None", "1"), ("13", "0.5")]
    cs, sizes = sorted({k[2] for k in cells}), sorted({k[3] for k in cells})
    color = [(.3, "#e8eaee", "silent"), (1.3, "#6fb1f5", "one wave"), (4.5, "#1b5fb0", "fires as much as 2-4 waves"), (99, "#c8452d", "fires without pause")]
    fig, axs = plt.subplots(1, 4, figsize=(17, 4.2), sharey=True)
    for ax, key in zip(axs, keys):
        for i, c in enumerate(cs):
            for j, s in enumerate(sizes):
                for n, x in enumerate(cells[(*key, c, s)]):
                    ax.add_patch(Rectangle((i + (n % 3) * .3 + .05, j + (n // 3) * .45 + .05), .3, .45, lw=0,
                                           fc=next(f for lim, f, _ in color if x < lim)))
        ax.set(xlim=(0, len(cs)), ylim=(0, len(sizes)), xlabel="excitatory weight (mV)",
               title="Inhibition: " + LOOK[key][1] if key[1] != "0" else "No inhibition")
        ax.set_xticks(np.arange(len(cs)) + .5, [f"{c:g}" for c in cs])
        ax.set_yticks(np.arange(len(sizes)) + .5, [f"{s:g}" for s in sizes])
    axs[0].set_ylabel("jitter (± degrees and mm)")
    fig.legend(handles=[Patch(fc=f, label=n) for _, f, n in color], loc="lower center", ncol=4, bbox_to_anchor=(.5, -.09), frameon=False)
    save(fig, "phase")


RULES = {"fixed": ("#e07b25", "nothing (inhibition 0.5 mV)"), "istdp": ("#1b5fb0", "inhibition"), "scaling": ("#2e9e5b", "scaling"),
         "both": ("#111111", "inhibition and scaling")}


def rescue():
    """Initial coupling against jitter for each set of rules, with noise."""
    color = [(.3, "#e8eaee", "silent"), (1.5, "#6fb1f5", "0.3-1.5 waves"), (2.5, "#1b5fb0", "1.5-2.5 waves"),
             (4.5, "#9a7fd1", "2.5-4.5 waves"), (99, "#c8452d", "more: runaway")]
    cells = {tuple(h): v[0] for h, v in rows("rescue")}
    cs, sizes = ("1", "2", "2.5", "3", "4"), ("0", "5", "10", "15", "20")
    fig, axs = plt.subplots(1, 4, figsize=(17, 4.2), sharey=True)
    for ax, rule in zip(axs, RULES):
        for i, c in enumerate(cs):
            for j, a in enumerate(sizes):
                for n, x in enumerate(np.sort(cells[rule, c, a])):
                    ax.add_patch(Rectangle((i + (n % 3) * .3 + .05, j + (n // 3) * .45 + .05), .3, .45, lw=0,
                                           fc=next(f for lim, f, _ in color if x < lim)))
        ax.set(xlim=(0, 5), ylim=(0, 5), xlabel="excitatory weight at the start (mV)", title="What adapts: " + RULES[rule][1])
        ax.set_xticks(np.arange(5) + .5, cs)
        ax.set_yticks(np.arange(5) + .5, sizes)
    axs[0].set_ylabel("jitter (± degrees and mm)")
    fig.legend(handles=[Patch(fc=f, label=n) for _, f, n in color], loc="lower center", ncol=5, bbox_to_anchor=(.5, -.09), frameon=False)
    save(fig, "rescue")


def scaling():
    """Targets that agree or not, the noise step, and rings whose excitatory synapses learn by spike timing."""
    fig, axs = plt.subplots(2, 2, figsize=(16, 10), gridspec_kw=dict(hspace=.3))
    (ax, bx), (cx, dx) = axs
    g = defaultdict(list)
    for h, (k, i, e) in rows("agree"):
        g[h[0]].append((float(h[1]), k.mean(), i.mean()))
    names = {"None": ("#e07b25", "fixed inhibition"), "10": ("#0b2e5c", "inhibition learns, target 10 Hz"),
             "13": ("#1b5fb0", "target 13 Hz"), "18": ("#6fb1f5", "target 18 Hz")}
    ax.plot([0, 17], [0, 17 / 4.05], c="#bbbbbb", lw=1, ls=":", label="target reached")
    for key, v in g.items():
        x, k, i = np.array(v).T
        ax.plot(x, k, "o-", c=names[key][0], label=names[key][1], ms=6)
        bx.plot(x, i, "o-", c=names[key][0], label=names[key][1], ms=6)
    ax.set(title="Scaling sets the number of waves, whatever inhibition does", xlabel="target of scaling (Hz)", ylabel="waves",
           xlim=(3, 17), ylim=(0, 4.5))
    bx.set(title="Inhibition settles only where the targets are compatible", xlabel="target of scaling (Hz)",
           ylabel="inhibitory weight after 25 minutes (mV)", ylim=(-.1, 3.5))
    ax.legend(fontsize=9)
    bx.legend(fontsize=9)
    g = defaultdict(list)
    for h, (k, _) in rows("scaled-steps"):
        g[h[0]].append(k)
    for rule, v in g.items():
        cx.plot(np.arange(len(v[0])) * 10 + 5, np.mean(v, 0), c=RULES[rule][0], lw=2, label=RULES[rule][1])
    cx.axvspan(200, 400, color="#dddddd", alpha=.45, zorder=0, lw=0)
    cx.set(title="The noise triples from 200 to 400 s (mean of 6 seeds)", xlabel="seconds", ylabel="waves", xlim=(0, 600), ylim=(0, 7.6))
    cx.legend(fontsize=9, title="what adapts", loc="center right", bbox_to_anchor=(1, .66))
    g = defaultdict(list)
    for h, (k, _, _) in rows("freed"):
        g[h[0]].append((h[1], h[2], k))
    for n, rule in enumerate(RULES):
        for m, (c, a, k) in enumerate(g[rule]):
            dx.plot(n - .35 + m * .085 + np.linspace(-.02, .02, len(k)), k, "o", ms=5, c=RULES[rule][0], alpha=.75, mew=0)
    dx.axhspan(1.5, 4, color="#dff0e4", zorder=0, lw=0)
    dx.set(title="Excitation also learns by spike timing: only both rules together work", ylabel="waves", ylim=(-.3, 9.8))
    dx.set_xticks(range(4), ["nothing else", "inhibition", "scaling", "inhibition\nand scaling"])
    dx.set_xlabel("what else adapts (9 kinds of ring each, from regular and weak to irregular and strong)")
    save(fig, "scaling")


if __name__ == "__main__":
    os.makedirs(FIG, exist_ok=True)
    for name in sys.argv[1:] or ["dial", "noise", "phase", "rescue", "scaling"]:
        {"dial": dial, "noise": noise, "phase": phase, "rescue": rescue, "scaling": scaling}[name]()
