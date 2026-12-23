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

# (file, seed, degrees, mm): the networks the notes discuss
NETWORKS = [
    ("network-angle5-s1.boo", 1, 5, 0),
    ("network-5-s1.boo", 1, 5, 5), ("network-5-s2.boo", 2, 5, 5), ("network-5-s3.boo", 3, 5, 5),
    ("network-10-s1.boo", 1, 10, 10), ("network-10-s2.boo", 2, 10, 10), ("network-10-s3.boo", 3, 10, 10),
]


def jitter(seed, deg, mm, src=EVEN):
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
        what = f"angles +-{deg:g} degrees and radii +-{mm:g} mm"
    else:
        text = re.sub(r"phi=([0-9.]+) rad", angle_only, text)
        what = f"angles +-{deg:g} degrees"
    return (f"// The evenly spaced ring (ring-even-spaced) with {what} at random (seed {seed}).\n"
            f"// Written by code/make_networks.py.\n" + text)


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--one":
        out, seed, deg, mm = sys.argv[2], int(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5])
        open(out, "w").write(jitter(seed, deg, mm))
        return
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..")
    for name, seed, deg, mm in NETWORKS:
        open(os.path.join(out, name), "w").write(jitter(seed, deg, mm))


if __name__ == "__main__":
    main()
