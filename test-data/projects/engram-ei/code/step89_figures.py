"""Figures for steps 8 and 9 (working memory and sequences), drawn from recordings into docs/img/.

    python step89_figures.py KEY=RUN[,RUN...] ... [--out DIR]

Each figure is drawn when its keys are given; the runs are `spikes run --record` directories (no weights needed),
seeds 1, 2, 3 in that order where a key takes several:

    wm=RUNS wm_json=JSON         step8-forget.boo (16 s decay) on wm-hold with a forgetter, 1 s readout offset
                                 -> wm-forget.png
    learn=RUNS learn_json=JSON   step9-seq.boo on seq-learn (compressed) -> seq-learn.png, seq-timing.png
    replay=RUN replay_json=JSON  step9-replay.boo on seq-replay -> seq-replay-sink.png
    clock=RUNS clock_json=JSON   step9-clock.boo (cap 1.5 mV) with 120 Hz pulses -> seq-clock.png, seq-clock-seeds.png
    schematic=1                  -> seq-clock-schematic.png (no recording)

The commands that made the recordings are in docs/notes.md, under "Steps 8 and 9: write-up".
"""
import json
import os
import sys

import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import FancyArrowPatch, Rectangle

from recall_stats import read

HERE = os.path.dirname(os.path.abspath(__file__))
IMG = os.path.join(HERE, "..", "docs", "img")

# Categorical slots 1-3 for the three assemblies, a neutral grey for "no cue" and the rest of the network.
COL = {"A": "#257de0", "B": "#f47230", "C": "#00b894", "rest": "#9a9a9a"}
INK, INK2, GRID, SHADE = "#191919", "#666666", "#e6e6e6", "#f2f2f2"
plt.rcParams.update({"font.size": 9, "axes.edgecolor": INK2, "axes.labelcolor": INK, "xtick.color": INK2,
                     "ytick.color": INK2, "axes.spines.top": False, "axes.spines.right": False,
                     "axes.titlesize": 10, "axes.titleweight": "bold", "axes.titlelocation": "left",
                     "legend.frameon": False})


def save(fig, name):
    os.makedirs(IMG, exist_ok=True)
    path = os.path.join(IMG, name)
    fig.savefig(path, dpi=150, bbox_inches="tight", facecolor="white")
    plt.close(fig)
    print("wrote", path)


class Run:
    """A recording's exc spikes, sorted by time, with the groups of a test JSON (assemblies and the rest)."""

    def __init__(self, path, spec):
        neurons = read(f"{path}/neurons.arrow", False).to_pydict()
        idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"]) if name.startswith("exc-")}
        sp = read(f"{path}/spikes.arrows", True)
        st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
        sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
        order = np.argsort(st)
        self.t = st[order]
        cell = np.array([idx.get(int(w), -1) for w in sw[order]])
        self.groups, self.sizes = {}, {}
        inside = np.zeros(len(cell), bool)
        for n, (a, b) in spec["assemblies"].items():
            self.groups[n] = (cell >= a) & (cell <= b); self.sizes[n] = b - a + 1
            inside |= self.groups[n]
        self.groups["rest"] = (cell >= 0) & ~inside
        self.sizes["rest"] = len(idx) - sum(self.sizes.values())

    def count(self, g, t0, t1):
        """Spikes per cell of group g in [t0, t1)."""
        i0, i1 = np.searchsorted(self.t, [t0, t1])
        return self.groups[g][i0:i1].sum() / self.sizes[g]

    def psth(self, g, ats, edges):
        """Rate (Hz) of group g in bins `edges` (s) after each time in `ats`, averaged."""
        out = np.zeros(len(edges) - 1)
        for t in ats:
            i0, i1 = np.searchsorted(self.t, [t + edges[0], t + edges[-1]])
            h, _ = np.histogram(self.t[i0:i1][self.groups[g][i0:i1]] - t, edges)
            out += h
        return out / len(ats) / self.sizes[g] / np.diff(edges)


def runs(arg, spec):
    return [Run(p, spec) for p in arg.split(",")]


def ats(spec, block, cued):
    return [t["at"] / 1000 for t in spec["tests"] if t["block"] == block and t["cued"] == cued]


# ---- Step 8: the fast layer holds the cued item, and the forgetter clears it ---------------------------------------

def wm_forget(paths, spec):
    recs = runs(paths, spec)
    fig, ax = plt.subplots(figsize=(6.4, 3.4))
    delays = sorted({round((t["readout"] - t["cue"] - spec["cue_ms"]) / 1000, 1) for t in spec["trials"] if t["cued"]})
    xs = np.arange(len(delays))
    cued_all, other_all, none_all = [], [], []
    for r in recs:
        cued, other = {d: [] for d in delays}, {d: [] for d in delays}
        for tr in spec["trials"]:
            r0 = tr["readout"] / 1000
            win = (r0, r0 + (spec["readout_ms"] + 50) / 1000)
            if tr["cued"] is None:
                none_all += [r.count(g, *win) for g in ("A", "B")]
                continue
            d = round((tr["readout"] - tr["cue"] - spec["cue_ms"]) / 1000, 1)
            o = "B" if tr["cued"] == "A" else "A"
            cued[d].append(r.count(tr["cued"], *win)); other[d].append(r.count(o, *win))
        cued_all.append([np.mean(cued[d]) for d in delays]); other_all.append([np.mean(other[d]) for d in delays])
    for k, (vals, c, lab) in enumerate(((cued_all, COL["A"], "cued assembly"), (other_all, COL["rest"], "the other assembly"))):
        vals = np.array(vals)
        for s in vals:
            ax.plot(xs + (k - 0.5) * 0.08, s, "o", color=c, ms=4, alpha=0.45, mec="white", mew=0.6)
        ax.plot(xs + (k - 0.5) * 0.08, vals.mean(0), "-", color=c, lw=2, label=lab, marker="o", ms=8, mec="white", mew=1.5)
    ax.axhspan(np.min(none_all), np.max(none_all), color=SHADE, zorder=0)
    ax.text(len(delays) - 0.55, np.mean(none_all), "no cue\n(range)", ha="left", va="center", fontsize=8, color=INK2)
    ax.set_xticks(xs, [f"{d:g} s" for d in delays]); ax.set_xlim(-0.3, len(delays) - 0.1)
    ax.set_xlabel("delay from the end of the cue to the readout")
    ax.set_ylabel("readout response\n(spikes per cell)")
    ax.set_ylim(0, None); ax.grid(axis="y", color=GRID, lw=0.6); ax.set_axisbelow(True)
    ax.set_title("Step 8: the cued item is read out above the other for 4 s (seeds 1–3)")
    ax.legend(loc="upper right", fontsize=8)
    save(fig, "wm-forget.png")


# ---- Step 9: learning the order from compressed sequences -------------------------------------------------------

def seq_learn(paths, spec):
    recs = runs(paths, spec)
    cue = spec["cue_ms"] / 1000
    names = spec["order"]
    fig, axs = plt.subplots(1, 3, figsize=(8.6, 3.0), sharey=True)
    for ax, cued in zip(axs, names):
        others = [g for g in names if g != cued]
        for i, g in enumerate(others):
            for j, block in enumerate(("before", "after")):
                vals = [np.mean([r.count(g, t, t + cue) / cue for t in ats(spec, block, cued)]) for r in recs]
                x = i * 2.6 + j
                kw = dict(color=COL[g], ec=COL[g], lw=1.5) if block == "after" else dict(color="white", ec=COL[g], lw=1.5, hatch="////")
                ax.bar(x, np.mean(vals), width=0.82, **kw)
                ax.plot([x] * len(vals), vals, "o", color=INK, ms=2.8, zorder=3)
            ax.text(i * 2.6 + 0.5, -0.07, g, transform=ax.get_xaxis_transform(), ha="center", va="top",
                    fontsize=10, fontweight="bold", color=COL[g])
        rest = [np.mean([r.count("rest", t, t + cue) / cue for t in ats(spec, "after", cued)]) for r in recs]
        ax.axhline(np.mean(rest), color=COL["rest"], lw=1, ls="--")
        ax.set_xticks([]); ax.set_title(f"cue {cued}", color=COL[cued])
        ax.grid(axis="y", color=GRID, lw=0.6); ax.set_axisbelow(True)
    axs[0].set_ylabel("rate during the 100 ms cue (Hz)")
    from matplotlib.patches import Patch
    fig.legend(handles=[Patch(fc="white", ec=INK2, hatch="////", label="before training"),
                        Patch(fc=INK2, ec=INK2, label="after training"),
                        plt.Line2D([], [], color=INK, marker="o", ls="", ms=3, label="seeds 1–3"),
                        plt.Line2D([], [], color=COL["rest"], ls="--", label="rest of the network, after")],
               loc="lower center", ncol=4, fontsize=8, bbox_to_anchor=(0.5, -0.12))
    fig.suptitle("Step 9: a cue drives the assemblies after it, and holds the ones before it down "
                 "(step9-seq.boo, compressed training)", x=0.01, ha="left", y=1.04, fontsize=10, fontweight="bold")
    fig.subplots_adjust(wspace=0.12)
    save(fig, "seq-learn.png")

    # Timing within the cue: after training, cue A, 5 ms bins from the cue's start (seed 1).
    edges = np.arange(-0.05, 0.2001, 0.005)
    fig, ax = plt.subplots(figsize=(6.4, 3.0))
    ax.axvspan(0, cue * 1000, color=SHADE, zorder=0)
    ax.text(cue * 500, 1.0, "cue to A", transform=ax.get_xaxis_transform(), ha="center", va="top", fontsize=8, color=INK2)
    for g in names:
        h = np.mean([r.psth(g, ats(spec, "after", "A"), edges) for r in recs], axis=0)
        ax.plot(edges[:-1] * 1000 + 2.5, h, color=COL[g], lw=2, label=g)
    ax.set_ylim(0, None)
    ax.set_xlabel("time from the cue's start (ms)"); ax.set_ylabel("rate (Hz)")
    ax.legend(loc="upper right", fontsize=8, ncol=3)
    ax.grid(axis="y", color=GRID, lw=0.6); ax.set_axisbelow(True)
    ax.set_title("Step 9: B and C rise with A, not after it (cue A, after training, seeds 1–3)")
    save(fig, "seq-timing.png")


# ---- Step 9: replay by pulses, first try: C is a sink -------------------------------------------------------------

def pulse_counts(r, spec, block, cued):
    every, width = spec["pulse_every_ms"] / 1000, (spec["pulse_ms"] + 30) / 1000
    first = spec.get("first_pulse_ms", spec["cue_ms"] + spec["pulse_every_ms"]) / 1000
    out = {}
    for g in spec["order"] + ["rest"]:
        out[g] = np.array([np.mean([r.count(g, t + first + k * every, t + first + k * every + width)
                                    for t in ats(spec, block, cued)]) for k in range(spec["pulses"])])
    return out


def seq_replay_sink(path, spec):
    r = Run(path, spec)
    fig, axs = plt.subplots(1, 2, figsize=(7.6, 3.0), sharey=True)
    k = np.arange(1, spec["pulses"] + 1)
    for ax, cued, title in zip(axs, ("A", None), ("after a cue to A", "no cue")):
        pc = pulse_counts(r, spec, "after", cued)
        for g in spec["order"] + ["rest"]:
            ax.plot(k, pc[g], marker="o", ms=6, mec="white", mew=1, lw=2 if g != "rest" else 1.2,
                    ls="-" if g != "rest" else "--", color=COL[g], label=g if g != "rest" else "rest of the network")
        ax.set_title(title); ax.set_xticks(k); ax.set_xlabel("pulse"); ax.set_xlim(0.7, k[-1] + 0.3)
        ax.grid(axis="y", color=GRID, lw=0.6); ax.set_axisbelow(True)
    axs[0].set_ylabel("answer to the pulse\n(spikes per cell)"); axs[0].set_ylim(0, None)
    h, l = axs[0].get_legend_handles_labels()
    fig.legend(h, l, loc="lower center", ncol=4, fontsize=8, bbox_to_anchor=(0.5, -0.17))
    fig.suptitle("Step 9, replay first try: C, the end of the chain, wins every pulse, with or without a cue",
                 x=0.01, ha="left", y=1.02, fontsize=10, fontweight="bold")
    save(fig, "seq-replay-sink.png")


# ---- Step 9: the clocked chain --------------------------------------------------------------------------------

def seq_clock(paths, spec):
    recs = runs(paths, spec)
    every, pw = spec["pulse_every_ms"], spec["pulse_ms"]
    first = spec["first_pulse_ms"]
    edges = np.arange(-0.02, 0.4001, 0.005)
    fig, axs = plt.subplots(3, 1, figsize=(7.2, 5.6), sharex=True)
    for ax, g in zip(axs, spec["order"]):
        ax.axvspan(0, spec["cue_ms"], color=COL["A"], alpha=0.12, lw=0, zorder=0)
        for k in range(spec["pulses"]):
            p0 = first + k * every
            if p0 < edges[-1] * 1000:
                ax.axvspan(p0, p0 + pw, color=SHADE, lw=0, zorder=0)
        cue = np.mean([r.psth(g, ats(spec, "after", "A"), edges) for r in recs], axis=0)
        none = np.mean([r.psth(g, ats(spec, "after", None), edges) for r in recs], axis=0)
        x = edges[:-1] * 1000 + 2.5
        ax.plot(x, none, color=COL["rest"], lw=1.4, label="no cue")
        ax.plot(x, cue, color=COL[g], lw=2, label="cue to A")
        ax.set_ylabel(f"{g} (Hz)", color=COL[g], fontweight="bold")
        ax.grid(axis="y", color=GRID, lw=0.6); ax.set_axisbelow(True)
        if g == "A":
            ax.set_ylim(0, 70)
            ax.text(spec["cue_ms"] + 3, 66, f"A at {cue.max():.0f} Hz on the cue", fontsize=8, color=INK2, va="top")
    axs[0].text(spec["cue_ms"] / 2, 1.02, "cue", transform=axs[0].get_xaxis_transform(), ha="center", fontsize=8, color=COL["A"])
    for k in range(3):
        p0 = first + k * every
        axs[0].text(p0 + pw / 2, 1.02, f"pulse {k + 1}", transform=axs[0].get_xaxis_transform(), ha="center",
                    fontsize=8, color=INK2)
    axs[1].annotate("B: one step, on time", xy=(first + 12, axs[1].get_ylim()[1] * 0.75),
                    xytext=(first + 45, axs[1].get_ylim()[1] * 0.8), fontsize=8, color=INK,
                    arrowprops=dict(arrowstyle="-", color=INK2, lw=0.8))
    axs[2].annotate("C: the second step is faint", xy=(first + every + 12, axs[2].get_ylim()[1] * 0.7),
                    xytext=(first + every + 45, axs[2].get_ylim()[1] * 0.8), fontsize=8, color=INK,
                    arrowprops=dict(arrowstyle="-", color=INK2, lw=0.8))
    fig.legend([plt.Line2D([], [], color=COL["rest"], lw=1.4), plt.Line2D([], [], color=INK, lw=2)],
               ["no cue (pulses only)", "cue to A (each assembly in its colour)"], loc="lower center", ncol=2,
               fontsize=8, bbox_to_anchor=(0.5, -0.04))
    axs[2].set_xlabel("time from the cue's start (ms)"); axs[2].set_xlim(edges[0] * 1000, edges[-1] * 1000)
    fig.suptitle("Step 9, clocked chain: after a cue to A, B answers pulse 1 more; C barely answers pulse 2\n"
                 "(step9-clock.boo, 120 Hz pulses, after training, 5 ms bins, seeds 1–3)",
                 x=0.01, ha="left", y=1.0, fontsize=10, fontweight="bold")
    fig.tight_layout(rect=(0, 0.03, 1, 1))
    save(fig, "seq-clock.png")

    # Per seed: the cue's effect at each handover, as spikes per cell (cue minus no cue).
    cases = [("cue A → B, pulse 1", "A", "B", 0), ("cue B → C, pulse 1", "B", "C", 0), ("cue A → C, pulse 2", "A", "C", 1),
             ("cue C → A, pulse 1\n(backward)", "C", "A", 0)]
    fig, ax = plt.subplots(figsize=(6.4, 2.8))
    for i, (lab, cued, g, k) in enumerate(cases):
        diffs = []
        for r in recs:
            diffs.append(pulse_counts(r, spec, "after", cued)[g][k] - pulse_counts(r, spec, "after", None)[g][k])
        y = len(cases) - 1 - i
        ax.plot(diffs, [y] * len(diffs), "o", color=COL[g], ms=8, mec="white", mew=1.2)
        ax.plot([np.mean(diffs)] * 2, [y - 0.25, y + 0.25], color=INK, lw=1.5)
        for s, d in enumerate(diffs):
            close = any(abs(d - e) < 0.02 for e in diffs[:s])
            ax.text(d, y - 0.3 if close else y + 0.28, str(s + 1), ha="center", va="top" if close else "bottom",
                    fontsize=7, color=INK2)
    ax.axvline(0, color=INK2, lw=0.8)
    ax.set_yticks(range(len(cases)), [c[0] for c in reversed(cases)])
    ax.set_xlabel("extra spikes per cell at the pulse, cue minus no cue (numbers: seeds; bar: mean)")
    ax.set_ylim(-0.6, len(cases) - 0.3)
    ax.grid(axis="x", color=GRID, lw=0.6); ax.set_axisbelow(True)
    ax.set_title("Step 9, clocked chain: the first handover holds on every seed, the second barely")
    save(fig, "seq-clock-seeds.png")


def schematic():
    """The clocked chain: training spaced by the delay, and replay clocked by pulses at the same period."""
    fig, axs = plt.subplots(2, 1, figsize=(7.6, 3.6), sharex=True, gridspec_kw={"height_ratios": [1, 1.15]})
    rows = {"A": 2, "B": 1, "C": 0}

    def lane(ax):
        for g, y in rows.items():
            ax.axhline(y, color=GRID, lw=0.8, zorder=0)
            ax.text(-12, y, g, ha="right", va="center", fontsize=10, fontweight="bold", color=COL[g])
        ax.set_yticks([]); ax.set_ylim(-0.6, 2.7)
        for s in ("left", "bottom"):
            ax.spines[s].set_visible(s == "bottom")

    def arrow(ax, x0, y0, x1, y1, c):
        ax.add_patch(FancyArrowPatch((x0, y0), (x1, y1), arrowstyle="-|>", mutation_scale=10, color=c, lw=1.3,
                                     connectionstyle="arc3,rad=-0.25", zorder=3))

    ax = axs[0]; lane(ax)
    ax.set_title("Training: 30 ms elements, 130 ms apart; A's spikes arrive at B 100 ms later, just as B fires")
    for i, g in enumerate("ABC"):
        t0 = i * 130
        ax.add_patch(Rectangle((t0, rows[g] - 0.28), 30, 0.56, color=COL[g], zorder=2))
        if i < 2:
            nxt = "ABC"[i + 1]
            arrow(ax, t0 + 15, rows[g] - 0.3, t0 + 115, rows[nxt] + 0.3, COL[g])
            ax.text(t0 + 70, (rows[g] + rows[nxt]) / 2 + 0.15, "100 ms delay", fontsize=7.5, color=INK2, ha="center")
    ax = axs[1]; lane(ax)
    ax.set_title("Replay: a 30 ms cue to A, then weak pulses to every exc cell, 100 ms apart")
    ax.add_patch(Rectangle((0, rows["A"] - 0.28), 30, 0.56, color=COL["A"], zorder=2))
    for k in range(4):
        p0 = 100 + k * 100
        ax.axvspan(p0, p0 + 20, color=SHADE, zorder=0)
        ax.text(p0 + 10, 2.62, f"pulse {k + 1}", ha="center", fontsize=7.5, color=INK2)
    ax.add_patch(Rectangle((100, rows["B"] - 0.22), 20, 0.44, color=COL["B"], zorder=2))
    ax.add_patch(Rectangle((200, rows["C"] - 0.12), 20, 0.24, color=COL["C"], alpha=0.5, zorder=2))
    arrow(ax, 15, rows["A"] - 0.3, 105, rows["B"] + 0.25, COL["A"])
    arrow(ax, 110, rows["B"] - 0.25, 205, rows["C"] + 0.15, COL["B"])
    ax.text(125, rows["B"], "works: B fires 1.8–2.1× more", fontsize=7.5, color=INK, va="center")
    ax.text(225, rows["C"], "faint: C up by 0.03–0.18 spikes per cell", fontsize=7.5, color=INK, va="center")
    ax.set_xlim(-30, 480); ax.set_xlabel("ms")
    fig.tight_layout()
    save(fig, "seq-clock-schematic.png")


def main():
    global IMG
    args = sys.argv[1:]
    if "--out" in args:
        i = args.index("--out"); IMG = args[i + 1]; del args[i:i + 2]
    kv = dict(a.split("=", 1) for a in args)
    load = lambda k: json.load(open(kv[k]))
    if "wm" in kv:
        wm_forget(kv["wm"], load("wm_json"))
    if "learn" in kv:
        seq_learn(kv["learn"], load("learn_json"))
    if "replay" in kv:
        seq_replay_sink(kv["replay"], load("replay_json"))
    if "clock" in kv:
        seq_clock(kv["clock"], load("clock_json"))
    if "schematic" in kv:
        schematic()


if __name__ == "__main__":
    main()
