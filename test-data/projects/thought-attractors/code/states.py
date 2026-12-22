"""Which cluster ("thought") holds over time, from a recorded run.

  python3 code/states.py RUN_DIR [--bin 50] [--from readout|cluster] [--rows] [--min 100]

Per bin it finds each cluster's rate (Hz per cell) from its cluster cells, or from its readout cells (--from readout,
the default). A bin's state is the cluster above THRESHOLD and at least twice the next one, '-' if none is above it,
'?' otherwise. Runs of one state shorter than --min ms are merged into their neighbours (ignored); the result is a
list of dwells (cluster, start, end). It prints the dwells (--rows: also every bin), the dwell times, the
transition counts, and the share of time in a cluster.
"""
import re
import sys

import numpy as np
import pyarrow as pa
from pyarrow import ipc

THRESHOLD = {"readout": 20.0, "cluster": 15.0}


def load(run):
    neurons = ipc.open_file(pa.memory_map(f"{run}/neurons.arrow")).read_all()
    ids = np.asarray(neurons.column("neuron"), dtype=np.int64)
    names = neurons.column("name").to_pylist()
    sp = ipc.open_stream(pa.memory_map(f"{run}/spikes.arrows")).read_all()
    t = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e6
    n = np.asarray(sp.column("neuron"), dtype=np.int64)
    return ids, names, t, n


def rates(run, bin_ms=50.0, source="readout", end_ms=None):
    """(rates [bins x K], K): Hz per cell for each cluster, from its readout or cluster cells."""
    ids, names, t, n = load(run)
    pat = r"^out(\d+)-" if source == "readout" else r"^c(\d+)-"
    col = np.full(ids.max() + 1, -1, dtype=np.int64)
    for i, name in zip(ids, names):
        m = re.match(pat, name)
        if m:
            col[i] = int(m.group(1))
    k = col.max() + 1
    size = np.bincount(col[col >= 0], minlength=k)
    end = end_ms or (float(np.ceil(t.max() / bin_ms) * bin_ms) if len(t) else bin_ms)
    nb = int(round(end / bin_ms))
    c = col[n]
    ok = (c >= 0) & (t < end)
    counts = np.zeros((nb, k))
    np.add.at(counts, (np.minimum((t[ok] / bin_ms).astype(int), nb - 1), c[ok]), 1)
    return counts / size / (bin_ms / 1000), k


def bin_states(r, source="readout"):
    out = []
    for row in r:
        order = np.argsort(row)[::-1]
        top, second = row[order[0]], row[order[1]]
        if top < THRESHOLD[source]:
            out.append(-1)            # none
        elif top >= 2 * max(second, 1e-9):
            out.append(int(order[0]))
        else:
            out.append(-2)            # unclear
    return out


def dwells(states, bin_ms, min_ms=100.0):
    """Runs of one cluster, with runs of other states shorter than min_ms absorbed; returns [(k, start, end)]."""
    runs = []
    for i, s in enumerate(states):
        if runs and runs[-1][0] == s:
            runs[-1][2] = (i + 1) * bin_ms
        else:
            runs.append([s, i * bin_ms, (i + 1) * bin_ms])
    # drop short runs (any state), then merge neighbours that are now the same cluster
    kept = [r for r in runs if r[2] - r[1] >= min_ms]
    merged = []
    for r in kept:
        if merged and merged[-1][0] == r[0]:
            merged[-1][2] = r[2]
        else:
            merged.append(list(r))
    return [tuple(r) for r in merged]


def decode(run, bin_ms=50.0, source="readout", min_ms=100.0, end_ms=None):
    r, k = rates(run, bin_ms, source, end_ms)
    st = bin_states(r, source)
    return st, dwells(st, bin_ms, min_ms), k, r


def label(s):
    return "-" if s == -1 else "?" if s == -2 else str(s)


def transitions(dw, k):
    """Counts of one cluster's dwell followed by another's (quiet or unclear stretches between are skipped)."""
    seq = [d[0] for d in dw if d[0] >= 0]
    m = np.zeros((k, k), dtype=int)
    for a, b in zip(seq, seq[1:]):
        if a != b:
            m[a, b] += 1
    return m


def main():
    run = sys.argv[1]
    arg = lambda name, default: sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default
    bin_ms, src, min_ms = float(arg("--bin", 50)), arg("--from", "readout"), float(arg("--min", 100))
    st, dw, k, r = decode(run, bin_ms, src, min_ms)
    if "--rows" in sys.argv:
        for i, (row, s) in enumerate(zip(r, st)):
            print(f"{i * bin_ms:7.0f} {label(s):>2} " + " ".join(f"{v:4.0f}" for v in row))
    print("dwells:", " ".join(f"{label(s)}[{(b - a) / 1000:.2f}]" for s, a, b in dw))
    held = [(b - a) for s, a, b in dw if s >= 0]
    total = r.shape[0] * bin_ms
    if held:
        print(f"thoughts: {len(held)}, dwell mean {np.mean(held):.0f} ms, median {np.median(held):.0f} ms, "
              f"sd {np.std(held):.0f} ms, CV {np.std(held) / np.mean(held):.2f}; in a cluster {sum(held) / total:.0%} of the time")
    m = transitions(dw, k)
    print("transitions (row: from, column: to):")
    print("     " + " ".join(f"{j:3d}" for j in range(k)))
    for i in range(k):
        print(f"{i:3d}: " + " ".join(f"{v:3d}" for v in m[i]))


if __name__ == "__main__":
    main()
