"""Draws docs/figures from docs/data (written by realistic.py): phase.png, states.png, and network.png (which
runs two rings).

  python3 code/plots.py [WORK_DIR]
"""
import math
import os
import re
import subprocess
import sys
import tempfile

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
import pyarrow as pa  # noqa: E402
from matplotlib.patches import Patch, Rectangle  # noqa: E402
from pyarrow import ipc  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import realistic as R  # noqa: E402

DATA, FIG = os.path.join(HERE, "..", "docs", "data"), os.path.join(HERE, "..", "docs", "figures")
STATES = {"silent": ("#d9dce1", "silent (the wave dies)"), "one": ("#257de0", "one wave (about 4 Hz)"),
          "few": ("#f2b84b", "a few waves (6-20 Hz)"), "many": ("#c8452d", "saturated (above 20 Hz)")}
COLOURS = ["#257de0", "#e07b25", "#2e9e5b", "#9a4fc4", "#c8452d"]


def state(hz):
    return "silent" if hz < 1 else "one" if hz <= 6 else "few" if hz < 20 else "many"


def phase():
    cells = {}
    for line in open(os.path.join(DATA, "phase.txt")):
        if line[0] != "#":
            head, hz = line.split("|")
            rule, w, a = head.split()
            cells[(rule, float(w), int(a))] = [float(x) for x in hz.split()]
    ws, sizes = sorted({k[1] for k in cells}), sorted({k[2] for k in cells})
    fig, axs = plt.subplots(1, 3, figsize=(16, 6.2), sharey=True)
    for ax, (rule, title) in zip(axs, [("off", "No learning"),
                                       ("original", "Original STDP\n(additive, one input can fire a neuron, no competition)"),
                                       ("realistic", "More realistic learning\n(capped, inputs compete, weight-dependent)")]):
        for i, a in enumerate(sizes):
            for j, w in enumerate(ws):
                v = cells[(rule, w, a)]
                if a == 0:
                    ax.add_patch(Rectangle((i - .45, j - .45), .9, .9, fc=STATES[state(v[0])][0], ec="white", lw=.4))
                    continue
                for s, hz in enumerate(v):
                    ax.add_patch(Rectangle((i - .45 + s % 3 * .3, j - .45 + s // 3 * .45), .3, .45,
                                           fc=STATES[state(hz)][0], ec="white", lw=.4))
        ax.set(xlim=(-.5, len(sizes) - .5), ylim=(-.5, len(ws) - .5), xlabel="disorder: jitter of each neuron (degrees and mm)")
        ax.set_title(title, fontsize=11)
        ax.set_xticks(range(len(sizes)), ["even"] + [f"±{a}" for a in sizes[1:]])
        ax.set_yticks(range(len(ws)), [f"{w:g}" for w in ws])
        ax.tick_params(length=0)
        for s in ax.spines.values():
            s.set_visible(False)
    axs[0].set_ylabel("coupling: initial weight per synapse (mV; threshold 5 mV, 5 inputs)")
    fig.legend(handles=[Patch(color=c, label=lab) for c, lab in STATES.values()], loc="lower center", ncol=4, frameon=False)
    fig.suptitle("The ring after 120 s, started with one wave, with a 20 ms membrane leak. Each small square is one random ring",
                 fontsize=12)
    fig.tight_layout(rect=(0, .05, 1, .97))
    fig.savefig(os.path.join(FIG, "phase.png"), dpi=130)
    plt.close(fig)


NAMES = [f"hidden-{c}0{z}" for c in range(1, 6) for z in range(1, 6)]
EDGES = [(f"hidden-{c}0{a}", f"hidden-{c % 5 + 1}0{b}") for c in range(1, 6) for a in range(1, 6) for b in range(1, 6)]


def positions(text):
    out = {}
    for m in re.finditer(r"name=(hidden-\d+).*?r=([0-9.]+) mm, phi=([-0-9.]+) rad, z=([0-9.]+) mm", text):
        r, phi, z = float(m[2]), float(m[3]), float(m[4])
        out[m[1]] = (r * math.cos(phi), r * math.sin(phi), z)
    return out


def learned(work, rule, size, seed):
    """Every synapse's weight after 120 s, and Hz per neuron over the last 10 s."""
    p = os.path.join(work, f"net-{rule}")
    open(p + ".boo", "w").write(R.network(rule, size, seed))
    subprocess.run([R.ENGINE, "run", p + ".boo", "--for", "120s", "--seed", "1", "--shards", "1", "--record", p, "-q",
                    "--stimulate", "hidden-10:6"], check=True, capture_output=True)
    nt = ipc.open_file(pa.memory_map(os.path.join(p, "neurons.arrow"))).read_all()
    names = dict(zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()))
    ids = np.array(sorted(names), dtype=np.uint64)
    t = ipc.open_stream(pa.memory_map(os.path.join(p, "weights.arrows"))).read_all()
    index = lambda c: np.searchsorted(ids, np.asarray(t.column(c)).astype(np.uint64))  # noqa: E731
    last, at = np.unique((index("pre") * 25 + index("post"))[::-1], return_index=True)
    after = np.asarray(t.column("after"))[::-1]
    w = {e: 2.5 for e in EDGES}
    for k, i in zip(last, at):
        e = (names[int(ids[k // 25])], names[int(ids[k % 25])])
        assert e in w
        w[e] = float(after[i])
    s = np.asarray(ipc.open_stream(pa.memory_map(os.path.join(p, "spikes.arrows"))).read_all().column("t_ns")) / 1e9
    return w, (s > 110).sum() / 250


def network(work, size=10, seed=1):
    even, jit = positions(open(R.mk.EVEN).read()), positions(R.network("realistic", size, seed))
    fig = plt.figure(figsize=(16, 11.5))
    gs = fig.add_gridspec(2, 3, height_ratios=[1.15, 1], hspace=.18)
    for k, (pos, title) in enumerate([(even, "The even ring: 5 columns of 5 neurons, radius 40 mm"),
                                      (jit, f"A jittered ring: ±{size}° and ±{size} mm (seed {seed})")]):
        ax = fig.add_subplot(gs[0, k], projection="3d")
        for a, b in EDGES:
            ax.plot(*zip(pos[a], pos[b]), c=COLOURS[int(a[7]) - 1], lw=.5, alpha=.35)
        for n in NAMES:
            ax.scatter(*pos[n], s=45, c=COLOURS[int(n[7]) - 1], edgecolors="white", linewidths=.6, depthshade=False)
        for c in range(1, 6):
            x, y, _ = np.mean([pos[f"hidden-{c}0{z}"] for z in range(1, 6)], 0)
            ax.text(x * 1.25, y * 1.25, 50, f"column {c}", ha="center", color=COLOURS[c - 1], fontsize=9)
        ax.set(xlim=(-45, 45), ylim=(-45, 45), zlim=(0, 50), title=title)
        ax.set_box_aspect((1, 1, .6))
        ax.view_init(32, -60)
        ax.tick_params(labelsize=7)
        ax.set_zlabel("height (mm)", fontsize=8)
    ax = fig.add_subplot(gs[0, 2])
    th = np.linspace(0, 2 * np.pi, 200)
    ax.plot(40 * np.cos(th), 40 * np.sin(th), c="#cccccc", lw=1)
    for n in NAMES:
        c = COLOURS[int(n[7]) - 1]
        ax.plot([even[n][0], jit[n][0]], [even[n][1], jit[n][1]], c=c, lw=.6, alpha=.6)
        ax.scatter(*jit[n][:2], s=32, c=c)
    for c in range(5):
        ax.scatter(*even[f"hidden-{c + 1}01"][:2], s=70, facecolors="none", edgecolors="#333333", zorder=5)
        a0 = 2 * np.pi * c / 5 + .42
        ax.annotate("", (26 * math.cos(a0 + .42), 26 * math.sin(a0 + .42)), (26 * math.cos(a0), 26 * math.sin(a0)),
                    arrowprops=dict(arrowstyle="->", color="#777777", lw=1.5))
    ax.text(0, 0, "a wave goes round\nin about 250 ms", ha="center", va="center", fontsize=9, color="#555555")
    ax.set(aspect="equal", title="From above: circles = even columns,\ndots = the jittered neurons", xlabel="mm", ylabel="mm")
    panels = [({e: 2.5 for e in EDGES}, "Before learning: 25 links per column pair, all 2.5 mV")]
    for rule, label in [("original", "Original STDP"), ("realistic", "More realistic learning")]:
        w, hz = learned(work, rule, size, seed)
        v = np.array(list(w.values()))
        cap = 5 if rule == "original" else 4
        print(f"{rule}: {hz:.1f} Hz; within 0.1 mV of the {cap} mV cap: {(v > cap - .1).sum()} of 125; "
              f"median {np.median(v):.2f} mV; below 1.6 mV: {(v < 1.6).sum()}")
        panels.append((w, f"{label}, after 120 s: {STATES[state(hz)][1].split(' (')[0]} ({hz:.0f} Hz)"))
    for k, (w, title) in enumerate(panels):
        ax = fig.add_subplot(gs[1, k])
        for a, b in EDGES:
            c, v = int(a[7]), w[(a, b)]
            ax.plot([c, c + 1], [jit[a][2], jit[b][2]], c=COLOURS[c - 1], lw=.9 * v, alpha=min(1, .06 + v / 5 * .85))
        for c in range(1, 7):
            for z in range(1, 6):
                ax.scatter(c, 10 * (z - 1), s=60, c=COLOURS[(c - 1) % 5], edgecolors="white", zorder=5)
        ax.set_xticks(range(1, 7), ["1", "2", "3", "4", "5", "1 again"])
        ax.set(xlabel="column (the ring unrolled)", ylabel="height (mm)", title=title)
        ax.spines[["top", "right"]].set_visible(False)
    fig.text(.5, .02, "Top: lines are connections. Bottom: line thickness and darkness = synaptic weight; the same "
             f"±{size} ring in all three.", ha="center", color="#444444")
    fig.savefig(os.path.join(FIG, "network.png"), dpi=115, bbox_inches="tight")
    plt.close(fig)


def states():
    """Which rule keeps one wave; what becomes of K waves; the number of waves over 20 minutes."""
    fig, axs = plt.subplots(1, 3, figsize=(17, 5))
    rules = {}
    for line in open(os.path.join(DATA, "rules.txt")):
        if line[0] != "#":
            head, _, n = line.split("|")
            rule, a = head.split()
            rules.setdefault(rule, []).append((int(a), int(n.split()[1]) / 20))
    look = {"off": ("#333333", "no learning"), "original": ("#c8452d", "original STDP"), "cap": ("#f2b84b", "+ cap"),
            "norm": ("#2e9e5b", "+ competition"), "soft": ("#9a4fc4", "+ weight-dependent"),
            "realistic": ("#257de0", "all three")}
    for rule, v in rules.items():
        axs[0].plot(*zip(*v), "o-", c=look[rule][0], label=look[rule][1], lw=3 if rule == "realistic" else 1.5)
    axs[0].set(title="Rings with one wave after 200 s", xlabel="jitter size (degrees and mm)", ylabel="fraction of 20 rings")
    axs[0].legend(fontsize=8)
    rng = np.random.default_rng(0)
    for line in open(os.path.join(DATA, "count.txt")):
        head, v = (line.split("|") + [""])[:2]
        if line[0] != "#" and head.startswith("realistic"):
            _, a, k, _ = head.split()
            size = {"0": 90, "5": 16, "10": 16}[a]
            dx = {"0": 0, "5": -.2, "10": .2}[a]
            axs[1].scatter(int(k) + dx + (0 if a == "0" else rng.uniform(-.08, .08)), float(v.split()[1]) / 4.05, s=size,
                           c={"0": "none", "5": "#257de0", "10": "#e07b25"}[a], edgecolors="#333333" if a == "0" else "none")
    axs[1].plot([.5, 8.5], [.5, 8.5], c="#cccccc", lw=1, zorder=0)
    for c, e, lab in [("none", "#333333", "even ring"), ("#257de0", "none", "±5, 10 rings"), ("#e07b25", "none", "±10, 10 rings")]:
        axs[1].scatter([], [], c=c, edgecolors=e, label=lab)
    axs[1].set(title="Does a ring keep the waves it is given? (200 s)", xlabel="waves started",
               ylabel="waves at the end (rate / 4.05 Hz)")
    axs[1].legend(fontsize=8)
    want = {("0", "0", "4", "1"): ("#333333", "even: keeps four"), ("5", "0", "4", "6"): ("#257de0", "±5, seed 6: loses waves"),
            ("10", "10", "4", "5"): ("#e07b25", "±10, seed 5, weak noise: grows"),
            ("15", "0", "4", "6"): ("#9a4fc4", "±15, seed 6: wanders"), ("15", "0", "4", "5"): ("#c8452d", "±15, seed 5: dies")}
    for line in open(os.path.join(DATA, "long.txt")):
        head, _, v = (line.split("|") + ["", ""])[:3]
        if tuple(head.split()) in want:
            c, lab = want[tuple(head.split())]
            y = [float(x) for x in v.split()]
            axs[2].plot([(i * 50 + 25) / 60 for i in range(len(y))], y, c=c, label=lab)
    axs[2].set(title="The number of waves over 20 minutes, started with four", xlabel="minutes", ylabel="waves", ylim=(-.3, 10))
    axs[2].legend(fontsize=8, ncol=2, loc="upper center")
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "states.png"), dpi=120)
    plt.close(fig)


def main():
    work = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()
    phase()
    states()
    network(work)


if __name__ == "__main__":
    main()
