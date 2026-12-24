// Engram in a recurrent E-I network, step 9 variant (sequences, slow current, layers gated apart): step9-combo.boo
// with the two E->E layers gated apart as in step9-split.boo: 'consolidate' freezes only the assembly layers
// (rules=stdp_ee, which covers ee and ee_dense), and 'seqfreeze', released by the seqgate neuron, freezes only the
// sequence layer. Train with seq-replay regenerated with SEQ_SPLIT=1, so the assembly layers learn only in encoding
// and the sequence layer only in training: with elements back to back, neighbouring assemblies fire together, and in
// step9-combo.boo the assembly layer bound them. See ../engram-ei/docs/notes.md, step 9c.
//
// The rest is step9-combo.boo:
// Engram in a recurrent E-I network, step 9 variant (sequences, the realistic pieces together): step9-slow.boo (the
// sequence layer carried by a 100 ms slow current, short delays only) plus the two things that helped in step 9b:
// denser assemblies, with extra connections within each assembly capped at 0.3 mV (step9-dense.boo), and more
// inhibition, with a second fixed set of I->E synapses (step9-inh.boo). Train with seq-replay (elements back to
// back), as step9-slow.boo. See ../engram-ei/docs/notes.md, step 9c.
//
// The rest is step9-slow.boo:
// Engram in a recurrent E-I network, step 9 variant (sequences, replay through a slow current): step9-replay.boo with
// the sequence layer carried by a slow excitatory current, like NMDA receptors: each spike on ee_seq adds its weight
// as charge that flows in over 100 ms (`current=(time=100 ms)`) instead of a jump, so a cell it reaches rises over
// about 40 ms and stays up for 100 ms or more. Short (conduction) delays only. The cap is 1.5 mV, as in
// step9-clock.boo (the same charge as a 1.5 mV jump, spread out). Not voltage-gated: the gate is taken when the
// signal arrives, which would block the priming of a resting cell. Train with seq-replay (elements back to back).
// Tested with pulses, as step9-replay.boo, and with the cue alone (make_seq_tests.py with SEQ_PULSES=0): does B, then
// C, follow a cue to A by tens of milliseconds, as in compressed (theta or sharp-wave) replay? See ../engram-ei/docs/notes.md,
// step 9b.
//
// The rest is step9-replay.boo:
// Engram in a recurrent E-I network, step 9 variant (sequences, replay): step9-seq.boo plus adaptation on the exc
// cells. A burst lowers a cell's excitability (homeostasis with a 20 ms rate window, capped at 0 mV, so it only ever
// lowers it: about -0.5 mV per spike), and the offset relaxes back over 150 ms (intrinsic_plasticity's decay_time;
// its amplitude is 0, so it adds no LTP-IE). Run it with seq-replay: after a cue to A, A is held back on the next
// pulses while the sequence links prime B, so the pulses should ignite B, then C. See ../engram-ei/docs/notes.md, step 9.
//
// The rest is step9-seq.boo, from network.boo:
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
modulators=[(name=consolidate, clearance_time=30 ms, latency=1 ms), (name=seqfreeze, clearance_time=30 ms, latency=1 ms)],
neuron_types=[
    // Excitatory (pyramidal-like). Resting at -10 mV so that inhibition can pull the potential below 0
    // (integrators leak toward 0 mV and are floored at the resting potential).
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s,
        // Adaptation: a burst lowers excitability, which recovers over 150 ms.
        homeostasis=(target_rate=5 Hz, strength=0.5, window=20 ms, min_shift=-5 mV, max_shift=0 mV),
        intrinsic_plasticity=(decay_time=150 ms),
        // STDP on this neuron's incoming synapses is scaled by max(0, 1 - c): off while the gate is firing.
        receptors=[(modulator=consolidate, plasticity_gain=-1, rules=stdp_ee),
            (modulator=seqfreeze, plasticity_gain=-1, rules=stdp_seq)]),
    // Inhibitory (fast-spiking, basket-like).
    (name=inh, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=1 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s),
    // The learning gate: each spike releases "consolidate".
    (name=gate, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s,
        releases=(modulator=consolidate, amount=1)),
    // The sequence layer's gate: each spike releases "seqfreeze".
    (name=seqgate, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s,
        releases=(modulator=seqfreeze, amount=1)),
],
synapse_types=[
    // E->E starts weak: if the average rises to 0.4 mV or more, the network falls into network-wide bursts.
    // The cap keeps a learned assembly well below the point where it latches on (about 3 mV), and keeps an encoded
    // assembly's idle rate low enough not to bind to the next one (1.8 mV; see ../engram-ei/docs/notes.md, steps 4 and 5).
    (name=ee, weight=0.2, learning=stdp_ee, limits=(min=0, max=1.8)),
    // Sequence layer: starts at 0; learns order, not co-activity (see stdp_seq). Gated like ee.
    (name=ee_seq, weight=0, learning=stdp_seq, limits=(min=0, max=1.5), current=(time=100 ms)),
    (name=ei, weight=0.5),
    // Inhibitory plasticity toward the 5 Hz target (istdp below).
    (name=ie, weight=6, learning=istdp, limits=(min=0, max=30)),
    (name=ii, weight=6),
    // Denser assemblies (step9-dense.boo): extra connections within each one, learning as ee, capped low.
    (name=ee_dense, weight=0.05, learning=stdp_ee, limits=(min=0, max=0.3)),
    // More inhibition (step9-inh.boo): a second, fixed set of I->E synapses.
    (name=ie_more, weight=1.5),
],
populations=[
    (name=exc, type=exc, count=1000, random=(box=(corner=[0, 0, 0], size=[500, 500, 500]))),
    (name=inh, type=inh, count=250, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=2),
],
neurons=[(name=gate, type=gate, position=[250, 250, 600]), (name=seqgate, type=seqgate, position=[250, 250, 650])],
// The assemblies, for the denser connections.
sets=[(name=A, members=exc-{0:79:1}), (name=B, members=exc-{80:159:1}), (name=C, members=exc-{160:239:1})],
connections=[
    (from=A, to=A, pattern=random, probability=0.2, type=ee_dense),
    (from=B, to=B, pattern=random, probability=0.2, type=ee_dense),
    (from=C, to=C, pattern=random, probability=0.2, type=ee_dense),
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee_seq),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie_more),
    (from=inh, to=inh, pattern=random, probability=0.1, type=ii),
],
learning_rules=[
    // Sequence learning: depression outweighs potentiation (both over 20 ms), so firing that isn't ordered weakens
    // the layer and only "pre just before post" (A's last spikes, then B's first) builds it up.
    (name=stdp_seq, rule=stdp_hard, potentiation=0.05, potentiation_time=20 ms, depression=0.075, depression_time=20 ms),
    // Inhibitory STDP: holds each exc cell near 5 Hz by adjusting the inhibition it receives. Not gated (the receptor names only the E→E rules).
    (name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
    (name=stdp_ee, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
