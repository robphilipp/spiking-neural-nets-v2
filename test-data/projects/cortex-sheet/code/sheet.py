"""A small flat patch of cortex: the network, its runs and its measures."""
import os
import shutil
import subprocess
from statistics import NormalDist

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
ENGINE = os.path.join(HERE, "..", "..", "..", "..", "target", "release", "spikes")
SIDE = 2000  # µm
N_EXC, N_INH = 4000, 1000
GROUPS = 8  # of excitatory cells with their own threshold


def thresholds(spread):
    """The groups' thresholds (mV): the middles of eight equal parts of a normal distribution."""
    return [NormalDist(-50, spread).inv_cdf((g + .5) / GROUPS) for g in range(GROUPS)]


def network(ee=0.6, ei=0.6, ie=3, ii=3, istdp=None, scaling=None, spread=0):
    """Weights are the size of one successful release at rest, in mV. Half of the releases fail.
    istdp: target rate (Hz) and learning rate (mV) of the inhibitory synapses onto excitatory cells, or None.
    scaling: target rate (Hz) and time constant (s) of the excitatory synapses between excitatory cells, or None.
    spread: SD of the excitatory cells' thresholds (mV)."""
    learn = ", learning=istdp" if istdp else ""
    scale = f", scaling=(target_rate={scaling[0]:g} Hz, time={scaling[1]:g} s)" if scaling else ""
    release = "release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms)"
    rule = (f"learning_rules=[\n    (name=istdp, rule=istdp, rate={istdp[1]:g}, time=20 ms, target_rate={istdp[0]:g} Hz),\n],\n"
            if istdp else "")
    box = f"random=(box=(corner=[0, 0, 0], size=[{SIDE}, {SIDE}, 100]))"
    if spread:
        exc = "\n".join(f"    (name=exc{g}, type=exc, count={N_EXC // GROUPS}, threshold={v:.2f} mV, {box}),"
                        for g, v in enumerate(thresholds(spread)))
        sets = "sets=[\n    (name=exc, members=[" + ", ".join(f"exc{g}" for g in range(GROUPS)) + "]),\n],\n"
    else:
        exc, sets = f"    (name=exc, type=exc, count={N_EXC}, {box}),", ""
    return f"""(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV, decay_time=20 ms,
        refractory_period=2 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV,
        decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV,
        conduction_speed=0.3 m/s),
],
synapse_types=[
    (name=ee, weight=normal({ee:g}, {ee / 2:g}), delay=0.8 ms, limits=(min=0, max={ee * 5:g}), {release}{scale}),
    (name=ei, weight=normal({ei:g}, {ei / 2:g}), delay=0.8 ms, limits=(min=0, max={ei * 5:g}), {release}),
    (name=ie, weight={ie:g}, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), {release}{learn}),
    (name=ii, weight={ii:g}, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), {release}),
],
populations=[
{exc}
    (name=inh, type=inh, count={N_INH}, {box}, seed=2),
],
{sets}connections=[
    (from=exc, to=exc, pattern=fan_in, count=59, within=250 um, type=ee),
    (from=exc, to=exc, pattern=fan_in, count=118, within=500 um, type=ee),
    (from=exc, to=inh, pattern=fan_in, count=59, within=250 um, type=ei),
    (from=exc, to=inh, pattern=fan_in, count=118, within=500 um, type=ei),
    (from=inh, to=exc, pattern=fan_in, count=25, within=250 um, type=ie),
    (from=inh, to=exc, pattern=fan_in, count=20, within=500 um, type=ie),
    (from=inh, to=inh, pattern=fan_in, count=25, within=250 um, type=ii),
    (from=inh, to=inh, pattern=fan_in, count=20, within=500 um, type=ii),
],
{rule})
"""


def kick_source(names, times, mv):
    return (f'[[source]]\nname = "kick"\nkind = "pulse"\nneurons = {{ regex = "^({"|".join(names)})$" }}\n'
            f'at = [{", ".join(chr(34) + f"{t:g} ms" + chr(34) for t in times)}]\nmv = {mv:g}\n')


def name(i, spread):
    """An excitatory cell's name."""
    return f"exc{i * GROUPS // N_EXC}-{i % (N_EXC // GROUPS)}" if spread else f"exc-{i}"


def cell(name):
    """A cell's number from its name: exc-12, or exc3-12 with groups; the inhibitory ones follow."""
    group, i = name.split("-")
    return int(i) + (N_EXC if group == "inh" else int(group[3:] or 0) * N_EXC // GROUPS)


def run(work, name, seconds, drive=1000, drive_mv=0.5, seed=1, shards=1, kick=None, **net):
    """(times in s, cell index, x and y in µm of every cell); excitatory cells come first. drive: outside input, events per
    second and cell. kick: (names of cells, times in ms, mV), a single event for all of these cells at each of the times."""
    p = os.path.join(work, name)
    open(p + ".boo", "w").write(network(**net))
    open(p + ".inputs.toml", "w").write("".join(
        f'[[source]]\nname = "outside-{x}"\nkind = "poisson"\nneurons = {{ prefix = "{x}" }}\nhz = {drive:g}\nmv = {drive_mv:g}\n\n'
        for x in ("exc", "inh")) + (kick_source(*kick) if kick else ""))
    r = subprocess.run([ENGINE, "run", p + ".boo", "--for", f"{seconds}s", "--seed", str(seed), "--shards", str(shards), "--record", p,
                        "--inputs", p + ".inputs.toml", "--no-weights", "--save-weights", p + ".weights"], capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-1500:])
    n = ipc.open_file(pa.memory_map(os.path.join(p, "neurons.arrow"))).read_all()
    s = ipc.open_stream(pa.memory_map(os.path.join(p, "spikes.arrows"))).read_all()
    ids = np.asarray(n["neuron"]).astype(np.uint64)
    order = np.argsort(ids)
    names = np.array(n["name"].to_pylist())
    index = np.array([cell(x) for x in names])
    who = index[order][np.searchsorted(ids[order], np.asarray(s["neuron"]).astype(np.uint64))]
    t = np.asarray(s["t_ns"]) / 1e9
    xy = {c: np.empty(len(index)) for c in n.column_names if c in ("x", "y", "x_um", "y_um")}
    for c in xy:
        xy[c][index] = np.asarray(n[c])
    shutil.rmtree(p)
    o = np.argsort(t)
    return t[o], who[o], xy, r.stdout + r.stderr


def measure(t, who, xy, start, stop, seed=0):
    """How the sheet fires between start and stop (s): rates, irregularity, and how much cells fire together."""
    keep = (t >= start) & (t < stop)
    t, who, span = t[keep], who[keep], stop - start
    count = np.bincount(who, minlength=N_EXC + N_INH)
    m = dict(exc=count[:N_EXC].mean() / span, inh=count[N_EXC:].mean() / span, median=np.median(count[:N_EXC]) / span,
             silent=(count[:N_EXC] == 0).mean())
    # Irregularity: the local variation of the gaps between a cell's spikes (1 for random timing, 0 for a clock). Unlike the CV
    # it isn't raised by slow changes of the rate. Cells with at least 8 spikes.
    exc = who < N_EXC
    o = np.lexsort((t[exc], who[exc]))
    tt, ww = t[exc][o], who[exc][o]
    lv, cv = [], []
    for c in np.split(tt, np.where(np.diff(ww))[0] + 1):
        if len(c) >= 8:
            g = np.diff(c)
            lv.append(3 * np.mean(((g[1:] - g[:-1]) / (g[1:] + g[:-1])) ** 2))
            cv.append(g.std() / g.mean())
    m["lv"], m["cv"] = (np.mean(lv), np.mean(cv)) if lv else (np.nan, np.nan)
    # Synchrony: the spread of the whole population's count per 5 ms, against that of independent cells (1).
    pop = np.histogram(t[exc], np.arange(start, stop + 1e-9, .005))[0]
    m["fano"] = pop.var() / max(pop.mean(), 1e-9)
    # Correlation of the counts in 50 ms of pairs of excitatory cells, by distance (200 cells that fire).
    active = np.where(count[:N_EXC] >= 8)[0]
    pick = np.random.default_rng(seed).permutation(active)[:400]
    m["corr"] = [np.nan] * 4
    if len(pick) >= 50:
        bins = np.arange(start, stop + 1e-9, .05)
        x = np.array([np.histogram(t[who == c], bins)[0] for c in pick], float)
        r = np.corrcoef(x)
        d = np.hypot(xy["x"][pick][:, None] - xy["x"][pick], xy["y"][pick][:, None] - xy["y"][pick])
        up = np.triu_indices(len(pick), 1)
        m["corr"] = [np.mean(r[up][(d[up] >= a) & (d[up] < b)]) for a, b in ((0, 200), (200, 500), (500, 1000), (1000, 3000))]
    return m


def differences(who, seconds):
    """How much the excitatory cells' rates differ: SD of ln(rate) over cells that fired, the share of all spikes fired by the
    busiest fifth, the median rate over the mean, and the share of cells below 1 Hz."""
    n = np.sort(np.bincount(who[who < N_EXC], minlength=N_EXC))
    return dict(sdln=np.log(n[n > 0]).std(), top=n[-N_EXC // 5:].sum() / n.sum(), skew=np.median(n) / n.mean(), low=(n < seconds).mean())


def show(m):
    return (f"E {m['exc']:5.2f} (median {m['median']:.2f}, silent {m['silent']:.2f})  I {m['inh']:5.2f}  LV {m['lv']:.2f} CV {m['cv']:.2f}  "
            f"fano {m['fano']:6.1f}  corr " + " ".join(f"{x:.3f}" for x in m["corr"]))
