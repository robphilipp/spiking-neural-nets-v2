"""Can rates tell the thoughts apart? Compares a rate decoder with the timing decoder on the launch run.

  python3 code/rate_vs_timing.py RUN [--bin MS]

RUN is a recording of launch.inputs.toml, where the thought is known: t_k from 0.5 + 2k s to 2 + 2k s. Each bin
(default 50 ms) gives a rate vector (spikes per group) and a timing label. The rate decoder is a nearest-centroid
classifier, trained on half the bins of each thought and tested on the other half; chance is 1/K. The timing
decoder is the pair labelling in thoughts.py (no training). Also printed: how far apart the thoughts' mean rate
vectors are, against the spread of the rate vectors within one thought.
"""
import os
import sys

import numpy as np

os.environ.setdefault("PYTHONDONTWRITEBYTECODE", "1")
sys.path.insert(0, os.path.dirname(__file__))
import make_network as mn  # noqa: E402
import thoughts as th      # noqa: E402


def main(run, bin_ms=50.0):
    names, t, n = th.load(run)
    group = {i: int(nm.split("-")[0][1:]) for i, nm in names.items() if nm.startswith("g")}
    vs = th.volleys(run)
    lab = th.label_pairs(vs)
    X, y, timing = [], [], []
    for k in range(mn.K):
        a = 500 + 2000 * k + 200   # skip the launch itself
        for b in np.arange(a, 2000 + 2000 * k - bin_ms + 1, bin_ms):
            m = (t >= b) & (t < b + bin_ms)
            v = np.zeros(mn.N)
            for i in n[m]:
                if int(i) in group:
                    v[group[int(i)]] += 1
            X.append(v / (mn.SIZE * bin_ms / 1000.0))   # Hz per cell
            y.append(k)
            named = [l for (tv, _), l in zip(vs, lab) if b <= tv < b + bin_ms and l is not None]
            timing.append(max(set(named), key=named.count) if named else -1)
    X, y, timing = np.array(X), np.array(y), np.array(timing)
    train = np.zeros(len(y), bool)
    for k in range(mn.K):
        idx = np.where(y == k)[0]
        train[idx[::2]] = True
    cent = np.array([X[train & (y == k)].mean(0) for k in range(mn.K)])
    pred = np.argmin(((X[:, None, :] - cent[None]) ** 2).sum(-1), axis=1)
    test = ~train
    print(f"bins: {len(y)} ({bin_ms:g} ms), rate per cell {X.mean():.1f} Hz")
    print(f"rate decoder (nearest centroid), test bins: {np.mean(pred[test] == y[test]):.2f} correct (chance {1 / mn.K:.2f})")
    print(f"timing decoder (pairs of volleys), all bins: {np.mean(timing == y):.2f} correct")
    between = np.mean([np.linalg.norm(cent[i] - cent[j]) for i in range(mn.K) for j in range(i + 1, mn.K)])
    within = np.mean([np.linalg.norm(X[y == k] - cent[k], axis=1).mean() for k in range(mn.K)])
    print(f"rate vectors: distance between thoughts' means {between:.2f} Hz, spread within a thought {within:.2f} Hz")
    for k in range(mn.K):
        print(f"  t{k} mean rate per group (Hz): " + " ".join(f"{r:4.1f}" for r in cent[k]))


if __name__ == "__main__":
    a = sys.argv[1:]
    main(a[0], float(a[a.index("--bin") + 1]) if "--bin" in a else 50.0)
