// Engram in a recurrent E-I network, step 8 variant (working memory, by coincidence): network.boo plus a second,
// fast E->E layer (same random pattern and probability, its own synapses). Fast synapses start at 0, grow with
// pre-post coincidence (stdp_hard, 0.1 / 0.025 over 20 ms, so quadratic in rate and specific to the pair), are capped
// at 0.2 mV and fade back to 0 with a 2 s time constant. Run it with wm-hold regenerated with WM_LEARN_TRIALS=1, so the
// gate is quiet (learning on) through the trials. Caps of 0.3 mV and above run away (the whole network at 20-120 Hz).
// At 0.2 mV activity persists but A and B bind: both hold at about 50 Hz whatever the cue. See ../engram-ei/docs/notes.md, step 8.
//
// The rest is network.boo:
// Engram in a recurrent E-I network (steps 2-5: learning assemblies and recalling them from partial cues).
//
// 1,000 excitatory and 250 inhibitory neurons, randomly placed in a 500 µm cube and randomly wired with
// probability 0.1 between every pair of populations, with independent Poisson background input. Without learning it
// fires asynchronously and irregularly at about 4.5 Hz (step 1; that network is kept in ../engram-ei/variants/step1-baseline.boo).
//
// E->E synapses learn with stdp_hard. The depression window (40 ms) is twice the potentiation window (20 ms), so a
// synapse strengthens only when its target fires fast (above about 12 Hz) and weakens slowly otherwise. Learning is
// gated: the "gate" neuron releases "consolidate", which switches STDP off on the exc cells, and the input files make
// it fire whenever no stimulus is being encoded.
//
// I->E synapses learn with inhibitory STDP (istdp, Vogels et al. 2011) toward a 5 Hz target, all the time (it
// ignores the gate). It holds an assembly that has been encoded near the background rate while the next one is
// encoded, so the two don't bind (step 5). See ../engram-ei/docs/notes.md.
(
// Switches learning off while present (exc receptors below). Clears in about 30 ms once the gate stops firing.
modulators=[(name=consolidate, clearance_time=30 ms, latency=1 ms)],
neuron_types=[
    // Excitatory (pyramidal-like). Resting at -10 mV so that inhibition can pull the potential below 0
    // (integrators leak toward 0 mV and are floored at the resting potential).
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s,
        // STDP on this neuron's incoming synapses is scaled by max(0, 1 - c): off while the gate is firing.
        receptors=[(modulator=consolidate, plasticity_gain=-1, rules=[stdp_fast, stdp_ee])]),
    // Inhibitory (fast-spiking, basket-like).
    (name=inh, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=1 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s),
    // The learning gate: each spike releases "consolidate".
    (name=gate, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s,
        releases=(modulator=consolidate, amount=1)),
],
synapse_types=[
    // E->E starts weak: if the average rises to 0.4 mV or more, the network falls into network-wide bursts.
    // The cap keeps a learned assembly well below the point where it latches on (about 3 mV), and keeps an encoded
    // assembly's idle rate low enough not to bind to the next one (1.8 mV; see ../engram-ei/docs/notes.md, steps 4 and 5).
    (name=ee, weight=0.2, learning=stdp_ee, limits=(min=0, max=1.8)),
    // Fast Hebbian layer (step 8b'): starts at 0, grows when its cells fire together, fades back over seconds.
    (name=ee_fast, weight=0, learning=stdp_fast, limits=(min=0, max=0.2), decay=(time=2 s)),
    (name=ei, weight=0.5),
    // Inhibitory plasticity toward the 5 Hz target (istdp below).
    (name=ie, weight=6, learning=istdp, limits=(min=0, max=30)),
    (name=ii, weight=6),
],
populations=[
    (name=exc, type=exc, count=1000, random=(box=(corner=[0, 0, 0], size=[500, 500, 500]))),
    (name=inh, type=inh, count=250, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=2),
],
neurons=[(name=gate, type=gate, position=[250, 250, 600])],
connections=[
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee_fast),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
    (from=inh, to=inh, pattern=random, probability=0.1, type=ii),
],
learning_rules=[
    // Inhibitory STDP: holds each exc cell near 5 Hz by adjusting the inhibition it receives. Not gated (the receptor names only the E→E rules).
    (name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
    (name=stdp_fast, rule=stdp_hard, potentiation=0.1, potentiation_time=20 ms, depression=0.025, depression_time=20 ms),
    (name=stdp_ee, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
