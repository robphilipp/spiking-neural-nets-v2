// @doc[start]
// # Jittered ring: ±5° and ±5 mm (seed 2)
//
// One wave with looser volleys for the first minute, then breaks into many waves from about 84 s.
//
// The evenly spaced ring (ring-even-spaced) with every neuron's angle moved by up to ±5° and its radius by up to ±5 mm, at random.
// @doc[end]
//
// Written by code/make_networks.py.
// basic ring structure
(
neuron_types=[
    (name=hidden, threshold=5 mV, refractory_period=20 ms, resting_potential=0 mV, decay_time=2.5 s, spike_potential=1 mV, conduction_speed=1 m/s),
    (name=hidden_2, threshold=5 mV, refractory_period=20 ms, resting_potential=0 mV, decay_time=2400, spike_potential=1 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=stdp, decay=(time=100 s), limits=(min=0, max=5), release=(), learning=stdp, stickiness=sig),
],
neurons=[
    (name=hidden-101, type=hidden, position=(r=44.56 mm, phi=0.0782 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=35.57 mm, phi=-0.0725 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=43.35 mm, phi=0.0412 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=41.70 mm, phi=-0.0335 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=41.06 mm, phi=0.0186 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=40.81 mm, phi=1.1974 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=39.31 mm, phi=1.2384 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=42.23 mm, phi=1.3434 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=44.49 mm, phi=1.2647 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=39.45 mm, phi=1.2166 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=35.36 mm, phi=2.4305 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=39.65 mm, phi=2.4813 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=38.80 mm, phi=2.5814 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=40.26 mm, phi=2.5236 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=37.36 mm, phi=2.4299 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=38.25 mm, phi=3.7066 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=40.10 mm, phi=3.8570 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=41.74 mm, phi=3.7145 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=43.94 mm, phi=3.8218 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=42.34 mm, phi=3.8410 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=42.63 mm, phi=5.0776 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=38.54 mm, phi=5.1109 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=44.62 mm, phi=4.9679 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=42.54 mm, phi=5.0646 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=39.61 mm, phi=5.0323 rad, z=40 mm)),
],
connections=[
    (from=hidden-{101:105:1}, to=hidden-{201:205:1}, type=stdp, weight=1.5),
    (from=hidden-{201:205:1}, to=hidden-{301:305:1}, type=stdp, weight=1.5),
    (from=hidden-{301:305:1}, to=hidden-{401:405:1}, type=stdp, weight=1.5),
    (from=hidden-{401:405:1}, to=hidden-{501:505:1}, type=stdp, weight=1.5),
    (from=hidden-{501:505:1}, to=hidden-{101:105:1}, type=stdp, weight=1.5),
],
learning_rules=[
    (name=stdp, rule=stdp_hard, depression=0.035, depression_time=3 ms, potentiation=0.035, potentiation_time=3 ms),
],
stickiness=[
    (name=sig, time=10 s),
],
)
