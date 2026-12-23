"""Decodes a timing-thoughts recording from spike timing: volleys, then which thought each pair of volleys belongs to.

  python3 code/thoughts.py RUN [--bin MS] [--volleys] [--segments]

A volley is at least half of a group's cells firing within 6 ms. Two volleys HOP_MS (±4 ms) apart name the thought
whose order has them consecutive (the orders share no pair). A bin is labelled with the thought most of its
labelled pairs name, '-' with no volleys, and '?' when volleys come but no pair names a thought, or none has 80%.
"""
import os
import sys
from collections import Counter

import numpy as np
import pyarrow as pa
from pyarrow import ipc

sys.path.insert(0, os.path.dirname(__file__))
os.environ.setdefault("PYTHONDONTWRITEBYTECODE", "1")
import make_network as mn  # noqa: E402  (the orders and the hop)

PAIR = {(o[i - 1], o[i]): k for k, o in enumerate(mn.ORDERS) for i in range(mn.N)}


def load(run):
    nt = ipc.open_file(pa.memory_map(os.path.join(run, "neurons.arrow"))).read_all()
    names = dict(zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()))
    sp = ipc.open_stream(pa.memory_map(os.path.join(run, "spikes.arrows"))).read_all()
    return names, np.asarray(sp.column("t_ns")) / 1e6, np.asarray(sp.column("neuron"))


def volleys(run, window=6.0):
    names, t, n = load(run)
    out = []
    for g in range(mn.N):
        ids = [i for i, nm in names.items() if nm.startswith(f"g{g}-")]
        x = np.sort(t[np.isin(n, ids)])
        need = (len(ids) + 1) // 2
        i = 0
        while i + need - 1 < len(x):
            if x[i + need - 1] - x[i] <= window:
                j = i + need - 1
                while j + 1 < len(x) and x[j + 1] - x[i] <= window + 4:
                    j += 1
                out.append((float(np.median(x[i:j + 1])), g))
                i = j + 1
            else:
                i += 1
    return sorted(out)


def label_pairs(vs):
    """For each volley, the thought named by it and an earlier volley one hop before it (or None)."""
    lab = []
    for j, (tj, gj) in enumerate(vs):
        k = None
        for i in range(j - 1, -1, -1):
            ti, gi = vs[i]
            if tj - ti > mn.HOP_MS + 4: break
            if tj - ti >= mn.HOP_MS - 4 and (gi, gj) in PAIR:
                k = PAIR[(gi, gj)]; break
        lab.append(k)
    return lab


def segments(vs, lab, min_volleys=4):
    """Thoughts as (start, end, k): runs of volleys named k, ignoring unnamed volleys and runs shorter than
    min_volleys (a stray pair), with neighbouring runs of the same thought joined. A gap of more than 3 hops
    without a named volley ends a thought (silence)."""
    runs = []
    for (tv, _), k in zip(vs, lab):
        if k is None:
            continue
        if runs and runs[-1][2] == k and tv - runs[-1][1] <= 3 * mn.HOP_MS + 4:
            runs[-1][1] = tv; runs[-1][3] += 1
        else:
            runs.append([tv, tv, k, 1])
    out = []
    for r in (r for r in runs if r[3] >= min_volleys):
        if out and out[-1][2] == r[2] and r[0] - out[-1][1] <= 6 * mn.HOP_MS:
            out[-1][1] = r[1]
        else:
            out.append([r[0], r[1], r[2]])
    return [tuple(o) for o in out]


def decode(run, bin_ms=250.0, end_ms=None):
    vs = volleys(run)
    lab = label_pairs(vs)
    end = end_ms or (max(v[0] for v in vs) + bin_ms if vs else bin_ms)
    rows = []
    for b in np.arange(0, end, bin_ms):
        inbin = [l for (tv, _), l in zip(vs, lab) if b <= tv < b + bin_ms]
        named = [l for l in inbin if l is not None]
        if not inbin:
            s = "-"
        elif named and Counter(named).most_common(1)[0][1] >= 0.8 * len(inbin):
            s = f"t{Counter(named).most_common(1)[0][0]}"
        else:
            s = "?"
        rows.append((b, len(inbin), len(named), s))
    return rows, vs, lab


if __name__ == "__main__":
    args = sys.argv[1:]
    bin_ms = float(args[args.index("--bin") + 1]) if "--bin" in args else 250.0
    rows, vs, lab = decode(args[0], bin_ms)
    if "--volleys" in args:
        for (tv, g), l in zip(vs, lab):
            print(f"{tv:9.1f} g{g:<3} {'' if l is None else f't{l}'}")
    else:
        print("   bin  volleys named  thought")
        for b, nv, nn, s in rows:
            print(f"{b:6.0f} {nv:8d} {nn:5d}  {s}")
    if "--segments" in args:
        for a, b, k in segments(vs, lab):
            print(f"  t{k} {a:9.1f} - {b:9.1f}  ({(b - a) / 1000:.2f} s)")
    seq = [s for _, _, _, s in rows]
    print("sequence:", " ".join(s for i, s in enumerate(seq) if i == 0 or s != seq[i - 1]))
