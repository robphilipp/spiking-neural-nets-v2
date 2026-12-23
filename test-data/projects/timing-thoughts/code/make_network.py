"""Writes the timing-thoughts network (network.boo) and its input files.

Thoughts carried by timing: the same 12 groups of cells take part in every thought, at the same rate, and the
thoughts differ only in the order in which the groups fire. Each thought is a cycle through all 12 groups; a group
fires only when the two groups before it in a thought fire one hop apart (a coincidence), so which thought runs is
set by the last two volleys, not by which cells are active.
  python3 code/make_network.py [PROJECT_DIR]
Parameters are the constants below (env overrides: e.g. W_HOP=0.6 python3 code/make_network.py /tmp/p).
"""
import math
import os
import random
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..")


def p(name, default):
    return type(default)(os.environ.get(name, default))


N = p("N", 12)                      # groups
SIZE = p("SIZE", 20)                # excitatory cells per group
K = p("K", 3)                       # thoughts: orders of the groups
ORDER_SEED = p("ORDER_SEED", 3)     # which orders (chosen so that no two thoughts share a consecutive pair)
SYMMETRIC = p("SYMMETRIC", 0)       # 1: every thought is thought 0 with the groups relabelled (see orders())
HOP_MS = p("HOP_MS", 8.0)           # delay from one group to the next in a thought
W_HOP = p("W_HOP", 0.9)             # the group before -> this group, one hop delay (every cell to every cell)
SKIP_EXTRA_MS = p("SKIP_EXTRA_MS", 1.2)  # a volley fires about this long after its inputs: the skip waits as long
W_SKIP = p("W_SKIP", 0.9)           # the group two before -> this group, two hops delay: alone each is too weak
SYN_MS = p("SYN_MS", 2.0)           # hop and skip inputs as currents lasting this long (0: instant jumps). With a
                                    # current, a cell driven harder crosses threshold sooner, so the true successor
                                    # (two inputs) fires before a fork (one input and noise) and its veto wins
W_REC = p("W_REC", 0.1)             # within a group: makes a volley all or none
SPEED = p("SPEED", 100.0)           # conduction speed (m/s): fast, so a link's delay doesn't depend on how far apart
                                    # its groups happen to be drawn (at 1 m/s it varied by up to 1.2 ms)
EXC_DECAY_MS = p("EXC_DECAY_MS", 8.0)  # excitatory membrane time constant: shorter makes the coincidence sharper
ADAPT_MV = p("ADAPT_MV", 30.0)      # spike-triggered threshold rise: a group that fired can't fire again soon
ADAPT_MS = p("ADAPT_MS", 20.0)
E_INH = p("E_INH", -90.0)           # excitatory cells' inhibitory reversal (mV): inhibition can pull them at most this
                                    # far, and a coincidence (about 25 mV) fires a cell even from -75 mV
INH_SIZE = p("INH_SIZE", 20)
P_EI = p("P_EI", 0.3)
W_EI = p("W_EI", 3.0)
W_IE = p("W_IE", 0.5)
INH_DELAY_MS = p("INH_DELAY_MS", 0.5)  # exc -> inh and inh -> exc delays: the veto must come fast
BG_INH_MV = p("BG_INH_MV", 0.2)     # background onto the inhibitory pool
INH_MS = p("INH_MS", 0.0)           # inhibition as a slow current lasting this long (0: a brief pulse); a slow current
                                    # sums over volleys, so it tracks how many thoughts are running
BG_HZ = p("BG_HZ", 500.0)
BG_MV = p("BG_MV", 0.3)             # background: quiet enough that a thought runs on unchanged
NOISE_MV = p("NOISE_MV", 0.5)      # background in wander: forks win now and then, and the thought switches
KICK_HZ = p("KICK_HZ", 2000.0)      # a kick to one group: fires it once
KICK_MV = p("KICK_MV", 6.0)
KICK_MS = p("KICK_MS", 3)
STOP_HZ = p("STOP_HZ", 4000.0)      # stop: a kick to the inhibitory pool, longer than a cycle
STOP_MV = p("STOP_MV", 3.0)
STOP_MS = p("STOP_MS", 200)
R = 600


def clashes(os_):
    """How many clashes: pairs that two thoughts share, and groups other than the true successor that get both
    volleys of a pair."""
    hop, skip = {}, {}
    for o in os_:
        for i in range(N):
            hop.setdefault(o[i - 1], set()).add(o[i]); skip.setdefault(o[i - 2], set()).add(o[i])
    shared = (K * N - len({(o[i - 1], o[i]) for o in os_ for i in range(N)})
              + K * N - len({(o[i - 2], o[i]) for o in os_ for i in range(N)}))   # pairs two thoughts share
    return shared + sum(len(hop[o[i - 1]] & skip[o[i - 2]]) - 1 for o in os_ for i in range(N))


def climb(rng, free, build):
    """Seeded hill climb: swap groups within the free orders until clashes(build(free)) is 0."""
    for _ in range(2000):
        os_ = [rng.sample(range(N), N) for _ in range(free)]
        cost = clashes(build(os_))
        for _ in range(20000):
            if cost == 0:
                return build(os_)
            o = os_[rng.randrange(free)]
            i, j = rng.sample(range(N), 2)
            o[i], o[j] = o[j], o[i]
            c = clashes(build(os_))
            if c <= cost:
                cost = c
            else:
                o[i], o[j] = o[j], o[i]
    raise SystemExit("no orders found")


def orders():
    """K cyclic orders of the N groups. Any running thought is a pair (a, b) one hop apart; the group it fires next
    is the one that gets b one hop later and a two hops later. The orders are chosen so that no two thoughts share a
    pair, and for every consecutive pair of every thought exactly one group in the network gets both: its own
    successor. By default thought 0 is 0, 1, ..., N-1 and the others are free; with SYMMETRIC=1, thought k is thought 0
    with every group shifted by k*N/K, so the wiring treats every thought alike."""
    rng = random.Random(ORDER_SEED)
    if SYMMETRIC:
        shift = N // K
        return climb(rng, 1, lambda os_: [[(g + k * shift) % N for g in os_[0]] for k in range(K)])
    return climb(rng, K - 1, lambda os_: [list(range(N))] + os_)


ORDERS = orders()


def at(angle, r, z=0):
    return f"[{r * math.cos(angle):.0f}, {r * math.sin(angle):.0f}, {z}]"


def network():
    step = 2 * math.pi / N
    pops = [f"    (name=g{i}, type=exc, count={SIZE}, random=(ball=(center={at(i * step, R)}, radius=100)), seed={i + 1}),"
            for i in range(N)]
    pops.append(f"    (name=inh, type=inh, count={INH_SIZE}, random=(ball=(center=[0, 0, 0], radius=250)), seed=201),")
    hop, skip = set(), set()
    for o in ORDERS:
        for i in range(N):
            hop.add((o[i - 1], o[i])); skip.add((o[i - 2], o[i]))
    conns = [f"    (from=g{i}, to=g{i}, type=recurrent)," for i in range(N)]
    conns += [f"    (from=g{a}, to=g{b}, type=hop)," for a, b in sorted(hop)]
    conns += [f"    (from=g{a}, to=g{c}, type=skip)," for a, c in sorted(skip)]
    groups = ", ".join(f"g{i}" for i in range(N))
    CUR = f", current=(time={SYN_MS:g} ms)" if SYN_MS else ""
    listing = "\n".join(f"//   t{k}: " + " ".join(f"g{g}" for g in o) for k, o in enumerate(ORDERS))
    return f"""// Thoughts carried by timing: {N} groups ({SIZE} excitatory cells each) and {K} thoughts, each a cycle through every
// group in its own order, one hop per group ({HOP_MS:g} ms delay, about {HOP_MS + SKIP_EXTRA_MS:g} ms with the time to fire):
{listing}
// A group gets the group before it in each thought one hop later and the group two before it two hops later;
// either alone is too weak to fire it (W {W_HOP:g} and {W_SKIP:g} mV per cell, {SIZE} cells), both together fire it. So
// the last two volleys decide what fires next, and the orders are chosen so that every pair of volleys one hop
// apart fires exactly one group. Every cell fires once per cycle whichever thought runs: only the order differs.
// A threshold rise after each spike ({ADAPT_MV:g} mV, fading over {ADAPT_MS:g} ms) stops a group firing twice in a row.
// Competition: every volley fires the fast inhibitory pool, whose veto ({W_IE:g} mV a cell, toward {E_INH:g} mV) stops
// any other volley in the next few ms, so one thought runs at a time. The hop and skip inputs are {SYN_MS:g} ms currents,
// so the true successor (two inputs) crosses threshold before a fork (one input and noise) and vetoes it. Now and then
// noise lets a fork cross first: it vetoes the successor, and with the last volley it forms a pair of another
// thought, which runs on: a switch.
//
// Written by code/make_network.py (change the parameters there).
(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        decay_time={EXC_DECAY_MS:g} ms, excitatory_reversal=0 mV, inhibitory_reversal={E_INH:g} mV, conduction_speed={SPEED:g} m/s,
        threshold_adaptation=(amount={ADAPT_MV:g} mV, time={ADAPT_MS:g} ms)),
    (name=inh, inhibitory=true, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed={SPEED:g} m/s),
],
synapse_types=[
    (name=hop, weight={W_HOP}, delay={HOP_MS:g} ms{CUR}),
    (name=skip, weight={W_SKIP}, delay={2 * HOP_MS + SKIP_EXTRA_MS:g} ms{CUR}),
    (name=recurrent, weight={W_REC}),
    (name=to_inh, weight={W_EI}, delay={INH_DELAY_MS:g} ms),
    (name=from_inh, weight={W_IE}, delay={INH_DELAY_MS:g} ms{f", current=(time={INH_MS:g} ms)" if INH_MS else ""}),
],
populations=[
{chr(10).join(pops)}
],
sets=[
    (name=groups, members=[{groups}]),
],
connections=[
{chr(10).join(conns)}
    (from=groups, to=inh, pattern=random, probability={P_EI}, type=to_inh),
    (from=inh, to=groups, type=from_inh),
],
)
"""


def source(name, neurons, hz, mv, start=None, duration=None, comment=None):
    lines = [f"# {comment}"] if comment else []
    lines += ["[[source]]", f'name = "{name}"', 'kind = "poisson"', f"neurons = {neurons}", f"hz = {hz:g}", f"mv = {mv:g}"]
    if start is not None:
        lines.append(f'start = "{start} ms"')
    if duration is not None:
        lines.append(f'duration = "{duration} ms"')
    return "\n".join(lines) + "\n"


def background(mv=None):
    return (source("background-exc", '{ regex = "^g[0-9]+-" }', BG_HZ, BG_MV if mv is None else mv)
            + "\n" + source("background-inh", '{ prefix = "inh-" }', BG_HZ, BG_INH_MV))


def kick(g, start, label=""):
    return source(f"kick-g{g}-{start}", f'{{ prefix = "g{g}-" }}', KICK_HZ, KICK_MV, start, KICK_MS,
                  f"kick group {g} at {start} ms{label}")


def launch(k, start, pos=0):
    """Start thought k: kick two of its groups one hop apart (positions pos and pos+1 in its order)."""
    o = ORDERS[k]
    a, b = o[pos % N], o[(pos + 1) % N]
    return (kick(a, start, f": launch t{k}, first of its pair") + "\n"
            + kick(b, start + int(round(HOP_MS + SKIP_EXTRA_MS)), f": launch t{k}, second of its pair"))


def stop(start):
    return source(f"stop-{start}", '{ prefix = "inh-" }', STOP_HZ, STOP_MV, start, STOP_MS, f"stop: every volley dies, at {start} ms")


def write(name, doc, *sources, mv=None):
    text = "# @doc[start]\n" + "".join(f"# {line}\n" if line else "#\n" for line in doc.strip().split("\n")) + "# @doc[end]\n\n"
    text += background(mv) + "".join("\n" + s for s in sources)
    with open(os.path.join(OUT, f"{name}.inputs.toml"), "w") as f:
        f.write(text)


def main():
    with open(os.path.join(OUT, "network.boo"), "w") as f:
        f.write(network())
    write("launch", f"""
# Each thought in turn

Each thought is started by kicking two of its groups one hop apart, and stopped by a kick to the inhibitory pool.

| Time | Input | Thought |
| --- | --- | --- |
""" + "\n".join(f"| {0.5 + 2 * k:g} s | launch t{k} | **t{k}** |" for k in range(K)), *[launch(k, 500 + 2000 * k) + "\n" + stop(2000 + 2000 * k) for k in range(K)])
    write("wander", f"""
# Spontaneous wandering

Thought t0 is launched at 0.5 s, and the background is raised to {NOISE_MV:g} mV. At each hop the running volley also
reaches the groups that follow it in the other thoughts (forks), one input each, just too weak to fire them. Now and
then the noise lets a fork fire before the true successor: its veto stops the successor, and with the last volley it
forms a pair of another thought, which runs on. The thoughts switch, with no input.
""", launch(0, 500), mv=NOISE_MV)
    print("orders:", ORDERS)


if __name__ == "__main__":
    main()
