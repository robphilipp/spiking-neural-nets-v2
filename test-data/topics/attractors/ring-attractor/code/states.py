"""Which attractor state the ring is in over time, from a recorded run.

  python3 code/states.py RUN_DIR [--bin 100]
prints, per bin, each state's rate (Hz per cell), the shift cells' and the inhibitory pool's rates, and the winner
(the state above 20 Hz and at least twice the next, or '-' for none (quiet) and '?' for no clear winner).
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


def groups(ids, names):
    """Each neuron's group label: state<k>, cw, ccw or inh."""
    label = {}
    for i, name in zip(ids, names):
        m = re.match(r"^(state\d+|cw|ccw|inh)", name)
        label[i] = m.group(1) if m else "other"
    return label


def decode(run, bin_ms=100.0):
    ids, names, t, n = load(run)
    label = groups(ids, names)
    states = sorted({l for l in label.values() if l.startswith("state")}, key=lambda s: int(s[5:]))
    cols = states + ["cw", "ccw", "inh"]
    size = {c: sum(1 for l in label.values() if l == c) for c in cols}
    # (Ids aren't contiguous: they carry the shard.)
    col_of = np.full(ids.max() + 1, -1, dtype=np.int64)
    for i in ids:
        if label[i] in cols:
            col_of[i] = cols.index(label[i])
    end = float(np.ceil(t.max() / bin_ms) * bin_ms) if len(t) else bin_ms
    nb = int(end / bin_ms)
    counts = np.zeros((nb, len(cols)))
    c = col_of[n]
    ok = c >= 0
    np.add.at(counts, (np.minimum((t[ok] / bin_ms).astype(int), nb - 1), c[ok]), 1)
    rates = counts / np.array([size[c] for c in cols]) / (bin_ms / 1000)
    winners = []
    for row in rates:
        s = row[: len(states)]
        order = np.argsort(s)[::-1]
        top, second = s[order[0]], s[order[1]]
        winners.append("-" if top < 20 else (str(order[0]) if top >= 2 * max(second, 1) else "?"))
    return cols, rates, winners


def main():
    run = sys.argv[1]
    bin_ms = float(sys.argv[sys.argv.index("--bin") + 1]) if "--bin" in sys.argv else 100.0
    cols, rates, winners = decode(run, bin_ms)
    print("t(ms)  win " + " ".join(f"{c[-3:]:>5}" if c.startswith("state") else f"{c:>5}" for c in cols))
    for k, (row, w) in enumerate(zip(rates, winners)):
        print(f"{k * bin_ms:6.0f} {w:>4} " + " ".join(f"{v:5.0f}" for v in row))
    print("sequence:", "".join(w if i == 0 or w != winners[i - 1] else "" for i, w in enumerate(winners)))


if __name__ == "__main__":
    main()
