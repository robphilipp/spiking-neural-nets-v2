"""The figures of docs/notes.md: python3 plots.py states|border|kick WORKDIR (after studies.py, with the same WORKDIR)."""
import os
import re
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

import sheet as S
import studies

DOCS = os.path.join(S.HERE, "..", "docs")
plt.rcParams.update({"font.size": 9, "axes.titlesize": 10, "axes.spines.top": False, "axes.spines.right": False})


def states(work):
    fig, ax = plt.subplots(3, 7, figsize=(14, 7), width_ratios=[4.2] + [1.25] * 6, layout="constrained")
    for r, (name, ee) in enumerate(studies.STATES):
        d = np.load(os.path.join(work, f"state-{name}.npz"))
        t, who, xy = d["t"], d["who"].astype(int), dict(x=d["x"], y=d["y"])
        k = who < S.N_EXC
        t, who = t[k], who[k]
        a = ax[r, 0]
        m = (t >= 5) & (t < 6)
        a.scatter(t[m] - 5, xy["x"][who[m]] / 1000, s=.8, c="k", lw=0)
        a.set(xlim=(0, 1), ylim=(0, 2), ylabel="place across the sheet (mm)")
        a.set_title(f"{name}: excitation {ee} mV", loc="left")
        # A typical event: for waves, one that crosses much of the sheet in one direction.
        e = studies.events(d["t"], d["who"].astype(int), xy, 1, 16)
        score = e[:, 1] * np.nan_to_num(e[:, 3]) if name != "irregular" else -np.abs(e[:, 1] - np.median(e[:, 1]))
        at = e[np.argmax(score), 0]
        for i in range(6):
            b, lo = ax[r, i + 1], at - .015 + i * .005
            q = who[(t >= lo) & (t < lo + .005)]
            b.scatter(xy["x"][q] / 1000, xy["y"][q] / 1000, s=3, c="#1f5fb4", lw=0)
            b.set(xlim=(0, 2), ylim=(0, 2), xticks=[], yticks=[], aspect="equal")
            b.spines[["top", "right"]].set_visible(True)
            b.set_title(f"{i * 5}-{i * 5 + 5} ms", fontsize=8)
    ax[2, 0].set_xlabel("seconds")
    fig.suptitle("Left: every spike of the excitatory cells in one second. Right: the sheet from above during one peak, 5 ms per picture")
    fig.savefig(os.path.join(DOCS, "figures", "states.png"), dpi=140)


def rows(part):
    for line in open(os.path.join(DOCS, "data", part + ".txt")):
        if "| E" in line or "s E" in line:
            g = lambda p: float(re.search(p, line)[1])
            yield line, dict(exc=g(r"E +([\d.]+)"), lv=g(r"LV ([\d.nan]+)"), near=g(r"corr (\S+)"))


def border(work):
    fig, ax = plt.subplots(1, 3, figsize=(14, 3.8), layout="constrained")
    b = [(float(l.split()[0]), float(l.split()[1]), m) for l, m in rows("border")]
    for ie, c in ((2.5, "#e07b1f"), (5, "#1f5fb4"), (10, "#111111")):
        x = sorted([(e, m) for e, i, m in b if i == ie], key=lambda v: v[0])
        for a, key in ((ax[0], "exc"), (ax[1], "near")):
            a.plot([e for e, _ in x], [m[key] for _, m in x], "-o", c=c, label=f"{ie:g} mV")
    ax[0].set(xlabel="excitation between excitatory cells (mV)", ylabel="Hz", title="Rate of the excitatory cells", ylim=(0, None))
    ax[1].set(xlabel="excitation between excitatory cells (mV)", ylabel="correlation", title="How much nearby cells fire together")
    ax[0].legend(title="inhibition", frameon=False)
    by = {}
    for l, m in rows("learn"):
        by.setdefault(l.split("|")[0], []).append(m["exc"])
    for (k, v), c in zip(by.items(), ("#e07b1f", "#2ca05a", "#1f5fb4", "#111111")):
        ax[2].plot(np.arange(5, 5 + 10 * len(v), 10), v, "-o", c=c, label=" ".join(k.split()[:-2]))
    ax[2].axhline(4, c="#999", lw=1, ls=":")
    ax[2].set(xlabel="seconds", ylabel="Hz", title="Badly set sheets with both rules on (dotted: target)", ylim=(0, None))
    ax[2].legend(title="starts with", frameon=False, loc="center left", bbox_to_anchor=(1, .5))
    fig.savefig(os.path.join(DOCS, "figures", "border.png"), dpi=140)


def kick(work):
    """Rates that differ, the answer to a kick, and what learning does to the differences."""
    fig, ax = plt.subplots(2, 3, figsize=(14, 7.4), layout="constrained")
    for spread, c in ((0, "#999999"), (3, "#1f5fb4")):
        d = np.load(os.path.join(work, f"het-0.9-{spread}.npz"))
        n = np.bincount(d["who"][d["t"] >= 1], minlength=S.N_EXC)[:S.N_EXC] / 8
        ax[0, 0].hist(n[n > 0], np.geomspace(.1, 60, 28), histtype="stepfilled", alpha=.6, color=c,
                      label="all cells alike" if not spread else "thresholds differ (SD 3 mV)")
    ax[0, 0].set(xscale="log", xlabel="rate of a cell (Hz, log scale)", ylabel="cells", title="Rates of the excitatory cells (waves)")
    ax[0, 0].legend(frameon=False)
    cells, far = studies.spot(work)
    edges = np.arange(-40, 101, 2)
    for a, (state, ee) in zip((ax[0, 1], ax[0, 2], ax[1, 0]), studies.STATES):
        t, who, _ = studies.kicked(work, state, ee, cells)
        m = (who < S.N_EXC)
        tt, dist = t[m] * 1000, far[who[m]]
        for (lo, hi), c in zip(studies.RINGS[1:], ("#111111", "#1f5fb4", "#2ca05a", "#e07b1f")):
            k = (dist >= lo) & (dist < hi)
            h = sum(np.histogram(tt[k], q + edges)[0] for q in studies.KICKS) / len(studies.KICKS)
            h = h / ((far[:S.N_EXC] >= lo) & (far[:S.N_EXC] < hi)).sum() / .002
            a.plot(edges[:-1] + 1, h, c=c, lw=1.3, label=f"{lo / 1000:g}-{hi / 1000:g} mm")
        a.axvline(0, c="#999", lw=1, ls=":")
        a.set(xlabel="ms after the kick", ylabel="Hz", title=f"Around the kicked cells: {state}", ylim=(0, None))
    ax[0, 1].legend(title="distance", frameon=False)
    for (state, ee), c in zip(studies.STATES[:2], ("#e07b1f", "#1f5fb4")):
        t, who, _ = studies.kicked(work, state, ee, cells)
        before, fired = studies.answers(t, who, far)
        ax[1, 1].scatter(before, fired, s=16, c=c, label=state)
    ax[1, 1].set(xlabel="firing within 0.5 mm in the 30 ms before (Hz)", ylabel="spikes per kicked cell within 4 ms",
                 title="The answer depends on what came before", ylim=(-.03, None))
    ax[1, 1].legend(frameon=False)
    by = {}
    for line in open(os.path.join(DOCS, "data", "level.txt")):
        if line[0] != "#":
            v = line.split("|")
            by.setdefault(v[0].strip(), []).append(float(v[-1].split()[0]))
    for (rule, v), c in zip(by.items(), ("#1f5fb4", "#2ca05a", "#111111")):
        ax[1, 2].plot(np.arange(5, 5 + 10 * len(v), 10), v, "-o", c=c, label={"inhibition": "inhibition learns", "scaling": "excitation is scaled"}.get(rule, rule))
    ax[1, 2].set(xlabel="seconds", ylabel="SD of ln(rate)", title="How much the rates differ while the sheet learns", ylim=(0, None))
    ax[1, 2].legend(frameon=False)
    fig.savefig(os.path.join(DOCS, "figures", "kick.png"), dpi=140)


if __name__ == "__main__":
    {"states": states, "border": border, "kick": kick}[sys.argv[1]](sys.argv[2])
