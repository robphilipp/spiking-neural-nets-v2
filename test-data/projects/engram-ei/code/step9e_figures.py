"""Figure and numbers for step 9e in docs/notes.md (stronger assemblies, a relay for interruptions, a slow window).

    python step9e_figures.py [--out DIR] table=SPEC
    python step9e_figures.py [--out DIR] completion=SPEC relay=SPEC weights=WSPEC
    python step9e_figures.py [--out DIR] completion=SPEC relay=SPEC switch=WSPEC name=seq-9f

SPEC lists recordings as comma-separated LABEL:JSON:RUN entries, as in step9b_figures.py (repeat a label for each
seed). table= prints step9d_figures.py's table. The other three together draw seq-9e.png:

    completion=...  LABELs are NETWORK/CUE (e.g. "120 cells/half"): completion, (uncued - rest) / (cued - rest),
                    during the cue to A, one dot per seed, a colour per cue size.
    relay=...       pause-test runs (make_seq_tests.py with SEQ_PAUSE_AFTER=1): C's answer to the first pulse after
                    the pause (spikes per neuron), after a cue to A and with no cue.
    weights=...     LABEL:WEIGHTS[:RECORD_DIR] entries, saved weights files read with seq_weights.py (RECORD_DIR for
                    an old SPKWTS01 file): the sequence layer's mean A->B, B->C and A->C weights.
    switch=...      LABEL:WEIGHTS entries, in place of weights= (step 9f, step9-relay-learned.boo): the learned
                    exc -> switch (dis_seq) weights, A->disB, B->disC and the mean of all the others.
    name=...        the figure's file name, without .png (default seq-9e).
"""
import os
import re
import subprocess
import sys

import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

from step9b_figures import COL, HERE, INK, MUTED, runs
from step9d_figures import dots, measures, table


def seq_layer(wts, record=None):
    """Mean sequence-layer weight (group 0 of seq_weights.py) for A->B, B->C and A->C."""
    cmd = [sys.executable, os.path.join(HERE, "seq_weights.py"), wts] + ([record] if record else [])
    text = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    group0 = text.split("group 0 from the end:")[1].split("group 1")[0]
    w = dict((m[0] + m[1], float(m[2])) for m in re.findall(r"(\w)->(\w)\s+n=\s*\d+ mean ([\d.]+)", group0))
    return [w["AB"], w["BC"], w["AC"]]


def switch_layer(wts):
    """Mean learned exc -> dis weight (the connection that also comes from outside the assembly): A->disB, B->disC,
    and every other pair (the rest of the exc cells included)."""
    from collections import defaultdict
    from seq_weights import load
    rows, _ = load(wts)
    asm = lambda n: "ABC"[int(n[4:]) // 80] if int(n[4:]) < 240 else "r"
    per = defaultdict(list)
    for post, _, pre, w, c in rows:
        if post.startswith("dis") and pre.startswith("exc-"):
            per[(c, asm(pre), post[3])].append(w)
    learned = {c for c, a, _ in per if a == "r"}
    pick = lambda f: np.mean([w for (c, a, x), ws in per.items() if c in learned and f(a, x) for w in ws])
    return [pick(lambda a, x: (a, x) == ("A", "B")), pick(lambda a, x: (a, x) == ("B", "C")),
            pick(lambda a, x: (a, x) not in (("A", "B"), ("B", "C")))]


def fig_9e(specs, out):
    fig, (ax1, ax2, ax3) = plt.subplots(1, 3, figsize=(11.5, 3.8), gridspec_kw={"width_ratios": [1.2, 1, 1.1]})
    # Left: completion by network and cue size.
    rs = runs(specs["completion"])
    nets = list(dict.fromkeys(l.split("/")[0] for l, _ in rs))
    cues = list(dict.fromkeys(l.split("/")[1] for l, _ in rs))
    cue_col = {c: col for c, col in zip(cues, [COL["A"], "#9cc4f0", COL["rest"]])}
    for j, cue in enumerate(cues):
        dx = (j - (len(cues) - 1) / 2) * 0.3
        for i, net in enumerate(nets):
            vals = [measures(r)["completion"] for l, r in rs if l == f"{net}/{cue}"]
            if vals:
                dots(ax1, i + dx, vals, cue_col[cue])
                ax1.plot([i + dx - 0.1, i + dx + 0.1], [np.mean(vals)] * 2, color=INK, lw=1.5)
        ax1.plot([], [], "o", color=cue_col[cue], label=f"{cue} cue")
    ax1.set_xticks(range(len(nets)), nets, fontsize=8)
    ax1.axhline(0, color=MUTED, lw=1, ls=":")
    ax1.set_title("Completion, by assembly")
    ax1.set_ylabel("(uncued − rest) / (cued − rest)")
    ax1.set_ylim(min(-0.05, ax1.get_ylim()[0]), ax1.get_ylim()[1] * 1.15)
    ax1.legend(fontsize=7.5, frameon=False, loc="upper left")
    # Middle: the relay, C's answer to the first pulse after the pause.
    rs = runs(specs["relay"])
    labels = list(dict.fromkeys(l for l, _ in rs))
    for i, lab in enumerate(labels):
        for cued, col, dx in [("A", COL["C"], -0.15), (None, COL["rest"], 0.15)]:
            vals = [r.pulses("C", cued)[1] for l, r in rs if l == lab]
            dots(ax2, i + dx, vals, col)
            ax2.plot([i + dx - 0.1, i + dx + 0.1], [np.mean(vals)] * 2, color=INK, lw=1.5)
    ax2.plot([], [], "o", color=COL["C"], label="after a cue to A")
    ax2.plot([], [], "o", color=COL["rest"], label="no cue")
    ax2.legend(fontsize=7.5, frameon=False, loc="upper left")
    ax2.set_xticks(range(len(labels)), labels, fontsize=8)
    ax2.set_ylim(0, None)
    ax2.set_title("C after a 300 ms pause")
    ax2.set_ylabel("C on the next pulse (spikes per neuron)")
    # Right: the sequence layer's weights, or the learned weights onto the switches.
    switch = "switch" in specs
    entries = [e.split(":") for e in specs["switch" if switch else "weights"].split(",")]
    pairs = ["A→disB", "B→disC", "others"] if switch else ["A→B", "B→C", "A→C"]
    w = 0.8 / len(entries)
    top = 0
    for k, (lab, *paths) in enumerate(entries):
        vals = switch_layer(*paths) if switch else seq_layer(*paths)
        top = max(top, max(vals))
        xs = np.arange(3) + (k - (len(entries) - 1) / 2) * w
        ax3.bar(xs, vals, w * 0.92, color=[COL["B"], COL["A"], COL["C"], COL["rest"]][k % 4], label=lab)
    ax3.set_xticks(range(3), pairs)
    ax3.set_ylim(0, top * 1.3)
    ax3.set_ylabel("mean weight (mV)")
    ax3.set_title("What the switches learned" if switch else "What the sequence layer learned")
    ax3.legend(fontsize=7.5, frameon=False, loc="upper right")
    fig.tight_layout()
    fig.savefig(os.path.join(out, specs.get("name", "seq-9e") + ".png"), dpi=150)


def main():
    out = os.path.join(HERE, "..", "docs", "img")
    args = sys.argv[1:]
    if args[:1] == ["--out"]:
        out, args = args[1], args[2:]
    specs = dict(a.split("=", 1) for a in args)
    if "table" in specs:
        table(specs["table"], out)
    if {"completion", "relay"} <= specs.keys() and ({"weights", "switch"} & specs.keys()):
        fig_9e(specs, out)


if __name__ == "__main__":
    main()
