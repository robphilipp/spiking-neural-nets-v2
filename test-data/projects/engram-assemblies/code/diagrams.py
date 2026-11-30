"""Draws the diagrams and charts in docs/img/ (needs matplotlib and numpy).

    python3 diagrams.py            # writes ../docs/img/*.png
    python3 diagrams.py OUT_DIR

Diagrams in the style of the engrams projects' figures (same colours and helpers; teal for the feature layer, gold
for the gate). Charts from results/full.json.
"""
import json, os, sys, textwrap
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Circle, FancyArrowPatch, FancyBboxPatch, Wedge

from analysis import HERE, DESIGN, SYMS, CODES, N, SLOT_S, TRAIN_END, TEST_FROM, PARTIAL_FROM, load, stat, readout_right

IMG = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "docs", "img")
PIX = "#4C78A8"; PIXON = "#F58518"; ENGON = "#2E8B3D"; ENGLT = "#9FC99B"; INH = "#E45756"; TEACH = "#B279A2"
GREY = "#BBBBBB"; INK = "#222222"; MOD = "#C99A06"; MODFILL = "#FBF3DC"; FEAT = "#178F8F"; FEATLT = "#D5EEEE"
ORI_COL = {"h": "#257de0", "v": "#e0457b", "r": "#00a888", "f": "#9a6bd6"}
ORI_NAME = {"h": "horizontal", "v": "vertical", "r": "rising /", "f": "falling \\"}


def arrow(ax, p, q, color, lw=1.5, style="-|>", rad=0.0, ls="-", alpha=1, ms=12, z=2):
    ax.add_patch(FancyArrowPatch(p, q, arrowstyle=style, mutation_scale=ms, color=color, lw=lw, connectionstyle=f"arc3,rad={rad}",
                                 linestyle=ls, alpha=alpha, zorder=z, shrinkA=0, shrinkB=0))


def numbered(ax, x, y, n, color, r=1.7):
    ax.add_patch(Circle((x, y), r, fc=color, ec="white", lw=1, zorder=8))
    ax.text(x, y, str(n), ha="center", va="center", color="white", fontsize=9, fontweight="bold", zorder=9)


def box(ax, x, y, w, h, c, n, title, body, wrap, fs=7.6):
    ax.add_patch(FancyBboxPatch((x, y), w, h, boxstyle="round,pad=0.4,rounding_size=1", fc="white", ec=c, lw=1.3, zorder=1))
    numbered(ax, x + 2.4, y + h - 2.4, n, c)
    ax.text(x + 5.3, y + h - 2.4, title, ha="left", va="center", fontsize=8.8, fontweight="bold", color=c)
    ax.text(x + 1.4, y + h - 5.2, "\n".join(textwrap.wrap(body, wrap)), ha="left", va="top", fontsize=fs, color=INK)


def rbox(ax, x, y, w, h, ec, fc="none", lw=1.5, ls="-", z=1):
    ax.add_patch(FancyBboxPatch((x, y), w, h, boxstyle="round,pad=0.5,rounding_size=1.5", fc=fc, ec=ec, lw=lw, ls=ls, zorder=z))


def save(fig, name, tight=True):
    os.makedirs(IMG, exist_ok=True)
    fig.savefig(os.path.join(IMG, name), dpi=140, bbox_inches="tight" if tight else None, facecolor="white")
    plt.close(fig)


GLYPH = {s: {tuple(c) for c in DESIGN["glyph_cells"][s]} for s in SYMS}
FCELLS = {k: [tuple(c) for c in v] for k, v in DESIGN["feature_cells"].items()}
FEATS = {s: DESIGN["features"][s] for s in SYMS}


def ori(fname):
    return fname.split("-")[1][0]      # h, v, r or f (feat-h-3 and the short feat-h2-3 alike)


def draw_lines(ax, x0, y0, s, feats, lw=2.2, z=5):
    """Each feature as a line through its glyph cells (cell (cx, cy) at x0 + cx*s, y0 + cy*s): 3-cell lines thick,
    2-cell lines thin and underneath."""
    for f in sorted(feats, key=lambda f: len(FCELLS[f])):
        cs = FCELLS[f]
        if f.startswith("endp"):   # endpoint detector: a dot where the stroke stops, a stub back along it
            (x, y), (nx, ny) = cs
            ax.plot([x0 + x * s, x0 + (x + 0.45 * (nx - x)) * s], [y0 + y * s, y0 + (y + 0.45 * (ny - y)) * s], color=INK, lw=lw * 0.5, zorder=z + 2)
            ax.plot([x0 + x * s], [y0 + y * s], "o", color=INK, ms=lw * 2.2, zorder=z + 3)
            continue
        short = len(cs) == 2
        ax.plot([x0 + cs[0][0] * s, x0 + cs[-1][0] * s], [y0 + cs[0][1] * s, y0 + cs[-1][1] * s], color=ORI_COL[ori(f)],
                lw=lw * (0.4 if short else 1), alpha=0.75 if short else 1, solid_capstyle="round", zorder=z + (0 if short else 1))


# ---------- 1. the whole network ----------
def overview(sym="A"):
    e = SYMS.index(sym); code = set(CODES[e])
    fig, ax = plt.subplots(figsize=(15, 11)); ax.set_xlim(0, 165); ax.set_ylim(-16, 104); ax.axis("off"); ax.set_aspect("equal")
    ax.text(82, 101, f"The network: {N} symbols stored as overlapping assemblies in {DESIGN['pool']} memory neurons", ha="center",
            fontsize=15, fontweight="bold", color=INK)
    # retina 10 x 14, the glyph drawn at twice the size
    on = {(2 * cx + dx, 2 * cy + dy) for cx, cy in GLYPH[sym] for dx in (0, 1) for dy in (0, 1)}
    rx, ry, rs = 5, 30, 2.0
    for y in range(14):
        for x in range(10):
            ax.add_patch(Circle((rx + x * rs, ry + y * rs), 0.75, fc=PIXON if (x, y) in on else "white", ec=PIX, lw=0.8, zorder=3))
    rbox(ax, 2.5, 27.5, 23, 31, PIX)
    ax.text(14, 66, "Retina", ha="center", fontsize=12, fontweight="bold", color=PIX)
    ax.text(14, 63.4, "140 pixels, 10 × 14", ha="center", fontsize=8.5, color=INK)
    ax.text(14, 24.5, f"showing \"{sym}\": each glyph cell\nis 2 × 2 pixels (orange)", ha="center", va="top", fontsize=8.2, color=INK)
    # features: four 5 x 7 maps, one per orientation, the active lines drawn
    fx0, fy0 = 33, 16
    rbox(ax, fx0 - 2, fy0 - 3, 30, 56, FEAT, FEATLT, z=0)
    ax.text(fx0 + 13, 80.5, "Features", ha="center", fontsize=12, fontweight="bold", color=FEAT)
    nl = sum(1 for c in FCELLS.values() if len(c) == 3); ne = sum(1 for f in FCELLS if f.startswith("endp"))
    ax.text(fx0 + 13, 78.4, f"{nl} long (thick) and {len(FCELLS) - nl - ne} short (thin) line\ndetectors in 4 orientations; {ne} endpoint\ndetectors (dots: where a stroke stops)", ha="center", va="top", fontsize=7.6, color=INK)
    fs = 1.7
    for k, o in enumerate("hvrf"):
        gx = fx0 + (k % 2) * 14; gy = fy0 + (1 - k // 2) * 26 + 1
        for cy in range(7):
            for cx in range(5):
                ax.add_patch(plt.Rectangle((gx + cx * fs - 0.75, gy + cy * fs - 0.75), 1.5, 1.5, fc="#F7FBFB" if (cx, cy) not in GLYPH[sym] else "#BFC9C9", ec="none", zorder=3))
        draw_lines(ax, gx, gy, fs, [f for f in FEATS[sym] if not f.startswith("endp") and ori(f) == o], lw=2.4)
        if k == 0:
            draw_lines(ax, gx, gy, fs, [f for f in FEATS[sym] if f.startswith("endp")], lw=2.4)
        ax.text(gx + 2 * fs, gy - 2.2, ORI_NAME[o], ha="center", va="top", fontsize=7.5, color=ORI_COL[o], fontweight="bold")
    ax.text(fx0 + 13, fy0 - 4.2, f"\"{sym}\": {len(FEATS[sym])} features detected", ha="center", va="top", fontsize=8.2, color=INK)
    arrow(ax, (26.5, 45), (fx0 - 2.6, 45), PIXON, lw=2.4, ms=13)
    numbered(ax, 28.8, 49, 1, PIXON)
    # memory pool 8 x 8
    mx0, my0, ms_ = 80, 22, 4.0
    rbox(ax, mx0 - 3.5, my0 - 3.5, 7 * ms_ + 7, 7 * ms_ + 7, MOD, MODFILL, lw=1.6, ls=(0, (5, 3)), z=0)
    member = {n: sum(n in c for c in CODES) for n in range(DESIGN["pool"])}
    for n in range(DESIGN["pool"]):
        x = mx0 + (n % 8) * ms_; y = my0 + (n // 8) * ms_
        ax.add_patch(Circle((x, y), 1.35, fc=ENGON if n in code else ENGLT, ec="white", lw=0.8, zorder=4))
    for n in code:   # assembly neurons that other assemblies share
        if member[n] > 1:
            ax.add_patch(Circle((mx0 + (n % 8) * ms_, my0 + (n // 8) * ms_), 1.85, fc="none", ec=INK, lw=1.0, ls=(0, (2, 1.5)), zorder=5))
    ax.text(mx0 + 14, 66, "Memory pool", ha="center", fontsize=12, fontweight="bold", color=ENGON)
    ax.text(mx0 + 14, 63.4, f"{DESIGN['pool']} neurons, no fixed groups;\nassembly of \"{sym}\" = {DESIGN['k']} of them (dark);\ndamped when firing above 4 Hz", ha="center", va="top", fontsize=8, color=INK)
    ax.text(mx0 + 14, my0 - 5, "dashed ring: also in another symbol's assembly\nlearned links inside each assembly (STDP)", ha="center", va="top", fontsize=7.6, color=INK)
    for y in (32, 40, 48):
        arrow(ax, (fx0 + 28.6, y), (mx0 - 4.2, y), FEAT, lw=1.6, ms=10, alpha=0.9)
    numbered(ax, 70, 52, 2, FEAT)
    # teacher
    arrow(ax, (mx0 + 27, 82), (mx0 + 27, my0 + 7 * ms_ + 4.2), TEACH, lw=2.4, ms=13)
    ax.text(mx0 + 16, 86, "teacher (training only): drives the\nshown symbol's assembly, 100 Hz, 12 mV", ha="left", va="center", fontsize=8, color=TEACH, fontweight="bold")
    # gate
    gx, gy = 63, 88
    ax.add_patch(Circle((gx, gy), 2.6, fc=MOD, ec="white", lw=1.2, zorder=6)); ax.text(gx, gy, "gate", ha="center", va="center", color="white", fontsize=7.5, fontweight="bold", zorder=7)
    ax.text(gx - 4, gy + 1.5, "gate (from the end of training):\nreleases \"consolidate\"", ha="right", va="center", fontsize=8, color=MOD, fontweight="bold")
    arrow(ax, (gx + 2.2, gy - 1.8), (mx0 - 3.2, my0 + 7 * ms_ + 3.2), MOD, lw=2, ls=(0, (4, 2.5)), ms=12, rad=0.2)
    numbered(ax, 70, 80, 5, MOD)
    # inhibitory pool
    ix, iy = 124, 14
    rbox(ax, ix - 5, iy - 2, 12, 14, INH, "#FCEDEC")
    for i in range(12):
        ax.add_patch(Circle((ix - 2 + (i % 4) * 2.2, iy + 1 + (i // 4) * 3.4), 0.8, fc=INH, ec="white", zorder=4))
    ax.text(ix + 1, iy + 14.5, "12 inhibitory\nneurons", ha="center", va="bottom", fontsize=8.6, color=INH, fontweight="bold")
    arrow(ax, (mx0 + 7 * ms_ + 3.6, my0 + 2), (ix - 5.6, iy + 9), ENGON, lw=1.6, ms=10)
    arrow(ax, (ix - 5.6, iy + 4), (mx0 + 7 * ms_ + 3.6, my0 - 2), INH, lw=1.6, style="-[", ms=7, ls="--")
    numbered(ax, 117, 25.5, 3, INH)
    # readout
    ox, oy = 145, 22
    rbox(ax, ox - 4, oy - 3.5, 15, N * 2.6 + 4.5, ENGON)
    for i, s in enumerate(SYMS):
        y = oy + (N - 1 - i) * 2.6
        ax.add_patch(Circle((ox, y), 1.0, fc=ENGON if s == sym else "white", ec=ENGON, lw=1, zorder=4))
        ax.text(ox + 2.2, y, f"out-{s}", ha="left", va="center", fontsize=6.8, color=INK)
    ax.text(ox + 3.5, oy + N * 2.6 + 3.5, "Readout", ha="center", fontsize=11, fontweight="bold", color=ENGON)
    ax.text(ox + 3.5, oy + N * 2.6 + 1.6, "one per symbol; they compete", ha="center", fontsize=7.4, color=INK)
    ya = oy + (N - 1 - e) * 2.6
    arrow(ax, (mx0 + 7 * ms_ + 3.6, my0 + 20), (ox - 4.6, ya), ENGON, lw=2, ms=11)
    numbered(ax, 131, 49, 4, ENGON)
    # explanations
    W = 31.6
    items = [(PIXON, 1, "Pixels → features (fixed)", "Line detectors read a 3-cell (12 pixels, 0.8 mV) or 2-cell line (8, 1.2 mV); endpoint detectors a 2-cell line, inhibited (−2 mV) by any lit neighbour beyond its end."),
             (FEAT, 2, "Features → memory", "Learned: every feature to every memory neuron, 0.05–0.15 mV at first, up to 1 mV. STDP strengthens a symbol's features onto its assembly while the teacher drives it."),
             (INH, 3, "Inhibition (fixed)", "Memory → 12 interneurons (+1 mV) → every memory neuron (−15 mV), resting at −10 mV so inhibition can push below rest. Homeostasis damps neurons firing above 4 Hz."),
             (ENGON, 4, "Readout (fixed)", "Each readout neuron gets 1.5 mV from each of its symbol's 8 assembly neurons, and the readouts inhibit each other (−6 mV), so the most active assembly's readout wins."),
             (MOD, 5, "Learning off", "From the end of training the gate releases \"consolidate\"; the memory neurons' receptor scales STDP by max(0, 1 − c), freezing the learned weights.")]
    for k, (c, n, t, d) in enumerate(items):
        box(ax, 2 + k * (W + 1.2), -13, W, 22, c, n, t, d, 33, fs=7.4)
    save(fig, "network-overview.png")


# ---------- 2. assemblies in the pool ----------
def overlapping_four():
    """Four symbols whose assemblies share the most neurons with each other (to show the overlap)."""
    import itertools
    best = max(itertools.combinations(range(N), 4),
               key=lambda q: sum(len(set(CODES[a]) & set(CODES[b])) for a, b in itertools.combinations(q, 2)))
    return tuple(SYMS[i] for i in best)


def assemblies(show=None):
    show = show or overlapping_four()
    cols = ["#257de0", "#f47230", "#00b894", "#d23c8c"]
    fig, axs = plt.subplots(1, 2, figsize=(13, 5.6), gridspec_kw={"width_ratios": [1.1, 1]})
    ax = axs[0]; ax.set_xlim(-1.5, 8.5); ax.set_ylim(-2.2, 8.6); ax.set_aspect("equal"); ax.axis("off")
    ax.set_title(f"Four of the {N} assemblies in the {DESIGN['pool']}-neuron pool", fontsize=11, fontweight="bold", color=INK)
    for n in range(DESIGN["pool"]):
        x, y = n % 8, n // 8
        mine = [k for k, s in enumerate(show) if n in CODES[SYMS.index(s)]]
        if not mine:
            ax.add_patch(Circle((x, y), 0.36, fc="#EEEEEE", ec="#CCCCCC", lw=0.6))
        else:
            step = 360 / len(mine)
            for j, k in enumerate(mine):
                ax.add_patch(Wedge((x, y), 0.36, 90 + j * step, 90 + (j + 1) * step, fc=cols[k], ec="white", lw=0.8))
        ax.text(x, y - 0.52, str(n), ha="center", va="top", fontsize=5.5, color="#888888")
    for k, s in enumerate(show):
        ax.add_patch(Circle((0.2 + k * 2.1, -1.6), 0.22, fc=cols[k], ec="white")); ax.text(0.5 + k * 2.1, -1.6, f"\"{s}\"", va="center", fontsize=9, color=INK)
    ax.text(3.5, 8.2, "a split circle is a neuron in two of these assemblies", ha="center", fontsize=8, color=INK)
    ax = axs[1]
    def counts(codes):
        mem = [sum(n in c for c in codes) for n in range(DESIGN["pool"])]
        return [mem.count(k) for k in range(6)]
    rnd, bal = counts(DESIGN.get("codes_random", CODES)), counts(CODES)
    x = np.arange(6)
    ax.bar(x - 0.2, rnd, 0.38, color="#9FC99B", label="random draw")
    ax.bar(x + 0.2, bal, 0.38, color=ENGON, label="balanced draw (used)")
    for k in range(6):
        for dx, v in ((-0.2, rnd[k]), (0.2, bal[k])):
            if v:
                ax.text(k + dx, v + 0.6, str(v), ha="center", fontsize=8, color=INK)
    ax.set_xticks(x); ax.set_ylim(0, max(rnd + bal) * 1.35); ax.legend(loc="center right", frameon=False, fontsize=8.5)
    ax.set_xlabel("assemblies a neuron belongs to"); ax.set_ylabel("neurons")
    ax.set_title("Each neuron takes part in several memories", fontsize=11, fontweight="bold", color=INK)
    ax.spines[["top", "right"]].set_visible(False)
    pairs = [len(set(a) & set(b)) for i, a in enumerate(CODES) for b in CODES[i + 1:]]
    pr = [len(set(a) & set(b)) for i, a in enumerate(DESIGN.get("codes_random", CODES)) for b in DESIGN.get("codes_random", CODES)[i + 1:]]
    ax.text(0.98, 0.95, f"{N} assemblies × {DESIGN['k']} = {N * DESIGN['k']} memberships in {DESIGN['pool']} neurons\n"
                        f"as separate groups of {DESIGN['k']}, {DESIGN['pool']} neurons hold {DESIGN['pool'] // DESIGN['k']} symbols\n"
                        f"two assemblies share 0–{max(pairs)} neurons: mean {np.mean(pairs):.2f} (random draw {np.mean(pr):.2f})",
            transform=ax.transAxes, ha="right", va="top", fontsize=8.5, color=INK)
    plt.tight_layout()
    save(fig, "assemblies.png")


# ---------- 3. what the features see ----------
def features():
    fig, axs = plt.subplots(2, 8, figsize=(13, 6.0))
    s_ = 1.0
    for ax, s in zip(axs.flat, SYMS):
        ax.set_xlim(-0.8, 4.8); ax.set_ylim(-0.8, 6.8); ax.set_aspect("equal"); ax.axis("off")
        for cy in range(7):
            for cx in range(5):
                ax.add_patch(plt.Rectangle((cx - 0.45, cy - 0.45), 0.9, 0.9, fc="#D9D9D9" if (cx, cy) in GLYPH[s] else "#F5F5F5", ec="none"))
        draw_lines(ax, 0, 0, s_, FEATS[s], lw=2.6)
        ax.set_title(f"{s}  ({len(FEATS[s])})", fontsize=10, color=INK)
    handles = [plt.Line2D([0], [0], color=ORI_COL[o], lw=3) for o in "hvrf"]
    fig.legend(handles, [ORI_NAME[o] for o in "hvrf"], loc="lower center", ncol=4, frameon=False, fontsize=9)
    fig.suptitle("The features each symbol switches on (thick: 3-cell lines, thin: 2-cell lines, dots: stroke endpoints; in brackets: how many)", fontsize=11, fontweight="bold", color=INK)
    plt.tight_layout(rect=(0, 0.06, 1, 0.94), h_pad=2.0)
    save(fig, "features.png")


# ---------- charts ----------
RAMP = ["#84b9f3", "#2370cd", "#0e3d7e"]
FILES = [("no noise", "learn-and-recall.inputs.toml"), ("5 Hz noise", "learn-and-recall-noisy.inputs.toml"), ("10 Hz noise", "learn-and-recall-very-noisy.inputs.toml")]


def bins_of(n):
    return [(TEST_FROM, PARTIAL_FROM)] + [(a, min(a + 2 * N, n)) for a in range(PARTIAL_FROM, n, 2 * N)]


def recall_chart(results):
    fig, axs = plt.subplots(1, 2, figsize=(12, 4.0), sharey=True)
    for (lab, fn), c in zip(FILES, RAMP):
        rs = results[fn]; n = len(rs[0]["out"]); B = bins_of(n)
        xs = [(a + b) / 2 * SLOT_S for a, b in B]
        axs[0].plot(xs, [stat(rs, a, b)[0] for a, b in B], color=c, marker="o", ms=4, lw=2, label=lab)
        axs[1].plot(xs, [stat(rs, a, b)[3] for a, b in B], color=c, marker="o", ms=4, lw=2, label=lab)
    for ax, t in zip(axs, ["Readout right (the shown symbol's readout fires most)", "Pool decoded right (the most active assembly is the shown one)"]):
        ax.set_title(t, fontsize=10, fontweight="bold", color=INK); ax.set_ylim(0, 105); ax.grid(axis="y", color="#e6e6e6"); ax.set_axisbelow(True)
        ax.axvspan(TEST_FROM * SLOT_S, PARTIAL_FROM * SLOT_S, color="#f1f1f1", lw=0)
        ax.text(TEST_FROM * SLOT_S + 1, 4, "whole\nsymbols", fontsize=7.5, color="#666666"); ax.text(PARTIAL_FROM * SLOT_S + 2, 4, "a third of each symbol's cells missing", fontsize=7.5, color="#666666")
        ax.axhline(100 / N, color="#999", lw=0.8, ls=":"); ax.set_xlabel("simulated time (s)")
        ax.spines[["top", "right"]].set_visible(False)
    axs[0].set_ylabel("presentations (%)"); axs[0].legend(loc="lower right", bbox_to_anchor=(1.0, 0.1), fontsize=8, frameon=False)
    axs[1].text(238, 100 / N + 1.5, "chance (1 in 16)", ha="right", fontsize=7.5, color="#666666")
    plt.tight_layout()
    save(fig, "recall-over-time.png")


def symbol_chart(results):
    rs = results["learn-and-recall.inputs.toml"]; n = len(rs[0]["out"])
    def acc(e, a, b):
        sl = [(r, s) for r in rs for s in range(a, b) if s % N == e]
        return 100 * sum(readout_right(r["out"][s], e)[0] for r, s in sl) / len(sl)
    whole = [acc(e, TEST_FROM, PARTIAL_FROM) for e in range(N)]; part = [acc(e, PARTIAL_FROM, n) for e in range(N)]
    fig, ax = plt.subplots(figsize=(11, 3.8))
    x = np.arange(N)
    ax.bar(x - 0.2, whole, 0.38, color="#257de0", label="whole symbols")
    ax.bar(x + 0.2, part, 0.38, color="#f47230", label="a third of the cells missing")
    ax.set_xticks(x, [f"{s}\n({len(FEATS[s])})" for s in SYMS]); ax.set_ylim(0, 105); ax.set_ylabel("readout right (%)")
    ax.set_title("Recall by symbol, no noise, seeds 1–4 (in brackets: line features)", fontsize=10, fontweight="bold", color=INK)
    ax.legend(fontsize=8, frameon=False, ncol=2, loc="upper center", bbox_to_anchor=(0.5, -0.18)); ax.grid(axis="y", color="#e6e6e6"); ax.set_axisbelow(True)
    ax.spines[["top", "right"]].set_visible(False)
    plt.tight_layout()
    save(fig, "recall-by-symbol.png")


def readout_map(results):
    """Mean spikes of each readout neuron (columns) per presentation of each symbol (rows), whole and partial."""
    from matplotlib.colors import LinearSegmentedColormap
    cmap = LinearSegmentedColormap.from_list("blues", ["#ffffff", "#cce3fd", "#84b9f3", "#2370cd", "#0e3d7e"])
    rs = results["learn-and-recall.inputs.toml"]; n = len(rs[0]["out"])
    fig, axs = plt.subplots(1, 2, figsize=(13, 6.4))
    for ax, (title, a, b) in zip(axs, [(f"Whole symbols ({TEST_FROM * SLOT_S:.0f}–{PARTIAL_FROM * SLOT_S:.0f} s)", TEST_FROM, PARTIAL_FROM), (f"A third of the cells missing ({PARTIAL_FROM * SLOT_S:.0f}–{n * SLOT_S:.0f} s)", PARTIAL_FROM, n)]):
        M = np.zeros((N, N))
        for e in range(N):
            sl = [r["out"][x] for r in rs for x in range(a, b) if x % N == e]
            M[e] = np.mean(sl, axis=0)
        im = ax.imshow(M, cmap=cmap, vmin=0, vmax=16)
        ax.set_xticks(range(N), [f"out-{s}" for s in SYMS], rotation=90, fontsize=8); ax.set_yticks(range(N), SYMS, fontsize=9)
        ax.set_xlabel("readout neuron"); ax.set_ylabel("symbol shown")
        for e in range(N):
            for j in range(N):
                if M[e, j] >= 1:
                    ax.text(j, e, f"{M[e, j]:.0f}", ha="center", va="center", fontsize=6.5, color="white" if M[e, j] > 8 else INK)
            ax.add_patch(plt.Rectangle((e - 0.5, e - 0.5), 1, 1, fill=False, ec=INK, lw=1.0))
        ax.set_title(title, fontsize=10, fontweight="bold", color=INK)
    cb = fig.colorbar(im, ax=axs, shrink=0.75, pad=0.02); cb.set_label("mean spikes per presentation")
    fig.suptitle("Which readout neurons fire for each symbol (no noise, seeds 1–4; outlined: the right one; numbers: 1 or more spikes)",
                 fontsize=10.5, fontweight="bold", color=INK)
    save(fig, "readout-map.png")


if __name__ == "__main__":
    overview(); assemblies(); features()
    res = load(os.path.join(HERE, "results", "full.json"))
    recall_chart(res); symbol_chart(res); readout_map(res)
    print("wrote", os.path.abspath(IMG))
