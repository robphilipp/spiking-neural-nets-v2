"""Measures for the thought-attractors runs: dwell times, transitions, chaos (divergence), cue success.

  python3 code/measure.py RUNS_DIR

RUNS_DIR holds the recordings made by the commands in docs/notes.md ("Reproducing"):
  w-s<seed>       wander.inputs.toml on network.boo, 120 s, seeds 1-5
  l-s<seed>       wander.inputs.toml on network-linked.boo, 120 s, seeds 1-5
  base-s<seed>, again-s<seed>, kick-s<seed>
                  wander on network.boo, 30 s; "again" repeats "base"; "kick" adds one 2 mV pulse to one cell (c3-7)
  cue<mv>/cue-s<seed>
                  cued.inputs.toml written with CUE_MV=<mv>, 22 s
It prints the numbers and writes measures.json there, which code/plot_runs.py draws.
"""
import glob
import json
import os
import re
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(__file__))
from states import decode, transitions  # noqa: E402

BIN = 50.0
K = 8
LINKS = [(k + 3) % K for k in range(K)]
CUES = [(k, 2000 + 2500 * i) for i, k in enumerate([5, 2, 7, 0, 3, 6, 1, 4])]  # as in make_network.py


def wander(runs, prefix):
    out = {"dwells": [], "matrix": np.zeros((K, K), dtype=int), "seeds": {}}
    for run in sorted(glob.glob(os.path.join(runs, f"{prefix}-s*[0-9]"))):
        st, dw, k, r = decode(run, BIN, "cluster")
        held = [b - a for s, a, b in dw if s >= 0]
        # the first and last dwells are cut by the run's ends
        inner = [b - a for s, a, b in dw[1:-1] if s >= 0]
        m = transitions(dw, K)
        seq = [d[0] for d in dw if d[0] >= 0]
        nxt = sum(1 for a, b in zip(seq, seq[1:]) if b == LINKS[a])
        seed = run.rsplit("-s", 1)[1]
        out["seeds"][seed] = dict(thoughts=len(held), mean=float(np.mean(inner)), median=float(np.median(inner)),
                                  cv=float(np.std(inner) / np.mean(inner)), occupied=float(sum(held) / (r.shape[0] * BIN)),
                                  linked_next=nxt, transitions=int(m.sum()),
                                  visits=[int(sum(1 for s in seq if s == j)) for j in range(K)])
        out["dwells"] += inner
        out["matrix"] += m
    out["matrix"] = out["matrix"].tolist()
    return out


def same_spikes(a, b):
    from states import load
    _, _, ta, na = load(a)
    _, _, tb, nb = load(b)
    return bool(len(ta) == len(tb) and np.array_equal(ta, tb) and np.array_equal(na, nb))


def first_difference(a, b):
    """Time (ms) of the first spike that differs between two runs."""
    from states import load
    _, _, ta, na = load(a)
    _, _, tb, nb = load(b)
    n = min(len(ta), len(tb))
    diff = np.nonzero((ta[:n] != tb[:n]) | (na[:n] != nb[:n]))[0]
    return float(min(ta[diff[0]], tb[diff[0]])) if len(diff) else None


def divergence(runs):
    out = {}
    for base in sorted(glob.glob(os.path.join(runs, "base-s*[0-9]"))):
        seed = base.rsplit("-s", 1)[1]
        res = {}
        for other in ("again", "kick", "pert"):
            run = os.path.join(runs, f"{other}-s{seed}")
            if not os.path.exists(run):
                continue
            sa, _, _, ra = decode(base, BIN, "cluster")
            sb, _, _, rb = decode(run, BIN, "cluster", end_ms=ra.shape[0] * BIN)
            n = min(len(sa), len(sb))
            # distance between the two runs' cluster-rate vectors, relative to their size
            d = np.linalg.norm(ra[:n] - rb[:n], axis=1) / (np.linalg.norm(ra[:n], axis=1) + np.linalg.norm(rb[:n], axis=1) + 1e-9)
            same = np.array([a == b for a, b in zip(sa[:n], sb[:n])])
            held = [i for i in range(n) if sa[i] >= 0 or sb[i] >= 0]
            # divergence: the first 250 ms (5 bins) in a row where the two runs hold different clusters
            run_len, t_div = 0, None
            for i in range(n):
                if sa[i] != sb[i] and (sa[i] >= 0 or sb[i] >= 0):
                    run_len += 1
                    if run_len == 5:
                        t_div = (i - 4) * BIN
                        break
                else:
                    run_len = 0
            res[other] = dict(distance=d.tolist(), agree=float(same[held].mean()) if held else 1.0,
                              agree_after_5s=float(same[100:][[i - 100 for i in held if i >= 100]].mean()) if n > 100 else None,
                              diverged_ms=t_div, spikes_equal=same_spikes(base, run), first_diff_ms=first_difference(base, run))
        out[seed] = res
    return out


def cue_success(runs):
    out = {}
    for d in sorted(glob.glob(os.path.join(runs, "cue[0-9]*")), key=lambda p: float(os.path.basename(p)[3:])):
        if not os.path.isdir(d) or not re.match(r"cue[0-9.]+$", os.path.basename(d)):
            continue
        mv = float(os.path.basename(d)[3:])
        trials = []
        for run in sorted(glob.glob(os.path.join(d, "cue-s*[0-9]"))):
            st, dw, k, r = decode(run, BIN, "cluster")
            for c, t in CUES:
                i0 = int(t / BIN)
                before = st[i0 - 1]
                j = i0 - 1
                while j > 0 and st[j - 1] == before:
                    j -= 1
                age = (i0 - j) * BIN                   # how long the current state had lasted when the cue came
                win = st[i0: i0 + 8]                   # within 400 ms of the cue's start
                hit = any(all(s == c for s in win[j: j + 4]) for j in range(len(win) - 3))   # holds 200 ms
                if hit:
                    first = next(j for j in range(len(win)) if win[j] == c)
                    latency = first * BIN
                else:
                    latency = None
                # resumed wandering: another cluster holds 200 ms before the next cue (2.5 s later)
                after = st[i0 + 8: i0 + 50]
                resumed = any(all(s == o for s in after[j: j + 4]) for o in range(K) if o != c for j in range(len(after) - 3))
                trials.append(dict(seed=run.rsplit("-s", 1)[1], cluster=c, t=t, already=before == c, age=age, hit=bool(hit),
                                   latency=latency, resumed=bool(resumed)))
        n = len(trials)
        fresh = [x for x in trials if not x["already"]]
        out[str(mv)] = dict(trials=trials, n=n, hit=sum(x["hit"] for x in trials) / max(n, 1),
                            hit_fresh=sum(x["hit"] for x in fresh) / max(len(fresh), 1), fresh=len(fresh),
                            resumed=sum(x["resumed"] for x in trials if x["hit"]) / max(sum(x["hit"] for x in trials), 1),
                            hit_old=sum(x["hit"] for x in fresh if x["age"] >= 350) / max(sum(1 for x in fresh if x["age"] >= 350), 1),
                            hit_young=sum(x["hit"] for x in fresh if x["age"] < 350) / max(sum(1 for x in fresh if x["age"] < 350), 1),
                            old=sum(1 for x in fresh if x["age"] >= 350), young=sum(1 for x in fresh if x["age"] < 350),
                            latency=float(np.median([x["latency"] for x in trials if x["hit"]])) if any(x["hit"] for x in trials) else None)
    return out


def chance(runs):
    """How often a random 400 ms window, with no cue, holds a given cluster for 200 ms: the hit rate of a cue that did nothing."""
    hits, n = 0, 0
    for run in sorted(glob.glob(os.path.join(runs, "w-s*[0-9]"))):
        st, _, _, _ = decode(run, BIN, "cluster")
        for c, t in CUES:
            for off in range(0, 120000 - 3000, 12500):
                i0 = int((t + off) / BIN)
                win = st[i0: i0 + 8]
                hits += any(all(s == c for s in win[j: j + 4]) for j in range(len(win) - 3))
                n += 1
    return hits / max(n, 1)


def main():
    runs = sys.argv[1]
    res = dict(symmetric=wander(runs, "w"), linked=wander(runs, "l"), divergence=divergence(runs), cues=cue_success(runs),
               chance=chance(runs))
    for name in ("symmetric", "linked"):
        w = res[name]
        print(f"== {name}: {len(w['dwells'])} inner dwells, mean {np.mean(w['dwells']):.0f} ms, median {np.median(w['dwells']):.0f} ms, "
              f"CV {np.std(w['dwells']) / np.mean(w['dwells']):.2f}")
        for s, v in w["seeds"].items():
            print(f"  seed {s}: {v['thoughts']} thoughts, dwell {v['mean']:.0f} ms (CV {v['cv']:.2f}), in a cluster {v['occupied']:.0%}, "
                  f"next = k+3 in {v['linked_next']}/{v['transitions']}, visits {v['visits']}")
        m = np.array(w["matrix"])
        print("  transitions:\n" + "\n".join("   " + " ".join(f"{x:3d}" for x in row) for row in m))
    print("== divergence")
    for s, v in res["divergence"].items():
        print(f"  seed {s}: " + "; ".join(f"{o}: first spike differs {x['first_diff_ms']} ms, diverged at {x['diverged_ms']} ms, agree {x['agree']:.0%}" for o, x in v.items()))
    print(f"== cues (chance of a hit with no cue: {res['chance']:.0%})")
    for mv, v in res["cues"].items():
        print(f"  {mv} mV: hit {v['hit']:.0%} of {v['n']} (not already there: {v['hit_fresh']:.0%} of {v['fresh']}), "
              f"thought held >= 350 ms: {v['hit_old']:.0%} of {v['old']}, younger: {v['hit_young']:.0%} of {v['young']}; "
              f"latency {v['latency']} ms, wandering resumed after {v['resumed']:.0%} of hits")
    with open(os.path.join(runs, "measures.json"), "w") as f:
        json.dump(res, f)


if __name__ == "__main__":
    main()
