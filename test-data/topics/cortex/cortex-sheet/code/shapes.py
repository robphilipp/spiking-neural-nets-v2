"""Shapes of activity that move through the sheet: can it learn them, and do they come back? Which cells carry them differs from time to time.

    python shapes.py teach|recall|free <folder>
"""
import os
import sys

import numpy as np

import orbits as O
import sheet as S
import studies as U

STATIONS, APART, RADIUS = 5, 280, 230  # a shape passes 5 places, um apart; each a disk
VERSIONS, PART = 4, .6  # each repetition uses one of 4 random choices of 60% of the cells
CENTER = S.SIDE / 2
PATHS = {"P": (1, 0), "Q": (0, 1)}  # left to right, and bottom to top: they cross in the middle


def where(work):
    d = np.load(os.path.join(work, f"het-0.6-{U.SPREAD}.npz"))
    return d["x"][:S.N_EXC], d["y"][:S.N_EXC]


def places(work, seed=1):
    """{shape: the cells of each of its places, in order}."""
    x, y = where_of(work, seed)
    out = {}
    for p, (a, b) in PATHS.items():
        out[p] = [np.where(np.hypot(x - CENTER - a * k * APART, y - CENTER - b * k * APART) < RADIUS)[0] for k in range(-(STATIONS // 2), STATIONS // 2 + 1)]
    return out


def where_of(work, seed):
    """Where the cells are. The seed of a run decides the wiring only; the places come with the network."""
    return where(work)


def settings(name="slow-l"):
    k = {**U.LEARNING, **U.lesson(name), "cap": 20, **U.OUTSIDE}
    return k


def lessons(work, step, ms, hz, scrambled=False):
    """The arguments of `sheet.course_source`: P and Q in turn, a place every `step` ms, each for `ms`."""
    rng = np.random.default_rng(7)
    groups, plan = {}, []
    for v in range(VERSIONS):
        for p, cells in places(work).items():
            order = rng.permutation(STATIONS) if scrambled else np.arange(STATIONS)
            kind = {}
            for k, c in enumerate(cells):
                groups[f"{p}{'abcd'[v]}{k}"] = U.named(np.sort(rng.choice(c, int(PART * len(c)), replace=False)))
                kind[f"{p}{'abcd'[v]}{k}"] = int(order[k]) * step
            plan.append(kind)
    return dict(groups=groups, plan=plan, ms=ms, hz=hz, mv=2)


def links(work, file):
    """Mean weight (mV, with the slow part) of the links along each shape: onto places 100-450 um further on, as far back, and within 100 um; and of all."""
    x, y = where(work)
    post, pre, w, _ = U.weights(file)
    e = (post < S.N_EXC) & (pre < S.N_EXC)
    post, pre, w = post[e], pre[e], w[e] * (1 + .094 * 40)
    out = {}
    for p, (a, b) in PATHS.items():
        on = np.zeros(S.N_EXC, bool)
        on[np.concatenate(places(work)[p])] = True
        q = on[post] & on[pre]
        d = a * (x[post] - x[pre]) + b * (y[post] - y[pre])
        out[p] = tuple(w[q & m].mean() for m in ((d > 100) & (d < 450), (d < -100) & (d > -450), abs(d) <= 100))
    return out, w.mean()


# name: (ms from place to place, ms at each, extra events per second, weakening as a multiple, scrambled)
TAUGHT = {"slow": (60, 100, 4000, 1, False), "fast": (30, 60, 4000, 1, False), "gentle": (60, 100, 2400, 1, False), "scrambled": (60, 100, 4000, 1, True),
          "quick": (15, 25, 4000, 1, False), "quick-weak": (15, 25, 4000, 1.25, False), "quickest": (10, 20, 4000, 1, False),
          "quick-scrambled": (15, 25, 4000, 1, True)}


def taught(work, name, chunk, seed=1, length=700, each=12):
    """The file of weights after so many chunks of 12 s of lessons (0: none), and the spikes of the last."""
    k = settings()
    if not chunk:
        file = os.path.join(work, f"shape-none-{seed}")
        if not os.path.exists(file + ".weights"):
            S.run(work, f"shape-none-{seed}", .01, seed=seed, **k)
        return file + ".weights", None
    step, ms, hz, down, scrambled = TAUGHT[name]
    k["stdp"] = (k["stdp"][0] * down, k["stdp"][1])
    before, _ = taught(work, name, chunk - 1, seed)
    n = VERSIONS * len(PATHS)
    course = dict(lessons(work, step, ms, hz, scrambled), count=int(np.ceil((each - .5) * 1000 / length / n)), length=length, order="shuffled")
    r = U.go(work, f"shape-{name}-{seed}-{chunk}", each, load=before, frozen=False, seed=seed, course=course, **k)
    return os.path.join(work, f"shape-{name}-{seed}-{chunk}.weights"), r


def teach(work, jobs=None, chunks=3):
    jobs = jobs or [(n, 1) for n in TAUGHT]
    for s in {j[1] for j in jobs}:
        taught(work, None, 0, s)
    print("# lesson, wiring, s taught | mV forwards / back / near, for P and Q; all | Hz in the places, elsewhere", flush=True)

    def one(job):
        out = []
        for c in range(1, chunks + 1):
            file, r = taught(work, job[0], c, job[1])
            l, m = links(work, file)
            on = np.unique(np.concatenate(sum(places(work).values(), [])))
            e = r[1] < S.N_EXC
            n = np.isin(r[1], on).sum()
            line = " ".join([*map(str, job), str(12 * c), "|", "  ".join(f"{p} " + "/".join(f"{v:.2f}" for v in x) for p, x in l.items()),
                             f"; {m:.2f} | {n / len(on) / 12:.1f} {(e.sum() - n) / (S.N_EXC - len(on)) / 12:.1f}"])
            print(line, flush=True)
            out.append(line)
        return out

    for _ in U.many(one, jobs):
        pass


CUES = {"P first": ("P", 0), "Q first": ("Q", 0), "P last": ("P", -1), "Q last": ("Q", -1)}


def recall(work, jobs=None, count=5, length=800, ms=60):
    """Nothing learns. Only the first (or the last) place of a shape is activated, for 60 ms. Does the rest follow, in order? Extra spikes per cell in the
    five places in the 300 ms after the start, over those in the 200 ms before it; and when (ms) half of them have come."""
    jobs = jobs or [("slow", 1, 0), ("fast", 1, 2), ("fast", 1, 3)]
    p = places(work)
    k = settings()

    def one(job):
        name, seed, chunk = job
        course = dict(groups={f"C{i}": U.named(p[s][at]) for i, (s, at) in enumerate(CUES.values())}, plan=[{f"C{i}": 0} for i in range(len(CUES))],
                      count=count, length=length, ms=ms, hz=4000, mv=2, start=1000, order="alternating")
        return U.go(work, f"shape-recall-{name}-{seed}-{chunk}", 1 + count * len(CUES) * length / 1000, load=taught(work, name, chunk, seed)[0], seed=seed,
                    course=course, **k)

    print("# lesson, wiring, chunks of 12 s | cue: extra spikes per cell in places 1-5 | ms at which half of them have come")
    for job, r in U.many(one, jobs):
        for i, (cue, (s, _)) in enumerate(CUES.items()):
            starts = 1 + (np.arange(count) * len(CUES) + i) * length / 1000
            out = []
            for c in p[s]:
                t = r[0][np.isin(r[1], c)]
                rel = np.concatenate([t - a for a in starts])
                on, off = rel[(rel >= 0) & (rel < .3)], ((rel >= -.2) & (rel < 0)).sum() * 1.5
                h = np.cumsum(np.histogram(on, np.arange(0, .301, .005))[0] - off / 60)
                out.append(((len(on) - off) / len(c) / count, 5 * (np.argmax(h >= h[-1] / 2) + 1) if h[-1] > .1 * len(c) * count else np.nan))
            print(*job, "|", cue, "|", " ".join(f"{a:.2f}" for a, _ in out), "|", " ".join(f"{b:.0f}" for _, b in out), flush=True)


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2])
