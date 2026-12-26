// @doc[start]
// # Jittered ring: ±10° and ±10 mm (seed 3)
//
// One wave for the first minute, then breaks into many waves from about 106 s.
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
    (name=hidden-101, type=hidden, position=(r=34.76 mm, phi=0.0154 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=37.40 mm, phi=0.0363 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=42.51 mm, phi=-0.1517 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=30.26 mm, phi=0.1178 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=35.19 mm, phi=-0.0927 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=49.91 mm, phi=1.2466 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=46.73 mm, phi=1.2487 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=42.78 mm, phi=1.1350 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=42.70 mm, phi=1.3855 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=40.46 mm, phi=1.3412 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=43.43 mm, phi=2.3608 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=45.16 mm, phi=2.5448 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=36.03 mm, phi=2.3493 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=47.31 mm, phi=2.5035 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=44.38 mm, phi=2.6452 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=44.28 mm, phi=3.9170 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=37.90 mm, phi=3.8750 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=38.89 mm, phi=3.9220 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=47.58 mm, phi=3.6295 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=32.72 mm, phi=3.6712 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=49.31 mm, phi=5.0047 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=42.53 mm, phi=4.9575 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=40.14 mm, phi=4.9872 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=37.02 mm, phi=5.0567 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=41.69 mm, phi=5.1681 rad, z=40 mm)),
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
