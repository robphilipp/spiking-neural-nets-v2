"""Writes the ring-waves network (network.boo) and its input files.

A ring of groups whose stable states are moving spiking patterns: a wave going clockwise, one going
counter-clockwise, two waves going round together, and the quiet ring. Inputs move it between them: phase-timed
launches and stops, or commands (add, remove, reverse) that act from any phase through coincidence detectors.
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

# Commands that work from any phase: detector cells at every group fire only on the command AND a volley in their
# group AND one in the neighbouring group a hop earlier, so they know where the wave is and which way it goes.
COMMANDS = ("add", "remove", "reverse")
DET_SIZE = p("DET_SIZE", 5)         # detector cells per group, direction and command
DET_DECAY_MS = p("DET_DECAY_MS", 5.0)
W_DET = p("W_DET", 0.3)             # a group -> a detector, every cell (two volleys together: below threshold)
CMD_HZ = p("CMD_HZ", 6000.0)        # a command: onto every detector of that command (many small events: a steady level)
CMD_MV = p("CMD_MV", 0.2)
CMD_MS = p("CMD_MS", 30)
LATCH_SIZE = p("LATCH_SIZE", 20)    # per command: inhibitory cells that make it act once
W_DET_LATCH = p("W_DET_LATCH", 40.0)  # a detector -> its latch, through a slow excitatory current: the latch cells
LATCH_MS = p("LATCH_MS", 80.0)      # keep firing for about this long
W_DET_LATCH_FAST = p("W_DET_LATCH_FAST", 16.0)  # and plain jumps, which start the latch at once
W_LATCH = p("W_LATCH", 15.0)        # latch -> detectors: plain jumps, which never go past the inhibitory
                                    # reversal (a slow inhibitory current can, and then excites)
W_DET_KICK = p("W_DET_KICK", 10.0)   # a detector -> a group it launches
KICK_DELAY_MS = p("KICK_DELAY_MS", 3.0)
W_DET_BLOCK = p("W_DET_BLOCK", 40.0)  # a detector -> local inhibitory cells of a group it blocks, through a slow
DET_BLOCK_MS = p("DET_BLOCK_MS", 30.0)  # current, so they keep firing (about 8 spikes each) and hold the group down
REV_BEHIND = p("REV_BEHIND", 3)     # reverse: the new wave starts this many groups behind the old one
ADD_AHEAD = p("ADD_AHEAD", 7)       # add kicks the group this far ahead, and blocks the one behind it
ADD_BLOCK_MS = p("ADD_BLOCK_MS", 20.0)  # add's block behind the new wave: short, since the old wave reaches it five hops on
W_ADD_BLOCK = p("W_ADD_BLOCK", 40.0)
BLOCK_AHEAD = p("BLOCK_AHEAD", 2)   # remove and reverse block from this group ahead on (the group just ahead fires
                                    # before a block can reach it)
REMOVE_BLOCKS = p("REMOVE_BLOCKS", 2)  # how many groups remove blocks, from BLOCK_AHEAD on
TIE_MS = p("TIE_MS", 4.0)           # remove detectors in the second half of the ring see the volleys this much later,
                                    # so that of two waves half a ring apart only one is removed
W_DET_REC = p("W_DET_REC", 6.0)     # within a detector population: one cell firing recruits the rest

R = 1000  # µm


def at(angle, r, z=0):
    return f"[{r * math.cos(angle):.0f}, {r * math.sin(angle):.0f}, {z}]"


def detectors(step):
    """Detector populations and their connections: <command>_<cw|ccw><k>, and latch_<command>."""
    pops, conns = [], []
    seed = 301
    for c, cmd in enumerate(COMMANDS):
        names = []
        for d, sign in (("cw", 1), ("ccw", -1)):
            for k in range(N):
                name = f"{cmd}_{d}{k}"
                names.append(name)
                z = 300 + 150 * c if d == "cw" else -300 - 150 * c
                pops.append(f"    (name={name}, type=det, count={DET_SIZE}, random=(ball=(center={at(k * step, R + 300, z)}, radius=40)), seed={seed}),")
                seed += 1
                ahead = lambda j: f"{(k + sign * j) % N}"
                # remove is the one command given to two waves: those in the second half see the volleys later
                late = "_late" if cmd == "remove" and k >= N // 2 and TIE_MS > 0 else ""
                conns.append(f"    (from=g{(k - sign) % N}, to={name}, type=det_prev{late}),")
                conns.append(f"    (from=g{k}, to={name}, type=det_here{late}),")
                conns.append(f"    (from={name}, to={name}, type=det_rec),")
                if cmd == "add":        # a second wave, half a ring ahead, going the same way
                    conns.append(f"    (from={name}, to=g{ahead(ADD_AHEAD)}, type=det_kick),")
                    conns.append(f"    (from={name}, to=local{ahead(ADD_AHEAD - 1)}, type=det_block_add),")
                elif cmd == "remove":   # block the two groups ahead: this wave dies
                    conns.append(f"    (from={name}, to=[{", ".join(f"local{ahead(BLOCK_AHEAD + j)}" for j in range(REMOVE_BLOCKS))}], type=det_block),")
                else:                   # reverse: this wave dies, and one going back starts behind it
                    conns.append(f"    (from={name}, to=[local{ahead(BLOCK_AHEAD)}, local{ahead(BLOCK_AHEAD + 1)}, local{ahead(-REV_BEHIND + 1)}], type=det_block),")
                    conns.append(f"    (from={name}, to=g{ahead(-REV_BEHIND)}, type=det_kick),")
        pops.append(f"    (name=latch_{cmd}, type=inh, count={LATCH_SIZE}, random=(ball=(center=[0, 0, {600 + 200 * c}], radius=40)), seed={seed}),")
        seed += 1
        members = ", ".join(names)
        conns.append(f"    (from=[{members}], to=latch_{cmd}, type=det_latch),")
        conns.append(f"    (from=[{members}], to=latch_{cmd}, type=det_latch_fast),")
        conns.append(f"    (from=latch_{cmd}, to=[{members}], type=latch),")
    return pops, conns


def network():
    step = 2 * math.pi / N
    pops, conns = [], []
    for i in range(N):
        pops.append(f"    (name=g{i}, type=exc, count={SIZE}, random=(ball=(center={at(i * step, R)}, radius=100)), seed={i + 1}),")
    for i in range(N):
        pops.append(f"    (name=local{i}, type=inh, count={LOCAL_SIZE}, random=(ball=(center={at(i * step, R - 250)}, radius=40)), seed={i + 101}),")
    pops.append(f"    (name=inh, type=inh, count={INH_SIZE}, random=(ball=(center=[0, 0, 0], radius=250)), seed=201),")
    det_pops, det_conns = detectors(step)
    pops += det_pops
    for i in range(N):
        conns.append(f"    (from=g{i}, to=[g{(i + 1) % N}, g{(i - 1) % N}], type=neighbour),")
        conns.append(f"    (from=g{i}, to=g{i}, type=recurrent),")
        conns.append(f"    (from=local{i}, to=g{i}, type=block),")
    conns += det_conns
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
    // Detectors: fast coincidence cells (a command AND two volleys a hop apart).
    (name=det, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        decay_time={DET_DECAY_MS:g} ms, excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=neighbour, weight={W_NB}, delay={DELAY_MS:g} ms),
    (name=recurrent, weight={W_REC}),
    (name=to_inh, weight={W_EI}),
    (name=from_inh, weight={W_IE}),
    (name=block, weight={W_LOCAL}, current=(time={LOCAL_MS:g} ms)),
    (name=det_prev, weight={W_DET}, delay={DELAY_MS:g} ms),
    (name=det_here, weight={W_DET}),
    (name=det_prev_late, weight={W_DET}, delay={DELAY_MS + TIE_MS:g} ms),
    (name=det_here_late, weight={W_DET}, delay={TIE_MS:g} ms),
    (name=det_latch, weight={W_DET_LATCH}, current=(time={LATCH_MS:g} ms)),
    (name=det_block_add, weight={W_ADD_BLOCK}, current=(time={ADD_BLOCK_MS:g} ms)),
    (name=det_latch_fast, weight={W_DET_LATCH_FAST}),
    (name=latch, weight={W_LATCH}),
    (name=det_kick, weight={W_DET_KICK}, delay={KICK_DELAY_MS:g} ms),
    (name=det_block, weight={W_DET_BLOCK}, current=(time={DET_BLOCK_MS:g} ms)),
    (name=det_rec, weight={W_DET_REC}),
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


def command(cmd, start, ms=None):
    ms = ms or CMD_MS
    return source(f"{cmd}-{start}", f'{{ regex = "^{cmd}_c?c?w[0-9]+-" }}', CMD_HZ, CMD_MV, start, ms, f"{cmd}: {ms} ms at {start} ms, from wherever the wave is")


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

    steps = [("add", 1517, "cw2"), ("remove", 2731, "cw"), ("reverse", 3949, "ccw"), ("add", 5163, "ccw2"),
             ("stop", 6377, "quiet"), ("launch ccw", 6900, "ccw"), ("reverse", 7591, "cw"), ("remove", 8803, "quiet")]
    rows = "\n".join(f"| {t / 1000:.3f} s | {c} | **{after}** |" for c, t, after in steps)
    write("commands", f"""
# Commands from any phase

Three commands, each one input to every detector of that command, given at times that take no account of where the
wave is. Coincidence detectors (one per group and direction) fire only where the command meets a travelling volley,
so the command acts on the wave at whatever place it has reached; a latch then stops the command acting twice.

- **add**: a second wave, launched {ADD_AHEAD} groups ahead of the first, going the same way.
- **remove**: blocks the groups just ahead of a wave, so that wave dies. Given to two waves, it takes away one.
- **reverse**: the wave dies, and one going back starts {REV_BEHIND} groups behind where it was.

| Time | Command | Pattern |
| --- | --- | --- |
| 0.5 s | launch cw | **cw** |
{rows}
Removing one of two waves that an add made is the weak step (see the notes), so here a stop ends the pair.
""", launch("cw", 0, 500), *("\n" + (stop(t) if c == "stop" else launch("ccw", 0, t) if c.startswith("launch")
                                       else command(c, t)) for c, t, _ in steps))


if __name__ == "__main__":
    main()
