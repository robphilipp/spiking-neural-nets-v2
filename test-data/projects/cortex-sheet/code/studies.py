"""The studies of docs/notes.md.

    python3 studies.py PART WORKDIR > ../docs/data/PART.txt

PART: border, states, seeds, learn, ends (after learn), targets, control (see each function). Needs numpy, pyarrow and target/release/spikes. Spikes of the runs that
the figures show are kept in WORKDIR (*.npz).
"""
import os
import struct
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np

import sheet as S

OUTSIDE = dict(drive=1000, drive_mv=1.0)
STATES = [("irregular", 0.6), ("waves", 0.9), ("bursts", 1.2)]


def go(work, name, seconds, **k):
    """Runs a sheet (or reads the run) and returns its spikes."""
    file = os.path.join(work, name + ".npz")
    if not os.path.exists(file):
        t, who, xy, _ = S.run(work, name, seconds, **k)
        np.savez_compressed(file, t=t, who=who.astype(np.int16), x=xy["x"], y=xy["y"])
    d = np.load(file)
    return d["t"], d["who"].astype(int), dict(x=d["x"], y=d["y"])


def many(f, jobs):
    with ThreadPoolExecutor(4) as ex:
        yield from zip(jobs, ex.map(f, jobs))


def border(work):
    """Excitation between excitatory cells against inhibition: 5 s, the first left out."""
    jobs = [(ee, ie) for ie in (2.5, 5, 10) for ee in (0.3, 0.6, 0.8, 0.9, 1.0, 1.2)]
    print("# ee_mv ie_mv | measures from 1 to 5 s; corr: 0-200, 200-500, 500-1000, >1000 um")
    for (ee, ie), m in many(lambda j: S.measure(*go(work, f"border-{j[0]}-{j[1]}", 5, ee=j[0], ei=2, ie=j[1], ii=j[1] / 2, **OUTSIDE), 1, 5),
                            jobs):
        print(ee, ie, "|", S.show(m), flush=True)


def control(work):
    """What the connections do: the irregular sheet without some of them."""
    jobs = [("all", dict()), ("no E to E", dict(ee=.001)), ("no inhibition", dict(ee=.001, ie=.001, ii=.001)), ("no outside input", dict(drive_mv=.001))]
    for (name, k), m in many(lambda j: S.measure(*go(work, "control-" + j[0].replace(" ", "-"), 5,
                                                     **{**dict(ee=.6, ei=2, ie=5, ii=2.5), **OUTSIDE, **j[1]}), 1, 5), jobs):
        print(name, "|", S.show(m), flush=True)


def events(t, who, xy, start, stop, shuffle=None):
    """Waves: for each peak of the whole sheet's firing, when it reaches each of 100 squares of 200 um. Rows of (time, share
    of squares reached, speed in m/s and R2 of a plane fitted to the times). shuffle: a generator that permutes the squares."""
    k = (who < S.N_EXC) & (t >= start) & (t < stop)
    t, who = t[k], who[k]
    n = np.convolve(np.histogram(t, np.arange(start, stop + 1e-9, .001))[0], np.ones(5) / 5, "same")
    square = np.minimum(xy["x"][who] // 200, 9) * 10 + np.minimum(xy["y"][who] // 200, 9)
    out = []
    limit = n.mean() + 2 * np.sqrt(n.mean() / 5)  # above what independent cells reach
    peaks = [i for i in range(20, len(n) - 20) if n[i] > limit and n[i] == n[i - 20:i + 21].max() and n[i] > n[i - 20:i].max()]
    for i in peaks:
        at = start + (i + .5) * .001
        a, b = np.searchsorted(t, [at - .015, at + .015])
        s, tt = square[a:b].astype(int), t[a:b]
        c = np.bincount(s, minlength=100)
        reached = np.where(c >= 5)[0]
        if len(reached) < 10:
            out.append((at, len(reached) / 100, np.nan, np.nan))
            continue
        when = np.array([np.median(tt[s == q]) for q in reached])
        where = reached if shuffle is None else shuffle.permutation(reached)
        A = np.c_[where // 10 * .2, where % 10 * .2, np.ones(len(where))]  # mm
        fit, *_ = np.linalg.lstsq(A, when * 1000, rcond=None)
        r2 = 1 - ((when * 1000 - A @ fit) ** 2).sum() / max(((when - when.mean()) ** 2).sum() * 1e6, 1e-9)
        out.append((at, len(reached) / 100, 1 / max(np.hypot(*fit[:2]), 1e-9), r2))
    return np.array(out).reshape(-1, 4)


def states(work):
    """One run of 16 s of each state; the first second is left out."""
    for (name, ee), (t, who, xy) in many(lambda j: go(work, "state-" + j[0], 16, ee=j[1], ei=2, ie=5, ii=2.5, **OUTSIDE), STATES):
        print(name, ee, "|", S.show(S.measure(t, who, xy, 1, 16)))
        e, c = events(t, who, xy, 1, 16), events(t, who, xy, 1, 16, np.random.default_rng(1))
        ok = e[:, 3] > .5
        print(f"  peaks per s {len(e) / 15:.1f}; squares reached, quartiles {np.nanpercentile(e[:, 1], [25, 50, 75]).round(2) if len(e) else ''}; "
              f"moves in one direction (R2 > 0.5): {ok.sum()} of {len(e)}, with shuffled squares {(c[:, 3] > .5).sum()}; "
              f"speed of those, quartiles {np.percentile(e[ok, 2], [25, 50, 75]).round(2) if ok.any() else ''} m/s", flush=True)


def seeds(work):
    """The three states again with other wirings and other outside input: seeds 2-4, 5 s."""
    jobs = [(name, ee, seed) for name, ee in STATES for seed in (2, 3, 4)]
    for (name, ee, seed), r in many(lambda j: go(work, f"seed-{j[0]}-{j[2]}", 5, ee=j[1], ei=2, ie=5, ii=2.5, seed=j[2], **OUTSIDE), jobs):
        e = events(*r, 1, 5)
        ok = e[:, 3] > .5
        print(name, seed, "|", S.show(S.measure(*r, 1, 5)), f"| in one direction {ok.sum()} of {len(e)}, median speed "
              f"{np.median(e[ok, 2]) if ok.any() else np.nan:.2f} m/s", flush=True)


LEARN = [("weak inhibition", dict(ee=.6, ie=1.5)), ("strong excitation", dict(ee=1.2, ie=5)), ("both", dict(ee=1.2, ie=1.5)),
         ("strong inhibition", dict(ee=.3, ie=15))]


def learn(work):
    """Badly set sheets with both rules on: inhibition learns toward 4 Hz, excitation scales toward 4 Hz (20 s). 50 s."""
    def one(j):
        return go(work, "learn-" + j[0].replace(" ", "-"), 50, ei=2, ii=2.5, istdp=(4, .1), scaling=(4, 20), **OUTSIDE, **j[1])

    print("# start | measures in each 10 s")
    for (name, k), r in many(one, LEARN):
        for a in range(0, 50, 10):
            print(name, k["ee"], k["ie"], f"| {a}-{a + 10} s", S.show(S.measure(*r, a, a + 10)), flush=True)


def ends(work):
    """Where the runs of `learn` end: mean weights, and waves in the last 10 s."""
    for name, _ in LEARN:
        run = "learn-" + name.replace(" ", "-")
        summary(work, name, run, 50)


def mean_weights(file):
    """Mean weights onto excitatory cells, from excitatory and from inhibitory ones, in a file of --save-weights
    (SavedWeights in crates/spikes-session/src/session.rs, in postcard's format: whole numbers as varints)."""
    data = open(file, "rb").read()
    assert data[:8] == b"SPKWTS03"
    at = 8

    def number():
        nonlocal at
        n = shift = 0
        while True:
            byte = data[at]
            at += 1
            n |= (byte & 127) << shift
            shift += 7
            if byte < 128:
                return n

    number()  # the seed
    kind = []
    for _ in range(number()):
        n = number()
        kind.append(data[at:at + 3])
        at += n
    for _ in range(number()):
        number()
    total = {}
    for _ in range(number()):
        post, pre, _ = number(), number(), number()
        if kind[post] == b"exc":
            t = total.setdefault(kind[pre], [0, 0])
            t[0] += struct.unpack_from("<f", data, at)[0]
            t[1] += 1
        at += 8
    return [total[k][0] / total[k][1] for k in (b"exc", b"inh")]


def summary(work, label, run, stop):
    """Prints the final mean weights of a learning run and its waves in the last 10 s."""
    exc, inh = mean_weights(os.path.join(work, run + ".weights"))
    e = events(*go(work, run, stop), stop - 10, stop)
    print(label, "| mean weight, from excitatory %.2f mV, from inhibitory %.2f mV" % (exc, inh),
          f"| in one direction {(e[:, 3] > .5).sum()} of {len(e)}", flush=True)


def targets(work):
    """The sheet that starts with strong excitation and weak inhibition, with other targets for both rules. 30 s."""
    def one(hz):
        return go(work, f"target-{hz}", 30, ee=1.2, ei=2, ie=1.5, ii=2.5, istdp=(hz, .1), scaling=(hz, 20), **OUTSIDE)

    for hz, r in many(one, (2.5, 3, 6, 8)):
        print(hz, "Hz |", S.show(S.measure(*r, 20, 30)))
        summary(work, f"{hz} Hz", f"target-{hz}", 30)


if __name__ == "__main__":
    {"border": border, "states": states, "learn": learn, "seeds": seeds, "ends": ends, "targets": targets, "control": control}[sys.argv[1]](sys.argv[2])
