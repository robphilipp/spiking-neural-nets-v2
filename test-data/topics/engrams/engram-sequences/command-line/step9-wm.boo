// Engram in a recurrent E-I network, step 9 variant (sequences with a working-memory trace): step9-clock.boo plus
// step 8's fast layer and anti layer (step8-forget.boo): ee_fast grows between cells that fire together while the
// 'freezer' neuron is quiet and fades over 16 s, ie_anti inhibits them back over 3 s, and the 'forgetter' wipes both.
// Training is step9-clock.boo's with the freezer firing throughout (the fast layer stays at 0). In the tests
// (make_seq_tests.py with SEQ_WM=1) the fast layer is open from each cue to the end of its pulses, so it holds what
// was active: after a pause in the pulses, can the chain resume where it stopped? See ../engram-ei/docs/notes.md, step 9b.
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
// Switches learning off while present (exc receptors below). Clears in about 30 ms once the gate stops firing.
modulators=[(name=consolidate, clearance_time=30 ms, latency=1 ms), (name=freeze, clearance_time=30 ms, latency=1 ms),
    (name=forget, clearance_time=30 ms, latency=1 ms)],
neuron_types=[
    // Excitatory (pyramidal-like). Resting at -10 mV so that inhibition can pull the potential below 0
    // (integrators leak toward 0 mV and are floored at the resting potential).
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s,
        // Adaptation: a burst lowers excitability, which recovers over 150 ms.
        homeostasis=(target_rate=5 Hz, strength=0.5, window=20 ms, min_shift=-5 mV, max_shift=0 mV),
        intrinsic_plasticity=(decay_time=150 ms),
        // STDP on this neuron's incoming synapses is scaled by max(0, 1 - c): off while the gate is firing.
        receptors=[(modulator=consolidate, plasticity_gain=-1, rules=[stdp_ee, stdp_seq]),
            (modulator=freeze, plasticity_gain=-1, rules=stdp_fast),
            // Forgetting: the fast and anti layers decay 1 + 50·c times faster while "forget" is present.
            (modulator=forget, decay_gain=50, rules=[stdp_fast, anti])]),
    // Inhibitory (fast-spiking, basket-like).
    (name=inh, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=1 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s),
    // The learning gate: each spike releases "consolidate".
    (name=gate, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s,
        releases=(modulator=consolidate, amount=1)),
    // The fast layer's gate: each spike releases "freeze".
    (name=freezer, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s,
        releases=(modulator=freeze, amount=1)),
    // The forgetting signal: each spike releases "forget".
    (name=forgetter, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s,
        releases=(modulator=forget, amount=1)),
],
synapse_types=[
    // E->E starts weak: if the average rises to 0.4 mV or more, the network falls into network-wide bursts.
    // The cap keeps a learned assembly well below the point where it latches on (about 3 mV), and keeps an encoded
    // assembly's idle rate low enough not to bind to the next one (1.8 mV; see ../engram-ei/docs/notes.md, steps 4 and 5).
    (name=ee, weight=0.2, learning=stdp_ee, limits=(min=0, max=1.8)),
    // Sequence layer: starts at 0; learns order, not co-activity (see stdp_seq). Gated like ee.
    (name=ee_seq, weight=0, learning=stdp_seq, limits=(min=0, max=1.5), delay=100 ms),
    // Fast Hebbian layer (step 8): starts at 0, grows when its cells fire together, fades back over seconds.
    (name=ee_fast, weight=0, learning=stdp_fast, limits=(min=0, max=1.0), decay=(time=16 s)),
    (name=ei, weight=0.5),
    // Inhibitory plasticity toward the 5 Hz target (istdp below).
    (name=ie, weight=6, learning=istdp, limits=(min=0, max=30)),
    (name=ii, weight=6),
    (name=ie_anti, weight=1.5, learning=anti, limits=(min=0, max=2.0), decay=(time=3 s)),
],
populations=[
    (name=exc, type=exc, count=1000, random=(box=(corner=[0, 0, 0], size=[500, 500, 500]))),
    (name=inh, type=inh, count=250, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=2),
],
neurons=[(name=gate, type=gate, position=[250, 250, 600]), (name=freezer, type=freezer, position=[250, 250, 650]),
    (name=forgetter, type=forgetter, position=[250, 250, 700])],
connections=[
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee_seq),
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee_fast),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie_anti),
    (from=inh, to=inh, pattern=random, probability=0.1, type=ii),
],
learning_rules=[
    (name=anti, rule=stdp_hard, potentiation=-0.15, potentiation_time=20 ms, depression=0.15, depression_time=20 ms),
    (name=stdp_fast, rule=stdp_hard, potentiation=0.1, potentiation_time=20 ms, depression=0.025, depression_time=20 ms),
    // Sequence learning: depression outweighs potentiation (both over 20 ms), so firing that isn't ordered weakens
    // the layer and only "pre just before post" (A's last spikes, then B's first) builds it up.
    (name=stdp_seq, rule=stdp_hard, potentiation=0.05, potentiation_time=20 ms, depression=0.075, depression_time=20 ms),
    // Inhibitory STDP: holds each exc cell near 5 Hz by adjusting the inhibition it receives. Not gated (the receptor names only the E→E rules).
    (name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
    (name=stdp_ee, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
