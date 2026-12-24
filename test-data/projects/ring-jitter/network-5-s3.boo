// @doc[start]
// # Jittered ring: ±5° and ±5 mm (seed 3)
//
// One wave with looser volleys (6-8 ms wide, against 1-1.5 ms in the even ring). Still one wave after 1200 s.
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
    (name=hidden-101, type=hidden, position=(r=37.38 mm, phi=0.0077 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=38.70 mm, phi=0.0181 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=41.26 mm, phi=-0.0758 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=35.13 mm, phi=0.0589 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=37.59 mm, phi=-0.0464 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=44.96 mm, phi=1.2518 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=43.36 mm, phi=1.2529 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=41.39 mm, phi=1.1960 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=41.35 mm, phi=1.3212 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=40.23 mm, phi=1.2991 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=41.71 mm, phi=2.4369 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=42.58 mm, phi=2.5289 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=38.01 mm, phi=2.4311 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=43.66 mm, phi=2.5082 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=42.19 mm, phi=2.5791 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=42.14 mm, phi=3.8435 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=38.95 mm, phi=3.8225 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=39.45 mm, phi=3.8460 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=43.79 mm, phi=3.6997 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=36.36 mm, phi=3.7206 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=44.65 mm, phi=5.0159 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=41.27 mm, phi=4.9923 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=40.07 mm, phi=5.0071 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=38.51 mm, phi=5.0418 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=40.84 mm, phi=5.0975 rad, z=40 mm)),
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
