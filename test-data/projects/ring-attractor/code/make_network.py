"""Writes the ring-attractor network (network.boo) and its input files.

Eight attractor states around a ring, a quiet state, and inputs that move the network between them:
  python3 code/make_network.py [PROJECT_DIR]
Parameters are the constants below (env overrides: e.g. W_EE=1.4 python3 code/make_network.py /tmp/p).
"""
import math
import os
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..")


def p(name, default):
    return type(default)(os.environ.get(name, default))


N_STATES = p("N_STATES", 8)
STATE_SIZE = p("STATE_SIZE", 20)     # excitatory cells per state
SHIFT_SIZE = p("SHIFT_SIZE", 10)     # shift cells per state and direction
INH_SIZE = p("INH_SIZE", 40)
# Weights are the jump at rest (mV); reversal potentials scale them by the driving force.
W_EE = p("W_EE", 1.05)                # within a state (slow, NMDA-like)
NMDA_MS = p("NMDA_MS", 100.0)
LOCAL_SLOW_MS = p("LOCAL_SLOW_MS", 200.0)  # >0: local→state inhibition through a slow (GABA-B-like) current
SHIFT_SLOW_MS = p("SHIFT_SLOW_MS", 100.0)  # >0: state→shift through a slow current too
W_EI = p("W_EI", 1.0)                # every state cell -> inhibitory pool (random half)
W_IE = p("W_IE", 1.0)                # inhibitory pool -> every state cell
W_II = p("W_II", 1.0)
W_S_SHIFT = p("W_S_SHIFT", 1.3)      # a state -> its shift cells (alone: below threshold)
W_SHIFT_S = p("W_SHIFT_S", 2.0)      # shift cells -> the next state
LOCAL_SIZE = p("LOCAL_SIZE", 6)      # local inhibitory cells per state (switch a state off as it hands over)
W_SHIFT_LOCAL = p("W_SHIFT_LOCAL", 4.0)  # shift cells -> their own state's local inhibitory cells
W_LOCAL_S = p("W_LOCAL_S", 3.0)      # local inhibitory cells -> their state
BG_HZ = p("BG_HZ", 1000.0)           # background onto state and inhibitory cells (not shift cells)
BG_MV = p("BG_MV", 0.6)
CMD_HZ = p("CMD_HZ", 1000.0)         # a rotation command, onto every shift cell of its direction
CMD_MV = p("CMD_MV", 0.9)
SET_HZ = p("SET_HZ", 1000.0)         # a set kick, onto one state
SET_MV = p("SET_MV", 1.5)
OFF_HZ = p("OFF_HZ", 2000.0)         # the off command, onto the inhibitory pool
OFF_MV = p("OFF_MV", 2.0)
OFF_MS = p("OFF_MS", 400)
STEP_MS = p("STEP_MS", 50)           # a step command's length

R_STATE, R_SHIFT = 1000, 1350  # µm


def at(angle, r, z=0):
    return f"[{r * math.cos(angle):.0f}, {r * math.sin(angle):.0f}, {z}]"


def network():
    step = 2 * math.pi / N_STATES
    pops, conns = [], []
    for i in range(N_STATES):
        pops.append(f"    (name=state{i}, type=exc, count={STATE_SIZE}, random=(ball=(center={at(i * step, R_STATE)}, radius=120)), seed={i + 1}),")
    for i in range(N_STATES):
        pops.append(f"    (name=cw{i}, type=shift, count={SHIFT_SIZE}, random=(ball=(center={at((i + 0.5) * step, R_SHIFT, 150)}, radius=70)), seed={i + 21}),")
        pops.append(f"    (name=ccw{i}, type=shift, count={SHIFT_SIZE}, random=(ball=(center={at((i - 0.5) * step, R_SHIFT, -150)}, radius=70)), seed={i + 41}),")
    for i in range(N_STATES):
        pops.append(f"    (name=local{i}, type=inh, count={LOCAL_SIZE}, random=(ball=(center={at(i * step, R_STATE - 300)}, radius=50)), seed={i + 81}),")
    pops.append(f"    (name=inh, type=inh, count={INH_SIZE}, random=(ball=(center=[0, 0, 0], radius=250)), seed=61),")
    for i in range(N_STATES):
        nxt, prv = (i + 1) % N_STATES, (i - 1) % N_STATES
        conns.append(f"    (from=state{i}, to=state{i}, type=recurrent),")
        conns.append(f"    (from=state{i}, to=cw{i}, type=to_shift),")
        conns.append(f"    (from=state{i}, to=ccw{i}, type=to_shift),")
        conns.append(f"    (from=cw{i}, to=state{nxt}, type=shift_on),")
        conns.append(f"    (from=ccw{i}, to=state{prv}, type=shift_on),")
        conns.append(f"    (from=[cw{i}, ccw{i}], to=local{i}, type=shift_off),")
        conns.append(f"    (from=local{i}, to=state{i}, type=local_off),")
    states = ", ".join(f"state{i}" for i in range(N_STATES))
    return f"""// A ring of discrete attractors: {N_STATES} states, each a pool of {STATE_SIZE} excitatory cells that keeps itself firing
// through slow (NMDA-like) recurrent synapses once started, competing through one inhibitory pool so that only one
// state is on at a time. With no state on, the network idles at a low background rate: a quiet state, also stable.
//
// Inputs move it between them (see the input files and docs/notes.md):
// - set-k: a short kick to state k: it wins the competition and the state that was on falls silent.
// - cw / ccw: a rotation command onto every shift cell of a direction. Shift cells cw<k> fire only when state k is on
//   AND the command is on (each alone is below threshold), and drive state k+1 (ccw<k>: k-1). State k reaches its shift
//   cells through a slow current, so only a state that has been on for a while can drive a step: a state that has just
//   turned on can't pass the command straight on (which would send a wave around the ring). The same shift cells
//   excite their own state's local inhibitory cells (local<k>), which switch state k off through a slow (GABA-B-like)
//   current that outlasts state k's own slow recurrent current: so the state moves rather than spreads.
//   A short command moves one step; a held one keeps turning, about one step per 100 ms.
// - off: a kick to the inhibitory pool: every state falls silent (the quiet state).
//
// Written by code/make_network.py (change the parameters there).
//
// Neurons have real potentials (rest -65 mV, threshold -50 mV) and reversal potentials (0 and -75 mV), so inhibition
// grows as a cell depolarizes and can hold a competing state down.
(
defaults=cortical,
neuron_types=[
    // Excitatory state cells.
    (name=exc, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
    // Shift cells: excitatory coincidence detectors (state AND command), fast so they need both at once.
    (name=shift, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        decay_time=10 ms, excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
    // The inhibitory pool (fast-spiking).
    (name=inh, inhibitory=true, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
],
synapse_types=[
    // Within a state: a slow current (NMDA-like, {NMDA_MS:g} ms) that carries activity across the gaps between spikes.
    (name=recurrent, weight={W_EE}, current=(time={NMDA_MS:g} ms)),
    (name=to_inh, weight={W_EI}),
    (name=from_inh, weight={W_IE}),
    (name=inh_inh, weight={W_II}),
    (name=to_shift, weight={W_S_SHIFT}{f", current=(time={SHIFT_SLOW_MS:g} ms)" if SHIFT_SLOW_MS > 0 else ""}),
    (name=shift_on, weight={W_SHIFT_S}),
    (name=shift_off, weight={W_SHIFT_LOCAL}),
    (name=local_off, weight={W_LOCAL_S}{f", current=(time={LOCAL_SLOW_MS:g} ms)" if LOCAL_SLOW_MS > 0 else ""}),
],
populations=[
{chr(10).join(pops)}
],
sets=[
    (name=states, members=[{states}]),
],
connections=[
{chr(10).join(conns)}
    (from=states, to=inh, pattern=random, probability=0.5, type=to_inh),
    (from=inh, to=states, type=from_inh),
    (from=inh, to=inh, pattern=random, probability=0.5, type=inh_inh),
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
    return (source("background-exc", '{ regex = "^state[0-9]+-" }', BG_HZ, BG_MV)
            + "\n" + source("background-inh", '{ prefix = "inh-" }', BG_HZ, BG_MV))


def set_state(k, start, ms=100):
    return source(f"set-{k}", f'{{ prefix = "state{k}-" }}', SET_HZ, SET_MV, start, ms, f"set: state {k}, at {start} ms")


def rotate(direction, start, ms):
    return source(f"{direction}-{start}", f'{{ regex = "^{direction}[0-9]+-" }}', CMD_HZ, CMD_MV, start, ms, f"{direction}: {ms} ms, at {start} ms")


def off(start, ms=None):
    ms = ms or OFF_MS
    return source(f"off-{start}", '{ prefix = "inh-" }', OFF_HZ, OFF_MV, start, ms, f"off: every state silent, at {start} ms")


def write(name, doc, *sources):
    text = "# @doc[start]\n" + "".join(f"# {line}\n" if line else "#\n" for line in doc.strip().split("\n")) + "# @doc[end]\n\n"
    text += background() + "".join("\n" + s for s in sources)
    with open(os.path.join(OUT, f"{name}.inputs.toml"), "w") as f:
        f.write(text)


def main():
    with open(os.path.join(OUT, "network.boo"), "w") as f:
        f.write(network())
    write("set-and-hold", """
# Set and hold

| Time | Input |
| --- | --- |
| 0-1 s | Background only: the quiet state |
| 1 s | **set-0** (100 ms): state 0 turns on and stays on |
| 3 s | **set-3**: the network jumps to state 3; state 0 falls silent |
| 5 s | **set-6** |
| 7 s | **off**: back to the quiet state |
| 8-9 s | Background only |
""", set_state(0, 1000), set_state(3, 3000), set_state(6, 5000), off(7000))
    write("step", f"""
# Step around the ring

State 0 is set at 1 s; then a short **cw** command ({STEP_MS} ms) every second moves it one step clockwise, four times,
then **ccw** steps it back twice. Between commands the state holds.
""", set_state(0, 1000), *[rotate("cw", t, STEP_MS) for t in (2000, 3000, 4000, 5000)], *[rotate("ccw", t, STEP_MS) for t in (6000, 7000)])
    write("turn", """
# Turn while held

State 2 is set at 1 s. A **cw** command held for 1.5 s (2-3.5 s) keeps it turning clockwise, about one step per
100 ms (more than once around the ring); it stops where it is when the command ends. A held **ccw** (5-6 s) turns it
back. The network integrates the command: how far it turns depends on how long the command is held.
""", set_state(2, 1000), rotate("cw", 2000, 1500), rotate("ccw", 5000, 1000))


if __name__ == "__main__":
    main()
