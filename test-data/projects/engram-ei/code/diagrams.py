"""Draws the figures in docs/img/ (needs matplotlib, numpy and pyarrow), in the style of the other engram projects.

    code/run.sh encode-and-recall.inputs.toml REC KEEP_WEIGHTS=1 ...   # (with KEEP_WEIGHTS=1 for the weight trace)
    code/run.sh control.inputs.toml CTL
    python3 diagrams.py REC CTL [--three TA TA0] [--out OUT_DIR]     # writes ../docs/img/*.png

REC is a recording of encode-and-recall.inputs.toml with weights (seed 1 in the notes) and CTL one of
control.inputs.toml (the same, but learning never on). TA and TA0 (optional) are recordings of
three-assemblies.inputs.toml, TA with weights, TA0 of the same network without istdp (I->E fixed at 6 mV). The figures:

- network-overview.png: the network, with its neurons where they are (from REC), the inputs, and the gate
- phases.png: encode-and-recall's phases, with its real raster, the gate and the assembly's learned weight
- recall-raster.png: what recall looks like in a raster: one cue kick, learned network against the control
- recall-3d.png: the same kick as the app's 3D view shows it: the neurons that fire in 25 ms
- istdp-rule.png: the istdp rule: its timing window and its drift against the receiver's rate (no recording needed)
- istdp-in-action.png (with --three): the rates of three assemblies with and without istdp, and the inhibition onto them
"""
import os, sys, textwrap
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import pyarrow as pa
import pyarrow.ipc as ipc
from matplotlib.patches import Circle, FancyArrowPatch, FancyBboxPatch, Rectangle

HERE = os.path.dirname(os.path.abspath(__file__))
ARGS = sys.argv[1:]
THREE = None
if "--three" in ARGS:
    i = ARGS.index("--three"); THREE = (ARGS[i + 1], ARGS[i + 2]); del ARGS[i:i + 3]
IMG = os.path.join(HERE, "..", "docs", "img")
if "--out" in ARGS:
    i = ARGS.index("--out"); IMG = ARGS[i + 1]; del ARGS[i:i + 2]
REC, CTL = ARGS[0], ARGS[1]

# The engram projects' colours (blue background, green engram, red inhibition, purple stimulus, gold gate).
PIX = "#4C78A8"; ENGON = "#2E8B3D"; ENGLT = "#A9CFA5"; INH = "#E45756"; INHLT = "#F4C1BE"; TEACH = "#B279A2"
CUE = "#F58518"; GREY = "#BBBBBB"; INK = "#222222"; MOD = "#C99A06"; MODFILL = "#FBF3DC"; EXCFILL = "#F1F7F0"
# The app's 3D view colours (Network3D.tsx): excitatory, inhibitory, and a spike's flash.
APP_EXC = "#8fb3cf"; APP_INH = "#d3a6c3"; APP_FLASH = "#ff8c00"

A = range(0, 80)            # assembly A: exc-0 ... exc-79
ENCODE_END, CUE_FROM, END = 20.0, 25.0, 50.0
BLOCKS = [("10%", 8), ("20%", 16), ("40%", 32), ("60%", 48), ("80%", 64)]   # 5 s each from 25 s; cells exc-0 ... k-1


def arrow(ax, p, q, color, lw=1.5, style="-|>", rad=0.0, ls="-", alpha=1, ms=12, z=2):
    ax.add_patch(FancyArrowPatch(p, q, arrowstyle=style, mutation_scale=ms, color=color, lw=lw, connectionstyle=f"arc3,rad={rad}",
                                 linestyle=ls, alpha=alpha, zorder=z, shrinkA=0, shrinkB=0))


def numbered(ax, x, y, n, color, r=1.7):
    ax.add_patch(Circle((x, y), r, fc=color, ec="white", lw=1, zorder=8))
    ax.text(x, y, str(n), ha="center", va="center", color="white", fontsize=9, fontweight="bold", zorder=9)


def box(ax, x, y, w, h, c, n, title, body, wrap, fs=7.4):
    ax.add_patch(FancyBboxPatch((x, y), w, h, boxstyle="round,pad=0.4,rounding_size=1", fc="white", ec=c, lw=1.3, zorder=1))
    numbered(ax, x + 2.4, y + h - 2.4, n, c)
    ax.text(x + 5.3, y + h - 2.4, title, ha="left", va="center", fontsize=8.6, fontweight="bold", color=c)
    ax.text(x + 1.4, y + h - 5.2, "\n".join(textwrap.wrap(body, wrap)), ha="left", va="top", fontsize=fs, color=INK)


def rbox(ax, x, y, w, h, ec, fc="none", lw=1.5, ls="-", z=1):
    ax.add_patch(FancyBboxPatch((x, y), w, h, boxstyle="round,pad=0.5,rounding_size=1.5", fc=fc, ec=ec, lw=lw, ls=ls, zorder=z))


def save(fig, name):
    os.makedirs(IMG, exist_ok=True)
    fig.savefig(os.path.join(IMG, name), dpi=140, bbox_inches="tight", facecolor="white")
    plt.close(fig)
    print("wrote", os.path.join(IMG, name))


def read(path, stream):
    with pa.memory_map(path) as src:
        return (ipc.open_stream(src) if stream else ipc.open_file(src)).read_all()


class Run:
    """A recording's neurons (names, positions) and spikes."""

    def __init__(self, path):
        nt = read(f"{path}/neurons.arrow", False).to_pydict()
        self.ids = nt["neuron"]
        self.name = dict(zip(nt["neuron"], nt["name"]))
        self.pos = {i: (x, y, z) for i, x, y, z in zip(nt["neuron"], nt["x"], nt["y"], nt["z"])}
        self.exc = {int(n.split("-")[1]): i for i, n in self.name.items() if n.startswith("exc-")}
        self.inh = {int(n.split("-")[1]): i for i, n in self.name.items() if n.startswith("inh-")}
        sp = read(f"{path}/spikes.arrows", True)
        t = np.asarray(sp.column("t_ns"), dtype=np.float64) / 1e9
        w = np.asarray(sp.column("neuron"), dtype=np.uint64)
        o = np.argsort(t)
        self.t, self.who = t[o], w[o]

    def spikes(self, ids, t0, t1):
        """(time, row) of the spikes of the neurons `ids` (row = their order) in [t0, t1)."""
        i0, i1 = np.searchsorted(self.t, [t0, t1])
        row = {int(n): r for r, n in enumerate(ids)}
        pts = [(t, row[int(w)]) for t, w in zip(self.t[i0:i1], self.who[i0:i1]) if int(w) in row]
        return np.array(pts).reshape(-1, 2)

    def fired(self, t0, t1):
        i0, i1 = np.searchsorted(self.t, [t0, t1])
        return set(int(w) for w in self.who[i0:i1])


def assembly_weights(path, run, times):
    """The mean A->A weight at each time in `times` (from synapses.arrow and weights.arrows)."""
    syn = read(f"{path}/synapses.arrow", False).to_pydict()
    a_ids = {run.exc[i] for i in A}
    keep = [(int(po), int(s), w) for po, s, pr, w in zip(syn["post"], syn["synapse"], syn["pre"], syn["weight"])
            if int(po) in a_ids and int(pr) in a_ids and pr != po]
    key = {po * (1 << 20) + s: k for k, (po, s, _) in enumerate(keep)}
    w0 = np.array([w for _, _, w in keep])
    keys = np.array(sorted(key), dtype=np.uint64)
    ts, ks, ws = [], [], []
    with pa.memory_map(f"{path}/weights.arrows") as src:
        for b in ipc.open_stream(src):
            k = np.asarray(b.column("post"), dtype=np.uint64) * np.uint64(1 << 20) + np.asarray(b.column("synapse"), dtype=np.uint64)
            m = np.isin(k, keys)
            if m.any():
                ts.append(np.asarray(b.column("t_ns"), dtype=np.float64)[m] / 1e9)
                ks.append(k[m]); ws.append(np.asarray(b.column("after"), dtype=np.float64)[m])
    t, k, w = np.concatenate(ts), np.concatenate(ks), np.concatenate(ws)
    o = np.argsort(t, kind="stable"); t, k, w = t[o], k[o], w[o]
    idx = np.array([key[int(x)] for x in k])
    cur, out, j = w0.copy(), [], 0
    for T in times:
        while j < len(t) and t[j] <= T:
            cur[idx[j]] = w[j]; j += 1
        out.append(cur.mean())
    return np.array(out)


# ---------- 1. the network ----------
def overview(run):
    fig, ax = plt.subplots(figsize=(15, 11.6)); ax.set_xlim(0, 165); ax.set_ylim(-16, 110); ax.axis("off"); ax.set_aspect("equal")
    ax.text(82, 107, "The network: engrams as cell assemblies in a balanced, randomly wired E-I network", ha="center",
            fontsize=15, fontweight="bold", color=INK)
    # excitatory population, seen from above (x-y), each cell where it is
    ex0, ey0, es = 40, 19, 54 / 500
    rbox(ax, ex0 - 2, ey0 - 2, 58, 58, ENGON, EXCFILL, z=0)
    for i, nid in run.exc.items():
        x, y, _ = run.pos[nid]
        a = i in A
        ax.add_patch(Circle((ex0 + x * es, ey0 + y * es), 0.62 if a else 0.42, fc=ENGON if a else ENGLT, ec="none", zorder=4 if a else 3))
    ax.text(ex0 + 27, 90, "1,000 excitatory neurons (E)", ha="center", fontsize=12, fontweight="bold", color=ENGON)
    ax.text(ex0 + 27, 87.6, "random in a 500 µm cube (seen from above); threshold 10 mV, τ 20 ms, rest −10 mV", ha="center", fontsize=7.8, color=INK)
    ax.text(ex0 + 27, ey0 - 3.6, "dark: assembly A (exc-0 … exc-79) after encoding. Its cells are scattered:\nan assembly is a set of cells bound by strong synapses, not a place",
            ha="center", va="top", fontsize=7.8, color=INK)
    # E->E: the recurrent loop
    arrow(ax, (ex0 + 42, ey0 + 56.6), (ex0 + 14, ey0 + 56.6), ENGON, lw=2.2, rad=0.45, ms=13)
    numbered(ax, ex0 + 24.5, ey0 + 63.3, 2, ENGON)
    ax.text(ex0 + 27.5, ey0 + 63.3, "E→E (learns)", ha="left", va="center", fontsize=8.5, fontweight="bold", color=ENGON)
    # inhibitory population
    ix0, iy0, is_ = 120, 27, 28 / 500
    rbox(ax, ix0 - 2, iy0 - 2, 32, 32, INH, "#FCEDEC", z=0)
    for _, nid in run.inh.items():
        x, y, _ = run.pos[nid]
        ax.add_patch(Circle((ix0 + x * is_, iy0 + y * is_), 0.42, fc=INH, ec="none", alpha=0.85, zorder=3))
    ax.text(ix0 + 14, iy0 + 37, "250 inhibitory (I)", ha="center", fontsize=11, fontweight="bold", color=INH)
    ax.text(ix0 + 14, iy0 + 34.6, "same cube; τ 10 ms, fast-spiking", ha="center", fontsize=7.8, color=INK)
    arrow(ax, (ix0 + 7, iy0 - 2.4), (ix0 + 21, iy0 - 2.4), INH, lw=1.6, rad=0.9, style="-[", ms=7, ls="--")
    numbered(ax, ix0 + 14, iy0 - 10.5, 3, INH)
    ax.text(ix0 + 17, iy0 - 10.5, "I→I", ha="left", va="center", fontsize=8.5, fontweight="bold", color=INH)
    # E <-> I
    arrow(ax, (ex0 + 56.6, 52), (ix0 - 2.6, 52), ENGON, lw=2, ms=12)
    ax.text((ex0 + 56.6 + ix0 - 2.6) / 2, 53.6, "E→I", ha="center", fontsize=8.5, fontweight="bold", color=ENGON)
    numbered(ax, (ex0 + 56.6 + ix0 - 2.6) / 2, 57.6, 3, ENGON)
    arrow(ax, (ix0 - 2.6, 33), (ex0 + 56.6, 33), INH, lw=2, style="-[", ms=8, ls="--")
    ax.text((ex0 + 56.6 + ix0 - 2.6) / 2, 34.6, "I→E (learns: istdp)", ha="center", fontsize=8.5, fontweight="bold", color=INH)
    numbered(ax, (ex0 + 56.6 + ix0 - 2.6) / 2, 38.6, 4, INH)
    # inputs
    rbox(ax, 2, 67, 27, 10, TEACH, "white")
    ax.text(15.5, 75, "Stimulus (encoding)", ha="center", fontsize=9, fontweight="bold", color=TEACH)
    ax.text(15.5, 72.6, "one assembly's cells:\n+400 Hz × 2.5 mV, 1 s on, 1 s off", ha="center", va="top", fontsize=7.4, color=INK)
    arrow(ax, (29.6, 72), (ex0 - 2.6, 72), TEACH, lw=2.2, ms=13)
    rbox(ax, 2, 50, 27, 11, CUE, "white")
    ax.text(15.5, 59, "Recall cue", ha="center", fontsize=9, fontweight="bold", color=CUE)
    ax.text(15.5, 56.6, "10–80% of an assembly: a 20 ms\nkick (500 Hz × 4 mV) every 500 ms", ha="center", va="top", fontsize=7.4, color=INK)
    arrow(ax, (29.6, 55.5), (ex0 - 2.6, 55.5), CUE, lw=2.2, ms=13)
    numbered(ax, 33.5, 63.8, 6, TEACH)
    rbox(ax, 2, 25, 27, 12, PIX, "white")
    ax.text(15.5, 34.6, "Background", ha="center", fontsize=9, fontweight="bold", color=PIX)
    ax.text(15.5, 32.2, "every E and I cell, independent\nPoisson input, 200 Hz × 2.5 mV", ha="center", va="top", fontsize=7.4, color=INK)
    arrow(ax, (29.6, 31), (ex0 - 2.6, 31), PIX, lw=2, ms=12)
    arrow(ax, (ix0 + 30, iy0 - 9), (ix0 + 26, iy0 - 2.6), PIX, lw=1.6, ms=10)
    ax.text(ix0 + 30.5, iy0 - 9.5, "background", ha="left", va="top", fontsize=7.6, color=PIX, fontweight="bold")
    numbered(ax, 33.5, 27, 1, PIX)
    # gate
    gx, gy = 70, 99
    ax.add_patch(Circle((gx, gy), 2.8, fc=MOD, ec="white", lw=1.2, zorder=6)); ax.text(gx, gy, "gate", ha="center", va="center", color="white", fontsize=7.5, fontweight="bold", zorder=7)
    ax.text(gx + 4, gy + 1, "fires (about 100 Hz) whenever no memory is being encoded:\nits \"consolidate\" switches E→E learning off",
            ha="left", va="center", fontsize=8, color=MOD, fontweight="bold")
    arrow(ax, (gx - 2.4, gy - 1.6), (ex0 + 3, ey0 + 58.6), MOD, lw=2, ls=(0, (4, 2.5)), ms=12, rad=0.25)
    numbered(ax, 50, 96, 5, MOD)
    # explanations
    W = 26.2
    items = [(PIX, 1, "Background (fixed)", "Independent Poisson input to every cell keeps the network in an asynchronous irregular state: E 4.5 Hz, CV 0.9, low synchrony."),
             (ENGON, 2, "E→E (learns)", "p = 0.1, 0.2 mV at first. stdp_hard: +0.02 within 20 ms, −0.012 within 40 ms, so a synapse grows only when its target fires above ~12 Hz. Capped at 1.8 mV."),
             (ENGON, 3, "E→I, I→I (fixed)", "E→I 0.5 mV, I→I −6 mV, p = 0.1. Inhibition tracks excitation: a burst in an assembly recruits the I cells, which end it."),
             (INH, 4, "I→E (learns, always)", "−6 mV at first, 0–30 mV. istdp (Vogels 2011) holds each E cell near 5 Hz: more inhibition onto cells that fire too much, so assemblies stay apart."),
             (MOD, 5, "Learning gate", "\"consolidate\" scales E→E STDP by max(0, 1 − c). The input files fire the gate except while a stimulus is on, so E→E learns only during encoding."),
             (TEACH, 6, "Stimulus and cue", "Encoding drives a group of E cells hard enough to fire them together at ~65 Hz. A cue later kicks part of the group; learned synapses fire the rest.")]
    for k, (c, n, t, d) in enumerate(items):
        box(ax, 1.5 + k * (W + 1.3), -13.5, W, 23, c, n, t, d, 27, fs=7.2)
    save(fig, "network-overview.png")


# ---------- 2. the phases of encode-and-recall ----------
def phases(run, path):
    fig, axs = plt.subplots(4, 1, figsize=(14, 9.6), sharex=True, gridspec_kw={"height_ratios": [1.5, 4.2, 1.4, 1.6], "hspace": 0.08})
    # inputs and phases
    ax = axs[0]; ax.set_ylim(0, 3.7); ax.set_yticks([0.5, 1.5, 2.5], ["cue", "gate", "stimulus\nto A"]); ax.tick_params(axis="y", length=0, labelsize=8)
    for t0 in np.arange(0, ENCODE_END, 2.0):
        ax.add_patch(Rectangle((t0, 2.15), 1.0, 0.7, fc=TEACH, ec="none"))
        ax.add_patch(Rectangle((t0 + 1.0, 1.15), 1.0, 0.7, fc=MOD, ec="none"))
    ax.add_patch(Rectangle((ENCODE_END, 1.15), END - ENCODE_END, 0.7, fc=MOD, ec="none"))
    for k, (lab, n) in enumerate(BLOCKS):
        t0 = CUE_FROM + 5 * k
        for tk in np.arange(t0, t0 + 5, 0.5):
            ax.add_patch(Rectangle((tk, 0.1), 0.06, 0.55 * n / 64, fc=CUE, ec="none"))
        ax.text(t0 + 2.5, 0.68, lab, ha="center", va="bottom", fontsize=7, color=CUE)
    for x in (ENCODE_END, CUE_FROM):
        for a in axs:
            a.axvline(x, color="#999999", lw=0.8, ls=":")
    ax.set_title("encode-and-recall.inputs.toml, seed 1: 1 encoding, 2 idle, 3 recall", fontsize=11, fontweight="bold", color=INK, loc="left", pad=4)
    for x, lab in ((10, "1  Encoding A: learning on while the stimulus is on"), (22.5, "2  Idle"), (37.5, "3  Recall: cues to 10, 20, 40, 60 and 80% of A")):
        ax.text(x, 3.0, lab, ha="center", va="bottom", fontsize=9, fontweight="bold", color=INK)
    for s in ("top", "right"):
        ax.spines[s].set_visible(False)
    # raster: A (80), 120 other exc, 40 inh
    ax = axs[1]
    rows = [run.exc[i] for i in A] + [run.exc[i] for i in range(400, 520)] + [run.inh[i] for i in range(40)]
    pts = run.spikes(rows, 0, END)
    col = np.where(pts[:, 1] < 80, ENGON, np.where(pts[:, 1] < 200, "#888888", INH))
    ax.scatter(pts[:, 0], pts[:, 1], s=0.35, c=col, marker="|", linewidths=0.5)
    ax.set_ylim(240, -1); ax.set_yticks([40, 140, 220], ["assembly A\n(exc-0…79)", "120 other\nexc cells", "40 inh\ncells"]); ax.tick_params(axis="y", length=0, labelsize=8)
    # population rates
    ax = axs[2]
    bins = np.arange(0, END + 0.1, 0.1)
    for ids, c, lab in (([run.exc[i] for i in A], ENGON, "assembly A"), ([run.exc[i] for i in range(80, 1000)], "#888888", "other exc")):
        m = np.isin(run.who, np.array(ids, dtype=np.uint64))
        h, _ = np.histogram(run.t[m], bins)
        ax.plot(bins[:-1] + 0.05, h / len(ids) / 0.1, color=c, lw=0.8, label=lab)
    ax.set_ylabel("rate (Hz)", fontsize=8); ax.set_yscale("log"); ax.set_ylim(1, 200); ax.legend(fontsize=7.5, loc="upper right", frameon=False)
    # learned weight
    ax = axs[3]
    times = np.arange(0, END + 0.01, 0.25)
    ax.plot(times, assembly_weights(path, run, times), color=ENGON, lw=1.8)
    ax.axhline(0.2, color="#888888", lw=0.8, ls="--"); ax.text(49.5, 0.27, "start, and the rest of E→E", ha="right", fontsize=7.5, color="#666666")
    ax.axhline(1.8, color="#888888", lw=0.8, ls=":"); ax.text(49.5, 1.83, "cap 1.8 mV", ha="right", va="bottom", fontsize=7.5, color="#666666")
    ax.set_ylabel("mean A→A\nweight (mV)", fontsize=8); ax.set_ylim(0, 2.1); ax.set_xlabel("time (s)")
    ax.set_xlim(0, END)
    for a in axs[1:]:
        a.tick_params(labelsize=8)
        for s in ("top", "right"):
            a.spines[s].set_visible(False)
    save(fig, "phases.png")


# ---------- 3. recall in a raster ----------
def recall_raster(run, ctl):
    kick = 45.5       # an 80% cue: exc-0 ... exc-63 kicked from 45.5 s to 45.52 s
    kick40 = 35.5     # a 40% cue: exc-0 ... exc-31
    fig, axs = plt.subplots(2, 3, figsize=(14, 8.4), gridspec_kw={"width_ratios": [1, 1, 1.15], "height_ratios": [3, 1.3], "hspace": 0.32, "wspace": 0.25})
    rows_spec = [(range(0, 80), None), (range(400, 480), "#888888"), (range(0, 40), INH)]
    for c, (r, k, n_cued, title) in enumerate([(run, kick, 64, "learned: 80% cue"), (run, kick40, 32, "learned: 40% cue"), (ctl, kick, 64, "control (never learned): 80% cue")]):
        ax = axs[0, c]
        rows = [r.exc[i] for i in range(80)] + [r.exc[i] for i in range(400, 480)] + [r.inh[i] for i in range(40)]
        pts = r.spikes(rows, k - 0.1, k + 0.2)
        x = (pts[:, 0] - k) * 1000
        row = pts[:, 1]
        col = np.where(row < n_cued, CUE, np.where(row < 80, ENGON, np.where(row < 160, "#888888", INH)))
        ax.add_patch(Rectangle((0, -1), 20, 201, fc=CUE, alpha=0.08, ec="none"))
        ax.add_patch(Rectangle((0, -1), 25, 201, fc="none", ec=ENGON, lw=0.8, ls="--"))
        ax.scatter(x, row, s=9, c=col, marker="|", linewidths=1.0)
        ax.set_xlim(-100, 200); ax.set_ylim(200, -1)
        ax.set_yticks([n_cued / 2, (n_cued + 80) / 2, 120, 180], [f"cued\n(exc-0…{n_cued - 1})", "uncued A", "80 other\nexc", "40 inh"])
        ax.tick_params(labelsize=7.5)
        ax.axhline(n_cued - 0.5, color="#cccccc", lw=0.6); ax.axhline(79.5, color="#cccccc", lw=0.6); ax.axhline(159.5, color="#cccccc", lw=0.6)
        ax.set_title(title, fontsize=10, fontweight="bold", color=INK)
        ax.set_xlabel("ms from the kick", fontsize=8)
        ax.text(1, 199, "kick 20 ms", fontsize=7, color=CUE, va="bottom")
        # the block's average: uncued A and the rest, per 5 ms bin, minus the baseline before the kick
        ax = axs[1, c]
        t0 = 45.0 if n_cued == 64 else 35.0
        kicks = np.arange(t0, t0 + 5, 0.5)
        edges = np.arange(-100, 201, 5)
        for ids, colr, lab in (([r.exc[i] for i in range(n_cued, 80)], ENGON, "uncued A"), ([r.exc[i] for i in range(80, 1000)], "#888888", "other exc"),
                               ([r.inh[i] for i in range(250)], INH, "inh")):
            m = np.isin(r.who, np.array(ids, dtype=np.uint64))
            tt = r.t[m]
            h = np.zeros(len(edges) - 1)
            for kk in kicks:
                i0, i1 = np.searchsorted(tt, [kk - 0.1, kk + 0.2])
                h += np.histogram((tt[i0:i1] - kk) * 1000, edges)[0]
            ax.plot(edges[:-1] + 2.5, h / len(kicks) / len(ids) / 0.005, color=colr, lw=1.4, label=lab)
        ax.axvspan(0, 20, color=CUE, alpha=0.08)
        ax.set_xlim(-100, 200); ax.set_ylim(0, 60); ax.tick_params(labelsize=7.5)
        ax.set_ylabel("rate (Hz), mean\nof the block's 10 kicks", fontsize=7.5); ax.set_xlabel("ms from the kick", fontsize=8)
        if c == 0:
            ax.legend(fontsize=7.5, frameon=False, loc="upper right")
        for a in (axs[0, c], ax):
            for s in ("top", "right"):
                a.spines[s].set_visible(False)
    fig.suptitle("Recall in the raster: the kicked cells fire (orange); in the learned network the rest of A follows within 25 ms (green), then all is quiet",
                 fontsize=11, fontweight="bold", color=INK, y=0.98)
    save(fig, "recall-raster.png")


# ---------- 4. recall in the 3D view ----------
def recall_3d(run, ctl):
    kick = 45.5
    fig = plt.figure(figsize=(15, 5.6))
    panels = [(run, kick - 0.03, kick - 0.005, "learned, the 25 ms before a kick:\nbackground firing"),
              (run, kick, kick + 0.025, "learned, the 25 ms from an 80% kick:\nnearly all of A fires (kicked and recalled)"),
              (ctl, kick, kick + 0.025, "control, the 25 ms from an 80% kick:\nonly the kicked cells of A fire")]
    for k, (r, t0, t1, title) in enumerate(panels):
        ax = fig.add_subplot(1, 3, k + 1, projection="3d")
        lit = r.fired(t0, t1)
        for group, base, size in ((r.exc, APP_EXC, 5), (r.inh, APP_INH, 5)):
            xs = np.array([r.pos[n] for n in group.values()])
            on = np.array([n in lit for n in group.values()])
            ax.scatter(xs[~on, 0], xs[~on, 1], xs[~on, 2], s=size, c=base, alpha=0.55, depthshade=False, linewidths=0)
            ax.scatter(xs[on, 0], xs[on, 1], xs[on, 2], s=size * 4.5, c=APP_FLASH, alpha=1, depthshade=False, linewidths=0)
        a_lit = sum(1 for i in A if r.exc[i] in lit)
        o_lit = sum(1 for i, n in r.exc.items() if i not in A and n in lit)
        i_lit = sum(1 for n in r.inh.values() if n in lit)
        ax.set_title(title, fontsize=9.5, fontweight="bold", color=INK)
        ax.text2D(0.5, -0.02, f"lit: {a_lit} of A's 80, {o_lit} of the other 920 exc, {i_lit} of 250 inh", transform=ax.transAxes, ha="center", fontsize=8.5, color=INK)
        ax.set_xticks([]); ax.set_yticks([]); ax.set_zticks([])
        ax.view_init(elev=22, azim=-58)
        ax.set_box_aspect((1, 1, 1))
    fig.suptitle("Recall in the 3D view barely shows: an assembly is scattered through the cube, and 25 ms of background firing lights over 100 other cells anyway\n"
                 "(colours as in the app: blue E, pink I, orange = fired in the 25 ms of simulated time)", fontsize=11, fontweight="bold", color=INK)
    save(fig, "recall-3d.png")


# ---------- 5. the istdp rule ----------
ETA, TAU_MS, R0 = 0.02, 20.0, 5.0       # network.boo's istdp: rate 0.02, time 20 ms, target 5 Hz


def alpha(r0=R0, tau_ms=TAU_MS):
    x = r0 * tau_ms / 1000
    return 2 * x / (1 + x)


def istdp_rule():
    fig, axs = plt.subplots(1, 2, figsize=(14, 5.2), gridspec_kw={"wspace": 0.28})
    a = alpha()
    ax = axs[0]
    dt = np.linspace(-100, 100, 801)
    ax.plot(dt, np.exp(-np.abs(dt) / TAU_MS), color=INH, lw=2.2, label="near a receiver spike: + e^(−|Δt|/τ)")
    ax.axhline(-a, color=PIX, lw=2, ls="--", label=f"every inhibitory spike: − α = −{a:.3f}")
    ax.axhline(0, color="#999999", lw=0.8)
    ax.axvline(0, color="#999999", lw=0.8)
    ax.fill_between(dt, 0, np.exp(-np.abs(dt) / TAU_MS), color=INH, alpha=0.08)
    ax.set_xlabel("Δt = inhibitory spike − receiver spike (ms)"); ax.set_ylabel("weight change, in units of η")
    ax.set_title("The timing window: inhibition near a receiver spike, before or after, strengthens", fontsize=10, fontweight="bold", color=INK)
    ax.text(-95, 0.62, "inhibitory spike first:\nadded when the receiver fires", fontsize=8, color=INK)
    ax.text(35, 0.62, "receiver first:\nadded when the\ninhibitory spike arrives", fontsize=8, color=INK)
    ax.legend(fontsize=8, loc="upper left", bbox_to_anchor=(0, 0.42), frameon=False)
    ax.set_ylim(-0.35, 1.1)
    ax = axs[1]
    r = np.linspace(0, 75, 751)
    x = r * TAU_MS / 1000
    drift = 2 * x / (1 + x) - a
    ax.plot(r, drift, color=INH, lw=2.2)
    ax.axhline(0, color="#999999", lw=0.8)
    ax.fill_between(r, 0, drift, where=drift > 0, color=INH, alpha=0.1)
    ax.fill_between(r, 0, drift, where=drift < 0, color=PIX, alpha=0.12)
    ax.plot([R0], [0], "o", color=INK, ms=6)
    ax.annotate("target 5 Hz: no change", (R0, 0), (17, 0.06), fontsize=8.5, color=INK, arrowprops=dict(arrowstyle="-", color="#777777"))
    for lo, hi, lab, y in ((4.4, 4.6, "background\n4.5 Hz", 0.42), (13, 15, "an encoded assembly idling\nwithout istdp: 13–15 Hz", 0.6), (60, 75, "being encoded:\n60–75 Hz", 0.62)):
        ax.axvspan(lo, hi, color=ENGON, alpha=0.15)
        ax.text((lo + hi) / 2 + (1.5 if hi < 10 else 0), y, lab, fontsize=8, color=ENGON, ha="left" if hi < 10 else "center")
    ax.text(40, 0.18, "above the target: inhibition grows", fontsize=9, color=INH, fontweight="bold", ha="center")
    ax.text(8, -0.2, "below the target: inhibition shrinks", fontsize=8.5, color=PIX, fontweight="bold")
    ax.set_xlabel("receiver's firing rate (Hz)"); ax.set_ylabel("mean change per inhibitory spike, in units of η")
    ax.set_title("The drift: 2x/(1 + x) − α, with x = rate × τ, is zero at the target", fontsize=10, fontweight="bold", color=INK)
    ax.set_xlim(0, 75); ax.set_ylim(-0.3, 0.9)
    for ax in axs:
        ax.tick_params(labelsize=8)
        for sp in ("top", "right"):
            ax.spines[sp].set_visible(False)
    fig.suptitle(f"istdp in network.boo: η = {ETA}, τ = {TAU_MS:.0f} ms, target r₀ = {R0:.0f} Hz, so α = 2r₀τ/(1 + r₀τ) = {a:.3f}",
                 fontsize=11, fontweight="bold", color=INK, y=1.0)
    save(fig, "istdp-rule.png")


# ---------- 6. istdp at work: three assemblies ----------
GROUPS = [("A", range(0, 80), "#257de0"), ("B", range(80, 160), "#f47230"), ("C", range(140, 220), "#00a888"), ("rest", range(220, 1000), "#888888")]
TA_END = 95


def group_rates(run):
    edges = np.arange(0, TA_END + 0.5, 1.0)
    out = {}
    for g, cells, _ in GROUPS:
        m = np.isin(run.who, np.array([run.exc[i] for i in cells], dtype=np.uint64))
        out[g] = np.histogram(run.t[m], edges)[0] / len(cells)
    return edges[:-1] + 0.5, out


def inhibition_onto(path, run):
    """The mean I->E weight onto each group, at the end of every second."""
    syn = read(f"{path}/synapses.arrow", False).to_pydict()
    inh_ids = set(run.inh.values())
    group_of = {}
    for k, (g, cells, _) in enumerate(GROUPS):
        for i in cells:
            group_of.setdefault(run.exc[i], []).append(k)
    sel = [(int(po) * (1 << 20) + int(s), int(po), w) for po, s, pr, w in zip(syn["post"], syn["synapse"], syn["pre"], syn["weight"])
           if int(pr) in inh_ids and int(po) in group_of]
    sel.sort()
    keys = np.array([k for k, _, _ in sel], dtype=np.uint64)
    w0 = np.array([w for _, _, w in sel])
    member = np.zeros((len(GROUPS), len(sel)), dtype=bool)
    for j, (_, po, _) in enumerate(sel):
        member[group_of[po], j] = True
    parts = []
    with pa.memory_map(f"{path}/weights.arrows") as src:
        for b in ipc.open_stream(src):
            k = np.asarray(b.column("post"), dtype=np.uint64) * np.uint64(1 << 20) + np.asarray(b.column("synapse"), dtype=np.uint64)
            pos = np.searchsorted(keys, k)
            ok = (pos < len(keys)) & (keys[np.minimum(pos, len(keys) - 1)] == k)
            if not ok.any():
                continue
            t = np.asarray(b.column("t_ns"), dtype=np.float64)[ok] / 1e9
            pos, w = pos[ok], np.asarray(b.column("after"), dtype=np.float64)[ok]
            combo = pos.astype(np.int64) * 1000 + np.floor(t).astype(np.int64)
            o = np.lexsort((t, combo)); combo, t, w = combo[o], t[o], w[o]
            last = np.r_[combo[1:] != combo[:-1], True]
            parts.append((combo[last], t[last], w[last]))
    combo = np.concatenate([p[0] for p in parts]); t = np.concatenate([p[1] for p in parts]); w = np.concatenate([p[2] for p in parts])
    o = np.lexsort((t, combo)); combo, w = combo[o], w[o]
    last = np.r_[combo[1:] != combo[:-1], True]
    combo, w = combo[last], w[last]
    idx, sec = combo // 1000, combo % 1000
    cur = w0.copy(); out = {g: [] for g, _, _ in GROUPS}
    order = np.argsort(sec, kind="stable"); idx, sec, w = idx[order], sec[order], w[order]
    j = 0
    for s_ in range(TA_END):
        while j < len(sec) and sec[j] <= s_:
            cur[idx[j]] = w[j]; j += 1
        for k, (g, _, _) in enumerate(GROUPS):
            out[g].append(cur[member[k]].mean())
    return np.arange(TA_END) + 1.0, {g: np.array(v) for g, v in out.items()}


def istdp_in_action(ta_path, ta0_path):
    ta, ta0 = Run(ta_path), Run(ta0_path)
    fig, axs = plt.subplots(3, 1, figsize=(14, 9.4), sharex=True, gridspec_kw={"height_ratios": [2, 2, 2], "hspace": 0.12})
    for ax, run, title in ((axs[0], ta0, "without istdp (I→E fixed at −6 mV): an encoded assembly fires along with the next one, so they bind"),
                           (axs[1], ta, "with istdp: the inhibition onto an encoded assembly holds it near 5 Hz while the next is encoded")):
        t, rates = group_rates(run)
        for g, _, c in GROUPS:
            ax.plot(t, rates[g], color=c, lw=1.4, label=g if g != "rest" else "other exc")
        ax.axhline(12, color="#999999", lw=0.8, ls=":"); ax.text(94.5, 12.6, "E→E rule's threshold, ~12 Hz", ha="right", fontsize=7.5, color="#666666")
        ax.set_yscale("log"); ax.set_ylim(1.5, 120); ax.set_ylabel("rate (Hz)", fontsize=9)
        ax.set_title(title, fontsize=10, fontweight="bold", color=INK, loc="left", pad=20 if run is ta0 else 6)
    axs[1].legend(fontsize=8, ncol=4, loc="upper right", frameon=False)
    t, inh = inhibition_onto(ta_path, ta)
    ax = axs[2]
    for g, _, c in GROUPS:
        ax.plot(t, inh[g], color=c, lw=1.8)
    ax.set_ylabel("mean I→E weight\nonto the group (mV)", fontsize=9); ax.set_xlabel("time (s)")
    ax.set_title("with istdp: the learned inhibition onto each group (6 mV at first)", fontsize=10, fontweight="bold", color=INK, loc="left")
    for ax in axs:
        for k, (g, c) in enumerate((("A", "#257de0"), ("B", "#f47230"), ("C", "#00a888"))):
            ax.axvspan(20 * k, 20 * k + 20, color=c, alpha=0.06)
        ax.axvspan(65, 95, color=CUE, alpha=0.05)
        ax.tick_params(labelsize=8)
        for sp in ("top", "right"):
            ax.spines[sp].set_visible(False)
    for x, lab in ((10, "encoding A"), (30, "encoding B"), (50, "encoding C"), (62.5, "idle"), (80, "recall cues")):
        axs[0].text(x, 1.02, lab, ha="center", va="bottom", fontsize=8.5, fontweight="bold", color="#555555", transform=axs[0].get_xaxis_transform())
    axs[2].set_xlim(0, TA_END)
    fig.suptitle("istdp at work: three-assemblies.inputs.toml, seed 1 (1 s bins)", fontsize=11, fontweight="bold", color=INK, y=0.955)
    save(fig, "istdp-in-action.png")


if __name__ == "__main__":
    run, ctl = Run(REC), Run(CTL)
    overview(run)
    phases(run, REC)
    recall_raster(run, ctl)
    recall_3d(run, ctl)
    istdp_rule()
    if THREE:
        istdp_in_action(*THREE)
