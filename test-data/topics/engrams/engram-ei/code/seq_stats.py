"""Sequence statistics for a recorded seq-* run (step 9): after training A, B, C, does a cue to A set B and then C
going, in order?

    python seq_stats.py RECORD_DIR

Reads the tests from ../engram-sequences-compressed/code/seq.json (written by make_inputs.py), or from the file SEQ_JSON names. For each block
(before and after training) and each cued assembly, averaged over its cues: each assembly's rate (Hz) in time bins
from the cue's start: during the cue, then after it ends. A learned chain shows as the next assembly firing in the
bins just after the cue, then the one after it; the previous ones should stay at background.

Then the timing within the cue: each assembly's rate in 10 ms bins from the cue's start (to 150 ms, or
SEQ_TIMING_MS), and "when", the center of mass (ms) of its rise above its own rate in the 500 ms before the cue.
In order means A's center comes first, then B's, then C's.

With partial cues (`cue_fraction` in the JSON), each assembly's uncued part is reported too, as "A-" and so on: how
much of the assembly the cue recruits beyond the cells it drives.

With pulses (seq-replay), last: each assembly's answer to each pulse after the cue (spikes per cell, from the
pulse's start to 30 ms after its end), per block and cue, and for no cue. Replay in order shows as B answering
most to the first pulses after a cue to A, then C.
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
    seq = json.load(open(os.environ.get("SEQ_JSON", os.path.join(HERE, "../../engram-sequences-compressed/code/seq.json"))))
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
    if "cue_fraction" in seq:   # partial cues: each assembly's uncued part ("A-" ...), for completion
        for n, (a, b) in seq["assemblies"].items():
            k = a + round((b - a + 1) * seq["cue_fraction"])
            groups[n + "-"] = (cell >= k) & (cell <= b); sizes[n + "-"] = b - k + 1
    cue_s = seq["cue_ms"] / 1000
    blocks = [b for b in ["before", "after"] if any(t["block"] == b for t in seq["tests"])]
    kinds = list(dict.fromkeys(t["cued"] for t in seq["tests"]))   # in the order tested, None for no cue

    def rate(g, t0, t1):
        i0, i1 = np.searchsorted(st, [t0, t1])
        return groups[g][i0:i1].sum() / sizes[g] / (t1 - t0)

    def label(b):
        return "cue" if b[1] is None else f"+{b[0]}-{b[1]}"

    print(run)
    names = list(groups)
    for block in blocks:
        for cued in [k for k in kinds if k]:
            ats = [t["at"] / 1000 for t in seq["tests"] if t["block"] == block and t["cued"] == cued]
            print(f"  {block:>6} cue {cued}  (Hz)  " + "".join(f"{label(b):>9}" for b in BINS_MS))
            for g in names:
                row = []
                for b in BINS_MS:
                    vals = [rate(g, t, t + cue_s) if b[1] is None else rate(g, t + cue_s + b[0] / 1000, t + cue_s + b[1] / 1000)
                            for t in ats]
                    row.append(np.mean(vals))
                print(f"  {'':>6} {g:>10}       " + "".join(f"{x:>9.1f}" for x in row))


    print("  timing (Hz, 10 ms bins from the cue's start; when: center of the rise, ms)")
    edges = np.arange(0, int(os.environ.get("SEQ_TIMING_MS", 150)) + 10, 10) / 1000
    for block in blocks:
        for cued in [k for k in kinds if k]:
            ats = [t["at"] / 1000 for t in seq["tests"] if t["block"] == block and t["cued"] == cued]
            print(f"  {block:>6} cue {cued}      " + "".join(f"{int(e * 1000):>5}" for e in edges[:-1]) + "   when")
            for g in seq["assemblies"]:
                rates = np.mean([[rate(g, t + a, t + b) for a, b in zip(edges[:-1], edges[1:])] for t in ats], axis=0)
                base = np.mean([rate(g, t - 0.5, t) for t in ats])
                excess = np.clip(rates - base, 0, None)
                when = (excess * (edges[:-1] + 0.005)).sum() / excess.sum() * 1000 if excess.sum() > 0 else float("nan")
                print(f"  {'':>6} {g:>10}  " + "".join(f"{x:>5.0f}" for x in rates) + f"   {when:>4.0f}")

    if "pulses" in seq:
        every, width = seq["pulse_every_ms"] / 1000, (seq["pulse_ms"] + 30) / 1000
        first = seq.get("first_pulse_ms", seq["cue_ms"] + seq["pulse_every_ms"]) / 1000
        offsets = [o / 1000 for o in seq.get("pulse_offsets_ms", [])] or [first + k * every for k in range(seq["pulses"])]

        def count(g, t0, t1):
            i0, i1 = np.searchsorted(st, [t0, t1])
            return groups[g][i0:i1].sum() / sizes[g]

        print("  pulses (spikes per cell per pulse, pulse 1 first)")
        for block in blocks:
            for cued in kinds:
                ats = [t["at"] / 1000 for t in seq["tests"] if t["block"] == block and t["cued"] == cued]
                print(f"  {block:>6} cue {cued or '-'}      " + "".join(f"{k:>7}" for k in range(1, seq["pulses"] + 1)))
                for g in names:
                    row = [np.mean([count(g, t + o, t + o + width) for t in ats]) for o in offsets]
                    print(f"  {'':>6} {g:>10}  " + "".join(f"{x:>7.2f}" for x in row))


if __name__ == "__main__":
    main()
