"""What a broken ring settles into: firing intervals, repeats, locking, and who triggers whom.

  python3 code/patterns.py [WORK_DIR] > docs/data/patterns.txt

Runs 12 jittered rings (sizes 8, 10, 12; seeds 1-4) for 300 s, all of which break into many waves, and analyses
their last 20 s. For comparison it also runs the even ring and the three +-5 rings (one wave) for 60 s and analyses
their last 10 s. Draws docs/figures/patterns.png. Existing runs in WORK_DIR are reused.

Who triggers whom: a spike of neuron B counts as triggered by input A (a neuron of the previous column) if it comes
within 3 ms after a spike of A arrives (A's spike time plus the conduction delay, distance at 1 mm/ms). Chance level:
the same count after shifting every spike train by a random offset of 0-200 ms.
"""
import math
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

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
ORDER = [f"hidden-{c}0{z}" for c in range(1, 6) for z in range(1, 6)]
ROW = {nm: i for i, nm in enumerate(ORDER)}
BROKEN = [(a, s) for a in (8, 10, 12) for s in (1, 2, 3, 4)]
ONE_WAVE = [("even", 0, 0), ("five1", 1, 5), ("five2", 2, 5), ("five3", 3, 5)]


def run(work, name, seed, size, seconds):
    d = os.path.join(work, f"{name}-{seconds}")
    net = mk.EVEN if size == 0 else d + ".boo"
    if size:
        open(net, "w").write(mk.jitter(seed, size, size))
    if not os.path.exists(d):
        subprocess.run([ENGINE, "run", net, "--inputs", INPUTS, "--for", f"{seconds}s", "--seed", "1", "--shards", "1",
                        "--record", d, "-q", "--no-weights"], capture_output=True, check=True)
    return d, net


def load(d, start_ms):
    nt = ipc.open_file(pa.memory_map(os.path.join(d, "neurons.arrow"))).read_all()
    names = dict(zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()))
    sp = ipc.open_stream(pa.memory_map(os.path.join(d, "spikes.arrows"))).read_all()
    t = np.asarray(sp.column("t_ns")) / 1e6
    n = np.array([names[i] for i in sp.column("neuron").to_pylist()])
    m = t > start_ms
    return {nm: np.sort(t[m][n[m] == nm]) for nm in ORDER}


def positions(boo):
    p = {}
    for m in re.finditer(r"name=(hidden-\d+).*?r=([0-9.]+) mm, phi=([-0-9.]+) rad, z=([0-9.]+) mm", open(boo).read()):
        r, ph, z = float(m.group(2)), float(m.group(3)), float(m.group(4))
        p[m.group(1)] = np.array([r * math.cos(ph), r * math.sin(ph), z])
    return p


def intervals(sp):
    isi = [np.diff(x) for x in sp.values()]
    return np.concatenate(isi), np.array([np.median(x) for x in isi]), np.array([x.std() / x.mean() for x in isi])


def repeats(sp, periods=range(5, 601)):
    """(period ms, share of spikes with a spike of the same neuron one period later, +-1 ms), best first."""
    out = []
    for p in periods:
        hit = tot = 0
        for x in sp.values():
            x0 = x[x < x[-1] - p]
            j = np.minimum(np.searchsorted(x, x0 + p - 1), len(x) - 1)
            hit += np.sum(np.abs(x[j] - (x0 + p)) <= 1)
            tot += len(x0)
        out.append((p, hit / tot))
    top = []
    for p, s in sorted(out, key=lambda q: -q[1]):
        if all(abs(p - q) > 3 for q, _ in top):
            top.append((int(p), round(float(s), 2)))
        if len(top) == 3:
            break
    return top


def phase_drift(sp, ref="hidden-103"):
    """Mean locking (vector strength) of each neuron's phase in hidden-103's cycle, over the last 10 s, and how far
    its mean phase moved between the two 10 s halves (cycles)."""
    def phases(lo, hi):
        r = sp[ref][(sp[ref] >= lo) & (sp[ref] < hi)]
        out = {}
        for nm, x in sp.items():
            x = x[(x >= lo) & (x < hi)]
            j = np.searchsorted(r, x) - 1
            ok = (j >= 0) & (j < len(r) - 1)
            z = np.exp(2j * np.pi * (x[ok] - r[j[ok]]) / (r[j[ok] + 1] - r[j[ok]])).mean()
            out[nm] = (np.angle(z) / (2 * np.pi) % 1, abs(z))
        return out
    end = max(x[-1] for x in sp.values())
    a, b = phases(end - 20000, end - 10000), phases(end - 10000, end)
    return (np.mean([b[nm][1] for nm in ORDER]),
            np.mean([abs((b[nm][0] - a[nm][0] + 0.5) % 1 - 0.5) for nm in ORDER]))


def triggers(sp, pos, shift=None):
    """Share of spikes triggered by each neuron's main input and main two inputs; how many neurons each is main of."""
    if shift is not None:
        sp = {k: v + shift.uniform(0, 200) for k, v in sp.items()}
    best, two, main = [], [], []
    for post in ORDER:
        c = int(post[7])
        prev = 5 if c == 1 else c - 1
        x, hits = sp[post], []
        for z in range(1, 6):
            pre = f"hidden-{prev}0{z}"
            arrive = sp[pre] + np.linalg.norm(pos[pre] - pos[post])
            j = np.searchsorted(arrive, x) - 1
            ok = j >= 0
            h = np.zeros(len(x), bool)
            h[ok] = x[ok] - arrive[j[ok]] < 3
            hits.append((h.mean(), pre, h))
        hits.sort(key=lambda q: -q[0])
        best.append(hits[0][0])
        two.append(np.mean(hits[0][2] | hits[1][2]))
        main.append(hits[0][1])
    drives = Counter(main)
    return np.mean(best), np.mean(two), Counter([drives.get(nm, 0) for nm in ORDER])


def main():
    work = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()
    jobs = [(f"b{a}-{s}", s, a, 300) for a, s in BROKEN] + [(nm, s, a, 60) for nm, s, a in ONE_WAVE]
    with ThreadPoolExecutor(4) as ex:
        nets = list(ex.map(lambda j: run(work, *j), jobs))
    rng = np.random.default_rng(0)
    groups = {"even ring": [], "+-5 rings (one wave)": [], "broken rings (12)": []}
    all_isi = []
    print("# Broken rings (300 s runs, last 20 s). Interval: ms between a neuron's spikes.")
    for (a, s), (d, boo) in zip(BROKEN, nets[:len(BROKEN)]):
        sp = load(d, 280000)
        isi, med, cv = intervals(sp)
        all_isi.append(isi)
        lock, drift = phase_drift(sp)
        b, t2, drv = triggers(sp, positions(boo))
        chance = np.mean([triggers(sp, positions(boo), rng)[0] for _ in range(3)])
        groups["broken rings (12)"].append((b, t2, drv, chance))
        print(f"+-{a} seed {s}: {sum(len(x) for x in sp.values()) / 25 / 20:.1f} Hz | interval median {np.median(med):.1f} ms "
              f"(neurons {med.min():.1f}-{med.max():.1f}), CV {np.median(cv):.2f} | repeats {repeats(sp)} | "
              f"locking {lock:.2f}, drift {drift:.3f} cycles | main input {b:.2f}, main two {t2:.2f}, chance {chance:.2f}")
    print("# One-wave rings (60 s runs, last 10 s).")
    for (nm, s, a), (d, boo) in zip(ONE_WAVE, nets[len(BROKEN):]):
        sp = load(d, 50000)
        b, t2, drv = triggers(sp, positions(boo))
        chance = np.mean([triggers(sp, positions(boo), rng)[0] for _ in range(3)])
        groups["even ring" if a == 0 else "+-5 rings (one wave)"].append((b, t2, drv, chance))
        print(f"{nm}: main input {b:.2f}, main two {t2:.2f}, chance {chance:.2f}")
    isi = np.concatenate(all_isi)
    print(f"# All broken rings: interval median {np.median(isi):.1f} ms, min {isi.min():.1f} ms")
    for g, v in groups.items():
        cnt = sum((x[2] for x in v), Counter())
        tot = sum(cnt.values())
        print(f"# {g}: main input {np.mean([x[0] for x in v]):.2f}, main two {np.mean([x[1] for x in v]):.2f}, "
              f"chance {np.mean([x[3] for x in v]):.2f}; share of neurons that are the main input of k neurons: "
              + ", ".join(f"{k}: {cnt[k] / tot:.2f}" for k in range(6)))

    fig = plt.figure(figsize=(15, 9))
    gs = fig.add_gridspec(2, 3)
    for k, (d, start, lab, c) in enumerate([(nets[len(BROKEN)][0], 59500, "even ring (one wave), 59.5-59.65 s", "#333333"),
                                            (nets[4][0], 299500, "±10 ring seed 1 (broken), 299.5-299.65 s", "#257de0")]):
        ax = fig.add_subplot(gs[0, k])
        sp = load(d, start)
        for nm, x in sp.items():
            x = x[x < start + 150]
            ax.scatter(x - start, np.full(len(x), ROW[nm]), s=14, c=c)
        ax.set_yticks(range(25), ORDER, fontsize=6)
        ax.set_xlabel("ms")
        ax.set_title(lab, fontsize=10)
        for b in range(1, 6):
            ax.axhline(5 * b - 0.5, color="#cccccc", lw=0.5)
    ax = fig.add_subplot(gs[0, 2])
    ax.hist(isi, bins=np.arange(18, 40, 0.5), color="#257de0")
    ax.axvline(20, color="#999999", ls="--")
    ax.set_xlabel("ms between a neuron's spikes")
    ax.set_title(f"12 broken rings, last 20 s: every neuron fires\nevery {np.median(isi):.1f} ms (refractory period 20 ms, dashed)",
                 fontsize=10)
    ax = fig.add_subplot(gs[1, 0:2])
    labs = list(groups)
    xx = np.arange(len(labs))
    ax.bar(xx - 0.27, [np.mean([x[0] for x in groups[g]]) for g in labs], 0.27, color="#257de0",
           label="triggered by the neuron's main input")
    ax.bar(xx, [np.mean([x[1] for x in groups[g]]) for g in labs], 0.27, color="#9ecbf5", label="by its main two inputs")
    ax.bar(xx + 0.27, [np.mean([x[3] for x in groups[g]]) for g in labs], 0.27, color="#dddddd",
           label="main input, chance (shifted trains)")
    ax.set_xticks(xx, [g.replace("+-", "±") for g in labs])
    ax.set(ylim=(0, 1.05), ylabel="share of a neuron's spikes")
    ax.legend(fontsize=8, loc="upper right")
    ax.set_title("Who triggers whom: a spike counts as triggered by an input if it comes within 3 ms of its arrival",
                 fontsize=10)
    ax = fig.add_subplot(gs[1, 2])
    for i, (g, c) in enumerate(zip(labs, ["#333333", "#9ecbf5", "#257de0"])):
        cnt = sum((x[2] for x in groups[g]), Counter())
        tot = sum(cnt.values())
        ax.bar(np.arange(6) + (i - 1) * 0.27, [cnt[k] / tot for k in range(6)], 0.27, color=c, label=g.replace("+-", "±"))
    ax.set(xlabel="neurons in the next column a neuron is the main input of", ylabel="share of neurons")
    ax.legend(fontsize=8)
    ax.set_title("Hubs: in broken rings some neurons\ndrive 3-4 neurons, many drive none", fontsize=10)
    fig.tight_layout()
    fig.savefig(os.path.join(FIG, "patterns.png"), dpi=110)


if __name__ == "__main__":
    main()
