// @doc[start]
// # Jittered ring: ±10° and ±10 mm (seed 6), more realistic
//
// A ring that calms down. It often bursts into five or six waves at first, and is back to one within a few minutes.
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
    (name=hidden-101, type=hidden, position=(r=45.87 mm, phi=0.1124 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=39.70 mm, phi=-0.0832 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=30.01 mm, phi=0.0568 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=39.41 mm, phi=0.0907 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=37.46 mm, phi=0.0943 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=35.45 mm, phi=1.3624 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=44.60 mm, phi=1.2270 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=40.77 mm, phi=1.3205 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=33.86 mm, phi=1.2757 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=46.10 mm, phi=1.1752 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=46.07 mm, phi=2.5778 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=46.89 mm, phi=2.4556 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=31.86 mm, phi=2.6178 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=46.10 mm, phi=2.4939 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=31.88 mm, phi=2.4073 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=42.70 mm, phi=3.6971 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=49.03 mm, phi=3.8009 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=34.02 mm, phi=3.8242 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=37.21 mm, phi=3.9211 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=48.19 mm, phi=3.7751 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=42.89 mm, phi=5.0961 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=46.11 mm, phi=5.1933 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=30.57 mm, phi=4.9786 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=42.03 mm, phi=4.9587 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=41.78 mm, phi=4.8838 rad, z=40 mm)),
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
