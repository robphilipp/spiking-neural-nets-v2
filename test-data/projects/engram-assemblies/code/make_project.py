"""Generates the engram-assemblies project: network.boo, the input files, the data tables and code/design.json.

    python3 make_project.py

Everything that defines the experiment is here, so changing a parameter means editing this file and running it again.
The design:

- Retina: 10 x 14 pixels. Each symbol is a 5 x 7 glyph drawn at twice the size (each glyph cell is a 2 x 2 block).
- Features: line detectors in four orientations (horizontal, vertical, rising and falling diagonals). Each reads the
  pixels of three glyph cells in a line (12 pixels) and fires only when most of them are on.
- Memory: a pool of 64 neurons with no fixed groups. Each symbol has an assembly: a random set of 8 pool neurons.
  Assemblies overlap (at most MAX_OVERLAP neurons shared by any two). Feature -> pool and pool -> pool synapses
  learn by STDP while a teacher drives the shown symbol's assembly.
- Inhibition: a pool of interneurons driven by every memory neuron inhibits them all, so one assembly wins.
- Readout: one neuron per symbol, fed (fixed weights) by its assembly's neurons; it reports which assembly is active.
- Gate: as in engrams-learning-off-neuromodulator, a gate neuron releases "consolidate" from the end of training,
  which switches STDP off on the memory neurons.
"""
import csv, itertools, json, os, random

HERE = os.path.dirname(os.path.abspath(__file__))
PROJ = os.path.dirname(HERE)

# ---------------- parameters ----------------
SEED = 7                 # for the assembly codes
N_SYMBOLS = int(os.environ.get("N_SYMBOLS", 16))
POOL = int(os.environ.get("POOL", 64))                 # memory neurons (a multiple of 8)
K = int(os.environ.get("K", 8))                        # neurons per assembly
MAX_OVERLAP = int(os.environ.get("MAX_OVERLAP", 2))    # most neurons any two assemblies share
MIN_FEATURES = 6         # symbols with fewer line features are left out (too little to drive an assembly)
SLOT_MS, ON_MS = 600, 400
TRAIN_CYCLES = int(os.environ.get("TRAIN_CYCLES", 8))   # presentations of each symbol with the teacher
RECALL_CYCLES = 2        # whole symbols after training; then partial symbols to the end
# Learned readout (READOUT_LEARN=1): after the memory is trained and frozen, READOUT_CYCLES more cycles of whole
# symbols train every memory -> readout synapse by STDP, from the memory's real recall activity, while a readout
# teacher drives the right readout neuron. A second gate ("rgate", modulator "consolidate_readout") then freezes the
# readout, and testing starts. Without it, each assembly's 8 neurons drive its readout through fixed synapses.
READOUT_LEARN = os.environ.get("READOUT_LEARN", "0") == "1"
READOUT_CYCLES = 2
DURATION_S = None   # set below: the end of the partial-symbol test, 144 s after it starts (240 s for 16 symbols)
GATE_PERIOD_MS = 50

# Synapse weights and limits (mV). Each can be overridden from the environment for parameter sweeps, with NET_OUT
# naming another file for the network (the input files and tables are then left alone).
P = {
    "RECEPTIVE_W": 0.8,      # pixel -> feature (3-cell lines: 12 pixels)
    "SHORT_W": 1.2,          # pixel -> short feature (2-cell lines: 8 pixels)
    "END_INH": 2.0,          # pixel -> endpoint detector, inhibitory (ENDS=1)
    "ASSOC_MAX": 1.0,        # feature -> memory, upper limit
    "REC_MAX": 0.6,          # memory -> memory, upper limit
    "INH_W": 15.0,            # interneuron -> memory
    "MEM_REST": -10.0,
    "HOMEO_TARGET": 4.0,     # memory neurons' homeostasis: target rate in Hz (0: none). Damping only (max_shift 0).
    "HOMEO_MIN": -1.5,       # the most it can lower excitability, mV
    "HOMEO_STRENGTH": 0.05,  # mV per Hz of rate error per second
    "HOMEO_WINDOW": 10.0,    # s, the window of its rate estimate         # memory neurons' resting (= reset and lowest) potential, mV
    "REPORT_W": 1.5,         # assembly -> readout
    "READOUT_THRESHOLD": 8,  # mV
    "REPORT_MAX": 2.0,       # learned readout (READOUT_LEARN=1): memory -> readout upper limit
    "READOUT_POT": 0.05, "READOUT_DEP": 0.03,
    "READOUT_INH": 6.0,      # readout -> other readouts, inhibitory (0: none)
    "ASSOC_POT": 0.04, "ASSOC_DEP": 0.024,
    "REC_POT": 0.05, "REC_DEP": 0.0375,
}
P.update({k: float(os.environ[k]) for k in P if k in os.environ})

# Training examples. TRAIN_MODE "whole": every training presentation shows the whole symbol. "alternate": odd
# training cycles show a damaged version instead: a third of the symbol's lit cells left out at random, a different
# choice every time, and never the fixed pattern used to test pattern completion (which stays unseen in training).
# TRAIN_NOISE_HZ: random spikes on every pixel during training (0: none).
TRAIN_MODE = os.environ.get("TRAIN_MODE", "whole")
TRAIN_NOISE_HZ = float(os.environ.get("TRAIN_NOISE_HZ", 0))
TRAIN_SEED = 11

CYCLE_MS = SLOT_MS * N_SYMBOLS
TRAIN_END_MS = TRAIN_CYCLES * CYCLE_MS
TEST_FROM_MS = TRAIN_END_MS + (READOUT_CYCLES * CYCLE_MS if READOUT_LEARN else 0)   # when testing starts
PARTIAL_FROM_MS = TEST_FROM_MS + RECALL_CYCLES * CYCLE_MS
DURATION_S = float(os.environ.get("DURATION_S", PARTIAL_FROM_MS / 1000 + 144))

# ---------------- glyphs (5 x 7, row 0 at the top) ----------------
FONT = {
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "C": [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "F": ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "J": ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
    "K": ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    "N": ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
    "P": ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "V": ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
    "X": ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    "Y": ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
    "Z": ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
    "0": [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
    "1": ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "2": [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
    "3": ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."],
    "4": ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
    "5": ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
    "7": ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
}
# More glyphs, used only when more symbols are asked for than FONT can give (N_SYMBOLS).
EXTRA_FONT = {
    "B": ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    "D": ["###..", "#..#.", "#...#", "#...#", "#...#", "#..#.", "###.."],
    "G": [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###."],
    "I": [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "Q": [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    "R": ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    "S": [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
    "6": ["..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###."],
    "8": [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
    "9": [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##.."],
}


def cells(rows):
    """Lit glyph cells as (column, row) with row 0 at the bottom."""
    return {(c, 6 - r) for r, row in enumerate(rows) for c, ch in enumerate(row) if ch == "#"}


def fine(cell):
    """The 4 retina pixels (x + 10 y, y = 0 at the bottom) of a glyph cell."""
    cx, cy = cell
    return [(2 * cx + dx) + 10 * (2 * cy + dy) for dy in (0, 1) for dx in (0, 1)]


# ---------------- features ----------------
ORIENT = {  # name: (cells of the line relative to its centre, valid centre columns, valid centre rows)
    "h": ([(-1, 0), (0, 0), (1, 0)], range(1, 4), range(0, 7)),
    "v": ([(0, -1), (0, 0), (0, 1)], range(0, 5), range(1, 6)),
    "r": ([(-1, -1), (0, 0), (1, 1)], range(1, 4), range(1, 6)),   # rising diagonal  /
    "f": ([(-1, 1), (0, 0), (1, -1)], range(1, 4), range(1, 6)),   # falling diagonal \
}
FEATURES = []  # (population, index, name, cells)
for o, (rel, cols, rows) in ORIENT.items():
    i = 0
    for cy in rows:
        for cx in cols:
            FEATURES.append((f"feat-{o}", i, f"feat-{o}-{i}", [(cx + dx, cy + dy) for dx, dy in rel], (cx, cy)))
            i += 1

# Short line detectors (on by default; SHORT=0 leaves them out): two adjacent cells (8 pixels) in the same four orientations. A stroke broken by a
# missing cell still contains 2-cell pieces, so these keep reporting it. Anchored at the lower-left cell.
SHORT = os.environ.get("SHORT", "1") == "1"
SHORT_ORIENT = {
    "h2": ([(0, 0), (1, 0)], range(0, 4), range(0, 7)),
    "v2": ([(0, 0), (0, 1)], range(0, 5), range(0, 6)),
    "r2": ([(0, 0), (1, 1)], range(0, 4), range(0, 6)),
    "f2": ([(0, 1), (1, 0)], range(0, 4), range(0, 6)),
}
SHORT_FEATURES = []
for o, (rel, cols, rows) in SHORT_ORIENT.items():
    i = 0
    for cy in rows:
        for cx in cols:
            SHORT_FEATURES.append((f"feat-{o}", i, f"feat-{o}-{i}", [(cx + dx, cy + dy) for dx, dy in rel], (cx, cy)))
            i += 1
# Endpoint detectors (on by default; ENDS=0 leaves them out), like end-stopped cells: each fires when a stroke arrives from one direction and stops
# at a cell. Excitation from the stroke's last two cells (the stop cell and its neighbour in direction d); inhibition
# from the stop cell's other neighbours, so a continuation, branch or corner there silences it. 8 directions.
ENDS = os.environ.get("ENDS", "1") == "1"
NEIGHBOURS = [(dx, dy) for dx in (-1, 0, 1) for dy in (-1, 0, 1) if (dx, dy) != (0, 0)]
on_grid = lambda c: 0 <= c[0] < 5 and 0 <= c[1] < 7
END_FEATURES, END_INHIBITION = [], {}
for d in NEIGHBOURS:
    for cy in range(7):
        for cx in range(5):
            c, n = (cx, cy), (cx + d[0], cy + d[1])
            if not on_grid(n):
                continue
            name = f"endp-{len(END_FEATURES)}"
            END_FEATURES.append(("endp", len(END_FEATURES), name, [c, n], c))
            END_INHIBITION[name] = [(cx + e[0], cy + e[1]) for e in NEIGHBOURS if e != d and on_grid((cx + e[0], cy + e[1]))]
ALL_FEATURES = FEATURES + (SHORT_FEATURES if SHORT else []) + (END_FEATURES if ENDS else [])


def feature_set(glyph_cells, features=None):
    """Features whose cells are all lit (by default the 3-cell ones, which choose the symbols)."""
    return {f[2] for f in (features or FEATURES) if all(c in glyph_cells for c in f[3])}


# ---------------- choose the symbols: the least overlapping feature sets ----------------
ALL_FONT = {**FONT, **EXTRA_FONT}
GC = {s: cells(r) for s, r in ALL_FONT.items()}
FS = {s: feature_set(GC[s]) for s in ALL_FONT}


def similarity(a, b):
    return len(FS[a] & FS[b]) / max(1, min(len(FS[a]), len(FS[b])))


def choose_symbols():
    # greedy: start from the pair with the least overlap, add the symbol whose worst overlap is smallest
    base = [s for s in FONT if len(FS[s]) >= MIN_FEATURES]
    cands = base if N_SYMBOLS <= len(base) else [s for s in ALL_FONT if len(FS[s]) >= MIN_FEATURES]
    if N_SYMBOLS > len(cands):
        raise SystemExit(f"only {len(cands)} glyphs have {MIN_FEATURES}+ long features")
    chosen = list(min(itertools.combinations(cands, 2), key=lambda p: similarity(*p)))
    while len(chosen) < N_SYMBOLS:
        best = min((s for s in cands if s not in chosen), key=lambda s: (max(similarity(s, c) for c in chosen), s))
        chosen.append(best)
    order = sorted(chosen, key=lambda s: (s.isdigit(), s))   # letters, then digits
    return order


SYMS = choose_symbols()
FSA = {s: feature_set(GC[s], ALL_FEATURES) for s in SYMS}   # every feature a symbol switches on
for s in SYMS:   # an endpoint detector also needs the stop cell's other neighbours to be dark
    FSA[s] = {f for f in FSA[s] if f not in END_INHIBITION or not any(c in GC[s] for c in END_INHIBITION[f])}


# ---------------- assembly codes ----------------
BALANCED = os.environ.get("BALANCED", "1") == "1"


def make_codes(balanced):
    """Each symbol's assembly: K pool neurons, any two assemblies sharing at most MAX_OVERLAP. With BALANCED=1 every
    neuron also takes part in (nearly) the same number of assemblies (ceil(N_SYMBOLS * K / POOL) at most), so there
    are no "hub" neurons shared by many memories, and no unused ones."""
    rng = random.Random(SEED)
    cap = -(-N_SYMBOLS * K // POOL)
    for _ in range(100000):
        codes = []
        use = [0] * POOL
        ok = True
        for _ in range(N_SYMBOLS):
            for _ in range(2000):
                if balanced:
                    # draw from the least-used neurons first, so the memberships come out even
                    free = [n for n in range(POOL) if use[n] < cap]
                    if len(free) < K:
                        break
                    least = min(use[n] for n in free)
                    pref = [n for n in free if use[n] == least]
                    rest = [n for n in free if use[n] != least]
                    rng.shuffle(pref); rng.shuffle(rest)
                    pick = (pref + rest)[:K] if len(pref) >= K else pref + rng.sample(rest, K - len(pref))
                    c = sorted(pick)
                else:
                    c = sorted(rng.sample(range(POOL), K))
                if all(len(set(c) & set(o)) <= MAX_OVERLAP for o in codes):
                    codes.append(c)
                    for n in c:
                        use[n] += 1
                    break
            else:
                ok = False
                break
            if len(codes) < len(set(map(tuple, codes))) or not ok:
                break
        if ok and len(codes) == N_SYMBOLS:
            return codes
    raise RuntimeError("no codes found")


CODES = make_codes(BALANCED)
CODES_RANDOM = make_codes(False)   # the plain random draw, for comparison in the docs


def partial(glyph_cells):
    """Every third lit cell (in reading order) left out: the test pattern for pattern completion."""
    order = sorted(glyph_cells, key=lambda c: (-c[1], c[0]))
    return {c for i, c in enumerate(order) if i % 3 != 2}


def training_examples():
    """The glyph cells shown in each training presentation (TRAIN_CYCLES x N_SYMBOLS of them, in order)."""
    rng = random.Random(TRAIN_SEED)
    out = []
    for cycle in range(TRAIN_CYCLES):
        for s in SYMS:
            g = GC[s]
            if TRAIN_MODE == "alternate" and cycle % 2 == 1:
                cells_ = sorted(g)
                while True:
                    keep = set(rng.sample(cells_, len(cells_) - round(len(cells_) / 3)))
                    if keep != partial(g):
                        break
                out.append(keep)
            else:
                out.append(set(g))
    return out


# ---------------- data tables ----------------
def write_table(path, rows, n):
    with open(path, "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["t"] + [f"c{i}" for i in range(n)])
        for t, row in enumerate(rows):
            w.writerow([t] + row)


def pixels_row(glyph_cells):
    on = {p for c in glyph_cells for p in fine(c)}
    return [1 if p in on else 0 for p in range(140)]


# ---------------- network ----------------
def network():
    L = []
    w = L.append
    w("// Memory engrams as overlapping assemblies, with a feature layer. Generated by code/make_project.py: edit that and")
    w("// run it again rather than editing this file. See docs/notes.md.")
    w("//")
    w(f"// {N_SYMBOLS} symbols are stored in a pool of {POOL} memory neurons. Each symbol's memory is an assembly of {K} of them,")
    w(f"// chosen at random, and assemblies overlap (any two share at most {MAX_OVERLAP} neurons), so the pool holds more")
    w(f"// symbols than it could as separate groups of {K} ({POOL // K}). The retina (10 x 14) feeds line detectors in four")
    w("// orientations; the features, not the raw pixels, drive the memory pool. While a teacher drives the shown symbol's")
    w("// assembly, STDP strengthens feature -> assembly and assembly -> assembly synapses. From the end of training a gate")
    w("// neuron releases \"consolidate\", which switches STDP off. The readout neurons (one per symbol) report which")
    w("// assembly is active.")
    w("(")
    if READOUT_LEARN:
        w("modulators=[(name=consolidate, clearance_time=500 ms, latency=1 ms), (name=consolidate_readout, clearance_time=500 ms, latency=1 ms)],")
    else:
        w("modulators=[(name=consolidate, clearance_time=500 ms, latency=1 ms)],")
    w("neuron_types=[")
    w("    (name=pixel, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s),")
    w("    // A line detector: most of its 12 pixels must be firing for it to reach threshold.")
    w("    (name=feature, threshold=10 mV, decay_time=20 ms, refractory_period=5 ms, membrane_noise=0 mV, conduction_speed=1 m/s),")
    w(f"    (name=memory, threshold=10 mV, decay_time=20 ms, refractory_period=4 ms, membrane_noise=0.3 mV, conduction_speed=1 m/s,")
    w(f"        resting_potential={P['MEM_REST']:g} mV,")
    if P["HOMEO_TARGET"]:
        w("        // Damping-only homeostasis: a neuron firing above the target (shared by many assemblies) becomes less excitable.")
        w(f"        homeostasis=(target_rate={P['HOMEO_TARGET']:g} Hz, strength={P['HOMEO_STRENGTH']:g}, window={P['HOMEO_WINDOW']:g} s, min_shift={P['HOMEO_MIN']:g} mV, max_shift=0 mV),")
    w("        // STDP on this neuron's incoming synapses is scaled by max(0, 1 - c): off once the gate is firing.")
    w("        receptors=[(modulator=consolidate, plasticity_gain=-1)]),")
    w("    (name=interneuron, inhibitory=true, threshold=4 mV, decay_time=10 ms, refractory_period=2 ms, membrane_noise=0 mV,")
    w("        conduction_speed=1 m/s),")
    if READOUT_LEARN:
        w(f"    (name=readout, threshold={P['READOUT_THRESHOLD']:g} mV, decay_time=20 ms, refractory_period=4 ms, membrane_noise=0 mV, conduction_speed=1 m/s,")
        w("        // Its incoming STDP stops once the readout gate fires (after the readout has been trained).")
        w("        receptors=[(modulator=consolidate_readout, plasticity_gain=-1)]),")
        w("    (name=rgate, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s,")
        w("        releases=(modulator=consolidate_readout, amount=1)),")
    else:
        w(f"    (name=readout, threshold={P['READOUT_THRESHOLD']:g} mV, decay_time=20 ms, refractory_period=4 ms, membrane_noise=0 mV, conduction_speed=1 m/s),")
    w("    (name=gate, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s,")
    w("        releases=(modulator=consolidate, amount=1)),")
    w("],")
    w("synapse_types=[")
    w("    // Pixel -> feature: fixed. A feature sums its 12 pixels.")
    w(f"    (name=receptive, weight={P['RECEPTIVE_W']:g}),")
    if SHORT:
        w("    // Pixel -> short feature: fixed; a short detector has 8 pixels, so each counts for more.")
        w(f"    (name=receptive_short, weight={P['SHORT_W']:g}),")
    if ENDS:
        w("    // Pixel -> endpoint detector, from the stop cell's other neighbours: any lit pixel there holds it back.")
        w(f"    (name=end_stop, weight={P['END_INH']:g}, sign=inhibitory),")
    w("    // Feature -> memory: weak at first; STDP strengthens the features of the symbol shown onto its assembly.")
    w(f"    (name=association, weight=uniform(0.05, 0.15), learning=stdp, limits=(min=0, max={P['ASSOC_MAX']:g})),")
    w("    // Memory -> memory: weak at first; STDP binds the neurons of each assembly together.")
    w(f"    (name=recurrent, weight=uniform(0, 0.1), learning=stdp_recurrent, limits=(min=0, max={P['REC_MAX']:g})),")
    w("    (name=to_inhibition, weight=1.0),")
    w(f"    (name=inhibition, weight={P['INH_W']:g}, sign=inhibitory),")
    w("    // Assembly -> its readout neuron: fixed.")
    if READOUT_LEARN:
        w("    // Memory -> readout, learned from recall activity while the readout teacher drives the right readout.")
        w(f"    (name=report, weight=uniform(0, 0.1), learning=stdp_readout, limits=(min=0, max={P['REPORT_MAX']:g})),")
    else:
        w(f"    (name=report, weight={P['REPORT_W']:g}),")
    if P["READOUT_INH"]:
        w("    // Readouts compete: each inhibits the others, so the most active assembly's readout wins.")
        w(f"    (name=readout_competition, weight={P['READOUT_INH']:g}, sign=inhibitory),")
    w("],")
    w("populations=[")
    w("    (name=pixel, type=pixel, grid=(origin=[0, 0, 0], spacing=[10, 10, 10], shape=[10, 14, 1])),")
    w("    (name=feat-h, type=feature, grid=(origin=[160, 0, 0], spacing=[20, 20, 20], shape=[3, 7, 1])),")
    w("    (name=feat-v, type=feature, grid=(origin=[160, 160, 0], spacing=[20, 20, 20], shape=[5, 5, 1])),")
    w("    (name=feat-r, type=feature, grid=(origin=[260, 0, 0], spacing=[20, 20, 20], shape=[3, 5, 1])),")
    w("    (name=feat-f, type=feature, grid=(origin=[260, 120, 0], spacing=[20, 20, 20], shape=[3, 5, 1])),")
    if SHORT:
        w("    (name=feat-h2, type=feature, grid=(origin=[160, 280, 0], spacing=[20, 20, 20], shape=[4, 7, 1])),")
        w("    (name=feat-v2, type=feature, grid=(origin=[260, 280, 0], spacing=[20, 20, 20], shape=[5, 6, 1])),")
        w("    (name=feat-r2, type=feature, grid=(origin=[160, 440, 0], spacing=[20, 20, 20], shape=[4, 6, 1])),")
        w("    (name=feat-f2, type=feature, grid=(origin=[260, 440, 0], spacing=[20, 20, 20], shape=[4, 6, 1])),")
    if ENDS:
        w(f"    (name=endp, type=feature, count={len(END_FEATURES)}, line=(from=[160, 600, 0], to=[360, 600, 0])),")
    w(f"    (name=mem, type=memory, grid=(origin=[400, 0, 0], spacing=[15, 15, 15], shape=[8, {POOL // 8}, 1])),")
    w("    (name=inhibitory, type=interneuron, count=12, line=(from=[560, 0, 0], to=[560, 110, 0])),")
    w("],")
    w("neurons=[")
    for i, s in enumerate(SYMS):
        w(f"    (name=out-{s}, type=readout, position=[640, {i * 10}, 0]),")
    w("    (name=gate, type=gate, position=[560, 160, 0]),")
    if READOUT_LEARN:
        w("    (name=rgate, type=rgate, position=[640, 180, 0]),")
    w("],")
    w("connections=[")
    for pop, idx, name, cs, _ in ALL_FEATURES:
        px = sorted(p for c in cs for p in fine(c))
        kind = "receptive" if len(cs) == 3 else "receptive_short"
        if name in END_INHIBITION:
            inh = sorted(p for c in END_INHIBITION[name] for p in fine(c))
            w(f"    (from=[{', '.join(f'pixel-{p}' for p in inh)}], to={name}, type=end_stop),")
        w(f"    (from=[{', '.join(f'pixel-{p}' for p in px)}], to={name}, type={kind}),")
    pops = "feat-h, feat-v, feat-r, feat-f" + (", feat-h2, feat-v2, feat-r2, feat-f2" if SHORT else "") + (", endp" if ENDS else "")
    w(f"    (from=[{pops}], to=mem, type=association),")
    w("    (from=mem, to=mem, type=recurrent),")
    w("    (from=mem, to=inhibitory, type=to_inhibition),")
    w("    (from=inhibitory, to=mem, type=inhibition),")
    if READOUT_LEARN:
        w(f"    (from=mem, to=[{', '.join(f'out-{s}' for s in SYMS)}], type=report),")
    else:
        for s, code in zip(SYMS, CODES):
            w(f"    (from=[{', '.join(f'mem-{n}' for n in code)}], to=out-{s}, type=report),")
    if P["READOUT_INH"]:
        outs = ", ".join(f"out-{s}" for s in SYMS)
        w(f"    (from=[{outs}], to=[{outs}], type=readout_competition),")
    w("],")
    w("learning_rules=[")
    w(f"    (name=stdp, rule=stdp_hard, potentiation={P['ASSOC_POT']:g}, potentiation_time=20 ms, depression={P['ASSOC_DEP']:g}, depression_time=20 ms),")
    w(f"    (name=stdp_recurrent, rule=stdp_hard, potentiation={P['REC_POT']:g}, potentiation_time=20 ms, depression={P['REC_DEP']:g}, depression_time=20 ms),")
    if READOUT_LEARN:
        w(f"    (name=stdp_readout, rule=stdp_hard, potentiation={P['READOUT_POT']:g}, potentiation_time=20 ms, depression={P['READOUT_DEP']:g}, depression_time=20 ms),")
    w("],")
    w(")")
    return "\n".join(L) + "\n"


# ---------------- input files ----------------
SYM_LIST = ", ".join(SYMS)


def symbols_source():
    n = N_SYMBOLS
    return f'''[[source]]
name = "symbols"
kind = "signal"
neurons = {{ prefix = "pixel-" }}
duration = "{DURATION_S:g} s"
formula = "pulse(t, {SLOT_MS}, {ON_MS}) * (t < {TRAIN_END_MS} ? data(\\"train\\", floor(t / {SLOT_MS}), c) : (t < {PARTIAL_FROM_MS} ? data(\\"glyphs\\", floor(t / {SLOT_MS}) % {n}, c) : data(\\"partial\\", floor(t / {SLOT_MS}) % {n}, c)))"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 10 }}
'''


TEACHER = f'''[[source]]
name = "teacher"
kind = "signal"
neurons = {{ prefix = "mem-" }}
duration = "{TRAIN_END_MS / 1000:g} s"
formula = "pulse(t, {SLOT_MS}, {ON_MS}) * data(\\"codes\\", floor(t / {SLOT_MS}) % {N_SYMBOLS}, c)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 12 }}
'''

GATE = f'''# Switches learning off after training: from {TRAIN_END_MS / 1000:g} s the "gate" neuron fires every {GATE_PERIOD_MS} ms, and each spike
# releases "consolidate", which turns STDP off on the memory neurons.
[[source]]
name = "gate"
kind = "periodic"
neurons = {{ prefix = "gate" }}
start = "{TRAIN_END_MS / 1000:g} s"
duration = "{DURATION_S - TRAIN_END_MS / 1000:g} s"
period = "{GATE_PERIOD_MS} ms"
mv = 10
'''

def readout_sources():
    if not READOUT_LEARN:
        return ""
    t0, t1 = TRAIN_END_MS / 1000, TEST_FROM_MS / 1000
    return f'''
# Readout training ({t0:g}–{t1:g} s): the memory is frozen and recalls each whole symbol; this teacher drives the right
# readout neuron, so the memory -> readout synapses learn which recall activity means which symbol.
[[source]]
name = "readout-teacher"
kind = "signal"
neurons = {{ prefix = "out-" }}
start = "{t0:g} s"
duration = "{t1 - t0:g} s"
formula = "pulse(t, {SLOT_MS}, {ON_MS}) * (floor(t / {SLOT_MS}) % {N_SYMBOLS} == c)"
sample = "1 ms"
encoding = {{ kind = "rate", max_hz = 100, mv = 12 }}

# From {t1:g} s the readout gate releases "consolidate_readout", which freezes the readout.
[[source]]
name = "readout-gate"
kind = "periodic"
neurons = {{ prefix = "rgate" }}
start = "{t1:g} s"
duration = "{DURATION_S - t1:g} s"
period = "{GATE_PERIOD_MS} ms"
mv = 10
'''


DATA = '''[[data]]
name = "train"
file = "data/train.csv"

[[data]]
name = "glyphs"
file = "data/glyphs.csv"

[[data]]
name = "partial"
file = "data/partial.csv"

[[data]]
name = "codes"
file = "data/codes.csv"
'''


def noise_source(hz):
    return f'''[[source]]
name = "noise"
kind = "poisson"
neurons = {{ prefix = "pixel-" }}
start = "{TRAIN_END_MS / 1000:g} s"
hz = {hz}
mv = 10
'''


def training_noise():
    if not TRAIN_NOISE_HZ:
        return ""
    return f'''
# Random spikes on every pixel during training, so the assemblies also learn from noisy examples.
[[source]]
name = "training-noise"
kind = "poisson"
neurons = {{ prefix = "pixel-" }}
duration = "{TRAIN_END_MS / 1000:g} s"
hz = {TRAIN_NOISE_HZ:g}
mv = 10
'''


TRAIN_TEXT = {"whole": "the whole symbols",
              "alternate": "the whole symbols in even cycles; in odd cycles a third of each symbol's cells left out at random (never the test pattern)"}


def doc(title, extra):
    t1, t2 = TRAIN_END_MS / 1000, PARTIAL_FROM_MS / 1000
    return f'''# @doc[start]
# # {title}
#
# | Time | Phase |
# | --- | --- |
# | 0–{t1:g} s | **Training:** the {N_SYMBOLS} symbols ({SYM_LIST}) in turn, 400 ms on, 200 ms off, {TRAIN_CYCLES} cycles, with a teacher driving the shown symbol's assembly; {TRAIN_TEXT[TRAIN_MODE]}{f", with {TRAIN_NOISE_HZ:g} Hz of pixel noise" if TRAIN_NOISE_HZ else ""} |
# | {t1:g}–{t2:g} s | **Recall:** the symbols alone; learning off (the gate fires from {t1:g} s) |
# | {t2:g}–{DURATION_S:g} s | **Pattern completion:** every third lit glyph cell left out |
#
# {extra}Show neurons starting with `out-` (the readout) and `mem-` (the memory pool) in the raster. See `docs/notes.md`.
# @doc[end]

'''


def inputs():
    files = {}
    files["learn-and-recall.inputs.toml"] = (doc("Learn and recall", "") + f'description = "Train {N_SYMBOLS} symbols into overlapping assemblies, then recall them whole and with a third of their cells missing."\n\n'
                                             + DATA + "\n" + symbols_source() + "\n" + TEACHER + "\n" + GATE + readout_sources() + training_noise())
    for hz, name in [(5, "noisy"), (10, "very-noisy")]:
        files[f"learn-and-recall-{name}.inputs.toml"] = (
            doc(f"Learn and recall, {hz} Hz noise", f"The same, plus random spikes on every pixel at {hz} Hz from the end of training (Poisson, 10 mV). ")
            + f'description = "Like learn-and-recall, with {hz} Hz of random noise on every pixel from the end of training."\n\n'
            + DATA + "\n" + symbols_source() + "\n" + TEACHER + "\n" + GATE + readout_sources() + training_noise() + "\n" + noise_source(hz))
    files["untrained.inputs.toml"] = (doc("Untrained", "The symbols with no teacher, so nothing is learned. ")
                                      + 'description = "For comparison: the symbols with no teacher."\n\n' + DATA + "\n" + symbols_source() + "\n" + GATE + training_noise())
    return files


def main():
    # PROJECT_OUT: write the whole project (network, input files, data tables) to another folder, for sweeps that
    # change the inputs as well as the network.
    proj = os.environ.get("PROJECT_OUT", PROJ)
    os.makedirs(os.path.join(proj, "data"), exist_ok=True)
    write_table(os.path.join(proj, "data", "train.csv"), [pixels_row(c) for c in training_examples()], 140)
    write_table(os.path.join(proj, "data", "glyphs.csv"), [pixels_row(GC[s]) for s in SYMS], 140)
    write_table(os.path.join(proj, "data", "partial.csv"), [pixels_row(partial(GC[s])) for s in SYMS], 140)
    write_table(os.path.join(proj, "data", "codes.csv"),
                [[1 if n in set(code) else 0 for n in range(POOL)] for code in CODES], POOL)
    if os.environ.get("NET_OUT"):
        open(os.environ["NET_OUT"], "w").write(network())
        print("network written to", os.environ["NET_OUT"], {k: v for k, v in P.items()})
        return
    open(os.path.join(proj, "network.boo"), "w").write(network())
    for name, text in inputs().items():
        open(os.path.join(proj, name), "w").write(text)
    design = {
        "symbols": SYMS, "codes": CODES, "codes_random": CODES_RANDOM, "balanced": BALANCED, "pool": POOL, "k": K, "slot_ms": SLOT_MS, "on_ms": ON_MS,
        "train_end_ms": TRAIN_END_MS, "partial_from_ms": PARTIAL_FROM_MS, "duration_s": DURATION_S, "test_from_ms": TEST_FROM_MS, "readout_learn": READOUT_LEARN,
        "glyph_cells": {s: sorted(GC[s]) for s in SYMS},
        "features": {s: sorted(FSA[s]) for s in SYMS},
        "feature_cells": {f[2]: f[3] for f in ALL_FEATURES},
    }
    json.dump(design, open(os.path.join(HERE if proj == PROJ else proj, "design.json"), "w"), indent=1)
    worst = max(similarity(a, b) for a, b in itertools.combinations(SYMS, 2))
    ov = max(len(set(a) & set(b)) for a, b in itertools.combinations(CODES, 2))
    print(f"symbols: {' '.join(SYMS)}")
    print(f"features per symbol: {[len(FS[s]) for s in SYMS]}; worst feature overlap {worst:.2f}")
    print(f"codes: {POOL} neurons, {K} each, max overlap {ov}; neurons used by 0/1/2/3+ codes:",
          [sum(1 for n in range(POOL) if sum(n in c for c in CODES) == k) for k in (0, 1, 2)],
          sum(1 for n in range(POOL) if sum(n in c for c in CODES) >= 3))
    print(f"training: {TRAIN_MODE}, noise {TRAIN_NOISE_HZ:g} Hz; written to {proj}")
    print(f"train to {TRAIN_END_MS / 1000:g} s, test from {TEST_FROM_MS / 1000:g} s, partial from {PARTIAL_FROM_MS / 1000:g} s, run {DURATION_S:g} s; {len(ALL_FEATURES)} features")


if __name__ == "__main__":
    main()
