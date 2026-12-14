"""Assembly statistics for a recorded engram-ei run: does an assembly form, and does the rest of the network stay put?

    python assembly_stats.py RECORD_DIR [--assembly A=0-79 ...] [--times 0,5,10,...] [--windows NAME:START-END ...]
        [--decay-s TAU]

--assembly NAME=FIRST-LAST names a range of exc- cells (default A=0-79). For each snapshot time (seconds) it prints the
mean E->E weight within each assembly, into it from the rest, out of it to the rest, and between non-members. For each
window it prints the firing rate of each assembly and of the other exc cells, and Golomb's chi for all exc cells.

--decay-s TAU: the E->E synapses decay toward their starting weight with time constant TAU seconds (`decay=(time=…)`).
The recording holds only learning changes, so each weight is decayed from its last change to the snapshot time.

--initial-weight LO-HI: only the E->E synapses whose starting weight is in this range, to tell apart two E->E layers
(e.g. variants/step8-fast.boo's slow layer, which starts at 0.2 mV, from its fast one, which starts at 0).
"""
import sys
import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc

from baseline_stats import chi


def read_file(path):
    with pa.memory_map(path) as src:
        return ipc.open_file(src).read_all()


def read_stream(path):
    with pa.memory_map(path) as src:
        return ipc.open_stream(src).read_all()


def arg_list(flag, default):
    """Every value after each occurrence of flag, up to the next --option."""
    out = []
    for i, a in enumerate(sys.argv):
        if a == flag:
            for v in sys.argv[i + 1:]:
                if v.startswith("--"):
                    break
                out.append(v)
    return out or default


def main():
    run = sys.argv[1]
    assemblies = {}
    for spec in arg_list("--assembly", ["A=0-79"]):
        name, rng = spec.split("=")
        lo, hi = (int(x) for x in rng.split("-"))
        assemblies[name] = (lo, hi)
    times = [float(x) for x in arg_list("--times", ["0,5,10,15,20,25,30"])[0].split(",")]
    windows = []
    for spec in arg_list("--windows", []):
        name, rng = spec.split(":")
        a, b = (float(x) for x in rng.split("-"))
        windows.append((name, a, b))

    neurons = read_file(f"{run}/neurons.arrow").to_pydict()
    name_of = dict(zip(neurons["neuron"], neurons["name"]))
    exc_ids = np.array([i for i, n in name_of.items() if n.startswith("exc-")], dtype=np.uint64)
    index_of = {i: int(name_of[i].split("-")[1]) for i in exc_ids}
    member = {a: {i for i in exc_ids if lo <= index_of[i] <= hi} for a, (lo, hi) in assemblies.items()}
    in_any = set().union(*member.values()) if member else set()

    # Initial E->E weights.
    syn = read_file(f"{run}/synapses.arrow").to_pydict()
    post0 = np.array(syn["post"], dtype=np.uint64); idx0 = np.array(syn["synapse"], dtype=np.uint64)
    pre0 = np.array(syn["pre"], dtype=np.uint64); w0 = np.array(syn["weight"], dtype=np.float64)
    is_exc = np.isin(pre0, exc_ids) & np.isin(post0, exc_ids)
    # --initial-weight LO-HI: only the E->E synapses that start in this range (to tell apart two E->E layers).
    lo_hi = arg_list("--initial-weight", [])
    if lo_hi:
        lo, hi = (float(x) for x in lo_hi[0].split("-"))
        is_exc &= (w0 >= lo) & (w0 <= hi)
    post0, idx0, pre0, w0 = post0[is_exc], idx0[is_exc], pre0[is_exc], w0[is_exc]
    key0 = post0 * np.uint64(1 << 20) + idx0
    order0 = np.argsort(key0); key0, pre0, post0, w0 = key0[order0], pre0[order0], post0[order0], w0[order0]

    # Synapse classes.
    classes = {}
    pre_in = {a: np.isin(pre0, list(m)) for a, m in member.items()}
    post_in = {a: np.isin(post0, list(m)) for a, m in member.items()}
    for a in member:
        classes[f"{a}->{a}"] = pre_in[a] & post_in[a]
        others_pre = ~np.isin(pre0, list(in_any)); others_post = ~np.isin(post0, list(in_any))
        classes[f"rest->{a}"] = others_pre & post_in[a]
        classes[f"{a}->rest"] = pre_in[a] & others_post
    for a in member:
        for b in member:
            if a < b:
                classes[f"{a}<->{b}"] = (pre_in[a] & post_in[b]) | (pre_in[b] & post_in[a])
    classes["rest->rest"] = ~np.isin(pre0, list(in_any)) & ~np.isin(post0, list(in_any))

    # Weight changes, streamed batch by batch (a long run records hundreds of millions): for each snapshot time T,
    # the last change at or before T of every E->E synapse, and when it happened.
    decay_s = float(arg_list("--decay-s", ["0"])[0])
    snap_w = [w0.copy() for _ in times]
    snap_t = [np.full(len(w0), -1.0) for _ in times]
    with pa.memory_map(f"{run}/weights.arrows") as src:
        for batch in ipc.open_stream(src):
            t = np.asarray(batch.column("t_ns"), dtype=np.float64) / 1e9
            key = np.asarray(batch.column("post"), dtype=np.uint64) * np.uint64(1 << 20) + np.asarray(batch.column("synapse"), dtype=np.uint64)
            after = np.asarray(batch.column("after"), dtype=np.float64)
            pos = np.searchsorted(key0, key)
            ok = (pos < len(key0)) & (key0[np.minimum(pos, len(key0) - 1)] == key)
            t, pos, after = t[ok], pos[ok], after[ok]
            for j, T in enumerate(times):
                m = t <= T
                if not m.any():
                    continue
                tt, pp, ww = t[m], pos[m], after[m]
                order = np.lexsort((tt, pp)); tt, pp, ww = tt[order], pp[order], ww[order]
                last = np.r_[pp[1:] != pp[:-1], True]
                tt, pp, ww = tt[last], pp[last], ww[last]
                newer = tt >= snap_t[j][pp]
                snap_w[j][pp[newer]] = ww[newer]
                snap_t[j][pp[newer]] = tt[newer]

    print(run)
    header = "  t (s) " + "".join(f"{c:>13}" for c in classes)
    print("  mean E->E weight (mV), by class; n = " + ", ".join(f"{c} {int(m.sum())}" for c, m in classes.items()))
    print(header)
    for j, T in enumerate(times):
        cur = snap_w[j]
        since = np.where(snap_t[j] >= 0, T - snap_t[j], T)  # time since the last change (or since 0)
        if decay_s > 0:
            cur = w0 + (cur - w0) * np.exp(-since / decay_s)
        print(f"  {T:5.1f} " + "".join(f"{cur[m].mean():13.3f}" for m in classes.values()))

    if windows:
        sp = read_stream(f"{run}/spikes.arrows")
        st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
        sw = np.asarray(sp.column("neuron"), dtype=np.uint64)
        groups = {a: np.array(sorted(m), dtype=np.uint64) for a, m in member.items()}
        groups["rest"] = np.array([i for i in exc_ids if i not in in_any], dtype=np.uint64)
        print("  window            " + "".join(f"{g + ' Hz':>10}" for g in groups) + "   exc chi")
        for name, a, b in windows:
            m = (st >= a) & (st < b)
            wst, wsw = st[m], sw[m]
            rates = [np.isin(wsw, ids).sum() / len(ids) / (b - a) for ids in groups.values()]
            trains = [wst[wsw == i] for i in exc_ids]
            c = chi(trains, a, b)
            print(f"  {name:<10}{a:5.1f}-{b:<5.1f}" + "".join(f"{r:10.2f}" for r in rates) + f"   {c:7.3f}")


if __name__ == "__main__":
    main()
