// @doc[start]
// # Gated, with forgetting (the best)
//
// `step8-gated` plus a forgetter neuron that wipes the fast and anti-Hebbian layers between trials, so the trace can
// last longer (16 s). The cued assembly answers the readout 1.5-2 times as much as the other, 4 s after the cue.
// @doc[end]
//
// Engram in a recurrent E-I network, step 8 variant (working memory, gated, with forgetting): step8-gated.boo plus
//  - a "forgetter" neuron that releases "forget", and an exc receptor for it (decay_gain=50, rules=[stdp_fast, anti])
//    that makes the fast E->E layer and the anti-Hebbian I->E layer decay 51 times faster while it is present: 200 ms
//    of forgetter firing at 100 Hz wipes both, as if 30 s had passed.
//  - the fast layer decays over 16 s, not 4: with a wipe between trials, a slow decay holds the trace longer without
//    building up from trial to trial (with 4 s, as in step8-gated, the capacity test holds three items).
// Run it with the wm-* inputs regenerated with WM_FREEZE_OPEN_MS=1000 and WM_FORGET_MS=200 (and WM_CLEAR_MS=200 for
// wm-hold): the forgetter fires 1 s before each trial ends, so every trial starts clean. See ../engram-ei/docs/notes.md, step 8.
//
// The rest is step8-gated.boo:
// Engram in a recurrent E-I network, step 8 variant (working memory, activity-silent, gated): network.boo plus
//  - a fast E->E layer (ee_fast: starts at 0, stdp_hard 0.1 / 0.025 over 20 ms, cap 1 mV, decays back to 0 over 4 s)
//    that learns only while the "freezer" neuron is quiet: its receptor names only stdp_fast (rules=stdp_fast);
//  - an anti-Hebbian I->E layer (ie_anti: 1.5 mV, weakens when the inh and exc cells fire together, recovers over
//    3 s), ungated, so an inh cell driven by one assembly ends up inhibiting the other;
//  - the consolidate gate's receptor names only stdp_ee, so the slow layer learns only during encoding as before.
// Run it with wm-hold regenerated with WM_FREEZE_OPEN_MS=1000: the fast layer learns for 1 s from each cue's start.
// Nothing stays active after a cue, but a readout pulse draws more spikes from the cued assembly, A or B, up to 4 s
// later. See ../engram-ei/docs/notes.md, step 8.
//
// The rest is network.boo with those changes:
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
        // STDP on this neuron's incoming synapses is scaled by max(0, 1 - c): off while the gate is firing.
        receptors=[(modulator=consolidate, plasticity_gain=-1, rules=stdp_ee),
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
    // Not used here: the project's input files drive these for its other networks. They release and reach nothing.
    (name=holder, threshold=5 mV, membrane_noise=0 mV, refractory_period=2 ms, conduction_speed=1 m/s),
],
synapse_types=[
    // E->E starts weak: if the average rises to 0.4 mV or more, the network falls into network-wide bursts.
    // The cap keeps a learned assembly well below the point where it latches on (about 3 mV), and keeps an encoded
    // assembly's idle rate low enough not to bind to the next one (1.8 mV; see ../engram-ei/docs/notes.md, steps 4 and 5).
    (name=ee, weight=0.2, learning=stdp_ee, limits=(min=0, max=1.8)),
    // Fast Hebbian layer (step 8b'): starts at 0, grows when its cells fire together, fades back over seconds.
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
    (name=forgetter, type=forgetter, position=[250, 250, 700]),
    (name=holder, type=holder, position=[250, 250, 750])],
connections=[
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee_fast),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie_anti),
    (from=inh, to=inh, pattern=random, probability=0.1, type=ii),
],
learning_rules=[
    (name=anti, rule=stdp_hard, potentiation=-0.15, potentiation_time=20 ms, depression=0.15, depression_time=20 ms),
    // Inhibitory STDP: holds each exc cell near 5 Hz by adjusting the inhibition it receives. Not gated (the receptor names only the E→E rules).
    (name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
    (name=stdp_fast, rule=stdp_hard, potentiation=0.1, potentiation_time=20 ms, depression=0.025, depression_time=20 ms),
    (name=stdp_ee, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
