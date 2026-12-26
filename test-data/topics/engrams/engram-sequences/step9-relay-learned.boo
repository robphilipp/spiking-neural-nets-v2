// @doc[start]
// # Learned relay
//
// `step9-disinh` plus connections from every exc cell to the switches, learned with the sequence layer's rule. The
// first link is learned weakly and the second not at all.
// @doc[end]
//
// Engram in a recurrent E-I network, step 9e (a learned relay): step9-disinh.boo plus a relay whose order is
// learned. Every exc cell reaches every assembly's switch cells (disA-disC) through a sequence-like connection:
// it starts at 0, has the sequence layer's 100 ms delay and learns with its rule (stdp_seq), so A's delayed spikes
// arrive at disB just before B fires and only "A, then B" strengthens. After training, A's activity fires disB about
// 100 ms later, when B is next. Each switch also releases its own assembly's inhibition slowly (300 ms, GABA-B-like),
// so the release outlasts a pause. Train and test as step9-disinh.boo (inhibitory background prefix "inh"). The
// control loads the trained weights without the dis_seq connections. See ../engram-ei/docs/notes.md, step 9e.
//
// The rest is step9-disinh.boo:
// Engram in a recurrent E-I network, step 9d (completion through disinhibition): step9-byname.boo plus, for each
// assembly X, an "inhibitory engram" and a switch that turns it off.
//
// - inhX (20 cells): ordinary inhibitory cells (background input, input from every exc cell like inh) whose output
//   goes only to X. Inhibitory STDP (istdp) on the shared I->E synapses rebalances around them during training, so
//   inhX ends up carrying a real share of X's inhibition.
// - disX (15 cells, like VIP interneurons): driven by X through depressing synapses (Tsodyks-Markram, U = 0.5,
//   400 ms recovery) and adapting, they answer only the onset of a burst in X and silence inhX for a few tens of
//   ms. Silent at rest.
//
// So when part of X fires hard (a partial cue), X alone loses part of its inhibition for a moment and the rest of X
// can follow; the other assemblies keep theirs. A global version (dis onto all the shared inh cells) completes more
// but releases every assembly alike (../engram-ei/docs/notes.md, step 9d). The wiring knows the assemblies, as ee_dense does.
//
// Input files need background on the inhX cells: prefix "inh" instead of "inh-". Train and test as
// step9-clock-combo.boo. Because the network is wired by name, the trained weights load into this network without
// the dis groups too (the control).
//
// The rest is step9-byname.boo:
// Engram in a recurrent E-I network, step 9d (completion): step9-clock-combo.boo wired by name (wiring=by_name), so
// neurons and connections can be added at test time and the trained weights still load (step9-disinh.boo).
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
    // Disinhibitory (VIP-like): no background, adapting.
    (name=dis, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=2 ms, resting_potential=-10 mV,
        membrane_noise=0 mV, conduction_speed=1 m/s, adaptation=(amount=3 mV, time=100 ms),
        // Learning on dis_seq is gated like the exc cells' (off while the gate fires).
        receptors=[(modulator=consolidate, plasticity_gain=-1, rules=[stdp_seq, stdp_ee])]),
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
    // inhX onto its own assembly: fixed.
    (name=inhx_back, weight=4),
    // X onto disX: depressing, so only the onset of a burst gets through.
    (name=to_dis, weight=4, short_term=(use=0.5, facilitation_time=10 ms, recovery_time=400 ms)),
    // disX onto inhX: strong enough to silence it.
    (name=dis_inhx, weight=12),
    // disX onto inhX again, slow (GABA-B-like), so the release outlasts a pause.
    (name=dis_inhx_slow, weight=12, current=(time=300 ms)),
    // Every exc cell onto every switch: learns which assembly comes next, as ee_seq does.
    (name=dis_seq, weight=0, learning=stdp_seq, limits=(min=0, max=1.5), delay=100 ms),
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
    // Each assembly's own inhibition, and the switch that turns it off.
    (name=inhA, type=inh, count=20, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=6),
    (name=disA, type=dis, count=15, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=3),
    (name=inhB, type=inh, count=20, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=7),
    (name=disB, type=dis, count=15, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=4),
    (name=inhC, type=inh, count=20, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=8),
    (name=disC, type=dis, count=15, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=5),
],
neurons=[(name=gate, type=gate, position=[250, 250, 600])],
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
    // Each assembly's inhibitory engram (inhX) and its switch (disX).
    (from=exc, to=inhA, pattern=random, probability=0.1, type=ei),
    (from=inhA, to=A, pattern=random, probability=0.3, type=inhx_back),
    (from=A, to=disA, pattern=random, probability=0.4, type=to_dis),
    (from=disA, to=inhA, pattern=random, probability=0.5, type=dis_inhx),
    (from=exc, to=inhB, pattern=random, probability=0.1, type=ei),
    (from=inhB, to=B, pattern=random, probability=0.3, type=inhx_back),
    (from=B, to=disB, pattern=random, probability=0.4, type=to_dis),
    (from=disB, to=inhB, pattern=random, probability=0.5, type=dis_inhx),
    (from=exc, to=inhC, pattern=random, probability=0.1, type=ei),
    (from=inhC, to=C, pattern=random, probability=0.3, type=inhx_back),
    (from=C, to=disC, pattern=random, probability=0.4, type=to_dis),
    (from=disC, to=inhC, pattern=random, probability=0.5, type=dis_inhx),
    // The slow release, and the learned relay onto the switches.
    (from=disA, to=inhA, pattern=random, probability=0.5, type=dis_inhx_slow),
    (from=disB, to=inhB, pattern=random, probability=0.5, type=dis_inhx_slow),
    (from=disC, to=inhC, pattern=random, probability=0.5, type=dis_inhx_slow),
    (from=exc, to=disA, pattern=random, probability=0.3, type=dis_seq),
    (from=exc, to=disB, pattern=random, probability=0.3, type=dis_seq),
    (from=exc, to=disC, pattern=random, probability=0.3, type=dis_seq),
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
