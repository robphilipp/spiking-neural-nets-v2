"""Reruns the runs behind docs/notes.md and redraws its figures.

  python3 code/plots.py [WORK_DIR]

Runs (into WORK_DIR, default a temporary folder) the evenly spaced ring and jittered copies with
periodic-hidden-103.inputs.toml, for 5 s and 60 s, and draws into docs/figures:
angle-5s.png, angle-radius-5s.png, 60s.png, size10-60s.png and, from docs/data/sweep-*.txt and trained.txt, threshold.png
and no-learning.png.
"""
import collections
import os
import subprocess
import sys
import tempfile

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402
import pyarrow as pa  # noqa: E402
from pyarrow import ipc  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_networks as mk  # noqa: E402
from sweep import ENGINE, INPUTS  # noqa: E402

FIG = os.path.join(HERE, "..", "docs", "figures")
DATA = os.path.join(HERE, "..", "docs", "data")
ORDER = [f"hidden-{c}0{z}" for c in range(1, 6) for z in range(1, 6)]
ROW = {nm: i for i, nm in enumerate(ORDER)}


def run(work, name, seed, deg, mm, seconds):
    d = os.path.join(work, f"{name}-{seconds}")
    if not os.path.exists(d):
        net = mk.EVEN if deg == 0 and mm == 0 else d + ".boo"
        if net != mk.EVEN:
            open(net, "w").write(mk.jitter(seed, deg, mm))
        subprocess.run([ENGINE, "run", net, "--inputs", INPUTS, "--for", f"{seconds}s", "--seed", "1", "--shards", "1",
                        "--record", d, "-q", "--no-weights"], capture_output=True, check=True)
    nt = ipc.open_file(pa.memory_map(os.path.join(d, "neurons.arrow"))).read_all()
    names = dict(zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()))
    sp = ipc.open_stream(pa.memory_map(os.path.join(d, "spikes.arrows"))).read_all()
    return np.asarray(sp.column("t_ns")) / 1e6, np.array([names[i] for i in sp.column("neuron").to_pylist()])


def spreads(t, n):
    """(start s, first-to-last ms) of every complete volley of a column (its 5 cells within 30 ms)."""
    col = np.array([int(x.split("-")[1][0]) for x in n])
    xs, ys = [], []
    for c in range(1, 6):
        tt = np.sort(t[col == c])
        i = 0
        while i < len(tt):
            j = i
            while j + 1 < len(tt) and tt[j + 1] - tt[i] < 30:
                j += 1
            if j - i + 1 == 5:
                xs.append(tt[i] / 1000)
                ys.append(tt[j] - tt[i])
            i = j + 1
    o = np.argsort(xs)
    return np.array(xs)[o], np.array(ys)[o]


def rows(ax):
    ax.set_yticks(range(25), ORDER, fontsize=6)
    for b in range(1, 6):
        ax.axhline(5 * b - 0.5, color="#cccccc", lw=0.5)


def short_runs(work, prefix, mm, out, title):
    runs = [(run(work, "even", 0, 0, 0, 5), "even spacing", "#333333")]
    runs += [(run(work, f"{prefix}{s}", s, 5, mm, 5), f"jitter seed {s}", c)
             for s, c in zip((1, 2, 3), ("#257de0", "#f47230", "#00b894"))]
    fig = plt.figure(figsize=(14, 9))
    gs = fig.add_gridspec(2, 3)
    ax = fig.add_subplot(gs[0, :])
    for k, ((t, n), lab, c) in enumerate(runs[:2]):
        ax.scatter(t / 1000, np.array([ROW[x] for x in n]) + (0.18 if k else -0.18), s=6, c=c, label=lab,
                   marker="|" if k == 0 else "o")
    rows(ax)
    ax.set_xlabel("s")
    ax.set_title(f"Raster: even ring (black ticks) and {title} (blue dots), same input")
    ax.legend(loc="upper left", fontsize=8)
    ax = fig.add_subplot(gs[1, 0])
    for k, ((t, n), lab, c) in enumerate(runs):
        x = np.sort(t[n == "hidden-103"])
        t0 = x[x > 4000][0]
        m = (t >= t0 - 15) & (t < t0 + 245)
        ax.scatter(t[m] - t0, np.array([ROW[q] for q in n[m]]) + (k - 1.5) * 0.15, s=12, c=c, label=lab)
    rows(ax)
    ax.set_xlabel("ms after hidden-103 fires (first lap after 4 s)")
    ax.set_title("One late lap, aligned", fontsize=10)
    ax.legend(fontsize=7, loc="upper left")
    ax = fig.add_subplot(gs[1, 1])
    for (t, n), lab, c in runs:
        x = np.sort(t[n == "hidden-103"])
        x = x[x > 700]
        ax.plot(x[1:] / 1000, np.diff(x), "o-", c=c, label=lab, ms=3)
    ax.set_xlabel("s")
    ax.set_ylabel("ms")
    ax.set_title("Lap time (hidden-103 to hidden-103)", fontsize=10)
    ax.legend(fontsize=7)
    ax = fig.add_subplot(gs[1, 2])
    for (t, n), lab, c in runs:
        xs, ys = spreads(t, n)
        ax.plot(xs, ys, ".", c=c, label=lab, ms=4)
    ax.set_xlabel("s")
    ax.set_ylabel("ms")
    ax.set_title("Spread of each column's volley\n(first to last of its 5 cells)", fontsize=10)
    ax.legend(fontsize=7)
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, out), dpi=110)
    plt.close(fig)


def smooth(y, k):
    return np.convolve(y, np.ones(k) / k, mode="valid")


def long_runs(work):
    runs = [(run(work, "even", 0, 0, 0, 60), "even spacing", "#333333"),
            (run(work, "angle1", 1, 5, 0, 60), "angles ±5° only", "#999999")]
    runs += [(run(work, f"five{s}", s, 5, 5, 60), f"angles+radii ±5, seed {s}", c)
             for s, c in zip((1, 2, 3), ("#257de0", "#f47230", "#00b894"))]
    fig, axs = plt.subplots(1, 3, figsize=(15, 5))
    for (t, n), lab, c in runs:
        x = np.sort(t[n == "hidden-103"])
        x = x[x > 700]
        axs[0].plot(x[1:] / 1000, np.diff(x), "-", c=c, label=lab, lw=1)
        xs, ys = spreads(t, n)
        axs[1].plot(smooth(xs, 25), smooth(ys, 25), "-", c=c, label=lab, lw=1.5)
    axs[0].set(xlabel="s", ylabel="ms", ylim=(235, 280), title="Lap time (hidden-103 to hidden-103)")
    axs[1].set(xlabel="s", ylabel="ms", title="Spread of a column's volley\n(first to last of 5 cells, mean of 25 volleys)")
    for a in axs[:2]:
        a.legend(fontsize=7)
    ax = axs[2]
    for k, ((t, n), lab, c) in enumerate(runs):
        x = np.sort(t[n == "hidden-103"])
        t0 = x[x > 59000 - 260][0]
        m = (t >= t0 - 15) & (t < t0 + 245)
        ax.scatter(t[m] - t0, np.array([ROW[q] for q in n[m]]) + (k - 2) * 0.14, s=10, c=c, label=lab)
    rows(ax)
    ax.set_xlabel("ms after hidden-103 fires (last full lap)")
    ax.set_title("The last lap, aligned")
    ax.legend(fontsize=7, loc="upper left")
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "60s.png"), dpi=110)
    plt.close(fig)

    runs = [(run(work, "even", 0, 0, 0, 60), "even spacing", "#333333"),
            (run(work, "five1", 1, 5, 5, 60), "±5° / ±5 mm, seed 1", "#9ecbf5")]
    runs += [(run(work, f"ten{s}", s, 10, 10, 60), f"±10° / ±10 mm, seed {s}", c)
             for s, c in zip((1, 2, 3), ("#257de0", "#f47230", "#00b894"))]
    fig = plt.figure(figsize=(15, 9))
    gs = fig.add_gridspec(2, 2)
    ax = fig.add_subplot(gs[0, 0])
    for (t, n), lab, c in runs:
        h, e = np.histogram(t, bins=np.arange(0, 60001, 1000))
        ax.plot(e[1:] / 1000, h / 25, c=c, label=lab)
    ax.set(xlabel="s", ylabel="Hz per neuron", title="Firing rate (1 s bins): one wave is about 4 Hz")
    ax.legend(fontsize=8)
    ax = fig.add_subplot(gs[0, 1])
    for (t, n), lab, c in runs:
        x = np.sort(t[n == "hidden-103"])
        x = x[x > 700]
        ax.plot(x[1:] / 1000, np.diff(x), ".", c=c, label=lab, ms=2)
    ax.set(xlabel="s", ylabel="ms", yscale="log", title="Interval between hidden-103's spikes (a lap, when there is one wave)")
    ax.legend(fontsize=8)
    for k, (i, lab, c) in enumerate([(3, "±10° / ±10 mm, seed 2: still one wave", "#f47230"),
                                      (2, "±10° / ±10 mm, seed 1: many waves", "#257de0")]):
        ax = fig.add_subplot(gs[1, k])
        t, n = runs[i][0]
        m = (t > 59000) & (t < 59500)
        ax.scatter(t[m] / 1000, [ROW[q] for q in n[m]], s=8, c=c)
        rows(ax)
        ax.set_xlabel("s")
        ax.set_title(f"Raster 59.0-59.5 s, {lab}", fontsize=10)
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "size10-60s.png"), dpi=110)
    plt.close(fig)


def threshold():
    fig, axs = plt.subplots(1, 2, figsize=(13, 4.8))
    files = [("60", "#9ecbf5", -0.2), ("300", "#257de0", 0.0), ("1200", "#0b3d91", 0.2)]
    for secs, c, dx in files:
        lines = [l.split() for l in open(os.path.join(DATA, f"sweep-{secs}s.txt")) if not l.startswith("#")]
        by = collections.defaultdict(list)
        for a, s, on, last in lines:
            by[float(a)].append(float(last) > 6)
            if on != "-" and float(last) > 6:
                axs[1].scatter(float(a) + dx, max(float(on), 1), s=10, c=c)
        a = sorted(by)
        axs[0].plot(a, [np.mean(by[x]) for x in a], "o-", c=c, label=f"after {secs} s")
        axs[1].scatter([], [], c=c, label=f"{secs} s runs")
    axs[0].set(xlabel="jitter size A (angles ±A°, radii ±A mm)", ylabel="fraction of 20 rings with many waves",
               title="When does the ring break into many waves?", xticks=range(0, 21, 2))
    axs[0].axhline(0.5, color="#cccccc", lw=0.8)
    axs[0].legend()
    axs[1].set(yscale="log", xlabel="jitter size A", ylabel="s (log)", xticks=range(0, 21, 2),
               title="When each ring broke (1 s: the input itself launched two waves)")
    axs[1].legend(fontsize=8)
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "threshold.png"), dpi=110)
    plt.close(fig)


def no_learning():
    """What learning does: the sweep with and without it, and one wave started on trained or initial weights."""
    many = lambda v: np.mean([x > 6 for x in v])  # noqa: E731
    fig, axs = plt.subplots(1, 3, figsize=(16, 4.8))
    for name, c, lab in [("sweep-300s.txt", "#257de0", "with learning"), ("sweep-300s-no-learning.txt", "#333333", "without learning")]:
        by = collections.defaultdict(list)
        for line in open(os.path.join(DATA, name)):
            if line[0] != "#":
                a, _, _, last = line.split()
                by[float(a)].append(float(last))
        a = sorted(by)
        axs[0].plot(a, [many(by[x]) for x in a], "o-", c=c, label=lab)
        dx = 0.2 if c == "#257de0" else -0.2
        axs[1].scatter([x + dx for x in a for _ in by[x]], [y for x in a for y in by[x]], s=10, c=c, label=lab)
    axs[0].set(title="Rings that end with many waves (300 s, usual input)", ylabel="fraction of 20 rings")
    axs[1].set(title="How far they go: rate over the last 10 s", ylabel="Hz per neuron", ylim=(0, 42))
    by = collections.defaultdict(list)
    for line in open(os.path.join(DATA, "trained.txt")):
        if line[0] != "#":
            head, trained, initial, _ = line.split("|")
            by[float(head.split()[0])].append((float(trained.split()[0]), float(initial.split()[0])))
    a = sorted(by)
    axs[2].plot(a, [many([r[0] for r in by[x]]) for x in a], "o-", c="#257de0", label="weights learned in 60 s, then fixed")
    axs[2].plot(a, [many([r[1] for r in by[x]]) for x in a], "o-", c="#333333", label="initial weights, fixed")
    axs[2].set(title="Started with exactly one wave, learning off (300 s)", ylabel="fraction of 20 rings with many waves")
    for ax in axs:
        ax.set_xlabel("jitter size A (angles ±A°, radii ±A mm)")
        ax.legend(fontsize=8)
    for ax in (axs[0], axs[2]):
        ax.set_ylim(-0.03, 1.03)
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "no-learning.png"), dpi=110)
    plt.close(fig)


def main():
    work = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()
    short_runs(work, "angle", 0, "angle-5s.png", "ring with angles ±5°")
    short_runs(work, "five", 5, "angle-radius-5s.png", "ring with angles ±5° and radii ±5 mm")
    long_runs(work)
    threshold()
    no_learning()


if __name__ == "__main__":
    main()
