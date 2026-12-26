// @doc[start]
// # Even ring, learning inhibition
//
// **Inhibition learns** with `istdp` (Vogels et al. 2011) toward 13 Hz, between 0 and 3.3 mV: it grows when a cell
// fires close in time to its inhibition, and shrinks a little with every inhibitory spike.
//
// With `noise` it settles at about two waves, wherever it starts. With `noise-steps` it holds three waves while
// the noise is three times as strong, then falls nearly silent, and recovers in about three minutes.
//
// Lateral wiring: one interneuron in each column listens to the whole ring and inhibits its own column. The
// synapses between columns don't learn.
// @doc[end]
//
// Written by code/balance.py.
// basic ring structure
(
neuron_types=[
    (name=hidden, threshold=5 mV, refractory_period=20 ms, resting_potential=-3.3 mV, reset_potential=0 mV, leak_reversal=0 mV, inhibitory_reversal=-3.3 mV, decay_time=20 ms, spike_potential=1 mV, conduction_speed=1 m/s),
    (name=hidden_2, threshold=5 mV, refractory_period=20 ms, resting_potential=-3.3 mV, reset_potential=0 mV, leak_reversal=0 mV, inhibitory_reversal=-3.3 mV, decay_time=20 ms, spike_potential=1 mV, conduction_speed=1 m/s),
    (name=inh, inhibitory=true, threshold=5 mV, refractory_period=2 ms, resting_potential=0 mV, decay_time=10 ms, spike_potential=1 mV, conduction_speed=1 m/s),
],
synapse_types=[
    (name=stdp, limits=(min=0, max=4), release=()),
    (name=to_inh, weight=2.5, delay=1 ms, release=()),
    (name=from_inh, learning=istdp, limits=(min=0, max=3.3), weight=0.5, delay=1 ms, current=(time=8 ms), release=()),
],
neurons=[
    (name=hidden-101, type=hidden, position=(r=40 mm, phi=0.0000 rad, z=0 mm)),
    (name=hidden-102, type=hidden, position=(r=40 mm, phi=0.0000 rad, z=10 mm)),
    (name=hidden-103, type=hidden, position=(r=40 mm, phi=0.0000 rad, z=20 mm)),
    (name=hidden-104, type=hidden, position=(r=40 mm, phi=0.0000 rad, z=30 mm)),
    (name=hidden-105, type=hidden, position=(r=40 mm, phi=0.0000 rad, z=40 mm)),
    (name=hidden-201, type=hidden, position=(r=40 mm, phi=1.2570 rad, z=0 mm)),
    (name=hidden-202, type=hidden, position=(r=40 mm, phi=1.2570 rad, z=10 mm)),
    (name=hidden-203, type=hidden, position=(r=40 mm, phi=1.2570 rad, z=20 mm)),
    (name=hidden-204, type=hidden, position=(r=40 mm, phi=1.2570 rad, z=30 mm)),
    (name=hidden-205, type=hidden, position=(r=40 mm, phi=1.2570 rad, z=40 mm)),
    (name=hidden-301, type=hidden, position=(r=40 mm, phi=2.5130 rad, z=0 mm)),
    (name=hidden-302, type=hidden, position=(r=40 mm, phi=2.5130 rad, z=10 mm)),
    (name=hidden-303, type=hidden, position=(r=40 mm, phi=2.5130 rad, z=20 mm)),
    (name=hidden-304, type=hidden, position=(r=40 mm, phi=2.5130 rad, z=30 mm)),
    (name=hidden-305, type=hidden, position=(r=40 mm, phi=2.5130 rad, z=40 mm)),
    (name=hidden-401, type=hidden_2, position=(r=40 mm, phi=3.7700 rad, z=0 mm)),
    (name=hidden-402, type=hidden_2, position=(r=40 mm, phi=3.7700 rad, z=10 mm)),
    (name=hidden-403, type=hidden_2, position=(r=40 mm, phi=3.7700 rad, z=20 mm)),
    (name=hidden-404, type=hidden_2, position=(r=40 mm, phi=3.7700 rad, z=30 mm)),
    (name=hidden-405, type=hidden_2, position=(r=40 mm, phi=3.7700 rad, z=40 mm)),
    (name=hidden-501, type=hidden, position=(r=40 mm, phi=5.0270 rad, z=0 mm)),
    (name=hidden-502, type=hidden, position=(r=40 mm, phi=5.0270 rad, z=10 mm)),
    (name=hidden-503, type=hidden, position=(r=40 mm, phi=5.0270 rad, z=20 mm)),
    (name=hidden-504, type=hidden, position=(r=40 mm, phi=5.0270 rad, z=30 mm)),
    (name=hidden-505, type=hidden, position=(r=40 mm, phi=5.0270 rad, z=40 mm)),
    (name=inh-1, type=inh, position=(r=40 mm, phi=0.0000 rad, z=20 mm)),
    (name=inh-2, type=inh, position=(r=40 mm, phi=1.2566 rad, z=20 mm)),
    (name=inh-3, type=inh, position=(r=40 mm, phi=2.5132 rad, z=20 mm)),
    (name=inh-4, type=inh, position=(r=40 mm, phi=3.7698 rad, z=20 mm)),
    (name=inh-5, type=inh, position=(r=40 mm, phi=5.0264 rad, z=20 mm)),
],
connections=[
    (from=hidden-{101:105:1}, to=hidden-{201:205:1}, type=stdp, weight=2.5),
    (from=hidden-{201:205:1}, to=hidden-{301:305:1}, type=stdp, weight=2.5),
    (from=hidden-{301:305:1}, to=hidden-{401:405:1}, type=stdp, weight=2.5),
    (from=hidden-{401:405:1}, to=hidden-{501:505:1}, type=stdp, weight=2.5),
    (from=hidden-{501:505:1}, to=hidden-{101:105:1}, type=stdp, weight=2.5),
    (from=hidden-{101:105:1}, to=inh-{1:5:1}, type=to_inh),
    (from=hidden-{201:205:1}, to=inh-{1:5:1}, type=to_inh),
    (from=hidden-{301:305:1}, to=inh-{1:5:1}, type=to_inh),
    (from=hidden-{401:405:1}, to=inh-{1:5:1}, type=to_inh),
    (from=hidden-{501:505:1}, to=inh-{1:5:1}, type=to_inh),
    (from=inh-1, to=hidden-{101:105:1}, type=from_inh),
    (from=inh-2, to=hidden-{201:205:1}, type=from_inh),
    (from=inh-3, to=hidden-{301:305:1}, type=from_inh),
    (from=inh-4, to=hidden-{401:405:1}, type=from_inh),
    (from=inh-5, to=hidden-{501:505:1}, type=from_inh),
],
learning_rules=[
    (name=istdp, rule=istdp, rate=0.01, time=20 ms, target_rate=13 Hz),
    (name=stdp, rule=stdp_soft, depression=0.007, depression_time=34 ms, potentiation=0.014, potentiation_time=17 ms),
],
stickiness=[
    (name=sig, time=10 s),
],
)
