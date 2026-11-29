"""Shared helpers for the engram measurements (the JSON written by measure-long.spec.ts).

A run is {"seed", "slots", "weights"}. slots[s] holds the spikes of engrams L, T, X, 2, 4, 7 during presentation s
(600 ms each, slot 0 at t = 0). Symbol s % 6 is shown in slot s; training is slots 0-59 (0-36 s), recall from slot 60.
"""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, "data")
SYMS = ["L", "T", "X", "2", "4", "7"]
START = 60          # first slot after training (36 s)
SLOT_S = 0.6        # seconds per slot


def load(name):
    """A data file as {input-file basename: [runs]}."""
    with open(os.path.join(DATA, name) if not os.path.isabs(name) else name) as f:
        return {k.split("/")[-1]: v for k, v in json.load(f).items()}


def stat(runs, a, b, sym=None):
    """(% right, mean lead) over slots [a, b) of every run. Right: the shown symbol's engram fired strictly more
    than every other engram, and fired at all. Lead: its spikes minus the best other engram's."""
    ok = tot = 0
    leads = []
    for r in runs:
        for s in range(a, min(b, len(r["slots"]))):
            e = s % 6
            if sym is not None and e != sym:
                continue
            d = r["slots"][s]
            own = d[e]
            other = max(v for i, v in enumerate(d) if i != e)
            tot += 1
            ok += own > other and own > 0
            leads.append(own - other)
    return ok * 100 / tot, sum(leads) / len(leads)


def series(runs, bin_slots=24):
    """Bin centres (s), % right and mean lead, in bins of bin_slots presentations from the end of training."""
    n = len(runs[0]["slots"])
    xs, acc, lead = [], [], []
    for a in range(START, n, bin_slots):
        b = min(a + bin_slots, n)
        p, l = stat(runs, a, b)
        xs.append((a + b) / 2 * SLOT_S)
        acc.append(p)
        lead.append(l)
    return xs, acc, lead


def mean_weights(runs, i):
    """(time s, mean own-pixel weight, mean other-pixel weight) of weight sample i, over engrams and runs."""
    t = runs[0]["weights"][i]["slot"] * SLOT_S + SLOT_S
    own = sum(sum(r["weights"][i]["w"][e][0] for e in range(6)) / 6 for r in runs) / len(runs)
    oth = sum(sum(r["weights"][i]["w"][e][1] for e in range(6)) / 6 for r in runs) / len(runs)
    return t, own, oth
