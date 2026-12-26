// A ring of discrete attractors: 8 states, each a pool of 20 excitatory cells that keeps itself firing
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
    // Within a state: a slow current (NMDA-like, 100 ms) that carries activity across the gaps between spikes.
    (name=recurrent, weight=1.05, current=(time=100 ms)),
    (name=to_inh, weight=1.0),
    (name=from_inh, weight=1.0),
    (name=inh_inh, weight=1.0),
    (name=to_shift, weight=1.3, current=(time=100 ms)),
    (name=shift_on, weight=2.0),
    (name=shift_off, weight=4.0),
    (name=local_off, weight=3.0, current=(time=200 ms)),
],
populations=[
    (name=state0, type=exc, count=20, random=(ball=(center=[1000, 0, 0], radius=120)), seed=1),
    (name=state1, type=exc, count=20, random=(ball=(center=[707, 707, 0], radius=120)), seed=2),
    (name=state2, type=exc, count=20, random=(ball=(center=[0, 1000, 0], radius=120)), seed=3),
    (name=state3, type=exc, count=20, random=(ball=(center=[-707, 707, 0], radius=120)), seed=4),
    (name=state4, type=exc, count=20, random=(ball=(center=[-1000, 0, 0], radius=120)), seed=5),
    (name=state5, type=exc, count=20, random=(ball=(center=[-707, -707, 0], radius=120)), seed=6),
    (name=state6, type=exc, count=20, random=(ball=(center=[-0, -1000, 0], radius=120)), seed=7),
    (name=state7, type=exc, count=20, random=(ball=(center=[707, -707, 0], radius=120)), seed=8),
    (name=cw0, type=shift, count=10, random=(ball=(center=[1247, 517, 150], radius=70)), seed=21),
    (name=ccw0, type=shift, count=10, random=(ball=(center=[1247, -517, -150], radius=70)), seed=41),
    (name=cw1, type=shift, count=10, random=(ball=(center=[517, 1247, 150], radius=70)), seed=22),
    (name=ccw1, type=shift, count=10, random=(ball=(center=[1247, 517, -150], radius=70)), seed=42),
    (name=cw2, type=shift, count=10, random=(ball=(center=[-517, 1247, 150], radius=70)), seed=23),
    (name=ccw2, type=shift, count=10, random=(ball=(center=[517, 1247, -150], radius=70)), seed=43),
    (name=cw3, type=shift, count=10, random=(ball=(center=[-1247, 517, 150], radius=70)), seed=24),
    (name=ccw3, type=shift, count=10, random=(ball=(center=[-517, 1247, -150], radius=70)), seed=44),
    (name=cw4, type=shift, count=10, random=(ball=(center=[-1247, -517, 150], radius=70)), seed=25),
    (name=ccw4, type=shift, count=10, random=(ball=(center=[-1247, 517, -150], radius=70)), seed=45),
    (name=cw5, type=shift, count=10, random=(ball=(center=[-517, -1247, 150], radius=70)), seed=26),
    (name=ccw5, type=shift, count=10, random=(ball=(center=[-1247, -517, -150], radius=70)), seed=46),
    (name=cw6, type=shift, count=10, random=(ball=(center=[517, -1247, 150], radius=70)), seed=27),
    (name=ccw6, type=shift, count=10, random=(ball=(center=[-517, -1247, -150], radius=70)), seed=47),
    (name=cw7, type=shift, count=10, random=(ball=(center=[1247, -517, 150], radius=70)), seed=28),
    (name=ccw7, type=shift, count=10, random=(ball=(center=[517, -1247, -150], radius=70)), seed=48),
    (name=local0, type=inh, count=6, random=(ball=(center=[700, 0, 0], radius=50)), seed=81),
    (name=local1, type=inh, count=6, random=(ball=(center=[495, 495, 0], radius=50)), seed=82),
    (name=local2, type=inh, count=6, random=(ball=(center=[0, 700, 0], radius=50)), seed=83),
    (name=local3, type=inh, count=6, random=(ball=(center=[-495, 495, 0], radius=50)), seed=84),
    (name=local4, type=inh, count=6, random=(ball=(center=[-700, 0, 0], radius=50)), seed=85),
    (name=local5, type=inh, count=6, random=(ball=(center=[-495, -495, 0], radius=50)), seed=86),
    (name=local6, type=inh, count=6, random=(ball=(center=[-0, -700, 0], radius=50)), seed=87),
    (name=local7, type=inh, count=6, random=(ball=(center=[495, -495, 0], radius=50)), seed=88),
    (name=inh, type=inh, count=40, random=(ball=(center=[0, 0, 0], radius=250)), seed=61),
],
sets=[
    (name=states, members=[state0, state1, state2, state3, state4, state5, state6, state7]),
],
connections=[
    (from=state0, to=state0, type=recurrent),
    (from=state0, to=cw0, type=to_shift),
    (from=state0, to=ccw0, type=to_shift),
    (from=cw0, to=state1, type=shift_on),
    (from=ccw0, to=state7, type=shift_on),
    (from=[cw0, ccw0], to=local0, type=shift_off),
    (from=local0, to=state0, type=local_off),
    (from=state1, to=state1, type=recurrent),
    (from=state1, to=cw1, type=to_shift),
    (from=state1, to=ccw1, type=to_shift),
    (from=cw1, to=state2, type=shift_on),
    (from=ccw1, to=state0, type=shift_on),
    (from=[cw1, ccw1], to=local1, type=shift_off),
    (from=local1, to=state1, type=local_off),
    (from=state2, to=state2, type=recurrent),
    (from=state2, to=cw2, type=to_shift),
    (from=state2, to=ccw2, type=to_shift),
    (from=cw2, to=state3, type=shift_on),
    (from=ccw2, to=state1, type=shift_on),
    (from=[cw2, ccw2], to=local2, type=shift_off),
    (from=local2, to=state2, type=local_off),
    (from=state3, to=state3, type=recurrent),
    (from=state3, to=cw3, type=to_shift),
    (from=state3, to=ccw3, type=to_shift),
    (from=cw3, to=state4, type=shift_on),
    (from=ccw3, to=state2, type=shift_on),
    (from=[cw3, ccw3], to=local3, type=shift_off),
    (from=local3, to=state3, type=local_off),
    (from=state4, to=state4, type=recurrent),
    (from=state4, to=cw4, type=to_shift),
    (from=state4, to=ccw4, type=to_shift),
    (from=cw4, to=state5, type=shift_on),
    (from=ccw4, to=state3, type=shift_on),
    (from=[cw4, ccw4], to=local4, type=shift_off),
    (from=local4, to=state4, type=local_off),
    (from=state5, to=state5, type=recurrent),
    (from=state5, to=cw5, type=to_shift),
    (from=state5, to=ccw5, type=to_shift),
    (from=cw5, to=state6, type=shift_on),
    (from=ccw5, to=state4, type=shift_on),
    (from=[cw5, ccw5], to=local5, type=shift_off),
    (from=local5, to=state5, type=local_off),
    (from=state6, to=state6, type=recurrent),
    (from=state6, to=cw6, type=to_shift),
    (from=state6, to=ccw6, type=to_shift),
    (from=cw6, to=state7, type=shift_on),
    (from=ccw6, to=state5, type=shift_on),
    (from=[cw6, ccw6], to=local6, type=shift_off),
    (from=local6, to=state6, type=local_off),
    (from=state7, to=state7, type=recurrent),
    (from=state7, to=cw7, type=to_shift),
    (from=state7, to=ccw7, type=to_shift),
    (from=cw7, to=state0, type=shift_on),
    (from=ccw7, to=state6, type=shift_on),
    (from=[cw7, ccw7], to=local7, type=shift_off),
    (from=local7, to=state7, type=local_off),
    (from=states, to=inh, pattern=random, probability=0.5, type=to_inh),
    (from=inh, to=states, type=from_inh),
    (from=inh, to=inh, pattern=random, probability=0.5, type=inh_inh),
],
)
