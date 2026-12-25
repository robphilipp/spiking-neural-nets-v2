// @doc[start]
// # Sheet whose groups take turns
//
// **Two groups learn, and then take turns without being activated.** Use `turns`: the lessons end after 36 s, and from then on the groups
// hold for about 0.7 s each and hand over to each other. Excitation has a large slow part (NMDA receptors, 40 times the charge of the
// fast part, gated by voltage), excitatory cells adapt, and excitation learns by spike timing. Inhibition learns and excitation is
// scaled as in `network-timing`, but ten times slower.
//
// 4000 excitatory and 1000 inhibitory cells at random places in a sheet of 2 x 2 x 0.1 mm. Each cell listens to about 180
// excitatory and 45 inhibitory cells within 0.5 mm, more of them nearby. Half of all transmissions fail. A cell needs input
// from outside to fire: use `outside`, `kick`, `pattern`, `groups` or `turns`.
// @doc[end]
//
// Written by code/networks.py.
(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV, decay_time=20 ms,
        refractory_period=2 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s,
        adaptation=(amount=40 mV, time=300 ms)),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV,
        decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV,
        conduction_speed=0.3 m/s),
],
synapse_types=[
    (name=ee0, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=12.41 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee1, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=6.496 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee2, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=4.362 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee3, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=3.131 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee4, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=2.286 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee5, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=1.641 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee6, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=1.102 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ee7, weight=normal(0.189076, 0.0945378), delay=0.8 ms, limits=(min=0, max=1.89076), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), scaling=(target_rate=0.5769 Hz, time=200 s), current=(time=100 ms, magnesium=1, ratio=40), learning=triplet),
    (name=ei, weight=normal(2, 1), delay=0.8 ms, limits=(min=0, max=10), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms)),
    (name=ie0, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp0),
    (name=ie1, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp1),
    (name=ie2, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp2),
    (name=ie3, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp3),
    (name=ie4, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp4),
    (name=ie5, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp5),
    (name=ie6, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp6),
    (name=ie7, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms), learning=istdp7),
    (name=ii, weight=2.5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms)),
],
populations=[
    (name=exc0, type=exc, count=500, threshold=-54.60 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc1, type=exc, count=500, threshold=-52.66 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc2, type=exc, count=500, threshold=-51.47 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc3, type=exc, count=500, threshold=-50.47 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc4, type=exc, count=500, threshold=-49.53 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc5, type=exc, count=500, threshold=-48.53 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc6, type=exc, count=500, threshold=-47.34 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=exc7, type=exc, count=500, threshold=-45.40 mV, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100]))),
    (name=inh, type=inh, count=1000, random=(box=(corner=[0, 0, 0], size=[2000, 2000, 100])), seed=2),
],
sets=[
    (name=exc, members=[exc0, exc1, exc2, exc3, exc4, exc5, exc6, exc7]),
],
connections=[
    (from=exc, to=exc0, pattern=fan_in, count=59, within=250 um, type=ee0),
    (from=exc, to=exc0, pattern=fan_in, count=118, within=500 um, type=ee0),
    (from=exc, to=exc1, pattern=fan_in, count=59, within=250 um, type=ee1),
    (from=exc, to=exc1, pattern=fan_in, count=118, within=500 um, type=ee1),
    (from=exc, to=exc2, pattern=fan_in, count=59, within=250 um, type=ee2),
    (from=exc, to=exc2, pattern=fan_in, count=118, within=500 um, type=ee2),
    (from=exc, to=exc3, pattern=fan_in, count=59, within=250 um, type=ee3),
    (from=exc, to=exc3, pattern=fan_in, count=118, within=500 um, type=ee3),
    (from=exc, to=exc4, pattern=fan_in, count=59, within=250 um, type=ee4),
    (from=exc, to=exc4, pattern=fan_in, count=118, within=500 um, type=ee4),
    (from=exc, to=exc5, pattern=fan_in, count=59, within=250 um, type=ee5),
    (from=exc, to=exc5, pattern=fan_in, count=118, within=500 um, type=ee5),
    (from=exc, to=exc6, pattern=fan_in, count=59, within=250 um, type=ee6),
    (from=exc, to=exc6, pattern=fan_in, count=118, within=500 um, type=ee6),
    (from=exc, to=exc7, pattern=fan_in, count=59, within=250 um, type=ee7),
    (from=exc, to=exc7, pattern=fan_in, count=118, within=500 um, type=ee7),
    (from=exc, to=inh, pattern=fan_in, count=59, within=250 um, type=ei),
    (from=exc, to=inh, pattern=fan_in, count=118, within=500 um, type=ei),
    (from=inh, to=exc0, pattern=fan_in, count=25, within=250 um, type=ie0),
    (from=inh, to=exc0, pattern=fan_in, count=20, within=500 um, type=ie0),
    (from=inh, to=exc1, pattern=fan_in, count=25, within=250 um, type=ie1),
    (from=inh, to=exc1, pattern=fan_in, count=20, within=500 um, type=ie1),
    (from=inh, to=exc2, pattern=fan_in, count=25, within=250 um, type=ie2),
    (from=inh, to=exc2, pattern=fan_in, count=20, within=500 um, type=ie2),
    (from=inh, to=exc3, pattern=fan_in, count=25, within=250 um, type=ie3),
    (from=inh, to=exc3, pattern=fan_in, count=20, within=500 um, type=ie3),
    (from=inh, to=exc4, pattern=fan_in, count=25, within=250 um, type=ie4),
    (from=inh, to=exc4, pattern=fan_in, count=20, within=500 um, type=ie4),
    (from=inh, to=exc5, pattern=fan_in, count=25, within=250 um, type=ie5),
    (from=inh, to=exc5, pattern=fan_in, count=20, within=500 um, type=ie5),
    (from=inh, to=exc6, pattern=fan_in, count=25, within=250 um, type=ie6),
    (from=inh, to=exc6, pattern=fan_in, count=20, within=500 um, type=ie6),
    (from=inh, to=exc7, pattern=fan_in, count=25, within=250 um, type=ie7),
    (from=inh, to=exc7, pattern=fan_in, count=20, within=500 um, type=ie7),
    (from=inh, to=inh, pattern=fan_in, count=25, within=250 um, type=ii),
    (from=inh, to=inh, pattern=fan_in, count=20, within=500 um, type=ii),
],
learning_rules=[
    (name=istdp0, rule=istdp, rate=0.01, time=20 ms, target_rate=12.41 Hz),
    (name=istdp1, rule=istdp, rate=0.01, time=20 ms, target_rate=6.496 Hz),
    (name=istdp2, rule=istdp, rate=0.01, time=20 ms, target_rate=4.362 Hz),
    (name=istdp3, rule=istdp, rate=0.01, time=20 ms, target_rate=3.131 Hz),
    (name=istdp4, rule=istdp, rate=0.01, time=20 ms, target_rate=2.286 Hz),
    (name=istdp5, rule=istdp, rate=0.01, time=20 ms, target_rate=1.641 Hz),
    (name=istdp6, rule=istdp, rate=0.01, time=20 ms, target_rate=1.102 Hz),
    (name=istdp7, rule=istdp, rate=0.01, time=20 ms, target_rate=0.5769 Hz),
    (name=triplet, rule=stdp_triplet, potentiation=0, triplet_potentiation=0.00384454, depression=0.00420168,
        potentiation_time=16.8 ms, depression_time=33.7 ms, triplet_time=114 ms),
],
)
