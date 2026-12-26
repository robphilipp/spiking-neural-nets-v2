"""Figures for docs/notes.md.

  python3 code/plot_runs.py LAUNCH_RUN WANDER_RUN OUT_DIR

orders.png: one cycle of each thought from the launch run (raster by group, volleys in order) above each thought's
rate per group over its whole run (the same flat profile). wander.png: the decoded thought over a wander run.
"""
import os
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402

os.environ.setdefault("PYTHONDONTWRITEBYTECODE", "1")
sys.path.insert(0, os.path.dirname(__file__))
import make_network as mn  # noqa: E402
import thoughts as th      # noqa: E402

COLORS = ["#257de0", "#f47230", "#00b894"]


def orders(run, out):
    names, t, n = th.load(run)
    group = {i: int(nm.split("-")[0][1:]) for i, nm in names.items() if nm.startswith("g")}
    row = {i: group[i] * mn.SIZE + int(nm.split("-")[1]) for i, nm in names.items() if i in group}
    vs = th.volleys(run)
    fig, ax = plt.subplots(2, mn.K, figsize=(4 * mn.K, 6), gridspec_kw={"height_ratios": [3, 1.2]})
    for k in range(mn.K):
        o = mn.ORDERS[k]
        a0 = 1000 + 2000 * k
        start = next(tv for tv, g in vs if tv > a0 and g == o[0]) - 3
        m = (t >= start) & (t < start + 115)
        keep = [i for i in range(m.sum()) if int(n[m][i]) in row]
        x = t[m][keep] - start
        y = [row[int(i)] / mn.SIZE for i in n[m][keep]]
        a = ax[0, k]
        a.scatter(x, y, s=2, c=COLORS[k])
        cyc = [(tv - start, g) for tv, g in vs if start <= tv < start + 115]
        a.plot([c[0] for c in cyc], [c[1] + 0.5 for c in cyc], color=COLORS[k], lw=0.8, alpha=0.5)
        a.set_title(f"t{k}: " + " ".join(str(g) for g in o), fontsize=9)
        a.set_xlabel("ms (one cycle)")
        a.set_yticks(np.arange(mn.N) + 0.5, [f"g{g}" for g in range(mn.N)], fontsize=7)
        a.set_ylim(0, mn.N)
        m2 = (t >= a0) & (t < a0 + 1000)
        r = np.zeros(mn.N)
        for i in n[m2]:
            if int(i) in group:
                r[group[int(i)]] += 1
        ax[1, k].bar(range(mn.N), r / mn.SIZE, color=COLORS[k])
        ax[1, k].set_xticks(range(mn.N), [str(g) for g in range(mn.N)], fontsize=7)
        ax[1, k].set_ylim(0, 12)
        ax[1, k].set_xlabel("group")
        if k == 0:
            a.set_ylabel("cell (by group)")
            ax[1, k].set_ylabel("Hz per cell (1 s)")
    fig.suptitle("Same cells, same rates, different order: the thought is in the timing", fontsize=11)
    fig.tight_layout()
    fig.savefig(os.path.join(out, "orders.png"), dpi=110)


def wander(run, out):
    vs = th.volleys(run)
    lab = th.label_pairs(vs)
    sg = th.segments(vs, lab)
    fig, ax = plt.subplots(figsize=(12, 2.2))
    for a, b, k in sg:
        ax.barh(k, (b - a) / 1000, left=a / 1000, color=COLORS[k], height=0.7)
    ax.set_yticks(range(mn.K), [f"t{k}" for k in range(mn.K)])
    ax.set_xlabel("s")
    ax.set_xlim(0, max(v[0] for v in vs) / 1000 if vs else 1)
    ax.set_title("wander: the thought decoded from pairs of volleys (gaps: no thought named)", fontsize=10)
    fig.tight_layout()
    fig.savefig(os.path.join(out, "wander.png"), dpi=110)


if __name__ == "__main__":
    orders(sys.argv[1], sys.argv[3])
    wander(sys.argv[2], sys.argv[3])
