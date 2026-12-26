// Engram in a recurrent E-I network, step 1: the balanced baseline, with no learning.
//
// 1,000 excitatory and 250 inhibitory neurons, randomly placed in a 500 µm cube and randomly wired with
// probability 0.1 between every pair of populations. Every neuron gets independent Poisson background input
// (see baseline.inputs.toml). The aim of this step is an asynchronous, irregular state at a few Hz, held in check
// by inhibition, before any learning is added. Measured (30 s, seed 1): exc 4.5 Hz, CV 0.88; inh 5.0 Hz, CV 0.89;
// weak synchrony. See docs/notes.md.
(
neuron_types=[
    // Excitatory (pyramidal-like). Resting at -10 mV so that inhibition can pull the potential below 0
    // (integrators leak toward 0 mV and are floored at the resting potential).
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s),
    // Inhibitory (fast-spiking, basket-like).
    (name=inh, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=1 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s),
],
synapse_types=[
    // E->E is kept weak: at 0.4 mV and above the network falls into network-wide bursts (see docs/notes.md).
    (name=ee, weight=0.2),
    (name=ei, weight=0.5),
    (name=ie, weight=6),
    (name=ii, weight=6),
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
)
