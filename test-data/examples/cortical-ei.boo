// A balanced E-I network written with the principled models (see docs/reports/model-review.md): cortical
// defaults, real membrane potentials, conductance-like synapses, and plasticity that needs no hand-set caps.
//
// - defaults=cortical: 20 ms membrane, 2 ms refractory period, and no hidden noise, rise delay or
//   refractoriness kernel.
// - Neurons rest at the leak reversal (-65 mV), fire at -50 mV and reset to -65 mV; -90 mV is only a safety floor.
// - Excitatory and inhibitory reversal potentials (0 and -75 mV) scale each input by its driving force. Weights are
//   still the jump at rest, in mV.
// - E->E learns with the triplet rule and sliding depression toward 5 Hz, normalized multiplicatively; I->E learns
//   with inhibitory STDP toward 5 Hz. The limits are wide safety bounds, not operating points.
//
// Run it with Poisson background, e.g.
//   spikes run cortical-ei.boo --for 10s --poisson exc-:1000:2 --poisson inh-:1000:2
(
defaults=cortical,
neuron_types=[
    (name=exc, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV, resting_potential=-90 mV,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
    (name=inh, inhibitory=true, leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-65 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms,
        excitatory_reversal=0 mV, inhibitory_reversal=-75 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=ee, weight=0.3, learning=triplet, limits=(min=0, max=3), normalization=(mode=multiplicative)),
    (name=ei, weight=0.75),
    (name=ie, weight=3, learning=istdp, limits=(min=0, max=30)),
    (name=ii, weight=3),
],
populations=[
    (name=exc, type=exc, count=1000, random=(box=(corner=[0, 0, 0], size=[500, 500, 500]))),
    (name=inh, type=inh, count=250, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=2),
],
connections=[
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
    (from=inh, to=inh, pattern=random, probability=0.1, type=ii),
],
learning_rules=[
    // Pfister & Gerstner's minimal visual-cortex fit, scaled for weights of about 0.3 mV, with sliding depression.
    (name=triplet, rule=stdp_triplet, potentiation=0, triplet_potentiation=0.002, depression=0.002,
        potentiation_time=16.8 ms, depression_time=33.7 ms, triplet_time=114 ms,
        homeostatic_rate=5 Hz, homeostatic_window=2 s),
    (name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
],
)
