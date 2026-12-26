"""The studies of docs/notes.md.

    python3 studies.py PART WORKDIR > ../docs/data/PART.txt

PART: border, states, seeds, learn, ends (after learn), targets, rates, kick (after rates), level, own, trained (after rates), traces and recall (after trained), assemblies, complete (after both), again, unprompted, emerge, strengthen, hold, taught, proof, succession, calls, quiet, loop, made, sturdy, window, control (see each function). Needs numpy, pyarrow and target/release/spikes. Spikes of the runs that
the figures show are kept in WORKDIR (*.npz).
"""
import os
import re
import struct
import sys
from itertools import chain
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
    of squares reached, speed in m/s, R2 and direction (cosine with x) of a plane fitted to the times). shuffle: a generator that permutes the squares."""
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
            out.append((at, len(reached) / 100, np.nan, np.nan, np.nan))
            continue
        when = np.array([np.median(tt[s == q]) for q in reached])
        where = reached if shuffle is None else shuffle.permutation(reached)
        A = np.c_[where // 10 * .2, where % 10 * .2, np.ones(len(where))]  # mm
        fit, *_ = np.linalg.lstsq(A, when * 1000, rcond=None)
        r2 = 1 - ((when * 1000 - A @ fit) ** 2).sum() / max(((when - when.mean()) ** 2).sum() * 1e6, 1e-9)
        out.append((at, len(reached) / 100, 1 / max(np.hypot(*fit[:2]), 1e-9), r2, fit[0] / max(np.hypot(*fit[:2]), 1e-9)))
    return np.array(out).reshape(-1, 5)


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


def weights(file):
    """Every synapse in a file of --save-weights: receiver, sender (cell numbers), weight, and where the weight is in the file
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
    cells = []
    for _ in range(number()):
        n = number()
        cells.append(S.cell(data[at:at + n].decode()))
        at += n
    for _ in range(number()):
        number()
    n = number()
    post, pre, w, where = np.empty(n, int), np.empty(n, int), np.empty(n), np.empty(n, int)
    for i in range(n):
        post[i], pre[i], _ = cells[number()], cells[number()], number()
        w[i], where[i] = struct.unpack_from("<f", data, at)[0], at
        at += 8
    return post, pre, w, where


def mean_weights(file):
    """Mean weights onto excitatory cells, from excitatory and from inhibitory ones."""
    post, pre, w, _ = weights(file)
    return [w[(post < S.N_EXC) & k].mean() for k in (pre < S.N_EXC, pre >= S.N_EXC)]


def shuffled(file, to, alike=False):
    """A copy of a file of weights in which each excitatory cell's weights from excitatory cells are permuted among them. alike:
    only among senders of the same group, which fire at similar rates."""
    post, pre, w, where = weights(file)
    data = bytearray(open(file, "rb").read())
    rng = np.random.default_rng(1)
    ee = np.where((post < S.N_EXC) & (pre < S.N_EXC))[0]
    key = post * S.GROUPS + (pre // (S.N_EXC // S.GROUPS) if alike else 0)
    ee = ee[np.argsort(key[ee], kind="stable")]
    for part in np.split(ee, np.where(np.diff(key[ee]))[0] + 1):
        for i, j in zip(part, rng.permutation(part)):
            struct.pack_into("<f", data, where[i], w[j])
    open(to, "wb").write(data)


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
              kick=[([S.name(i, SPREAD) for i in cells], KICKS, mv)], **OUTSIDE)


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


LEARNING = dict(ee=.9, ei=2, ie=5, ii=2.5, spread=SPREAD, istdp=(4, .1), scaling=(4, 20), own=True)
STDP = (.02, .0183)  # Pfister & Gerstner's (2006) minimal fit for visual cortex, times 0.9 mV and about 3


def own(work):
    """`level` with a target of its own for each group of cells: 40 s."""
    r = go(work, "own", 40, **LEARNING, **OUTSIDE)
    for a in (0, 10, 20, 30):
        d = S.differences(r[1][(r[0] >= a) & (r[0] < a + 10)], 10)
        print(f"{a}-{a + 10}", "|", S.show(S.measure(*r, a, a + 10)), "|", " ".join(f"{v:.2f}" for v in d.values()), flush=True)


SPOTS = [400, 700, 1000, 1300, 1600]  # um along x, in the middle of y
STEP = 3  # ms from one spot to the next: 0.1 m/s
BURST, BURST_STEP = (0, 5, 10), 15  # three kicks per spot, and the next spot after them
SECONDS = 60


def spots(work):
    d = np.load(os.path.join(work, f"het-0.6-{SPREAD}.npz"))
    return [np.where(np.hypot(d["x"] - x, d["y"] - 1000)[:S.N_EXC] < 110)[0] for x in SPOTS]


def train(work, name):
    """60 s of learning by spike timing: with no pattern, or with one that runs right or left over the five spots every 500 ms, each
    spot kicked once or (-bursts) three times."""
    order = {"right": 1, "left": -1}.get(name.split("-")[0])
    at, step = (BURST, BURST_STEP) if "bursts" in name else ((0,), STEP)
    kicks = [([S.name(i, SPREAD) for i in cells], np.sort(np.add.outer(500 * np.arange(1, 2 * SECONDS - 1), at).ravel()) + step * k, 30)
             for k, cells in enumerate(spots(work)[::order])] if order else None
    return go(work, "train-" + name, SECONDS, stdp=STDP, kick=kicks, **LEARNING, **OUTSIDE)


def trained(work):
    """Rates, waves and weights while the sheet learns by spike timing."""
    for name, r in many(lambda n: train(work, n), ["none", "right", "left", "right-bursts", "left-bursts"]):
        for a in range(0, SECONDS, 10):
            d = S.differences(r[1][(r[0] >= a) & (r[0] < a + 10)], 10)
            e = events(*r, a, a + 10)
            print(name, f"{a}-{a + 10} |", S.show(S.measure(*r, a, a + 10)), f"| SD of ln(rate) {d['sdln']:.2f} | in one direction "
                  f"{(e[:, 3] > .5).sum()} of {len(e)}", flush=True)
        print(name, "| final mean weights %.2f %.2f" % tuple(mean_weights(os.path.join(work, f"train-{name}.weights"))), flush=True)


TESTS = ["before", "none", "shuffled", "shuffled-alike", "right", "left", "right-bursts", "left-bursts"]


def ready(work):
    """The files of weights to test: before learning, after each training, and after `none` with shuffled weights (all of a cell's,
    or only among senders with similar rates)."""
    files = {n: os.path.join(work, f"train-{n}.weights") for n in TESTS}
    if not os.path.exists(files["before"]):
        S.run(work, "train-before", .001, stdp=STDP, **LEARNING, **OUTSIDE)
    if not os.path.exists(files["shuffled"]):
        shuffled(files["none"], files["shuffled"])
        shuffled(files["none"], files["shuffled-alike"], alike=True)
    return files


def traces(work):
    """What training left in the weights: synapses between neighboring spots, by direction, and by distance."""
    d = np.load(os.path.join(work, f"het-0.6-{SPREAD}.npz"))
    place = np.full(S.N_EXC + S.N_INH, -9)
    for k, cells in enumerate(spots(work)):
        place[cells] = k
    for name, file in ready(work).items():
        post, pre, w, _ = weights(file)
        k = (post < S.N_EXC) & (pre < S.N_EXC)
        post, pre, w = post[k], pre[k], w[k]
        both = (place[post] >= 0) & (place[pre] >= 0)
        step = np.where(both, place[post] - place[pre], 99)
        far = np.hypot(d["x"][post] - d["x"][pre], d["y"][post] - d["y"][pre])
        # Both directions of pairs that are connected both ways.
        there = dict(zip(zip(pre, post), w))
        pairs = np.array([(v, there[b, a]) for (a, b), v in there.items() if a < b and (b, a) in there])
        print(name, f"| mean {w.mean():.2f}, SD {w.std():.2f} mV, near 0: {(w < .05).mean():.2f} | to the right {w[step == 1].mean():.2f}, to the left "
              f"{w[step == -1].mean():.2f}, within a spot {w[step == 0].mean():.2f} mV ({(step == 1).sum()}, {(step == -1).sum()}, {(step == 0).sum()} synapses) | by distance "
              + " ".join(f"{w[(far >= a) & (far < a + 100)].mean():.2f}" for a in range(0, 500, 100))
              + " | by the sender's group, from the busiest " + " ".join(f"{w[pre // (S.N_EXC // S.GROUPS) == g].mean():.2f}" for g in range(S.GROUPS))
              + f" | correlation of the two directions of a pair {np.corrcoef(pairs.T)[0, 1]:.2f}", flush=True)


def recall(work):
    """Nothing learns. Only the middle spot is kicked (30 mV, 40 times): spikes per cell of the two spots beside it in the 2-12 ms
    after, and in the same time 150 ms later. Then 16 s without kicks: waves, and how many run right."""
    files, at = ready(work), spots(work)
    names = [S.name(i, SPREAD) for i in at[2]]
    base = dict(stdp=STDP, **LEARNING, **OUTSIDE)
    jobs = [(n, k) for k in (True, False) for n in TESTS]
    for (name, kicks), (t, who, xy) in many(lambda j: go(work, f"recall-{j[0]}-{'kick' if j[1] else 'free'}", 13.3 if j[1] else 16, load=files[j[0]],
                                                      kick=[(names, KICKS, 30)] if j[1] else None, **base), jobs):
        if kicks:
            def answer(cells, a, b):
                tt = t[np.isin(who, cells)] * 1000
                return np.array([((tt >= k + a) & (tt < k + b)).sum() for k in KICKS]) / len(cells)

            right, left = answer(at[3], 2, 12), answer(at[1], 2, 12)
            diff = right - left
            print(name, f"| kicked spot {answer(at[2], 0, 4).mean():.2f} | right {right.mean():.3f}, left {left.mean():.3f}, right - left {diff.mean():.3f} +- "
                  f"{diff.std() / np.sqrt(len(KICKS)):.3f} | 150 ms later: {answer(at[3], 152, 162).mean():.3f}, {answer(at[1], 152, 162).mean():.3f}", flush=True)
        else:
            e = events(t, who, xy, 1, 16)
            ok = e[:, 3] > .5
            print(name, "| free |", S.show(S.measure(t, who, xy, 1, 16)), f"| in one direction {ok.sum()} of {len(e)}, mean cosine with x "
                  f"{e[ok, 4].mean():.2f} +- {e[ok, 4].std() / max(ok.sum(), 1) ** .5:.2f}", flush=True)


GROUP_SIZE, GROUP_RADIUS = 150, 500  # cells, um
WAKE = dict(length=500, ms=100, hz=1600, mv=2)  # input that activates a group: about 70 Hz for 100 ms, every 500 ms


def groups(work, size=GROUP_SIZE, radius=GROUP_RADIUS):
    """Three groups of excitatory cells that don't overlap, mixed in the same place in the middle of the sheet."""
    d = np.load(os.path.join(work, f"het-0.6-{SPREAD}.npz"))
    near = np.where(np.hypot(d["x"] - 1000, d["y"] - 1000)[:S.N_EXC] < radius)[0]
    near = np.random.default_rng(1).permutation(near)
    return {g: near[k * size:(k + 1) * size] for k, g in enumerate("ABC")}


def named(cells):
    return [S.name(i, SPREAD) for i in cells]


def grouped(work, name="groups", size=GROUP_SIZE, wake=WAKE, seconds=SECONDS, **k):
    """60 s of learning by spike timing while groups A and B are activated in turn, 59 times each."""
    g = groups(work, size)
    return go(work, "train-" + name, seconds, trials=dict(wake, groups={x: named(g[x]) for x in "AB"}, count=seconds - 1), **{"stdp": STDP, **LEARNING, **k},
              **OUTSIDE)


def group_weights(work, file, size=GROUP_SIZE):
    """Mean weights between the groups (rows: receiver A, B, C, others; columns: sender), of synapses between excitatory cells."""
    g = np.full(S.N_EXC, 3)
    for i, cells in enumerate(groups(work, size).values()):
        g[cells] = i
    post, pre, w, _ = weights(file)
    k = (post < S.N_EXC) & (pre < S.N_EXC)
    a, b, w = g[post[k]], g[pre[k]], w[k]
    return np.array([[w[(a == i) & (b == j)].mean() for j in range(4)] for i in range(4)])


CUE_COUNT = 20


def cue(work, name, file, share=.5, **k):
    """Nothing learns: a share of A's cells, then of B's, gets the input of the training, in turn, CUE_COUNT times each."""
    g = groups(work)
    n = int(GROUP_SIZE * share)
    return go(work, f"cue-{name}-{share:g}", .5 + CUE_COUNT, load=file, **{"stdp": STDP, **LEARNING, **k}, **OUTSIDE,
              trials=dict(WAKE, groups={x: named(g[x][:n]) for x in "AB"}, count=CUE_COUNT))


def cued(work, r, share=.5, windows=((0, 100), (100, 200))):
    """Rates (Hz) in windows after the start of the cues: of the cells that got the cue, the rest of their group, the other trained
    group, and the untrained one. One row per cue."""
    g, n = groups(work), int(GROUP_SIZE * share)
    t, who, _ = r
    out = []
    for i in range(2 * CUE_COUNT):
        own, other = ("A", "B") if i % 2 == 0 else ("B", "A")
        at = .5 + .5 * i
        a, b = np.searchsorted(t, [at, at + .5])
        tt, w = (t[a:b] - at) * 1000, who[a:b]
        out.append([[((tt >= lo) & (tt < hi) & np.isin(w, c)).sum() / len(c) / (hi - lo) * 1000 for lo, hi in windows]
                    for c in (g[own][:n], g[own][n:], g[other], g["C"])])
    return np.array(out)


def show_cued(x):
    m, se = x.mean(0), x.std(0) / np.sqrt(len(x))
    return "; ".join(f"{n} " + ", ".join(f"{a:.1f} +- {b:.1f}" for a, b in zip(m[i], se[i])) for i, n in
                     enumerate(("cued", "rest of the group", "other group", "untrained")))


KINDS = {"groups": {}, "groups-unscaled": dict(scaling=None)}


def assemblies(work):
    """Groups A and B learn (with scaling, and without): rates while they learn, the weights between the groups."""
    for (name, k), r in many(lambda j: grouped(work, j[0], **j[1]), list(KINDS.items())):
        g = groups(work)
        for a in range(0, SECONDS, 10):
            d = S.differences(r[1][(r[0] >= a) & (r[0] < a + 10)], 10)
            on = [[np.mean([((r[0] >= x) & (r[0] < x + .1) & np.isin(r[1], g[c])).sum() / GROUP_SIZE / .1
                            for x in np.arange(a, a + 10, .5) if x >= .5 and int(x * 2 - 1) % 2 == q]) for c in "AB"] for q in (0, 1)]
            print(name, f"{a}-{a + 10} |", S.show(S.measure(*r, a, a + 10)), f"| SD of ln(rate) {d['sdln']:.2f} | A and B while A is activated "
                  f"{on[0][0]:.0f}, {on[0][1]:.0f} Hz; while B is {on[1][0]:.0f}, {on[1][1]:.0f} Hz", flush=True)
        m = group_weights(work, os.path.join(work, f"train-{name}.weights"))
        print(name, "| weights onto A, B, C, others from A B C others: " + "; ".join(" ".join(f"{v:.2f}" for v in row) for row in m), flush=True)


def complete(work):
    """Half of a group is activated, or a fifth: does the rest answer? With the weights before learning, after learning without
    groups, and after `assemblies`."""
    jobs = [("before", "before", {}), ("none", "none", {})] + [(n, n, k) for n, k in KINDS.items()]
    jobs = [(*j, share) for share in (.5, .2) for j in jobs]
    print("# weights share | Hz in the 100 ms of the cue, and in the 100 ms after it")
    for (name, _, k, share), r in many(lambda j: cue(work, j[0], os.path.join(work, f"train-{j[1]}.weights"), j[3], **j[2]), jobs):
        print(name, share, "|", show_cued(cued(work, r, share)), flush=True)


def again(work):
    """`assemblies` with scaling and `complete` with half a group, for two other wirings (seeds 2 and 3)."""
    def one(seed):
        S.run(work, f"train-before-{seed}", .001, stdp=STDP, seed=seed, **LEARNING, **OUTSIDE)
        grouped(work, f"groups-{seed}", seed=seed)
        return [cue(work, f"{n}-{seed}", os.path.join(work, f"train-{n}-{seed}.weights"), seed=seed) for n in ("before", "groups")]

    for seed, rs in many(one, [2, 3]):
        for name, r in zip(("before", "groups"), rs):
            print(name, "seed", seed, "|", show_cued(cued(work, r)), flush=True)
        m = group_weights(work, os.path.join(work, f"train-groups-{seed}.weights"))
        print("seed", seed, "| weights onto A, B, C, others from A B C others: " + "; ".join(" ".join(f"{v:.2f}" for v in row) for row in m), flush=True)


def unprompted(work):
    """No cue, nothing learns: do the groups rise and fall by themselves? Counts in 50 ms. And how many inputs a cell has from its group."""
    g = groups(work)
    for n, r in many(lambda n: go(work, "free-" + n, 12, stdp=STDP, load=os.path.join(work, f"train-{n}.weights"), **LEARNING, **OUTSIDE), ["before", "groups"]):
        def count(cells):
            return np.histogram(r[0][np.isin(r[1], cells)], np.arange(1, 12.001, .05))[0]

        def halves(c):
            splits = [np.random.default_rng(s).permutation(c) for s in range(20)]
            return np.mean([np.corrcoef(count(q[::2]), count(q[1::2]))[0, 1] for q in splits])

        h = {k: count(c) / GROUP_SIZE / .05 for k, c in g.items()}
        print(n, "| A, B, C: mean Hz", *(f"{v.mean():.1f}" for v in h.values()), "| highest", *(f"{v.max():.1f}" for v in h.values()),
              "| correlation of two halves", *(f"{halves(c):.2f}" for c in g.values()),
              f"| of A and B {np.corrcoef(h['A'], h['B'])[0, 1]:.2f}, A and C {np.corrcoef(h['A'], h['C'])[0, 1]:.2f}", flush=True)
    post, pre, w, _ = weights(os.path.join(work, "train-groups.weights"))
    for k, c in g.items():
        onto = np.isin(post, c) & (pre < S.N_EXC)
        own = onto & np.isin(pre, c)
        print(k, f"| per cell: {own.sum() / GROUP_SIZE:.0f} inputs from its own group, {w[own].sum() / GROUP_SIZE:.0f} mV in all; "
              f"{onto.sum() / GROUP_SIZE:.0f} from all excitatory cells, {w[onto].sum() / GROUP_SIZE:.0f} mV", flush=True)


def slow(r):
    """Settings with NMDA receptors of this ratio. All excitation starts as strong as without them: near -57 mV their gate lets
    through 0.094 of the charge."""
    f = 1 / (1 + .094 * r)
    return dict(ee=.9 * f, stdp=tuple(x * f for x in STDP), nmda=r)


LIT, OTHERS = 20, 10  # Hz


def lightings(work, r, start=1, stop=None, bin=.05, size=GROUP_SIZE):
    """When a group lights up: it reaches LIT in 50 ms and the two other groups stay below OTHERS. Returns {group: [(start, length in s,
    peak Hz)]}; it is out when it falls below half of LIT."""
    g = groups(work, size)
    edges = np.arange(start, (stop or r[0][-1]) + 1e-9, bin)
    h = {k: np.histogram(r[0][np.isin(r[1], c)], edges)[0] / len(c) / bin for k, c in g.items()}
    out = {}
    for k in g:
        out[k], i, x = [], 0, h[k]
        while i < len(x):
            if x[i] >= LIT and all(h[o][i] < OTHERS for o in g if o != k):
                a = b = i
                while a > 0 and x[a - 1] >= LIT / 2:
                    a -= 1
                while b < len(x) and x[b] >= LIT / 2:
                    b += 1
                out[k].append((edges[a], (b - a) * bin, x[a:b].max()))
                i = b
            else:
                i += 1
    return out, h


def planted(work, name, to, mv, size, share=1.0, all=1.0):
    """A copy of the weights learned in train-<name> with groups A and B of this size planted: every synapse within a group has the
    weight mv, those onto it from other excitatory cells are multiplied by share. all: a factor for every weight
    between excitatory cells, these too. Returns the file."""
    file, to = os.path.join(work, f"train-{name}.weights"), os.path.join(work, f"plant-{to}.weights")
    post, pre, w, where = weights(file)
    data, g = bytearray(open(file, "rb").read()), groups(work, size)
    if all != 1:
        for i in np.where((post < S.N_EXC) & (pre < S.N_EXC))[0]:
            struct.pack_into("<f", data, where[i], w[i] * all)
    for c in (g["A"], g["B"]):
        onto, own = np.isin(post, c) & (pre < S.N_EXC), np.isin(pre, c)
        for i in np.where(onto)[0]:
            struct.pack_into("<f", data, where[i], all * (mv if own[i] else w[i] * share))
    open(to, "wb").write(data)
    return to


def holds(work, r, size, start=1):
    """How groups A and B fire, in steps of 10 ms: the share of their spikes in the busiest fifth of the steps (0.2 if even), and how often
    a second a group holds: at least LIT in five steps in a row."""
    g, share, held = groups(work, size), [], []
    edges = np.arange(start, r[0][-1], .01)
    for c in (g["A"], g["B"]):
        h = np.histogram(r[0][np.isin(r[1], c)], edges)[0] / size / .01
        share.append(np.sort(h)[-len(h) // 5:].sum() / h.sum())
        run = [len(x) for x in "".join("x" if v >= LIT else " " for v in h).split()]
        held.append(sum(n >= 5 for n in run) / (len(h) * .01))
    return f"in the busiest fifth of the time {np.mean(share):.2f}, holds {np.mean(held):.2f} times/s"


def show_lit(work, r, start=1, stop=None, **k):
    out, h = lightings(work, r, start, stop, **k)
    return "; ".join(f"{k} mean {h[k].mean():.1f} highest {h[k].max():.0f} Hz, lit {len(v)} times" + (f" for {np.mean([x[1] for x in v]):.2f} s" if v else "")
                     for k, v in out.items())


TIRED = (20, 300)  # adaptation: 20 mV of charge per spike over 300 ms, which lowers the potential by at most about 1 mV
BIG = 300  # cells in a group


def emerge(work):
    """Planted groups, no cue, nothing learns: do they light up? By the strength of the links, NMDA receptors, adaptation and the size of the
    groups (10 s each), then in other wirings."""
    jobs = [(0, mv, BIG, TIRED) for mv in (.9, 2.5, 3, 3.5, 4)] + [(0, mv, BIG, None) for mv in (2, 3, 4)] + [(0, 4, BIG, (10, 300)), (0, 4, BIG, (30, 300)),
           (0, 4, BIG, (20, 150)), (0, 4, 150, TIRED), (0, 4.5, 150, TIRED), (10, 3, BIG, None), (10, 4, BIG, TIRED)]
    jobs = [(*j, 1) for j in jobs] + [(0, mv, BIG, TIRED, seed) for mv in (3.5, 4) for seed in (2, 3)]

    def one(j):
        r, mv, size, tired, seed = j
        to = f"{r}-{mv:g}-{size}-" + ("x".join(map(str, tired)) if tired else "none") + f"-{seed}"
        k = slow(r) if r else dict(stdp=STDP)
        file = planted(work, "none" if seed == 1 else f"before-{seed}", to, mv, size, all=1 / (1 + .094 * r))
        return go(work, "emerge-" + to, 10, load=file, seed=seed, **{**LEARNING, **k}, **OUTSIDE, **(dict(adapt=tired) if tired else {}))

    print("# nmda_ratio link_mv cells adaptation_mv,ms wiring | excitatory cells in no group: Hz | per group; correlation of A and B in 50 ms")
    for (r, mv, size, tired, seed), run in many(one, jobs):
        g = groups(work, size)
        rest = np.setdiff1d(np.arange(S.N_EXC), np.concatenate([g["A"], g["B"]]))
        h = lightings(work, run, size=size)[1]
        print(r, mv, size, "%d,%d" % tired if tired else "none", seed, f"| {(np.isin(run[1], rest) & (run[0] >= 1)).sum() / len(rest) / 9:.1f} Hz |",
              show_lit(work, run, size=size), f"| A-B {np.corrcoef(h['A'], h['B'])[0, 1]:.2f} |", holds(work, run, size), flush=True)


# Learning by spike timing for groups of BIG cells: extra events per second, depression and triplet potentiation (mV), scaling time (s)
RECIPES = {"big": (1600, .02, 20), "big-unscaled": (1600, .02, None), "big-hard": (2400, .02, 20), "big-mild": (1600, .01, 20),
           "big-hard-mild": (2400, .01, 20), "mid-a": (2400, .02, 200), "mid-c": (2400, .014, 60), "mid-b": (2400, .014, 200),
           "big-slowscale": (2400, .01, 200), "big-noscale": (2400, .01, None), "big-gentle": (2400, .005, 200)}


def strengthen(work):
    """Can learning make groups that light up by themselves? A and B of BIG cells, with adaptation, learn in different ways for 60 s; then no
    cue, nothing learns. The runs without a cue are 10 or 15 s long."""
    def one(name):
        hz, down, tau = RECIPES[name]
        k = dict(adapt=TIRED, stdp=(down, STDP[1]), scaling=tau and (4, tau))
        x = grouped(work, name, size=BIG, wake=dict(WAKE, hz=hz), **k)
        return x, go(work, "free-" + name, 10, load=os.path.join(work, f"train-{name}.weights"), **{**LEARNING, **k}, **OUTSIDE)

    print("# recipe: extra events/s, depression mV, scaling s | A and B at the end of the training Hz | weights within, between A and B, from others "
          "| no cue: per group; correlation of A and B in 50 ms")
    for name, (x, y) in many(one, list(RECIPES)):
        g = groups(work, BIG)
        on = np.mean([(np.isin(x[1], g["AB"[i % 2]]) & (x[0] >= .5 + .5 * i) & (x[0] < .6 + .5 * i)).sum() / BIG / .1 for i in range(80, 118)])
        m = group_weights(work, os.path.join(work, f"train-{name}.weights"), BIG)
        h = lightings(work, y, size=BIG)[1]
        print(name, *RECIPES[name], f"| {on:.0f} | {m[[0, 1], [0, 1]].mean():.2f} {m[[0, 1], [1, 0]].mean():.2f} {m[:2, 3].mean():.2f} |",
              show_lit(work, y, size=BIG), f"| A-B {np.corrcoef(h['A'], h['B'])[0, 1]:.2f} |", holds(work, y, BIG), flush=True)


RING = (40, 15, 12)  # inhibitory cells as resonators: Hz, ms, mV; the sheet then fires as with integrators (3.4 and 7 Hz)


def turns(work, r, size=BIG, start=1, step=.05):
    """Who is on: a group whose rate over 200 ms is at least 10 Hz and 3 times that of the other. Returns [(group, start, length in s)],
    stretches of the same group with a gap between them joined, and both rates."""
    g = groups(work, size)
    edges = np.arange(start, r[0][-1], step)
    a, b = (np.convolve(np.histogram(r[0][np.isin(r[1], g[k])], edges)[0] / size / step, np.ones(4) / 4, "same") for k in "AB")
    out = []
    for i, (x, y) in enumerate(zip(a, b)):
        who = "A" if x >= 10 and x > 3 * y else "B" if y >= 10 and y > 3 * x else None
        if who and out and out[-1][0] == who:
            out[-1][2] = edges[i] + step - out[-1][1]
        elif who:
            out.append([who, edges[i], step])
    return out, a, b


def rhythm(work, r, size=BIG, start=1):
    """The rhythm of the group that fires most: volleys a second, and how regular they are (autocorrelation, 0 to 1)."""
    h = max((np.histogram(r[0][np.isin(r[1], c)], np.arange(start, r[0][-1], .002))[0] for c in list(groups(work, size).values())[:2]), key=sum)
    z = h - h.mean()
    ac = np.correlate(z, z, "full")[len(z) - 1:]
    q = 6 + ac[6:75].argmax()
    return 500 / q, ac[q] / ac[0]


def hold(work):
    """Do planted groups hold, and take turns? By the share of NMDA receptors, with inhibitory cells that integrate or resonate; no cue,
    nothing learns, 10 s. Then in other wirings."""
    jobs = [(kind, ratio, 6, (40, 300), 1) for kind in ("integrate", "resonate") for ratio in (10, 20, 40, 60, 200)]
    jobs += [(kind, 60, 6, (40, 300), seed) for kind in ("integrate", "resonate") for seed in (2, 3)]

    def one(j):
        kind, ratio, mv, tired, seed = j
        to = f"hold-{kind}-{ratio}-{mv}-{tired[0]}-{seed}"
        file = planted(work, "none" if seed == 1 else f"before-{seed}", to, mv, BIG, all=1 / (1 + .094 * ratio))
        return go(work, to, 10, load=file, seed=seed, cap=40, adapt=tired, ring=RING if kind == "resonate" else None,
                  **{**LEARNING, **slow(ratio)}, **OUTSIDE)

    print("# inhibitory_cells nmda_ratio link_mv adaptation_mv wiring | cells in no group Hz | A, B: mean Hz | turns, mean length s | A-B in 50 ms | rhythm")
    for (kind, ratio, mv, tired, seed), r in many(one, jobs):
        g, (on, a, b), (f, c) = groups(work, BIG), turns(work, r), rhythm(work, r)
        rest = np.setdiff1d(np.arange(S.N_EXC), np.concatenate([g["A"], g["B"]]))
        h = lightings(work, r, size=BIG)[1]
        print(kind, ratio, mv, tired[0], seed, f"| {(np.isin(r[1], rest) & (r[0] >= 1)).sum() / len(rest) / 9:.1f} | {h['A'].mean():.1f}, {h['B'].mean():.1f} | "
              f"{len(on)}, {np.mean([x[2] for x in on]) if on else 0:.2f} | {np.corrcoef(h['A'], h['B'])[0, 1]:.2f} | {f:.0f}/s {c:.2f} |", holds(work, r, BIG), flush=True)


HELD = (40, 300)  # adaptation of `hold`: mV of charge per spike, ms
# Learning with a slow part, for groups of BIG cells: NMDA ratio, depression as a multiple of STDP's, scaling time (s), extra events per second,
# length of the training (s), learning rate of the inhibitory synapses (mV)
LESSONS = {"slow-a": (40, .7, 200, 2400, 60, .1), "slow-b": (40, 1, 200, 2400, 60, .1), "slow-c": (40, .7, 60, 2400, 60, .1),
           "slow-d": (40, .7, 200, 4000, 60, .1), "slow-e": (40, .5, 200, 2400, 60, .1), "slow-f": (40, .5, 200, 4000, 60, .1),
           "slow-g": (40, .7, 200, 4000, 24, .1), "slow-h": (40, .7, 200, 4000, 32, .1), "slow-i": (40, .7, 200, 4000, 40, .1),
           "slow-j": (40, .7, 200, 4000, 20, .01), "slow-k": (40, .7, 200, 4000, 28, .01), "slow-l": (40, 1, 200, 4000, 36, .01)}


def lesson(name):
    """The settings of a sheet that learns with a slow part."""
    ratio, down, tau, _, _, inhibition = LESSONS[name]
    k = slow(ratio)
    return dict(k, stdp=(k["stdp"][0] * down, k["stdp"][1]), scaling=(4, tau), istdp=(4, inhibition), adapt=HELD, cap=10)


def show_turns(work, r, start=1):
    g, (on, _, _), (f, c) = groups(work, BIG), turns(work, r, start=start), rhythm(work, r, start=start)
    rest = np.setdiff1d(np.arange(S.N_EXC), np.concatenate([g["A"], g["B"]]))
    h = lightings(work, r, size=BIG, start=start)[1]
    return (f"others {(np.isin(r[1], rest) & (r[0] >= start)).sum() / len(rest) / (r[0][-1] - start):.1f} | A, B {h['A'].mean():.1f}, {h['B'].mean():.1f}, "
            f"highest {h['A'].max():.0f}, {h['B'].max():.0f}; C highest {h['C'].max():.0f} | {len(on)} turns " + "".join(x[0] for x in on)
            + f" of {np.mean([x[2] for x in on]) if on else 0:.2f} s | A-B {np.corrcoef(h['A'], h['B'])[0, 1]:.2f} | {f:.0f}/s {c:.2f} | " + holds(work, r, BIG, start))


def show_weights(work, name):
    """Weights as totals (fast and slow part near rest, mV): within groups, between A and B, onto A and B from others, onto others."""
    m = group_weights(work, os.path.join(work, f"train-{name}.weights"), BIG) * (1 + .094 * LESSONS[name][0])
    post, pre, w, _ = weights(os.path.join(work, f"train-{name}.weights"))
    g, onto = groups(work, BIG), (pre >= S.N_EXC) & (post < S.N_EXC)
    trained = np.isin(post, np.concatenate([g["A"], g["B"]]))
    inh = w[onto & trained].mean(), w[onto & ~trained].mean()
    return f"within {m[0, 0]:.2f} {m[1, 1]:.2f}, A-B {m[[0, 1], [1, 0]].mean():.2f}, from others {m[:2, 3].mean():.2f}, onto others from A, B {m[3, :2].mean():.2f}, others {m[3, 3]:.2f}; inhibitory onto A, B {inh[0]:.1f}, others {inh[1]:.1f}"


def taught(work, names=None):
    """Groups that learn with a slow part, then no cue, nothing learns."""
    def one(name):
        k = lesson(name)
        x = grouped(work, name, size=BIG, wake=dict(WAKE, hz=LESSONS[name][3]), seconds=LESSONS[name][4], **k)
        return x, go(work, "free-" + name, 15, load=os.path.join(work, f"train-{name}.weights"), **{**LEARNING, **k}, **OUTSIDE)

    for name, (x, y) in many(one, names or list(LESSONS)):
        g = groups(work, BIG)
        on = [np.mean([(np.isin(x[1], g["AB"[(i + o) % 2]]) & (x[0] >= .5 + .5 * i) & (x[0] < .6 + .5 * i)).sum() / BIG / .1 for i in range(2 * LESSONS[name][4] - 22, 2 * LESSONS[name][4] - 2)]) for o in (0, 1)]
        print(name, *LESSONS[name], f"| cued {on[0]:.0f}, the other {on[1]:.0f} Hz |", show_weights(work, name), "|", show_turns(work, y), flush=True)


def proof(work, name="slow-l"):
    """The lesson that works, in two other wirings; the same sheet untrained; and the trained one while it goes on learning, without cues."""
    k = lesson(name)
    _, _, _, hz, seconds, _ = LESSONS[name]

    def one(job):
        if isinstance(job, int):
            grouped(work, f"{name}-{job}", size=BIG, wake=dict(WAKE, hz=hz), seconds=seconds, seed=job, **k)
            return go(work, f"free-{name}-{job}", 15, load=os.path.join(work, f"train-{name}-{job}.weights"), seed=job, **{**LEARNING, **k}, **OUTSIDE)
        if job == "untrained":
            S.run(work, "blank", .001, **{**LEARNING, **k}, **OUTSIDE)
            return go(work, "free-blank", 15, load=os.path.join(work, "blank.weights"), **{**LEARNING, **k}, **OUTSIDE)
        return go(work, "on-" + name, 40, load=os.path.join(work, f"train-{name}.weights"), frozen=False, **{**LEARNING, **k}, **OUTSIDE)

    for job, r in many(one, [2, 3, "untrained", "goes on learning"]):
        if job == "goes on learning":
            for a in range(0, 40, 10):
                keep = (r[0] >= a) & (r[0] < a + 10)
                print(job, f"{a}-{a + 10} s |", show_turns(work, (r[0][keep], r[1][keep], r[2]), start=a), flush=True)
            m = group_weights(work, os.path.join(work, f"on-{name}.weights"), BIG) * (1 + .094 * LESSONS[name][0])
            print(job, f"| after it: within {m[0, 0]:.2f} {m[1, 1]:.2f}, A-B {m[[0, 1], [1, 0]].mean():.2f}, from others {m[:2, 3].mean():.2f}", flush=True)
        else:
            print(f"wiring {job}" if job in (2, 3) else job, "|", show_turns(work, r), flush=True)


# Stage 2: three groups. A trial of 1 s activates each once: two of them right after each other (20 ms overlap), the third alone. "apart": one
# group per trial of 333 ms, in random order.
THIRD = dict(size=BIG, radius=550)
COURSES = {"AB": [dict(A=0, B=80, C=550)], "AC": [dict(A=0, C=80, B=550)], "apart": [dict(A=0), dict(B=0), dict(C=0)],
           "BA": [dict(B=0, A=80, C=550)], "CA": [dict(C=0, A=80, B=550)],
           # Loops: each trial goes around once, starting with another group.
           "ABCA": [dict(A=0, B=80, C=160), dict(B=0, C=80, A=160), dict(C=0, A=80, B=160)],
           "ACBA": [dict(A=0, C=80, B=160), dict(C=0, B=80, A=160), dict(B=0, A=80, C=160)],
           # The same links, each trained by itself.
           "ABCA-pairs": [dict(A=0, B=80), dict(B=0, C=80), dict(C=0, A=80)], "ACBA-pairs": [dict(A=0, C=80), dict(C=0, B=80), dict(B=0, A=80)]}


def trio(work):
    g = groups(work, **THIRD)
    assert all(len(c) == BIG for c in g.values())
    return g


def follow(r, g, start=1, step=.05):
    """Which group is on, one after the other: a group is on while its rate over 200 ms is at least 10 Hz and twice that of any other.
    Returns [(group, start, end)], and the rates. Two stretches of the same group in a row are one."""
    edges = np.arange(start, r[0][-1], step)
    h = {k: np.convolve(np.histogram(r[0][np.isin(r[1], c)], edges)[0] / len(c) / step, np.ones(4) / 4, "same") for k, c in g.items()}
    out = []
    for i, t in enumerate(edges[:-1]):
        for k in g:
            if h[k][i] >= 10 and all(h[k][i] >= 2 * h[o][i] for o in g if o != k):
                if out and out[-1][0] == k:
                    out[-1][2] = t + step
                else:
                    out.append([k, t, t + step])
    return out, h


def show_follow(r, g, start=1):
    on, h = follow(r, g, start)
    order = "".join(x[0] for x in on)
    n = {a + b: sum(x + y == a + b for x, y in zip(order, order[1:])) for a in g for b in g if a != b}
    return (f"mean Hz {' '.join(f'{v.mean():.1f}' for v in h.values())} | {len(on)} turns of {np.mean([x[2] - x[1] for x in on]) if on else 0:.2f} s: {order} | "
            + ", ".join(f"{a}>{b} {c}" for (a, b), c in n.items()))


def trio_weights(work, file, g, total):
    """Mean weights between the groups as totals of fast and slow part: "AB" is from A onto B."""
    post, pre, w, _ = weights(file)
    return {a + b: w[np.isin(pre, g[a]) & np.isin(post, g[b])].mean() * total for a in g for b in g}


def train_trio(work, name, seed):
    """36 s of one of COURSES, in a wiring. Returns the spikes."""
    g, plan = {x: named(c) for x, c in trio(work).items()}, COURSES[name]
    length = 1000 // len(plan) if name == "apart" else 500 if "pairs" in name else 1000
    course = dict(WAKE, hz=4000, groups=g, plan=plan, count=35 if len(plan) == 1 or name == "apart" else 35500 // length // len(plan), length=length,
                  order="shuffled" if len(plan) > 1 else "alternating")
    return go(work, f"train-trio-{name}-{seed}", 36, course=course, seed=seed, **{**LEARNING, **lesson("slow-l")}, **OUTSIDE)


def succession(work, jobs=None, seconds=30):
    """Two of three groups learn to follow each other: does the one then call the other, without a cue?"""
    k = lesson("slow-l")
    total = 1 + .094 * k["nmda"]

    def one(job):
        name, seed = job
        x = train_trio(work, name, seed)
        return x, go(work, f"free-trio-{name}-{seed}", seconds, load=os.path.join(work, f"train-trio-{name}-{seed}.weights"), seed=seed, **{**LEARNING, **k}, **OUTSIDE)

    for (name, seed), (x, y) in many(one, jobs or [(n, 1) for n in COURSES]):
        g = trio(work)
        m = trio_weights(work, os.path.join(work, f"train-trio-{name}-{seed}.weights"), g, total)
        print(name, seed, "| weights from-onto", " ".join(f"{q} {v:.2f}" for q, v in m.items()), "|", show_follow(y, g), flush=True)


def after_cue(work, r, g, count, length, start=500, cue=100):
    """Rates of all groups (Hz, 50 ms) from the start of each cue: {group: array of cues x time}."""
    edges = np.arange(0, length / 1000 + 1e-9, .05)
    return {k: np.array([np.histogram(r[0][np.isin(r[1], c)] - start / 1000 - i * length / 1000, edges)[0] for i in range(count)]) / len(c) / .05
            for k, c in g.items()}


def call(work, jobs=None, first="A", count=20, length=2000):
    """One group is activated every 2 s, nothing learns: who follows? Rates of the groups from 100 to 300 ms after the start of the cue (it lasts
    100 ms), and which of the others is ahead then. Also after how many cues
    another group is on (as in `follow`) within 300 ms of the start. Below them the mean rates in steps of 50 ms."""
    k = lesson("slow-l")

    def one(job):
        name, seed = job
        train_trio(work, name, seed)
        g = {x: named(c) for x, c in trio(work).items()}
        return go(work, f"call-{first}-{name}-{seed}", .5 + count * length / 1000, load=os.path.join(work, f"train-trio-{name}-{seed}.weights"), seed=seed,
                  course=dict(WAKE, hz=4000, groups=g, plan=[{first: 0}], count=count, length=length), **{**LEARNING, **k}, **OUTSIDE)

    for (name, seed), r in many(one, jobs or [(n, 1) for n in COURSES]):
        h = after_cue(work, r, trio(work), count, length)
        x, y = [o for o in "ABC" if o != first]
        late = {o: h[o][:, 2:6].mean(1) for o in "ABC"}
        d = late[x] - late[y]
        on = [next((q[0] for q in follow(r, trio(work), .3)[0] if q[0] != first and 0 < q[1] - .5 - i * length / 1000 < .301), "-") for i in range(count)]
        print(name, seed, f"| {first} cued {h[first][:, :2].mean():.0f} Hz | 100-300 ms: " + ", ".join(f"{o} {v.mean():.1f}" for o, v in late.items())
              + f" | {x} ahead of {y} after {(d > 0).sum()} of {count}, by {d.mean():.1f} +- {d.std() / count ** .5:.1f} Hz | next within 300 ms: "
              + ", ".join(f"{o} {on.count(o)}" for o in (x, y)), flush=True)
        for o in "ABC":
            print("   ", o, " ".join(f"{v:.0f}" for v in h[o].mean(0)[:24]), flush=True)


def calls(work):
    """`call` for all courses and wirings: A is activated, then B."""
    call(work, [("AB", 1), ("AC", 1), ("apart", 1), ("AB", 2), ("AC", 2), ("AB", 3), ("AC", 3)])
    call(work, [("AB", 1), ("AB", 2), ("AB", 3), ("AC", 1)], first="B", count=12)


# What keeps the first group quiet: the trained weights of "A then B" (and "apart"), with those between some groups multiplied. "AA" is within A, "AB"
# from A onto B, "iA" from the inhibitory cells onto A.
CHANGES = {"none": {}, "within": dict(AA=1.18), "uncalled": dict(AB=.15), "uncalled-within": dict(AB=.15, AA=1.18), "uninhibited": dict(iA=.95)}


def changed(work, name, seed, change):
    """The trained weights with one of CHANGES, or with factors for kinds of links, as in "next.5-inh1.2": "next" for those from each group onto the next
    of its loop, "back" for those the other way, "own" for those within the groups, "a" for those within A (after "own"), "inh" for those from inhibitory onto all excitatory cells, "exc" for those between all excitatory cells.
    Returns the file."""
    file, to = os.path.join(work, f"train-trio-{name}-{seed}.weights"), os.path.join(work, f"changed-{name}-{seed}-{change}.weights")
    post, pre, w, where = weights(file)
    data, g = bytearray(open(file, "rb").read()), trio(work)
    if change in CHANGES:
        factors = CHANGES[change]
    else:
        factors, steps = {}, [name[i:i + 2] for i in range(3)]
        for kind, x in re.findall(r"([a-z]+)([.\d]+)", change):
            factors |= {q: float(x) for q in {"next": steps, "back": [q[::-1] for q in steps], "own": ["AA", "BB", "CC"], "a": ["AA"], "inh": ["i*"], "exc": ["e*"]}[kind]}
    for (a, b), factor in factors.items():
        for i in np.where((pre >= S.N_EXC if a == "i" else pre < S.N_EXC if a == "e" else np.isin(pre, g[a])) & (post < S.N_EXC if b == "*" else np.isin(post, g[b])))[0]:
            w[i] *= factor
            struct.pack_into("<f", data, where[i], w[i])
    open(to, "wb").write(data)
    return to


def together(r, g, a, b, start=1, step=.01):
    """Do two groups rise and fall together? The correlation of their rates over 200 ms, the highest one at any delay up to 500 ms, and that delay: how
    much later b is than a, in ms."""
    edges = np.arange(start, r[0][-1], step)
    x, y = (np.convolve(np.histogram(r[0][np.isin(r[1], g[k])], edges)[0], np.ones(20), "valid") for k in (a, b))
    n = 50
    c = [np.corrcoef(x[n:-n], y[n + d:len(y) - n + d])[0, 1] for d in range(-n, n + 1)]
    return c[n], max(c), (int(np.argmax(c)) - n) * step * 1000


FREE = dict(cap=40)  # for changed weights: with the limit they were learned with, those above it would be cut


def quiet(work, jobs=None, seconds=20):
    """Why does the first group stay quiet when the sheet is left alone? With changed weights, and with other cells in its role."""
    k = lesson("slow-l")

    def one(job):
        name, seed, change = job
        train_trio(work, name, seed)
        if (seed, change) == (1, "none") and name in ("AB", "AC", "apart"):
            t, who, xy = go(work, f"free-trio-{name}-1", 30)
            return t[t < seconds], who[t < seconds], xy
        return go(work, f"quiet-{name}-{seed}-{change}", seconds, load=changed(work, name, seed, change), seed=seed, **{**LEARNING, **k, **FREE}, **OUTSIDE)

    jobs = jobs or [("AB", 1, "within"), ("AB", 1, "uncalled"), ("AB", 1, "uncalled-within"), ("AB", 1, "uninhibited"), ("apart", 1, "within"),
                    ("BA", 1, "none"), ("CA", 1, "none"), ("AB", 1, "none"), ("AC", 1, "none"), ("apart", 1, "none"),
                    ("AB", 2, "none"), ("AB", 3, "none"), ("AB", 2, "uncalled"), ("AB", 3, "uncalled"), ("AC", 2, "none"), ("AC", 3, "none")]
    for (name, seed, change), r in many(one, jobs):
        print(name, seed, change, "|", show_follow(r, trio(work)), "| together now, at best, delay ms:",
              ", ".join(f"{a}{b} {x:.2f} {y:.2f} {z:.0f}" for a, b in ("AB", "AC", "BC") for x, y, z in [together(r, trio(work), a, b)]), flush=True)


def around(r, g, start=1, step=.02):
    """Does activity go around the three groups? Laps per second in the order A B C (negative: A C B), from the angle of the rates over 200 ms, and how
    unequal the groups are on average: 0 if all fire alike, 1 if only one fires."""
    edges = np.arange(start, r[0][-1], step)
    h = np.array([np.convolve(np.histogram(r[0][np.isin(r[1], g[k])], edges)[0], np.ones(10), "valid") for k in "ABC"])
    z = np.exp(2j * np.pi * np.arange(3) / 3) @ h
    turned = np.angle(z[1:] / z[:-1])
    size = np.abs(z)[1:] / h.sum(0)[1:]
    return turned.sum() / 2 / np.pi / (len(z) * step), size.mean()


AROUND = "own1.4-a1.7-next.45-back.4"  # the changes with which the sheet goes around, found in the first wiring
LOOPS = ([(n, 1) for n in ("ABCA", "ACBA", "ABCA-pairs", "ACBA-pairs")]
         + [("ABCA-pairs", 1, c) for c in ("next.3", "next.45", "next.6", "next.75", "own1.15-next.5", "own1.3-next.5", "own1.3-next.8", "own1.3-next1")]
         + [("ABCA-pairs", 1, f"own{o}-next{n}-back.4") for o in ("1.2", "1.4") for n in (".15", ".3", ".45", ".6")]
         + [(n, 1, f"own1.4-a{a}-next{x}-back.4") for a in ("1.7", "2") for x in (".45", ".6") for n in ("ABCA-pairs", "ACBA-pairs")]
         + [(n, seed, AROUND) for seed in (2, 3) for n in ("ABCA-pairs", "ACBA-pairs")])


def loop(work, jobs=None, seconds=30):
    """Three groups learn to follow each other in a circle, in one direction or the other. Does the sheet then go around by itself?"""
    k = lesson("slow-l")

    def file(name, seed, change=None):
        return os.path.join(work, f"changed-{name}-{seed}-{change}.weights" if change else f"train-trio-{name}-{seed}.weights")

    def one(job):
        name, seed, *change = job
        train_trio(work, name, seed)
        if change:
            changed(work, *job)
        return go(work, "free-trio-" + "-".join(map(str, job)), seconds, load=file(*job), seed=seed, **{**LEARNING, **k, **(FREE if change else {})}, **OUTSIDE)

    for job, r in many(one, jobs or LOOPS):
        g = trio(work)
        m = trio_weights(work, file(*job), g, 1 + .094 * k["nmda"])
        order = "".join(x[0] for x in follow(r, g)[0])
        ahead = sum(x + y in ("AB", "BC", "CA") for x, y in zip(order, order[1:]))
        laps, size = around(r, g)
        print(*job, "| weights from-onto", " ".join(f"{q} {v:.2f}" for q, v in m.items()), "|", show_follow(r, g),
              f"| steps A>B>C>A {ahead}, the other way {max(len(order) - 1, 0) - ahead} | {laps:.2f} laps/s, unequal {size:.2f} | together now, at best, delay ms:",
              ", ".join(f"{a}{b} {x:.2f} {y:.2f} {z:.0f}" for a, b in ("AB", "BC", "CA") for x, y, z in [together(r, g, a, b)]), flush=True)


def even_trio(work):
    """Three groups as in `trio`, but each with the same number of cells of each threshold."""
    cells = np.concatenate(list(trio(work).values()))
    kind = np.array([int(n[3]) for n in named(cells)])
    cells = cells[np.argsort(kind, kind="stable")]
    return {g: cells[i::3] for i, g in enumerate("ABC")}


# Lessons for a loop in two parts: first each group alone, then the pairs. The highest weight as a multiple of ee and the weakening as a multiple, for
# both parts; "alone" and "pairs": seconds, ms from one activation (or pair) to the next, alone: also events per second, if not 4000; pairs: also ms from the start of one group to the next.
# Without that, the whole loop is practiced over and over, with these ms from one group to the next. Then the weakening in this part and the events per second,
# if others.
# "tN@2" is lesson "tN" in a sheet with twice as many inputs per cell (its weights are given times 2), "tN^down1.2time.8hz1.2" with the weakening, the time
# of the first part and the activation changed by these factors.
# "tA+24" is lesson "tA" and then 24 s of each group alone again, as in the first part.
MADE = {f"{n}{p}": dict(cap=cap, down=down, alone=alone, pairs=pairs)
        for n, (cap, down, alone) in {"p": (20, 1, (36, 400)), "q": (20, 1.5, (36, 400)), "r": (20, 2, (36, 400)), "s": (10, 2, (36, 400)), "t": (20, 1.25, (42, 400)), "u": (20, 1.5, (56, 400)), "v": (20, 1.25, (64, 400)),
                                      "w": (10, 2, (24, 400, 7000)), "x": (10, 3, (24, 400, 7000)), "y": (12, 3, (24, 400, 7000)), "z": (10, 4, (24, 400, 7000)),
                                      "W": (11, 2, (14, 400, 7000)), "X": (11, 2.5, (24, 400, 7000)),
                                      "S": (11, 2, (20, 600, 7000)), "T": (11, 1.7, (16, 500, 7000))}.items()
        for p, pairs in {"": None, "0": (), "1": (6, 500, 100), "2": (12, 500, 100), "3": (9, 250), "4": (6, 150), "5": (18, 250), "6": (5, 250),
                             "7": (6, 100, None, 2), "8": (6, 100, None, 1.5), "9": (6, 100, None, 3),
                             "A": (6, 100, None, 4), "B": (3, 100, None, 3), "C": (6, 100, None, 5), "D": (12, 100, None, 5), "E": (9, 100, None, 4),
                             "F": (6, 100, None, 5, 7000), "G": (3, 100, None, 5, 7000), "H": (6, 100, None, 8, 7000), "I": (3, 100, None, 8, 7000), "J": (6, 100, None, 6, 7000),
                             "K": (2, 100, None, 8, 7000), "L": (2, 100, None, 6, 7000), "M": (3.5, 100, None, 8, 7000), "N": (1.4, 100, None, 6, 7000), "O": (2, 100, None, 7, 7000),
                             "P": (1.4, 100, None, 8, 7000), "Q": (0.8, 100, None, 6, 7000)}.items()}

# The loop from the start, without a first part: highest weight, weakening, seconds, ms from one group to the next, events per second.
MADE |= {n: dict(cap=cap, down=down, alone=None, pairs=(train, step, None, down, hz)) for n, (cap, down, train, step, hz) in {
    "l1": (11, 2.5, 14, 200, 7000), "l2": (11, 3, 20, 200, 7000), "l3": (11, 2.5, 10, 130, 7000), "l4": (11, 3, 14, 130, 7000)}.items()}

# A rest after the lesson, "tN~scale": 20 s without cues in which only the balance is learned, not from spike timing: time constant of scaling (s) and
# rate of the inhibitory synapses (mV).
REST = {"scale": (20, .01), "inhibit": (200, .1), "both": (20, .1)}


def made(work, jobs=None, seconds=30):
    """The loop, learned with one of MADE in groups that are alike, nothing changed by hand: weights, and does the sheet go around by itself?
    jobs: (lesson, "ABC" or "ACB", wiring). Lessons without a second part: only the weights, or with
    "0" also the run, as a control."""
    base = lesson("slow-l")
    total = 1 + .094 * base["nmda"]

    def file(run):
        return os.path.join(work, run + ".weights")

    def one(job):
        name, way, seed = job
        name, _, vary = name.partition("^")
        name, _, more = name.partition("@")
        name, _, rest = name.partition("~")
        name, _, again = name.partition("+")
        tag = ("@" + more if more else "") + ("^" + vary if vary else "")
        x = MADE[name]
        by = dict(time=1, down=1, hz=1) | {a: float(b) for a, b in re.findall(r"([a-z]+)([.\d]+)", vary)}
        g = {c: named(cells) for c, cells in even_trio(work).items()}
        k = {**LEARNING, **base, "cap": x["cap"], "stdp": (STDP[0] * x["down"] * by["down"] / total, base["stdp"][1]), "more": int(more or 1), **OUTSIDE}

        def course(plan, train, length, hz=4000):
            return dict(WAKE, hz=hz * by["hz"], groups=g, plan=plan, count=round((train - .5) * 1000 / length / len(plan)), length=length,
                        order="shuffled" if len(plan) > 1 else "alternating")

        first = x["alone"] and f"made-{x['cap']}-{x['down']}-{'-'.join(map(str, x['alone']))}{tag}-{seed}"
        if first:
            train = round(x["alone"][0] * by["time"])
            go(work, first, train, course=course([{c: 0} for c in "ABC"], train, *x["alone"][1:]), seed=seed, **k)
        if x["pairs"] is None:
            return first, None
        if not x["pairs"]:
            return first, go(work, f"free-{first}", seconds, load=file(first), seed=seed, **k)
        train, length, after, down, hz = (*x["pairs"], None, None, None)[:5]
        k2 = dict(k, stdp=(STDP[0] * (down or x["down"]) * by["down"] / total, base["stdp"][1]))
        order = (course([{a: 0, b: after} for a, b in zip(way, way[1:] + way[0])], train, length) if after
                 else course([{c: i * length for i, c in enumerate(way)}], train, 3 * length, hz or 4000))
        go(work, f"made-{name}{tag}-{way}-{seed}", train, load=first and file(first), frozen=False, seed=seed, course=order, **k2)
        last = f"made-{name}{tag}-{way}-{seed}"
        if again:
            before, last = last, f"made-{name}+{again}{tag}-{way}-{seed}"
            go(work, last, int(again), load=file(before), frozen=False, seed=seed, course=course([{c: 0} for c in "ABC"], int(again), x["alone"][1]), **k)
        if rest:
            before, last = last, f"made-{name}~{rest}{tag}-{way}-{seed}"
            tau, rate = REST[rest]
            go(work, last, 20, load=file(before), frozen=False, seed=seed, **dict(k, stdp=(0, 0), scaling=(4, tau), istdp=(4, rate)))
        return last, go(work, "free-" + last, seconds, load=file(last), seed=seed, **k)

    # The first part is shared by several lessons, so run it before those that need it.
    first, then = (jobs, []) if jobs else ([("t0", "ABC", w) for w in (1, 2, 3)], [("tN", way, w) for w in (1, 2, 3) for way in ("ABC", "ACB")])
    for (name, way, seed), (run, r) in chain(many(one, first), many(one, then)):
        g = even_trio(work)
        m = trio_weights(work, file(run), g, total * int((re.findall(r"@(\d)", name) or [1])[0]))
        steps = [a + b for a, b in zip(way, way[1:] + way[0])]
        own, on, back = (np.mean([m[q] for q in kind]) for kind in (("AA", "BB", "CC"), steps, [q[::-1] for q in steps]))
        text = f"{name} {way} {seed} | own {own:.2f} next {on:.2f} back {back:.2f}"
        if r:
            order = "".join(x[0] for x in follow(r, g)[0])
            right = sum(x + y in steps for x, y in zip(order, order[1:]))
            laps, size = around(r, g)
            text += (f" | {right} of {max(len(order) - 1, 0)} turns the trained way, {laps if way == 'ABC' else -laps:.2f} laps/s, unequal {size:.2f} | "
                     + show_follow(r, g).split(" | A>B")[0])
        print(text, flush=True)


SHIFTS = ("none", "exc.8", "exc1.2", "inh.8", "inh1.2")


def sturdy(work, jobs=None, count=10, length=1500):
    """Does A still call the group trained after it when all weights of a kind are 20% off? As `call`, with changed weights."""
    k = lesson("slow-l")

    def one(job):
        name, seed, change = job
        g = {x: named(c) for x, c in trio(work).items()}
        return go(work, f"sturdy-{name}-{seed}-{change}", .5 + count * length / 1000, load=changed(work, *job), seed=seed,
                  course=dict(WAKE, hz=4000, groups=g, plan=[dict(A=0)], count=count, length=length), **{**LEARNING, **k, **FREE}, **OUTSIDE)

    for (name, seed, change), r in many(one, jobs or [(n, 1, c) for c in SHIFTS for n in ("AB", "AC")]):
        g = trio(work)
        h = after_cue(work, r, g, count, length)
        late = {o: h[o][:, 2:6].mean(1) for o in "ABC"}
        called, other = name[1], "C" if name[1] == "B" else "B"
        on = [next((q[0] for q in follow(r, g, .3)[0] if q[0] != "A" and 0 < q[1] - .5 - i * length / 1000 < .301), "-") for i in range(count)]
        rest = r[0][(r[1] < S.N_EXC) & ~np.isin(r[1], np.concatenate(list(g.values())))]
        print(name, seed, change, f"| {called} next after {on.count(called)} of {count}, {other} after {on.count(other)} | 100-300 ms: called {late[called].mean():.1f}, "
              f"other {late[other].mean():.1f} Hz | cells outside the groups {len(rest) / (S.N_EXC - 3 * BIG) / r[0][-1]:.1f} Hz", flush=True)
    if not jobs:
        print("# The loop set by hand (AROUND), left alone")
        loop(work, [("ABCA-pairs", 1, AROUND)] + [("ABCA-pairs", 1, f"{AROUND}-{c}") for c in SHIFTS[1:]])


def window(work, jobs=None, chunks=8):
    """How long can groups be taught before they merge? Each group alone every 400 ms, in pieces of 6.5 s after which the weights are read. jobs: (times as many
    inputs, weakening as a multiple, wiring, more settings of the sheet)."""
    base = lesson("slow-l")
    total = 1 + .094 * base["nmda"]
    g = even_trio(work)

    def one(job):
        more, down, seed, *others = job
        others = others[0] if others else {}
        k = {**LEARNING, **base, "cap": 20, "stdp": (STDP[0] * down / total, base["stdp"][1]), "more": more, **others, **OUTSIDE}
        tag = f"window-{more}-{down}-{seed}" + "".join(f"-{a}{'_'.join(map(str, np.atleast_1d(b)))}" for a, b in others.items())
        course = dict(WAKE, hz=4000, groups={c: named(x) for c, x in g.items()}, plan=[{c: 0} for c in "ABC"], count=5, length=400, order="shuffled")
        rows, before = [], None
        for i in range(chunks):
            r = go(work, f"{tag}-{i}", 6.5, course=course, seed=seed, load=before, frozen=False, **k)
            before = os.path.join(work, f"{tag}-{i}.weights")
            m = trio_weights(work, before, g, total * more)
            own, between = np.mean([m[a + a] for a in "ABC"]), np.mean([m[a + b] for a in "ABC" for b in "ABC" if a != b])
            rows.append((own, between, np.isin(r[1], np.concatenate(list(g.values()))).sum() / 900 / 6.5))
            if between > 2:
                break
        return rows

    for job, rows in many(one, jobs or [(m, d, 1) for m in (1, 2) for d in (1, 1.25, 1.6)]):
        print(*job, "| every 6.5 s, within/between mV, Hz in the groups:", "  ".join(f"{a:.1f}/{b:.2f} {c:.0f}" for a, b, c in rows), flush=True)


if __name__ == "__main__":
    {"border": border, "states": states, "learn": learn, "seeds": seeds, "ends": ends, "targets": targets, "rates": rates, "kick": kick, "level": level, "own": own, "trained": trained, "traces": traces, "recall": recall,
     "assemblies": assemblies, "complete": complete, "again": again, "unprompted": unprompted, "emerge": emerge, "strengthen": strengthen, "hold": hold, "taught": taught, "proof": proof, "succession": succession, "calls": calls, "quiet": quiet, "loop": loop, "made": made, "sturdy": sturdy, "window": window, "control": control}[sys.argv[1]](sys.argv[2])
