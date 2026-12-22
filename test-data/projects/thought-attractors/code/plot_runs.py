"""Figures for docs/notes.md, from the runs that code/measure.py measured.

  python3 code/plot_runs.py RUNS_DIR [FIGURES_DIR]
"""
import json
import os
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
from matplotlib.colors import LinearSegmentedColormap  # noqa: E402

sys.path.insert(0, os.path.dirname(__file__))
from states import decode, load  # noqa: E402
from measure import CUES, K  # noqa: E402

RUNS = sys.argv[1]
FIG = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(__file__), "..", "docs", "figures")
COLORS = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"]
INK, MUTED, GRID = "#191919", "#666666", "#e6e6e6"
BLUES = LinearSegmentedColormap.from_list("blues", ["#ffffff", "#cfe2f8", "#7fb1ec", "#257de0", "#0d4a94"])
BIN = 50.0

plt.rcParams.update({
    "font.size": 9, "axes.edgecolor": MUTED, "axes.labelcolor": INK, "xtick.color": MUTED, "ytick.color": MUTED,
    "text.color": INK, "axes.spines.top": False, "axes.spines.right": False, "axes.titlesize": 10,
    "axes.titleweight": "bold", "axes.titlelocation": "left", "figure.dpi": 100, "savefig.dpi": 200,
})


def save(fig, name):
    fig.savefig(os.path.join(FIG, name), bbox_inches="tight", facecolor="white")
    plt.close(fig)
    print("wrote", name)


def cluster_rows(run, per=10):
    """Spike times and row numbers for the first `per` cells of each cluster (cluster 0 at the bottom)."""
    ids, names, t, n = load(run)
    row = np.full(ids.max() + 1, -1)
    for i, name in zip(ids, names):
        if name.startswith("c") and "-" in name:
            k, j = name[1:].split("-")
            if int(j) < per:
                row[i] = int(k) * per + int(j)
    r = row[n]
    return t[r >= 0] / 1000, r[r >= 0]


def state_strip(ax, st, t0=0.0, t1=None, label=None):
    """The decoded state as coloured blocks, one per run of the same cluster."""
    t1 = t1 or len(st) * BIN / 1000
    i = 0
    while i < len(st):
        j = i
        while j < len(st) and st[j] == st[i]:
            j += 1
        a, b = i * BIN / 1000, j * BIN / 1000
        if st[i] >= 0 and b > t0 and a < t1:
            ax.axvspan(max(a, t0), min(b, t1), color=COLORS[st[i]], lw=0)
            if b - a > 0.4 and t0 <= (a + b) / 2 <= t1:
                ax.text((max(a, t0) + min(b, t1)) / 2, 0.5, str(st[i]), ha="center", va="center", color="white",
                        fontsize=8, fontweight="bold", transform=ax.get_xaxis_transform())
        i = j
    ax.set_xlim(t0, t1)
    ax.set_yticks([])
    for s in ("left", "top", "right"):
        ax.spines[s].set_visible(False)
    if label:
        ax.set_ylabel(label, rotation=0, ha="right", va="center", fontsize=8)


def fig_wander():
    run = os.path.join(RUNS, "w-s1")
    st, dw, k, r = decode(run, BIN, "cluster")
    t, rows = cluster_rows(run)
    t0, t1 = 0, 30
    fig, (a1, a2, a3) = plt.subplots(3, 1, figsize=(9, 5.2), sharex=True,
                                     gridspec_kw=dict(height_ratios=[4, 1.6, 0.35], hspace=0.12))
    m = t < t1
    a1.scatter(t[m], rows[m], s=0.6, c=[COLORS[x // 10] for x in rows[m]], lw=0, rasterized=True)
    a1.set_yticks([5 + 10 * j for j in range(K)], [f"c{j}" for j in range(K)])
    a1.set_ylim(-1, 80)
    a1.tick_params(axis="y", length=0)
    a1.set_title("Spontaneous wandering: one cluster at a time holds, tires and lets go (seed 1, first 30 s)")
    a1.set_ylabel("10 cells per cluster")
    rr, _ = decode(run, BIN, "readout")[3], None
    tt = np.arange(rr.shape[0]) * BIN / 1000
    for j in range(K):
        a2.plot(tt[tt < t1], rr[tt < t1, j], color=COLORS[j], lw=0.9)
    a2.set_ylabel("readout\n(Hz per cell)")
    a2.grid(axis="y", color=GRID, lw=0.6)
    state_strip(a3, st, t0, t1, "thought")
    a3.set_xlabel("time (s)")
    save(fig, "wander.png")


def fig_dwells(res):
    fig, axes = plt.subplots(1, 2, figsize=(9, 2.8), sharey=True)
    bins = np.arange(0, 2600, 100)
    for ax, name, color, title in ((axes[0], "symmetric", COLORS[0], "Symmetric (network.boo)"),
                                   (axes[1], "linked", COLORS[1], "Linked k → k+3 (network-linked.boo)")):
        d = np.array(res[name]["dwells"])
        ax.hist(d, bins=bins, color=color, edgecolor="white", lw=0.5)
        ax.axvline(np.median(d), color=INK, lw=0.8, ls="--")
        long = int((d >= bins[-1]).sum())
        ax.text(0.02, 0.95, f"median {np.median(d):.0f} ms (dashed)\nCV {np.std(d) / np.mean(d):.2f}, n = {len(d)}\n"
                f"{long} longer than {bins[-1] / 1000:g} s (longest {d.max() / 1000:.1f} s)",
                transform=ax.transAxes, ha="left", va="top", fontsize=8)
        ax.set_title(title)
        ax.set_xlabel("dwell time (ms)")
        ax.grid(axis="y", color=GRID, lw=0.6)
        ax.set_axisbelow(True)
    axes[0].set_ylabel("thoughts (seeds 1-5, 120 s each)")
    save(fig, "dwells.png")


def fig_transitions(res):
    fig, axes = plt.subplots(1, 2, figsize=(8.6, 3.9))
    for ax, name, title in ((axes[0], "symmetric", "Symmetric"), (axes[1], "linked", "Linked k → k+3")):
        m = np.array(res[name]["matrix"], dtype=float)
        p = m / np.maximum(m.sum(axis=1, keepdims=True), 1)
        im = ax.imshow(p, cmap=BLUES, vmin=0, vmax=1, origin="upper")
        for i in range(K):
            for j in range(K):
                if m[i, j]:
                    ax.text(j, i, f"{int(m[i, j])}", ha="center", va="center", fontsize=7,
                            color="white" if p[i, j] > 0.55 else INK)
        ax.set_xticks(range(K))
        ax.set_yticks(range(K))
        ax.set_xlabel("next thought")
        ax.set_ylabel("thought")
        ax.set_title(f"{title}: {int(m.sum())} transitions")
        for s in ax.spines.values():
            s.set_visible(False)
        ax.tick_params(length=0)
    cb = fig.colorbar(im, ax=axes, shrink=0.8, pad=0.02)
    cb.set_label("share of the row's transitions")
    cb.outline.set_visible(False)
    save(fig, "transitions.png")


def fig_divergence(res):
    seeds = sorted(res["divergence"])
    fig, axes = plt.subplots(len(seeds) * 3, 1, figsize=(9, 0.42 * 3 * len(seeds) + 0.9), sharex=True,
                             gridspec_kw=dict(height_ratios=[1, 1, 0.5] * len(seeds), hspace=0.15))
    for i, s in enumerate(seeds):
        a, b, gap = axes[3 * i], axes[3 * i + 1], axes[3 * i + 2]
        sa, _, _, ra = decode(os.path.join(RUNS, f"base-s{s}"), BIN, "cluster")
        sb, _, _, _ = decode(os.path.join(RUNS, f"pert-s{s}"), BIN, "cluster", end_ms=ra.shape[0] * BIN)
        state_strip(a, sa, 0, 30, f"seed {s}")
        state_strip(b, sb, 0, 30, "+1 spike")
        gap.axis("off")
        t = res["divergence"][s]["pert"]["diverged_ms"]
        if t is not None:
            for ax in (a, b):
                ax.axvline(t / 1000, color=INK, lw=1)
            a.text(t / 1000 + 0.15, 1.15, f"parted {t / 1000 - 1.25:.2f} s after", transform=a.get_xaxis_transform(), fontsize=8)
        for ax in (a, b):
            ax.axvline(1.25, color=MUTED, lw=0.8, ls=":")
    axes[0].set_title("Chaos: each run next to the same run with one extra spike (cell c3-7, at 1.25 s, dotted)", pad=14)
    axes[-2].set_xlabel("time (s)")
    axes[-2].xaxis.set_tick_params(labelbottom=True)
    save(fig, "divergence.png")


def fig_cues(res):
    cues = res["cues"]
    mv = sorted(float(x) for x in cues)
    fig, ax = plt.subplots(figsize=(5.6, 3.4))
    lines = (("hit_old", COLORS[0], "thought had held ≥ 350 ms"), ("hit_fresh", INK, "all cues"),
             ("hit_young", COLORS[1], "thought had held < 350 ms"))
    for key, color, label in lines:
        y = [cues[str(x)][key] * 100 for x in mv]
        ax.plot(mv, y, "-o", color=color, lw=1.8 if key != "hit_fresh" else 1.2, ms=4.5)
        ax.text(mv[-1] * 1.12, y[-1], label, color=color, va="center", fontsize=8)
    ax.axhline(res["chance"] * 100, color=MUTED, lw=0.8, ls="--")
    ax.text(mv[-1] * 1.12, res["chance"] * 100, "no cue (chance)", color=MUTED, va="center", fontsize=8)
    ax.set_xscale("log", base=2)
    ax.set_xticks(mv, [f"{x:g}" for x in mv])
    ax.minorticks_off()
    ax.set_ylim(0, 105)
    ax.set_xlabel("cue strength (mV per input spike; 1000 Hz for 50 ms)")
    ax.set_ylabel("cued cluster took over (%)")
    ax.set_title("A cue redirects a thought that has run a while")
    ax.grid(axis="y", color=GRID, lw=0.6)
    ax.set_axisbelow(True)
    save(fig, "cues.png")


def fig_cued_run():
    run = os.path.join(RUNS, "cue1.0", "cue-s1")
    st, dw, k, r = decode(run, BIN, "cluster")
    t, rows = cluster_rows(run)
    fig, (a1, a2) = plt.subplots(2, 1, figsize=(9, 3.6), sharex=True, gridspec_kw=dict(height_ratios=[4, 0.4], hspace=0.12))
    a1.scatter(t, rows, s=0.6, c=[COLORS[x // 10] for x in rows], lw=0, rasterized=True)
    for c, tc in CUES:
        a1.annotate(f"cue {c}", (tc / 1000, 80), (tc / 1000, 88), ha="center", fontsize=7, color=COLORS[c],
                    arrowprops=dict(arrowstyle="-|>", color=COLORS[c], lw=0.8), annotation_clip=False)
    a1.set_yticks([5 + 10 * j for j in range(K)], [f"c{j}" for j in range(K)])
    a1.tick_params(axis="y", length=0)
    a1.set_ylim(-1, 80)
    a1.set_title("Cued jumps: a 50 ms cue (1 mV) to one cluster every 2.5 s (seed 1)", pad=34)
    state_strip(a2, st, 0, r.shape[0] * BIN / 1000, "thought")
    a2.set_xlabel("time (s)")
    save(fig, "cued.png")


def main():
    os.makedirs(FIG, exist_ok=True)
    with open(os.path.join(RUNS, "measures.json")) as f:
        res = json.load(f)
    fig_wander()
    fig_dwells(res)
    fig_transitions(res)
    fig_divergence(res)
    fig_cues(res)
    fig_cued_run()


if __name__ == "__main__":
    main()
