"""The jittered ring with more realistic neurons and learning: which collective states does it have?

  python3 code/realistic.py PART [WORK_DIR] > docs/data/PART.txt     PART: phase, rules, count, noise, long
  python3 code/realistic.py --networks                                write the project's networks
  python3 code/realistic.py --network OUT.boo SEED SIZE               write any other ring (all changes)

Changes to the rings of ../ring-jitter/code/make_networks.py:
  leak   the membrane forgets in 20 ms (was 2.5 s; 2.4 s in column 4, which has a neuron type of its own), and the initial weight is 2.5 mV (was 1.5), unless given
  cap    a synapse can't exceed 4 mV, below the 5 mV threshold: no input fires a neuron alone
  norm   a neuron's inputs compete for a fixed total (multiplicative, relaxing over 10 s)
  soft   STDP changes depend on the weight (soft bounds), with windows of 17 ms (before) and 34 ms (after)
Rules: "off" (leak, no learning), "original" (leak, the original STDP), one of cap/norm/soft added to it, and
"realistic" (all). Runs start with one volley of column 1 (one wave) or, in `count`, K volleys spread over one lap.
Every line gives Hz per neuron: one wave is about 4 Hz, K waves about 4K.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "ring-jitter", "code"))
import make_networks as mk  # noqa: E402
from sweep import ENGINE  # noqa: E402

HARD = "rule=stdp_hard, depression=0.035, depression_time=3 ms, potentiation=0.035, potentiation_time=3 ms"
SOFT = "rule=stdp_soft, depression=0.007, depression_time=34 ms, potentiation=0.014, potentiation_time=17 ms"
CHANGES = {"cap": [("max=5)", "max=4)")],
           "norm": [("learning=stdp,", "learning=stdp, normalization=(mode=multiplicative, time=10 s),")],
           "soft": [(HARD, SOFT)]}
RULES = {"off": [], "original": [], "cap": ["cap"], "norm": ["norm"], "soft": ["soft"],
         "realistic": ["cap", "norm", "soft"]}


# (file, size, seed, what it does): the project's networks. Each was run with 8-10 simulation seeds, from one wave and
# from four, for 300 s. The text goes into the file's @doc block, which the app shows.
NETWORKS = [
    ("network-even.boo", 0, 1, "The even ring. It keeps the number of waves it is given, from one to eight."),
    ("network-5-s1.boo", 5, 1, "A mildly irregular ring. Started with one wave or four, it keeps them."),
    ("network-10-s4.boo", 10, 4, "How it starts decides how it ends. One wave stays one wave. Four waves either die "
     "back to one or two, or grow to\n// about seven."),
    ("network-10-s6.boo", 10, 6, "A ring that calms down. It often bursts into five or six waves at first, and is back "
     "to one within a few minutes."),
    ("network-15-s8.boo", 15, 8, "A very irregular ring that doesn't settle: the number of waves wanders between two "
     "and seven, and sometimes the\n// ring falls silent for good."),
]


def network(rule, size, seed, weight=2.5):
    text = mk.jitter(seed, size, size)
    for a, b in [("decay_time=2.5 s", "decay_time=20 ms"), ("decay_time=2400", "decay_time=20 ms"), ("weight=1.5", f"weight={weight}")] + \
                [x for c in RULES[rule] for x in CHANGES[c]]:
        assert a in text, a
        text = text.replace(a, b)
    assert re.findall(r"decay_time=([^,]+),", text) == ["20 ms", "20 ms"]
    return text


def run(work, name, seconds, rule="realistic", size=0, seed=1, weight=2.5, waves=1, noise_hz=0, sim=1):
    """Hz per neuron in each second."""
    p = os.path.join(work, re.sub(r"[^\w.-]", "_", name))
    open(p + ".boo", "w").write(network(rule, size, seed, weight))
    cmd = [ENGINE, "run", p + ".boo", "--for", f"{seconds}s", "--seed", str(sim), "--shards", "1", "--record", p,
           "-q", "--no-weights"]
    if waves == 1:
        cmd += ["--stimulate", "hidden-10:6"]
    elif waves:
        gap = 250 / waves
        open(p + ".inputs.toml", "w").write(
            f'[[source]]\nname = "volleys"\nkind = "periodic"\nneurons = {{ prefix = "hidden-10" }}\n'
            f'duration = "{gap * waves:.1f} ms"\nperiod = "{gap:.2f} ms"\nmv = 6\n')
        cmd += ["--inputs", p + ".inputs.toml"]
    if noise_hz:
        cmd += ["--poisson", f"hidden:{noise_hz * 25}:1"]  # --poisson takes the total over the 25 neurons
    if rule == "off":
        cmd += ["--freeze-plasticity"]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-500:])
    t = np.asarray(ipc.open_stream(pa.memory_map(os.path.join(p, "spikes.arrows"))).read_all().column("t_ns")) / 1e9
    shutil.rmtree(p)
    return np.histogram(t, bins=np.arange(0, seconds + 1))[0] / 25


def all_runs(work, jobs):
    with ThreadPoolExecutor(4) as ex:
        return list(ex.map(lambda j: run(work, "-".join(f"{v}" for v in j.values()), **j), jobs))


def end(h):
    return h[-10:].mean()


def phase(work):
    """Coupling (initial weight) against jitter, 6 rings each, 120 s."""
    jobs = [dict(seconds=120, rule=r, size=a, seed=s, weight=w) for r in ("off", "original", "realistic")
            for w in (1.5, 1.75, 2, 2.25, 2.5, 3, 3.5) for a in (0, 3, 5, 7, 10, 15, 20) for s in range(1, 7)]
    print("# rule weight_mv size | Hz at the end, rings 1-6")
    res = all_runs(work, jobs)
    for i in range(0, len(jobs), 6):
        j = jobs[i]
        print(f"{j['rule']} {j['weight']} {j['size']} | " + " ".join(f"{end(h):.1f}" for h in res[i:i + 6]))


def rules(work):
    """Which change matters? 20 rings each, 200 s, weight 2.5 mV."""
    jobs = [dict(seconds=200, rule=r, size=a, seed=s) for r in RULES for a in (3, 5, 7, 10, 12, 15, 20)
            for s in range(1, 21)]
    print("# rule size | Hz at the end, rings 1-20 | silent, one wave, more")
    res = all_runs(work, jobs)
    for i in range(0, len(jobs), 20):
        e = [end(h) for h in res[i:i + 20]]
        n = (sum(x < 1 for x in e), sum(1 <= x <= 6 for x in e), sum(x > 6 for x in e))
        print(f"{jobs[i]['rule']} {jobs[i]['size']} | " + " ".join(f"{x:.1f}" for x in e) + " | %d %d %d" % n)


def count(work):
    """Start K waves: does the ring keep the number? 10 rings (the even ring: 1), 200 s."""
    jobs = [dict(seconds=200, rule=r, size=a, seed=s, waves=k) for r in ("realistic", "off", "original")
            for a in (0, 5, 10) for k in range(1, 9) for s in range(1, 11) if a or s == 1]
    print("# rule size waves_started ring | Hz in seconds 1-3, Hz at the end")
    for j, h in zip(jobs, all_runs(work, jobs)):
        print(f"{j['rule']} {j['size']} {j['waves']} {j['seed']} | {h[1:4].mean():.1f} {end(h):.1f}")


def noise(work):
    """Background input (independent 1 mV events, 10 or 20 per s and neuron): from silence, from one wave. 300 s."""
    jobs = [dict(seconds=300, rule=r, size=a, seed=s, waves=k, noise_hz=n, sim=s) for r in ("realistic", "off", "original")
            for n in (10, 20) for a in (0, 5, 10) for k in (0, 1) for s in range(1, 11)]
    print("# rule events_per_s size waves_started ring(=simulation seed) | first second above 2 Hz | Hz in each 30 s")
    for j, h in zip(jobs, all_runs(work, jobs)):
        on = np.where(h > 2)[0]
        print(f"{j['rule']} {j['noise_hz']} {j['size']} {j['waves']} {j['seed']} | {on[0] if len(on) else '-'} | "
              + " ".join(f"{x:.1f}" for x in h.reshape(-1, 30).mean(1)))


def long(work):
    """1200 s from one or four waves, with and without noise: how often does the number of waves change?"""
    jobs = [dict(seconds=1200, rule="realistic", size=a, seed=s, waves=k, noise_hz=n, sim=s) for a in (0, 5, 10, 15)
            for n in (0, 10) for k in (1, 4) for s in range(1, 9)]
    print("# size events_per_s waves_started ring(=simulation seed) | changes of state (10 s means, rounded to waves) | waves in each 50 s")
    for j, h in zip(jobs, all_runs(work, jobs)):
        w = np.round(h[10:].reshape(-1, 10).mean(1) / 4.05).astype(int)
        print(f"{j['size']} {j['noise_hz']} {j['waves']} {j['seed']} | {int(np.sum(np.diff(w) != 0))} | "
              + " ".join(f"{x / 4.05:.1f}" for x in h.reshape(-1, 50).mean(1)))


def described(size, seed, result):
    """The text of a network with all the changes, and an @doc block for the app."""
    text = network("realistic", size, seed)
    text = text.split("// Written by code/make_networks.py.\n", 1)[-1]
    title = "The even ring" if size == 0 else f"Jittered ring: ±{size:g}° and ±{size:g} mm (seed {seed})"
    return (f"// @doc[start]\n// # {title}, more realistic\n//\n" + (f"// {result}\n//\n" if result else "")
            + "// The ring of ring-jitter with a 20 ms membrane leak, and synapses that are capped below threshold, compete for\n"
              "// a fixed total and learn by weight-dependent STDP.\n// @doc[end]\n//\n// Written by code/realistic.py.\n" + text)


def main():
    if sys.argv[1] == "--networks":
        for name, size, seed, result in NETWORKS:
            open(os.path.join(HERE, "..", name), "w").write(described(size, seed, result))
        return
    if sys.argv[1] == "--network":
        open(sys.argv[2], "w").write(described(float(sys.argv[4]), int(sys.argv[3]), ""))
        return
    work = sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp()
    {"phase": phase, "rules": rules, "count": count, "noise": noise, "long": long}[sys.argv[1]](work)


if __name__ == "__main__":
    main()
