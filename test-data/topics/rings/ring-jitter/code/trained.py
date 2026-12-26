"""Do the learned weights alone make the many waves? Start rings with exactly one wave, weights held fixed.

  python3 code/trained.py [WORK_DIR] > docs/data/trained.txt

For each size A and ring seed 1-20: run 60 s with learning (the usual input) and save the weights. Then start the ring
from rest with its weights fixed (learning off, no weight decay) by one pulse to all five cells of column 1, which
launches one wave, and run 300 s: once with the trained weights and once with the initial ones (all 1.5 mV).
(The usual input, five pulses 100 ms apart, won't do here: into the strong synapses of a trained ring it launches two
waves, even in the even ring.) Many waves: above 6 Hz per neuron over the last 10 s; silent: below 1 Hz. The last
columns are the same rings after 300 s of learning (docs/data/sweep-300s.txt).
"""
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_networks as mk  # noqa: E402
from sweep import ENGINE, INPUTS  # noqa: E402

DATA = os.path.join(HERE, "..", "docs", "data")
SIZES = [0, 2, 4, 5, 6, 7, 8, 9, 10, 12, 14]
TRAIN = ["--inputs", INPUTS]
ONE_WAVE = ["--stimulate", "hidden-10:6"]


def run(net, d, seconds, *extra):
    """The mean rate over the last 10 s, and the first second above 6 Hz (None: never). Hz per neuron."""
    subprocess.run([ENGINE, "run", net, "--for", f"{seconds}s", "--seed", "1", "--shards", "1",
                    "--record", d, "-q", "--no-weights", *extra], capture_output=True, check=True)
    t = np.asarray(ipc.open_stream(pa.memory_map(os.path.join(d, "spikes.arrows"))).read_all().column("t_ns")) / 1e9
    h = np.histogram(t, bins=np.arange(0, seconds + 1))[0] / 25
    on = np.where(h > 6)[0]
    return h[-10:].mean(), (int(on[0]) if len(on) else None)


def one(work, a, s):
    p = os.path.join(work, f"one{a}-{s}")
    text = mk.jitter(s, a, a)
    fixed = text.replace("decay=(time=100 s), ", "")
    assert fixed != text
    open(p + ".boo", "w").write(text)
    open(p + "-fixed.boo", "w").write(fixed)
    end, _ = run(p + ".boo", p + "-train", 60, *TRAIN, "--save-weights", p + ".weights")
    trained = run(p + "-fixed.boo", p + "-trained", 300, *ONE_WAVE, "--load-weights", p + ".weights",
                  "--freeze-plasticity", "--save-weights", p + "-after.weights")
    assert open(p + ".weights", "rb").read() == open(p + "-after.weights", "rb").read(), "the weights moved"
    initial = run(p + "-fixed.boo", p + "-initial", 300, *ONE_WAVE, "--freeze-plasticity")
    return a, s, end, trained, initial


def main():
    work = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()
    rows = [l.split() for l in open(os.path.join(DATA, "sweep-300s.txt")) if l[0] != "#"]
    learning = {(float(r[0]), int(r[1])): float(r[3]) for r in rows}
    with ThreadPoolExecutor(4) as ex:
        res = list(ex.map(lambda j: one(work, *j), [(a, s) for a in SIZES for s in range(1, 21)]))
    show = lambda r: f"{r[0]:.2f} {'-' if r[1] is None else r[1]}"  # noqa: E731
    print("# size seed end_of_training_hz | trained weights: hz onset_s | initial weights: hz onset_s | learning 300 s: hz")
    for a, s, end, tr, ini in res:
        print(f"{a} {s} {end:.2f} | {show(tr)} | {show(ini)} | {learning[(a, s)]:.2f}")
    many, silent = (lambda v: sum(x > 6 for x in v)), (lambda v: sum(x < 1 for x in v))
    print("# many waves (silent), of 20: size | end of training | trained weights | initial weights | learning 300 s")
    for a in SIZES:
        r = [x for x in res if x[0] == a]
        cols = [[x[2] for x in r], [x[3][0] for x in r], [x[4][0] for x in r], [learning[(a, x[1])] for x in r]]
        print(f"# {a:2d} | " + " | ".join(f"{many(v):2d} ({silent(v)})" for v in cols))
    late = lambda x: learning[(x[0], x[1])] > 6  # noqa: E731
    for lab, pick in [("broken at 60 s", lambda x: x[2] > 6),
                      ("one wave at 60 s, broken at 300 s with learning", lambda x: 1 < x[2] <= 6 and late(x)),
                      ("one wave at 60 s and at 300 s with learning", lambda x: 1 < x[2] <= 6 and not late(x))]:
        r = [x for x in res if pick(x)]
        v = [x[3][0] for x in r]
        print(f"# {lab}: {len(r)} rings (mean {np.mean([x[2] for x in r]):.1f} Hz at 60 s); from one wave with those "
              f"weights fixed: many waves {many(v)} (mean {np.mean([x for x in v if x > 6] or [0]):.1f} Hz), silent {silent(v)}")


if __name__ == "__main__":
    main()
