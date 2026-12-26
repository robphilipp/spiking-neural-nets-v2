"""The sheet as a dynamical system: do its paths part (chaos), and do they come back (orbits)?

    python orbits.py twins|recur|paths|loosely|figure <folder with the runs of studies.py>
"""
import os
import struct
import sys

import numpy as np

import sheet as S
import studies as U

LOOP = "ABCA-pairs-1-" + U.AROUND


def halved(work, file, to):
    """The same weights at half the strength, for a sheet without dice."""
    to = os.path.join(work, to)
    _, _, w, where = U.weights(file)
    data = bytearray(open(file, "rb").read())
    for i, at in enumerate(where):
        struct.pack_into("<f", data, at, w[i] / 2)
    open(to, "wb").write(data)
    return to


def sheets(work):
    """Three sheets: {name: (file of weights, settings)}."""
    k = {**U.LEARNING, **U.lesson("slow-l"), "cap": 40, **U.OUTSIDE}
    loop = os.path.join(work, f"changed-{LOOP}.weights")
    if not os.path.exists(loop):
        U.changed(work, "ABCA-pairs", 1, U.AROUND)
    return {"before learning": (None, k), "two groups": (os.path.join(work, "train-slow-l.weights"), k), "loop by hand": (loop, k)}


def parted(a, b, start, stop, step=.02, near=.002, n=S.N_EXC):
    """The share of the spikes in one run that have no partner in the other, from the same cell within 2 ms, in steps of time from start on; as a fraction
    of what it is for two unrelated stretches (a against itself, shifted by a second)."""
    def lone(x, y, shift=0.):
        (t, w), (u, v) = x, y
        keep = (t >= start) & (t < stop) & (w < n)
        t, w = t[keep], w[keep]
        key = np.sort(v * 1e4 + u)
        q = w * 1e4 + t + shift
        i = np.searchsorted(key, q)
        d = np.minimum(np.abs(key[np.clip(i, 0, len(key) - 1)] - q), np.abs(key[np.clip(i - 1, 0, len(key) - 1)] - q))
        return t, d > near
    t, x = lone(a[:2], b[:2])
    _, z = lone(a[:2], a[:2], 1.)
    bins = np.arange(start, stop + step / 2, step)
    count = np.histogram(t, bins)[0]
    return bins[:-1] - start, np.histogram(t[x], bins)[0] / np.maximum(count, 1) / z.mean()


def rates(r, g, stop, bin=.05):
    e = np.arange(0, stop + bin / 2, bin)
    return np.array([np.histogram(r[0][np.isin(r[1], c)], e)[0] / len(c) / bin for c in g.values()])


def in_step(x, y, first, last, most=30):
    """How alike the groups' rates in two runs are between two steps of time, each group less its mean, and the same for one run against the other moved by
    0.5 s or more, on average."""
    x, y = x - x[:, 10:].mean(1, keepdims=True), y - y[:, 10:].mean(1, keepdims=True)
    c = lambda s: np.corrcoef(x[:, first:last].ravel(), np.roll(y[:, 10:], s, 1)[:, first - 10:last - 10].ravel())[0, 1]
    return c(0), np.mean([c(s) for s in range(10, y.shape[1] - 20)])


KICKED = [("before learning", True, 2000), ("two groups", True, 2000), ("two groups", True, 500), ("two groups", True, 3200),
          ("before learning", False, 2000), ("two groups", False, 2000), ("loop by hand", False, 2000)]


def twin(work, name, sure, cell, seconds=8, at=2.):
    """Runs a sheet twice, the second time with an extra spike in this cell at 2 s (in the first, a kick of 0.001 mV)."""
    file, k = sheets(work)[name]
    if sure and file:
        to = f"half-{name.replace(' ', '-')}.weights"
        file = os.path.join(work, to) if os.path.exists(os.path.join(work, to)) else halved(work, file, to)
    if not file:
        k = dict(k, stdp=None, istdp=None, scaling=None)
    tag = f"twin-{name.replace(' ', '-')}-{'sure' if sure else 'dice'}-"
    return [U.go(work, tag + (f"{mv}" if mv < 1 or cell == 2000 else f"{mv}-{cell}"), seconds, load=file, sure=sure,
                 kick=[([S.name(cell if mv > 1 else 2000, True)], [at * 1000], mv)], **k) for mv in (.001, 30)]


def twins(work, seconds=8, at=2.):
    """Two runs that are the same, outside input included, but for one extra spike in one cell at 2 s. Without dice every signal gets through, at half the
    strength; with dice, the extra spike also changes which signals get through in the cells it reaches."""
    for i in (0, 1):  # the cells kicked first share their run without a kick
        list(U.many(lambda j: twin(work, *j, seconds, at), [j for j in KICKED if (j[2] != 2000) == i]))
    print("# sheet, dice, cell | rate | before the spike: spikes without a partner | after it: share without, as a fraction of that in unrelated stretches "
          "| groups in step 0-1 s, 1-3 s, 3-6 s after (by chance)")
    for name, sure, cell in KICKED:
        a, b = twin(work, name, sure, cell, seconds, at)
        g = U.trio(work) if "loop" in name else U.groups(work, U.BIG)
        before = parted(a, b, .5, at, step=1.5)[1][0]
        t, d = parted(a, b, at, seconds)
        x, y, n = rates(a, g, seconds), rates(b, g, seconds), int(at / .05)
        same = [in_step(x, y, n + i, n + j) for i, j in ((0, 20), (20, 60), (60, 120))]
        print(name, "| no dice |" if sure else "| dice |", cell, f"| {(a[1] < S.N_EXC).sum() / S.N_EXC / seconds:.1f} Hz | {before:.3f} |",
              " ".join(f"{1000 * (t[i] + .02):.0f}ms {d[i]:.2f}" for i in (1, 2, 4, 7, 11, 17, 24, 49, 99, 199, 298)), "|",
              " ".join(f"{q:.2f} ({z:.2f})" for q, z in same), flush=True)


def dealt(t, w, span, rng, blocks=None):
    """The same spike times and the same count for every cell in each stretch of `span` s, but dealt anew among the cells (of the same block): what only the
    activity of the whole sheet and slower patterns can explain."""
    key = np.floor(t / span).astype(int)
    if blocks is not None:
        key = key * (blocks.max() + 1) + blocks[w]
    old, new = np.lexsort((t, key)), np.lexsort((rng.random(len(t)), key))
    out = np.empty_like(w)
    out[old] = w[new]
    return t, out


def states_of(t, w, bin, start, stop, n=S.N_EXC):
    """Cells x steps of time: the square root of the counts, for each cell as a deviation from its mean in units of its spread, less the mean of all cells."""
    b = int(round((stop - start) / bin))
    x = np.zeros((n, b), np.float32)
    k = (t >= start) & (t < stop) & (w < n)
    np.add.at(x, (w[k], np.minimum(((t[k] - start) / bin).astype(int), b - 1)), 1)
    x = np.sqrt(x)
    x -= x.mean(1, keepdims=True)
    x /= np.maximum(x.std(1, keepdims=True), .02)
    return x - x.mean(0)


def alike(t, w, bin, length, start, stop, gap=1.):
    """How alike (correlation) every two stretches of `length` steps are that begin at least `gap` s apart, order of spikes included."""
    x = states_of(t, w, bin, start, stop)
    g, e = x.T @ x, np.cumsum(np.r_[0, (x ** 2).sum(0)])
    e = e[length:] - e[:-length]
    out = []
    for lag in range(int(round(gap / bin)), len(e)):
        c = np.cumsum(np.r_[0, np.diagonal(g, lag)])
        out.append((c[length:] - c[:-length]) / np.sqrt(e[:len(e) - lag] * e[lag:]))
    return np.concatenate(out)


def returns(t, w, bin, length, start, stop, span=None, blocks=None, times=2):
    """Pairs of stretches more alike than all but one in 10,000 are after dealing the spikes anew: how many times as many as by chance; the greatest likeness;
    the greatest by chance."""
    rng = np.random.default_rng(1)
    x = alike(t, w, bin, length, start, stop)
    z = np.concatenate([alike(*dealt(t, w, span or stop + 1, rng, blocks), bin, length, start, stop) for _ in range(times)])
    return (x > np.quantile(z, .9999)).mean() / 1e-4, x.max(), z.max()


def planted(t, w, cells, times, length=.05, jitter=.002, seed=3):
    """Adds a pattern: each of these cells once, at its own moment within 50 ms, give or take 2 ms."""
    rng = np.random.default_rng(seed)
    at, who = rng.random(cells) * length, rng.choice(S.N_EXC, cells, replace=False)
    t = np.concatenate([t] + [s + at + rng.normal(0, jitter, cells) for s in times])
    w = np.concatenate([w] + [who] * len(times))
    o = np.argsort(t)
    return t[o], w[o]


def ahead(t, w, start, stop, bin=.1, steps=21, best=.001):
    """After the sheet has come back to an earlier state (the 0.1% most alike pairs of moments, 1 s or more apart): how alike the two stretches still are k
    steps later, and how alike the later state is to the one come back to. If the first lasts longer than the second, it follows a path and doesn't just stay."""
    x = states_of(t, w, bin, start, stop)
    x /= np.linalg.norm(x, axis=0)
    m = x.T @ x
    i, j = np.triu_indices(len(m) - steps, int(1 / bin))
    top = np.argsort(m[i, j])[-max(20, int(best * len(i))):]
    i, j = i[top], j[top]
    far = lambda k: j - i - k >= int(.5 / bin)  # not a moment compared with itself
    return [m[i + k, j + k].mean() for k in range(steps)], [m[(i + k)[far(k)], j[far(k)]].mean() for k in range(steps)]


RUNS = {"before learning": ("free-blank", "free-blank-2", "free-blank-3"), "waves, no learning": ("state-waves", "seed-waves-2", "seed-waves-3"),
        "two groups": ("free-slow-l", "free-slow-l-2", "free-slow-l-3"), "three groups": ("free-trio-apart-1",),
        "loop by hand": tuple(f"free-trio-ABCA-pairs-{s}-{U.AROUND}" for s in (1, 2, 3))}


def spikes(work, name, stop):
    d = np.load(os.path.join(work, name + ".npz"))
    t, w = d["t"], d["who"].astype(int)
    k = (t < stop) & (w < S.N_EXC)
    return t[k], w[k], min(stop, np.floor(t[-1] + .1))


def recur(work):
    """Do patterns come back, and at which resolution in time? The order of spikes within stretches of 10 steps, against spikes dealt anew over the whole run
    (any pattern) and within 5 steps (timing finer than that)."""
    print("# sheet | step ms: times as many alike pairs as by chance (greatest likeness, by chance) | the same, only timing finer than 5 steps "
          "| the same, dealt within each group")
    jobs = [(kind, name, 0) for kind in RUNS for name in RUNS[kind] if os.path.exists(os.path.join(work, name + ".npz"))]
    jobs += [("planted", "free-blank", n) for n in (50, 100, 200)]

    def one(job):
        kind, name, cells = job
        t, w, stop = spikes(work, name, 15)
        if cells:
            t, w = planted(t, w, cells, np.linspace(1.5, stop - 1, 8) + .013 * np.arange(8))
        blocks = np.zeros(S.N_EXC, int)
        if "group" in kind or "loop" in kind:
            for i, c in enumerate((U.trio(work) if "trio" in name else U.groups(work, U.BIG)).values()):
                blocks[c] = i + 1
        out = []
        for bin in (.005, .02, .05):
            r = [returns(t, w, bin, 10, 1, stop), returns(t, w, bin, 10, 1, stop, span=5 * bin)]
            if blocks.any():
                r.append(returns(t, w, bin, 10, 1, stop, span=5 * bin, blocks=blocks))
            out.append(f"{1000 * bin:.0f}: " + " | ".join(f"x{a:.0f} ({b:.3f}, {c:.3f})" for a, b, c in r))
        return out

    for (kind, name, cells), r in U.many(one, jobs):
        print(kind, cells or "", name[-60:], "||", " || ".join(r), flush=True)


def paths(work):
    print("# sheet | step ms | after a return, how alike the two stretches still are 0, 1, 2, 3, 5, 7, 10, 15, 20 steps later | how alike the later state is to the one come back to")
    for kind, names in RUNS.items():
        for name in names:
            if os.path.exists(os.path.join(work, name + ".npz")):
                t, w, stop = spikes(work, name, 30)
                bin = .02 if "waves" in kind else .1
                a, b = ahead(t, w, 1, stop, bin=bin)
                k = [0, 1, 2, 3, 5, 7, 10, 15, 20]
                print(kind, "|", int(1000 * bin), "|", " ".join(f"{a[i]:.3f}" for i in k), "|", " ".join(f"{b[i]:.3f}" for i in k), flush=True)


def patches(work, name, n=10):
    """The patch of 200 um that every excitatory cell lies in."""
    d = np.load(os.path.join(work, name + ".npz"))
    x, y = (np.minimum((d[v][:S.N_EXC] / S.SIDE * n).astype(int), n - 1) for v in "xy")
    return x * n + y


def field(t, w, where, bin, start, stop):
    """Patches x steps of time: as `states_of`, but of all cells of a patch together, whichever of them fired."""
    b = int(round((stop - start) / bin))
    x = np.zeros((where.max() + 1, b))
    k = (t >= start) & (t < stop) & (w < S.N_EXC)
    np.add.at(x, (where[w[k]], np.minimum(((t[k] - start) / bin).astype(int), b - 1)), 1)
    x = np.sqrt(x)
    x -= x.mean(1, keepdims=True)
    x /= np.maximum(x.std(1, keepdims=True), .02)
    return x - x.mean(0)


def loosely(work):
    """As `recur`, but a pattern is where and when the sheet is active, not which cell fires."""
    def sims(x, length, gap):
        g, e = x.T @ x, np.cumsum(np.r_[0, (x ** 2).sum(0)])
        e = e[length:] - e[:-length]
        out = []
        for lag in range(gap, len(e)):
            c = np.cumsum(np.r_[0, np.diagonal(g, lag)])
            out.append((c[length:] - c[:-length]) / np.sqrt(e[:len(e) - lag] * e[lag:]))
        return np.concatenate(out)

    print("# sheet | step ms: pairs more alike than all but one in 1000 by chance, as a multiple (likeness of the best 0.1%, by chance) | the same, only timing finer than "
          "5 steps | the same, with the pulses of whole groups kept")
    for kind, names in RUNS.items():
        for name in names:
            if not os.path.exists(os.path.join(work, name + ".npz")):
                continue
            t, w, stop = spikes(work, name, 15)
            p, blocks = patches(work, name), None
            if "group" in kind or "loop" in kind:
                blocks = np.zeros(S.N_EXC, int)
                for i, c in enumerate((U.trio(work) if "trio" in name else U.groups(work, U.BIG)).values()):
                    blocks[c] = i + 1
            out = []
            for bin in (.01, .02, .05):
                x, r = sims(field(t, w, p, bin, 1, stop), 10, int(1 / bin)), []
                for span, b in [(stop + 1, None), (5 * bin, None)] + [(5 * bin, blocks)] * (blocks is not None):
                    rng = np.random.default_rng(1)
                    z = np.concatenate([sims(field(*dealt(t, w, span, rng, b), p, bin, 1, stop), 10, int(1 / bin)) for _ in range(3)])
                    r.append(f"x{(x > np.quantile(z, .999)).mean() / 1e-3:.0f} ({np.quantile(x, .999):.2f}, {np.quantile(z, .999):.2f})")
                out.append(f"{1000 * bin:.0f}: " + " | ".join(r))
            print(kind, "||", " || ".join(out), flush=True)


def figure(work):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    plt.rcParams.update({"font.size": 9, "axes.titlesize": 10, "axes.spines.top": False, "axes.spines.right": False})
    blue, orange, gray = "#1f5fb4", "#e07b1f", "#8a8a8a"
    fig, ax = plt.subplots(2, 3, figsize=(15, 8), layout="constrained")
    a = ax[0, 0]
    for name, cell, c in (("before learning", 2000, gray), ("two groups", 2000, blue), ("two groups", 500, "#7aa6dd"), ("two groups", 3200, "#123a70")):
        x, y = twin(work, name, True, cell)
        t, d = parted(x, y, 2, 8, step=.02)
        a.plot(1000 * (t[:30] + .01), d[:30], "-o", ms=3, c=c, label=f"{name}, cell {cell}")
    a.set(xlabel="ms after one extra spike in one cell", ylabel="spikes that differ (1: as in unrelated stretches)", ylim=(0, 1.15), title="Single spikes: the two runs part within 0.2 s")
    a.legend(frameon=False, loc="lower right")
    g = U.groups(work, U.BIG)
    for a, cell, title in ((ax[0, 1], 2000, "Groups: here the turns stay in step"), (ax[0, 2], 500, "Another cell: still turns, but the other way around")):
        for r, (run, up) in enumerate(zip(twin(work, "two groups", True, cell), (45, 0))):
            y = rates(run, g, 8)
            for q, c, l in zip(y, (blue, orange), "AB"):
                a.plot(np.arange(len(q)) * .05 + .025 - 2, np.convolve(q, np.ones(3) / 3, "same") + up, c=c, label=l if r else None)
            a.text(-1.95, up + 34, "with the extra spike" if r else "without", va="top")
        a.axvline(0, c="k", lw=.8, ls=":")
        a.set(xlim=(-2, 6), ylim=(0, 84), yticks=[0, 20, 45, 65], yticklabels=["0", "20", "0", "20"], xlabel="s after the extra spike", ylabel="spikes/s per cell", title=title)
        a.legend(frameon=False, loc="upper right", ncols=2)
    for a, kind, title in ((ax[1, 0], "before learning", "Before learning: nothing comes back"), (ax[1, 1], "two groups", "Two groups: earlier states come back")):
        t, w, stop = spikes(work, RUNS[kind][0], 9)
        x = states_of(t, w, .05, 1, stop)
        x /= np.linalg.norm(x, axis=0)
        m = x.T @ x
        np.fill_diagonal(m, np.nan)
        p = a.imshow(m, origin="lower", extent=(1, stop, 1, stop), cmap="RdBu_r", vmin=-.12, vmax=.12, interpolation="nearest")
        a.set(xlabel="s", ylabel="s", title=title)
    fig.colorbar(p, ax=ax[1, 1], label="likeness of the two moments (correlation)")
    a = ax[1, 2]
    a.axhline(0, c="k", lw=.6)
    for n, name in enumerate(RUNS["loop by hand"]):
        t, w, stop = spikes(work, name, 30)
        go_on, stay = ahead(t, w, 1, stop)
        k = np.arange(len(stay)) / 10
        a.plot(k, go_on, c=blue, label=None if n else "the two stretches, moving on together")
        a.plot(k, stay, c=orange, label=None if n else "the later state and the one come back to")
    a.set(xlabel="s after a return", ylabel="likeness (correlation)", title="Loop by hand, 3 wirings: after a return")
    a.legend(frameon=False)
    fig.savefig(os.path.join(S.HERE, "..", "docs", "figures", "orbits.png"), dpi=130)


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2])
