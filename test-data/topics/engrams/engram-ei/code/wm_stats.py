"""Working-memory statistics for a recorded wm-* run (step 8): is the cued assembly held through the delay?

    python wm_stats.py RECORD_DIR

Reads the trials from ../engram-working-memory/code/wm.json (written by make_inputs.py), or from the file WM_JSON names. For each trial, per assembly and for the other exc
cells: the rate in the last 200 ms of the delay (Hz; persistent holding shows here), and the response to the
readout pulse, spikes per cell from its start to 50 ms after its end. The response is also given for the same assemblies in the
no-cue trials, so "cued minus uncued" is what the trace adds. "after Hz" is each group's rate in the last 500 ms of
the slot, after the clear pulse (if any): a held assembly that wasn't switched off still fires there.
"""
import json
import os
import sys
import numpy as np

from recall_stats import read

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    run = sys.argv[1]
    wm = json.load(open(os.environ.get("WM_JSON", os.path.join(HERE, "../../engram-working-memory/code/wm.json"))))
    neurons = read(f"{run}/neurons.arrow", False).to_pydict()
    idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"]) if name.startswith("exc-")}
    sp = read(f"{run}/spikes.arrows", True)
    st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
    sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
    order = np.argsort(st); st, sw = st[order], sw[order]
    cell = np.array([idx.get(int(w), -1) for w in sw])
    groups = {n: (cell >= a) & (cell <= b) for n, (a, b) in wm["assemblies"].items()}
    sizes = {n: b - a + 1 for n, (a, b) in wm["assemblies"].items()}
    inside = np.zeros(len(cell), bool)
    for m in groups.values():
        inside |= m
    groups["rest"] = (cell >= 0) & ~inside
    sizes["rest"] = len(idx) - sum(sizes.values())

    def count(g, t0, t1):
        i0, i1 = np.searchsorted(st, [t0, t1])
        return groups[g][i0:i1].sum() / sizes[g]

    names = list(groups)
    print(run)
    print(f"  {'cued':>5} {'delay':>6}   " + "".join(f"{'delay Hz ' + g:>12}" for g in names) + "   " +
          "".join(f"{'readout ' + g:>12}" for g in names) + "   " + "".join(f"{'after Hz ' + g:>12}" for g in names))
    for tr in wm["trials"]:
        cue_end = (tr["cue"] + wm["cue_ms"]) / 1000
        r = tr["readout"] / 1000
        delay = r - cue_end
        hz = [count(g, r - 0.2, r) / 0.2 for g in names]
        resp = [count(g, r, r + wm["readout_ms"] / 1000 + 0.05) for g in names]
        end = (tr["cue"] + wm.get("slot_ms", 8000)) / 1000
        after = [count(g, end - 0.5, end) / 0.5 for g in names]
        print(f"  {tr['cued'] or '-':>5} {delay:>5.1f}s   " + "".join(f"{x:>12.1f}" for x in hz) + "   " +
              "".join(f"{x:>12.2f}" for x in resp) + "   " + "".join(f"{x:>12.1f}" for x in after))


if __name__ == "__main__":
    main()
