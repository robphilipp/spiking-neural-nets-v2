"""Which spiking pattern the ring is in over time, from a recorded run.

  python3 code/waves.py RUN_DIR [--bin 250] [--volleys]

A volley is a group's burst: at least half its cells firing within 6 ms. For each volley, the next volley in a
neighbouring group (within 4-30 ms) says which way the activity went: +1 clockwise (group k to k+1), -1
counter-clockwise. Per bin it prints the volleys, the clockwise and counter-clockwise steps, the number of waves
(volleys per bin times the mean step time, divided by the bin), the background rate of the excitatory cells outside
volleys, and the pattern:
  cw1, ccw1, cw2, ...  waves going one way (the number of waves after the direction)
  -                    quiet: no volleys
  ?                    mixed or unclear
"""
import re
import sys

import numpy as np
import pyarrow as pa
from pyarrow import ipc


def load(run):
    neurons = ipc.open_file(pa.memory_map(f"{run}/neurons.arrow")).read_all()
    ids = np.asarray(neurons.column("neuron"), dtype=np.int64)
    names = neurons.column("name").to_pylist()
    sp = ipc.open_stream(pa.memory_map(f"{run}/spikes.arrows")).read_all()
    t = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e6
    n = np.asarray(sp.column("neuron"), dtype=np.int64)
    return ids, names, t, n


def group_of(ids, names):
    g = np.full(ids.max() + 1, -1, dtype=np.int64)
    for i, name in zip(ids, names):
        m = re.match(r"^g(\d+)-", name)
        if m:
            g[i] = int(m.group(1))
    return g


def volleys(run, window_ms=6.0):
    """(time, group) of every volley, sorted by time; and the number of groups and cells per group."""
    ids, names, t, n = load(run)
    g = group_of(ids, names)
    ng = g.max() + 1
    size = np.bincount(g[g >= 0], minlength=ng)
    gs = g[n]
    out = []
    for k in range(ng):
        ts = np.sort(t[gs == k])
        i = 0
        while i < len(ts):
            j = np.searchsorted(ts, ts[i] + window_ms)
            if j - i >= size[k] / 2:
                out.append((float(np.median(ts[i:j])), k))
                i = j
            else:
                i += 1
    out.sort()
    return out, ng, (t, gs)


def steps(vs, ng, lo=4.0, hi=30.0):
    """For each volley, +1 or -1 if a neighbouring group's volley follows within lo-hi ms (0 if none), and that delay."""
    res = []
    for a, (ta, ka) in enumerate(vs):
        d, dt = 0, np.nan
        for tb, kb in vs[a + 1:]:
            if tb - ta > hi:
                break
            if tb - ta < lo:
                continue
            if kb == (ka + 1) % ng:
                d, dt = 1, tb - ta
                break
            if kb == (ka - 1) % ng:
                d, dt = -1, tb - ta
                break
        res.append((d, dt))
    return res


def decode(run, bin_ms=250.0):
    vs, ng, (t, gs) = volleys(run)
    st = steps(vs, ng)
    end = float(np.ceil(t.max() / bin_ms) * bin_ms) if len(t) else bin_ms
    rows = []
    for b in range(int(end / bin_ms)):
        lo, hi = b * bin_ms, (b + 1) * bin_ms
        sel = [i for i, (tv, _) in enumerate(vs) if lo <= tv < hi]
        cw = sum(1 for i in sel if st[i][0] == 1)
        ccw = sum(1 for i in sel if st[i][0] == -1)
        dts = [st[i][1] for i in sel if st[i][0] != 0]
        waves = len(sel) * np.mean(dts) / bin_ms if dts else 0.0
        if not sel:
            pat = "-"
        elif cw >= 0.8 * len(sel) and ccw == 0:
            pat = f"cw{max(1, round(waves))}"
        elif ccw >= 0.8 * len(sel) and cw == 0:
            pat = f"ccw{max(1, round(waves))}"
        else:
            pat = "?"
        rows.append((lo, len(sel), cw, ccw, waves, pat))
    return rows, vs


def main():
    run = sys.argv[1]
    bin_ms = float(sys.argv[sys.argv.index("--bin") + 1]) if "--bin" in sys.argv else 250.0
    rows, vs = decode(run, bin_ms)
    if "--volleys" in sys.argv:
        for tv, k in vs:
            print(f"{tv:9.1f} g{k}")
    print("  t(ms) volleys   cw  ccw waves pattern")
    for lo, nv, cw, ccw, w, pat in rows:
        print(f"{lo:7.0f} {nv:7d} {cw:4d} {ccw:4d} {w:5.2f} {pat}")
    pats = [r[5] for r in rows]
    print("sequence:", " ".join(p for i, p in enumerate(pats) if i == 0 or p != pats[i - 1]))


if __name__ == "__main__":
    main()
