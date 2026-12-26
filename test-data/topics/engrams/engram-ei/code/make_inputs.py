"""Writes the input files of engram-ei and of the projects split from it. Edit this and run it again rather than
editing the .inputs.toml files.

    code/make_all_inputs.sh           every project's files, each with its settings
    python code/make_inputs.py        engram-ei's files, and the wm-* and seq-* files with the settings in the environment

OUT=DIR writes the files into DIR instead (and their test JSONs into DIR/code), and ONLY=PREFIX,... writes only the files
whose names start with one of the prefixes. By default wm-* go to ../engram-working-memory and seq-* to
../engram-sequences-compressed.

- baseline.inputs.toml: background only, learning off (step 1).
- encode-and-recall.inputs.toml: encode assembly A (exc-0 to exc-79) for 20 s with learning on only while it is
  stimulated, then cue 10-80% of it (steps 2-4).
- control.inputs.toml: the same stimulation and cues with learning off throughout.
- three-assemblies.inputs.toml: encode A, B and C one after another (B and C share 20 cells), then cue half and a
  quarter of each (step 5).
- link-short.inputs.toml, link-long.inputs.toml: memories A and B, each a moderate drive to a random pool of 200
  exc cells (the pools share about 40 cells by chance), encoded 2 s or 60 s apart; then cues to part of each pool
  (step 6). The pools are written to code/pools.json for the analysis.
- continual-310.inputs.toml, continual-610.inputs.toml: the three assemblies with learning on throughout (the gate
  never fires), then background only, and the cues of three-assemblies at the end (step 7).
- continual-rehearse.inputs.toml: continual-310 plus rehearsal: 5 cue kicks to half of each assembly every 30 s.
"""
import json
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
PROJECT = os.path.dirname(HERE)
OUT = os.environ.get("OUT", "")
ONLY = tuple(p for p in os.environ.get("ONLY", "").split(",") if p)
FILE_PREFIX = os.environ.get("FILE_PREFIX", "")   # put before every file's name (engram-core's files: core-)
HOMES = {"wm": "../engram-working-memory", "seq": "../engram-sequences-compressed"}


def home(name):
    """The project folder a file belongs in."""
    return OUT or os.path.normpath(os.path.join(PROJECT, HOMES.get(name.split("-")[0].split(".")[0], ".")))


def wanted(name):
    return not ONLY or name.startswith(ONLY)


def write_json(name, value):
    if wanted(name):
        folder = os.path.join(home(name), "code")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, name), "w") as f:
            json.dump(value, f, indent=1)

ASSEMBLY = range(0, 80)          # assembly A: exc-0 to exc-79
ENCODE_END_MS = 20000            # 10 presentations, 1 s on, 1 s off
CUE_FRACTIONS = [0.1, 0.2, 0.4, 0.6, 0.8]
CUE_FROM_MS = 25000              # each fraction gets a 5 s block, a 20 ms kick every 500 ms
CUE_BLOCK_MS = 5000
DURATION_S = 50


def regex(cells):
    return "^exc-(" + "|".join(str(i) for i in cells) + ")$"


# The neurons that get the inhibitory background. INH_PREFIX=inh includes inhA, inhB and inhC, for networks with an
# inhibitory engram per assembly (step9-disinh.boo); in the others it means the same cells.
INH_PREFIX = os.environ.get("INH_PREFIX", "inh-")


def background():
    return f'''
[[source]]
name = "background-exc"
kind = "poisson"
neurons = {{ prefix = "exc-" }}
hz = 200
mv = 2.5

[[source]]
name = "background-inh"
kind = "poisson"
neurons = {{ prefix = "{INH_PREFIX}" }}
hz = 200
mv = 2.5
'''


# NO_GATE=1: leave the gate's source out, for networks that always learn (phase 4's core.boo has no gate neuron).
NO_GATE = os.environ.get("NO_GATE", "") == "1"


def gate(formula, duration_s, comment):
    if NO_GATE:
        return ""
    return f'''
# {comment}
[[source]]
name = "gate"
kind = "signal"
neurons = {{ prefix = "gate" }}
duration = "{duration_s} s"
formula = "{formula}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
'''


def encode():
    return f'''
# Encoding: assembly A (exc-0 to exc-79) gets 400 Hz x 2.5 mV of extra input, 1 s on and 1 s off, until {ENCODE_END_MS / 1000:.0f} s.
[[source]]
name = "encode-A"
kind = "signal"
neurons = {{ regex = "{regex(ASSEMBLY)}" }}
duration = "{ENCODE_END_MS / 1000:.0f} s"
formula = "pulse(t, 2000, 1000)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 400, mv = 2.5 }}
'''


def cues():
    out = []
    first = ASSEMBLY.start
    for j, f in enumerate(CUE_FRACTIONS):
        k = int(len(ASSEMBLY) * f)
        t0 = CUE_FROM_MS + j * CUE_BLOCK_MS
        t1 = t0 + CUE_BLOCK_MS
        out.append(f'''
# Recall cue: the first {k} cells of A ({int(f * 100)}%), a 20 ms kick (500 Hz x 4 mV) every 500 ms, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "cue-{int(f * 100)}"
kind = "signal"
neurons = {{ regex = "{regex(range(first, first + k))}" }}
duration = "{DURATION_S} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 500, 20)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 500, mv = 4 }}
''')
    return "".join(out)


# Step 5: three assemblies, encoded one after another. B and C overlap by 20 cells (exc-140 to exc-159).
MULTI = {"A": range(0, 80), "B": range(80, 160), "C": range(140, 220)}
MULTI_ENCODE_MS = 20000          # each assembly: 10 presentations, 1 s on, 1 s off
MULTI_CUE_FROM_MS = 65000
# Cued cells: a part of each assembly that no other assembly contains.
MULTI_CUES = [("A-50", range(0, 40)), ("B-50", range(80, 120)), ("C-50", range(180, 220)),
              ("A-25", range(0, 20)), ("B-25", range(80, 100)), ("C-25", range(200, 220))]
MULTI_DURATION_S = 95


def multi():
    out = []
    for j, (name, cells) in enumerate(MULTI.items()):
        t0, t1 = j * MULTI_ENCODE_MS, (j + 1) * MULTI_ENCODE_MS
        out.append(f'''
# Encoding {name} (exc-{cells.start} to exc-{cells.stop - 1}): 400 Hz x 2.5 mV of extra input, 1 s on and 1 s off, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "encode-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{MULTI_DURATION_S} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 2000, 1000)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 400, mv = 2.5 }}
''')
    for j, (name, cells) in enumerate(MULTI_CUES):
        t0 = MULTI_CUE_FROM_MS + j * CUE_BLOCK_MS
        t1 = t0 + CUE_BLOCK_MS
        out.append(f'''
# Recall cue {name}: exc-{cells.start} to exc-{cells.stop - 1}, a 20 ms kick (500 Hz x 4 mV) every 500 ms, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "cue-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{MULTI_DURATION_S} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 500, 20)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 500, mv = 4 }}
''')
    return "".join(out)


# Step 6: allocation and linking.
POOL_SIZE = 200
POOL_SEED = 6
LINK_ENCODE_MS = 20000           # 10 presentations, 1 s on, 1 s off
LINK_GAPS_S = {"short": 2, "long": 60}
LINK_DRIVE = {"max_hz": 250, "mv": 2.5}   # 150 Hz: too little learning; 350 Hz: the memories bind even without excitability
LINK_CUE_FRACTION = 0.5          # of the cells in one pool and not the other


def pools():
    rng = random.Random(POOL_SEED)
    a = sorted(rng.sample(range(1000), POOL_SIZE))
    b = sorted(rng.sample(range(1000), POOL_SIZE))
    return {"A": a, "B": b}


def link(gap_s):
    p = pools()
    a_only = [c for c in p["A"] if c not in p["B"]]
    b_only = [c for c in p["B"] if c not in p["A"]]
    rng = random.Random(POOL_SEED + 1)
    cue = {"A": sorted(rng.sample(a_only, int(len(a_only) * LINK_CUE_FRACTION))),
           "B": sorted(rng.sample(b_only, int(len(b_only) * LINK_CUE_FRACTION)))}
    t_b = LINK_ENCODE_MS + gap_s * 1000
    starts = {"A": 0, "B": t_b}
    cue_from = t_b + LINK_ENCODE_MS + 5000
    end_ms = cue_from + 2 * CUE_BLOCK_MS
    out = []
    for name, t0 in starts.items():
        t1 = t0 + LINK_ENCODE_MS
        out.append(f'''
# Encoding {name}: its pool of {POOL_SIZE} cells gets {LINK_DRIVE["max_hz"]} Hz x {LINK_DRIVE["mv"]} mV of extra input, 1 s on and 1 s off, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "encode-{name}"
kind = "signal"
neurons = {{ regex = "{regex(p[name])}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 2000, 1000)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {LINK_DRIVE["max_hz"]}, mv = {LINK_DRIVE["mv"]} }}
''')
    for j, name in enumerate(["A", "B"]):
        t0 = cue_from + j * CUE_BLOCK_MS
        t1 = t0 + CUE_BLOCK_MS
        out.append(f'''
# Recall cue {name}: half of the cells in {name}'s pool and not the other's, a 20 ms kick every 500 ms, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "cue-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cue[name])}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 500, 20)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 500, mv = 4 }}
''')
    enc = f"((t < {LINK_ENCODE_MS} ? 1 : 0) + (t >= {t_b} ? 1 : 0) * (t < {t_b + LINK_ENCODE_MS} ? 1 : 0))"
    gate_src = gate(f"1 - {enc} * pulse(t, 2000, 1000)", end_ms // 1000,
                    "Learning gate: the gate fires at about 100 Hz whenever no memory is being encoded.")
    meta = {"pools": p, "cues": cue, "encode": {k: [v, v + LINK_ENCODE_MS] for k, v in starts.items()},
            "cue_blocks": {n: [cue_from + j * CUE_BLOCK_MS, cue_from + (j + 1) * CUE_BLOCK_MS] for j, n in enumerate("AB")},
            "end_ms": end_ms}
    return "".join(out) + gate_src, meta


# Step 7: continual learning (no gate).
CONTINUAL_DURATIONS_S = [310, 610]
REHEARSE_EVERY_MS = 30000
REHEARSE_KICKS = 5


def continual(duration_s, rehearse=False):
    out = []
    end = len(MULTI) * MULTI_ENCODE_MS
    for j, (name, cells) in enumerate(MULTI.items()):
        t0, t1 = j * MULTI_ENCODE_MS, (j + 1) * MULTI_ENCODE_MS
        out.append(f'''
# Encoding {name} (exc-{cells.start} to exc-{cells.stop - 1}): 400 Hz x 2.5 mV of extra input, 1 s on and 1 s off, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "encode-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{duration_s} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 2000, 1000)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 400, mv = 2.5 }}
''')
    cue_from = duration_s * 1000 - len(MULTI_CUES) * CUE_BLOCK_MS
    for j, (name, cells) in enumerate(MULTI_CUES):
        t0 = cue_from + j * CUE_BLOCK_MS
        t1 = t0 + CUE_BLOCK_MS
        out.append(f'''
# Recall cue {name}: exc-{cells.start} to exc-{cells.stop - 1}, a 20 ms kick (500 Hz x 4 mV) every 500 ms, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "cue-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{duration_s} s"
formula = "(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0) * pulse(t, 500, 20)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 500, mv = 4 }}
''')
    if rehearse:
        for j, (name, cells) in enumerate(list(MULTI_CUES)[:3]):
            off = end + j * (REHEARSE_EVERY_MS // 3)
            stop = cue_from - CUE_BLOCK_MS * 2
            out.append(f'''
# Rehearsal of {name[0]}: {REHEARSE_KICKS} kicks to exc-{cells.start} to exc-{cells.stop - 1}, 500 ms apart, every {REHEARSE_EVERY_MS // 1000} s, {off / 1000:.0f}-{stop / 1000:.0f} s.
[[source]]
name = "rehearse-{name[0]}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{duration_s} s"
formula = "(t >= {off} ? 1 : 0) * (t < {stop} ? 1 : 0) * pulse(t - {off}, {REHEARSE_EVERY_MS}, {REHEARSE_KICKS * 500}) * pulse(t, 500, 20)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 500, mv = 4 }}
''')
    return "".join(out) + gate("0", duration_s, "Learning on throughout: the gate never fires."), cue_from


# Step 8: working memory. Two disjoint assemblies, A and B, encoded as in step 5; then trials, each in its own slot:
# a 300 ms presentation of one assembly (the cue), and a readout pulse to every exc cell a delay after the cue ends.
WM = {"A": range(0, 80), "B": range(80, 160)}
WM3 = dict(WM, C=range(160, 240))   # the capacity test's three
WM_ENCODE_MS = 20000
WM_GAP_MS = int(os.environ.get("WM_GAP_MS", 0))   # background only between one encoding and the next


def wm_layout(assemblies):
    """The encoding starts, the end of encoding and the first trial's start, for a set of assemblies."""
    starts = [j * (WM_ENCODE_MS + WM_GAP_MS) for j in range(len(assemblies))]
    end = starts[-1] + WM_ENCODE_MS
    return starts, end, end + 5000


WM_ENCODE_STARTS, WM_ENCODE_END_MS, WM_TRIALS_FROM_MS = wm_layout(WM)
WM_SLOT_MS = 8000                # long enough for facilitation to fade after the readout before the next cue
WM_CUE_MS = int(os.environ.get("WM_CUE_MS", 300))
WM_DELAYS_MS = [500, 1000, 2000, 4000]
WM_REFRESH_MS = int(os.environ.get("WM_REFRESH_MS", 0))   # refresh pulses through the delay, every this many ms (0: none)
WM_CLEAR_MS = int(os.environ.get("WM_CLEAR_MS", 0))   # an inhibitory pulse this long, 1 s before each slot ends (0: none)
WM_CLEAR = {"max_hz": int(os.environ.get("WM_CLEAR_HZ", 400)), "mv": float(os.environ.get("WM_CLEAR_MV", 2.5))}
WM_LEARN_TRIALS = os.environ.get("WM_LEARN_TRIALS", "") == "1"   # learning on through the trials (gate quiet)
WM_HOLD = os.environ.get("WM_HOLD", "") == "1"   # drive the "holder" neuron (step 8a's network) through the trials
WM_FREEZE_OPEN_MS = int(os.environ.get("WM_FREEZE_OPEN_MS", 0))   # drive the "freezer" neuron except this long from each cue (0: none)
WM_FORGET_MS = int(os.environ.get("WM_FORGET_MS", 0))   # drive the "forgetter" neuron this long, 1 s before each slot ends (0: none)
WM_FREEZE_ENCODING = os.environ.get("WM_FREEZE_ENCODING", "") == "1"   # drive the "freezer" neuron until the trials, then never
WM_READOUT = {"ms": int(os.environ.get("WM_READOUT_MS", 30)), "max_hz": int(os.environ.get("WM_READOUT_HZ", 300)),
              "mv": float(os.environ.get("WM_READOUT_MV", 2.5))}


def window(t0, t1):
    return f"(t >= {t0} ? 1 : 0) * (t < {t1} ? 1 : 0)"


def wm_trials():
    """Per slot: (label, slot start, cues [(assembly, start)], readout start): each delay for A, then B, then two
    with no cue."""
    trials = [(name, d) for d in WM_DELAYS_MS for name in WM] + [(None, WM_DELAYS_MS[1])] * 2
    out = []
    for j, (name, d) in enumerate(trials):
        t0 = WM_TRIALS_FROM_MS + j * WM_SLOT_MS
        out.append((name, t0, [(name, t0)] if name else [], t0 + WM_CUE_MS + d))
    return out


# The distractor protocol: a cue, then the other assembly as a distractor, then the readout; with the single cues and
# no cue as controls. Times from the slot start.
WM_DISTRACT_AT_MS = 1000         # the distractor's start
WM_DISTRACT_READ_MS = 2300       # the readout: 2 s after the first cue ends, 1 s after the distractor ends


def wm_distractor_trials():
    """As wm_trials, for the distractor protocol: A then B, B then A, A alone, B alone (twice each), and no cue."""
    plan = [("A", "B"), ("B", "A"), ("A",), ("B",)] * 2 + [()] * 2
    out = []
    for j, cues in enumerate(plan):
        t0 = WM_TRIALS_FROM_MS + j * WM_SLOT_MS
        label = ">".join(cues) or None
        out.append((label, t0, [(c, t0 + k * WM_DISTRACT_AT_MS) for k, c in enumerate(cues)], t0 + WM_DISTRACT_READ_MS))
    return out


# The capacity protocol: three cues, 1 s apart, then the readout; with each single cue and no cue as controls.
WM_CAPACITY_READ_MS = 3300       # the readout: 1 s after the last cue ends


def wm_capacity_trials():
    """As wm_trials, for three assemblies: A, B, C in three orders, each alone, and no cue."""
    trials_from = wm_layout(WM3)[2]
    plan = [("A", "B", "C"), ("C", "B", "A"), ("B", "C", "A"), ("A",), ("B",), ("C",), (), ()]
    out = []
    for j, cues in enumerate(plan):
        t0 = trials_from + j * WM_SLOT_MS
        label = ">".join(cues) or None
        out.append((label, t0, [(c, t0 + k * WM_DISTRACT_AT_MS) for k, c in enumerate(cues)], t0 + WM_CAPACITY_READ_MS))
    return out


def wm_inputs(trials, assemblies=WM):
    starts, _, trials_from = wm_layout(assemblies)
    end_ms = trials_from + len(trials) * WM_SLOT_MS
    r = WM_READOUT
    out = []
    for j, (name, cells) in enumerate(assemblies.items()):
        t0 = starts[j]; t1 = t0 + WM_ENCODE_MS
        out.append(f'''
# Encoding {name} (exc-{cells.start} to exc-{cells.stop - 1}): 400 Hz x 2.5 mV of extra input, 1 s on and 1 s off, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "encode-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{window(t0, t1)} * pulse(t, 2000, 1000)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 400, mv = 2.5 }}
''')
    for name, cells in assemblies.items():
        cue_at = [t for _, _, cues, _ in trials for n, t in cues if n == name]
        out.append(f'''
# Cue {name}: the encoding drive to all of {name} for {WM_CUE_MS} ms, at {", ".join(f"{t / 1000:g}" for t in cue_at)} s.
[[source]]
name = "cue-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + WM_CUE_MS) for t in cue_at)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 400, mv = 2.5 }}
''')
    reads = [tr for _, _, _, tr in trials]
    if WM_REFRESH_MS:
        pulses = [t for _, _, cues, tr in trials if cues
                  for t in range(cues[-1][1] + WM_CUE_MS + WM_REFRESH_MS, tr - WM_REFRESH_MS // 2, WM_REFRESH_MS)]
        out.append(f'''
# Refresh: the readout pulse every {WM_REFRESH_MS} ms through each delay after a cue, so a facilitated assembly reignites
# and stays facilitated.
[[source]]
name = "readout-refresh"
kind = "signal"
neurons = {{ prefix = "exc-" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + r["ms"]) for t in pulses)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {r["max_hz"]}, mv = {r["mv"]} }}
''')
    out.append(f'''
# Readout: every exc cell gets {r["max_hz"]} Hz x {r["mv"]} mV for {r["ms"]} ms, at {", ".join(f"{t / 1000:g}" for t in reads)} s.
[[source]]
name = "readout"
kind = "signal"
neurons = {{ prefix = "exc-" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + r["ms"]) for t in reads)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {r["max_hz"]}, mv = {r["mv"]} }}
''')
    if WM_HOLD:
        out.append(f'''
# Hold: the holder neuron fires at about 100 Hz from {trials_from / 1000:g} s to the end, releasing "hold", which turns up
# E->E transmission (step8-persistent.boo). Off during encoding.
[[source]]
name = "holder"
kind = "signal"
neurons = {{ prefix = "holder" }}
duration = "{end_ms / 1000:.0f} s"
formula = "t >= {trials_from} ? 1 : 0"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
''')
    if WM_FREEZE_OPEN_MS:
        opens = [t for _, _, cues, _ in trials for _, t in cues]
        out.append(f'''
# Freeze: the freezer neuron fires at about 100 Hz except for {WM_FREEZE_OPEN_MS} ms from each cue's start, releasing "freeze", which
# stops the fast E->E layer learning (step8-gated.boo): it learns only from what a cue sets going.
[[source]]
name = "freezer"
kind = "signal"
neurons = {{ prefix = "freezer" }}
duration = "{end_ms / 1000:.0f} s"
formula = "1 - ({" + ".join(window(t, t + WM_FREEZE_OPEN_MS) for t in opens)})"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
''')
    if WM_FREEZE_ENCODING:
        out.append(f'''
# Freeze: the freezer neuron fires at about 100 Hz until the trials start at {trials_from / 1000:g} s, releasing "freeze", which
# stops the fast E->E layer learning (step8-gated.boo) during encoding; through the trials it learns all the time.
[[source]]
name = "freezer"
kind = "signal"
neurons = {{ prefix = "freezer" }}
duration = "{end_ms / 1000:.0f} s"
formula = "t < {trials_from} ? 1 : 0"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
''')
    if WM_FORGET_MS:
        forgets = [t0 + WM_SLOT_MS - 1000 for _, t0, _, _ in trials]
        out.append(f'''
# Forget: the forgetter neuron fires at about 100 Hz for {WM_FORGET_MS} ms, 1 s before each trial ends, releasing "forget",
# which wipes the fast E->E and anti-Hebbian I->E layers (step8-forget.boo): each trial starts clean.
[[source]]
name = "forgetter"
kind = "signal"
neurons = {{ prefix = "forgetter" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + WM_FORGET_MS) for t in forgets)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
''')
    if WM_CLEAR_MS:
        clears = [t0 + WM_SLOT_MS - 1000 for _, t0, _, _ in trials]
        out.append(f'''
# Clear: every inh cell gets {WM_CLEAR["max_hz"]} Hz x {WM_CLEAR["mv"]} mV for {WM_CLEAR_MS} ms, 1 s before each trial ends, so a held
# assembly is switched off before the next cue.
[[source]]
name = "clear"
kind = "signal"
neurons = {{ prefix = "inh-" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + WM_CLEAR_MS) for t in clears)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {WM_CLEAR["max_hz"]}, mv = {WM_CLEAR["mv"]} }}
''')
    encoding = " + ".join(window(t, t + WM_ENCODE_MS) for t in starts)
    learn_trials = f" * (t < {trials_from} ? 1 : 0)" if WM_LEARN_TRIALS else ""
    out.append(gate(f"(1 - ({encoding}) * pulse(t, 2000, 1000)){learn_trials}", end_ms // 1000,
                    "Learning gate: the gate fires whenever no assembly is being encoded, so cues and readouts don't learn."))
    return "".join(out), trials, end_ms


def write_wm_json(name, trials, end_ms, assemblies=WM):
    """The trials of a wm-* input file, for wm_stats.py: per trial its label, first cue, all cues and readout."""
    write_json(name, {"assemblies": {n: [c.start, c.stop - 1] for n, c in assemblies.items()}, "cue_ms": WM_CUE_MS,
                   "readout_ms": WM_READOUT["ms"], "end_ms": end_ms, "slot_ms": WM_SLOT_MS,
                   "clear_ms": WM_CLEAR_MS,
                   "trials": [dict({"cued": label, "cue": cues[0][1] if cues else t0, "readout": tr},
                                   **({"cues": [{"name": n, "at": t} for n, t in cues]} if len(cues) > 1 else {}))
                              for label, t0, cues, tr in trials]})


# Step 9: sequences. A, B and C are encoded as in wm-capacity; each is cued on its own (the test before training);
# then the sequence A, B, C is shown again and again, compressed (30 ms each, back to back, like a theta sequence or
# a replay), with learning on; then the same test again. Does a cue to A now drive B and C, and not the other way?
# Compressed, most spike pairs in training cross from one element to the next in order; with 200 ms elements
# (SEQ_STEP_MS=200 SEQ_REPS=20 SEQ_EVERY_MS=1500) they are mostly within an element and the order is hard to learn.
SEQ_SIZE = int(os.environ.get("SEQ_SIZE", 80))           # cells per assembly (step 9e's larger assemblies: 120)
SEQ = WM3 if SEQ_SIZE == 80 else {n: range(k * SEQ_SIZE, (k + 1) * SEQ_SIZE) for k, n in enumerate("ABC")}
SEQ_STEP_MS = int(os.environ.get("SEQ_STEP_MS", 30))      # each element of a training presentation
SEQ_REPS = int(os.environ.get("SEQ_REPS", 100))           # training presentations
SEQ_GAP_MS = int(os.environ.get("SEQ_GAP_MS", 0))         # between one element of a presentation and the next
SEQ_GAP_JITTER_MS = int(os.environ.get("SEQ_GAP_JITTER_MS", 0))   # each gap drawn uniformly from SEQ_GAP_MS +- this (fixed draws)
SEQ_SPLIT = os.environ.get("SEQ_SPLIT", "") == "1"        # in training, only the sequence layer learns (step9-split.boo)
SEQ_EVERY_MS = int(os.environ.get("SEQ_EVERY_MS", 500))   # from one presentation's start to the next
SEQ_CUE_MS = int(os.environ.get("SEQ_CUE_MS", 100))       # a test cue: the encoding drive to all of one assembly
SEQ_CUE_FRACTION = float(os.environ.get("SEQ_CUE_FRACTION", 1))   # below 1: cue only the first part of the assembly
SEQ_TEST_EVERY_MS = 3000
SEQ_TESTS = int(os.environ.get("SEQ_TESTS", 5))   # each assembly is cued this many times per test block
SEQ_DRIVE = {"max_hz": 400, "mv": 2.5}


# Replay: each test is a cue, then SEQ_PULSES weak pulses to every exc cell, one every SEQ_PULSE_EVERY_MS (like theta
# cycles) from SEQ_PULSE_EVERY_MS after the cue ends; with no-cue tests (pulses only) as the control. Each pulse
# ignites whichever assembly is most primed: in order, B after a cue to A, then C.
SEQ_PULSES = int(os.environ.get("SEQ_PULSES", 6))
SEQ_PULSE_EVERY_MS = int(os.environ.get("SEQ_PULSE_EVERY_MS", 100))
SEQ_PULSE_OFFSET_MS = int(os.environ.get("SEQ_PULSE_OFFSET_MS", 0))   # the first pulse from the cue's start (0: one period after its end)
SEQ_PULSE = {"ms": int(os.environ.get("SEQ_PULSE_MS", 20)), "max_hz": int(os.environ.get("SEQ_PULSE_HZ", 200)),
             "mv": float(os.environ.get("SEQ_PULSE_MV", 2.5))}


def seq_layout(kinds=len(SEQ)):
    """(test-before start, training start, test-after start, end), in ms, with `kinds` kinds of test."""
    _, enc_end, before = wm_layout(SEQ)
    block = SEQ_TESTS * kinds * SEQ_TEST_EVERY_MS
    train = before + block
    after = train + SEQ_REPS * SEQ_EVERY_MS + 5000
    return before, train, after, after + block


def seq_inputs(replay=False):
    names = list(SEQ)
    kinds = names + [None] if replay else names
    before, train, after, end_ms = seq_layout(len(kinds))
    starts = wm_layout(SEQ)[0]
    tests = [(block, kinds[k % len(kinds)], t0 + k * SEQ_TEST_EVERY_MS)
             for block, t0 in [("before", before), ("after", after)] for k in range(SEQ_TESTS * len(kinds))]
    shows = [train + j * SEQ_EVERY_MS for j in range(SEQ_REPS)]
    # Each presentation's gaps (jittered with SEQ_GAP_JITTER_MS, from a fixed seed so every run sees the same ones).
    rng = random.Random(1)
    gaps = [[SEQ_GAP_MS + (rng.randint(-SEQ_GAP_JITTER_MS, SEQ_GAP_JITTER_MS) if SEQ_GAP_JITTER_MS else 0)
             for _ in range(len(SEQ) - 1)] for _ in shows]
    out = []
    for j, (name, cells) in enumerate(SEQ.items()):
        t0 = starts[j]; t1 = t0 + WM_ENCODE_MS
        out.append(f'''
# Encoding {name} (exc-{cells.start} to exc-{cells.stop - 1}): 400 Hz x 2.5 mV of extra input, 1 s on and 1 s off, {t0 / 1000:.0f}-{t1 / 1000:.0f} s.
[[source]]
name = "encode-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{window(t0, t1)} * pulse(t, 2000, 1000)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 400, mv = 2.5 }}
''')
    for k, (name, cells) in enumerate(SEQ.items()):
        cue_at = [t for _, n, t in tests if n == name]
        show_at = [t + k * SEQ_STEP_MS + sum(g[:k]) for t, g in zip(shows, gaps)]
        if SEQ_CUE_FRACTION < 1:
            part = cells[:round(len(cells) * SEQ_CUE_FRACTION)]
            out.append(f'''
# {name}: a {SEQ_CUE_MS} ms partial test cue to exc-{part.start} to exc-{part.stop - 1} only ({SEQ_CUE_FRACTION:g} of the assembly), before and after training.
[[source]]
name = "cue-{name}"
kind = "signal"
neurons = {{ regex = "{regex(part)}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + SEQ_CUE_MS) for t in cue_at)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {SEQ_DRIVE["max_hz"]}, mv = {SEQ_DRIVE["mv"]} }}
''')
            cue_at = []
        out.append(f'''
# {name}: a {SEQ_CUE_MS} ms test cue every {SEQ_TEST_EVERY_MS * len(kinds) / 1000:g} s before and after training; in training, {SEQ_STEP_MS} ms from {k * (SEQ_STEP_MS + SEQ_GAP_MS)} ms into
# each presentation ({SEQ_REPS} of them, every {SEQ_EVERY_MS / 1000:g} s from {train / 1000:g} s).
[[source]]
name = "seq-{name}"
kind = "signal"
neurons = {{ regex = "{regex(cells)}" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join([window(t, t + SEQ_CUE_MS) for t in cue_at] + [window(t, t + SEQ_STEP_MS) for t in show_at])}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {SEQ_DRIVE["max_hz"]}, mv = {SEQ_DRIVE["mv"]} }}
''')
    first = SEQ_PULSE_OFFSET_MS or SEQ_CUE_MS + SEQ_PULSE_EVERY_MS
    pulses = [t + first + k * SEQ_PULSE_EVERY_MS for _, _, t in tests for k in range(SEQ_PULSES)] if replay else []
    if replay:
        p = SEQ_PULSE
        out.append(f'''
# Pulses: every exc cell gets {p["max_hz"]} Hz x {p["mv"]} mV for {p["ms"]} ms, {SEQ_PULSES} times, every {SEQ_PULSE_EVERY_MS} ms from {first} ms after each
# test cue starts (and at the same times in the no-cue tests).
[[source]]
name = "pulses"
kind = "signal"
neurons = {{ prefix = "exc-" }}
duration = "{end_ms / 1000:.0f} s"
formula = "{" + ".join(window(t, t + p["ms"]) for t in pulses)}"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = {p["max_hz"]}, mv = {p["mv"]} }}
''')
    encoding = " + ".join(window(t, t + WM_ENCODE_MS) for t in starts)
    training = " + ".join(window(t, t + len(SEQ) * SEQ_STEP_MS + sum(g)) for t, g in zip(shows, gaps))
    if SEQ_SPLIT:
        out.append(gate(f"1 - ({encoding}) * pulse(t, 2000, 1000)", end_ms // 1000,
                        "Learning gate: the gate fires except while an assembly is being encoded, so the slow layer doesn't learn the sequence."))
        out.append(f'''
# Sequence gate: the seqgate neuron fires at about 100 Hz except while the sequence is being shown, releasing "seqfreeze",
# which stops the sequence layer learning (../engram-sequences-compressed/command-line/step9-split.boo): it learns only in training.
[[source]]
name = "seqgate"
kind = "signal"
neurons = {{ prefix = "seqgate" }}
duration = "{end_ms / 1000:.0f} s"
formula = "1 - ({training})"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
''')
    else:
        out.append(gate(f"1 - ({encoding}) * pulse(t, 2000, 1000) - ({training})", end_ms // 1000,
                        "Learning gate: the gate fires except while an assembly is being encoded or the sequence is being shown."))
    write_json("seq-replay.json" if replay else "seq.json", {"assemblies": {n: [c.start, c.stop - 1] for n, c in SEQ.items()}, "cue_ms": SEQ_CUE_MS,
                   **({"pulses": SEQ_PULSES, "pulse_every_ms": SEQ_PULSE_EVERY_MS, "pulse_ms": SEQ_PULSE["ms"],
                       "first_pulse_ms": first} if replay else {}),
                   **({"cue_fraction": SEQ_CUE_FRACTION} if SEQ_CUE_FRACTION < 1 else {}),
                   "step_ms": SEQ_STEP_MS, **({"gap_ms": SEQ_GAP_MS} if SEQ_GAP_MS else {}), "order": names, "train": shows, "end_ms": end_ms,
                   "tests": [{"block": b, "cued": n, "at": t} for b, n, t in tests]})
    return "".join(out), end_ms


def doc(title, lines):
    body = "\n".join("# " + l if l else "#" for l in lines)
    return f"# @doc[start]\n# # {title}\n#\n{body}\n# @doc[end]\n"


PROTOCOL = [
    "| Time | Phase |",
    "| --- | --- |",
    f"| 0-{ENCODE_END_MS // 1000} s | **Encoding:** assembly A (exc-0 to exc-79) stimulated 1 s on, 1 s off |",
    f"| {ENCODE_END_MS // 1000}-{CUE_FROM_MS // 1000} s | Background only |",
    f"| {CUE_FROM_MS // 1000}-{DURATION_S} s | **Recall:** 20 ms cues to 10%, 20%, 40%, 60% and 80% of A, 5 s each, every 500 ms |",
]


def write(name, text):
    if wanted(name):
        if home(name) != PROJECT:   # the notes and the analysis scripts stay in engram-ei
            text = text.replace("`docs/notes.md`", "`../engram-ei/docs/notes.md`")
        with open(os.path.join(home(name), FILE_PREFIX + name), "w") as f:
            f.write(text)


def main():
    write("baseline.inputs.toml", doc("Baseline", [
        "Independent Poisson background to every neuron, nothing else, and learning off. Step 1: the network should",
        "sit in an asynchronous, irregular state at a few Hz. See `docs/notes.md`.",
    ]) + '\ndescription = "Background input only, learning off."\n' + background()
        + gate("1", DURATION_S, "Learning off throughout: the gate fires at about 100 Hz the whole time."))

    write("encode-and-recall.inputs.toml", doc("Encode and recall", PROTOCOL + [
        "",
        "Learning is on only while A is being stimulated. Show neurons starting with `exc-` in the raster: A is",
        "exc-0 to exc-79. See `docs/notes.md`.",
    ]) + '\ndescription = "Encode assembly A, then recall it from partial cues."\n' + background() + encode() + cues()
        + gate(f"t < {ENCODE_END_MS} ? 1 - pulse(t, 2000, 1000) : 1", DURATION_S,
               "Learning gate: the gate fires at about 100 Hz whenever A is NOT being stimulated, so the weights change only during encoding."))

    write("control.inputs.toml", doc("Control: no learning", PROTOCOL + [
        "",
        "The same stimulation and cues as *Encode and recall*, but learning is off throughout, so the cues show what",
        "the network does without an engram. See `docs/notes.md`.",
    ]) + '\ndescription = "For comparison: the same protocol with learning off."\n' + background() + encode() + cues()
        + gate("1", DURATION_S, "Learning off throughout."))

    end = len(MULTI) * MULTI_ENCODE_MS
    write("three-assemblies.inputs.toml", doc("Three assemblies", [
        "| Time | Phase |",
        "| --- | --- |",
    ] + [f"| {j * MULTI_ENCODE_MS // 1000}-{(j + 1) * MULTI_ENCODE_MS // 1000} s | **Encoding {n}** (exc-{c.start} to exc-{c.stop - 1}), 1 s on, 1 s off |"
         for j, (n, c) in enumerate(MULTI.items())] + [
        f"| {end // 1000}-{MULTI_CUE_FROM_MS // 1000} s | Background only |",
        f"| {MULTI_CUE_FROM_MS // 1000}-{MULTI_DURATION_S} s | **Recall:** cues to half of A, B and C, then a quarter of each, 5 s each, every 500 ms |",
        "",
        "B and C share 20 cells (exc-140 to exc-159). Learning is on only while an assembly is being stimulated. Step 5:",
        "do the assemblies stay separate, and does a cue recall only its own? See `docs/notes.md`.",
    ]) + '\ndescription = "Encode three assemblies (two overlapping), then cue each."\n' + background() + multi()
        + gate(f"t < {end} ? 1 - pulse(t, 2000, 1000) : 1", MULTI_DURATION_S,
               "Learning gate: the gate fires at about 100 Hz whenever no assembly is being stimulated."))

    metas = {}
    for label, gap in LINK_GAPS_S.items():
        body, meta = link(gap)
        metas[label] = meta
        e = meta["encode"]; c = meta["cue_blocks"]
        write(f"link-{label}.inputs.toml", doc(f"Linking: B {gap} s after A", [
            "| Time | Phase |",
            "| --- | --- |",
            f"| {e['A'][0] // 1000}-{e['A'][1] // 1000} s | **Encoding A**: a moderate drive to A's pool of {POOL_SIZE} cells, 1 s on, 1 s off |",
            f"| {e['B'][0] // 1000}-{e['B'][1] // 1000} s | **Encoding B**, {gap} s after A ended: B's pool |",
            f"| {c['A'][0] // 1000}-{c['A'][1] // 1000} s | **Cue A**: half of the cells in A's pool and not B's |",
            f"| {c['B'][0] // 1000}-{c['B'][1] // 1000} s | **Cue B**: half of the cells in B's pool and not A's |",
            "",
            "The pools share about 40 cells. Step 6: do memories encoded close in time share more cells (and recall each",
            "other)? Pools and cues are in `code/pools.json`. See `docs/notes.md`.",
        ]) + f'\ndescription = "Encode A, then B {gap} s later; cue each."\n' + background() + body)
    for duration_s, rehearse in [(d, False) for d in CONTINUAL_DURATIONS_S] + [(310, True)]:
        body, cue_from = continual(duration_s, rehearse)
        name = "continual-rehearse" if rehearse else f"continual-{duration_s}"
        end = len(MULTI) * MULTI_ENCODE_MS
        write(f"{name}.inputs.toml", doc(f"Continual learning, {duration_s} s" + (", with rehearsal" if rehearse else ""), [
            "| Time | Phase |",
            "| --- | --- |",
        ] + [f"| {j * MULTI_ENCODE_MS // 1000}-{(j + 1) * MULTI_ENCODE_MS // 1000} s | **Encoding {n}** (exc-{c.start} to exc-{c.stop - 1}), 1 s on, 1 s off |"
             for j, (n, c) in enumerate(MULTI.items())] + [
            f"| {end // 1000}-{cue_from // 1000} s | Background only" + (f"; every {REHEARSE_EVERY_MS // 1000} s, {REHEARSE_KICKS} cue kicks to half of each assembly (rehearsal)" if rehearse else "") + " |",
            f"| {cue_from // 1000}-{duration_s} s | **Recall:** cues to half of A, B and C, then a quarter of each, 5 s each |",
            "",
            "Learning stays on the whole time: the gate never fires. Step 7: do the memories last, and do they stay",
            "separate? See `docs/notes.md`.",
        ]) + f'\ndescription = "Three assemblies with learning always on, {duration_s} s."\n' + background() + body)
    body, trials, end_ms = wm_inputs(wm_trials())

    def encoding_rows(assemblies):
        starts, enc_end, trials_from = wm_layout(assemblies)
        return [f"| {starts[j] // 1000}-{(starts[j] + WM_ENCODE_MS) // 1000} s | **Encoding {n}** (exc-{c.start} to exc-{c.stop - 1}), 1 s on, 1 s off |"
                for j, (n, c) in enumerate(assemblies.items())] + [f"| {enc_end // 1000}-{trials_from // 1000} s | Background only |"]
    write("wm-hold.inputs.toml", doc("Working memory: hold", [
        "| Time | Phase |",
        "| --- | --- |",
    ] + encoding_rows(WM) + [
        f"| {WM_TRIALS_FROM_MS // 1000}-{end_ms // 1000} s | **Trials**, {WM_SLOT_MS // 1000} s each: cue A or B ({WM_CUE_MS} ms), then a readout pulse to every exc cell "
        f"{', '.join(f'{d / 1000:g}' for d in WM_DELAYS_MS)} s later; the last two have no cue |",
        "",
        "Learning is on only during encoding. Step 8: does the readout reignite the assembly that was cued, and for",
        "how long after the cue? Analyzed by `../engram-ei/code/wm_stats.py`. See `docs/notes.md`.",
    ]) + '\ndescription = "Working memory: cue an assembly, then read it out after a delay."\n' + background() + body)
    write_wm_json("wm.json", trials, end_ms)

    body, trials, end_ms = wm_inputs(wm_distractor_trials())
    write("wm-distractor.inputs.toml", doc("Working memory: distractor", [
        "| Time | Phase |",
        "| --- | --- |",
    ] + encoding_rows(WM) + [
        f"| {WM_TRIALS_FROM_MS // 1000}-{end_ms // 1000} s | **Trials**, {WM_SLOT_MS // 1000} s each: a cue ({WM_CUE_MS} ms), the other assembly as a distractor "
        f"{WM_DISTRACT_AT_MS / 1000:g} s later, and a readout pulse to every exc cell at {WM_DISTRACT_READ_MS / 1000:g} s: A then B, B then A, A alone, B alone, "
        "twice each; the last two have no cue |",
        "",
        "Learning is on only during encoding. Step 8: after a distractor, which assembly does the readout reignite:",
        "the first, the distractor, or both? See `docs/notes.md`.",
    ]) + '\ndescription = "Working memory: a cue, then a distractor, then the readout."\n' + background() + body)
    write_wm_json("wm-distractor.json", trials, end_ms)

    body, trials, end_ms = wm_inputs(wm_capacity_trials(), WM3)
    trials_from = wm_layout(WM3)[2]
    write("wm-capacity.inputs.toml", doc("Working memory: capacity", [
        "| Time | Phase |",
        "| --- | --- |",
    ] + encoding_rows(WM3) + [
        f"| {trials_from // 1000}-{end_ms // 1000} s | **Trials**, {WM_SLOT_MS // 1000} s each: three cues ({WM_CUE_MS} ms), {WM_DISTRACT_AT_MS / 1000:g} s apart, "
        f"and a readout pulse to every exc cell at {WM_CAPACITY_READ_MS / 1000:g} s: A B C, C B A, B C A; then A, B and C alone; the last two have no cue |",
        "",
        "Learning is on only during encoding. Step 8: after three cues, does the readout reignite all three",
        "assemblies, or only the last ones? See `docs/notes.md`.",
    ]) + '\ndescription = "Working memory: three cues, then the readout."\n' + background() + body)
    write_wm_json("wm-capacity.json", trials, end_ms, WM3)
    body, end_ms = seq_inputs()
    before, train, after, _ = seq_layout()
    write("seq-learn.inputs.toml", doc("Sequences: learn A, B, C", [
        "| Time | Phase |",
        "| --- | --- |",
    ] + encoding_rows(SEQ) + [
        f"| {before // 1000}-{train // 1000} s | **Test before**: a {SEQ_CUE_MS} ms cue to all of A, B or C in turn, every {SEQ_TEST_EVERY_MS // 1000} s, {SEQ_TESTS} each |",
        f"| {train // 1000}-{(after - 5000) // 1000} s | **Training**: A, B, C for {SEQ_STEP_MS} ms each, " + (f"{SEQ_GAP_MS} ms apart" if SEQ_GAP_MS else "back to back") + f", {SEQ_REPS} times, every {SEQ_EVERY_MS / 1000:g} s, learning on |",
        f"| {after // 1000}-{end_ms // 1000} s | **Test after**: as before |",
        "",
        "Learning is on only during encoding and training. Step 9: after training, does a cue to A set B and then C",
        "going, in order, and not the other way round? Trials in `code/seq.json`, for",
        "`../engram-ei/code/seq_stats.py`. See `docs/notes.md`.",
    ]) + '\ndescription = "Sequences: encode A, B, C; train the order A, B, C; cue each before and after."\n' + background() + body)
    body, end_ms = seq_inputs(replay=True)
    before, train, after, _ = seq_layout(len(SEQ) + 1)
    p = SEQ_PULSE
    write("seq-replay.inputs.toml", doc("Sequences: replay", [
        "| Time | Phase |",
        "| --- | --- |",
    ] + encoding_rows(SEQ) + [
        f"| {before // 1000}-{train // 1000} s | **Test before**: a {SEQ_CUE_MS} ms cue to all of A, B or C, or none, in turn, every {SEQ_TEST_EVERY_MS // 1000} s, {SEQ_TESTS} each; "
        f"then {SEQ_PULSES} pulses to every exc cell ({p['max_hz']} Hz x {p['mv']} mV, {p['ms']} ms), every {SEQ_PULSE_EVERY_MS} ms |",
        f"| {train // 1000}-{(after - 5000) // 1000} s | **Training**: A, B, C for {SEQ_STEP_MS} ms each, " + (f"{SEQ_GAP_MS} ms apart" if SEQ_GAP_MS else "back to back") + f", {SEQ_REPS} times, every {SEQ_EVERY_MS / 1000:g} s, learning on |",
        f"| {after // 1000}-{end_ms // 1000} s | **Test after**: as before |",
        "",
        "Learning is on only during encoding and training. Step 9: after a cue to A, do the pulses that follow ignite",
        "B, then C, one per pulse? Tests in `code/seq-replay.json`, for `../engram-ei/code/seq_stats.py` (`SEQ_JSON`).",
        "See `docs/notes.md`.",
    ]) + '\ndescription = "Sequences: train A, B, C; then a cue and a train of pulses: does the chain replay in order?"\n' + background() + body)
    write_json("pools.json", metas)


if __name__ == "__main__":
    main()
