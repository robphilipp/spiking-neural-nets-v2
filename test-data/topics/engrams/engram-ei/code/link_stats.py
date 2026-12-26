"""Allocation and linking statistics for the engram-ei link-short / link-long runs (step 6).

    python link_stats.py RECORD_DIR short|long [--threshold 0.5]

Uses code/pools.json (written by make_inputs.py) for the pools, cues and timing. Prints:

- encoding: each pool's mean rate during its presentations, and the share of its cells above 12 Hz (the rule's
  potentiation threshold), for the cells in only that pool and for the shared cells
- engrams: a pool cell is in its memory's engram if the mean weight it receives from the other cells of the pool has
  grown above --threshold mV (from 0.2). Sizes, the overlap of the two engrams, and the overlap expected by chance
  (if engram membership in the shared cells were independent)
- weights: mean E->E weight within each engram (cells only in that engram) and between them
- recall: extra spikes per cell in the 25 ms after each cue kick, for the cued memory's uncued engram cells and for
  the other memory's engram cells that are in neither the cue nor the cued pool
"""
import json
import os
import sys
import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc

HERE = os.path.dirname(os.path.abspath(__file__))


def read(path, stream):
    with pa.memory_map(path) as src:
        return (ipc.open_stream(src) if stream else ipc.open_file(src)).read_all()


def main():
    run, label = sys.argv[1], sys.argv[2]
    threshold = float(sys.argv[sys.argv.index("--threshold") + 1]) if "--threshold" in sys.argv else 0.5
    meta = json.load(open(os.path.join(HERE, "pools.json")))[label]
    pool = {k: set(v) for k, v in meta["pools"].items()}
    cue = {k: set(v) for k, v in meta["cues"].items()}
    shared = pool["A"] & pool["B"]
    only = {"A": pool["A"] - pool["B"], "B": pool["B"] - pool["A"]}

    neurons = read(f"{run}/neurons.arrow", False).to_pydict()
    idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"]) if name.startswith("exc-")}
    id_of = {v: k for k, v in idx.items()}

    # Spikes, by exc cell index.
    sp = read(f"{run}/spikes.arrows", True)
    st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
    sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
    order = np.argsort(st); st, sw = st[order], sw[order]
    cell = np.array([idx.get(int(w), -1) for w in sw])

    # Final E->E weights: start from synapses.arrow, apply the last change of each synapse.
    syn = read(f"{run}/synapses.arrow", False).to_pydict()
    post = np.array(syn["post"], dtype=np.uint64); sidx = np.array(syn["synapse"], dtype=np.uint64)
    pre = np.array(syn["pre"], dtype=np.uint64); w = np.array(syn["weight"], dtype=np.float64)
    exc_ids = np.array(list(idx), dtype=np.uint64)
    ee = np.isin(pre, exc_ids) & np.isin(post, exc_ids)
    post, sidx, pre, w = post[ee], sidx[ee], pre[ee], w[ee]
    key = post * np.uint64(1 << 20) + sidx
    o = np.argsort(key); key, post, pre, w = key[o], post[o], pre[o], w[o]
    wt = read(f"{run}/weights.arrows", True)
    k2 = np.asarray(wt.column("post"), dtype=np.uint64) * np.uint64(1 << 20) + np.asarray(wt.column("synapse"), dtype=np.uint64)
    t2 = np.asarray(wt.column("t_ns"), dtype=np.uint64)
    a2 = np.asarray(wt.column("after"), dtype=np.float64)
    o2 = np.lexsort((t2, k2)); k2, a2 = k2[o2], a2[o2]
    last = np.r_[k2[1:] != k2[:-1], True]
    k2, a2 = k2[last], a2[last]
    pos = np.searchsorted(key, k2)
    ok = (pos < len(key)) & (key[np.minimum(pos, len(key) - 1)] == k2)
    w[pos[ok]] = a2[ok]
    pre_c = np.array([idx[int(x)] for x in pre]); post_c = np.array([idx[int(x)] for x in post])

    def mean_w(from_set, to_set):
        m = np.isin(pre_c, list(from_set)) & np.isin(post_c, list(to_set)) & (pre_c != post_c)
        return w[m].mean() if m.any() else float("nan"), int(m.sum())

    print(f"{run} ({label})")

    # Encoding rates.
    print("  encoding: rate during presentations (Hz), share above 12 Hz")
    for name in ("A", "B"):
        t0, t1 = (x / 1000 for x in meta["encode"][name])
        on = [(t, t + 1.0) for t in np.arange(t0, t1, 2.0)]
        for gname, g in ((f"{name} only", only[name]), ("shared", shared)):
            counts = np.zeros(len(g)); gl = sorted(g); pos_of = {c: i for i, c in enumerate(gl)}
            for a, b in on:
                i0, i1 = np.searchsorted(st, [a, b])
                for c in cell[i0:i1]:
                    if c in pos_of:
                        counts[pos_of[c]] += 1
            rates = counts / len(on)
            print(f"    {name} encoded, {gname:<7} ({len(g):3d} cells): {rates.mean():6.1f} Hz, {100 * (rates > 12).mean():4.0f}% above 12 Hz")

    # Engrams by incoming weight from the rest of the pool.
    engram = {}
    for name in ("A", "B"):
        incoming = {}
        m = np.isin(pre_c, list(pool[name])) & np.isin(post_c, list(pool[name]))
        for c in pool[name]:
            mm = m & (post_c == c)
            incoming[c] = w[mm].mean() if mm.any() else 0.0
        engram[name] = {c for c, v in incoming.items() if v > threshold}
    both = engram["A"] & engram["B"]
    fa = len(engram["A"] & shared) / len(shared); fb = len(engram["B"] & shared) / len(shared)
    print(f"  engrams (mean weight in from own pool > {threshold} mV): A {len(engram['A'])} cells "
          f"({len(engram['A'] & only['A'])} only-A, {len(engram['A'] & shared)} shared), "
          f"B {len(engram['B'])} ({len(engram['B'] & only['B'])} only-B, {len(engram['B'] & shared)} shared)")
    print(f"  overlap: {len(both)} cells in both engrams; expected if independent: {fa * fb * len(shared):.1f} "
          f"(of {len(shared)} shared pool cells)")

    ea, eb = engram["A"] - both, engram["B"] - both
    print("  weights (mV): within A-only engram {:.3f}, within B-only engram {:.3f}, A->B {:.3f}, B->A {:.3f}, "
          "A<->both {:.3f}, B<->both {:.3f}, rest->rest {:.3f}".format(
              mean_w(ea, ea)[0], mean_w(eb, eb)[0], mean_w(ea, eb)[0], mean_w(eb, ea)[0],
              np.nanmean([mean_w(ea, both)[0], mean_w(both, ea)[0]]) if both and ea else float("nan"),
              np.nanmean([mean_w(eb, both)[0], mean_w(both, eb)[0]]) if both and eb else float("nan"),
              mean_w(set(range(1000)) - pool["A"] - pool["B"], set(range(1000)) - pool["A"] - pool["B"])[0]))

    # Recall.
    print("  recall: extra spikes per cell, 0-25 ms after each kick")
    for name, other in (("A", "B"), ("B", "A")):
        a, b = (x / 1000 for x in meta["cue_blocks"][name])
        groups = {
            f"own engram, uncued": (engram[name] - cue[name]),
            f"{other} engram, outside {name}'s pool": engram[other] - pool[name],
            "neither pool": set(range(1000)) - pool["A"] - pool["B"],
        }
        res = {}
        for gname, g in groups.items():
            if not g:
                res[gname] = (float("nan"), 0); continue
            mask = np.isin(cell, list(g))
            tot = 0.0
            kicks = np.arange(a, b - 1e-9, 0.5)
            for t0 in kicks:
                i0, i1 = np.searchsorted(st, [t0, t0 + 0.025]); j0, j1 = np.searchsorted(st, [t0 - 0.1, t0])
                tot += mask[i0:i1].sum() / len(g) - mask[j0:j1].sum() / len(g) * 0.25
            res[gname] = (tot / len(kicks), len(g))
        print(f"    cue {name}: " + "; ".join(f"{g} ({n}) {v:+.2f}" for g, (v, n) in res.items()))


if __name__ == "__main__":
    main()
