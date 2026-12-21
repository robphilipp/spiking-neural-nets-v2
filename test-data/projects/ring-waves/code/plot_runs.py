"""The ring-waves figure: python3 code/plot_runs.py OUT.png SWITCH_RUN COLLIDE_RUN HOLD_RUN

Top: the pattern code/waves.py decodes in each 250 ms of each run, as labelled strips. Below: 300 ms close-ups of
the rasters (every excitatory cell, group 0 at the bottom), four patterns from the switch run and four transitions
from the collide and hold runs, with the inputs marked. Needs pyarrow, numpy and matplotlib.
"""
import os
import re
import sys

import matplotlib
import numpy as np

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402

sys.path.insert(0, os.path.dirname(__file__))
import make_network as mn  # noqa: E402
from waves import decode, group_of, load  # noqa: E402

INK, MUTED, GRID = "#191919", "#666666", "#d9d9d9"
CW, CCW = "#257de0", "#f47230"   # categorical slots 1 and 2
FILL = {"cw": CW, "ccw": CCW, "-": "#f2f2f2", "?": "#bfbfbf"}


def raster(run):
    ids, names, t, n = load(run)
    g = group_of(ids, names)
    cell = np.full(ids.max() + 1, -1)
    for i, name in zip(ids, names):
        m = re.match(r"^g(\d+)-(\d+)$", name)
        if m:
            cell[i] = int(m.group(1)) * mn.SIZE + int(m.group(2))
    keep = cell[n] >= 0
    return t[keep], cell[n][keep]


def strip(ax, run, title, end_ms, last):
    rows, _ = decode(run, 250)
    for lo, _, _, _, _, pat in rows:
        if lo >= end_ms:
            break
        key = "ccw" if pat.startswith("ccw") else "cw" if pat.startswith("cw") else pat
        ax.axvspan(lo / 1000, (lo + 250) / 1000, color=FILL[key], lw=0)
    last_end = rows[-1][0] + 250 if rows else 0
    if last_end < end_ms:   # the recording ends at the last spike: the rest is quiet
        ax.axvspan(last_end / 1000, end_ms / 1000, color=FILL["-"], lw=0)
    # one label per run of equal patterns
    i = 0
    while i < len(rows) and rows[i][0] < end_ms:
        j = i
        while j + 1 < len(rows) and rows[j + 1][5] == rows[i][5] and rows[j + 1][0] < end_ms:
            j += 1
        pat = rows[i][5]
        if pat not in ("?",) and (j - i + 1) >= 3:
            label = "quiet" if pat == "-" else pat.replace("1", "")
            colour = INK if pat in ("-",) else "white"
            ax.text((rows[i][0] + rows[j][0] + 250) / 2000, 0.5, label, ha="center", va="center", fontsize=8,
                    color=colour, fontweight="bold")
        i = j + 1
    ax.set_xlim(0, 9.5)
    ax.set_yticks([])
    if last:
        ax.set_xlabel("time (s); grey: a transition or no clear pattern", fontsize=8, color=MUTED)
    else:
        ax.set_xticks([])
    ax.set_ylabel(title, rotation=0, ha="right", va="center", fontsize=9, color=INK)
    for s in ax.spines.values():
        s.set_visible(False)
    ax.tick_params(axis="x", colors=MUTED, labelsize=8)


def zoom(ax, data, t0, title, marks=()):
    t, c = data
    sel = (t >= t0) & (t < t0 + 300)
    ax.scatter(t[sel] - t0, c[sel], s=1.5, c=INK, marker="|", linewidths=0.5)
    for tm, label in marks:
        ax.axvline(tm - t0, color=CCW, lw=1, ls="--")
        ax.text(tm - t0 + 4, mn.N * mn.SIZE - 4, label, fontsize=7, color=INK, va="top",
                bbox=dict(facecolor="white", edgecolor="none", pad=1))
    ax.set_xlim(0, 300)
    ax.set_ylim(-2, mn.N * mn.SIZE + 2)
    ax.set_yticks([g * mn.SIZE + mn.SIZE / 2 for g in range(0, mn.N, 3)], [f"g{g}" for g in range(0, mn.N, 3)])
    ax.set_title(title, fontsize=9, color=INK, loc="left", pad=4)
    ax.tick_params(colors=MUTED, labelsize=7)
    for s in ("top", "right"):
        ax.spines[s].set_visible(False)
    for s in ("left", "bottom"):
        ax.spines[s].set_color(GRID)
    ax.set_xlabel(f"ms from {t0 / 1000:g} s", fontsize=7, color=MUTED)


def main():
    out, sw, co, ho = sys.argv[1:5]
    fig = plt.figure(figsize=(12, 8.2))
    outer = fig.add_gridspec(2, 1, height_ratios=[0.75, 2], hspace=0.22)
    top = outer[0].subgridspec(3, 1, hspace=0.15)
    gs = outer[1].subgridspec(2, 4, hspace=0.5, wspace=0.28)
    for row, (run, name, end) in enumerate([(sw, "switch", 9500), (co, "collide", 7000), (ho, "hold", 8000)]):
        strip(fig.add_subplot(top[row]), run, name, end, row == 2)
    s, c, h = raster(sw), raster(co), raster(ho)
    for k, (t0, title) in enumerate([(1000, "switch: cw"), (3000, "switch: ccw"), (5000, "switch: cw2"),
                                     (7000, "switch: ccw2")]):
        zoom(fig.add_subplot(gs[0, k]), s, t0, title)
    t1, t2 = mn.when(500, 0, 2000), mn.when(3000, 0, 4500)
    tk = mn.when(1500, 0, 3000)
    zoom(fig.add_subplot(gs[1, 0]), c, t1 - 100, "collide: cw meets ccw, both die", [(t1, f"ccw from g{mn.N // 2}")])
    zoom(fig.add_subplot(gs[1, 1]), c, t2 - 100, "collide: cw2 to cw", [(t2, f"ccw from g{mn.N // 4}")])
    zoom(fig.add_subplot(gs[1, 2]), h, tk - 100, "hold: kick ahead, cw jumps on", [(tk, f"kick g{mn.N // 2}")])
    zoom(fig.add_subplot(gs[1, 3]), h, 400, "hold: kick on the quiet ring", [(500, "kick g0")])
    fig.savefig(out, dpi=150, bbox_inches="tight")


if __name__ == "__main__":
    main()
