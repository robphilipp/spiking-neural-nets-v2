"""Rings whose inhibitory synapses learn: does the ring choose its own number of waves?

    python3 balance.py PART [WORKDIR] > ../docs/data/PART.txt

PART: drift, dial, noise, real, steps, phase, speed, both, and with synaptic scaling: rescue, agree, scaled_steps,
scaled_speed, waves, learned, freed, fast (see each function). --networks writes the project's networks. Needs numpy, pyarrow and target/release/spikes. The
networks come from ../../ring-inhibition/code/inhibition.py, plus istdp (Vogels et al. 2011) on the inhibitory synapses.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "ring-inhibition", "code"))
sys.path.insert(0, os.path.join(HERE, "..", "..", "engram-ei", "code"))
import inhibition as I  # noqa: E402
from seq_weights import load  # noqa: E402

ENGINE, LAP = I.ENGINE, I.LAP


def network(target, size=0, seed=1, wiring="lateral", g=0.5, eta=0.01, window=20, excitatory=False, weight=2.5, scaling=None,
            most=4, held=True):
    """A ring of ring-inhibition whose inhibitory synapses learn (istdp) toward `target` Hz; None: they stay fixed.
    excitatory: whether the synapses between columns learn too (the realistic rule), or stay at `weight` mV.
    scaling: (target rate in Hz, time constant in s) of synaptic scaling on those synapses, which start at `weight` and go up
    to `most` mV.
    held: with excitatory, whether weight decay and normalization also pull the weights to their starting values, as in
    ring-realistic."""
    text = I.network(wiring, g, size, seed, weight=weight)
    if target is not None:
        a, b = "(name=from_inh, ", f"(name=from_inh, learning=istdp, limits=(min=0, max=3.3), "
        assert text.count(a) == 1 and text.count("learning_rules=[\n") == 1
        text = text.replace(a, b).replace("learning_rules=[\n", "learning_rules=[\n    "
                                          f"(name=istdp, rule=istdp, rate={eta:g}, time={window:g} ms, target_rate={target:g} Hz),\n")
    if not excitatory:
        text, k = re.subn(r"\(name=stdp, decay=.*\n", "(name=stdp, limits=(min=0, max=4), release=()),\n", text)
        assert k == 1
    if excitatory and not held:
        for a in ("decay=(time=100 s), ", "normalization=(mode=multiplicative, time=10 s), "):
            assert text.count(a) == 1
            text = text.replace(a, "")
    if scaling:
        a = "(name=stdp, "
        assert text.count(a) == 2  # the synapse type and the learning rule
        text = text.replace(a, f"{a}scaling=(target_rate={scaling[0]:g} Hz, time={scaling[1]:g} s), ", 1)
        text = text.replace("limits=(min=0, max=4)", f"limits=(min=0, max={most:g})", 1)
    return text


def run(work, name, seconds, waves=1, noise_hz=0, sim=1, step=10, final=False, inputs=None, **net):
    """(waves, inhibitory weight): means over every `step` seconds. The weight is the mean over the 25 synapses, in mV.
    inputs: an input file to use instead of waves and noise_hz.
    final: don't record weights (gigabytes when all synapses learn), but return their means at the end: (inhibitory,
    excitatory)."""
    p = os.path.join(work, name)
    open(p + ".boo", "w").write(network(**net))
    cmd = [ENGINE, "run", p + ".boo", "--for", f"{seconds}s", "--seed", str(sim), "--shards", "1", "--record", p, "-q"]
    starts = [250 / waves * k for k in range(waves)] if isinstance(waves, int) else waves
    if inputs:
        cmd += ["--inputs", inputs]
    elif len(starts):
        open(p + ".inputs.toml", "w").write("".join(
            f'[[source]]\nname = "volley{k}"\nkind = "periodic"\nneurons = {{ prefix = "hidden-10" }}\n'
            f'start = "{x:.1f} ms"\nduration = "1 ms"\nperiod = "1 ms"\nmv = 6\n\n' for k, x in enumerate(starts)))
        cmd += ["--inputs", p + ".inputs.toml"]
    if final:
        cmd += ["--no-weights", "--save-weights", p + ".weights"]
    if noise_hz:
        cmd += ["--poisson", f"hidden:{noise_hz * 25}:1"]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-800:])
    nt = ipc.open_file(pa.memory_map(os.path.join(p, "neurons.arrow"))).read_all()
    inh = np.array([i for i, x in zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()) if x[:3] == "inh"],
                   dtype=np.uint64)
    s = ipc.open_stream(pa.memory_map(os.path.join(p, "spikes.arrows"))).read_all()
    t = np.asarray(s.column("t_ns")) / 1e9
    t = t[~np.isin(np.asarray(s.column("neuron")).astype(np.uint64), inh)]
    edges = np.arange(0, seconds + 1, step)
    k = np.histogram(t, edges)[0] / 25 / step * LAP
    if final:
        rows = [(pre, abs(w)) for post, _, pre, w, _ in load(p + ".weights")[0] if post.startswith("hidden")]
        shutil.rmtree(p)
        return k, [np.mean([w for pre, w in rows if pre.startswith(x)]) for x in ("inh", "hidden")]
    weight = np.full(len(edges) - 1, float(net.get("g", 0.5)))
    try:
        w = ipc.open_stream(pa.memory_map(os.path.join(p, "weights.arrows"))).read_all()
    except (FileNotFoundError, pa.ArrowInvalid):
        w = None
    if w is not None and len(w):
        pre, post = (np.asarray(w.column(c)).astype(np.uint64) for c in ("pre", "post"))
        keep = np.isin(pre, inh)
        tw, after, post = np.asarray(w.column("t_ns"))[keep] / 1e9, np.abs(np.asarray(w.column("after"))[keep]), post[keep]
        total = np.zeros(len(weight))
        cells = np.unique(post)
        for c in cells:
            m = post == c
            i = np.searchsorted(tw[m], edges[1:]) - 1
            total += np.where(i >= 0, after[m][np.maximum(i, 0)], net.get("g", 0.5))
        weight = (total + (25 - len(cells)) * net.get("g", 0.5)) / 25
    shutil.rmtree(p)
    return k, weight


def all_runs(work, jobs):
    with ThreadPoolExecutor(4) as ex:
        return list(ex.map(lambda i: run(work, f"r{i}", **jobs[i]), range(len(jobs))))


TAU = 20  # ms, the window of the rule


def wake(work, wiring, g=1):
    """(lap in ms, all interneuron spike times after a wave's passage, number of passages), from a run with one wave."""
    t, who = I.run(work, "wake-" + wiring, 20, wiring, g, rule="off")
    lap = np.diff(I.volleys(t, who)).mean()
    out, n = [], 0
    for c in range(5):
        s = t[who == 25 + c]
        for x in I.volleys(t, who, c):
            if 5 < x < 15:
                out.append(s[(s >= x) & (s < x + lap)] - x)
                n += 1
    return lap * 1000, np.concatenate(out) * 1000, n


def balance_point(lap, spikes, at):
    """The target rate (Hz) at which istdp neither strengthens nor weakens inhibition, for waves at the times `at`."""
    y = (np.asarray(at)[:, None, None] + spikes[None, :, None] + np.array([1, 11, 21, 11, 21])[None, None, :]).ravel()
    lag = (y[:, None] - np.asarray(at)[None, :]) % lap
    c = np.mean(np.exp(-lag.min(1) / TAU) + np.exp(-(lap - lag).min(1) / TAU))  # gain per inhibitory spike, in units of eta
    return c / (2 - c) / TAU * 1000


def drift(work):
    """Balance points: from the wake of one wave, and from the first 20 s of runs with slow learning, 3 seeds."""
    targets = (4, 6, 8, 10, 12, 14, 17, 20, 25, 30, 40)
    print("# wiring waves rate_hz | balance point from the wake (Hz) | balance point in the runs (Hz) | change of the weight "
          "(mV per minute at eta = 0.001) at targets " + " ".join(map(str, targets)))
    for wiring in ("lateral", "local"):
        lap, spikes, _ = wake(work, wiring)
        for k in (1, 2, 3, 4):
            at = [0, lap / 3] if (k == 2 and wiring == "lateral") else [lap * i / k for i in range(k)]
            jobs = [dict(seconds=22, step=2, target=x, waves=at, wiring=wiring, eta=0.001, sim=s) for x in targets for s in (1, 2, 3)]
            res = all_runs(work, jobs)
            d = np.array([(w[-1] - w[0]) / 20 * 60 for _, w in res]).reshape(-1, 3).mean(1)
            i = np.where((d[:-1] > 0) & (d[1:] <= 0))[0]
            zero = targets[i[0]] + d[i[0]] / (d[i[0]] - d[i[0] + 1]) * (targets[i[0] + 1] - targets[i[0]]) if len(i) else np.nan
            print(wiring, k, f"{k * 4.05:.1f} | {balance_point(lap, spikes, at):.1f} | {zero:.1f} |", " ".join(f"{x:.3f}" for x in d),
                  flush=True)


def line(j, keys, k, w, every):
    print(*(j[x] for x in keys), "|", " ".join(f"{x:.1f}" for x in k[::every]), "|", " ".join(f"{x:.2f}" for x in w[::every]))


def dial(work):
    """Does the target rate set the number of waves? With noise (50 events per s and cell), 600 s, from one wave and seven."""
    jobs = [dict(seconds=600, step=50, target=x, waves=k, noise_hz=50, sim=s) for x in (4, 6, 8, 10, 12, 14, 16, 18, 22, 27, 35, 50)
            for k in (1, 7) for s in range(1, 7)]
    print("# target_hz waves_started seed | waves in each 50 s | mean inhibitory weight (mV) at the end of each 50 s")
    for j, (k, w) in zip(jobs, all_runs(work, jobs)):
        line(j, ("target", "waves", "sim"), k, w, 1)


SETTINGS = [(None, 0.5), (None, 1), (13, 0.5)]  # (target, initial strength): fixed at 0.5 and at 1 mV, learning


def noise(work):
    """The same ring in more and more noise: fixed inhibition against learning inhibition. 600 s, 6 seeds."""
    jobs = [dict(seconds=600, step=50, target=x, g=g, noise_hz=n, sim=s) for x, g in SETTINGS + [(18, 0.5)]
            for n in (30, 40, 50, 60, 75, 100, 125, 150) for s in range(1, 7)]
    print("# target_hz initial_g_mv events_per_s seed | waves in each 50 s | mean inhibitory weight (mV) at the end of each 50 s")
    for j, (k, w) in zip(jobs, all_runs(work, jobs)):
        line(j, ("target", "g", "noise_hz", "sim"), k, w, 1)


def real(work):
    """Is it waves that `noise` counts, or scattered spikes? A volley: at least 4 spikes of a column within 12 ms."""
    print("# target_hz initial_g_mv events_per_s | waves by firing rate, by volleys | share of the spikes in volleys, share of "
          "the volleys followed by one in the next column 51 +- 8 ms later")

    def one(j):
        x, g, n = j
        t, who = I.run(work, f"real-{x}-{g}-{n}", 200, noise_hz=n, make=lambda: network(x, g=g))
        keep = (who < 25) & (t > 100)
        t, col = t[keep] * 1000, who[keep] // 5
        volleys, used = [], 0
        for c in range(5):
            y, v, i = np.sort(t[col == c]), [], 0
            size = np.searchsorted(y, y + 12, side="right") - np.arange(len(y))
            while i < len(y):
                if size[i] >= 4:
                    v.append(y[i:i + size[i]].mean())
                    used += size[i]
                    i += size[i]
                else:
                    i += 1
            volleys.append(np.array(v))
        hit = 0
        for c in range(5):
            y = np.append(volleys[(c + 1) % 5], np.inf)
            hit += (y[np.searchsorted(y, volleys[c] + 43)] <= volleys[c] + 59).sum()
        n_volleys = sum(map(len, volleys))
        return len(t) / 25 / 100 * LAP, n_volleys / 5 / 100 * LAP, used / len(t), hit / n_volleys

    jobs = [(x, g, n) for x, g in SETTINGS + [(18, 0.5)] for n in (50, 75, 100, 150)]
    with ThreadPoolExecutor(4) as ex:
        for j, (a, b, c, d) in zip(jobs, ex.map(one, jobs)):
            print(*j, f"| {a:.2f} {b:.2f} | {c:.2f} {d:.2f}")


def steps(work):
    """The noise triples from 200 to 400 s (noise-steps.inputs.toml): fixed against learning inhibition, 6 seeds."""
    jobs = [dict(seconds=600, step=10, target=x, g=g, sim=s, inputs=os.path.join(HERE, "..", "noise-steps.inputs.toml"))
            for x, g in SETTINGS for s in range(1, 7)]
    print("# target_hz initial_g_mv seed | waves in each 10 s | mean inhibitory weight (mV) at the end of each 10 s")
    for j, (k, w) in zip(jobs, all_runs(work, jobs)):
        line(j, ("target", "g", "sim"), k, w, 1)


def phase(work):
    """Coupling against jitter, 6 rings each, 200 s, one wave started, excitatory synapses fixed. Waves in the last 50 s."""
    print("# target_hz initial_g_mv weight_mv size | waves at the end, rings 1-6 (= simulation seeds) | inhibitory weight (mV)")
    jobs = [dict(seconds=200, step=50, target=x, g=g, weight=c, size=a, seed=s, sim=s) for x, g in [(None, 0)] + SETTINGS
            for c in (2, 2.25, 2.5, 3, 3.5, 4) for a in (0, 3, 5, 7, 10, 15, 20) for s in range(1, 7)]
    res = all_runs(work, jobs)
    for i in range(0, len(jobs), 6):
        j = jobs[i]
        print(j["target"], j["g"], j["weight"], j["size"], "|", " ".join(f"{k[-1]:.1f}" for k, _ in res[i:i + 6]), "|",
              " ".join(f"{w[-1]:.2f}" for _, w in res[i:i + 6]))


def speed(work):
    """Faster and slower learning, with noise (50 events per s and cell): 1200 s, target 13 Hz, 4 seeds."""
    jobs = [dict(seconds=1200, step=20, target=13, noise_hz=50, eta=e, sim=s) for e in (0.001, 0.003, 0.01, 0.03, 0.1)
            for s in range(1, 5)]
    print("# eta seed | waves in each 20 s | mean inhibitory weight (mV) at the end of each 20 s")
    for j, (k, w) in zip(jobs, all_runs(work, jobs)):
        line(j, ("eta", "sim"), k, w, 1)


def both(work):
    """Excitatory synapses learn too (the realistic rule). Without and with noise, 600 s, 10 rings, from one wave and four."""
    jobs = [dict(seconds=600, step=50, target=x, g=g, size=a, waves=k, noise_hz=n, seed=s, sim=s, excitatory=True, final=True)
            for x, g in SETTINGS for n in (0, 50) for a in (0, 10, 15) for k in (1, 4) for s in range(1, 11)]
    print("# target_hz initial_g_mv events_per_s size waves_started ring(=seed) | waves in each 50 s | mean weights at the end (mV): inhibitory, "
          "excitatory")
    for j, (k, w) in zip(jobs, all_runs(work, jobs)):
        line(j, ("target", "g", "noise_hz", "size", "waves", "seed"), k, w, 1)




SCALING = (8, 100)  # target rate in Hz, time constant in s
RULES = [("fixed", None, None), ("istdp", 13, None), ("scaling", None, SCALING), ("both", 13, SCALING)]  # the inhibition's
# target and the scaling. Inhibition starts at 0.5 mV, excitation goes up to 6 mV.


def table(jobs, res, n, heads, last):
    """One line for n seeds: waves over the last `last` bins, then the final inhibitory and excitatory weights."""
    for i in range(0, len(jobs), n):
        print(*heads[i // n], "|", " ".join(f"{k[-last:].mean():.1f}" for k, _ in res[i:i + n]), "|",
              " ".join(f"{w[0]:.2f}" for _, w in res[i:i + n]), "|", " ".join(f"{w[1]:.2f}" for _, w in res[i:i + n]), flush=True)


def rescue(work):
    """Initial coupling against jitter, with noise (50 events per s and cell), 500 s, 6 rings each. Waves in the last 200 s."""
    heads = [(name, c, a) for name, _, _ in RULES for c in (1, 2, 2.5, 3, 4) for a in (0, 5, 10, 15, 20)]
    rule = {name: dict(target=x, scaling=y) for name, x, y in RULES}
    jobs = [dict(seconds=500, step=100, noise_hz=50, final=True, most=6, weight=c, size=a, seed=s, sim=s, **rule[name])
            for name, c, a in heads for s in range(1, 7)]
    print("# rules initial_weight_mv size | waves, rings 1-6 (= simulation seeds) | inhibitory weight (mV) | excitatory weight (mV)")
    table(jobs, all_runs(work, jobs), 6, heads, 2)


def agree(work):
    """Targets of the two rules that agree or not: ring of jitter 10, noise 50, 1500 s, 4 rings. Waves in the last 300 s."""
    heads = [(x, y) for x in (None, 10, 13, 18) for y in (4, 6, 8, 10, 12, 16)]
    jobs = [dict(seconds=1500, step=100, noise_hz=50, final=True, most=6, size=10, seed=s, sim=s, target=x, scaling=(y, 100))
            for x, y in heads for s in range(1, 5)]
    print("# istdp_target_hz scaling_target_hz | waves, rings 1-4 | inhibitory weight (mV) | excitatory weight (mV)")
    table(jobs, all_runs(work, jobs), 4, heads, 3)


def scaled_steps(work):
    """`steps` for all rules: the noise triples from 200 to 400 s. Even ring, 6 seeds."""
    jobs = [dict(seconds=600, step=10, final=True, most=6, target=x, scaling=y, sim=s,
                 inputs=os.path.join(HERE, "..", "noise-steps.inputs.toml")) for _, x, y in RULES for s in range(1, 7)]
    print("# rules seed | waves in each 10 s | final weights (mV): inhibitory, excitatory")
    for i, (j, (k, w)) in enumerate(zip(jobs, all_runs(work, jobs))):
        print(RULES[i // 6][0], end=" ")
        line(j, ("sim",), k, w, 1)


def scaled_speed(work):
    """Time constant of scaling, with and without istdp: jitter 10, noise 50, 1500 s, 4 rings, from a weight of 2 mV."""
    jobs = [dict(seconds=1500, step=20, noise_hz=50, final=True, most=6, weight=2, size=10, seed=s, sim=s, target=x, scaling=(8, y))
            for x in (None, 13) for y in (3, 10, 30, 100, 300) for s in range(1, 5)]
    print("# istdp_target_hz time_constant_s ring | waves in each 20 s | final weights (mV): inhibitory, excitatory")
    for j, (k, w) in zip(jobs, all_runs(work, jobs)):
        print(j["target"], j["scaling"][1], end=" ")
        line(j, ("sim",), k, w, 1)


def waves(work):
    """Do irregular rings carry waves? How the spike counts of neighboring columns (10 ms bins) correlate 30-70 ms later, along
    the ring and against it, over the last 200 of 400 s. A wave gives a high value along and a low one against."""
    print("# rules initial_weight_mv size | firing rate in waves, 4 rings | correlation along the ring | against it")

    def one(j):
        (_, x, y), c, a, s = j
        t, who = I.run(work, f"waves-{x}-{y}-{c}-{a}-{s}", 400, noise_hz=50, sim=s,
                       make=lambda: network(x, a, s, weight=c, scaling=y, most=6))
        keep = (who < 25) & (t > 200)
        n = np.array([np.histogram(t[keep & (who // 5 == c)], np.arange(200, 400.001, .01))[0] for c in range(5)], float)
        n -= n.mean(1, keepdims=True)
        n /= np.maximum(n.std(1, keepdims=True), 1e-9)

        def corr(step):
            return max(np.mean([(n[c][:-d] * n[(c + step) % 5][d:]).mean() for c in range(5)]) for d in range(3, 8))

        return keep.sum() / 25 / 200 * LAP, corr(1), corr(-1)

    heads = [(rule, c, a) for rule in (RULES[0], RULES[3]) for c in (2.5, 3, 4) for a in (0, 10, 15, 20)]
    with ThreadPoolExecutor(4) as ex:
        res = list(ex.map(one, [(*h, s) for h in heads for s in range(1, 5)]))
    for i, (rule, c, a) in enumerate(heads):
        v = np.array(res[i * 4:i * 4 + 4]).T
        print(rule[0], c, a, "|", " | ".join(" ".join(f"{y:.2f}" for y in x) for x in v), flush=True)


def learned(work):
    """The excitatory synapses also learn by spike timing (the realistic rule). Noise 50, 800 s, 6 rings. Waves in the last 200 s."""
    heads = [(name, c, a) for name, _, _ in RULES for c in (1, 2.5, 4) for a in (0, 10, 15, 20)]
    rule = {name: dict(target=x, scaling=y) for name, x, y in RULES}
    jobs = [dict(seconds=800, step=100, noise_hz=50, final=True, most=6, weight=c, size=a, seed=s, sim=s, excitatory=True,
                 **rule[name]) for name, c, a in heads for s in range(1, 7)]
    print("# rules initial_weight_mv size | waves, rings 1-6 (= simulation seeds) | inhibitory weight (mV) | excitatory weight (mV)")
    table(jobs, all_runs(work, jobs), 6, heads, 2)


def freed(work):
    """`learned` without weight decay and normalization, which hold the weights at their starting values. 500 s, 4 rings."""
    heads = [(name, c, a) for name, _, _ in RULES for c in (1, 2.5, 4) for a in (0, 10, 20)]
    rule = {name: dict(target=x, scaling=y) for name, x, y in RULES}
    jobs = [dict(seconds=500, step=100, noise_hz=50, final=True, most=6, weight=c, size=a, seed=s, sim=s, excitatory=True,
                 held=False, **rule[name]) for name, c, a in heads for s in range(1, 5)]
    print("# rules initial_weight_mv size | waves, rings 1-4 (= simulation seeds) | inhibitory weight (mV) | excitatory weight (mV)")
    table(jobs, all_runs(work, jobs), 4, heads, 2)


def fast(work):
    """`freed` with faster scaling and fixed inhibition: must scaling be faster than STDP? 500 s, jitter 10 and 20, 4 rings."""
    heads = [(y, c, a) for y in (1, 3, 10, 30, 100) for c in (1, 4) for a in (10, 20)]
    jobs = [dict(seconds=500, step=100, noise_hz=50, final=True, most=6, weight=c, size=a, seed=s, sim=s, excitatory=True,
                 held=False, target=None, scaling=(8, y)) for y, c, a in heads for s in range(1, 5)]
    print("# scaling_time_s initial_weight_mv size | waves, rings 1-4 (= simulation seeds) | inhibitory weight | excitatory weight (mV)")
    table(jobs, all_runs(work, jobs), 4, heads, 2)


PARTS = {f.__name__: f for f in (drift, dial, noise, real, steps, phase, speed, both, rescue, agree, scaled_steps, scaled_speed, waves, learned, freed, fast)}

FIXED = "**Inhibition is fixed** at 0.5 mV: the network to compare with."
LEARNS = ("**Inhibition learns** with `istdp` (Vogels et al. 2011) toward 13 Hz, between 0 and 3.3 mV: it grows when a cell fires "
          "close in time to its inhibition, and shrinks a little with every inhibitory spike.")
RINGS = [  # file, title, what to see, network
    ("network-even-learning.boo", "Even ring, learning inhibition",
     LEARNS + "\n\nWith `noise` it settles at about two waves, wherever it starts. With `noise-steps` it holds three waves while "
     "the noise is three times as strong, then falls nearly silent, and recovers in about three minutes.", dict(target=13)),
    ("network-even-fixed.boo", "Even ring, fixed inhibition",
     FIXED + "\n\nWith `noise-steps` the number of waves rises to about seven, and stays there when the noise drops.", dict(target=None)),
    ("network-irregular-learning.boo", "Irregular ring with strong coupling, learning inhibition",
     LEARNS + "\n\nThe cells are up to 15° and 15 mm away from their places, and the excitatory synapses are at 3.5 mV. The same ring "
     "with fixed inhibition fires without pause.", dict(target=13, size=15, seed=1, weight=3.5)),
    ("network-weak-balanced.boo", "Irregular ring with weak coupling, inhibition and scaling",
     LEARNS + "\n\n**Excitatory synapses scale** toward 8 Hz: they grow while a cell fires less, and shrink while it fires more "
     "(Turrigiano et al. 1998). They start at 1 mV, too weak for any wave.\n\nWith `noise` the ring is silent at first. Its "
     "synapses grow to about 2.7 mV, and it settles at two waves.", dict(target=13, size=15, seed=1, weight=1, scaling=SCALING, most=6)),
    ("network-weak-learning.boo", "Irregular ring with weak coupling, learning inhibition only",
     LEARNS + "\n\nThe synapses between columns stay at 1 mV, and with `noise` the ring stays silent: the network to compare with.",
     dict(target=13, size=15, seed=1, weight=1)),
    ("network-irregular-fixed.boo", "Irregular ring with strong coupling, fixed inhibition",
     FIXED + "\n\nThe cells are up to 15° and 15 mm away from their places, and the excitatory synapses are at 3.5 mV. One wave is "
     "enough to set off firing without pause, at about 35 Hz.", dict(target=None, size=15, seed=1, weight=3.5))]


def described(title, what, net):
    """The network's text with an @doc block for the app."""
    wired = "Lateral wiring: one interneuron in each column listens to the whole ring and inhibits its own column. "
    lines = ["# " + title, "", *what.split("\n"), "", wired + ("Scaling is the only thing that changes the "
             "synapses between columns." if net.get("scaling") else "The synapses between columns don't learn.")]
    return ("// @doc[start]\n" + "".join("//" + (" " + y if y else "") + "\n" for x in lines for y in (textwrap.wrap(x, 112) or [""]))
            + "// @doc[end]\n//\n// Written by code/balance.py.\n" + network(**net).split("// Written by code/make_networks.py.\n", 1)[-1])


def main():
    if sys.argv[1] == "--networks":
        for name, title, what, net in RINGS:
            open(os.path.join(HERE, "..", name), "w").write(described(title, what, net))
        return
    PARTS[sys.argv[1]](sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp())


if __name__ == "__main__":
    main()
