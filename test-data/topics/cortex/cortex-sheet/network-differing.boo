// @doc[start]
// # Sheet near the border, cells that differ
//
// **The excitatory cells' thresholds differ** (SD 3 mV, in eight groups, exc0 the lowest). A few cells then fire a lot and most
// little, as in cortex. Waves arise as in the sheet of equal cells.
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
        refractory_period=2 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-50 mV, reset_potential=-60 mV, resting_potential=-90 mV,
        decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV,
        conduction_speed=0.3 m/s),
],
synapse_types=[
    (name=ee, weight=normal(0.9, 0.45), delay=0.8 ms, limits=(min=0, max=4.5), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms)),
    (name=ei, weight=normal(2, 1), delay=0.8 ms, limits=(min=0, max=10), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms)),
    (name=ie, weight=5, delay=0.8 ms, limits=(min=0, max=30), current=(time=6 ms), release=(facilitation_base=0.07, facilitation_step=0.007, depletion_time=200 ms)),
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
    (from=exc, to=exc, pattern=fan_in, count=59, within=250 um, type=ee),
    (from=exc, to=exc, pattern=fan_in, count=118, within=500 um, type=ee),
    (from=exc, to=inh, pattern=fan_in, count=59, within=250 um, type=ei),
    (from=exc, to=inh, pattern=fan_in, count=118, within=500 um, type=ei),
    (from=inh, to=exc, pattern=fan_in, count=25, within=250 um, type=ie),
    (from=inh, to=exc, pattern=fan_in, count=20, within=500 um, type=ie),
    (from=inh, to=inh, pattern=fan_in, count=25, within=250 um, type=ii),
    (from=inh, to=inh, pattern=fan_in, count=20, within=500 um, type=ii),
],
)
