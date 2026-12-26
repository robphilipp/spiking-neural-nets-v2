// @doc[start]
// # Rebuilt core
//
// The step 1 network on the principled models: cortical defaults, reversal potentials, the triplet rule with
// normalization, and `istdp`. Learning is always on and there is no gate.
// @doc[end]
//
// Phase 4: the core rebuilt on the principled models (see ../engram-ei/docs/notes.md, "Phase 4", and
// docs/reports/model-review.md). The step 1 network (1000 exc, 250 inh, p = 0.1) with:
//
// - defaults=cortical: 20 ms membrane, 2 ms refractory period, and no hidden noise, rise delay or refractoriness kernel;
// - real potentials: neurons rest at the leak reversal (-65 mV), fire at -50 mV and reset to -65 mV (-90 mV is only a
//   floor), and excitatory and inhibitory reversal potentials (0 and -75 mV) scale each input by its driving force;
// - E->E: the triplet rule (Pfister & Gerstner 2006), always on (no gate), with multiplicative normalization of each
//   cell's incoming E->E weights. The limit (10 mV) is a safety bound: a handful of 100,246 E->E synapses reach it
//   (3 after the three-assembly protocol, 11 after 10 minutes of continual learning), against a mean of 3-4 mV within
//   an assembly;
// - I->E: inhibitory STDP toward 5 Hz.
//
// No assembly-specific wiring, no gate neuron, no weight cap as an operating point, no homeostasis as adaptation.
// Use it with the core-*.inputs.toml files (the project's other input files drive a gate neuron it doesn't have).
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
    (name=ee, weight=0.3, learning=triplet, limits=(min=0, max=10), normalization=(mode=multiplicative)),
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
        potentiation_time=16.8 ms, depression_time=33.7 ms, triplet_time=114 ms),
    (name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
],
)
