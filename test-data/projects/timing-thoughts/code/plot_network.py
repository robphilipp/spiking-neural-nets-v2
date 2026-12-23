"""Draws the network: docs/figures/network.png.

  python3 code/plot_network.py [OUT_DIR]

Left: all three thoughts' hop links on the 12 groups, with the inhibitory pool in the middle. Then one panel per
thought: its cycle (solid arrows, one hop each) and its skip links (dashed, two hops).
"""
import math
import os
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
from matplotlib.patches import Circle, FancyArrowPatch  # noqa: E402

os.environ.setdefault("PYTHONDONTWRITEBYTECODE", "1")
sys.path.insert(0, os.path.dirname(__file__))
import make_network as mn  # noqa: E402

COLORS = ["#257de0", "#f47230", "#00b894"]
R, NODE = 1.0, 0.11
POS = {g: (R * math.sin(2 * math.pi * g / mn.N), R * math.cos(2 * math.pi * g / mn.N)) for g in range(mn.N)}


def arrow(ax, a, b, color, dashed=False, rad=0.0, lw=1.6, alpha=1.0):
    ax.add_patch(FancyArrowPatch(POS[a], POS[b], connectionstyle=f"arc3,rad={rad}", arrowstyle="-|>", mutation_scale=11,
                                 shrinkA=13, shrinkB=13, color=color, lw=lw, alpha=alpha,
                                 linestyle=(0, (3, 2)) if dashed else "-"))


def nodes(ax):
    for g, (x, y) in POS.items():
        ax.add_patch(Circle((x, y), NODE, facecolor="white", edgecolor="#333333", lw=1.2, zorder=3))
        ax.text(x, y, f"g{g}", ha="center", va="center", fontsize=8, zorder=4)
    ax.set_xlim(-1.35, 1.35); ax.set_ylim(-1.35, 1.35); ax.set_aspect("equal"); ax.axis("off")


def main(out):
    fig, axes = plt.subplots(1, mn.K + 1, figsize=(4.2 * (mn.K + 1), 4.8))
    ax = axes[0]
    for k, o in enumerate(mn.ORDERS):
        for i in range(mn.N):
            arrow(ax, o[i - 1], o[i], COLORS[k], rad=0.15 * (k - 1), lw=1.2, alpha=0.8)
    ax.add_patch(Circle((0, 0), 0.22, facecolor="#dddddd", edgecolor="#666666", zorder=3))
    ax.text(0, 0, f"inh\n({mn.INH_SIZE})", ha="center", va="center", fontsize=8, zorder=4)
    ax.text(0, -1.3, f"{mn.N} groups x {mn.SIZE} cells; every group <-> inh (the veto)", ha="center", fontsize=8)
    nodes(ax)
    ax.set_title("All thoughts (one hop links)", fontsize=10)
    for k, o in enumerate(mn.ORDERS):
        ax = axes[k + 1]
        for i in range(mn.N):
            arrow(ax, o[i - 2], o[i], COLORS[k], dashed=True, rad=0.25, lw=1.0, alpha=0.55)
            arrow(ax, o[i - 1], o[i], COLORS[k], lw=1.8)
        nodes(ax)
        ax.set_title(f"t{k}: " + " ".join(str(g) for g in o), fontsize=10, color=COLORS[k])
    axes[1].text(0, -1.3, f"solid: hop ({mn.HOP_MS:g} ms)   dashed: skip ({2 * mn.HOP_MS + mn.SKIP_EXTRA_MS:g} ms)\n"
                 "a group fires only when both arrive together", ha="center", fontsize=8)
    fig.suptitle("Timing thoughts: the same 12 groups, three orders", fontsize=12)
    fig.tight_layout()
    fig.savefig(os.path.join(out, "network.png"), dpi=130)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", "docs", "figures"))
