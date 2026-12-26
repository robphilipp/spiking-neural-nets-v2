// @doc[start]
// # Linked thoughts
//
// A balanced E-I network with 8 excitatory clusters (50 cells each), 200 unclustered
// excitatory cells and 150 inhibitory cells. Within a cluster, connections are dense (0.5) and slow (an NMDA-like
// 50 ms current), so a cluster can take over and hold itself up: an attractor, a "thought". Shared inhibition lets
// only one cluster hold at a time. Each spike raises an excitatory cell's threshold by 0.2 mV, fading over
// 800 ms (spike-frequency adaptation), so a cluster that holds tires and lets go; then the irregular activity of
// the whole network (balanced, chaotic: a single extra spike changes what follows) decides which cluster takes
// over next. Readout cells out<k> fire only while cluster k holds: their spikes trace the sequence of thoughts.
// A cue (extra input to one cluster for 50 ms) makes the network jump to that cluster.
// Linked: each cluster also excites one other (0.5 of pairs, 0.02 mV), so after cluster k the next thought
// is likelier to be LINKS[k]: 0 -> 3 -> 6 -> 1 -> 4 -> 7 -> 2 -> 5 -> ... (a train of thought).
// @doc[end]
//
// Written by code/make_network.py (change the parameters there).
(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s,
        threshold_adaptation=(amount=0.2 mV, time=800 ms)),
    (name=inh, inhibitory=true, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
    // Readouts: no background, so they fire only when their cluster's whole population is firing fast.
    (name=readout, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        decay_time=10 ms, excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=within, weight=2.0, current=(time=50 ms)),
    (name=ee, weight=0.3),
    (name=link, weight=0.02, current=(time=50 ms)),
    (name=ei, weight=0.6),
    (name=ie, weight=1.5),
    (name=ii, weight=1.5),
    (name=readout, weight=0.5),
],
populations=[
    (name=c0, type=exc, count=50, random=(ball=(center=[900, 0, 0], radius=150)), seed=1),
    (name=c1, type=exc, count=50, random=(ball=(center=[636, 636, 0], radius=150)), seed=2),
    (name=c2, type=exc, count=50, random=(ball=(center=[0, 900, 0], radius=150)), seed=3),
    (name=c3, type=exc, count=50, random=(ball=(center=[-636, 636, 0], radius=150)), seed=4),
    (name=c4, type=exc, count=50, random=(ball=(center=[-900, 0, 0], radius=150)), seed=5),
    (name=c5, type=exc, count=50, random=(ball=(center=[-636, -636, 0], radius=150)), seed=6),
    (name=c6, type=exc, count=50, random=(ball=(center=[-0, -900, 0], radius=150)), seed=7),
    (name=c7, type=exc, count=50, random=(ball=(center=[636, -636, 0], radius=150)), seed=8),
    (name=rest, type=exc, count=200, random=(ball=(center=[0, 0, 0], radius=350)), seed=21),
    (name=inh, type=inh, count=150, random=(ball=(center=[0, 0, 0], radius=300)), seed=22),
    (name=out0, type=readout, count=5, random=(ball=(center=[1350, 0, 200], radius=40)), seed=31),
    (name=out1, type=readout, count=5, random=(ball=(center=[955, 955, 200], radius=40)), seed=32),
    (name=out2, type=readout, count=5, random=(ball=(center=[0, 1350, 200], radius=40)), seed=33),
    (name=out3, type=readout, count=5, random=(ball=(center=[-955, 955, 200], radius=40)), seed=34),
    (name=out4, type=readout, count=5, random=(ball=(center=[-1350, 0, 200], radius=40)), seed=35),
    (name=out5, type=readout, count=5, random=(ball=(center=[-955, -955, 200], radius=40)), seed=36),
    (name=out6, type=readout, count=5, random=(ball=(center=[-0, -1350, 200], radius=40)), seed=37),
    (name=out7, type=readout, count=5, random=(ball=(center=[955, -955, 200], radius=40)), seed=38),
],
sets=[
    (name=excitatory, members=[c0, c1, c2, c3, c4, c5, c6, c7, rest]),
],
connections=[
    (from=c0, to=c0, pattern=random, probability=0.5, type=within),
    (from=c0, to=[c1, c2, c3, c4, c5, c6, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c0, to=c3, pattern=random, probability=0.5, type=link),
    (from=c0, to=out0, type=readout),
    (from=c1, to=c1, pattern=random, probability=0.5, type=within),
    (from=c1, to=[c0, c2, c3, c4, c5, c6, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c1, to=c4, pattern=random, probability=0.5, type=link),
    (from=c1, to=out1, type=readout),
    (from=c2, to=c2, pattern=random, probability=0.5, type=within),
    (from=c2, to=[c0, c1, c3, c4, c5, c6, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c2, to=c5, pattern=random, probability=0.5, type=link),
    (from=c2, to=out2, type=readout),
    (from=c3, to=c3, pattern=random, probability=0.5, type=within),
    (from=c3, to=[c0, c1, c2, c4, c5, c6, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c3, to=c6, pattern=random, probability=0.5, type=link),
    (from=c3, to=out3, type=readout),
    (from=c4, to=c4, pattern=random, probability=0.5, type=within),
    (from=c4, to=[c0, c1, c2, c3, c5, c6, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c4, to=c7, pattern=random, probability=0.5, type=link),
    (from=c4, to=out4, type=readout),
    (from=c5, to=c5, pattern=random, probability=0.5, type=within),
    (from=c5, to=[c0, c1, c2, c3, c4, c6, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c5, to=c0, pattern=random, probability=0.5, type=link),
    (from=c5, to=out5, type=readout),
    (from=c6, to=c6, pattern=random, probability=0.5, type=within),
    (from=c6, to=[c0, c1, c2, c3, c4, c5, c7, rest], pattern=random, probability=0.1, type=ee),
    (from=c6, to=c1, pattern=random, probability=0.5, type=link),
    (from=c6, to=out6, type=readout),
    (from=c7, to=c7, pattern=random, probability=0.5, type=within),
    (from=c7, to=[c0, c1, c2, c3, c4, c5, c6, rest], pattern=random, probability=0.1, type=ee),
    (from=c7, to=c2, pattern=random, probability=0.5, type=link),
    (from=c7, to=out7, type=readout),
    (from=rest, to=excitatory, pattern=random, probability=0.1, type=ee),
    (from=excitatory, to=inh, pattern=random, probability=0.3, type=ei),
    (from=inh, to=excitatory, pattern=random, probability=0.4, type=ie),
    (from=inh, to=inh, pattern=random, probability=0.3, type=ii),
],
)
