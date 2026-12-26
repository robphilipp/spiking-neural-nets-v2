// @doc[start]
// # Jittered ring: ±10° and ±10 mm (seed 1)
//
// Breaks into many waves from about 22 s: the rate climbs in steps from 4 Hz to about 36 Hz per neuron by 60 s.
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
    (name=hidden-101, type=hidden, position=(r=32.69 mm, phi=0.1213 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=45.28 mm, phi=-0.0855 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=39.91 mm, phi=-0.0176 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=43.03 mm, phi=0.1008 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=31.88 mm, phi=-0.1646 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=46.72 mm, phi=1.2335 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=45.25 mm, phi=1.0832 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=38.91 mm, phi=1.3343 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=34.58 mm, phi=1.4124 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=48.03 mm, phi=1.0931 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=30.51 mm, phi=2.5275 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=48.78 mm, phi=2.4715 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=34.33 mm, phi=2.4858 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=30.58 mm, phi=2.4159 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=38.76 mm, phi=2.5115 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=34.66 mm, phi=3.6761 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=34.38 mm, phi=3.7559 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=35.80 mm, phi=3.6030 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=46.75 mm, phi=3.7897 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=42.85 mm, phi=3.6604 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=49.85 mm, phi=5.1526 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=32.42 mm, phi=4.9686 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=44.43 mm, phi=5.1007 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=48.73 mm, phi=4.9998 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=46.60 mm, phi=5.0864 rad, z=40 mm)),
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
