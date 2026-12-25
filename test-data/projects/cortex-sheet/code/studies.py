"""The studies of docs/notes.md.

    python3 studies.py PART WORKDIR > ../docs/data/PART.txt

PART: border, states, seeds, learn, ends (after learn), targets, rates, kick (after rates), level, control (see each function). Needs numpy, pyarrow and target/release/spikes. Spikes of the runs that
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


SPREAD = 3  # mV
SPOT = 150  # um


def rates(work):
    """Thresholds that differ between the excitatory cells (SD in mV): how much their rates then differ. 8 s."""
    jobs = [(ee, spread) for ee in (.6, .9) for spread in (0, 2, 3, 4)]
    print("# ee_mv spread_mv | measures | SD of ln(rate), share of spikes by the busiest fifth, median/mean, share below 1 Hz")
    for (ee, spread), r in many(lambda j: go(work, f"het-{j[0]}-{j[1]}", 9, ee=j[0], spread=j[1], ei=2, ie=5, ii=2.5, **OUTSIDE), jobs):
        d = S.differences(r[1][r[0] >= 1], 8)
        print(ee, spread, "|", S.show(S.measure(*r, 1, 9)), "|", " ".join(f"{v:.2f}" for v in d.values()), flush=True)


def spot(work):
    """The excitatory cells within SPOT of the middle, and every cell's distance from it (um). Needs `rates` first."""
    d = np.load(os.path.join(work, f"het-0.6-{SPREAD}.npz"))
    far = np.hypot(d["x"] - S.SIDE / 2, d["y"] - S.SIDE / 2)
    return np.where(far[:S.N_EXC] < SPOT)[0], far


KICKS = 1000 + 307 * np.arange(40)  # ms


def kicked(work, name, ee, cells, mv=20):
    return go(work, f"kick-{name}-{mv}", 13.3, ee=ee, ei=2, ie=5, ii=2.5, spread=SPREAD,
              kick=([S.name(i, SPREAD) for i in cells], KICKS, mv), **OUTSIDE)


RINGS = ((0, 150), (150, 300), (300, 500), (500, 700), (700, 1000))


def answers(t, who, far):
    """For each kick: the firing within 500 um in the 30 ms before it (Hz), and the share of kicked cells that fire within 4 ms."""
    def count(radius, a, b):
        tt = t[(who < S.N_EXC) & (far[who] < radius)] * 1000
        return np.array([((tt >= k + a) & (tt < k + b)).sum() for k in KICKS]) / (far[:S.N_EXC] < radius).sum()

    return count(500, -30, 0) / .03, count(SPOT, 0, 4)


def kick(work):
    """A kick of 20 mV to the cells in the middle, 40 times, 307 ms apart. For rings around the middle: extra spikes per cell in
    the 50 ms after it over the mean of the 100 ms before, their standard error, and when the extra firing peaks."""
    cells, far = spot(work)
    print("# state |", len(cells), "cells kicked; for each ring (um): extra spikes per cell x1000 +- se, time of the peak (ms), peak rate / rate before")
    for (name, ee), (t, who, _) in many(lambda j: kicked(work, *j, cells), STATES):
        out = []
        for a, b in RINGS:
            ring = (far[:S.N_EXC] >= a) & (far[:S.N_EXC] < b)
            tt = t[(who < S.N_EXC) & np.append(ring, np.zeros(S.N_INH, bool))[who]] * 1000
            h = np.array([np.histogram(tt, k + np.arange(-100, 101, 1))[0] for k in KICKS]) / ring.sum()
            before = h[:, :100].mean(1)
            extra = (h[:, 100:150] - before[:, None]).sum(1) * 1000
            smooth = np.convolve(h.mean(0), np.ones(3) / 3, "same")[100:150]
            out.append(f"{a}-{b}: {extra.mean():.0f} +- {extra.std() / np.sqrt(len(KICKS)):.0f}, {smooth.argmax()} ms, x{smooth.max() / before.mean():.1f}")
        before, fired = answers(t, who, far)
        print(name, "|", "; ".join(out), f"| spikes per kicked cell within 4 ms: {fired.mean():.2f}, SD between kicks {fired.std():.2f}, "
              f"correlation with the firing before {np.corrcoef(before, fired)[0, 1]:.2f}", flush=True)


def level(work):
    """Do the rules that set the rates also level them? From the waves with SPREAD: inhibition learns, excitation is scaled, or both,
    toward 4 Hz; 40 s."""
    jobs = [("inhibition", dict(istdp=(4, .1))), ("scaling", dict(scaling=(4, 20))), ("both", dict(istdp=(4, .1), scaling=(4, 20)))]
    print("# rule | seconds | measures | SD of ln(rate), share of spikes by the busiest fifth, median/mean, share below 1 Hz")
    for (name, k), r in many(lambda j: go(work, "level-" + j[0], 40, ee=.9, ei=2, ie=5, ii=2.5, spread=SPREAD, **OUTSIDE, **j[1]), jobs):
        for a in (0, 10, 20, 30):
            d = S.differences(r[1][(r[0] >= a) & (r[0] < a + 10)], 10)
            print(name, "|", f"{a}-{a + 10}", "|", S.show(S.measure(*r, a, a + 10)), "|", " ".join(f"{v:.2f}" for v in d.values()), flush=True)


if __name__ == "__main__":
    {"border": border, "states": states, "learn": learn, "seeds": seeds, "ends": ends, "targets": targets, "rates": rates, "kick": kick, "level": level, "control": control}[sys.argv[1]](sys.argv[2])
