// @doc[start]
// # Jittered ring: ±10° and ±10 mm (seed 2)
//
// One wave for the first minute, then breaks into many waves from about 75 s.
//
// The evenly spaced ring (ring-even-spaced) with every neuron's angle moved by up to ±10° and its radius by up to ±10 mm, at random.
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
    (name=hidden-101, type=hidden, position=(r=49.12 mm, phi=0.1563 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=31.13 mm, phi=-0.1449 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=46.71 mm, phi=0.0824 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=43.39 mm, phi=-0.0670 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=42.12 mm, phi=0.0373 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=41.62 mm, phi=1.1378 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=38.61 mm, phi=1.2198 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=44.46 mm, phi=1.4297 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=48.99 mm, phi=1.2724 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=38.90 mm, phi=1.1761 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=30.72 mm, phi=2.3480 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=39.30 mm, phi=2.4496 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=37.60 mm, phi=2.6498 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=40.52 mm, phi=2.5341 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=34.72 mm, phi=2.3468 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=36.50 mm, phi=3.6432 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=40.20 mm, phi=3.9441 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=43.49 mm, phi=3.6589 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=47.87 mm, phi=3.8736 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=44.69 mm, phi=3.9119 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=45.26 mm, phi=5.1281 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=37.08 mm, phi=5.1949 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=49.24 mm, phi=4.9087 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=45.08 mm, phi=5.1021 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=39.23 mm, phi=5.0376 rad, z=40 mm)),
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
