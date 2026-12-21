"""Writes the ring-waves network (network.boo) and its input files.

A ring of groups whose stable states are moving spiking patterns: a wave going clockwise, one going
counter-clockwise, two waves going round together, and the quiet ring. Inputs move it between them.
  python3 code/make_network.py [PROJECT_DIR]
Parameters are the constants below (env overrides: e.g. W_NB=1.4 python3 code/make_network.py /tmp/p).
"""
import math
import os
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..")


def p(name, default):
    return type(default)(os.environ.get(name, default))


N = p("N", 12)                      # groups around the ring
SIZE = p("SIZE", 20)                # excitatory cells per group
LOCAL_SIZE = p("LOCAL_SIZE", 6)     # local inhibitory cells per group (only inputs drive them)
INH_SIZE = p("INH_SIZE", 40)        # the shared inhibitory pool
# Weights are the jump at rest (mV); reversal potentials scale them by the driving force.
W_NB = p("W_NB", 1.5)               # a group -> each neighbour, every cell to every cell
DELAY_MS = p("DELAY_MS", 8.0)       # synaptic delay between neighbouring groups: sets the wave's speed
W_REC = p("W_REC", 0.3)             # within a group
ADAPT_MV = p("ADAPT_MV", 60.0)      # spike-triggered threshold rise (the refractory tail)
ADAPT_MS = p("ADAPT_MS", 25.0)
W_EI = p("W_EI", 0.5)
W_IE = p("W_IE", 0.5)
W_LOCAL = p("W_LOCAL", 4.0)         # local inhibitory cells -> their group
LOCAL_MS = p("LOCAL_MS", 20.0)
BG_HZ = p("BG_HZ", 500.0)
BG_MV = p("BG_MV", 0.5)
KICK_HZ = p("KICK_HZ", 2000.0)      # a launch: onto one group
KICK_MV = p("KICK_MV", 3.0)
KICK_MS = p("KICK_MS", 10)
BLOCK_HZ = p("BLOCK_HZ", 2000.0)    # a launch's block: onto the local inhibitory cells of the group on one side
BLOCK_MV = p("BLOCK_MV", 3.0)
BLOCK_MS = p("BLOCK_MS", 40)
STOP_HZ = p("STOP_HZ", 4000.0)      # stop: onto the shared inhibitory pool
STOP_MV = p("STOP_MV", 3.0)
STOP_MS = p("STOP_MS", 200)
SWITCH_MS = p("SWITCH_MS", 300)    # a switch: stop, then launch the new pattern this long after the stop starts
NOISE_HZ = p("NOISE_HZ", 1000.0)    # a noise burst onto every excitatory cell
NOISE_MV = p("NOISE_MV", 0.4)
# The wave's timing with the defaults, measured (seeds 1-3, sd 0.01 ms): a kick fires its group LATENCY_MS after it
# starts, and a wave moves one group every HOP_MS. Timed inputs (collide, hold) use them; re-measure them with
# code/waves.py if the parameters change.
LATENCY_MS = 2.7
HOP_MS = 102.21 / 12

R = 1000  # µm


def at(angle, r, z=0):
    return f"[{r * math.cos(angle):.0f}, {r * math.sin(angle):.0f}, {z}]"


def network():
    step = 2 * math.pi / N
    pops, conns = [], []
    for i in range(N):
        pops.append(f"    (name=g{i}, type=exc, count={SIZE}, random=(ball=(center={at(i * step, R)}, radius=100)), seed={i + 1}),")
    for i in range(N):
        pops.append(f"    (name=local{i}, type=inh, count={LOCAL_SIZE}, random=(ball=(center={at(i * step, R - 250)}, radius=40)), seed={i + 101}),")
    pops.append(f"    (name=inh, type=inh, count={INH_SIZE}, random=(ball=(center=[0, 0, 0], radius=250)), seed=201),")
    for i in range(N):
        conns.append(f"    (from=g{i}, to=[g{(i + 1) % N}, g{(i - 1) % N}], type=neighbour),")
        conns.append(f"    (from=g{i}, to=g{i}, type=recurrent),")
        conns.append(f"    (from=local{i}, to=g{i}, type=block),")
    groups = ", ".join(f"g{i}" for i in range(N))
    return f"""// A ring of {N} groups ({SIZE} excitatory cells each) whose stable states are moving spiking patterns.
//
// Every group excites both of its neighbours, so a volley in one group fires the groups on either side, {DELAY_MS:g} ms
// later. What stops a wave from turning back is the tail it leaves: each spike raises the cell's threshold by
// {ADAPT_MV:g} mV, fading over {ADAPT_MS:g} ms (spike-frequency adaptation), so the group a wave has just left can't fire
// again when the next group's volley comes back to it, while the group ahead, silent for a whole turn, can. So:
// - a wave going clockwise keeps going clockwise, and one going counter-clockwise keeps going counter-clockwise:
//   two different periodic spiking patterns over the same cells, each self-sustaining;
// - two waves can go round together, half a ring apart: a third pattern, at twice the rate;
// - the quiet ring is stable too: the background alone fires nothing.
// A kick to one group shifts a wave's phase but not its direction. Two waves that meet head-on both die, each on
// the other's tail.
//
// Inputs (see the input files and docs/notes.md):
// - launch: a kick to one group while the local inhibitory cells of the group on one side hold it down: a single
//   wave leaves in the other direction;
// - stop: a kick to the shared inhibitory pool, longer than a turn: every wave dies. A switch to another pattern
//   is a stop, then the new pattern's launches;
// - a launch in the other direction while a wave runs: the two meet and both die;
// - a kick with both sides free: on the quiet ring, two waves leave in opposite directions and die where they
//   meet; ahead of a running wave, the wave jumps on but keeps its direction.
// Inputs to a running wave work only if they land where the cells have recovered, so collide and hold time them
// to the wave (code/make_network.py, when()).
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
],
synapse_types=[
    (name=neighbour, weight={W_NB}, delay={DELAY_MS:g} ms),
    (name=recurrent, weight={W_REC}),
    (name=to_inh, weight={W_EI}),
    (name=from_inh, weight={W_IE}),
    (name=block, weight={W_LOCAL}, current=(time={LOCAL_MS:g} ms)),
],
populations=[
{chr(10).join(pops)}
],
sets=[
    (name=ring, members=[{groups}]),
],
connections=[
{chr(10).join(conns)}
    (from=ring, to=inh, pattern=random, probability=0.2, type=to_inh),
    (from=inh, to=ring, type=from_inh),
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


def background():
    return (source("background-exc", '{ regex = "^g[0-9]+-" }', BG_HZ, BG_MV)
            + "\n" + source("background-inh", '{ prefix = "inh-" }', BG_HZ, BG_MV))


def launch(direction, k, start):
    """One wave from group k: kick k while the group behind it (for cw, k-1) is held down."""
    behind = (k - 1) % N if direction == "cw" else (k + 1) % N
    return (source(f"launch-{direction}-{k}-{start}-block", f'{{ prefix = "local{behind}-" }}', BLOCK_HZ, BLOCK_MV,
                   max(start - 10, 0), BLOCK_MS, f"launch {direction} from group {k}, at {start} ms: hold group {behind} down")
            + "\n" + source(f"launch-{direction}-{k}-{start}", f'{{ prefix = "g{k}-" }}', KICK_HZ, KICK_MV, start, KICK_MS))


def kick(k, start):
    return source(f"kick-{k}-{start}", f'{{ prefix = "g{k}-" }}', KICK_HZ, KICK_MV, start, KICK_MS, f"kick group {k}, at {start} ms (both sides free)")


def stop(start):
    return source(f"stop-{start}", '{ prefix = "inh-" }', STOP_HZ, STOP_MV, start, STOP_MS, f"stop: every wave dies, at {start} ms")


def noise(start, ms):
    return source(f"noise-{start}", '{ regex = "^g[0-9]+-" }', NOISE_HZ, NOISE_MV, start, ms, f"noise burst on every group, {ms} ms at {start} ms")


PATTERNS = {"cw": [("cw", 0)], "ccw": [("ccw", 0)], "cw2": [("cw", 0), ("cw", N // 2)],
            "ccw2": [("ccw", 0), ("ccw", N // 2)], "quiet": []}


def switch(pattern, start):
    """Stop whatever runs, then launch the pattern."""
    return stop(start) + "".join("\n" + launch(d, k, start + SWITCH_MS) for d, k in PATTERNS[pattern])


def when(launched, k, after, direction="cw"):
    """The start of a kick that fires its group as a wave launched from group 0 (a kick starting at `launched`)
    reaches group k, the first time after `after` (ms)."""
    hops = k if direction == "cw" else (N - k) % N
    t = launched + LATENCY_MS + hops * HOP_MS
    turn = N * HOP_MS
    n = max(0, math.ceil((after - t) / turn))
    return round(t + n * turn - LATENCY_MS)


def write(name, doc, *sources):
    text = "# @doc[start]\n" + "".join(f"# {line}\n" if line else "#\n" for line in doc.strip().split("\n")) + "# @doc[end]\n\n"
    text += background() + "".join("\n" + s for s in sources)
    with open(os.path.join(OUT, f"{name}.inputs.toml"), "w") as f:
        f.write(text)


def main():
    with open(os.path.join(OUT, "network.boo"), "w") as f:
        f.write(network())
    write("switch", f"""
# Switch between spiking patterns

Each pattern is a wave of volleys going round the ring, one group every {HOP_MS:.1f} ms, and keeps itself going with no
input. A switch is a stop (a {STOP_MS} ms kick to the inhibitory pool) and a launch {SWITCH_MS} ms later: a kick to group 0 while
the group behind it is held down, so a single wave leaves in one direction.

| Time | Input | Pattern |
| --- | --- | --- |
| 0-0.5 s | Background only | quiet |
| 0.5 s | launch cw | **cw**: one wave clockwise, each cell firing about every 102 ms |
| 2.5 s | switch to ccw | **ccw**: the same cells, in the opposite order |
| 4.5 s | switch to cw2 | **cw2**: two waves half a ring apart, each cell firing every 51 ms |
| 6.5 s | switch to ccw2 | **ccw2** |
| 8.5 s | stop | quiet |
""", launch("cw", 0, 500), "\n" + switch("ccw", 2500), "\n" + switch("cw2", 4500), "\n" + switch("ccw2", 6500),
        "\n" + stop(8500))
    t_kick = when(1500, 0, 3000)   # kick group N/2 as the wave reaches group 0
    write("hold", f"""
# The patterns hold

| Time | Input | What happens |
| --- | --- | --- |
| 0.5 s | a kick to group 0, both sides free | two waves leave in opposite directions, meet half a ring away and both die: the quiet ring is stable |
| 1.5 s | launch cw | **cw** |
| {t_kick / 1000:.3f} s | a kick to group {N // 2}, half a ring ahead of the wave | the kick launches two waves; the one going back meets the old wave head-on and both die; the one going forward carries on: the wave jumps half a turn but keeps its direction |
| 5-6 s | a noise burst on every cell ({NOISE_HZ:g} Hz x {NOISE_MV:g} mV, which takes the mean drive to 2.6 times the background's) | the wave keeps going clockwise |
| 7.5 s | stop | quiet |
""", kick(0, 500), "\n" + launch("cw", 0, 1500), "\n" + kick(N // 2, t_kick), "\n" + noise(5000, 1000), "\n" + stop(7500))
    t1 = when(500, 0, 2000)                       # the cw wave at group 0
    t2 = when(3000, 0, 4500)                      # one of two cw waves at group 0, the other at N/2
    write("collide", f"""
# Waves annihilate

Waves going opposite ways can't pass each other: where they meet, each runs into the other's tail and both die. So a
launch in the other direction takes a wave away.

| Time | Input | Pattern |
| --- | --- | --- |
| 0.5 s | launch cw | **cw** |
| {t1 / 1000:.3f} s | launch ccw from group {N // 2}, half a ring ahead of the wave | the two waves meet and die: **quiet** |
| 3 s | launch cw from groups 0 and {N // 2} | **cw2** |
| {t2 / 1000:.3f} s | launch ccw from group {N // 4}, between the two waves | it meets the wave behind it and both die: **cw** |
| 6.5 s | stop | quiet |
""", launch("cw", 0, 500), "\n" + launch("ccw", N // 2, t1), "\n" + launch("cw", 0, 3000), "\n" + launch("cw", N // 2, 3000),
        "\n" + launch("ccw", N // 4, t2), "\n" + stop(6500))


if __name__ == "__main__":
    main()
