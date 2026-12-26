"""Sweep the jitter size: for each size A (angles +-A degrees, radii +-A mm) and ring seed, build the ring, run it,
and record when it first broke into many waves and its rate at the end.

  python3 code/sweep.py SIZES SEEDS SECONDS OUT.txt [WORK_DIR] [--no-learning] [--sim-seed N]
  e.g. python3 code/sweep.py 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14 20 300 docs/data/sweep-300s.txt

Needs the engine (target/release/spikes) and pyarrow, numpy. Output, one line per ring: size, seed, onset (first 1 s
bin above 6 Hz per neuron, or '-') and the mean rate over the last 10 s (Hz per neuron; one wave is about 4 Hz, a ring
"ends with many waves" if this is above 6). Runs four at a time; a 60 s run takes about half a second.
--no-learning turns STDP off (--freeze-plasticity): every weight stays at its initial 1.5 mV.
--sim-seed picks the simulation seed (default 1), which decides the random transmitter release.
"""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_networks  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, "..", "..", "..", "..", ".."))
ENGINE = os.path.join(ROOT, "target", "release", "spikes")
INPUTS = os.path.join(HERE, "..", "periodic-hidden-103.inputs.toml")


def one(work, size, seed, seconds, learning=True, sim=1):
    d = os.path.join(work, f"a{size:g}-s{seed}")
    open(d + ".boo", "w").write(make_networks.jitter(seed, size, size))
    subprocess.run([ENGINE, "run", d + ".boo", "--inputs", INPUTS, "--for", f"{seconds:g}s", "--seed", str(sim),
                    "--shards", "1", "--record", d, "-q", "--no-weights"]
                   + ([] if learning else ["--freeze-plasticity"]), capture_output=True, check=True)
    t = np.asarray(ipc.open_stream(pa.memory_map(os.path.join(d, "spikes.arrows"))).read_all().column("t_ns")) / 1e9
    h, _ = np.histogram(t, bins=np.arange(0, seconds + 1, 1))
    h = h / 25
    on = np.where(h > 6)[0]
    shutil.rmtree(d)
    os.remove(d + ".boo")
    return size, seed, (float(on[0]) if len(on) else None), float(h[-10:].mean())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("sizes")
    ap.add_argument("seeds", type=int)
    ap.add_argument("seconds", type=float)
    ap.add_argument("out")
    ap.add_argument("work", nargs="?")
    ap.add_argument("--no-learning", action="store_true")
    ap.add_argument("--sim-seed", type=int, default=1)
    args = ap.parse_args()
    sizes = [float(a) for a in args.sizes.split(",")]
    seeds, seconds, out = range(1, args.seeds + 1), args.seconds, args.out
    work = args.work or tempfile.mkdtemp()
    learning = not args.no_learning
    with ThreadPoolExecutor(4) as ex:
        res = list(ex.map(lambda x: one(work, *x, seconds, learning, args.sim_seed), [(a, s) for a in sizes for s in seeds]))
    note = ("" if learning else ", no learning") + ("" if args.sim_seed == 1 else f", simulation seed {args.sim_seed}")
    with open(out, "w") as f:
        f.write(f"# size seed onset_s last10s_hz  ({seconds:g} s runs{note})\n")
        for a, s, on, last in res:
            f.write(f"{a:g} {s} {on if on is not None else '-'} {last:.2f}\n")
    for a in sizes:
        r = [x for x in res if x[0] == a]
        print(f"A={a:4g}: ended with many waves {sum(x[3] > 6 for x in r):2d}/{len(r)}, silent {sum(x[3] < 1 for x in r):2d}")


if __name__ == "__main__":
    main()
