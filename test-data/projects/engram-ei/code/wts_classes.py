"""Weights by class from a saved weights file (`spikes run --save-weights`), for runs recorded without weights.

    python wts_classes.py WEIGHTS [A=0-79 B=80-159 ...]

For each named range of exc cells: the mean E->E weight within it, into it from the other exc cells, out of it to
them, and the mean I->E weight onto it; then the same for the exc cells in no range ("rest"), and the share of E->E
weights within each range that sit at zero. Every E->E connection is pooled (all synapse types from exc to exc).
"""
import sys
from collections import defaultdict

import numpy as np

from seq_weights import load


def main():
    rows, _ = load(sys.argv[1])
    ranges = {}
    for a in sys.argv[2:] or ["A=0-79"]:
        name, span = a.split("=")
        lo, hi = (int(x) for x in span.split("-"))
        ranges[name] = (lo, hi)

    def group(n):
        if not n.startswith("exc-"):
            return None
        k = int(n[4:])
        for name, (lo, hi) in ranges.items():
            if lo <= k <= hi:
                return name
        return "rest"

    ee, ie = defaultdict(list), defaultdict(list)
    for post, _, pre, w, _ in rows:
        gpost = group(post)
        if gpost is None:
            continue
        if pre.startswith("exc-"):
            ee[(group(pre), gpost)].append(w)
        elif pre.startswith("inh"):
            ie[gpost].append(w)
    mean = lambda ws: np.mean(ws) if ws else np.nan
    print(f"{'group':8s} {'within':>8s} {'in':>8s} {'out':>8s} {'I->E':>8s} {'at 0':>6s}")
    for g in list(ranges) + ["rest"]:
        within = ee[(g, g)]
        into = [w for (a, b), ws in ee.items() if b == g and a != g for w in ws]
        out = [w for (a, b), ws in ee.items() if a == g and b != g for w in ws]
        zero = np.mean(np.asarray(within) == 0) if within else np.nan
        print(f"{g:8s} {mean(within):8.3f} {mean(into):8.3f} {mean(out):8.3f} {mean(ie[g]):8.2f} {zero:6.1%}")


if __name__ == "__main__":
    main()
