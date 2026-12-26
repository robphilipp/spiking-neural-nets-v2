"""Writes jittered copies of the evenly spaced ring (../ring-even-spaced/network.boo).

  python3 code/make_networks.py [PROJECT_DIR]            # the networks this project ships (list below)
  python3 code/make_networks.py --one OUT.boo SEED DEG MM  # one ring: angles +-DEG degrees, radii +-MM mm

Every neuron keeps its height z; its angle moves by a uniform random amount in [-DEG, +DEG] degrees and, if MM > 0,
its radius by a uniform random amount in [-MM, +MM] mm (radius drawn first, then angle, from random.Random(SEED)).
With the same seed, a bigger DEG/MM scales the same random offsets: seed s at size 10 is seed s at size 5, doubled.
Everything else (types, weights, learning, connections) is copied unchanged.
"""
import math
import os
import random
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
EVEN = os.path.join(HERE, "..", "..", "ring-even-spaced", "network.boo")

# (file, seed, degrees, mm, what it does): the networks the notes discuss. The last text goes into the file's @doc
# block, which the app shows. All with simulation seed 1 and the project's input; results in docs/notes.md.
NETWORKS = [
    ("network-angle5-s1.boo", 1, 5, 0,
     "Behaves like the even ring: one wave, with spike times moved by a few ms. Still one wave after 1200 s."),
    ("network-5-s1.boo", 1, 5, 5,
     "One wave with looser volleys (6-8 ms wide, against 1-1.5 ms in the even ring). Still one wave after 1200 s."),
    ("network-5-s2.boo", 2, 5, 5,
     "One wave with looser volleys for the first minute, then breaks into many waves from about 84 s."),
    ("network-5-s3.boo", 3, 5, 5,
     "One wave with looser volleys (6-8 ms wide, against 1-1.5 ms in the even ring). Still one wave after 1200 s."),
    ("network-10-s1.boo", 1, 10, 10,
     "Breaks into many waves from about 22 s: the rate climbs in steps from 4 Hz to about 36 Hz per neuron by 60 s."),
    ("network-10-s2.boo", 2, 10, 10,
     "One wave for the first minute, then breaks into many waves from about 75 s."),
    ("network-10-s3.boo", 3, 10, 10,
     "One wave for the first minute, then breaks into many waves from about 106 s."),
]


def jitter(seed, deg, mm, src=EVEN, result=None):
    rng = random.Random(seed)

    def angle_only(m):
        return f"phi={float(m.group(1)) + math.radians(rng.uniform(-deg, deg)):.4f} rad"

    def both(m):
        r = float(m.group(1)) + rng.uniform(-mm, mm)
        phi = float(m.group(2)) + math.radians(rng.uniform(-deg, deg))
        return f"r={r:.2f} mm, phi={phi:.4f} rad"

    text = open(src).read()
    if mm > 0:
        text = re.sub(r"r=([0-9.]+) mm, phi=([0-9.]+) rad", both, text)
        size = f"±{deg:g}° and ±{mm:g} mm"
        what = f"angle moved by up to ±{deg:g}° and its radius by up to ±{mm:g} mm"
    else:
        text = re.sub(r"phi=([0-9.]+) rad", angle_only, text)
        size = f"±{deg:g}°, angles only"
        what = f"angle moved by up to ±{deg:g}°"
    result = f"// {result}\n//\n" if result else ""
    return (f"// @doc[start]\n// # Jittered ring: {size} (seed {seed})\n//\n{result}"
            f"// The evenly spaced ring (ring-even-spaced) with every neuron's {what}, at random.\n"
            f"// @doc[end]\n//\n// Written by code/make_networks.py.\n" + text)


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--one":
        out, seed, deg, mm = sys.argv[2], int(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5])
        open(out, "w").write(jitter(seed, deg, mm))
        return
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..")
    for name, seed, deg, mm, result in NETWORKS:
        open(os.path.join(out, name), "w").write(jitter(seed, deg, mm, result=result))


if __name__ == "__main__":
    main()
