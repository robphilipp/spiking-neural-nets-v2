// Memory engrams with learning switched off after training: a copy of the "engrams" project with one addition.
// A "gate" neuron starts firing at 36 s (when the teacher stops). Each of its spikes releases the modulator
// "consolidate", and the engram neurons have a receptor for it with plasticity_gain=-1, so their STDP changes are
// multiplied by max(0, 1 - c). The gate fires every 50 ms and the modulator clears with a 500 ms time constant, so
// c stays near 10 from about 36.1 s on: STDP is off and the trained weights stay as they are. Before 36 s c is 0
// and training is exactly as in "engrams". The modulator reaches every neuron (no reach or falloff set).
// Results and reasons: notes/engrams/notes.md in the repository.
//
// Memory engrams: associating inputs (letters and digits on a 5 × 7 retina) with memories (small groups of
// neurons, one per symbol: L, T, X, 2, 4, 7).
//
// Each "pixel" neuron of the retina connects to every engram neuron through a weak plastic synapse. An engram is
// 8 neurons wired to each other (so part of it can bring back the rest), and all engrams excite a pool of
// inhibitory neurons that inhibits them all back, so engrams compete and one wins at a time.
//
// Learning: while a symbol is shown, a teacher input makes its engram fire. STDP strengthens the synapses from the
// symbol's pixels (which fired just before) onto that engram, so the symbol alone comes to fire it: the engram now
// holds the association. Before training, a symbol barely moves any engram; after, it fires its own.
//
// How it is trained: by STDP during the run, with a teacher input giving the target (no labels, no loss, no separate
// training step). The full explanation is the @doc in learn-and-recall.inputs.toml (hover "About this input" on the
// Run page).
//
// Input files (project): "learn-and-recall" trains for 36 s, then shows the symbols without the teacher
// (recall), then with a third of their pixels missing (pattern completion); "untrained" shows the same symbols with
// no teacher at all, for comparison. In the raster, show neurons starting with "engram-".
(
modulators=[(name=consolidate, clearance_time=500 ms, latency=1 ms)],
neuron_types=[
    (name=pixel, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s),
    (name=engram, threshold=10 mV, decay_time=20 ms, refractory_period=4 ms, membrane_noise=0.3 mV,
        conduction_speed=1 m/s,
        // While "consolidate" is present, STDP on the engram's incoming synapses is scaled by max(0, 1 - c): off.
        receptors=[(modulator=consolidate, plasticity_gain=-1)]),
    // Releases "consolidate" each time it fires; driven by the "gate" source from 36 s on.
    (name=gate, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s,
        releases=(modulator=consolidate, amount=1)),
    (name=interneuron, inhibitory=true, threshold=4 mV, decay_time=10 ms, refractory_period=2 ms,
        membrane_noise=0 mV, conduction_speed=1 m/s),
],
synapse_types=[
    // Retina to engrams: weak at first; STDP strengthens the ones that take part in a memory.
    (name=association, weight=uniform(0.1, 0.3), learning=stdp, limits=(min=0, max=1.2)),
    // Within an engram: its neurons hold each other up.
    (name=binding, weight=1.5),
    (name=to_inhibition, weight=1.0),
    (name=inhibition, weight=4.0, sign=inhibitory),
],
neurons=[(name=gate, type=gate, position=[450, 400, 0])],
populations=[
    (name=pixel, type=pixel, grid=(origin=[0, 0, 0], spacing=[20, 20, 20], shape=[5, 7, 1])),
    (name=engram-L, type=engram, grid=(origin=[300, 0, 0], spacing=[15, 15, 15], shape=[4, 2, 1])),
    (name=engram-T, type=engram, grid=(origin=[300, 60, 0], spacing=[15, 15, 15], shape=[4, 2, 1])),
    (name=engram-X, type=engram, grid=(origin=[300, 120, 0], spacing=[15, 15, 15], shape=[4, 2, 1])),
    (name=engram-2, type=engram, grid=(origin=[300, 180, 0], spacing=[15, 15, 15], shape=[4, 2, 1])),
    (name=engram-4, type=engram, grid=(origin=[300, 240, 0], spacing=[15, 15, 15], shape=[4, 2, 1])),
    (name=engram-7, type=engram, grid=(origin=[300, 300, 0], spacing=[15, 15, 15], shape=[4, 2, 1])),
    (name=inhibitory, type=interneuron, count=12, line=(from=[450, 0, 0], to=[450, 300, 0])),
],
connections=[
    (from=pixel, to=[engram-L, engram-T, engram-X, engram-2, engram-4, engram-7], type=association),
    (from=engram-L, to=engram-L, type=binding),
    (from=engram-T, to=engram-T, type=binding),
    (from=engram-X, to=engram-X, type=binding),
    (from=engram-2, to=engram-2, type=binding),
    (from=engram-4, to=engram-4, type=binding),
    (from=engram-7, to=engram-7, type=binding),
    (from=[engram-L, engram-T, engram-X, engram-2, engram-4, engram-7], to=inhibitory, type=to_inhibition),
    (from=inhibitory, to=[engram-L, engram-T, engram-X, engram-2, engram-4, engram-7], type=inhibition),
],
learning_rules=[
    (name=stdp, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=20 ms),
],
)
