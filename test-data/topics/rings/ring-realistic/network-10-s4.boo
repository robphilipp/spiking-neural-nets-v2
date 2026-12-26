// @doc[start]
// # Jittered ring: ±10° and ±10 mm (seed 4), more realistic
//
// How it starts decides how it ends. One wave stays one wave. Four waves either die back to one or two, or grow to
// about seven.
//
// The ring of ring-jitter with a 20 ms membrane leak, and synapses that are capped below threshold, compete for
// a fixed total and learn by weight-dependent STDP.
// @doc[end]
//
// Written by code/realistic.py.
// basic ring structure
(
neuron_types=[
    (name=hidden, threshold=5 mV, refractory_period=20 ms, resting_potential=0 mV, decay_time=20 ms, spike_potential=1 mV, conduction_speed=1 m/s),
    (name=hidden_2, threshold=5 mV, refractory_period=20 ms, resting_potential=0 mV, decay_time=20 ms, spike_potential=1 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=stdp, decay=(time=100 s), limits=(min=0, max=4), release=(), learning=stdp, normalization=(mode=multiplicative, time=10 s), stickiness=sig),
],
neurons=[
    (name=hidden-101, type=hidden, position=(r=34.72 mm, phi=-0.1385 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=37.92 mm, phi=-0.1204 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=31.33 mm, phi=-0.0344 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=48.36 mm, phi=0.1049 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=45.30 mm, phi=-0.0971 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=40.73 mm, phi=1.1790 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=33.45 mm, phi=1.1195 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=34.29 mm, phi=1.4062 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=46.58 mm, phi=1.3640 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=46.01 mm, phi=1.1500 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=36.20 mm, phi=2.5573 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=44.64 mm, phi=2.6368 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=47.60 mm, phi=2.3687 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=42.12 mm, phi=2.5729 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=40.12 mm, phi=2.4005 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=39.47 mm, phi=3.6267 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=48.69 mm, phi=3.8976 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=40.95 mm, phi=3.7003 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=48.18 mm, phi=3.7953 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=47.65 mm, phi=3.8915 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=40.17 mm, phi=4.9970 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=41.98 mm, phi=5.0029 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=33.23 mm, phi=4.9590 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=46.25 mm, phi=4.8676 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=30.93 mm, phi=5.0711 rad, z=40 mm)),
],
connections=[
    (from=hidden-{101:105:1}, to=hidden-{201:205:1}, type=stdp, weight=2.5),
    (from=hidden-{201:205:1}, to=hidden-{301:305:1}, type=stdp, weight=2.5),
    (from=hidden-{301:305:1}, to=hidden-{401:405:1}, type=stdp, weight=2.5),
    (from=hidden-{401:405:1}, to=hidden-{501:505:1}, type=stdp, weight=2.5),
    (from=hidden-{501:505:1}, to=hidden-{101:105:1}, type=stdp, weight=2.5),
],
learning_rules=[
    (name=stdp, rule=stdp_soft, depression=0.007, depression_time=34 ms, potentiation=0.014, potentiation_time=17 ms),
],
stickiness=[
    (name=sig, time=10 s),
],
)
