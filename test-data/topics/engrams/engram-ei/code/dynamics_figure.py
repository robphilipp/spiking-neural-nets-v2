"""Large-scale dynamics of a recorded run: activity, synchrony, and learning against unlearning, in one figure.

    python dynamics_figure.py RECORD_DIR OUT.png [A=0-79 B=80-159 ...] [--snapshots 0,20,40] [--bin 0.25]

RECORD_DIR is a recording with spikes and, for the learning panels, weight changes (`spikes run --record`, without
`--no-weights`). The named ranges are assemblies of exc cells; the others are "rest". The figure has five rows:

1. Activity: every exc cell's rate in 50 ms bins, the cells sorted by assembly and pooled in groups of 10, then the inh
   cells, as a heatmap. Large-scale events (assembly bursts, network-wide waves) show as bright bands.
2. Synchrony: the exc and inh population rates in 5 ms bins, and Golomb's chi for the exc cells in sliding 1 s windows
   (right axis): about 0.05 for an asynchronous network, toward 1 when the cells fire together.
3. Turnover: in each --bin, the potentiation (every positive weight change, summed, up) and the depression (down),
   per synapse per second, by class of E->E synapse: within an assembly, between assemblies, between an assembly and
   the rest, and among the rest.
4. Learning against unlearning: each class's mean weight through the run (its starting mean plus the cumulative net
   change per synapse), with inhibitory synapses onto exc cells (iSTDP) on the right axis. Rising means net learning.
5. Weight structure: the mean E->E weight from each group to each other, at each --snapshots time (s), as small
   matrices.
"""
import sys

import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.gridspec import GridSpec

INK, MUTED = "#222222", "#666666"
CLASS_COL = {"within": "#257de0", "between": "#f47230", "asm↔rest": "#00b894", "rest": "#9a9a9a",
             "I→E": "#8e44ad"}


def read_file(path):
    with pa.memory_map(path) as src:
        return ipc.open_file(src).read_all().to_pydict()


def chi_windows(t, cells, n, t_end, win=1.0, step=0.25, dt=0.005):
    """Golomb's chi for n cells in sliding windows: var(population mean) / mean(var of each cell's trace)."""
    centers, chis = [], []
    for t0 in np.arange(0, t_end - win + 1e-9, step):
        m = (t >= t0) & (t < t0 + win)
        nb = int(round(win / dt))
        b = np.minimum(((t[m] - t0) / dt).astype(int), nb - 1)
        counts = np.zeros((n, nb))
        np.add.at(counts, (cells[m], b), 1)
        # Each cell's trace: counts smoothed with a 10 ms box, as in baseline_stats.py's chi.
        k = np.ones(2) / 2
        tr = np.apply_along_axis(lambda r: np.convolve(r, k, "same"), 1, counts)
        pop = tr.mean(0)
        denom = tr.var(1).mean()
        centers.append(t0 + win / 2)
        chis.append(np.sqrt(pop.var() / denom) if denom > 0 else np.nan)
    return np.array(centers), np.array(chis)


def main():
    args = sys.argv[1:]
    run, out = args[0], args[1]
    opts = {"--snapshots": "0", "--bin": "0.25"}
    ranges = {}
    i = 2
    while i < len(args):
        if args[i] in opts:
            opts[args[i]] = args[i + 1]; i += 2
        else:
            name, span = args[i].split("="); lo, hi = map(int, span.split("-")); ranges[name] = (lo, hi); i += 1
    snaps = [float(x) for x in opts["--snapshots"].split(",")]
    bin_s = float(opts["--bin"])

    neurons = read_file(f"{run}/neurons.arrow")
    ids = np.array(neurons["neuron"], dtype=np.int64)
    names = neurons["name"]
    top = ids.max() + 1
    # Group of each neuron: an assembly index, len(ranges) for the rest of exc, -1 for inh.
    gnames = list(ranges) + ["rest"]
    group = np.full(top, -2, dtype=np.int64)
    exc_index = np.full(top, -1, dtype=np.int64)
    for nid, name in zip(ids, names):
        if name.startswith("exc-"):
            k = int(name[4:])
            exc_index[nid] = k
            group[nid] = next((j for j, (lo, hi) in enumerate(ranges.values()) if lo <= k <= hi), len(ranges))
        elif name.startswith("inh"):
            group[nid] = -1
    n_exc = int((exc_index >= 0).sum())
    inh_ids = ids[group[ids] == -1]

    sp = ipc.open_stream(pa.memory_map(f"{run}/spikes.arrows")).read_all()
    st = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
    sw = np.asarray(sp.column("neuron"), dtype=np.int64)
    t_end = float(np.ceil(st.max()))

    fig = plt.figure(figsize=(12, 13.5))
    gs = GridSpec(5, len(snaps), figure=fig, height_ratios=[2.2, 1.2, 1.4, 1.4, 1.4], hspace=0.5, wspace=0.35)

    # 1. Activity heatmap: exc sorted by assembly (assemblies first, in order), pooled in groups of 10; then inh.
    ax = fig.add_subplot(gs[0, :])
    order = sorted(range(n_exc), key=lambda k: (next((j for j, (lo, hi) in enumerate(ranges.values()) if lo <= k <= hi),
                                                      len(ranges)), k))
    row_of_exc = np.empty(n_exc, dtype=np.int64)
    row_of_exc[order] = np.arange(n_exc) // 10
    n_rows_e = (n_exc + 9) // 10
    inh_row = {nid: n_rows_e + j // 10 for j, nid in enumerate(sorted(inh_ids))}
    row = np.full(top, -1, dtype=np.int64)
    row[exc_index >= 0] = row_of_exc[exc_index[exc_index >= 0]]
    for nid, r in inh_row.items():
        row[nid] = r
    n_rows = n_rows_e + (len(inh_ids) + 9) // 10
    hb = 0.05
    nb = int(round(t_end / hb))
    heat = np.zeros((n_rows, nb))
    m = row[sw] >= 0
    np.add.at(heat, (row[sw[m]], np.minimum((st[m] / hb).astype(int), nb - 1)), 1)
    heat /= 10 * hb
    im = ax.imshow(heat, aspect="auto", origin="upper", extent=(0, t_end, n_rows, 0), cmap="magma",
                   vmin=0, vmax=np.percentile(heat, 99.5))
    pos = 0
    for name, (lo, hi) in ranges.items():
        size = hi - lo + 1
        ax.text(-0.005 * t_end, pos + size / 20, name, ha="right", va="center", fontsize=8, color=INK)
        pos += size / 10
        ax.axhline(pos, color="white", lw=0.4, alpha=0.6)
    ax.axhline(n_rows_e, color="white", lw=0.8)
    ax.text(-0.005 * t_end, (n_rows_e + n_rows) / 2, "inh", ha="right", va="center", fontsize=8, color=INK)
    ax.set_yticks([])
    ax.set_title("Activity: rate per group of 10 cells (exc sorted by assembly, then inh)", fontsize=10,
                 loc="left", fontweight="bold")
    fig.colorbar(im, ax=ax, pad=0.01, fraction=0.02).set_label("Hz", fontsize=8)

    # 2. Synchrony.
    ax2 = fig.add_subplot(gs[1, :], sharex=ax)
    db = 0.005
    edges = np.arange(0, t_end + db, db)
    e_mask = exc_index[sw] >= 0
    i_mask = group[sw] == -1
    ax2.plot(edges[:-1], np.histogram(st[e_mask], edges)[0] / (n_exc * db), color="#257de0", lw=0.4,
             label="exc rate")
    ax2.plot(edges[:-1], np.histogram(st[i_mask], edges)[0] / (len(inh_ids) * db), color="#e0457b", lw=0.4,
             alpha=0.7, label="inh rate")
    ax2.set_ylabel("population rate (Hz)", fontsize=8)
    ax2.set_ylim(0, None)
    # chi on a random sample of 300 exc cells (speed).
    rng = np.random.default_rng(0)
    sample = rng.choice(np.where(exc_index >= 0)[0], size=min(300, n_exc), replace=False)
    local = np.full(top, -1, dtype=np.int64); local[sample] = np.arange(len(sample))
    ms = local[sw] >= 0
    c, chi = chi_windows(st[ms], local[sw[ms]], len(sample), t_end)
    ax2b = ax2.twinx()
    ax2b.plot(c, chi, color=INK, lw=1.5, label="χ (exc, 1 s windows)")
    ax2b.set_ylabel("synchrony χ", fontsize=8)
    ax2b.set_ylim(0, max(0.3, np.nanmax(chi) * 1.1))
    h1, l1 = ax2.get_legend_handles_labels(); h2, l2 = ax2b.get_legend_handles_labels()
    ax2.legend(h1 + h2, l1 + l2, fontsize=7.5, frameon=False, loc="upper right", ncol=3)
    ax2.set_title("Synchrony: population rates (5 ms bins) and Golomb's χ", fontsize=10, loc="left",
                  fontweight="bold")

    # 3. Learning against unlearning, from the weight changes, read in batches.
    ax3 = fig.add_subplot(gs[2, :], sharex=ax)
    classes = ["within", "between", "asm↔rest", "rest", "I→E"]
    nbin = int(np.ceil(t_end / bin_s))

    def classify(gp, gq):
        """Class of each synapse from its pre and post groups (index into `classes`; -1 for none)."""
        cls = np.full(len(gp), -1)
        exc_pair = (gp >= 0) & (gq >= 0)
        asm_p, asm_q = gp < len(ranges), gq < len(ranges)
        cls[exc_pair & asm_p & asm_q & (gp == gq)] = 0
        cls[exc_pair & asm_p & asm_q & (gp != gq)] = 1
        cls[exc_pair & (asm_p ^ asm_q)] = 2
        cls[exc_pair & ~asm_p & ~asm_q] = 3
        cls[(gp == -1) & (gq >= 0)] = 4
        return cls
    pot = np.zeros((len(classes), nbin)); dep = np.zeros((len(classes), nbin))
    n_g = len(gnames)
    # Mean E->E weight between groups at the snapshots: start from synapses.arrow and apply changes up to each time.
    syn = read_file(f"{run}/synapses.arrow")
    s_post = np.asarray(syn["post"], dtype=np.int64); s_pre = np.asarray(syn["pre"], dtype=np.int64)
    s_w = np.asarray(syn["weight"], dtype=np.float64)
    ee = (group[s_post] >= 0) & (group[s_pre] >= 0)
    s_syn = np.asarray(syn["synapse"], dtype=np.int64)
    s_cls = classify(group[s_pre], group[s_post])
    n_cls = np.array([(s_cls == j).sum() for j in range(len(classes))])
    w0_cls = np.array([s_w[s_cls == j].mean() if n_cls[j] else np.nan for j in range(len(classes))])
    snap_mats = []
    snaps_left = sorted(snaps)
    # The current weight of every E->E synapse, by its row in synapses.arrow.
    w_now = s_w[ee].copy()
    gpost = group[s_post[ee]]; gpre = group[s_pre[ee]]

    def take_snapshot():
        tot = np.zeros((n_g, n_g)); cnt = np.zeros((n_g, n_g))
        np.add.at(tot, (gpre, gpost), w_now); np.add.at(cnt, (gpre, gpost), 1)
        return tot / np.maximum(cnt, 1)

    while snaps_left and snaps_left[0] <= 0:
        snap_mats.append(take_snapshot()); snaps_left.pop(0)
    # synapse row lookup: a dense array post*maxsyn+synapse
    maxsyn = int(s_syn.max()) + 1
    row_of = np.full(top * maxsyn, -1, dtype=np.int64)
    row_of[s_post[ee] * maxsyn + s_syn[ee]] = np.arange(ee.sum())
    try:
        reader = ipc.open_stream(pa.memory_map(f"{run}/weights.arrows"))
        batches = iter(reader)
    except (FileNotFoundError, pa.ArrowInvalid):
        batches = iter(())
    have_weights = False
    for b in batches:
        t = np.asarray(b.column("t_ns"), dtype=np.float64) / 1e9
        post = np.asarray(b.column("post"), dtype=np.int64); pre = np.asarray(b.column("pre"), dtype=np.int64)
        synid = np.asarray(b.column("synapse"), dtype=np.int64)
        d = np.asarray(b.column("after"), dtype=np.float64) - np.asarray(b.column("before"), dtype=np.float64)
        if len(t) == 0:
            continue
        have_weights = True
        cls = classify(group[pre], group[post])
        bi = np.minimum((t / bin_s).astype(int), nbin - 1)
        ok = cls >= 0
        np.add.at(pot, (cls[ok & (d > 0)], bi[ok & (d > 0)]), d[ok & (d > 0)])
        np.add.at(dep, (cls[ok & (d < 0)], bi[ok & (d < 0)]), d[ok & (d < 0)])
        # snapshots: apply E->E changes in time order up to each snapshot time
        rows = row_of[post * maxsyn + synid]
        after = np.asarray(b.column("after"), dtype=np.float64)
        while snaps_left and t[-1] >= snaps_left[0]:
            cut = np.searchsorted(t, snaps_left[0])
            r = rows[:cut]; good = r >= 0
            w_now[r[good]] = after[:cut][good]
            rows, after, t = rows[cut:], after[cut:], t[cut:]
            snap_mats.append(take_snapshot()); snaps_left.pop(0)
        good = rows >= 0
        w_now[rows[good]] = after[good]
    while snaps_left:
        snap_mats.append(take_snapshot()); snaps_left.pop(0)

    x = (np.arange(nbin) + 0.5) * bin_s
    ax4 = fig.add_subplot(gs[3, :], sharex=ax)
    if have_weights:
        # 3a. Turnover: potentiation (up) and depression (down) per synapse per second, by class.
        rate = lambda v, j: v[j] / (n_cls[j] * bin_s) if n_cls[j] else v[j] * np.nan
        for j, c in enumerate(classes[:4]):
            col = CLASS_COL[c]
            ax3.plot(x, rate(pot, j), color=col, lw=1, drawstyle="steps-mid", label=f"{c} ({n_cls[j]} synapses)")
            ax3.plot(x, rate(dep, j), color=col, lw=1, drawstyle="steps-mid")
            ax3.fill_between(x, rate(dep, j), rate(pot, j), color=col, alpha=0.12, lw=0, step="mid")
        ax3.axhline(0, color=MUTED, lw=0.8)
        ax3.set_ylabel("mV per synapse per s", fontsize=8)
        ax3.legend(fontsize=7.5, frameon=False, loc="lower right", bbox_to_anchor=(1, 1.0), ncol=4)
        # 3b. Net: each class's mean weight over time (start + cumulative net change / synapses).
        ax4b = ax4.twinx()
        for j, c in enumerate(classes):
            if not n_cls[j]:
                continue
            a = ax4b if c == "I→E" else ax4
            mean_w = w0_cls[j] + np.cumsum(pot[j] + dep[j]) / n_cls[j]
            a.plot(np.arange(1, nbin + 1) * bin_s, mean_w, color=CLASS_COL[c], lw=1.6,
                   ls="--" if c == "I→E" else "-", label=c + (" (right)" if c == "I→E" else ""))
        ax4.set_ylabel("mean E→E weight (mV)", fontsize=8)
        ax4.set_yscale("log")
        ax4b.set_ylabel("mean I→E weight (mV)", fontsize=8, color=CLASS_COL["I→E"])
        h1, l1 = ax4.get_legend_handles_labels(); h2, l2 = ax4b.get_legend_handles_labels()
        ax4.legend(h1 + h2, l1 + l2, fontsize=7.5, frameon=False, loc="center right", ncol=1)
    else:
        ax3.text(0.5, 0.5, "no weight changes recorded", transform=ax3.transAxes, ha="center", color=MUTED)
    ax3.set_title("Turnover: potentiation (up) and depression (down) per synapse, by class", fontsize=10,
                  loc="left", fontweight="bold")
    ax4.set_title("Learning against unlearning: each class's mean weight (rising = net learning)", fontsize=10,
                  loc="left", fontweight="bold")
    ax4.set_xlabel("time (s)")

    # 4. Weight structure at the snapshots.
    vmax = max(m.max() for m in snap_mats)
    for j, (tt, mtx) in enumerate(zip(sorted(snaps), snap_mats)):
        a = fig.add_subplot(gs[4, j])
        im4 = a.imshow(mtx.T, cmap="viridis", vmin=0, vmax=vmax)
        a.set_xticks(range(n_g), gnames, fontsize=7); a.set_yticks(range(n_g), gnames, fontsize=7)
        a.set_xlabel("from", fontsize=7); a.set_ylabel("to", fontsize=7)
        a.set_title(f"mean E→E weight, {tt:g} s", fontsize=8.5)
        for (p, q), v in np.ndenumerate(mtx.T):
            a.text(q, p, f"{v:.2f}", ha="center", va="center", fontsize=6.5,
                   color="white" if v < vmax * 0.6 else "black")
    fig.savefig(out, dpi=130, bbox_inches="tight")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
