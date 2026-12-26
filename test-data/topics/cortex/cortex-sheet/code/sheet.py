"""A small flat patch of cortex: the network, its runs and its measures."""
import os
import shutil
import subprocess
from statistics import NormalDist

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
ENGINE = os.path.join(HERE, "..", "..", "..", "..", "..", "target", "release", "spikes")
SIDE = 2000  # µm
N_EXC, N_INH = 4000, 1000
GROUPS = 8  # of excitatory cells with their own threshold


def thresholds(spread):
    """The groups' thresholds (mV): the middles of eight equal parts of a normal distribution."""
    return [NormalDist(-50, spread).inv_cdf((g + .5) / GROUPS) for g in range(GROUPS)]


def targets(mean):
    """The groups' own target rates (Hz) with this mean, ln(rate) spread with an SD of 1 as in cortex. The group with the lowest
    threshold gets the highest."""
    f = np.exp([NormalDist().inv_cdf(1 - (g + .5) / GROUPS) for g in range(GROUPS)])
    return mean * f / f.mean()


def network(ee=0.6, ei=0.6, ie=3, ii=3, istdp=None, scaling=None, spread=0, own=False, stdp=None, nmda=None, adapt=None, cap=5, ring=None, more=1, brake=None, sure=False,
            inputs=((59, 118), (25, 20)), onto_inh=None, slow=100, windows=(16.8, 33.7), release=0.07):
    """Weights are the size of one successful release at rest, in mV. Half of the releases fail.
    istdp: target rate (Hz) and learning rate (mV) of the inhibitory synapses onto excitatory cells, or None.
    scaling: target rate (Hz) and time constant (s) of the excitatory synapses between excitatory cells, or None.
    spread: SD of the excitatory cells' thresholds (mV).
    own: each group of excitatory cells has its own target (`targets`), with the given one as the mean. Needs spread.
    stdp: depression and triplet potentiation (mV) of the synapses between excitatory cells, or None.
    nmda: the synapses between excitatory cells also have NMDA receptors: their charge if fully open, as a multiple of the fast part's,
    or None.
    adapt: the adaptation of excitatory cells: the charge each spike adds (mV) and its decay time (ms), or None.
    more: this many times as many inputs per cell, each weaker by the same factor, as are the steps of learning.
    inputs: per cell, excitatory (within 250 um, within 500 um) and inhibitory ones; onto_inh: the excitatory ones of
    inhibitory cells, if different. slow: decay time of the NMDA receptors (ms).
    windows: of learning by spike timing, for strengthening and weakening (ms). release: about a tenth of -ln(share of signals that fail at rest).
    sure: every signal gets through, at half the strength, instead of half of them at random: the sheet without dice. (Halve loaded weights, too.)
    brake: learning by spike timing weakens more the more the receiver fired lately: (rate in Hz at which the weakening is as given, seconds it looks back).
    cap: the highest weight between excitatory cells, as a multiple of ee.
    ring: the inhibitory cells are resonators: their frequency (Hz), damping time (ms) and threshold above rest (mV), or None. Such
    cells have no reversal potentials, and take the slow inhibition onto them as jumps."""
    ee, ei, ie, ii = (w / more / (2 if sure else 1) for w in (ee, ei, ie, ii))
    stdp, istdp = stdp and tuple(x / more for x in stdp), istdp and (istdp[0], istdp[1] / more)
    groups = [str(g) for g in range(GROUPS)] if own else [""]

    def goal(mean, g):
        return targets(mean)[int(g)] if own else mean

    release = f"release=(facilitation_base={release:g}, facilitation_step=0.007, depletion_time=200 ms)"
    if sure:
        release = "weight_noise=0"
    rules = [f"(name=istdp{g}, rule=istdp, rate={istdp[1]:g}, time=20 ms, target_rate={goal(istdp[0], g):.4g} Hz)" for g in groups if istdp]
    if stdp:
        rules.append(f"(name=triplet, rule=stdp_triplet, potentiation=0, triplet_potentiation={stdp[1]:g}, depression={stdp[0]:g},\n"
                     f"        potentiation_time={windows[0]:g} ms, depression_time={windows[1]:g} ms, triplet_time=114 ms"
                     + (f", homeostatic_rate={brake[0]:g} Hz, homeostatic_window={brake[1]:g} s" if brake else "") + ")")
    rule = "learning_rules=[\n" + "".join(f"    {x},\n" for x in rules) + "],\n" if rules else ""
    types = "\n".join(
        [f"    (name=ee{g}, weight=normal({ee:g}, {ee / 2:g}), delay=0.8 ms, limits=(min=0, max={ee * cap:g}), {release}"
         + (f", scaling=(target_rate={goal(scaling[0], g):.4g} Hz, time={scaling[1]:g} s)" if scaling else "")
         + (f", current=(time={slow:g} ms, magnesium=1, ratio={nmda:g})" if nmda else "")
         + (", learning=triplet" if stdp else "") + ")," for g in groups]
        + [f"    (name=ei, weight=normal({ei:g}, {ei / 2:g}), delay=0.8 ms, limits=(min=0, max={ei * 5:g}), {release}),"]
        + [f"    (name=ie{g}, weight={ie:g}, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), {release}"
           + (f", learning=istdp{g}" if istdp else "") + ")," for g in groups])
    # The order of the connections seeds the wiring: the same with and without groups.
    wires = "\n".join(
        f"    (from={a}, to={b}{g}, pattern=fan_in, count={n * more}, within={d} um, type={t}{g}),"
        for a, b, t, near, far in (("exc", "exc", "ee", *inputs[0]), ("exc", "inh", "ei", *(onto_inh or inputs[0])), ("inh", "exc", "ie", *inputs[1]),
                                   ("inh", "inh", "ii", *inputs[1]))
        for g in (groups if b == "exc" else [""]) for n, d in ((near, 250), (far, 500)))
    box = f"random=(box=(corner=[0, 0, 0], size=[{SIDE}, {SIDE}, 100]))"
    if spread:
        exc = "\n".join(f"    (name=exc{g}, type=exc, count={N_EXC // GROUPS}, threshold={v:.2f} mV, {box}),"
                        for g, v in enumerate(thresholds(spread)))
        sets = "sets=[\n    (name=exc, members=[" + ", ".join(f"exc{g}" for g in range(GROUPS)) + "]),\n],\n"
    else:
        exc, sets = f"    (name=exc, type=exc, count={N_EXC}, {box}),", ""
    fatigue = f",\n        adaptation=(amount={adapt[0]:g} mV, time={adapt[1]:g} ms)" if adapt else ""
    inh = f"""    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV,
        decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV,
        conduction_speed=0.3 m/s),"""
    if ring:
        inh = f"""    (name=inh, inhibitory=true, dynamics=monostable_resonator, resonance=(frequency={ring[0]:g} Hz, damping_time={ring[1]:g} ms),
        threshold={ring[2]:g} mV, reset_potential=0 mV, refractory_period=1 ms, conduction_speed=0.3 m/s),"""
    return f"""(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV, decay_time=20 ms,
        refractory_period=2 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s{fatigue}),
{inh}
],
synapse_types=[
{types}
    (name=ii, weight={ii:g}, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), {release}),
],
populations=[
{exc}
    (name=inh, type=inh, count={N_INH}, {box}, seed=2),
],
{sets}connections=[
{wires}
],
{rule})
"""


def kick_source(names, times, mv, number=0):
    return (f'[[source]]\nname = "kick{number or ""}"\nkind = "pulse"\nneurons = {{ regex = "^({"|".join(names)})$" }}\n'
            f'at = [{", ".join(chr(34) + f"{t:g} ms" + chr(34) for t in times)}]\nmv = {mv:g}\n')


def trials_source(groups, count, length, ms, hz, mv, start=500):
    """Trials that activate one group of cells each, in turn, `count` times: groups: {name: names of cells}. For the first ms of each
    trial (length and start in ms) each of its cells gets extra events at random times."""
    text = f'[trials]\ncount = {count}\nlength = "{length} ms"\nstart = "{start} ms"\norder = "alternating"\n'
    for g in groups:
        text += f'\n[[trials.condition]]\nname = "{g}"\nsources = ["{g}"]\n'
    for g, names in groups.items():
        text += (f'\n[[source]]\nname = "{g}"\nkind = "poisson"\nscope = "trial"\nneurons = {{ regex = "^({"|".join(names)})$" }}\n'
                 f'hz = {hz:g}\nmv = {mv:g}\nduration = "{ms:g} ms"\n')
    return text


def course_source(groups, plan, count, length, ms, hz, mv, start=500, order="alternating"):
    """Trials that activate groups of cells, several in one trial: plan is a list of kinds of trial, each {group: ms after the start of the
    trial}; count: of each kind. The rest as in `trials_source`."""
    text = f'[trials]\ncount = {count}\nlength = "{length} ms"\nstart = "{start} ms"\norder = "{order}"\n'
    source = ""
    for i, kind in enumerate(plan):
        names = [f"{g}{i or ''}" for g in kind]
        text += f'\n[[trials.condition]]\nname = "{"".join(kind)}"\nsources = [{", ".join(chr(34) + n + chr(34) for n in names)}]\n'
        for n, (g, at) in zip(names, kind.items()):
            source += (f'\n[[source]]\nname = "{n}"\nkind = "poisson"\nscope = "trial"\nneurons = {{ regex = "^({"|".join(groups[g])})$" }}\n'
                       f'hz = {hz:g}\nmv = {mv:g}\nstart = "{at:g} ms"\nduration = "{ms:g} ms"\n')
    return text + source


def name(i, spread):
    """An excitatory cell's name."""
    return f"exc{i * GROUPS // N_EXC}-{i % (N_EXC // GROUPS)}" if spread else f"exc-{i}"


def cell(name):
    """A cell's number from its name: exc-12, or exc3-12 with groups; the inhibitory ones follow."""
    group, i = name.split("-")
    return int(i) + (N_EXC if group == "inh" else int(group[3:] or 0) * N_EXC // GROUPS)


def run(work, name, seconds, drive=1000, drive_mv=0.5, seed=1, shards=1, kick=None, load=None, frozen=True, trials=None, course=None, drive_inh=None, **net):
    """(times in s, cell index, x and y in µm of every cell); excitatory cells come first. drive: outside input, events per
    second and cell; drive_inh: that of inhibitory cells, if different. kick: a list of (names of cells, times in ms, mV), a single event for all of these cells at each of the times.
    trials: the arguments of `trials_source`; course: those of `course_source`.
    load: a file of weights to start from; nothing learns then, unless frozen is False."""
    p = os.path.join(work, name)
    open(p + ".boo", "w").write(network(**net))
    open(p + ".inputs.toml", "w").write("".join(
        f'[[source]]\nname = "outside-{x}"\nkind = "poisson"\nneurons = {{ prefix = "{x}" }}\nhz = {drive_inh if x == "inh" and drive_inh else drive:g}\nmv = {drive_mv:g}\n\n'
        for x in ("exc", "inh")) + "\n".join(kick_source(*k, i) for i, k in enumerate(kick or []))
        + (trials_source(**trials) if trials else "") + (course_source(**course) if course else ""))
    r = subprocess.run([ENGINE, "run", p + ".boo", "--for", f"{seconds}s", "--seed", str(seed), "--shards", str(shards), "--record", p,
                        "--inputs", p + ".inputs.toml", "--no-weights", "--save-weights", p + ".weights"] + (["--load-weights", load] + ["--freeze-plasticity"] * frozen if load else []), capture_output=True, text=True)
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
