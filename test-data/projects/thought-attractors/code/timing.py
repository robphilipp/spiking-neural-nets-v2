"""Timing structure inside thoughts: synchrony, onset order, fine pair timing (against spikes jittered by ±5 ms),
and the population rhythm.

  python3 code/timing.py RUN [RUN...]
"""
import sys, numpy as np
from scipy.stats import spearmanr
sys.path.insert(0, "/home/user/spiking-neural-nets-v2/test-data/projects/thought-attractors/code")
from states import decode, load
rng = np.random.default_rng(0)
JIT = 5.0  # ms, surrogate jitter

def chi2(trains, t0, t1, b=2.0):
    edges = np.arange(t0, t1 + b, b)
    c = np.array([np.histogram(x, edges)[0] for x in trains], float)
    v = c.var(1).mean()
    return c.mean(0).var() / v if v > 0 else np.nan

def run(path):
    ids, names, t, n = load(path)
    st, dw, k, r = decode(path, 10.0, "cluster", min_ms=50.0)
    name = dict(zip(ids, names))
    cells = {}  # cluster -> {cell id: spike times}
    for c in range(k):
        cid = [i for i in ids if name[i].startswith(f"c{c}-")]
        cells[c] = {i: t[n == i] for i in cid}
    out = {"chi": [], "chi_j": [], "rho": [], "rho_rate": [], "cc": [], "cc_j": []}
    lat = {c: [] for c in range(k)}
    for c, s, e in dw[1:-1]:
        if c < 0 or e - s < 300: continue
        tr = [x[(x >= s) & (x < e)] for x in cells[c].values()]
        if sum(len(x) for x in tr) < 100: continue
        out["chi"].append(chi2(tr, s, e))
        trj = [np.sort(x + rng.uniform(-JIT, JIT, len(x))) for x in tr]
        out["chi_j"].append(chi2(trj, s, e))
        # onset latencies: first spike after thought onset, per cell (cells silent in first 200 ms get nan)
        l = np.array([x[(x >= s) & (x < s + 200)][0] - s if np.any((x >= s) & (x < s + 200)) else np.nan for x in cells[c].values()])
        rate = np.array([len(x) / (e - s) for x in tr])
        lat[c].append((l, rate))
        # fine pair timing: fraction of pair coincidences within 2 ms vs jittered, 20 random pairs
        keys = list(range(len(tr)))
        for _ in range(20):
            a, b = rng.choice(keys, 2, replace=False)
            if len(tr[a]) < 5 or len(tr[b]) < 5: continue
            d = np.abs(tr[a][:, None] - tr[b][None, :])
            dj = np.abs(trj[a][:, None] - trj[b][None, :])
            out["cc"].append(np.sum(d <= 2) / max(np.sum(d <= 20), 1))
            out["cc_j"].append(np.sum(dj <= 2) / max(np.sum(dj <= 20), 1))
    # onset order consistency across visits of the same cluster, and how much rate explains it
    for c, visits in lat.items():
        for i in range(len(visits)):
            for j in range(i + 1, len(visits)):
                (l1, r1), (l2, r2) = visits[i], visits[j]
                m = ~np.isnan(l1) & ~np.isnan(l2)
                if m.sum() < 10: continue
                out["rho"].append(spearmanr(l1[m], l2[m])[0])
        for l, rr in visits:
            m = ~np.isnan(l)
            if m.sum() >= 10: out["rho_rate"].append(spearmanr(l[m], -rr[m])[0])
    return out


def rhythm(path):
    """Power spectrum of the active cluster's spike count (1 ms bins) over the first 256 ms of each thought."""
    ids, names, t, n = load(path); name = dict(zip(ids, names))
    st, dw, k, r = decode(path, 10.0, "cluster", min_ms=50.0)
    pw = 0
    for c, s, e in dw[1:-1]:
        if c < 0 or e - s < 300: continue
        cl = np.array([i for i in ids if name[i].startswith(f"c{c}-")])
        h = np.histogram(t[(t >= s) & (t < s + 256) & np.isin(n, cl)], np.arange(s, s + 257, 1.0))[0].astype(float)
        pw = pw + np.abs(np.fft.rfft((h - h.mean()) * np.hanning(256)))**2
    f = np.fft.rfftfreq(256, 1e-3); m = (f > 10) & (f < 300)
    return f[m][np.argmax(pw[m])], pw[m].max() / np.median(pw[(f > 250) & (f < 480)])


if __name__ == "__main__":
    tot = {}
    for p in sys.argv[1:]:
        o = run(p)
        for kk, v in o.items(): tot.setdefault(kk, []).extend(v)
        print(f"{p}: rhythm at %.0f Hz, %.0f times the high-frequency floor" % rhythm(p))
    f = lambda v: f"{np.nanmean(v):.3f} (n={len(v)})"
    print("synchrony chi^2 (2 ms bins):        ", f(tot["chi"]), " jittered ±5 ms:", f(tot["chi_j"]), " independent: 1/50 = 0.02")
    print("pair coincidences within 2 ms / 20 ms:", f(tot["cc"]), " jittered:", f(tot["cc_j"]), " (flat would be 0.10)")
    print("onset order, same cluster, visit vs visit (Spearman):", f(tot["rho"]))
    print("onset order vs cell's rate in that visit (Spearman): ", f(tot["rho_rate"]))
