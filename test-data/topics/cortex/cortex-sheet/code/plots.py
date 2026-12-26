"""The figures of docs/notes.md: python3 plots.py states|border|kick|memory|completion|emergence|holding|lessons|calls|quiet|loop|made WORKDIR (after studies.py, with the same WORKDIR)."""
import os
import re
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

import sheet as S
import studies

DOCS = os.path.join(S.HERE, "..", "docs")
plt.rcParams.update({"font.size": 9, "axes.titlesize": 10, "axes.spines.top": False, "axes.spines.right": False})


def states(work):
    fig, ax = plt.subplots(3, 7, figsize=(14, 7), width_ratios=[4.2] + [1.25] * 6, layout="constrained")
    for r, (name, ee) in enumerate(studies.STATES):
        d = np.load(os.path.join(work, f"state-{name}.npz"))
        t, who, xy = d["t"], d["who"].astype(int), dict(x=d["x"], y=d["y"])
        k = who < S.N_EXC
        t, who = t[k], who[k]
        a = ax[r, 0]
        m = (t >= 5) & (t < 6)
        a.scatter(t[m] - 5, xy["x"][who[m]] / 1000, s=.8, c="k", lw=0)
        a.set(xlim=(0, 1), ylim=(0, 2), ylabel="place across the sheet (mm)")
        a.set_title(f"{name}: excitation {ee} mV", loc="left")
        # A typical event: for waves, one that crosses much of the sheet in one direction.
        e = studies.events(d["t"], d["who"].astype(int), xy, 1, 16)
        score = e[:, 1] * np.nan_to_num(e[:, 3]) if name != "irregular" else -np.abs(e[:, 1] - np.median(e[:, 1]))
        at = e[np.argmax(score), 0]
        for i in range(6):
            b, lo = ax[r, i + 1], at - .015 + i * .005
            q = who[(t >= lo) & (t < lo + .005)]
            b.scatter(xy["x"][q] / 1000, xy["y"][q] / 1000, s=3, c="#1f5fb4", lw=0)
            b.set(xlim=(0, 2), ylim=(0, 2), xticks=[], yticks=[], aspect="equal")
            b.spines[["top", "right"]].set_visible(True)
            b.set_title(f"{i * 5}-{i * 5 + 5} ms", fontsize=8)
    ax[2, 0].set_xlabel("seconds")
    fig.suptitle("Left: every spike of the excitatory cells in one second. Right: the sheet from above during one peak, 5 ms per picture")
    fig.savefig(os.path.join(DOCS, "figures", "states.png"), dpi=140)


def rows(part):
    for line in open(os.path.join(DOCS, "data", part + ".txt")):
        if "| E" in line or "s E" in line:
            g = lambda p: float(re.search(p, line)[1])
            yield line, dict(exc=g(r"E +([\d.]+)"), lv=g(r"LV ([\d.nan]+)"), near=g(r"corr (\S+)"))


def border(work):
    fig, ax = plt.subplots(1, 3, figsize=(14, 3.8), layout="constrained")
    b = [(float(l.split()[0]), float(l.split()[1]), m) for l, m in rows("border")]
    for ie, c in ((2.5, "#e07b1f"), (5, "#1f5fb4"), (10, "#111111")):
        x = sorted([(e, m) for e, i, m in b if i == ie], key=lambda v: v[0])
        for a, key in ((ax[0], "exc"), (ax[1], "near")):
            a.plot([e for e, _ in x], [m[key] for _, m in x], "-o", c=c, label=f"{ie:g} mV")
    ax[0].set(xlabel="excitation between excitatory cells (mV)", ylabel="Hz", title="Rate of the excitatory cells", ylim=(0, None))
    ax[1].set(xlabel="excitation between excitatory cells (mV)", ylabel="correlation", title="How much nearby cells fire together")
    ax[0].legend(title="inhibition", frameon=False)
    by = {}
    for l, m in rows("learn"):
        by.setdefault(l.split("|")[0], []).append(m["exc"])
    for (k, v), c in zip(by.items(), ("#e07b1f", "#2ca05a", "#1f5fb4", "#111111")):
        ax[2].plot(np.arange(5, 5 + 10 * len(v), 10), v, "-o", c=c, label=" ".join(k.split()[:-2]))
    ax[2].axhline(4, c="#999", lw=1, ls=":")
    ax[2].set(xlabel="seconds", ylabel="Hz", title="Badly set sheets with both rules on (dotted: target)", ylim=(0, None))
    ax[2].legend(title="starts with", frameon=False, loc="center left", bbox_to_anchor=(1, .5))
    fig.savefig(os.path.join(DOCS, "figures", "border.png"), dpi=140)


def kick(work):
    """Rates that differ, the answer to a kick, and what learning does to the differences."""
    fig, ax = plt.subplots(2, 3, figsize=(14, 7.4), layout="constrained")
    for spread, c in ((0, "#999999"), (3, "#1f5fb4")):
        d = np.load(os.path.join(work, f"het-0.9-{spread}.npz"))
        n = np.bincount(d["who"][d["t"] >= 1], minlength=S.N_EXC)[:S.N_EXC] / 8
        ax[0, 0].hist(n[n > 0], np.geomspace(.1, 60, 28), histtype="stepfilled", alpha=.6, color=c,
                      label="all cells alike" if not spread else "thresholds differ (SD 3 mV)")
    ax[0, 0].set(xscale="log", xlabel="rate of a cell (Hz, log scale)", ylabel="cells", title="Rates of the excitatory cells (waves)")
    ax[0, 0].legend(frameon=False)
    cells, far = studies.spot(work)
    edges = np.arange(-40, 101, 2)
    for a, (state, ee) in zip((ax[0, 1], ax[0, 2], ax[1, 0]), studies.STATES):
        t, who, _ = studies.kicked(work, state, ee, cells)
        m = (who < S.N_EXC)
        tt, dist = t[m] * 1000, far[who[m]]
        for (lo, hi), c in zip(studies.RINGS[1:], ("#111111", "#1f5fb4", "#2ca05a", "#e07b1f")):
            k = (dist >= lo) & (dist < hi)
            h = sum(np.histogram(tt[k], q + edges)[0] for q in studies.KICKS) / len(studies.KICKS)
            h = h / ((far[:S.N_EXC] >= lo) & (far[:S.N_EXC] < hi)).sum() / .002
            a.plot(edges[:-1] + 1, h, c=c, lw=1.3, label=f"{lo / 1000:g}-{hi / 1000:g} mm")
        a.axvline(0, c="#999", lw=1, ls=":")
        a.set(xlabel="ms after the kick", ylabel="Hz", title=f"Around the kicked cells: {state}", ylim=(0, None))
    ax[0, 1].legend(title="distance", frameon=False)
    for (state, ee), c in zip(studies.STATES[:2], ("#e07b1f", "#1f5fb4")):
        t, who, _ = studies.kicked(work, state, ee, cells)
        before, fired = studies.answers(t, who, far)
        ax[1, 1].scatter(before, fired, s=16, c=c, label=state)
    ax[1, 1].set(xlabel="firing within 0.5 mm in the 30 ms before (Hz)", ylabel="spikes per kicked cell within 4 ms",
                 title="The answer depends on what came before", ylim=(-.03, None))
    ax[1, 1].legend(frameon=False)
    by = {}
    for line in open(os.path.join(DOCS, "data", "level.txt")):
        if line[0] != "#":
            v = line.split("|")
            by.setdefault(v[0].strip(), []).append(float(v[-1].split()[0]))
    for (rule, v), c in zip(by.items(), ("#1f5fb4", "#2ca05a", "#111111")):
        ax[1, 2].plot(np.arange(5, 5 + 10 * len(v), 10), v, "-o", c=c, label={"inhibition": "inhibition learns", "scaling": "excitation is scaled"}.get(rule, rule))
    ax[1, 2].set(xlabel="seconds", ylabel="SD of ln(rate)", title="How much the rates differ while the sheet learns", ylim=(0, None))
    ax[1, 2].legend(frameon=False)
    fig.savefig(os.path.join(DOCS, "figures", "kick.png"), dpi=140)


def table(part):
    return [line.rstrip("\n") for line in open(os.path.join(DOCS, "data", part + ".txt")) if line[0] != "#"]


def memory(work):
    """Own targets, and what a trained pattern leaves behind."""
    fig, ax = plt.subplots(2, 2, figsize=(12, 7.6), layout="constrained")
    at = np.arange(5, 40, 10)
    ax[0, 0].plot(at, [float(l.split("|")[-1].split()[0]) for l in table("level") if l.startswith("both")], "-o", c="#111111", label="4 Hz for every cell")
    ax[0, 0].plot(at, [float(l.split("|")[-1].split()[0]) for l in table("own")], "-o", c="#1f5fb4", label="a target for each group, 4 Hz on average")
    ax[0, 0].set(xlabel="seconds of learning (both rules)", ylabel="SD of ln(rate)", title="Do the rates stay different?", ylim=(0, 1.1))
    ax[0, 0].legend(frameon=False)
    runs = ["before", "none", "right", "left", "right-bursts", "left-bursts"]
    names = ["before\nlearning", "no\npattern", "right", "left", "right,\nbursts", "left,\nbursts"]
    x = np.arange(len(runs))
    t = {l.split("|")[0].strip(): l for l in table("traces")}
    get = lambda l, p: float(re.search(p + r" (-?[\d.]+)", l)[1])
    for k, (p, c) in enumerate((("to the right", "#e07b1f"), ("to the left", "#1f5fb4"))):
        ax[0, 1].bar(x + (k - .5) * .36, [get(t[n], p) for n in runs], .34, color=c, label=p)
    ax[0, 1].plot(x, [get(t[n], "mean") for n in runs], "_", c="#111", ms=34, label="mean of the sheet")
    ax[0, 1].set(xticks=x, xticklabels=names, ylabel="mV", title="Synapses from each spot to the next", ylim=(0, 1.45))
    ax[0, 1].legend(frameon=False, ncols=3, loc="upper left")
    r = {l.split("|")[0].strip(): l for l in table("recall") if "free" not in l}
    for k, (p, c) in enumerate((("right", "#e07b1f"), ("left", "#1f5fb4"))):
        ax[1, 0].bar(x + (k - .5) * .36, [get(r[n], rf"\| {p}" if p == "right" else ", left") for n in runs], .34, color=c, label=f"the spot on the {p}")
    ax[1, 0].set(xticks=x, xticklabels=names, ylabel="spikes per cell, 2-12 ms", title="Only the middle spot is kicked: who answers?")
    ax[1, 0].legend(frameon=False, loc="upper left")
    f = {l.split("|")[0].strip(): l for l in table("recall") if "free" in l}
    runs = ["before", "none", "shuffled", "shuffled-alike"]
    share = [np.divide(*map(int, re.search(r"direction (\d+) of (\d+)", f[n]).groups())) * 100 for n in runs]
    ax[1, 1].bar(range(4), share, .55, color=["#999999", "#1f5fb4", "#2ca05a", "#2ca05a"])
    ax[1, 1].set(xticks=range(4), xticklabels=["before\nlearning", "after", "after, weights\nshuffled", "shuffled among\nsenders alike"],
                 ylabel="% of peaks", title="Peaks that move in one direction, without a pattern")
    fig.savefig(os.path.join(DOCS, "figures", "memory.png"), dpi=140)


def completion(work):
    """Groups that hold together: weights, and what the rest of a group does when half of it is activated."""
    fig, ax = plt.subplots(2, 2, figsize=(12, 8), layout="constrained")
    m = studies.group_weights(work, os.path.join(work, "train-groups.weights"))
    a = ax[0, 0]
    im = a.imshow(m, cmap="Blues", vmin=0, vmax=1.3)
    for i in range(4):
        for j in range(4):
            a.text(j, i, f"{m[i, j]:.2f}", ha="center", va="center", color="white" if m[i, j] > .8 else "#111")
    names = ["A", "B", "C\n(untrained)", "all other"]
    a.set(xticks=range(4), xticklabels=names, yticks=range(4), yticklabels=names, xlabel="from", ylabel="onto", title="Mean excitatory weight after training (mV)")
    a.spines[:].set_visible(False)
    fig.colorbar(im, ax=a, shrink=.8)
    g, n = studies.groups(work), studies.GROUP_SIZE // 2
    look = (("cued half of A", g["A"][:n], "#999999"), ("rest of A", g["A"][n:], "#1f5fb4"), ("B", g["B"], "#e07b1f"), ("C (untrained)", g["C"], "#2ca05a"))
    d = np.load(os.path.join(work, "cue-groups-0.5.npz"))
    y = 0
    for label, cells, c in look:
        for q in cells[:75]:
            t = d["t"][(d["who"] == q)] - 10.5
            t = t[(t > -.1) & (t < .3)] * 1000
            ax[0, 1].plot(t, np.full(len(t), y), "|", c=c, ms=3, mew=.8)
            y += 1
    ax[0, 1].axvspan(0, 100, color="#eee", zorder=0)
    ax[0, 1].set(xlabel="ms after the start of the cue", ylabel="75 cells of each", title="One cue to half of A, after training", yticks=[], xlim=(-100, 300))
    for k, (label, _, c) in enumerate(look):
        ax[0, 1].text(298, 75 * k + 37, label, color=c, ha="right", va="center", bbox=dict(fc="white", ec="none", alpha=.8))
    edges = np.arange(-50, 251, 10)
    for file, ls, when in (("before", ":", "before"), ("groups", "-", "after")):
        d = np.load(os.path.join(work, f"cue-{file}-0.5.npz"))
        for k, (label, c) in enumerate((("rest of the group", "#1f5fb4"), ("the other group", "#e07b1f"), ("untrained", "#2ca05a"))):
            h = 0
            for i in range(2 * studies.CUE_COUNT):
                own, other = "AB" if i % 2 == 0 else "BA"
                cells = (g[own][n:], g[other], g["C"])[k]
                h = h + np.histogram((d["t"][np.isin(d["who"], cells)] - .5 - .5 * i) * 1000, edges)[0] / len(cells) / .01
            ax[1, 0].plot(edges[:-1] + 5, h / (2 * studies.CUE_COUNT), ls, c=c, label=f"{label}, {when}")
    ax[1, 0].axvspan(0, 100, color="#eee", zorder=0)
    ax[1, 0].set(xlabel="ms after the start of the cue", ylabel="Hz", title="Half of a group is activated: mean of 40 cues", ylim=(0, None), xlim=(-50, 250))
    ax[1, 0].legend(frameon=False)
    rest = {}
    for line in table("complete"):
        name, share = line.split("|")[0].split()
        rest[name, share] = [float(re.search(w + r" ([\d.]+)", line)[1]) for w in ("rest of the group", "other group")]
    runs = [("before", "before\nlearning"), ("none", "learned\nwithout groups"), ("groups", "learned\nthe groups"), ("groups-unscaled", "the same,\nno scaling")]
    for k, (share, c, label) in enumerate((("0.5", "#1f5fb4", "half is activated"), ("0.2", "#6fb1f5", "a fifth is activated"))):
        ax[1, 1].bar(np.arange(4) + (k - .5) * .38, [rest[r, share][0] for r, _ in runs], .36, color=c, label=label)
    for line in table("again"):
        if "seed" in line.split("|")[0] and "rest" in line:
            x = {"before": 0, "groups": 2}[line.split()[0]]
            ax[1, 1].plot(x - .19, float(re.search(r"rest of the group ([\d.]+)", line)[1]), "o", c="#111", ms=5, mfc="none")
    ax[1, 1].plot([], [], "o", c="#111", ms=5, mfc="none", label="other wirings (half)")
    ax[1, 1].set(xticks=range(4), xticklabels=[n for _, n in runs], ylabel="Hz during the cue", title="Rate of the rest of the group")
    ax[1, 1].legend(frameon=False, loc="upper left")
    fig.savefig(os.path.join(DOCS, "figures", "completion.png"), dpi=140)


def emergence(work):
    """Planted groups that light up without a cue: 4 s of one run, and how it depends on the links and on adaptation."""
    fig = plt.figure(figsize=(12, 8), layout="constrained")
    top, bottom = fig.subfigures(2, 1, height_ratios=[1.35, 1])
    a, b = top.subplots(2, 1, sharex=True, height_ratios=[1.5, 1])
    r = studies.go(work, "emerge-0-4-300-20x300-1", 10)
    g = studies.groups(work, studies.BIG)
    look = (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a"))
    for k, (n, c) in enumerate(look):
        for q, cell in enumerate(g[n][:100]):
            t = r[0][(r[1] == cell) & (r[0] >= 4) & (r[0] < 8)]
            a.plot(t, np.full(len(t), 110 * k + q), "|", c=c, ms=1.8, mew=.7)
        a.text(8.03, 110 * k + 50, n + (" (not planted)" if n == "C" else ""), color=c, va="center")
    a.set(yticks=[], ylabel="100 cells of each", title="No cue: planted groups fire in volleys of their own (links 4 mV, with adaptation)")
    h = studies.lightings(work, r, size=studies.BIG)[1]
    x = 1 + .05 * np.arange(len(h["A"])) + .025
    for n, c in look:
        b.plot(x, h[n], c=c, lw=1.6)
    b.axhline(studies.LIT, c="#999", lw=.8, ls=":")
    b.text(4.02, studies.LIT + 1, "lit", color="#777", fontsize=9)
    b.set(xlim=(4, 8), ylim=(0, None), xlabel="s", ylabel="Hz, in 50 ms")
    rows = []
    for line in table("emerge"):
        key, _, lit, corr, _ = [q.strip() for q in line.split("|")]
        ratio, mv, size, tired, seed = key.split()
        rows.append(((ratio, float(mv), size, tired, seed), np.mean([int(q) for q in re.findall(r"lit (\d+)", lit)[:2]]) / 9, float(corr.split()[1])))
    a, b = bottom.subplots(1, 2)
    main = sorted((k[1], n) for k, n, _ in rows if k[0] == "0" and k[2:] == ("300", "20,300", "1"))
    a.plot(*zip(*main), "o-", c="#1f5fb4", label="with adaptation")
    a.plot(*zip(*[(k[1], n) for k, n, _ in rows if k[0] == "0" and k[2] == "300" and k[4] in "23"]), "o", c="#111", mfc="none", label="other wirings")
    a.plot(*zip(*sorted((k[1], n) for k, n, _ in rows if k[0] == "0" and k[3] == "none")), "s--", c="#999", label="without adaptation")
    a.set(xlabel="strength of the links within a group (mV); others about 0.9", ylabel="times lit per second", title="Strong links are needed", ylim=(-.1, None))
    a.legend(frameon=False)
    tired = sorted((0 if k[3] == "none" else float(k[3].split(",")[0]), c) for k, _, c in rows
                   if k[0] == "0" and k[1] == 4 and k[2] == "300" and k[4] == "1" and (k[3] == "none" or k[3].endswith(",300")))
    b.plot(*zip(*tired), "o-", c="#1f5fb4")
    b.set(xlabel="adaptation: charge per spike (mV, over 300 ms)", ylabel="correlation of A and B", ylim=(0, 1), title="Adaptation lets the groups take turns")
    fig.savefig(os.path.join(DOCS, "figures", "emergence.png"), dpi=140)


def holding(work):
    """Planted groups that hold and take turns, by the share of NMDA receptors and the kind of inhibitory cell."""
    fig = plt.figure(figsize=(12, 9), layout="constrained")
    top, bottom = fig.subfigures(2, 1, height_ratios=[1.9, 1])
    g = studies.groups(work, studies.BIG)
    look = (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a"))
    rows = (("integrate", 10, "Inhibitory cells that integrate, slow part 10: volleys"), ("integrate", 60, "Integrate, slow part 60: the groups hold and take turns"),
            ("resonate", 60, "Resonate, slow part 60: the same, more even"))
    for a, (kind, ratio, title) in zip(top.subplots(3, 2, width_ratios=[2.2, 1], sharex="col"), rows):
        d = np.load(os.path.join(work, f"hold-{kind}-{ratio}-6-40-1.npz"))
        t, who = d["t"], d["who"].astype(int)
        for n, c in look:
            for ax, edges in ((a[0], np.arange(0, 10.01, .05)), (a[1], np.arange(6, 6.401, .002))):
                ax.plot(edges[:-1], np.histogram(t[np.isin(who, g[n])], edges)[0] / studies.BIG / (edges[1] - edges[0]), c=c, lw=1.4 if ax is a[0] else 1,
                        label=n + (" (not planted)" if n == "C" else ""))
        a[0].set(ylabel="Hz, in 50 ms", xlim=(0, 10), ylim=(0, None))
        a[0].set_title(title, loc="left", fontsize=10)
        a[1].set(ylabel="Hz, in 2 ms", xlim=(6, 6.4), ylim=(0, None))
        a[1].set_title("0.4 s of it", loc="left", fontsize=10)
        if ratio == 10:
            a[0].legend(frameon=False, ncols=3, loc="upper right", fontsize=9)
    a[0].set_xlabel("s")
    a[1].set_xlabel("s")
    a, b = bottom.subplots(1, 2)
    rows = [line.split("|") for line in table("hold")]
    for kind, c, m in (("integrate", "#1f5fb4", "o-"), ("resonate", "#b4431f", "s--")):
        x = [(int(k[1]), float(q[6].split("time ")[1].split(",")[0]), float(q[5].split("/s")[0])) for q in rows for k in [q[0].split()] if k[0] == kind and k[4] == "1"]
        a.plot([q[0] for q in x], [q[1] for q in x], m, c=c, label=f"inhibitory cells {kind}")
        b.plot([q[0] for q in x], [q[2] for q in x], m, c=c)
    a.axhline(.2, c="#999", lw=.8, ls=":")
    a.text(205, .22, "even", ha="right", color="#777", fontsize=9)
    a.set(xscale="log", ylim=(0, 1), ylabel="spikes in the busiest fifth of the time", title="With a larger slow part the volleys dissolve")
    b.set(xscale="log", ylim=(0, None), ylabel="volleys per second", title="The rhythm within an active group")
    for ax in (a, b):
        ax.set(xlabel="slow part: charge as a multiple of the fast part", xticks=[10, 20, 40, 60, 200], xticklabels=[10, 20, 40, 60, 200])
        ax.minorticks_off()
    a.legend(frameon=False, loc="lower left")
    fig.savefig(os.path.join(DOCS, "figures", "holding.png"), dpi=140)


def lessons(work):
    """Learned groups that take turns without a cue, against the same with fast inhibitory learning and an untrained sheet."""
    fig, ax = plt.subplots(4, 1, figsize=(12, 9.5), layout="constrained", height_ratios=[1, 1, 1, 1.25])
    g = studies.groups(work, studies.BIG)
    look = (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a"))
    for a, (file, title) in zip(ax, (("free-blank", "Untrained"), ("free-slow-h", "Trained, inhibition learns fast: it cancels the groups"),
                                     ("free-slow-l", "Trained, inhibition learns ten times slower: the groups take turns"))):
        d = np.load(os.path.join(work, file + ".npz"))
        edges = np.arange(0, 15.01, .05)
        for n, c in look:
            a.plot(edges[:-1] + .025, np.histogram(d["t"][np.isin(d["who"], g[n])], edges)[0] / studies.BIG / .05, c=c, label=n + (" (never activated)" if n == "C" else ""))
        a.set(ylim=(0, 32), xlim=(0, 15), ylabel="Hz, in 50 ms")
        a.set_title(title + ". No cue, nothing learns", loc="left", fontsize=10.5)
    ax[0].legend(frameon=False, ncols=3, loc="upper right")
    ax[2].set_xlabel("s")
    a = ax[3]
    for k, (n, c) in enumerate(look):
        for q, cell in enumerate(g[n][:100]):
            t = d["t"][(d["who"] == cell) & (d["t"] >= 4) & (d["t"] < 8)]
            a.plot(t, np.full(len(t), 110 * k + q), "|", c=c, ms=2, mew=.7)
        a.text(8.02, 110 * k + 50, n, color=c, va="center")
    a.set(yticks=[], ylabel="100 cells of each", xlim=(4, 8), xlabel="s")
    a.set_title("4 s of the last one", loc="left", fontsize=10.5)
    fig.savefig(os.path.join(DOCS, "figures", "lessons.png"), dpi=140)


def calls(work):
    """Three learned groups: rates after A is activated, by what followed A in training, then after B; and a sheet left alone."""
    fig = plt.figure(figsize=(12, 7), layout="constrained")
    grid = fig.add_gridspec(2, 4, height_ratios=[1.25, 1])
    g, look = studies.trio(work), (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a"))

    def rates(name):
        d = np.load(os.path.join(work, name + ".npz"))
        return d["t"], d["who"]

    first = None
    for i, (cue, course, seeds, title) in enumerate((("A", "AB", (1, 2, 3), "Trained A then B. A activated"), ("A", "AC", (1, 2, 3), "Trained A then C. A activated"),
                                                     ("A", "apart", (1,), "Trained apart. A activated"), ("B", "AB", (1, 2, 3), "Trained A then B. B activated"))):
        a = first = fig.add_subplot(grid[0, i], sharey=first)
        for seed in seeds:
            h = studies.after_cue(work, rates(f"call-{cue}-{course}-{seed}"), g, 20 if cue == "A" else 12, 2000)
            for n, c in look:
                a.plot(np.arange(16) * 50 + 25, h[n].mean(0)[:16], c=c, lw=1.6, label=n if seed == 1 else None)
        a.axvspan(0, 100, color="#dddddd", lw=0)
        a.set(ylim=(0, 32), xlim=(0, 800), xlabel="ms after the start of the cue")
        a.set_title(title, loc="left")
    fig.axes[0].set_ylabel("Hz, mean over the cues")
    fig.axes[0].legend(frameon=False, loc="upper right")
    a = fig.add_subplot(grid[1, :])
    t, who = rates("free-trio-AB-1")
    edges = np.arange(0, 15.01, .05)
    for n, c in look:
        a.plot(edges[:-1] + .025, np.histogram(t[np.isin(who, g[n])], edges)[0] / studies.BIG / .05, c=c)
    a.set(ylim=(0, 32), xlim=(0, 15), xlabel="s", ylabel="Hz, in 50 ms")
    a.set_title("Trained A then B, left alone: B and C take turns, A stays quiet", loc="left")
    fig.savefig(os.path.join(DOCS, "figures", "calls.png"), dpi=140)


def quiet(work):
    """Three learned groups in a sheet left alone: the first of the pair and the one it calls rise and fall together."""
    fig, ax = plt.subplots(3, 1, figsize=(12, 7), layout="constrained", sharex=True, sharey=True)
    g = studies.trio(work)
    for a, (file, title) in zip(ax, (("free-trio-AB-1", "Trained A then B: A follows B's ups and downs, lower"), ("free-trio-AC-1", "Trained A then C: A follows C, lower"),
                                     ("quiet-BA-1-none", "Trained B then A: now B is the lower one"))):
        d = np.load(os.path.join(work, file + ".npz"))
        edges = np.arange(0, 16.01, .05)
        for n, c in (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a")):
            h = np.histogram(d["t"][np.isin(d["who"], g[n])], edges)[0] / studies.BIG / .05
            a.plot(edges[2:-2] + .025, np.convolve(h, np.ones(4) / 4, "valid"), c=c, label=n)
        a.set(ylim=(0, 32), xlim=(0, 15), ylabel="Hz, over 200 ms")
        a.set_title(title, loc="left")
    ax[0].legend(frameon=False, ncols=3, loc="upper right")
    ax[2].set_xlabel("s")
    fig.savefig(os.path.join(DOCS, "figures", "quiet.png"), dpi=140)


def loop(work):
    """Three groups that learned a loop, left alone: with the learned weights they rise together, with changed ones they go around."""
    fig, ax = plt.subplots(3, 1, figsize=(12, 7), layout="constrained", sharex=True, sharey=True)
    g = studies.trio(work)
    for a, (file, title) in zip(ax, (("ABCA-pairs-1", "Loop A B C, as learned: all three rise together"),
                                     (f"ABCA-pairs-1-{studies.AROUND}", "Loop A B C, stronger groups and weaker links between them: mostly A, B, C, A ..."),
                                     (f"ACBA-pairs-1-{studies.AROUND}", "The same, trained the other way: mostly A, C, B, A ..."))):
        d = np.load(os.path.join(work, f"free-trio-{file}.npz"))
        edges = np.arange(9.9, 20.11, .05)
        for n, c in (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a")):
            h = np.histogram(d["t"][np.isin(d["who"], g[n])], edges)[0] / studies.BIG / .05
            a.plot(edges[2:-2] + .025, np.convolve(h, np.ones(4) / 4, "valid"), c=c, label=n)
        for k, start, end in studies.follow((d["t"], d["who"]), g)[0]:
            if 10 <= (start + end) / 2 < 20:
                a.text((start + end) / 2, 30.5, k, ha="center", color={"A": "#1f5fb4", "B": "#e07b1f", "C": "#2ca05a"}[k], fontsize=8)
        a.set(ylim=(0, 34), xlim=(10, 20), ylabel="Hz, over 200 ms")
        a.set_title(title, loc="left")
    ax[0].legend(frameon=False, ncols=3, loc="upper right")
    ax[2].set_xlabel("s")
    fig.savefig(os.path.join(DOCS, "figures", "loop.png"), dpi=140)


def made(work):
    """A loop learned without changing weights by hand, left alone: in one wiring it goes around faintly, in another one group stays on top."""
    fig, ax = plt.subplots(3, 1, figsize=(12, 7), layout="constrained", sharex=True, sharey=True)
    g = studies.even_trio(work)
    for a, (file, title) in zip(ax, (("free-made-tN-ABC-1", "Learned the groups, then the order. Wiring 1: small waves that go around, A B C"),
                                     ("free-made-tN-ABC-2", "The same lesson, wiring 2: C stays on top"),
                                     ("free-made-20-1.25-42-400-1", "Learned the groups only, wiring 1: turns, but in no order"))):
        d = np.load(os.path.join(work, file + ".npz"))
        edges = np.arange(9.9, 20.11, .05)
        for n, c in (("A", "#1f5fb4"), ("B", "#e07b1f"), ("C", "#2ca05a")):
            h = np.histogram(d["t"][np.isin(d["who"], g[n])], edges)[0] / studies.BIG / .05
            a.plot(edges[2:-2] + .025, np.convolve(h, np.ones(4) / 4, "valid"), c=c, label=n)
        a.set(ylim=(0, 28), xlim=(10, 20), ylabel="Hz, over 200 ms")
        a.set_title(title, loc="left")
    ax[0].legend(frameon=False, ncols=3, loc="upper right")
    ax[2].set_xlabel("s")
    fig.savefig(os.path.join(DOCS, "figures", "made.png"), dpi=140)


if __name__ == "__main__":
    {"states": states, "border": border, "kick": kick, "memory": memory, "completion": completion, "emergence": emergence, "holding": holding, "lessons": lessons, "calls": calls, "quiet": quiet, "loop": loop, "made": made}[sys.argv[1]](sys.argv[2])
