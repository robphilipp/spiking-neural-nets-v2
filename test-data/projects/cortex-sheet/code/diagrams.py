"""The diagrams of docs/explained.md: python3 diagrams.py. They are drawings, not measurements."""
import os

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

FIGURES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "docs", "figures")
COLORS = {"A": "#1f5fb4", "B": "#e07b1f", "C": "#2ca05a"}
GRAY, RED = "#8a8a8a", "#c0392b"
plt.rcParams.update({"font.size": 10, "axes.titlesize": 11, "axes.spines.top": False, "axes.spines.right": False})


def save(fig, name):
    fig.savefig(os.path.join(FIGURES, f"explained-{name}.png"), dpi=140, facecolor="white")
    plt.close(fig)


def blank(a, x, y, title=""):
    a.set(xlim=(0, x), ylim=(0, y), aspect="equal")
    a.axis("off")
    a.set_title(title, loc="left")


def group(a, k, x, y, r=.55, on=True):
    a.add_patch(plt.Circle((x, y), r, fc=COLORS[k] if on else "white", ec=COLORS[k], lw=2, zorder=3))
    a.text(x, y, k, ha="center", va="center", color="white" if on else COLORS[k], fontsize=14, weight="bold", zorder=4)


def arrow(a, start, end, width=2, color="#444444", bend=0., gap=22, head="-|>"):
    a.annotate("", end, start, arrowprops=dict(arrowstyle=head, lw=width, color=color, shrinkA=gap, shrinkB=gap, mutation_scale=10 + 3 * width,
                                               connectionstyle=f"arc3,rad={bend}"), zorder=2)


def bump(t, start, end, height, rise=.08, fall=.12):
    return height / (1 + np.exp(-(t - start) / rise * 2)) / (1 + np.exp((t - end) / fall * 2))


def lap():
    fig, ax = plt.subplots(1, 3, figsize=(13, 3.7), layout="constrained", width_ratios=[1, 1.5, 1.5])
    a = ax[0]
    blank(a, 6, 6, "One lap: once around the loop")
    at = {"A": (3, 4.6), "B": (4.6, 1.7), "C": (1.4, 1.7)}
    for k, p in at.items():
        group(a, k, *p)
    for k, n in ("AB", "BC", "CA"):
        arrow(a, at[k], at[n], 2.5, bend=-.25)
    a = ax[1]
    for i in range(9):
        k = "ABC"[i % 3]
        a.add_patch(plt.Rectangle((i * .1, .08), .1, .84, fc=COLORS[k], ec="white"))
        a.text(i * .1 + .05, .5, k, color="white", ha="center", va="center", weight="bold")
    for i in range(3):
        a.annotate("", (i * .3 + .005, 1.12), (i * .3 + .295, 1.12), arrowprops=dict(arrowstyle="<->", color="#444444"))
        a.text(i * .3 + .15, 1.2, f"lap {i + 1}", ha="center")
    a.set(xlim=(0, .9), ylim=(0, 1.45), yticks=[], xlabel="s")
    a.spines["left"].set_visible(False)
    a.set_title("In training: the sheet is led around", loc="left")
    a = ax[2]
    t = np.linspace(0, 3.2, 700)
    for i in range(-2, 11):
        k = "ABC"[i % 3]
        a.plot(t, 2 + bump(t, i * .36, i * .36 + .34, 15), c=COLORS[k], lw=1.8)
    a.set(xlim=(0, 3.2), ylim=(0, 20), xlabel="s", ylabel="spikes/s per cell", yticks=[0, 10, 20])
    a.set_title("Afterwards: does it go around by itself?", loc="left")
    save(fig, "lap")


def groups():
    rng = np.random.default_rng(3)
    p = rng.uniform(.3, 9.7, (170, 2))
    p = p[np.argsort(np.hypot(*(p - 5).T))]
    own = rng.permutation(60)[:16]
    fig, ax = plt.subplots(1, 2, figsize=(10.5, 5), layout="constrained")
    pairs = [(i, j) for i in own for j in own if i < j and np.hypot(*(p[i] - p[j])) < 3.4]
    for a, title, width, color in zip(ax, ("Before training: only a list of cells", "After training: a unit"), (.5, 2.4), ("#bbbbbb", COLORS["A"])):
        blank(a, 10, 10, title)
        a.add_patch(plt.Rectangle((0, 0), 10, 10, fc="#fafafa", ec="#cccccc", zorder=0))
        for i, j in pairs:
            a.plot(*p[[i, j]].T, c=color, lw=width, alpha=.8, zorder=1)
        a.scatter(*p.T, s=26, c="#cfcfcf", zorder=2)
        a.scatter(*p[own].T, s=60, c=COLORS["A"], zorder=3)
    fig.text(.5, -.03, "Blue: the cells of a group (300 in the sheet), scattered among others. Lines: connections between them.", ha="center", color="#444444")
    fig.savefig(os.path.join(FIGURES, "explained-group.png"), dpi=140, facecolor="white", bbox_inches="tight")
    plt.close(fig)


def turns():
    fig, ax = plt.subplots(1, 2, figsize=(13, 4), layout="constrained", width_ratios=[1, 1.6])
    a = ax[0]
    blank(a, 8, 5.6, "Competition")
    group(a, "A", 1.5, 4.2)
    group(a, "B", 6.5, 4.2, on=False)
    a.add_patch(plt.Circle((4, 1.4), .8, fc=RED, ec=RED, zorder=3))
    a.text(4, 1.4, "inhibitory\ncells", color="white", ha="center", va="center", fontsize=8.5, zorder=4)
    arrow(a, (1.5, 4.2), (4, 1.4), 3, COLORS["A"], gap=25)
    arrow(a, (4, 1.4), (6.5, 4.2), 3, RED, gap=27, head="|-|,widthA=0,widthB=.5")
    a.text(1.4, 2.5, "excites", ha="right", color=COLORS["A"])
    a.text(5.7, 2.5, "quiets", color=RED)
    a.text(1.5, 5.05, "active", ha="center")
    a.text(6.5, 5.05, "kept quiet", ha="center")
    a = ax[1]
    t = np.linspace(0, 3, 800)
    for i in range(5):
        k = "AB"[i % 2]
        a.plot(t, 3 + bump(t, .05 + i * .7, .72 + i * .7, 17, .1, .1), c=COLORS[k], lw=2)
        if i < 4:
            a.text(.4 + i * .7, 21.4, f"{k}'s turn", color=COLORS[k], ha="center")
    a.annotate("A tires,\ninhibition eases,\nB takes over", (.78, 11), (1.42, 23.6), arrowprops=dict(arrowstyle="->", color="#444444"), fontsize=9)
    a.set(xlim=(0, 2.9), ylim=(0, 29), xlabel="s", ylabel="spikes/s per cell", yticks=[0, 10, 20])
    a.set_title("Tiredness ends a turn", loc="left")
    save(fig, "turns")


def links():
    fig, ax = plt.subplots(1, 2, figsize=(12, 3.9), layout="constrained", width_ratios=[1.3, 1])
    a = ax[0]
    for i, k in enumerate("AB"):
        a.add_patch(plt.Rectangle((i * 80, 1.6 - i), 100, .7, fc=COLORS[k], ec="none", alpha=.9))
        a.text(i * 80 + 50, 1.95 - i, f"{k} activated", color="white", ha="center", va="center", weight="bold")
    a.annotate("A before B:\nA to B grows", (90, 1.33), (112, 2.0), arrowprops=dict(arrowstyle="->", color="#444444"))
    a.set(xlim=(0, 200), ylim=(.4, 2.6), yticks=[], xlabel="ms")
    a.spines["left"].set_visible(False)
    a.set_title("Training, once a second, 35 times", loc="left")
    a = ax[1]
    blank(a, 8, 4.4, "The two links after training")
    group(a, "A", 1.4, 2.1)
    group(a, "B", 6.6, 2.1)
    arrow(a, (1.4, 2.1), (6.6, 2.1), 6.6, COLORS["A"], bend=-.3)
    arrow(a, (6.6, 2.1), (1.4, 2.1), 2, COLORS["B"], bend=-.3)
    a.text(4, 3.35, "3.3 mV", ha="center", color=COLORS["A"], weight="bold")
    a.text(4, .75, "1 mV", ha="center", color=COLORS["B"], weight="bold")
    save(fig, "links")


def shadow():
    fig, ax = plt.subplots(1, 2, figsize=(12, 3.7), layout="constrained")
    t = np.linspace(-.1, 1.2, 800)
    a = ax[0]
    a.axvspan(0, .1, color="#dddddd", lw=0)
    a.plot(t, 3 + bump(t, .01, .11, 97, .015, .04), c=COLORS["A"], lw=2, label="A")
    a.plot(t, 3 + bump(t, .1, .36, 24, .04, .12), c=COLORS["B"], lw=2, label="B")
    a.set(xlim=(-.1, 1.2), ylim=(0, 108), xlabel="s", ylabel="spikes/s per cell")
    a.annotate("A jumps up first,\nB follows", (.2, 27), (.34, 60), arrowprops=dict(arrowstyle="->", color="#444444"))
    a.set_title("A woken from outside (gray): the call works", loc="left")
    a.legend(frameon=False)
    a = ax[1]
    a.plot(t, 1.5 + bump(t, .3, .8, 5, .2, .2), c=COLORS["A"], lw=2)
    a.plot(t, 3 + bump(t, .3, .8, 14, .2, .2), c=COLORS["B"], lw=2)
    a.set(xlim=(-.1, 1.2), ylim=(0, 22), xlabel="s")
    a.annotate("both rise together,\nB wins, A never gets a turn", (.52, 6.6), (.62, 19), arrowprops=dict(arrowstyle="->", color="#444444"))
    a.set_title("Left alone: A is B's shadow (other scale)", loc="left")
    save(fig, "shadow")


def balance():
    fig = plt.figure(figsize=(13, 5.6), layout="constrained")
    grid = fig.add_gridspec(2, 3, height_ratios=[1.5, 1])
    t = np.linspace(0, 3, 900)
    at = {"A": (3, 4.3), "B": (4.9, 1.4), "C": (1.1, 1.4)}
    first = None
    for i, (title, width) in enumerate((("Links too strong: all together", 7), ("In between: around the loop", 2.6), ("Links too weak: turns in no order", .5))):
        a = fig.add_subplot(grid[0, i])
        blank(a, 6, 5.3, title)
        for k, p in at.items():
            group(a, k, *p, r=.45 if i == 0 else .62)
        for k, n in ("AB", "BC", "CA"):
            arrow(a, at[k], at[n], width, bend=-.2, gap=24)
        a = first = fig.add_subplot(grid[1, i], sharey=first)
        if i == 0:
            wave = np.sin(t * 5) * 1.2 + np.sin(t * 11.3) * .6
            for j, k in enumerate("ABC"):
                a.plot(t, 8 + j * .8 + wave, c=COLORS[k], lw=1.8)
        else:
            order = "ABCABCABC" if i == 1 else "ABACBCBAB"
            for j, k in enumerate(order):
                a.plot(t, 2 + bump(t, j * .36, j * .36 + .34, 14), c=COLORS[k], lw=1.8)
        a.set(xlim=(.1, 2.9), ylim=(0, 21), xlabel="s", yticks=[0, 10, 20], ylabel="spikes/s" if i == 0 else "")
    save(fig, "balance")


def rest():
    fig, a = plt.subplots(figsize=(12, 3.1), layout="constrained")
    blank(a, 24, 5.6)
    steps = (("1. Groups", "each alone,\n42 s", "strong groups,\nturns in no order"), ("2. Order", "three fast laps,\n1 s", "directed links,\nbut one group ahead"),
             ("3. Rest", "no cues, only slow\nbalancing, 20 s", "all go the trained way,\nbut waves are tiny"))
    for i, (head, what, result) in enumerate(steps):
        x = .4 + i * 8.1
        a.add_patch(plt.Rectangle((x, 2.5), 6.4, 2.8, fc=("#e8eef8", "#fdf0e4", "#eef7f0")[i], ec="#999999", ls="-"))
        a.text(x + 3.2, 4.7, head, ha="center", weight="bold")
        a.text(x + 3.2, 3.5, what, ha="center", va="center")
        a.text(x + 3.2, 1.3, result, ha="center", va="center", color="#444444")
        if i < 2:
            a.annotate("", (x + 8.0, 3.9), (x + 6.5, 3.9), arrowprops=dict(arrowstyle="-|>", lw=2, color="#444444"))
    save(fig, "rest")


if __name__ == "__main__":
    for draw in (lap, groups, turns, links, shadow, balance, rest):
        draw()
