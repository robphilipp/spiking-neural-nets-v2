// Memory engrams with soft-bounded STDP: a copy of the "engrams" project in which learning stays on after training
// but drifts less. Three changes from that network: the learning rule is stdp_soft (changes shrink near the weight
// limits), the depression window is 40 ms instead of 20 ms, and engram neurons have homeostasis that only lowers
// their excitability when they fire above 3 Hz on average (so an engram that starts winning for other symbols is
// damped). Results and reasons: notes/engrams/notes.md in the repository.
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
neuron_types=[
    (name=pixel, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s),
    (name=engram, threshold=10 mV, decay_time=20 ms, refractory_period=4 ms, membrane_noise=0.3 mV,
        // Only damps: an engram firing above 3 Hz (averaged over 10 s) becomes up to 1.5 mV less excitable.
        homeostasis=(target_rate=3 Hz, strength=0.02, window=10 s, min_shift=-1.5 mV, max_shift=0 mV),
        conduction_speed=1 m/s),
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
    // Soft limits: potentiation x (1.2 - w), depression x (w - 0). Depression lasts 40 ms (0.48 vs 0.4 potentiation
    // in amplitude x time), which lowers the weight that chance pairings settle at.
    (name=stdp, rule=stdp_soft, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
