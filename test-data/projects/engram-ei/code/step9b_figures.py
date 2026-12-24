"""Figures for step 9b in docs/notes.md (completion, amplification, timing, competition, interruption).

    python step9b_figures.py [--out DIR] FIGURE=SPEC ...

Each FIGURE names a figure and SPEC lists its recordings as comma-separated LABEL:JSON:RUN entries, where JSON is
the test file the run used (a project's code/seq-replay.json, or one written by make_inputs.py or make_seq_tests.py) and RUN is
the recording directory. The figures, written to docs/img (or DIR):

    partial=...   seq-partial.png: completion and the handover for full and partial cues. LABEL is the cue fraction
                  (1, 0.5, 0.25); repeat a fraction for more seeds.
    variants=...  seq-variants.png: the handover after a cue to A, in each network. LABEL names the network.
    timing=...    seq-slow-timing.png: A, B and C in 10 ms bins after a 30 ms cue to A and to B, without pulses.
                  LABEL names the network.
    pause=...     seq-pause.png: answers to each pulse after a cue to A, with a pause after the first pulse.
    seeds=...     seq-combo.png: the handover by network, one dot per seed (repeat a LABEL for each seed).

Colours as step89_figures.py: A blue, B orange, C green, the rest grey.
"""
import json
import os
import sys

import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

from recall_stats import read

HERE = os.path.dirname(os.path.abspath(__file__))
COL = {"A": "#257de0", "B": "#f47230", "C": "#00b894", "rest": "#9a9a9a"}
INK, MUTED = "#222222", "#666666"
plt.rcParams.update({"font.size": 9, "axes.spines.top": False, "axes.spines.right": False,
                     "axes.edgecolor": MUTED, "axes.labelcolor": INK, "xtick.color": MUTED, "ytick.color": MUTED,
                     "axes.titlesize": 10, "axes.titleweight": "bold", "legend.frameon": False})


class Run:
    """One recording, with its tests: spike times per group, and the measures the figures need."""

    def __init__(self, json_path, run):
        self.seq = seq = json.load(open(json_path))
        neurons = read(f"{run}/neurons.arrow", False).to_pydict()
        idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"])
               if name.startswith("exc-")}
        sp = read(f"{run}/spikes.arrows", True)
        st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
        sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
        order = np.argsort(st)
        self.st = st[order]
        cell = np.array([idx.get(int(w), -1) for w in sw[order]])
        self.groups, self.sizes = {}, {}
        inside = np.zeros(len(cell), bool)
        frac = seq.get("cue_fraction", 1)
        for n, (a, b) in seq["assemblies"].items():
            self.groups[n] = (cell >= a) & (cell <= b)
            self.sizes[n] = b - a + 1
            inside |= self.groups[n]
            k = a + round((b - a + 1) * frac)
            self.groups[n + "+"] = (cell >= a) & (cell < k); self.sizes[n + "+"] = k - a        # cued part
            if frac < 1:
                self.groups[n + "-"] = (cell >= k) & (cell <= b); self.sizes[n + "-"] = b - k + 1   # uncued part
        self.groups["rest"] = (cell >= 0) & ~inside
        self.sizes["rest"] = len(idx) - sum(self.sizes[n] for n in seq["assemblies"])
        self.block = "after"

    def ats(self, cued):
        return [t["at"] / 1000 for t in self.seq["tests"] if t["block"] == self.block and t["cued"] == cued]

    def count(self, g, t0, t1):
        i0, i1 = np.searchsorted(self.st, [t0, t1])
        return self.groups[g][i0:i1].sum() / self.sizes[g]

    def cue_rate(self, g, cued):
        """Mean rate (Hz) of group g during the cue to `cued`."""
        c = self.seq["cue_ms"] / 1000
        return np.mean([self.count(g, t, t + c) / c for t in self.ats(cued)])

    def pulses(self, g, cued):
        """Spikes per cell of group g answering each pulse (from its start to 30 ms after its end)."""
        s = self.seq
        offs = [o / 1000 for o in s.get("pulse_offsets_ms", [])] or [
            s.get("first_pulse_ms", s["cue_ms"] + s["pulse_every_ms"]) / 1000 + k * s["pulse_every_ms"] / 1000
            for k in range(s["pulses"])]
        w = (s["pulse_ms"] + 30) / 1000
        return np.array([np.mean([self.count(g, t + o, t + o + w) for t in self.ats(cued)]) for o in offs])

    def timing(self, g, cued, until_ms=300, bin_ms=10):
        edges = np.arange(0, until_ms + bin_ms, bin_ms) / 1000
        b = bin_ms / 1000
        return edges[:-1] * 1000, np.mean([[self.count(g, t + e, t + e + b) / b for e in edges[:-1]]
                                           for t in self.ats(cued)], axis=0)


def runs(spec):
    out = []
    for item in spec.split(","):
        label, js, run = item.split(":")
        out.append((label, Run(js, run)))
    return out


def fig_partial(spec, out):
    rs = runs(spec)
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(9, 3.4), gridspec_kw={"width_ratios": [1.1, 1]})
    # Left: during a cue to A, the cued and uncued parts of A, and the rest.
    fracs = sorted({float(l) for l, _ in rs}, reverse=True)
    x = np.arange(len(fracs))
    for j, (key, name, col) in enumerate([("A+", "cued part of A", COL["A"]), ("A-", "uncued part of A", "#9cc4f0"),
                                          ("rest", "rest of the network", COL["rest"])]):
        vals = []
        for f in fracs:
            v = [r.cue_rate(key if key in r.groups else "A", "A") for l, r in rs if float(l) == f
                 and (key != "A-" or "A-" in r.groups)]
            vals.append(np.mean(v) if v else np.nan)
        ax1.bar(x + (j - 1) * 0.26, vals, 0.24, color=col, label=name)
    ax1.set_xticks(x, [f"{f:g} of A cued" if f < 1 else "all of A cued" for f in fracs])
    ax1.set_ylabel("rate during the 30 ms cue (Hz)")
    ax1.set_title("Completion: the uncued cells barely join in")
    ax1.set_ylim(0, 62)
    ax1.legend(loc="upper center", ncol=3, fontsize=8)
    # Right: B's answer to the first pulse after a cue to A, over its answer with no cue.
    for l, r in rs:
        f = float(l)
        ratio = r.pulses("B", "A")[0] / r.pulses("B", None)[0]
        ax2.plot(f, ratio, "o", color=COL["B"], ms=7, mec="white", mew=1.5)
    means = [np.mean([r.pulses("B", "A")[0] / r.pulses("B", None)[0] for l, r in rs if float(l) == f]) for f in fracs]
    ax2.plot(fracs, means, "-", color=COL["B"], lw=2, alpha=0.6)
    ax2.plot([0, 1], [1, means[0]], color=MUTED, lw=1, ls="--")
    ax2.text(0.62, 1 + 0.62 * (means[0] - 1), "proportional to the cue", color=MUTED, rotation=0, va="top",
             ha="left", fontsize=8, transform=ax2.transData)
    ax2.axhline(1, color=MUTED, lw=1, ls=":")
    ax2.text(0.98, 0.98, "no cue", color=MUTED, transform=ax2.get_yaxis_transform(), va="top", ha="right")
    ax2.set_xlim(0, 1.08); ax2.set_ylim(0.8, None)
    ax2.set_xlabel("fraction of A cued")
    ax2.set_ylabel("B's answer to pulse 1, × no cue")
    ax2.set_title("The handover scales with the cue")
    fig.tight_layout()
    fig.savefig(os.path.join(out, "seq-partial.png"), dpi=150)


def fig_variants(spec, out):
    rs = runs(spec)
    fig, ax = plt.subplots(figsize=(8, 3.4))
    x = np.arange(len(rs))
    for j, (g, k, name) in enumerate([("B", 0, "B on pulse 1"), ("C", 1, "C on pulse 2")]):
        cue = [r.pulses(g, "A")[k] for _, r in rs]
        none = [r.pulses(g, None)[k] for _, r in rs]
        xs = x + (j - 0.5) * 0.36
        ax.bar(xs, cue, 0.32, color=COL[g], label=f"{name}, after a cue to A")
        ax.bar(xs, none, 0.32, color="none", edgecolor=INK, lw=1, ls="--",
               label="the same pulse with no cue" if j == 0 else None)
        for xi, c, n in zip(xs, cue, none):
            ax.text(xi, max(c, n) + 0.02, f"{c / n:.2f}×", ha="center", va="bottom", fontsize=8, color=INK)
    ax.set_xticks(x, [l for l, _ in rs])
    ax.set_ylabel("spikes per cell")
    ax.set_title("The handover after a cue to A, by network (× = over no cue)")
    ax.legend(loc="upper left", ncol=3, fontsize=8, bbox_to_anchor=(0, -0.14))
    fig.tight_layout()
    fig.savefig(os.path.join(out, "seq-variants.png"), dpi=150)


def fig_timing(spec, out):
    rs = runs(spec)
    fig, axes = plt.subplots(len(rs), 2, figsize=(9, 2.4 * len(rs)), sharex=True, squeeze=False)
    for i, (label, r) in enumerate(rs):
        for j, cued in enumerate(["A", "B"]):
            ax = axes[i][j]
            ax.axvspan(0, r.seq["cue_ms"], color="#eeeeee")
            for g in ["A", "B", "C"]:
                t, y = r.timing(g, cued)
                ax.plot(t + 5, y, color=COL[g], lw=2, label=g)
            ax.set_title(f"{label}: cue to {cued}", loc="left")
            ax.set_ylabel("Hz")
            if i == len(rs) - 1:
                ax.set_xlabel("ms from the cue's start (grey: the cue)")
    axes[0][1].legend(loc="upper right", ncol=3)
    fig.tight_layout()
    fig.savefig(os.path.join(out, "seq-slow-timing.png"), dpi=150)


def fig_pause(spec, out):
    rs = runs(spec)
    fig, axes = plt.subplots(1, len(rs), figsize=(4.5 * len(rs), 3.2), sharey=True, squeeze=False)
    for ax, (label, r) in zip(axes[0], rs):
        offs = r.seq["pulse_offsets_ms"]
        gaps = np.diff(offs)
        if gaps.size and gaps.max() > gaps.min():   # the pause
            k = int(np.argmax(gaps))
            ax.axvspan(offs[k] + r.seq["pulse_ms"], offs[k + 1], color="#eeeeee")
            ax.text((offs[k] + offs[k + 1]) / 2, 0.98, "no pulses", transform=ax.get_xaxis_transform(),
                    ha="center", va="top", color=MUTED, fontsize=8)
        for g in ["A", "B", "C"]:
            ax.plot(offs, r.pulses(g, "A"), "o-", color=COL[g], lw=2, ms=6, mec="white", label=g)
            ax.plot(offs, r.pulses(g, None), ":", color=COL[g], lw=1.2)
        ax.set_title(label, loc="left")
        ax.set_xlabel("pulse time from the cue (ms)")
    axes[0][0].set_ylabel("spikes per cell (dotted: no cue)")
    axes[0][-1].legend(loc="upper right", ncol=3)
    fig.tight_layout()
    fig.savefig(os.path.join(out, "seq-pause.png"), dpi=150)


def fig_seeds(spec, out):
    """B's answer to pulse 1 and C's to pulse 2 after a cue to A, over no cue: one dot per seed, by network."""
    rs = runs(spec)
    labels = list(dict.fromkeys(l for l, _ in rs))
    fig, ax = plt.subplots(figsize=(8, 3.4))
    for j, (g, k, name) in enumerate([("B", 0, "B on pulse 1"), ("C", 1, "C on pulse 2")]):
        for i, lab in enumerate(labels):
            vals = [r.pulses(g, "A")[k] / r.pulses(g, None)[k] for l, r in rs if l == lab]
            x = i + (j - 0.5) * 0.3
            jitter = (np.arange(len(vals)) - (len(vals) - 1) / 2) * 0.05
            ax.plot(x + jitter, vals, "o", color=COL[g], ms=7, mec="white", mew=1.5,
                    label=name if i == 0 else None)
            ax.plot([x - 0.1, x + 0.1], [np.mean(vals)] * 2, color=INK, lw=1.5)
    ax.axhline(1, color=MUTED, lw=1, ls=":")
    ax.text(1.0, 1.0, "no cue", color=MUTED, transform=ax.get_yaxis_transform(), ha="right", va="bottom", fontsize=8)
    ax.set_xticks(range(len(labels)), labels)
    ax.set_ylabel("answer after a cue to A, × no cue")
    ax.set_title("The handover by network: each dot a seed, bars the mean")
    ax.legend(loc="upper left")
    fig.tight_layout()
    fig.savefig(os.path.join(out, "seq-combo.png"), dpi=150)


def main():
    out = os.path.join(HERE, "..", "docs", "img")
    args = sys.argv[1:]
    if args[:1] == ["--out"]:
        out, args = args[1], args[2:]
    figs = {"partial": fig_partial, "variants": fig_variants, "timing": fig_timing, "pause": fig_pause,
            "seeds": fig_seeds}
    for a in args:
        k, v = a.split("=", 1)
        figs[k](v, out)
        print(f"wrote {k}")


if __name__ == "__main__":
    main()
