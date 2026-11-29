"""Draws the network diagrams in docs/img/ (needs matplotlib and numpy).

    python3 diagrams.py            # writes ../docs/img/{network-overview,engram-detail,gate-mechanism,stdp-window}.png
    python3 diagrams.py OUT_DIR

Adapted from the script that drew the `engrams` project's figures, with the same colours and layout, plus the gate
neuron and the `consolidate` modulator (gold) that switch learning off at 36 s.
"""
import itertools, json, math, os, sys, textwrap
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Circle, FancyArrowPatch, FancyBboxPatch

HERE = os.path.dirname(os.path.abspath(__file__))
IMG = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "docs", "img")
B = json.load(open(os.path.join(HERE, "glyphs.json")))     # symbol -> lit pixel indices (pixel c: column c % 5, row c // 5)

PIX = "#4C78A8"; PIXON = "#F58518"; ENG = "#54A24B"; ENGON = "#2E8B3D"; INH = "#E45756"; TEACH = "#B279A2"
GREY = "#BBBBBB"; INK = "#222222"; BIND = "#7B4FA8"
MOD = "#C99A06"; MODFILL = "#FBF3DC"           # the gate and the consolidate modulator


# ---------- helpers (as in the engrams figures) ----------
def arrow(ax, p, q, color, lw=1.5, style="-|>", rad=0.0, ls="-", alpha=1, ms=12, z=2):
    a = FancyArrowPatch(p, q, arrowstyle=style, mutation_scale=ms, color=color, lw=lw,
                        connectionstyle=f"arc3,rad={rad}", linestyle=ls, alpha=alpha, zorder=z, shrinkA=0, shrinkB=0)
    ax.add_patch(a)
    return a


def retina(ax, x0, y0, s, lit, r=None):
    r = r or s * 0.36
    for c in range(35):
        ax.add_patch(Circle((x0 + (c % 5) * s, y0 + (c // 5) * s), r, fc=PIXON if c in lit else "white", ec=PIX, lw=1.2, zorder=3))
    return [(x0 + (c % 5) * s, y0 + (c // 5) * s) for c in range(35)]


def engram_box(ax, x, y, w, h, label, active, cols=4):
    ax.add_patch(FancyBboxPatch((x, y), w, h, boxstyle="round,pad=0.4,rounding_size=1.2", fc=("#E6F4E4" if active else "#F4F4F4"),
                                ec=(ENGON if active else GREY), lw=2 if active else 1.2, zorder=2))
    for i in range(8):
        cx = x + w * 0.12 + (i % cols) * (w * 0.76 / (cols - 1)); cy = y + h * 0.30 + (i // cols) * (h * 0.36)
        ax.add_patch(Circle((cx, cy), min(w, h) * 0.085, fc=(ENGON if active else "#9FC99B"), ec="white", lw=0.8, zorder=4))
    ax.text(x + w / 2, y + h * 0.9, label, ha="center", va="center", fontsize=9.5, fontweight="bold", color=INK, zorder=5)


def numbered(ax, x, y, n, color, r=1.7):
    ax.add_patch(Circle((x, y), r, fc=color, ec="white", lw=1, zorder=8))
    ax.text(x, y, str(n), ha="center", va="center", color="white", fontsize=9, fontweight="bold", zorder=9)


def box(ax, x, y, w, h, c, n, title, body, wrap, fs=8):
    ax.add_patch(FancyBboxPatch((x, y), w, h, boxstyle="round,pad=0.4,rounding_size=1", fc="white", ec=c, lw=1.3, zorder=1))
    numbered(ax, x + 2.4, y + h - 2.4, n, c)
    ax.text(x + 5.3, y + h - 2.4, title, ha="left", va="center", fontsize=9, fontweight="bold", color=c)
    ax.text(x + 1.4, y + h - 5.2, "\n".join(textwrap.wrap(body, wrap)), ha="left", va="top", fontsize=fs, color=INK)


def gate_neuron(ax, x, y, r=2.6, label=True):
    ax.add_patch(Circle((x, y), r, fc=MOD, ec="white", lw=1.2, zorder=6))
    if label:
        ax.text(x, y, "gate", ha="center", va="center", color="white", fontsize=7.5, fontweight="bold", zorder=7)


def save(fig, name, tight=True):
    os.makedirs(IMG, exist_ok=True)
    fig.savefig(os.path.join(IMG, name), dpi=140, bbox_inches="tight" if tight else None, facecolor="white")
    plt.close(fig)


# ---------- 1. the whole network ----------
def overview():
    fig, ax = plt.subplots(figsize=(14, 11.2)); ax.set_xlim(0, 150); ax.set_ylim(-14, 108); ax.axis("off"); ax.set_aspect("equal")
    ax.text(75, 105, "The network: 96 neurons, learning switched off at 36 s", ha="center", fontsize=16, fontweight="bold", color=INK)
    pts = retina(ax, 6.5, 40, 4.2, B["L"])
    ax.add_patch(FancyBboxPatch((2.5, 36), 24, 40, boxstyle="round,pad=0.5,rounding_size=1.5", fc="none", ec=PIX, lw=1.5, zorder=1))
    ax.text(14.5, 81, "Retina", ha="center", fontsize=12, fontweight="bold", color=PIX)
    ax.text(14.5, 78.2, "35 pixel neurons, 5 × 7", ha="center", fontsize=8.5, color=INK)
    ax.text(14.5, 31.5, "showing \"L\": its 11 pixels\n(orange) fire at 100 Hz", ha="center", va="top", fontsize=8.5, color=INK)

    names = ["L", "T", "X", "2", "4", "7"]; ex, ew, eh = 58, 28, 8.2; ys = [72.5 - i * 9.6 for i in range(6)]
    # the modulator reaches every engram neuron: a gold field around all six engrams
    ax.add_patch(FancyBboxPatch((ex - 3.2, ys[-1] - 2.6), ew + 6.4, ys[0] + eh - ys[-1] + 5.4, boxstyle="round,pad=0.4,rounding_size=2",
                                fc=MODFILL, ec=MOD, lw=1.6, ls=(0, (5, 3)), zorder=0))
    for n, y in zip(names, ys):
        engram_box(ax, ex, y, ew, eh, f"engram-{n}", n == "L")
    ax.text(ex + ew / 2, 91.5, "6 engrams, one per symbol", ha="center", fontsize=12, fontweight="bold", color=ENGON)
    ax.text(ex + ew / 2, 88.9, "8 neurons each, threshold 10 mV,\nbound together inside (+1.5 mV)", ha="center", va="top", fontsize=8, color=INK)
    ax.text(ex + ew / 2, ys[-1] - 4.6, "receptor on every engram neuron:\nSTDP × max(0, 1 − c)", ha="center", va="top", fontsize=8, color=MOD, fontweight="bold")
    for n, y in zip(names, ys):
        yc = y + eh / 2; act = n == "L"
        srcs = [5, 12, 15, 20, 25, 30, 0, 2] if act else [10, 20, 30]
        for k, src in enumerate(srcs):
            arrow(ax, (pts[src][0] + 1.7, pts[src][1]), (ex - 3.6, yc + (k - (len(srcs) - 1) / 2) * 0.7), PIXON if act else GREY,
                  lw=1.6 if act else 0.7, alpha=0.9 if act else 0.55, ms=7, z=1)
    numbered(ax, 41, 70, 1, PIXON)
    # teacher
    arrow(ax, (46, 93), (ex - 0.9, ys[0] + eh * 0.85), TEACH, lw=2.6, ms=14)
    ax.text(29, 100, "teacher input (training only, 0–36 s)", ha="left", va="top", fontsize=8.6, color=TEACH, fontweight="bold")
    ax.text(29, 97.4, "100 Hz, 12 mV onto engram-L\nwhile \"L\" is shown", ha="left", va="top", fontsize=8.2, color=TEACH)

    # inhibitory pool
    ix = 124
    ax.add_patch(FancyBboxPatch((ix - 9, 23), 20, 56, boxstyle="round,pad=0.5,rounding_size=1.5", fc="#FCEDEC", ec=INH, lw=1.5, zorder=1))
    for i in range(12):
        ax.add_patch(Circle((ix + 1, 28 + i * 4.1), 1.3, fc=INH, ec="white", lw=0.8, zorder=4))
    ax.text(ix + 1, 84, "12 inhibitory neurons", ha="center", fontsize=11, fontweight="bold", color=INH)
    ax.text(ix + 1, 81.4, "threshold 4 mV, decay 10 ms", ha="center", fontsize=8.3, color=INK)
    for y in ys:
        yc = y + eh / 2
        arrow(ax, (ex + ew + 3.6, yc + 1.3), (ix - 9.7, yc + 1.3), ENGON, lw=1.5, ms=9, alpha=0.95)
        arrow(ax, (ix - 9.7, yc - 1.5), (ex + ew + 3.6, yc - 1.5), INH, lw=1.5, style="-[", ms=6.5, ls="--")
    yc = ys[2] + eh / 2
    numbered(ax, 101, yc + 1.3, 2, ENGON); numbered(ax, 101, yc - 1.5, 3, INH)

    # gate and modulator
    gx, gy = 104, 95
    gate_neuron(ax, gx, gy)
    ax.text(gx + 4, gy + 3.6, "gate neuron", ha="left", fontsize=10, fontweight="bold", color=MOD)
    ax.text(gx + 4, gy + 0.4, "fired every 50 ms by the\n\"gate\" source, from 36 s", ha="left", va="top", fontsize=8, color=INK)
    arrow(ax, (gx - 2.4, gy - 2.0), (ex + ew + 3.4, ys[0] + eh + 2.2), MOD, lw=2.2, ls=(0, (4, 2.5)), ms=13, rad=0.25)
    ax.text(gx + 4, gy - 6.2, "releases \"consolidate\" on every spike", ha="left", va="top", fontsize=8, color=MOD, fontweight="bold")
    numbered(ax, 92.5, 90.2, 4, MOD)

    box(ax, 2, -4, 35, 17, PIXON, 1, "association (plastic, STDP)",
        "Every pixel to every engram neuron: 35 × 48 = 1,680 synapses, 0.1–0.3 mV at the start, cap 1.2 mV. A symbol's pixels grow strong onto its engram during training.", 38)
    box(ax, 39, -4, 35, 17, ENGON, 2, "to_inhibition: +1.0 mV",
        "Every engram neuron excites every inhibitory neuron (6 × 8 × 12, fixed). The harder an engram fires, the harder the pool is driven.", 38)
    box(ax, 76, -4, 35, 17, INH, 3, "inhibition: −4.0 mV (dashed)",
        "Every inhibitory neuron inhibits every engram neuron (12 × 6 × 8, fixed). The pool silences the weaker engrams, so one wins at a time.", 38)
    box(ax, 113, -4, 35, 17, MOD, 4, "consolidate (modulator)",
        "From 36 s the gate releases it 20 times a second. It reaches all 48 engram neurons; their receptor scales STDP by max(0, 1 − c), so learning stops.", 38)
    ax.text(75, -11.2, "Reading the diagram: until 36 s the network learns as in \"engrams\"; from 36 s the gate's modulator (gold) freezes the association weights, and recall uses them unchanged.",
            ha="center", fontsize=8.6, style="italic", color=INK)
    save(fig, "network-overview.png")


# ---------- 2. one engram ----------
def engram_detail():
    fig, ax = plt.subplots(figsize=(14, 9.2)); ax.set_xlim(0, 150); ax.set_ylim(-4, 88); ax.axis("off"); ax.set_aspect("equal")
    ax.text(75, 85, "One engram (engram-L) and how it works", ha="center", fontsize=16, fontweight="bold", color=INK)
    pp = retina(ax, 7, 27, 4.2, B["L"], r=1.45)
    ax.add_patch(FancyBboxPatch((2.5, 23), 24, 38, boxstyle="round,pad=0.5,rounding_size=1.5", fc="none", ec=PIX, lw=1.5, zorder=1))
    ax.text(14.5, 65.5, "35 pixel neurons", ha="center", fontsize=11, fontweight="bold", color=PIX)
    ax.text(14.5, 19.5, "\"L\" shown: 11 pixels fire\n(100 Hz, 10 mV each)", ha="center", va="top", fontsize=8, color=INK)
    bx, by, bw, bh = 48, 24, 56, 40
    ax.add_patch(FancyBboxPatch((bx, by), bw, bh, boxstyle="round,pad=0.5,rounding_size=2", fc="#E6F4E4", ec=ENGON, lw=2, zorder=1))
    gx = 13.5; en = [(bx + 11 + (i % 4) * gx, by + 12 + (i // 4) * 13) for i in range(8)]
    for a_, b_ in itertools.combinations(range(8), 2):
        arrow(ax, en[a_], en[b_], BIND, lw=0.8, style="-", alpha=0.4, z=2)
    for i, (x, y) in enumerate(en):
        ax.add_patch(Circle((x, y), 3.3, fc=ENGON, ec="white", lw=1.2, zorder=4))
        ax.text(x, y, str(i), ha="center", va="center", color="white", fontsize=9.5, fontweight="bold", zorder=5)
    ax.text(bx + bw / 2, by + bh - 3, "engram-L: 8 neurons", ha="center", fontsize=11.5, fontweight="bold", color=ENGON)
    ax.text(bx + bw / 2, by + bh - 6.4, "integrate-and-fire: threshold 10 mV, decay 20 ms, noise 0.3 mV", ha="center", fontsize=7.8, color=INK)
    ax.text(bx + bw / 2, by - 3.5, "binding (purple lines): every neuron → every other neuron of this engram, +1.5 mV, fixed", ha="center", fontsize=8.4, color=BIND, fontweight="bold")
    for src in [5, 15, 20, 25, 30, 0, 12]:
        arrow(ax, (pp[src][0] + 1.7, pp[src][1]), (bx - 0.9, by + bh / 2 + (src % 5 - 2) * 1.6), PIXON, lw=1.6, ms=8, alpha=0.9, z=1)
    for src in [3, 7, 17, 33]:
        arrow(ax, (pp[src][0] + 1.7, pp[src][1]), (bx - 0.9, by + bh / 2 + (src % 5 - 2) * 1.6), GREY, lw=0.8, ms=6, alpha=0.7, z=1)
    numbered(ax, 37, 55, 1, PIXON); numbered(ax, bx + bw - 3.5, by + bh - 9.5, 2, ENGON)
    # teacher
    tx = bx + 14
    arrow(ax, (tx, 79), (tx, by + bh + 1.3), TEACH, lw=2.6, ms=14)
    ax.text(tx - 2, 80, "teacher (0–36 s):\n100 Hz, 12 mV while \"L\" is shown", ha="right", va="bottom", fontsize=8.4, color=TEACH, fontweight="bold")
    # gate + modulator onto the receptor
    mx = bx + bw - 12
    gate_neuron(ax, mx, 78)
    arrow(ax, (mx, 75.2), (mx, by + bh + 1.3), MOD, lw=2.4, ls=(0, (4, 2.5)), ms=14)
    ax.text(mx + 4, 80.5, "gate (from 36 s): releases \"consolidate\"", ha="left", va="center", fontsize=8.4, color=MOD, fontweight="bold")
    ax.add_patch(FancyBboxPatch((mx - 12, by + bh - 1.0 + 3.2), 24, 5.2, boxstyle="round,pad=0.3,rounding_size=1", fc=MODFILL, ec=MOD, lw=1.3, zorder=6))
    ax.text(mx, by + bh + 4.8, "receptor: plasticity_gain −1", ha="center", va="center", fontsize=7.6, color=INK, zorder=7)
    numbered(ax, mx + 15, by + bh + 4.8, 5, MOD)
    # pool
    ix = 136
    ax.add_patch(FancyBboxPatch((ix - 9, 23), 18, 41, boxstyle="round,pad=0.5,rounding_size=1.5", fc="#FCEDEC", ec=INH, lw=1.5, zorder=1))
    for i in range(12):
        ax.add_patch(Circle((ix, 26.5 + i * 3.0), 1.15, fc=INH, ec="white", zorder=4))
    ax.text(ix, 67.5, "12 inhibitory\nneurons", ha="center", fontsize=10, fontweight="bold", color=INH)
    ax.text(ix, 20, "threshold 4 mV", ha="center", va="top", fontsize=8, color=INK)
    arrow(ax, (bx + bw + 0.9, by + bh * 0.68), (ix - 9.7, by + bh * 0.68), ENGON, lw=2.2, ms=13)
    numbered(ax, 116, by + bh * 0.68 + 3.8, 3, ENGON)
    ax.text(116, by + bh * 0.68 + 7.6, "+1.0 mV", ha="center", fontsize=8.8, color=ENGON, fontweight="bold")
    arrow(ax, (ix - 9.7, by + bh * 0.30), (bx + bw + 0.9, by + bh * 0.30), INH, lw=2.2, style="-[", ms=9, ls="--")
    numbered(ax, 116, by + bh * 0.30 - 3.8, 4, INH)
    ax.text(116, by + bh * 0.30 - 7.6, "−4.0 mV", ha="center", va="top", fontsize=8.8, color=INH, fontweight="bold")
    steps = [(PIXON, 1, "Pixels fire", "The lit pixels spike at 100 Hz. Their synapses onto the 8 neurons are strong (up to 1.2 mV), so the neurons are pushed past 10 mV."),
             (ENGON, 2, "Neurons fire together", "Neurons that fire excite the others in the engram (binding, +1.5 mV), so even part of an engram brings in the rest."),
             (ENGON, 3, "They excite the pool", "Every engram neuron excites all 12 inhibitory neurons (+1.0 mV): the more an engram fires, the more the pool does."),
             (INH, 4, "The pool inhibits", "The pool inhibits all 48 engram neurons (−4.0 mV). The engram driven hardest keeps firing; weakly driven ones fall silent."),
             (MOD, 5, "Learning stops at 36 s", "The receptor scales the association synapses' STDP by max(0, 1 − c). With the gate firing, c ≥ 1: the weights stay as trained.")]
    for k, (c, n, t, d) in enumerate(steps):
        x = 2 + k * 29.4
        ax.add_patch(FancyBboxPatch((x, -3.2), 27.4, 14.4, boxstyle="round,pad=0.3,rounding_size=1", fc="white", ec=c, lw=1.3, zorder=1))
        numbered(ax, x + 2.4, 9.0, n, c)
        ax.text(x + 5.2, 9.0, t, ha="left", va="center", fontsize=8.8, fontweight="bold", color=INK)
        ax.text(x + 1.2, 6.2, "\n".join(textwrap.wrap(d, 34)), ha="left", va="top", fontsize=7.1, color=INK)
    save(fig, "engram-detail.png")


# ---------- 3. the gate, step by step ----------
def gate_mechanism():
    fig, ax = plt.subplots(figsize=(14, 6.8)); ax.set_xlim(0, 150); ax.set_ylim(-4, 68); ax.axis("off"); ax.set_aspect("equal")
    ax.text(75, 65, "How the gate switches learning off", ha="center", fontsize=16, fontweight="bold", color=INK)
    y0 = 46
    # 1. the gate source: pulses every 50 ms from 36 s
    ax.add_patch(FancyBboxPatch((2, y0 - 9), 26, 22, boxstyle="round,pad=0.4,rounding_size=1.2", fc="white", ec=MOD, lw=1.3))
    ax.text(15, y0 + 10.4, "gate source", ha="center", fontsize=10, fontweight="bold", color=MOD)
    ax.text(15, y0 + 8.4, "periodic, 10 mV,\nevery 50 ms, from 36 s", ha="center", va="top", fontsize=7, color=INK)
    ax.plot([4, 26], [y0 - 4, y0 - 4], color=INK, lw=0.8)
    for k in range(7):
        x = 10 + k * 2.6
        ax.plot([x, x], [y0 - 4, y0 + 2.5], color=MOD, lw=1.8)
    ax.plot([10, 10], [y0 - 5, y0 - 4], color=INK, lw=0.8); ax.text(10, y0 - 5.6, "36 s", ha="center", va="top", fontsize=7, color=INK)
    numbered(ax, 4.6, y0 + 10.4, 1, MOD)
    arrow(ax, (28.6, y0 + 1), (37.5, y0 + 1), MOD, lw=2, ms=12)
    # 2. the gate neuron
    gate_neuron(ax, 42, y0 + 1, r=4)
    ax.text(42, y0 - 6, "gate neuron\nthreshold 5 mV", ha="center", va="top", fontsize=8, color=INK)
    numbered(ax, 42, y0 + 7.8, 2, MOD)
    arrow(ax, (46.4, y0 + 1), (55.5, y0 + 1), MOD, lw=2, ms=12, ls=(0, (4, 2.5)))
    ax.text(51, y0 + 4.2, "release\n+1 per spike", ha="center", va="bottom", fontsize=7, color=MOD, fontweight="bold")
    # 3. the concentration builds up and stays above 1
    cx0, cy0, cw, ch = 56, y0 - 9, 34, 22
    ax.add_patch(FancyBboxPatch((cx0, cy0), cw, ch, boxstyle="round,pad=0.4,rounding_size=1.2", fc=MODFILL, ec=MOD, lw=1.3))
    ax.text(cx0 + cw / 2, cy0 + ch - 1.6, "consolidate concentration c", ha="center", fontsize=9.5, fontweight="bold", color=MOD)
    ax.text(cx0 + cw / 2, cy0 + ch - 4.2, "clears with τ = 500 ms; reaches every neuron", ha="center", fontsize=7, color=INK)
    ts = np.linspace(0, 0.8, 800); c = np.zeros_like(ts)
    for k in range(17):
        tk = k * 0.05 + 0.001
        c += np.where(ts >= tk, np.exp(-(ts - tk) / 0.5), 0)
    px = cx0 + 2.5 + ts / 0.8 * (cw - 5); py = cy0 + 2.5 + c / 10 * 11
    ax.plot([cx0 + 2.5, cx0 + cw - 2.5], [cy0 + 2.5 + 1.1] * 2, color="#999", lw=0.8, ls="--")
    ax.text(cx0 + cw - 2.5, cy0 + 2.5 + 1.6, "c = 1", ha="right", fontsize=6.5, color=INK)
    ax.plot(px, py, color=MOD, lw=1.6)
    ax.plot([cx0 + 2.5, cx0 + cw - 2.5], [cy0 + 2.5] * 2, color=INK, lw=0.6)
    numbered(ax, cx0 + 0.2, cy0 + ch + 0.2, 3, MOD)
    arrow(ax, (cx0 + cw + 0.6, y0 + 1), (cx0 + cw + 8.4, y0 + 1), MOD, lw=2, ms=12, ls=(0, (4, 2.5)))
    # 4. the receptor on an engram neuron
    rx = 104
    ax.add_patch(Circle((rx, y0 + 1), 5.2, fc=ENGON, ec="white", lw=1.2, zorder=4))
    ax.text(rx, y0 + 1, "engram\nneuron", ha="center", va="center", fontsize=7.5, color="white", fontweight="bold", zorder=5)
    ax.add_patch(FancyBboxPatch((rx - 12, y0 - 12.8), 24, 5.4, boxstyle="round,pad=0.3,rounding_size=1", fc=MODFILL, ec=MOD, lw=1.3))
    ax.text(rx, y0 - 10.1, "receptor: plasticity_gain −1", ha="center", va="center", fontsize=7, color=INK)
    numbered(ax, rx + 6.8, y0 + 6.2, 4, MOD)
    arrow(ax, (rx + 5.8, y0 + 1), (114.5, y0 + 1), MOD, lw=2, ms=12)
    # 5. the STDP scale: before and after
    sx = 116
    for k, (lab, val, col, txt) in enumerate([("before 36 s: c = 0", "STDP × 1", ENGON, "learning as normal"),
                                              ("from 36 s: c ≥ 1", "STDP × 0", INH, "weights frozen")]):
        yy = y0 + 4 - k * 11
        ax.add_patch(FancyBboxPatch((sx, yy - 3.6), 31, 8.6, boxstyle="round,pad=0.3,rounding_size=1", fc="white", ec=col, lw=1.4))
        ax.text(sx + 1.4, yy + 2.6, lab, ha="left", va="center", fontsize=7.6, color=INK)
        ax.text(sx + 1.4, yy - 0.9, val, ha="left", va="center", fontsize=11, fontweight="bold", color=col)
        ax.text(sx + 29.6, yy - 0.9, txt, ha="right", va="center", fontsize=7.6, color=INK)
    ax.text(sx + 15.5, y0 + 14.5, "max(0, 1 − c)", ha="center", fontsize=10, fontweight="bold", color=MOD)
    numbered(ax, sx + 2.2, y0 + 14.5, 5, MOD)
    steps = [(1, "The source", "From 36 s, when the teacher stops, a periodic source in every input file sends 10 mV to the gate every 50 ms."),
             (2, "The gate fires", "Each pulse takes the gate over its 5 mV threshold; on each spike it releases 1 unit of \"consolidate\"."),
             (3, "c builds up", "Each release adds 1 and decays with 500 ms. The first spike takes c to 1; from the second on it stays above 1, rising to about 10."),
             (4, "The receptor", "Every engram neuron has a receptor for it. Its only effect is on plasticity: firing is unchanged."),
             (5, "Learning off", "STDP changes on the engram's incoming synapses are multiplied by max(0, 1 − c): 1 before 36 s, 0 after.")]
    for k, (n, t, d) in enumerate(steps):
        x = 2 + k * 29.4
        ax.add_patch(FancyBboxPatch((x, -3.2), 27.4, 17, boxstyle="round,pad=0.3,rounding_size=1", fc="white", ec=MOD, lw=1.3, zorder=1))
        numbered(ax, x + 2.4, 11.6, n, MOD)
        ax.text(x + 5.2, 11.6, t, ha="left", va="center", fontsize=8.8, fontweight="bold", color=INK)
        ax.text(x + 1.2, 8.8, "\n".join(textwrap.wrap(d, 34)), ha="left", va="top", fontsize=7.2, color=INK)
    ax.text(75, 21.5, "Reading the diagram: a neuron with no synapses switches learning off for the whole network, through a modulator and a receptor.",
            ha="center", fontsize=8.6, style="italic", color=INK)
    save(fig, "gate-mechanism.png")


# ---------- 4. the learning rule, before and after 36 s ----------
def stdp_window():
    fig, axs = plt.subplots(1, 2, figsize=(12, 4.2), sharey=True, gridspec_kw={"width_ratios": [1.35, 1]})
    dt = np.linspace(-80, 80, 801); w = np.where(dt > 0, 0.02 * np.exp(-dt / 20), -0.012 * np.exp(dt / 20))
    ax = axs[0]
    ax.axhline(0, color="#444", lw=1); ax.axvline(0, color="#999", lw=0.8, ls=":")
    ax.fill_between(dt[dt > 0], w[dt > 0], color=ENGON, alpha=.35, label="pixel spikes BEFORE the engram neuron: strengthen (+0.02, 20 ms)")
    ax.fill_between(dt[dt < 0], w[dt < 0], color=INH, alpha=.35, label="pixel spikes AFTER the engram neuron: weaken (−0.012, 20 ms)")
    ax.plot(dt, w, color=INK, lw=1.6)
    ax.set_xlabel("t(engram neuron spike) − t(pixel spike), ms"); ax.set_ylabel("change in weight (mV)")
    ax.set_title("Training, 0–36 s: stdp_hard, scale 1", fontweight="bold")
    ax.legend(fontsize=7.5, loc="upper left", frameon=False)
    ax.set_ylim(-0.016, 0.030); ax.grid(alpha=.25)
    ax = axs[1]
    ax.axhline(0, color="#444", lw=1); ax.axvline(0, color="#999", lw=0.8, ls=":")
    ax.plot(dt, w, color=GREY, lw=1.2, ls="--")
    ax.plot(dt, np.zeros_like(dt), color=MOD, lw=2.4)
    ax.set_xlabel("t(engram neuron spike) − t(pixel spike), ms")
    ax.set_title("From 36 s: the same rule × max(0, 1 − c) = 0", fontweight="bold")
    ax.text(78, -0.0105, "With the gate firing, c ≥ 1, so every change\nis multiplied by 0 (gold line): pairings from\nrecall or noise no longer move the weights.\nDashed: the rule during training.", ha="right", va="bottom", fontsize=8, color=INK)
    ax.grid(alpha=.25)
    plt.tight_layout()
    save(fig, "stdp-window.png", tight=False)


if __name__ == "__main__":
    overview(); engram_detail(); gate_mechanism(); stdp_window()
    print("wrote diagrams to", os.path.abspath(IMG))
