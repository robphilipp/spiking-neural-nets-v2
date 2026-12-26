"""Cross-talk between assemblies in a recorded engram-ei run: does a cue recall only its own assembly?

    python crosstalk_stats.py RECORD_DIR --assembly A=0-79 B=80-159 ... --block NAME:FIRST-LAST:START-END ...
        [--period 0.5] [--window 0.025]

Each --block is a stretch of the run in which exc cells FIRST to LAST are kicked every --period seconds from START.
For every kick, and every group (each assembly's members that were not kicked, the cells shared by two assemblies,
and the exc cells in no assembly), spikes per cell are counted in the --window after the kick, minus what the
group's rate in the 100 ms before the kick would give. Printed as the mean over the block's kicks.
"""
import sys
import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc

from assembly_stats import arg_list


def read(path, stream):
    with pa.memory_map(path) as src:
        return (ipc.open_stream(src) if stream else ipc.open_file(src)).read_all()


def cells(rng):
    lo, hi = (int(x) for x in rng.split("-"))
    return set(range(lo, hi + 1))


def main():
    run = sys.argv[1]
    assemblies = {}
    for spec in arg_list("--assembly", []):
        name, rng = spec.split("=")
        assemblies[name] = cells(rng)
    period = float(arg_list("--period", ["0.5"])[0])
    window = float(arg_list("--window", ["0.025"])[0])

    neurons = read(f"{run}/neurons.arrow", False).to_pydict()
    idx = {n: int(name.split("-")[1]) for n, name in zip(neurons["neuron"], neurons["name"]) if name.startswith("exc-")}
    n_exc = len(idx)
    sp = read(f"{run}/spikes.arrows", True)
    st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
    sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
    order = np.argsort(st); st, sw = st[order], sw[order]
    cell = np.array([idx.get(int(w), -1) for w in sw])

    names = list(assemblies)
    shared = {}
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            both = assemblies[a] & assemblies[b]
            if both:
                shared[f"{a}&{b}"] = both
    in_any = set().union(*assemblies.values())
    rest = set(range(n_exc)) - in_any

    print(run)
    print(f"  extra spikes per cell, 0-{window * 1000:.0f} ms after each kick (uncued members only)")
    cols = names + list(shared) + ["rest"]
    print("  block            " + "".join(f"{c:>9}" for c in cols))
    for spec in arg_list("--block", []):
        name, rng, times = spec.split(":")
        cued = cells(rng)
        a, b = (float(x) for x in times.split("-"))
        groups = [assemblies[n] - cued for n in names] + [s - cued for s in shared.values()] + [rest - cued]
        masks = [np.isin(cell, list(g)) if g else None for g in groups]
        kicks = np.arange(a, b - 1e-9, period)
        resp = np.zeros(len(groups))
        for t0 in kicks:
            i0, i1 = np.searchsorted(st, [t0, t0 + window])
            j0, j1 = np.searchsorted(st, [t0 - 0.1, t0])
            for g, (grp, m) in enumerate(zip(groups, masks)):
                if m is None:
                    continue
                now = m[i0:i1].sum() / len(grp)
                before = m[j0:j1].sum() / len(grp) * window / 0.1
                resp[g] += now - before
        resp /= len(kicks)
        print(f"  {name:<8}{len(cued):4d} cued " + "".join(
            f"{r:9.2f}" if groups[g] else f"{'-':>9}" for g, r in enumerate(resp)))


if __name__ == "__main__":
    main()
