"""Figures and numbers for step 9d in docs/notes.md (completion through disinhibition).

    python step9d_figures.py [--out DIR] table=SPEC disinh=SPEC

SPEC lists recordings as comma-separated LABEL:JSON:RUN entries, as in step9b_figures.py: LABEL names the network
(repeat it for each seed), JSON is the test file the run used (make_seq_tests.py writes it), RUN the recording.

    table=...    prints, for each run: during the cue to A, the rate of its cued and uncued parts, of B, C and the
                 rest; completion, (uncued - rest) / (cued - rest); and the answers of B to pulse 1 and C to pulse 2
                 after a cue to A, over no cue. Works for full cues too (no uncued part).
    disinh=...   seq-disinh.png, for half cues: left, the rates during the cue to A by network; middle, completion;
                 right, B's answer to pulse 1 (spikes per neuron) after a cue to A and with no cue. Dots are
                 seeds, bars the means.
"""
import os
import sys

import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

from step9b_figures import COL, HERE, INK, MUTED, runs


def measures(r):
    m = {g: r.cue_rate(g, "A") for g in ("A+", "B", "C", "rest")}
    if "A-" in r.groups:
        m["A-"] = r.cue_rate("A-", "A")
        m["completion"] = (m["A-"] - m["rest"]) / (m["A+"] - m["rest"])
    m["B1a"], m["B1n"] = r.pulses("B", "A")[0], r.pulses("B", None)[0]
    m["B1"] = m["B1a"] / m["B1n"]
    m["C2"] = r.pulses("C", "A")[1] / r.pulses("C", None)[1]
    return m


def table(spec, _out):
    print(f"{'network':34s} {'cued':>6s} {'uncued':>6s} {'B':>6s} {'C':>6s} {'rest':>6s} {'compl':>6s} "
          f"{'B@p1':>6s} {'C@p2':>6s}")
    rows = {}
    for label, r in runs(spec):
        m = measures(r)
        rows.setdefault(label, []).append(m)
        print(f"{label:34s} {m['A+']:6.1f} {m.get('A-', np.nan):6.1f} {m['B']:6.1f} {m['C']:6.1f} {m['rest']:6.1f} "
              f"{m.get('completion', np.nan):6.2f} {m['B1']:6.2f} {m['C2']:6.2f}")
    print("means:")
    for label, ms in rows.items():
        mean = lambda k: np.mean([m.get(k, np.nan) for m in ms])
        lo_hi = lambda k: f"{min(m[k] for m in ms):.2f}-{max(m[k] for m in ms):.2f}" if all(k in m for m in ms) else ""
        print(f"{label:34s} {mean('A+'):6.1f} {mean('A-'):6.1f} {mean('B'):6.1f} {mean('C'):6.1f} {mean('rest'):6.1f} "
              f"{mean('completion'):6.2f} {mean('B1'):6.2f} {mean('C2'):6.2f}   completion {lo_hi('completion')}, "
              f"B@p1 {lo_hi('B1')}, C@p2 {lo_hi('C2')}")


def dots(ax, i, vals, col):
    jitter = (np.arange(len(vals)) - (len(vals) - 1) / 2) * 0.08
    ax.plot(i + jitter, vals, "o", color=col, ms=6, mec="white", mew=1.2, zorder=3)


def fig_disinh(spec, out):
    rs = runs(spec)
    labels = list(dict.fromkeys(l for l, _ in rs))
    per = {lab: [measures(r) for l, r in rs if l == lab] for lab in labels}
    fig, (ax1, ax2, ax3) = plt.subplots(1, 3, figsize=(11, 3.8), gridspec_kw={"width_ratios": [2.2, 1, 1]})
    # Left: rates during the half cue to A.
    groups = [("A+", "cued half of A", COL["A"]), ("A-", "uncued half of A", "#9cc4f0"), ("B", "B", COL["B"]),
              ("C", "C", COL["C"]), ("rest", "rest", COL["rest"])]
    x = np.arange(len(labels))
    w = 0.16
    for j, (k, name, col) in enumerate(groups):
        xs = x + (j - 2) * w
        ax1.bar(xs, [np.mean([m[k] for m in per[lab]]) for lab in labels], w * 0.92, color=col, label=name)
        for xi, lab in zip(xs, labels):
            vals = [m[k] for m in per[lab]]
            ax1.plot([xi] * len(vals), vals, ".", color=INK, ms=3, zorder=3)
    ax1.set_xticks(x, labels, fontsize=8)
    ax1.set_ylabel("rate during the 30 ms cue to A (Hz)")
    ax1.set_title("Who fires during a cue to half of A")
    ax1.legend(loc="upper left", ncol=5, fontsize=7.5, bbox_to_anchor=(0, -0.16))
    # Middle: completion.
    for i, lab in enumerate(labels):
        vals = [m["completion"] for m in per[lab]]
        dots(ax2, i, vals, COL["A"])
        ax2.plot([i - 0.2, i + 0.2], [np.mean(vals)] * 2, color=INK, lw=1.5)
    ax2.set_xticks(range(len(labels)), labels, rotation=30, ha="right", fontsize=8)
    ax2.set_title("Completion")
    ax2.set_ylabel("(uncued − rest) / (cued − rest)")
    ax2.axhline(0, color=MUTED, lw=1, ls=":")
    ax2.set_ylim(min(-0.05, ax2.get_ylim()[0]), None)
    # Right: the handover, B's answer to pulse 1 after a cue to A and with no cue, in spikes per neuron.
    for i, lab in enumerate(labels):
        for key, col, dx in [("B1a", COL["B"], -0.15), ("B1n", COL["rest"], 0.15)]:
            vals = [m[key] for m in per[lab]]
            dots(ax3, i + dx, vals, col)
            ax3.plot([i + dx - 0.1, i + dx + 0.1], [np.mean(vals)] * 2, color=INK, lw=1.5)
    ax3.plot([], [], "o", color=COL["B"], label="after a cue to A")
    ax3.plot([], [], "o", color=COL["rest"], label="no cue")
    ax3.legend(fontsize=7.5, frameon=False, loc="upper right")
    ax3.set_xticks(range(len(labels)), labels, rotation=30, ha="right", fontsize=8)
    ax3.set_title("The handover")
    ax3.set_ylabel("B on pulse 1 (spikes per neuron)")
    ax3.set_ylim(0, None)
    fig.tight_layout()
    fig.savefig(os.path.join(out, "seq-disinh.png"), dpi=150)


def main():
    out = os.path.join(HERE, "..", "docs", "img")
    args = sys.argv[1:]
    if args[:1] == ["--out"]:
        out, args = args[1], args[2:]
    figs = {"table": table, "disinh": fig_disinh}
    for a in args:
        k, v = a.split("=", 1)
        figs[k](v, out)


if __name__ == "__main__":
    main()
