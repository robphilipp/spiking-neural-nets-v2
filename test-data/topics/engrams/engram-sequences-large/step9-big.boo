// @doc[start]
// # 120-cell assemblies
//
// `step9-byname` with 120 cells per assembly instead of 80. A partial cue reaches each uncued cell through more
// partners, so it completes the assembly: the uncued half fires 28 Hz more after a half cue.
// @doc[end]
//
// Engram in a recurrent E-I network, step 9e (completion through larger assemblies): step9-byname.boo with 120 cells
// per assembly instead of 80 (A = exc 0-119, B = 120-239, C = 240-359), the same caps and connection densities. A cue
// to half of an assembly then reaches each uncued cell through about 1.5 times as many partners, without stronger
// synapses. Train and test with the clocked inputs regenerated with SEQ_SIZE=120. See ../engram-ei/docs/notes.md, step 9e.
//
// The rest is step9-byname.boo:
// Engram in a recurrent E-I network, step 9d (completion): step9-clock-combo.boo wired by name (wiring=by_name), so
// neurons and connections can be added at test time and the trained weights still load (../engram-sequences/step9-disinh.boo).
// Train and test as step9-clock-combo.boo. See ../engram-ei/docs/notes.md, step 9d.
//
// The rest is step9-clock-combo.boo:
// Engram in a recurrent E-I network, step 9 variant (sequences, clocked, with denser assemblies and more inhibition):
// step9-clock.boo plus the extra connections within each assembly capped at 0.3 mV (step9-dense.boo) and a second
// fixed set of I->E synapses (step9-inh.boo), to see whether the two add up. The reference for step9-combo.boo, which
// replaces the clock's 100 ms delay with a slow current. Train with the clocked protocol as step9-clock.boo. See
// ../engram-ei/docs/notes.md, step 9c.
//
// The rest is step9-clock.boo:
// Engram in a recurrent E-I network, step 9 variant (sequences, clocked replay): step9-replay.boo with a 100 ms
// synaptic delay on the sequence layer (and a 1.5 mV cap), the same as the period of the readout pulses. A's spikes
// on a cue reach B at the next pulse, B's on that pulse reach C at the one after, so the chain moves one element per
// pulse and can't run ahead within one. Train it with elements 130 ms apart (seq-replay regenerated with
// SEQ_GAP_MS=100), so A's delayed spikes arrive just before B fires and the slow layer, whose windows are 20-40 ms,
// links no elements; test with a 30 ms cue and the first pulse 100 ms from its start (SEQ_CUE_MS=30
// SEQ_PULSE_OFFSET_MS=100) and weak pulses (SEQ_PULSE_HZ=120). Adaptation as in step9-replay.boo. After a cue, the
// next element answers the first pulse; the one after that answers the second only faintly. See ../engram-ei/docs/notes.md,
// step 9.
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
wiring=by_name,
// Switches learning off while present (exc receptors below). Clears in about 30 ms once the gate stops firing.
modulators=[(name=consolidate, clearance_time=30 ms, latency=1 ms)],
neuron_types=[
    // Excitatory (pyramidal-like). Resting at -10 mV so that inhibition can pull the potential below 0
    // (integrators leak toward 0 mV and are floored at the resting potential).
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s,
        // Adaptation: a burst lowers excitability, which recovers over 150 ms.
        homeostasis=(target_rate=5 Hz, strength=0.5, window=20 ms, min_shift=-5 mV, max_shift=0 mV),
        intrinsic_plasticity=(decay_time=150 ms),
        // STDP on this neuron's incoming synapses is scaled by max(0, 1 - c): off while the gate is firing.
        receptors=[(modulator=consolidate, plasticity_gain=-1, rules=[stdp_seq, stdp_ee])]),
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
    // Sequence layer: starts at 0; learns order, not co-activity (see stdp_seq). Gated like ee.
    (name=ee_seq, weight=0, learning=stdp_seq, limits=(min=0, max=1.5), delay=100 ms),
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
neurons=[(name=gate, type=gate, position=[250, 250, 600])],
// The assemblies, for the denser connections.
sets=[(name=A, members=exc-{0:119:1}), (name=B, members=exc-{120:239:1}), (name=C, members=exc-{240:359:1})],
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
