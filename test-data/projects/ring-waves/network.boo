// A ring of 12 groups (20 excitatory cells each) whose stable states are moving spiking patterns.
//
// Every group excites both of its neighbours, so a volley in one group fires the groups on either side, 8 ms
// later. What stops a wave from turning back is the tail it leaves: each spike raises the cell's threshold by
// 60 mV, fading over 25 ms (spike-frequency adaptation), so the group a wave has just left can't fire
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
        threshold_adaptation=(amount=60 mV, time=25 ms)),
    (name=inh, inhibitory=true, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=neighbour, weight=1.5, delay=8 ms),
    (name=recurrent, weight=0.3),
    (name=to_inh, weight=0.5),
    (name=from_inh, weight=0.5),
    (name=block, weight=4.0, current=(time=20 ms)),
],
populations=[
    (name=g0, type=exc, count=20, random=(ball=(center=[1000, 0, 0], radius=100)), seed=1),
    (name=g1, type=exc, count=20, random=(ball=(center=[866, 500, 0], radius=100)), seed=2),
    (name=g2, type=exc, count=20, random=(ball=(center=[500, 866, 0], radius=100)), seed=3),
    (name=g3, type=exc, count=20, random=(ball=(center=[0, 1000, 0], radius=100)), seed=4),
    (name=g4, type=exc, count=20, random=(ball=(center=[-500, 866, 0], radius=100)), seed=5),
    (name=g5, type=exc, count=20, random=(ball=(center=[-866, 500, 0], radius=100)), seed=6),
    (name=g6, type=exc, count=20, random=(ball=(center=[-1000, 0, 0], radius=100)), seed=7),
    (name=g7, type=exc, count=20, random=(ball=(center=[-866, -500, 0], radius=100)), seed=8),
    (name=g8, type=exc, count=20, random=(ball=(center=[-500, -866, 0], radius=100)), seed=9),
    (name=g9, type=exc, count=20, random=(ball=(center=[-0, -1000, 0], radius=100)), seed=10),
    (name=g10, type=exc, count=20, random=(ball=(center=[500, -866, 0], radius=100)), seed=11),
    (name=g11, type=exc, count=20, random=(ball=(center=[866, -500, 0], radius=100)), seed=12),
    (name=local0, type=inh, count=6, random=(ball=(center=[750, 0, 0], radius=40)), seed=101),
    (name=local1, type=inh, count=6, random=(ball=(center=[650, 375, 0], radius=40)), seed=102),
    (name=local2, type=inh, count=6, random=(ball=(center=[375, 650, 0], radius=40)), seed=103),
    (name=local3, type=inh, count=6, random=(ball=(center=[0, 750, 0], radius=40)), seed=104),
    (name=local4, type=inh, count=6, random=(ball=(center=[-375, 650, 0], radius=40)), seed=105),
    (name=local5, type=inh, count=6, random=(ball=(center=[-650, 375, 0], radius=40)), seed=106),
    (name=local6, type=inh, count=6, random=(ball=(center=[-750, 0, 0], radius=40)), seed=107),
    (name=local7, type=inh, count=6, random=(ball=(center=[-650, -375, 0], radius=40)), seed=108),
    (name=local8, type=inh, count=6, random=(ball=(center=[-375, -650, 0], radius=40)), seed=109),
    (name=local9, type=inh, count=6, random=(ball=(center=[-0, -750, 0], radius=40)), seed=110),
    (name=local10, type=inh, count=6, random=(ball=(center=[375, -650, 0], radius=40)), seed=111),
    (name=local11, type=inh, count=6, random=(ball=(center=[650, -375, 0], radius=40)), seed=112),
    (name=inh, type=inh, count=40, random=(ball=(center=[0, 0, 0], radius=250)), seed=201),
],
sets=[
    (name=ring, members=[g0, g1, g2, g3, g4, g5, g6, g7, g8, g9, g10, g11]),
],
connections=[
    (from=g0, to=[g1, g11], type=neighbour),
    (from=g0, to=g0, type=recurrent),
    (from=local0, to=g0, type=block),
    (from=g1, to=[g2, g0], type=neighbour),
    (from=g1, to=g1, type=recurrent),
    (from=local1, to=g1, type=block),
    (from=g2, to=[g3, g1], type=neighbour),
    (from=g2, to=g2, type=recurrent),
    (from=local2, to=g2, type=block),
    (from=g3, to=[g4, g2], type=neighbour),
    (from=g3, to=g3, type=recurrent),
    (from=local3, to=g3, type=block),
    (from=g4, to=[g5, g3], type=neighbour),
    (from=g4, to=g4, type=recurrent),
    (from=local4, to=g4, type=block),
    (from=g5, to=[g6, g4], type=neighbour),
    (from=g5, to=g5, type=recurrent),
    (from=local5, to=g5, type=block),
    (from=g6, to=[g7, g5], type=neighbour),
    (from=g6, to=g6, type=recurrent),
    (from=local6, to=g6, type=block),
    (from=g7, to=[g8, g6], type=neighbour),
    (from=g7, to=g7, type=recurrent),
    (from=local7, to=g7, type=block),
    (from=g8, to=[g9, g7], type=neighbour),
    (from=g8, to=g8, type=recurrent),
    (from=local8, to=g8, type=block),
    (from=g9, to=[g10, g8], type=neighbour),
    (from=g9, to=g9, type=recurrent),
    (from=local9, to=g9, type=block),
    (from=g10, to=[g11, g9], type=neighbour),
    (from=g10, to=g10, type=recurrent),
    (from=local10, to=g10, type=block),
    (from=g11, to=[g0, g10], type=neighbour),
    (from=g11, to=g11, type=recurrent),
    (from=local11, to=g11, type=block),
    (from=ring, to=inh, pattern=random, probability=0.2, type=to_inh),
    (from=inh, to=ring, type=from_inh),
],
)
