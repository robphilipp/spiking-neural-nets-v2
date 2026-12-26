"""The rings of ring-realistic with inhibitory interneurons: how do waves share a ring?

  python3 code/inhibition.py PART [WORK_DIR] > docs/data/PART.txt
        PART: strength, count, spacing, rules, phase, noise, long, robust, delay
  python3 code/inhibition.py --networks                                  write the project's networks
  python3 code/inhibition.py --network OUT.boo SEED SIZE WIRING G        write any other ring

Five interneurons, one in the middle of each column. Each inhibits its own column: G mV per spike at rest, a current that
fades in 8 ms, with a reversal potential 3.3 mV below rest. WIRING says what drives them: "local" (their own column),
"lateral" (all five columns) or "none" (no interneurons). All signals travel at 1 m/s, so distance sets every delay.
One wave is about 4.05 Hz per neuron, so results are given in waves: the excitatory cells' rate / 4.05 Hz.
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
sys.path.insert(0, os.path.join(HERE, "..", "..", "ring-realistic", "code"))
import realistic as R  # noqa: E402

ENGINE = R.ENGINE
LAP = 1 / 4.05


def network(wiring, g, size, seed, rule="realistic", weight=2.5, tau=8, to_inh=2.5, extra=0):
    """A ring of ring-realistic with an interneuron in the middle of each column. It inhibits its own column (g mV per
    spike, at rest) and is driven by its own column ("local") or by all five ("lateral")."""
    text = R.network(rule, size, seed, weight)
    if wiring == "none":
        return text
    a, b = "resting_potential=0 mV,", ("resting_potential=-3.3 mV, reset_potential=0 mV, leak_reversal=0 mV, "
                                       "inhibitory_reversal=-3.3 mV,")
    assert text.count(a) == 2 and wiring in ("local", "lateral")
    text = text.replace(a, b)

    def put(section, lines):
        nonlocal text
        j = text.index("\n]", text.index(section + "=["))
        text = text[:j] + "\n" + "\n".join("    " + x for x in lines) + text[j:]
    put("neuron_types", ["(name=inh, inhibitory=true, threshold=5 mV, refractory_period=2 ms, resting_potential=0 mV, "
                         "decay_time=10 ms, spike_potential=1 mV, conduction_speed=1 m/s),"])
    put("synapse_types", [f"(name=to_inh, weight={to_inh:g}, delay=1 ms, release=()),",
                          f"(name=from_inh, weight={g:g}, delay={1 + extra:g} ms, current=(time={tau:g} ms), release=()),"])
    put("neurons", [f"(name=inh-{c}, type=inh, position=(r=40 mm, phi={1.2566 * (c - 1):.4f} rad, z=20 mm)),"
                    for c in range(1, 6)])
    put("connections", [f"(from=hidden-{{{c}01:{c}05:1}}, to={f'inh-{c}' if wiring == 'local' else 'inh-{1:5:1}'}, "
                        "type=to_inh)," for c in range(1, 6)]
        + [f"(from=inh-{c}, to=hidden-{{{c}01:{c}05:1}}, type=from_inh)," for c in range(1, 6)])
    return text


def run(work, name, seconds, wiring="lateral", g=2, size=0, seed=1, waves=1, sim=1, noise_hz=0, make=None, **net):
    """Spike times (s) and cells of the excitatory neurons (0-24, five per column), and of the interneurons (25-29).
    make: a function that returns the network's text, for other networks with the same cells."""
    p = os.path.join(work, re.sub(r"[^\w.-]", "_", name))
    open(p + ".boo", "w").write(make() if make else network(wiring, g, size, seed, **net))
    cmd = [ENGINE, "run", p + ".boo", "--for", f"{seconds}s", "--seed", str(sim), "--shards", "1", "--record", p, "-q",
           "--no-weights"]
    starts = [250 / waves * k for k in range(waves)] if isinstance(waves, int) else waves
    if len(starts):
        open(p + ".inputs.toml", "w").write("".join(
            f'[[source]]\nname = "volley{k}"\nkind = "periodic"\nneurons = {{ prefix = "hidden-10" }}\n'
            f'start = "{x:.1f} ms"\nduration = "1 ms"\nperiod = "1 ms"\nmv = 6\n\n' for k, x in enumerate(starts)))
        cmd += ["--inputs", p + ".inputs.toml"]
    if noise_hz:
        cmd += ["--poisson", f"hidden:{noise_hz * 25}:1"]
    if net.get("rule") == "off":
        cmd += ["--freeze-plasticity"]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-800:])
    nt = ipc.open_file(pa.memory_map(os.path.join(p, "neurons.arrow"))).read_all()
    ids, cell = [], []
    for i, nm in zip(nt.column("neuron").to_pylist(), nt.column("name").to_pylist()):
        m = re.fullmatch(r"hidden-(\d)0(\d)", nm)
        ids.append(i)
        cell.append((int(m[1]) - 1) * 5 + int(m[2]) - 1 if m else 24 + int(nm[4:]))
    o = np.argsort(np.array(ids, dtype=np.uint64))
    ids, cell = np.array(ids, dtype=np.uint64)[o], np.array(cell)[o]
    s = ipc.open_stream(pa.memory_map(os.path.join(p, "spikes.arrows"))).read_all()
    t = np.asarray(s.column("t_ns")) / 1e9
    who = cell[np.searchsorted(ids, np.asarray(s.column("neuron")).astype(np.uint64))]
    shutil.rmtree(p)
    return t, who


def volleys(t, who, column=0, gap=0.012):
    """Mean times of a column's volleys: its spikes, split wherever nothing happens for 12 ms."""
    x = np.sort(t[(who // 5 == column) & (who < 25)])
    return np.array([v.mean() for v in np.split(x, np.where(np.diff(x) > gap)[0] + 1) if len(v)])


def rate(t, who, a, b):
    return ((t >= a) & (t < b) & (who < 25)).sum() / 25 / (b - a)


def all_runs(work, jobs, f=None):
    f = f or (lambda j, t, w: (t, w))
    with ThreadPoolExecutor(4) as ex:
        return list(ex.map(lambda j: f(j, *run(work, "-".join(f"{v}" for v in j.values()), **j)), jobs))


CASES = [("none", 0), ("local", 1), ("lateral", 0.5), ("lateral", 1)]


def waves_at(a, b):
    return lambda j, t, w: rate(t, w, a, b) * LAP


def table(jobs, res, n, keys):
    """One line per n jobs (the rings): the keys, then every ring's number of waves."""
    for i in range(0, len(jobs), n):
        print(" ".join(str(jobs[i][k]) for k in keys) + " | " + " ".join(f"{x:.1f}" for x in res[i:i + n]))


def strength(work):
    """How strong should inhibition be? 10 rings each, 100 s, from one wave and from seven."""
    cases = [("none", 0)] + [(w, g) for w in ("local", "lateral") for g in (0.25, 0.5, 1, 1.5, 2, 3)]
    jobs = [dict(seconds=100, wiring=w, g=g, size=a, waves=k, seed=s, sim=s) for w, g in cases for a in (0, 5, 10, 15)
            for k in (1, 7) for s in range(1, 11)]
    print("# wiring g_mv size waves_started | waves at the end, rings 1-10 (= simulation seeds)")
    table(jobs, all_runs(work, jobs, waves_at(90, 100)), 10, ("wiring", "g", "size", "waves"))


def count(work):
    """Start K waves: how many are left after 200 s? 10 rings each."""
    jobs = [dict(seconds=200, wiring=w, g=g, size=a, waves=k, seed=s, sim=s) for w, g in CASES for a in (0, 5, 10)
            for k in range(1, 9) for s in range(1, 11)]
    print("# wiring g_mv size waves_started | waves at the end, rings 1-10 (= simulation seeds)")
    table(jobs, all_runs(work, jobs, waves_at(190, 200)), 10, ("wiring", "g", "size", "waves"))


def gap_at_end(j, t, w):
    """The shorter gap between two waves (ms) in the last 10 s, or what else is left."""
    late = t >= j["seconds"] - 10
    n = rate(t, w, j["seconds"] - 10, j["seconds"]) * LAP
    if not 1.5 < n < 2.5:
        return f"{n:.0f}w"
    d = np.diff(volleys(t[late], w[late]))
    return f"{np.mean(np.minimum(d[:-1], d[1:])) * 1000:.0f}"


def spacing(work):
    """Two waves in the even ring, started 25-125 ms apart: how far apart are they after 60 s? 8 simulation seeds."""
    jobs = [dict(seconds=60, wiring=w, g=g, waves=(0, d), rule=r, sim=s) for r in ("off", "realistic") for w, g in CASES
            for d in range(25, 126, 10) for s in range(1, 9)]
    print("# rule wiring g_mv gap_at_start_ms | gap at the end (ms; 'Nw' = N waves left instead of two)")
    res = all_runs(work, jobs, gap_at_end)
    for i in range(0, len(jobs), 8):
        j = jobs[i]
        print(j["rule"], j["wiring"], j["g"], j["waves"][1], "|", *res[i:i + 8])


def rules(work):
    """Does inhibition rescue the original STDP? 20 rings each, 200 s, one wave started."""
    jobs = [dict(seconds=200, rule=r, wiring=w, g=g, size=a, seed=s, sim=s) for r in ("off", "original", "realistic")
            for w, g in CASES for a in (5, 10, 15) for s in range(1, 21)]
    print("# rule wiring g_mv size | waves at the end, rings 1-20 (= simulation seeds)")
    table(jobs, all_runs(work, jobs, waves_at(190, 200)), 20, ("rule", "wiring", "g", "size"))


def phase(work):
    """Coupling against jitter, 6 rings each, 120 s, one wave started, the realistic rule."""
    jobs = [dict(seconds=120, wiring=w, g=g, weight=c, size=a, seed=s, sim=s) for w, g in CASES
            for c in (1.75, 2, 2.25, 2.5, 3, 3.5) for a in (0, 3, 5, 7, 10, 15, 20) for s in range(1, 7)]
    print("# wiring g_mv weight_mv size | waves at the end, rings 1-6 (= simulation seeds)")
    table(jobs, all_runs(work, jobs, waves_at(110, 120)), 6, ("wiring", "g", "weight", "size"))


def noise(work):
    """Background input of 1 mV events to the excitatory cells, from silence, 120 s, 5 rings."""
    jobs = [dict(seconds=120, wiring=w, g=g, size=a, waves=0, noise_hz=n, seed=s, sim=s) for w, g in CASES
            for a in (0, 10) for n in (20, 30, 40, 50, 75, 100, 150) for s in range(1, 6)]
    print("# wiring g_mv size events_per_s | waves at the end (rate / 4.05 Hz), rings 1-5 (= simulation seeds)")
    table(jobs, all_runs(work, jobs, waves_at(100, 120)), 5, ("wiring", "g", "size", "noise_hz"))


def long(work):
    """1200 s from four waves: does the ring settle?"""
    jobs = [dict(seconds=1200, wiring=w, g=g, size=a, waves=4, seed=s, sim=s) for w, g in CASES for a in (5, 10, 15)
            for s in range(1, 9)]
    print("# wiring g_mv size ring(=simulation seed) | waves in each 50 s")
    f = lambda j, t, w: [rate(t, w, x, x + 50) * LAP for x in range(0, 1200, 50)]  # noqa: E731
    for j, v in zip(jobs, all_runs(work, jobs, f)):
        print(j["wiring"], j["g"], j["size"], j["seed"], "|", *(f"{x:.1f}" for x in v))


def robust(work):
    """The two main results with other interneuron settings. 60 s."""
    print("# current_ms weight_to_interneuron_mv wiring g_mv | waves left of 7 at +-10 (6 rings) | gap (ms) of two waves "
          "started 45 and 115 ms apart (3 seeds each)")
    nets = [(4, 2.5), (8, 2.5), (16, 2.5), (8, 1.75), (8, 4)]
    a = [dict(seconds=60, wiring=w, g=g, size=10, waves=7, seed=s, sim=s, tau=x, to_inh=y) for x, y in nets
         for w, g in CASES[1:] for s in range(1, 7)]
    b = [dict(seconds=60, wiring=w, g=g, waves=(0, d), sim=s, tau=x, to_inh=y) for x, y in nets for w, g in CASES[1:]
         for d in (45, 115) for s in (1, 2, 3)]
    ra, rb = all_runs(work, a, waves_at(50, 60)), all_runs(work, b, gap_at_end)
    for i in range(0, len(a), 6):
        j = a[i]
        print(j["tau"], j["to_inh"], j["wiring"], j["g"], "|", *(f"{x:.1f}" for x in ra[i:i + 6]), "|", *rb[i:i + 6])


def delay(work):
    """Does the locked gap move when inhibition arrives later? 90 s, lateral inhibition of 1 mV, 4 seeds."""
    print("# extra_delay_ms gap_at_start_ms | gap at the end (ms)")
    jobs = [dict(seconds=90, g=1, waves=(0, d), extra=x, sim=s) for x in (0, 5, 10, 15, 20, 30, 40) for d in (45, 80, 115)
            for s in range(1, 5)]
    res = all_runs(work, jobs, gap_at_end)
    for i in range(0, len(jobs), 4):
        print(jobs[i]["extra"], jobs[i]["waves"][1], "|", *res[i:i + 4])


# (file, wiring, g, size, seed, title, what it does): the project's networks, run with 8 simulation seeds for 300 s.
NETWORKS = [
    ("network-even-none.boo", "none", 0, 0, 1, "The even ring, no inhibition", "It keeps the number of waves it is given, up to eight, and two waves keep roughly the distance they started with."),
    ("network-even-local.boo", "local", 1, 0, 1, "The even ring, local inhibition", "Waves push each other apart, towards even spacing. At most four fit; started with seven, three or four are left within minutes."),
    ("network-even-lateral.boo", "lateral", 1, 0, 1, "The even ring, lateral inhibition",
     "Two waves lock a third of a lap (83 ms) apart, wherever they start. At most three fit."),
    ("network-10-s3-lateral.boo", "lateral", 0.5, 10, 3, "Jittered ring: ±10° and ±10 mm (seed 3), lateral inhibition", "It keeps one wave. Started with seven waves, it loses them one at a time, down to one or two after five minutes."),
    ("network-15-s8-local.boo", "local", 1, 15, 8, "Jittered ring: ±15° and ±15 mm (seed 8), local inhibition", "The ring that wanders between two and seven waves without inhibition. With it, the number stays between one and five; it often still falls silent."),
]
WIRED = {"none": "No interneurons: the ring of ring-realistic, for comparison.",
         "local": "One interneuron per column, driven by that column. It inhibits the same column.",
         "lateral": "One interneuron per column, driven by the whole ring. It inhibits only its own column."}


def described(wiring, g, size, seed, title, result=""):
    """The network's text with an @doc block for the app."""
    text = network(wiring, g, size, seed).split("// Written by code/make_networks.py.\n", 1)[-1]
    lines = [f"# {title}", ""] + ([result, ""] if result else []) + [WIRED[wiring]]
    return ("// @doc[start]\n" + "".join("//" + (" " + y if y else "") + "\n" for x in lines for y in (textwrap.wrap(x, 112) or [""]))
            + "// @doc[end]\n//\n// Written by code/inhibition.py.\n" + text)


PARTS = {f.__name__: f for f in (strength, count, spacing, rules, phase, noise, long, robust, delay)}


def main():
    if sys.argv[1] == "--networks":
        for name, *rest in NETWORKS:
            open(os.path.join(HERE, "..", name), "w").write(described(*rest))
        return
    if sys.argv[1] == "--network":
        out, seed, size, wiring, g = sys.argv[2:7]
        open(out, "w").write(described(wiring, float(g), float(size), int(seed), f"Jittered ring: ±{size}° and ±{size} mm (seed {seed})"))
        return
    PARTS[sys.argv[1]](sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp())


if __name__ == "__main__":
    main()
