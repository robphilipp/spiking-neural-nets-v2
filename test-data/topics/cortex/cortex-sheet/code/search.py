"""A search for a sheet that works, within the limits of biology (docs/notes.md, "A search for a sheet that works").

    python search.py spread <folder> <first> <last>    candidates spread evenly over the limits; adds to docs/data/search.jsonl, skips those already there
    python search.py again <folder> <tag:wiring> ...    candidates again, in any wiring, with a stricter test of recall; adds to docs/data/again.jsonl
    python search.py show
"""
import json
import os
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from scipy.stats import qmc

import shapes as H
import sheet as S
import studies as U

FILE = os.path.join(S.HERE, "..", "docs", "data", "search.jsonl")
AGAIN = os.path.join(os.path.dirname(FILE), "again.jsonl")
# name: (lowest, highest, on a logarithmic scale). Where they come from: docs/notes.md.
GENES = {
    "ee": (.3, 1.5, True),            # mV, excitatory link onto an excitatory cell, fast part, per signal that gets through
    "strongest": (2, 7, True),        # mV, the most such a link may become
    "ei": (.5, 3, True),              # mV, onto inhibitory cells
    "ie": (2, 10, True),              # mV, from inhibitory onto excitatory cells, before learning
    "ii": (1, 5, True),               # mV, among inhibitory cells
    "near": (.05, .25, False),        # share of the excitatory cells within 0.25 mm that connect to a cell
    "far": (.2, .8, False),           # the same between 0.25 and 0.5 mm, as a share of `near`
    "onto_inh": (.25, .6, False),     # share of the excitatory cells within 0.5 mm that connect to an inhibitory cell, near or far
    "inh_near": (.3, .7, False), "inh_far": (.05, .3, False),  # the same for inhibitory cells, `inh_far` as a share of `inh_near`
    "nmda": (3, 25, True),            # charge of the slow part, unblocked, against the fast
    "slow": (50, 100, False),         # ms, its decay
    "fails": (.3, .7, False),         # share of the signals that fail
    "spread": (1, 4, False),          # mV, SD of the thresholds
    "tired": (5, 60, True), "tired_ms": (50, 500, True),  # adaptation: charge per spike (mV), decay (ms)
    "drive": (14, 24, False),         # mV, mean of the outside input
    "drive_inh": (8, 18, False),      # mV, the same for inhibitory cells
    "drive_mv": (.3, 1, True),        # mV, its single events
    "ltp_ms": (10, 25, False), "ltd_ms": (20, 50, False),  # windows of learning by spike timing
    "weaken": (.5, 1.5, True),        # its weakening, as a multiple of the fit to visual cortex
    "inh_learns": (.01, .2, True),    # mV, step of the inhibitory links' learning
    "scale_s": (20, 300, True),       # s, scaling (much faster than in cortex, as is all learning here)
    "brake": (0, 1, False),           # above 0.5: the weakening grows with how active the receiver lately was
    "brake_hz": (6, 20, True), "brake_s": (1, 10, True),
    "step": (10, 50, True),           # ms from place to place of the shapes taught (a matter of the lesson, not of the sheet)
}


def spread_out(n, seed=1):
    """The first n of a series of candidates that fills the limits evenly."""
    u = qmc.Sobol(len(GENES), seed=seed).random(256)[:n]
    return [{g: float(np.exp(np.log(a) + x * np.log(b / a)) if log else a + x * (b - a)) for x, (g, (a, b, log)) in zip(row, GENES.items())} for row in u]


def settings(g):
    """The settings of `sheet.run` for these genes."""
    r2 = (250 / 1000) ** 2 * np.pi * np.array([S.N_EXC, S.N_INH]) / 4  # cells within 0.25 mm; four times as many within 0.5 mm
    count = lambda near, far, n: (max(1, round((near - far) * n)), max(1, round(far * 4 * n)))
    f = g["ee"] / .9
    return dict(ee=g["ee"], cap=g["strongest"] / g["ee"], ei=g["ei"], ie=g["ie"], ii=g["ii"], spread=g["spread"], own=True,
                inputs=(count(g["near"], g["near"] * g["far"], r2[0]), count(g["inh_near"], g["inh_near"] * g["inh_far"], r2[1])),
                onto_inh=(1, round(g["onto_inh"] * 4 * r2[0])), drive_inh=g["drive_inh"] / .01 / g["drive_mv"],
                nmda=g["nmda"], slow=g["slow"], release=-np.log(g["fails"]) / 10, adapt=(g["tired"], g["tired_ms"]),
                stdp=(U.STDP[0] * f * g["weaken"], U.STDP[1] * f), windows=(g["ltp_ms"], g["ltd_ms"]), istdp=(4, g["inh_learns"]), scaling=(4, g["scale_s"]),
                brake=(g["brake_hz"], g["brake_s"]) if g["brake"] > .5 else None, drive=g["drive"] / .02 / g["drive_mv"], drive_mv=g["drive_mv"])


def bursts(r, start, stop):
    """The greatest rate (Hz) of all excitatory cells together in 20 ms."""
    return np.histogram(r[0][r[1] < S.N_EXC], np.arange(start, stop + .01, .02))[0].max() / S.N_EXC / .02


def answers(r, p, count, length, start=1., untouched=False):
    """Extra spikes per cell in the five places in the 300 ms after each cue of `shapes.CUES`; `untouched`: leaving out cells that the cue activates itself (places overlap)."""
    out = {}
    for i, (cue, (s, _)) in enumerate(H.CUES.items()):
        at = start + (np.arange(count) * len(H.CUES) + i) * length
        out[cue] = []
        for j, c in enumerate(p[s]):
            if untouched and j != H.CUES[cue][1]:
                c = np.setdiff1d(c, p[s][H.CUES[cue][1]])
            rel = np.concatenate([r[0][np.isin(r[1], c)] - a for a in at])
            if not len(c):
                out[cue].append(None)
                continue
            out[cue].append(round((((rel >= 0) & (rel < .3)).sum() - 1.5 * ((rel >= -.2) & (rel < 0)).sum()) / len(c) / count, 3))
    return out


def exam(work, tag, g, seed=1, strict=False):
    """What a candidate does, from cheap to costly tests; stops at the first failure ("failed"). `strict`: more cues, untouched cells only as well, and the sheet before the lessons."""
    k, out, name = settings(g), dict(tag=tag, seed=seed, genes={a: round(b, 4) for a, b in g.items()}), f"search-{tag}{'s' * strict}-{seed}"
    file = lambda x: os.path.join(work, f"{name}-{x}.weights")

    def clean():
        for x in os.listdir(work):
            if x.startswith(name + "-"):
                os.remove(os.path.join(work, x))

    def alive(r, start, stop, most, key):
        m = S.measure(*r, start, stop)
        out[key] = dict(hz=round(float(m["exc"]), 2), inh=round(float(m["inh"]), 2), lv=round(float(m["lv"]), 2), silent=round(float(m["silent"]), 3), corr=round(float(m["corr"][0]), 3),
                        burst=round(float(bursts(r, start, stop)), 1))
        x = out[key]
        return "silent" if x["hz"] < .5 or x["silent"] > .5 else "too active" if x["hz"] > most else "bursts" if x["burst"] > 80 else "regular" if x["lv"] < .5 else None

    try:
        # 1. Without learning by spike timing: irregular, a few Hz. Inhibition finds its strength first, faster than later.
        r = U.go(work, name + "-1", 9, seed=seed, **k | dict(stdp=(0, 0), istdp=(4, .3)))
        out["failed"] = alive(r, 6, 9, 10, "alone")
        if out["failed"]:
            return out
        # 2. Taught P and Q.
        p, before = H.places(work), file(1)
        for c in (1, 2):
            n = H.VERSIONS * len(H.PATHS)
            course = dict(H.lessons(work, g["step"], 1.7 * g["step"], 4000), count=int(np.ceil(11500 / 600 / n)), length=600, order="shuffled")
            r = U.go(work, f"{name}-2{c}", 12, load=before, frozen=False, seed=seed, course=course, **k)
            before = file(f"2{c}")
            out["failed"] = alive(r, 6, 12, 15, f"taught{c}")
            l, m = H.links(work, before)
            out[f"links{c}"] = {q: [round(float(v) / 4.76, 3) for v in x] for q, x in l.items()} | {"all": round(float(m) / 4.76, 3)}
            if out["failed"]:
                return out
        # 3. One end of a shape is activated.
        count, length = 12 if strict else 4, 700
        course = dict(groups={f"C{i}": U.named(p[s][at]) for i, (s, at) in enumerate(H.CUES.values())}, plan=[{f"C{i}": 0} for i in range(len(H.CUES))],
                      count=count, length=length, ms=60, hz=4000, mv=2, start=1000, order="alternating")
        for key, weights in [("cued", before)] + strict * [("untaught", file(1))]:
            r = U.go(work, f"{name}-3{key}", 1 + count * len(H.CUES) * length / 1000, load=weights, seed=seed, course=course, **k)
            out[key] = answers(r, p, count, length / 1000)
            if strict:
                out[key + " untouched"] = answers(r, p, count, length / 1000, untouched=True)
        out["replay"] = replay(out["cued"])
        return out
    except Exception as e:
        out["failed"] = "error: " + str(e)[-300:]
        return out
    finally:
        clean()


def replay(cued):
    """(extra spikes per cell in the last three places after the first is activated; the same backwards), the worse of P and Q by their difference."""
    x = [(np.mean(cued[s + " first"][2:]), np.mean(cued[s + " last"][:3])) for s in H.PATHS]
    return [round(float(v), 3) for v in min(x, key=lambda q: q[0] - max(q[1], 0))]


def read(file=FILE):
    return [json.loads(x) for x in open(file)] if os.path.exists(file) else []


def run(work, jobs, file=FILE, strict=False):
    """jobs: (tag, genes, seed)."""
    done, lock = {(x["tag"], x["seed"]) for x in read(file)}, threading.Lock()

    def one(j):
        x = exam(work, *j, strict=strict)
        with lock:
            open(file, "a").write(json.dumps(x) + "\n")
            print(line(x), flush=True)

    with ThreadPoolExecutor(4) as ex:
        list(ex.map(one, [j for j in jobs if (j[0], j[2]) not in done]))


def line(x):
    a = x.get("alone", {})
    s = f"{x['tag']} {x['seed']} | {x['failed'] or 'passed':10} | alone {a.get('hz')} Hz, inhibitory {a.get('inh')}, LV {a.get('lv')}, corr {a.get('corr')}, burst {a.get('burst')}"
    for c in (1, 2):
        if f"links{c}" in x:
            l, t = x[f"links{c}"], x[f"taught{c}"]
            s += f" | {12 * c} s: {t['hz']} Hz, burst {t['burst']}, forwards/back " + " ".join(f"{l[q][0]:.2f}/{l[q][1]:.2f}" for q in H.PATHS) + f" all {l['all']:.2f}"
    if "replay" in x:
        s += f" | replay {x['replay'][0]:.2f}, backwards {x['replay'][1]:.2f}"
    return s


def spread(work, first, last):
    run(work, [(f"t{i}", g, 1) for i, g in enumerate(spread_out(int(last))) if i >= int(first)])


def again(work, *which):
    genes = {f"t{i}": g for i, g in enumerate(spread_out(60))}
    run(work, [(t, genes[t], int(s)) for t, s in (w.split(":") for w in which)], AGAIN, True)


def show():
    x = read()
    for f in sorted({str(q["failed"])[:12] for q in x}):
        print(f, sum(str(q["failed"])[:12] == f for q in x))
    for q in sorted((q for q in x if "replay" in q), key=lambda q: -(q["replay"][0] - max(q["replay"][1], 0))):
        print(line(q))


if __name__ == "__main__":
    globals()[sys.argv[1]](*sys.argv[2:])
