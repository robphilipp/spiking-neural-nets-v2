"""Recall statistics for a recorded engram-ei run: does a partial cue reactivate the rest of the assembly?

    python recall_stats.py RECORD_DIR --block NAME:K:START-END ... [--assembly 0-79] [--period 0.5] [--cue 0.02]

Each --block names a stretch of the run in which the first K cells of the assembly are kicked every --period seconds
(starting at START) for --cue seconds. Around every kick, spikes per cell are counted for three groups: the cued
cells, the uncued cells of the assembly, and the other exc cells, in four windows relative to the kick:
before (−100 to 0 ms, the baseline), 0–25 ms, 25–50 ms and 50–150 ms. Printed as the mean over kicks, minus the baseline
rate scaled to the window, so 0 means "no response". The last column is the share of uncued assembly cells that fire
at least once in 0–50 ms, minus the share expected from their baseline.
"""
import sys
import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc

from assembly_stats import arg_list


def read(path, stream):
    with pa.memory_map(path) as src:
        return (ipc.open_stream(src) if stream else ipc.open_file(src)).read_all()


WINDOWS = [(-0.100, 0.0), (0.0, 0.025), (0.025, 0.050), (0.050, 0.150)]


def main():
    run = sys.argv[1]
    lo, hi = (int(x) for x in arg_list("--assembly", ["0-79"])[0].split("-"))
    period = float(arg_list("--period", ["0.5"])[0])
    neurons = read(f"{run}/neurons.arrow", False).to_pydict()
    idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"]) if name.startswith("exc-")}
    sp = read(f"{run}/spikes.arrows", True)
    st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
    sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
    order = np.argsort(st); st, sw = st[order], sw[order]
    cell = np.array([idx.get(int(w), -1) for w in sw])

    print(run)
    print("  block     cued  " + "".join(f"{g:>26}" for g in ("cued (spikes/cell)", "uncued in assembly", "rest of exc")) +
          "   uncued firing 0-50 ms")
    print("                  " + "".join("   0-25   25-50  50-150" + " " * 2 for _ in range(3)))
    for spec in arg_list("--block", []):
        name, k, rng = spec.split(":")
        k = int(k)
        a, b = (float(x) for x in rng.split("-"))
        groups = {
            "cued": (cell >= lo) & (cell < lo + k),
            "uncued": (cell >= lo + k) & (cell <= hi),
            "rest": (cell >= 0) & ((cell < lo) | (cell > hi)),
        }
        sizes = {"cued": k, "uncued": hi - lo + 1 - k, "rest": len(idx) - (hi - lo + 1)}
        kicks = np.arange(a, b - 1e-9, period)
        resp = {g: np.zeros(len(WINDOWS)) for g in groups}
        fired = []
        for t0 in kicks:
            for g, m in groups.items():
                for j, (w0, w1) in enumerate(WINDOWS):
                    i0, i1 = np.searchsorted(st, [t0 + w0, t0 + w1])
                    resp[g][j] += m[i0:i1].sum() / sizes[g]
            # share of uncued cells firing at least once in 0-50 ms, and in the 50 ms before (baseline)
            i0, i1 = np.searchsorted(st, [t0, t0 + 0.05]); j0, j1 = np.searchsorted(st, [t0 - 0.05, t0])
            m = groups["uncued"]
            now = len(np.unique(cell[i0:i1][m[i0:i1]])) / sizes["uncued"]
            before = len(np.unique(cell[j0:j1][m[j0:j1]])) / sizes["uncued"]
            fired.append(now - before)
        line = f"  {name:<8}{k:5d}  "
        for g in groups:
            r = resp[g] / len(kicks)
            base = r[0] / 0.100
            line += "".join(f"{r[j] - base * (w1 - w0):7.2f} " for j, (w0, w1) in enumerate(WINDOWS) if j > 0) + "  "
        line += f"   {100 * np.mean(fired):6.0f}%"
        print(line)


if __name__ == "__main__":
    main()
