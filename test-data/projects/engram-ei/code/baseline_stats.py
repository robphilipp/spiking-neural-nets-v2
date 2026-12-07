"""Step 1 statistics for a recorded engram-ei run: is the network asynchronous and irregular?

    python baseline_stats.py RECORD_DIR [--skip SECONDS]

Prints, for the exc and inh populations: mean firing rate, the spread of rates, the mean coefficient of variation
of inter-spike intervals (CV ~ 1 means Poisson-like, irregular firing), and Golomb's synchrony measure chi (0 is
asynchronous, 1 is fully synchronous; see chi() and docs/background.md). The first --skip seconds (default 1) are left
out as a transient.
"""
import sys
import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc


def read_file(path):
    with pa.memory_map(path) as src:
        return ipc.open_file(src).read_all()


def read_stream(path):
    with pa.memory_map(path) as src:
        return ipc.open_stream(src).read_all()


def chi(times_by_cell, start, end, tau=0.005, dt=0.001):
    """Golomb's synchrony measure chi for spike trains.

    Each cell's spike train is filtered with a causal exponential kernel (time constant tau), giving a smoothed
    activity x_i(t) on a grid of step dt. Then

        chi^2 = Var_t( mean_i x_i(t) ) / mean_i Var_t( x_i(t) )

    the variance of the population's average activity over the average variance of a single cell. For independent
    cells chi^2 is about 1/N; when every cell fires together it is 1. Returned as chi (the square root).
    """
    n_steps = int(round((end - start) / dt))
    if n_steps < 2 or not times_by_cell:
        return float("nan")
    decay = np.exp(-dt / tau)
    pop = np.zeros(n_steps)
    var_sum = 0.0
    for ts in times_by_cell:
        x = np.zeros(n_steps)
        idx = ((np.asarray(ts) - start) / dt).astype(int)
        idx = idx[(idx >= 0) & (idx < n_steps)]
        np.add.at(x, idx, 1.0)
        # causal exponential filter: y[k] = decay * y[k-1] + x[k]
        y = _exp_filter(x, decay)
        pop += y
        var_sum += y.var()
    pop /= len(times_by_cell)
    mean_var = var_sum / len(times_by_cell)
    return float(np.sqrt(pop.var() / mean_var)) if mean_var > 0 else float("nan")


def _exp_filter(x, decay):
    from scipy.signal import lfilter  # noqa: PLC0415 (optional fast path)
    return lfilter([1.0], [1.0, -decay], x)


def load(run):
    neurons = read_file(f"{run}/neurons.arrow").to_pydict()
    spikes = read_stream(f"{run}/spikes.arrows")
    return neurons, spikes


def stats(run, skip_s=1.0):
    neurons, spikes = load(run)
    id_col = "neuron"
    names = dict(zip(neurons[id_col], neurons["name"]))
    sp = spikes.to_pydict()
    who_col = next(c for c in ("actor_id", "neuron", "id") if c in sp)
    t = np.asarray(sp["t_ns"], dtype=np.float64) / 1e9
    who = np.asarray(sp[who_col])
    keep = t >= skip_s
    t, who = t[keep], who[keep]
    end = t.max() if len(t) else skip_s
    dur = end - skip_s
    out = {}
    for pop in ("exc", "inh"):
        ids = [i for i, n in names.items() if n.startswith(pop + "-")]
        mask = np.isin(who, ids)
        tp, wp = t[mask], who[mask]
        order = np.lexsort((tp, wp))
        tp, wp = tp[order], wp[order]
        counts = {i: 0 for i in ids}
        cvs = []
        for i in np.unique(wp):
            ti = tp[wp == i]
            counts[i] = len(ti)
            if len(ti) >= 5:
                isi = np.diff(ti)
                cvs.append(isi.std() / isi.mean())
        rates = np.array(list(counts.values())) / dur
        trains = [tp[wp == i] for i in ids]
        sync = chi(trains, skip_s, end)
        out[pop] = dict(n=len(ids), rate=rates.mean(), rate_sd=rates.std(), silent=float((rates == 0).mean()),
                        cv=float(np.mean(cvs)) if cvs else float("nan"), sync=sync)
    return out, dur


def main():
    run = sys.argv[1]
    skip = float(sys.argv[sys.argv.index("--skip") + 1]) if "--skip" in sys.argv else 1.0
    out, dur = stats(run, skip)
    print(f"{run}  ({dur:.1f} s analysed)")
    for pop, s in out.items():
        print(f"  {pop}: {s['n']} neurons, rate {s['rate']:.2f} ± {s['rate_sd']:.2f} Hz, silent {100*s['silent']:.0f}%, "
              f"CV {s['cv']:.2f}, chi {s['sync']:.3f} (independent: {1/np.sqrt(s['n']):.3f})")


if __name__ == "__main__":
    main()
