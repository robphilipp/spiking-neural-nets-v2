"""Episodes of many waves: do they last, or does the ring go back to one wave?

  python3 code/episodes.py [WORK_DIR] > docs/data/episodes.txt

Runs, for 1200 s each, (1) the evenly spaced ring with simulation seeds 1-20 (the synapses release at random,
release=(), so the seed changes the run), and (2) jittered rings of sizes 1-12 (20 rings each, simulation seed 1).
Saves each run's rate per second (Hz per neuron) as WORK_DIR/*.npy (existing files are reused), then lists the
episodes: stretches above 6 Hz (one wave is about 4 Hz), with gaps of up to 3 s joined.
"""
import glob
import os
import re
import subprocess
import sys
import tempfile
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import pyarrow as pa
from pyarrow import ipc

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import make_networks as mk  # noqa: E402
from sweep import ENGINE, INPUTS  # noqa: E402

DUR = 1200
SIZES = [1, 2, 3, 4, 5, 6, 7, 8, 10, 12]


def one(work, mode, size, ring, sim):
    d = os.path.join(work, f"{mode}-a{size:g}-r{ring}-s{sim}")
    if os.path.exists(d + ".npy"):
        return
    net = mk.EVEN if size == 0 else d + ".boo"
    if size:
        open(net, "w").write(mk.jitter(ring, size, size))
    subprocess.run([ENGINE, "run", net, "--inputs", INPUTS, "--for", f"{DUR}s", "--seed", str(sim), "--shards", "1",
                    "--record", d, "-q", "--no-weights"], capture_output=True, check=True)
    t = np.asarray(ipc.open_stream(pa.memory_map(os.path.join(d, "spikes.arrows"))).read_all().column("t_ns")) / 1e9
    np.save(d + ".npy", np.histogram(t, bins=np.arange(0, DUR + 1, 1))[0] / 25)
    subprocess.run(["rm", "-rf", d, d + ".boo"])


def episodes(h):
    """(start s, length s, peak Hz) of each stretch above 6 Hz; gaps of up to 3 s are joined."""
    hi, out, i = h > 6, [], 0
    while i < len(h):
        if hi[i]:
            j = i
            while j + 1 < len(h) and (hi[j + 1] or (j + 4 < len(h) and hi[j + 2:j + 5].any())):
                j += 1
            out.append((i, j - i + 1, float(h[i:j + 1].max())))
            i = j + 1
        else:
            i += 1
    return out


def main():
    work = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()
    jobs = [("even", 0, 0, s) for s in range(1, 21)] + [("jit", a, r, 1) for a in SIZES for r in range(1, 21)]
    with ThreadPoolExecutor(4) as ex:
        list(ex.map(lambda j: one(work, *j), jobs))
    runs = defaultdict(list)
    for f in glob.glob(os.path.join(work, "*.npy")):
        m = re.match(r"(even|jit)-a([0-9.]+)-r(\d+)-s(\d+)\.npy", os.path.basename(f))
        runs[(m.group(1), float(m.group(2)))].append((int(m.group(3)), int(m.group(4)), np.load(f)))
    print(f"# {DUR} s runs. Rate: Hz per neuron (one wave is about 4 Hz). Episode: start s, length s, peak Hz.")
    print("even ring, by simulation seed:")
    for ring, sim, h in sorted(runs[("even", 0.0)], key=lambda x: x[1]):
        state = "silent (the wave never started)" if h[-10:].mean() < 1 else f"ends at {h[-10:].mean():.1f} Hz"
        print(f"  seed {sim:2d}: {state}; episodes: {[(e[0], e[1], round(e[2], 1)) for e in episodes(h)]}")
    print("jittered rings (angles +-A degrees, radii +-A mm), simulation seed 1:")
    for a in SIZES:
        v = runs[("jit", float(a))]
        ever = sum(1 for _, _, h in v if episodes(h))
        end = sum(1 for _, _, h in v if h[-10:].mean() > 6)
        back = [(ring, [(e[0], e[1]) for e in episodes(h)]) for ring, _, h in v if episodes(h) and h[-10:].mean() <= 6]
        print(f"  A={a:2d}: had an episode {ever:2d}/20, ends with many waves {end:2d}/20, back to one wave at the end: {back}")


if __name__ == "__main__":
    main()
