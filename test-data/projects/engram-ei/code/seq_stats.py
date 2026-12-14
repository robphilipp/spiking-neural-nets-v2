"""Sequence statistics for a recorded seq-* run (step 9): after training A, B, C, does a cue to A set B and then C
going, in order?

    python seq_stats.py RECORD_DIR

Reads the tests from code/seq.json (written by make_inputs.py), or from the file SEQ_JSON names. For each block
(before and after training) and each cued assembly, averaged over its cues: each assembly's rate (Hz) in time bins
from the cue's start: during the cue, then after it ends. A learned chain shows as the next assembly firing in the
bins just after the cue, then the one after it; the previous ones should stay at background.
"""
import json
import os
import sys
import numpy as np

from recall_stats import read

HERE = os.path.dirname(os.path.abspath(__file__))
BINS_MS = [(0, None), (0, 50), (50, 100), (100, 150), (150, 200), (200, 300), (300, 500)]   # None: the cue itself


def main():
    run = sys.argv[1]
    seq = json.load(open(os.environ.get("SEQ_JSON", os.path.join(HERE, "seq.json"))))
    neurons = read(f"{run}/neurons.arrow", False).to_pydict()
    idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"]) if name.startswith("exc-")}
    sp = read(f"{run}/spikes.arrows", True)
    st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
    sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
    order = np.argsort(st); st, sw = st[order], sw[order]
    cell = np.array([idx.get(int(w), -1) for w in sw])
    groups = {n: (cell >= a) & (cell <= b) for n, (a, b) in seq["assemblies"].items()}
    sizes = {n: b - a + 1 for n, (a, b) in seq["assemblies"].items()}
    inside = np.zeros(len(cell), bool)
    for m in groups.values():
        inside |= m
    groups["rest"] = (cell >= 0) & ~inside
    sizes["rest"] = len(idx) - sum(sizes.values())
    cue_s = seq["cue_ms"] / 1000

    def rate(g, t0, t1):
        i0, i1 = np.searchsorted(st, [t0, t1])
        return groups[g][i0:i1].sum() / sizes[g] / (t1 - t0)

    def label(b):
        return "cue" if b[1] is None else f"+{b[0]}-{b[1]}"

    print(run)
    names = list(groups)
    for block in ["before", "after"]:
        for cued in seq["order"]:
            ats = [t["at"] / 1000 for t in seq["tests"] if t["block"] == block and t["cued"] == cued]
            print(f"  {block:>6} cue {cued}  (Hz)  " + "".join(f"{label(b):>9}" for b in BINS_MS))
            for g in names:
                row = []
                for b in BINS_MS:
                    vals = [rate(g, t, t + cue_s) if b[1] is None else rate(g, t + cue_s + b[0] / 1000, t + cue_s + b[1] / 1000)
                            for t in ats]
                    row.append(np.mean(vals))
                print(f"  {'':>6} {g:>10}       " + "".join(f"{x:>9.1f}" for x in row))


if __name__ == "__main__":
    main()
