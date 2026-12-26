"""Shared helpers for the engram-assemblies measurements (the JSON written by measure.spec.ts).

A run is {"seed", "out", "mem", "feat", "weights"}. out[s] holds the spikes of each readout neuron (in design.json's
symbol order) in presentation s, mem[s] those of each of the 64 memory neurons, feat[s] those of each feature neuron
(if recorded). Symbol s % N is shown in presentation s.
"""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
DESIGN = json.load(open(os.path.join(HERE, "design.json")))
SYMS = DESIGN["symbols"]; N = len(SYMS); CODES = DESIGN["codes"]
SLOT_S = DESIGN["slot_ms"] / 1000
TRAIN_END = DESIGN["train_end_ms"] // DESIGN["slot_ms"]          # first slot after training
TEST_FROM = DESIGN.get("test_from_ms", DESIGN["train_end_ms"]) // DESIGN["slot_ms"]   # first test slot (after readout training, if any)
PARTIAL_FROM = DESIGN["partial_from_ms"] // DESIGN["slot_ms"]


def load(path):
    return {k.split("/")[-1]: v for k, v in json.load(open(path)).items()}


def readout_right(o, e):
    """The shown symbol's readout fired strictly more than every other readout, and fired at all."""
    other = max(v for i, v in enumerate(o) if i != e)
    return o[e] > other and o[e] > 0, o[e] - other


def assembly_match(m, e, top=None):
    """How the pool's activity matches the shown symbol's code: the share of the K most active neurons that are in
    the code (1.0 = exactly the assembly), and the best-matching code by summed spikes."""
    k = len(CODES[e]); top = top or k
    order = sorted(range(len(m)), key=lambda i: -m[i])[:top]
    share = sum(1 for i in order if i in CODES[e]) / top if sum(m) else 0
    score = [sum(m[i] for i in c) for c in CODES]
    best = max(range(len(CODES)), key=lambda j: score[j])
    return share, best == e and score[e] > 0


def stat(runs, a, b):
    """(% readout right, mean readout lead, mean assembly share, % pool decoded right) over slots [a, b)."""
    ok = tot = dec = 0; lead = share = 0.0
    for r in runs:
        for s in range(a, min(b, len(r["out"]))):
            e = s % N
            right, l = readout_right(r["out"][s], e)
            sh, d = assembly_match(r["mem"][s], e)
            tot += 1; ok += right; lead += l; share += sh; dec += d
    return ok * 100 / tot, lead / tot, share / tot, dec * 100 / tot
