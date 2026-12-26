"""Writes the thought-attractors network (network.boo) and its input files.

A balanced E-I network with eight excitatory clusters. One cluster at a time takes over (an attractor: a "thought"),
tires through spike-frequency adaptation and lets go, and the irregular activity of the rest decides which cluster
takes over next. Readout cells trace the sequence. Optional links between clusters make some transitions likelier
(a train of thought).
  python3 code/make_network.py [PROJECT_DIR]
Parameters are the constants below (env overrides: e.g. W_IN=1.2 python3 code/make_network.py /tmp/p).
"""
import math
import os
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..")


def p(name, default):
    return type(default)(os.environ.get(name, default))


K = p("K", 8)                       # clusters
CLUSTER = p("CLUSTER", 50)          # excitatory cells per cluster
REST = p("REST", 200)               # excitatory cells in no cluster
INH = p("INH", 150)
READOUT = p("READOUT", 5)           # readout cells per cluster
# Weights are the jump at rest (mV); reversal potentials scale them by the driving force.
P_IN = p("P_IN", 0.5)               # within a cluster
W_IN = p("W_IN", 2.0)
NMDA_MS = p("NMDA_MS", 50.0)        # within-cluster synapses: a slow (NMDA-like) current
P_EE = p("P_EE", 0.1)               # every other E -> E pair (between clusters, and the rest)
W_EE = p("W_EE", 0.3)
P_LINK = p("P_LINK", 0.5)           # train of thought: cluster k -> cluster LINKS[k] (only in network-linked.boo)
W_LINK = p("W_LINK", 0.02)
P_EI = p("P_EI", 0.3)
W_EI = p("W_EI", 0.6)
P_IE = p("P_IE", 0.4)
W_IE = p("W_IE", 1.5)
P_II = p("P_II", 0.3)
W_II = p("W_II", 1.5)
ADAPT_MV = p("ADAPT_MV", 0.2)       # spike-triggered threshold rise on excitatory cells...
ADAPT_MS = p("ADAPT_MS", 800.0)
STD_USE = p("STD_USE", 0.0)         # short-term depression of within-cluster synapses (Tsodyks-Markram use; 0 = off)
STD_MS = p("STD_MS", 800.0)         # resource recovery time
STF_MS = p("STF_MS", 1.0)           # facilitation time: each spike raises the use, which relaxes back this slowly     # ...fading slowly: an active cluster tires
W_OUT = p("W_OUT", 0.5)             # cluster k -> its readout cells, every cell
BG_HZ = p("BG_HZ", 1000.0)          # Poisson background, per cell
BG_MV = p("BG_MV", 0.8)
BG_EXC_HZ = p("BG_EXC_HZ", BG_HZ)   # the excitatory cells' background rate (fewer, bigger events: more fluctuation)
BG_INH_MV = p("BG_INH_MV", 0.8)
CUE_HZ = p("CUE_HZ", 1000.0)        # a cue: extra input to one cluster
CUE_MV = p("CUE_MV", 1.0)
CUE_MS = p("CUE_MS", 50)
KICK_CELL = p("KICK_CELL", "c3-7")  # perturb: one input spike to this one cell...
KICK_MV = p("KICK_MV", 20.0)        # ...big enough to make it fire once: one extra spike...
KICK_MS = p("KICK_MS", 1250)        # ...at this time
LINKS = [(k + 3) % K for k in range(K)]   # the preferred next thought: 0 -> 3 -> 6 -> 1 -> 4 -> 7 -> 2 -> 5 -> 0

R = 900  # µm


def at(angle, r, z=0):
    return f"[{r * math.cos(angle):.0f}, {r * math.sin(angle):.0f}, {z}]"


def std():
    return f", short_term=(use={STD_USE:g}, facilitation_time={STF_MS:g} ms, recovery_time={STD_MS:g} ms)" if STD_USE > 0 else ""


def network(linked=False, title=None, intro=""):
    step = 2 * math.pi / K
    pops, conns = [], []
    for k in range(K):
        pops.append(f"    (name=c{k}, type=exc, count={CLUSTER}, random=(ball=(center={at(k * step, R)}, radius=150)), seed={k + 1}),")
    pops.append(f"    (name=rest, type=exc, count={REST}, random=(ball=(center=[0, 0, 0], radius=350)), seed=21),")
    pops.append(f"    (name=inh, type=inh, count={INH}, random=(ball=(center=[0, 0, 0], radius=300)), seed=22),")
    for k in range(K):
        pops.append(f"    (name=out{k}, type=readout, count={READOUT}, random=(ball=(center={at(k * step, R + 450, 200)}, radius=40)), seed={k + 31}),")
    for k in range(K):
        conns.append(f"    (from=c{k}, to=c{k}, pattern=random, probability={P_IN}, type=within),")
        others = ", ".join(f"c{j}" for j in range(K) if j != k)
        conns.append(f"    (from=c{k}, to=[{others}, rest], pattern=random, probability={P_EE}, type=ee),")
        if linked:
            conns.append(f"    (from=c{k}, to=c{LINKS[k]}, pattern=random, probability={P_LINK}, type=link),")
        conns.append(f"    (from=c{k}, to=out{k}, type=readout),")
    clusters = ", ".join(f"c{k}" for k in range(K))
    chain = " -> ".join(str(k) for k in _cycle())
    link_doc = (f"// Linked: each cluster also excites one other ({P_LINK:g} of pairs, {W_LINK:g} mV), so after cluster k the next thought\n"
                f"// is likelier to be LINKS[k]: {chain} -> ... (a train of thought).\n" if linked else
                "// Symmetric: no cluster is linked to another more than the rest (see network-linked.boo for a train of thought).\n")
    title = title or ("Linked thoughts" if linked else "Spontaneous thoughts")
    return f"""// @doc[start]
// # {title}
//
{intro}// A balanced E-I network with {K} excitatory clusters ({CLUSTER} cells each), {REST} unclustered
// excitatory cells and {INH} inhibitory cells. Within a cluster, connections are dense ({P_IN:g}) and slow (an NMDA-like
// {NMDA_MS:g} ms current), so a cluster can take over and hold itself up: an attractor, a "thought". Shared inhibition lets
// only one cluster hold at a time. Each spike raises an excitatory cell's threshold by {ADAPT_MV:g} mV, fading over
// {ADAPT_MS:g} ms (spike-frequency adaptation), so a cluster that holds tires and lets go; then the irregular activity of
// the whole network (balanced, chaotic: a single extra spike changes what follows) decides which cluster takes
// over next. Readout cells out<k> fire only while cluster k holds: their spikes trace the sequence of thoughts.
// A cue (extra input to one cluster for {CUE_MS} ms) makes the network jump to that cluster.
{link_doc}// @doc[end]
//
// Written by code/make_network.py (change the parameters there).
(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s,
        threshold_adaptation=(amount={ADAPT_MV:g} mV, time={ADAPT_MS:g} ms)),
    (name=inh, inhibitory=true, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
    // Readouts: no background, so they fire only when their cluster's whole population is firing fast.
    (name=readout, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        decay_time=10 ms, excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=within, weight={W_IN}, current=(time={NMDA_MS:g} ms){std()}),
    (name=ee, weight={W_EE}),
    (name=link, weight={W_LINK}, current=(time={NMDA_MS:g} ms)),
    (name=ei, weight={W_EI}),
    (name=ie, weight={W_IE}),
    (name=ii, weight={W_II}),
    (name=readout, weight={W_OUT}),
],
populations=[
{chr(10).join(pops)}
],
sets=[
    (name=excitatory, members=[{clusters}, rest]),
],
connections=[
{chr(10).join(conns)}
    (from=rest, to=excitatory, pattern=random, probability={P_EE}, type=ee),
    (from=excitatory, to=inh, pattern=random, probability={P_EI}, type=ei),
    (from=inh, to=excitatory, pattern=random, probability={P_IE}, type=ie),
    (from=inh, to=inh, pattern=random, probability={P_II}, type=ii),
],
)
"""


def _cycle():
    seq, k = [0], LINKS[0]
    while k != 0:
        seq.append(k)
        k = LINKS[k]
    return seq


def source(name, neurons, hz, mv, start=None, duration=None, comment=None):
    lines = [f"# {comment}"] if comment else []
    lines += ["[[source]]", f'name = "{name}"', 'kind = "poisson"', f"neurons = {neurons}", f"hz = {hz:g}", f"mv = {mv:g}"]
    if start is not None:
        lines.append(f'start = "{start} ms"')
    if duration is not None:
        lines.append(f'duration = "{duration} ms"')
    return "\n".join(lines) + "\n"


def background():
    return (source("background-exc", '{ regex = "^(c[0-9]+|rest)-" }', BG_EXC_HZ, BG_MV)
            + "\n" + source("background-inh", '{ prefix = "inh-" }', BG_HZ, BG_INH_MV))


def cue(k, start, mv=None, ms=None):
    mv = CUE_MV if mv is None else mv
    ms = ms or CUE_MS
    return source(f"cue-{k}-{start}", f'{{ prefix = "c{k}-" }}', CUE_HZ, mv, start, ms, f"cue: cluster {k}, {ms} ms at {start} ms")


def write(name, doc, *sources):
    text = "# @doc[start]\n" + "".join(f"# {line}\n" if line else "#\n" for line in doc.strip().split("\n")) + "# @doc[end]\n\n"
    text += background() + "".join("\n" + s for s in sources)
    with open(os.path.join(OUT, f"{name}.inputs.toml"), "w") as f:
        f.write(text)


# network-facilitating.boo: within-cluster synapses facilitate (which helps a cluster take over) and deplete, but
# recover fast enough that a held cluster stays stable; stronger inhibition makes one cluster win; and a weak, slow
# threshold rise brings the held cluster toward the edge, where noise decides when it lets go. Thoughts last about
# 0.5-0.6 s, with a long tail on the right (CV about 0.5), as perceptual switching does.
FACILITATING = dict(ADAPT_MV=0.02, ADAPT_MS=5000.0, STD_USE=0.05, STF_MS=500.0, STD_MS=550.0, W_IN=1.5, W_IE=2.0)


def facilitating():
    g = globals()
    saved = {k: g[k] for k in FACILITATING}
    g.update(FACILITATING)
    try:
        intro = ("// Within-cluster synapses facilitate and deplete (Tsodyks-Markram) but a held cluster stays\n"
                "// stable; a weak, slow threshold rise brings it to the edge, and noise decides when it lets go.\n//\n")
        return network(False, "Facilitating thoughts", intro)
    finally:
        g.update(saved)


def main():
    with open(os.path.join(OUT, "network-facilitating.boo"), "w") as f:
        f.write(facilitating())
    with open(os.path.join(OUT, "network.boo"), "w") as f:
        f.write(network(False))
    with open(os.path.join(OUT, "network-linked.boo"), "w") as f:
        f.write(network(True))
    write("wander", """
# Spontaneous wandering

Background only, for 30 s. One cluster at a time takes over, holds for a while, tires and lets go, and another takes
over: a sequence of "thoughts" nobody asked for. The readout cells (out0-out7) trace it. Run it on `network.boo`
(no cluster preferred) or on `network-linked.boo` (a train of thought: after cluster k, cluster k+3 is likelier).
""")
    cues = [(k, 2000 + 2500 * i) for i, k in enumerate([5, 2, 7, 0, 3, 6, 1, 4])]
    write("cued", "\n".join([
        "# Cued jumps",
        "",
        f"Background, plus a {CUE_MS} ms cue ({CUE_HZ:g} Hz x {CUE_MV:g} mV per cell) to one cluster every 2.5 s: the network jumps to",
        "that cluster, then goes back to wandering.",
        "",
        "| Time | Cue |",
        "| --- | --- |",
        *[f"| {t / 1000:g} s | cluster {k} |" for k, t in cues],
    ]), *[cue(k, t) for k, t in cues])
    write("perturb", f"""
# A tiny perturbation

The same as wander, plus one input spike of {KICK_MV:g} mV to a single cell ({KICK_CELL}) at {KICK_MS / 1000:g} s, so that
it fires once more than it would have: one extra spike among the 600 excitatory cells. Run it and wander with the same
seed and compare the readouts: they are identical up to {KICK_MS / 1000:g} s, then the spikes differ, and usually within a
few seconds the sequence of thoughts parts for good. The network is chaotic: the difference of one spike grows until
it decides which cluster takes over next.
""", f"""# one small input spike to one cell
[[source]]
name = "kick"
kind = "pulse"
neurons = {{ regex = "^{KICK_CELL}$" }}
at = ["{KICK_MS} ms"]
mv = {KICK_MV:g}
""")


if __name__ == "__main__":
    main()
