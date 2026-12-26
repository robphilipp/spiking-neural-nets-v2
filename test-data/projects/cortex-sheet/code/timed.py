"""Short patterns in which every cell has its own moment, and that share cells: can they live in the sheet, and can it learn them?

    python timed.py byhand <folder>
"""
import os
import struct
import sys

import numpy as np

import sheet as S
import studies as U

LENGTH = 100  # ms
SHARE = .4  # of the excitatory cells take part in a pattern


def patterns(names="PQ", share=SHARE, length=LENGTH, seed=5):
    """{name: the moment (ms) of every excitatory cell in it; nan: not in it}. Drawn independently, so patterns share cells by chance, at other moments."""
    rng, out = np.random.default_rng(seed), {}
    for p in names:
        at = np.full(S.N_EXC, np.nan)
        c = rng.choice(S.N_EXC, int(share * S.N_EXC), replace=False)
        at[c] = rng.random(len(c)) * length
        out[p] = at
    return out


def play(at, starts, mv=30, until=None, slot=1):
    """Kicks that make cells fire at their moments, the pattern beginning at each of these times (ms); only the cells before `until` ms."""
    out = []
    for i in range(int(np.ceil((until or np.nanmax(at)) / slot))):
        c = np.where((at >= i * slot) & (at < (i + 1) * slot))[0]
        if len(c):
            out.append(([S.name(x, True) for x in c], [s + (i + .5) * slot for s in starts], mv))
    return out


def linked(file, to, pats, mv, first=3, last=15):
    """Raises, in a file of weights, every link from a cell to one whose moment comes first-last ms later in one of the patterns, to mv."""
    post, pre, w, where = U.weights(file)
    data = bytearray(open(file, "rb").read())
    e = (post < S.N_EXC) & (pre < S.N_EXC)
    q = np.zeros(len(w), bool)
    for at in pats.values():
        d = np.full(len(w), np.nan)
        d[e] = at[post[e]] - at[pre[e]]
        q |= (d >= first) & (d <= last)
    for i in np.where(q)[0]:
        struct.pack_into("<f", data, where[i], mv)
    open(to, "wb").write(data)
    return q.sum() / S.N_EXC


def replay(r, at, starts, cued=0, near=5, speeds=(1,)):
    """Of the cells that weren't cued: the share that fires within `near` ms of its moment, on average over the starts (ms); and the same with moments dealt
    anew among them (20 times): mean, greatest. For the best of these speeds."""
    t, w = r[0] * 1000, r[1]
    c = np.where(at >= cued)[0]
    key = np.sort(w * 1e6 + t)
    def share(m, s, v):
        x = c * 1e6 + s + cued + (m - cued) / v
        return (np.searchsorted(key, x + near) > np.searchsorted(key, x - near)).mean()
    rng = np.random.default_rng(0)
    best = lambda m: max((np.mean([share(m, s, v) for s in starts]), v) for v in speeds)
    z = [best(rng.permutation(at[c]))[0] for _ in range(20)]
    a, v = best(at[c])
    return a, np.mean(z), np.max(z), v


BASE = dict(ee=.6, ei=2, ie=5, ii=2.5, spread=U.SPREAD, cap=100, **U.OUTSIDE)
def start(work, more, seed):
    """The weights of a sheet that has learned nothing."""
    file = os.path.join(work, f"timed-start-{more}-{seed}.weights")
    if not os.path.exists(file):
        S.run(work, f"timed-start-{more}-{seed}", .05, seed=seed, **dict(BASE, more=more))
    return file


SPEEDS = (.5, .7, .85, 1, 1.2, 1.5, 2, 3)


def byhand(work, jobs=None, count=6, gap=700):
    """Links set by hand to mv; then the first 20 ms of P and Q in turn, with nothing else. (How strong the links, together with those
    they stand for when there are more inputs; inputs per cell as a multiple; wiring; length in ms)"""
    starts = {p: [1000 + gap * (2 * i + k) for i in range(count)] for k, p in enumerate("PQ")}

    def one(job):
        mv, more, seed, length = job
        pats = patterns(length=length)
        k = dict(BASE, more=more)
        before = start(work, more, seed)
        file = os.path.join(work, f"timed-{mv}-{more}-{seed}-{length}-set.weights")
        n = linked(before, file, pats, mv / more) if mv else 0
        kick = sum((play(at, starts[p], until=20) for p, at in pats.items()), [])
        r = U.go(work, f"timed-hand-{mv}-{more}-{seed}-{length}", 1 + 2 * count * gap / 1000, load=file if mv else before, seed=seed, kick=kick, **k)
        return n, r

    print("# links mV, inputs, wiring, length ms | links raised per cell | excitatory Hz | after a cue: share of the other cells in time (by chance, at most) speed: P | Q | the other pattern")
    jobs = jobs or [(m, x, 1, 100) for x in (1, 2, 3) for m in (0, 4, 6)]
    for more, seed in sorted({j[1:3] for j in jobs}):
        start(work, more, seed)
    for job, (n, r) in U.many(one, jobs):
        pats = patterns(length=job[3])
        x = [replay(r, pats[p], starts[p], 20, speeds=SPEEDS) for p in "PQ"] + [replay(r, pats["Q"], starts["P"], 0, speeds=SPEEDS)]
        print(*job, f"| {n:.1f} | {(r[1] < S.N_EXC).sum() / S.N_EXC / r[0][-1]:.1f} |", " | ".join(f"{a:.3f} ({b:.3f}, {c:.3f}) x{v}" for a, b, c, v in x), flush=True)


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2])
