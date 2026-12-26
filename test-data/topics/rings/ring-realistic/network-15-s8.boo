// @doc[start]
// # Jittered ring: ±15° and ±15 mm (seed 8), more realistic
//
// A very irregular ring that doesn't settle: the number of waves wanders between two and seven, and sometimes the
// ring falls silent for good.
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
    (name=hidden-101, type=hidden, position=(r=31.80 mm, phi=0.2421 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=28.79 mm, phi=0.1072 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=27.56 mm, phi=-0.1322 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=54.97 mm, phi=-0.1522 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=44.26 mm, phi=-0.0214 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=38.59 mm, phi=1.2544 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=30.77 mm, phi=1.4301 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=27.69 mm, phi=1.1178 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=25.60 mm, phi=1.1349 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=37.23 mm, phi=1.4675 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=36.37 mm, phi=2.3107 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=32.75 mm, phi=2.7704 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=26.89 mm, phi=2.5759 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=36.32 mm, phi=2.5972 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=35.15 mm, phi=2.6132 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=39.93 mm, phi=3.8484 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=52.04 mm, phi=3.8127 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=29.26 mm, phi=3.5419 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=53.38 mm, phi=3.7641 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=30.82 mm, phi=4.0035 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=42.37 mm, phi=5.1469 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=51.43 mm, phi=4.9148 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=35.70 mm, phi=5.2250 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=29.05 mm, phi=5.1654 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=27.93 mm, phi=5.1266 rad, z=40 mm)),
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
