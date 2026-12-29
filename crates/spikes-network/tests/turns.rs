//! Neurons that take turns (`by_actor`) do exactly the same as with their events one by one, whatever the network has.

use std::collections::BTreeMap;

use spikes_model::Synapse;
use spikes_network::{
    BackgroundInput, BuildOptions, Event, Network, NeuronActor, NeuronMsg, PoissonInput, Runtime, build, direct_delay,
    snapshot_codec,
};
use tempo_runtime::{Jitter, RuntimeConfig, SimDuration, SimTime, Stats};

/// A cortical sheet, some of whose cells get no input from outside. Spikes have two sizes, connections different
/// delays, and there is all that the big sheets have: slow currents with a gate, unreliable transmission, three ways to
/// learn, adaptation, and a moving threshold. Besides, there are noisy cells of the other kinds, and modulators: one that
/// scales learning, and one that acts on its cells at once.
const SHEET: &str = "(
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-52 mV, membrane_noise=0 mV, reset_potential=-60 mV,
        resting_potential=-90 mV, decay_time=20 ms, refractory_period=2 ms, excitatory_reversal=0 mV,
        inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s, spike_potential=1 mV,
        adaptation=(amount=20 mV, time=100 ms)),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-52 mV, membrane_noise=0 mV, reset_potential=-60 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV,
        inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s, spike_potential=2 mV),
    (name=ringing, dynamics=monostable_resonator, resonance=(frequency=40 Hz, damping_time=50 ms), threshold=6 mV),
    (name=steady, dynamics=bistable_integrator, tonic_on_threshold=15 mV, tonic_off_threshold=5 mV, tonic_rate=30 Hz,
        threshold=8 mV, decay_time=30 ms, membrane_noise=0.05 mV),
],
learning_rules=[
    (name=pairs, rule=stdp_soft, depression=0.01, depression_time=20 ms, potentiation=0.02, potentiation_time=20 ms),
    (name=triplet, rule=stdp_triplet, potentiation=0, triplet_potentiation=0.02, depression=0.02,
        potentiation_time=18 ms, depression_time=32 ms, triplet_time=114 ms, homeostatic_rate=8 Hz,
        homeostatic_window=1.3 s),
    (name=balance, rule=istdp, rate=0.05, time=20 ms, target_rate=5 Hz),
],
synapse_types=[
    (name=slow, weight=normal(2, 1), delay=0.8 ms, limits=(min=0, max=8), learning=triplet,
        release=(facilitation_base=0.1, facilitation_step=0.02, depletion_time=100 ms),
        scaling=(target_rate=5 Hz, time=10 s), current=(time=50 ms, magnesium=1, ratio=5)),
    (name=quick, weight=normal(2, 1), delay=1.5 ms, limits=(min=0, max=8), learning=pairs),
    (name=calm, weight=3, delay=0.5 ms, limits=(min=0, max=30), current=(time=6 ms), learning=balance),
],
populations=[
    (name=driven, type=exc, count=150, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])),
        receptors=[(modulator=reward, eligibility_time=1 s, learning_rate=1)],
        homeostasis=(target_rate=5 Hz, strength=0.05, window=1 s, min_shift=-10 mV, max_shift=10 mV)),
    (name=follower, type=exc, count=50, threshold=-60 mV, random=(box=(corner=[0, 0, 0], size=[500, 500, 100]))),
    (name=inh, type=inh, count=50, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])), seed=2),
    (name=ringing, type=ringing, count=20, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])), seed=3,
        releases=(modulator=reward, amount=0.2)),
    (name=steady, type=steady, count=20, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])), seed=4,
        receptors=[(modulator=alert, direct_potential=3 mV)]),
    (name=waker, count=2, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])), seed=5, threshold=5 mV,
        membrane_noise=0.1 mV, releases=(modulator=alert, amount=1)),
],
modulators=[
    (name=reward, clearance_time=200 ms, latency=1 ms),
    (name=alert, clearance_time=50 ms, reach=300 µm, speed=1 m/s, latency=1 ms),
],
connections=[
    (from=driven, to=driven, pattern=fan_in, count=30, type=slow),
    (from=driven, to=follower, pattern=fan_in, count=40, type=slow),
    (from=driven, to=follower, pattern=fan_in, count=40, type=quick),
    (from=follower, to=driven, pattern=fan_in, count=10, type=quick),
    (from=driven, to=inh, pattern=fan_in, count=40, type=quick),
    (from=inh, to=driven, pattern=fan_in, count=10, type=calm),
    (from=inh, to=follower, pattern=fan_in, count=5, type=calm),
    (from=driven, to=ringing, pattern=fan_in, count=20, type=quick),
    (from=driven, to=steady, pattern=fan_in, count=20, type=quick),
    (from=steady, to=driven, pattern=fan_in, count=2, type=quick),
],
)";

#[derive(Copy, Clone, Debug)]
struct Case {
    by_actor: bool,
    shards: usize,
    /// Cells draw most of their outside input themselves, rather than get it as messages.
    own_input: bool,
    jitter: bool,
}

fn ms(v: f64) -> SimTime {
    SimTime::ZERO + SimDuration::from_millis_f64(v)
}

fn network(case: Case) -> (Runtime, Network) {
    let description = spikes_dna::parse(SHEET).expect("a network");
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 3,
        shards: case.shards,
        by_actor: case.by_actor,
        min_remote_delay: Some(direct_delay(&description)),
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let options = BuildOptions {
        seed: 3,
        jitter: if case.jitter {
            Jitter::Uniform {
                half_width: SimDuration::from_micros(200),
            }
        } else {
            Jitter::None
        },
        ..BuildOptions::default()
    };
    let net = build(&mut rt, &description, &options);
    for (prefix, hz, mv, until) in [
        ("driven", 2_500.0_f32, 0.35, SimTime::MAX),
        ("inh", 4_000.0, 0.35, SimTime::MAX),
        // (For a while, some get more of it.)
        ("driven-1", 500.0, 0.3, ms(210.0)),
        ("follower-1", 1_500.0, 0.35, ms(170.0)),
    ] {
        let targets = net.matching(|name| name.starts_with(prefix));
        let start = if until < SimTime::MAX { ms(60.3) } else { SimTime::ZERO };
        let delay = SimDuration::from_millis(1);
        if case.own_input {
            rt.spawn(BackgroundInput {
                hz,
                targets,
                mv,
                delay,
                start,
                until,
            });
        } else {
            rt.spawn(PoissonInput {
                rate_hz: f64::from(hz) * targets.len() as f64,
                targets,
                mv,
                delay,
                start,
                until,
            });
        }
    }
    for (prefix, rate_hz, mv) in [("waker", 40.0, 6.0), ("steady", 200.0, 6.0), ("driven-2", 300.0, 3.0)] {
        rt.spawn(PoissonInput {
            rate_hz,
            targets: net.matching(|name| name.starts_with(prefix)),
            mv,
            delay: SimDuration::from_millis(1),
            start: SimTime::ZERO,
            until: SimTime::MAX,
        });
    }
    (rt, net)
}

/// All that can be seen of a run.
#[derive(Debug, PartialEq)]
struct Outcome {
    /// Spikes, transitions, and changes of weights: for each neuron, in order.
    events: BTreeMap<u64, Vec<(SimTime, String)>>,
    synapses: Vec<Vec<Synapse>>,
    /// Each neuron's state.
    neurons: Vec<String>,
}

fn outcome(rt: &mut Runtime, net: &Network) -> Outcome {
    let mut events: BTreeMap<u64, Vec<(SimTime, String)>> = BTreeMap::new();
    for e in rt.take_events() {
        if !matches!(e.event, Event::Membrane { .. }) {
            events
                .entry(e.src.raw())
                .or_default()
                .push((e.at, format!("{:?}", e.event)));
        }
    }
    let actors: Vec<&NeuronActor> = net
        .neurons
        .iter()
        .map(|n| rt.actor(n.id()).expect("a neuron"))
        .collect();
    let now = rt.now();
    let neurons = actors.iter().map(|a| {
        let mut s = a.state_at(now);
        s.background = s.background.without_look();
        format!("{s:?}")
    });
    Outcome {
        events,
        neurons: neurons.collect(),
        synapses: actors.iter().map(|a| a.synapses.iter().collect()).collect(),
    }
}

fn same(a: &Outcome, b: &Outcome, what: &str) {
    for (neuron, events) in &a.events {
        let others = b.events.get(neuron).map_or(&[][..], Vec::as_slice);
        let first = (0..events.len().max(others.len())).find(|&k| events.get(k) != others.get(k));
        assert_eq!(
            first.map(|k| (events.get(k), others.get(k))),
            None,
            "{what}: neuron {neuron}"
        );
    }
    for (i, (a, b)) in a.neurons.iter().zip(&b.neurons).enumerate() {
        assert_eq!(a, b, "{what}: neuron {i}");
    }
    assert!(a == b, "{what}");
}

fn run(case: Case, stops: &[f64]) -> (Outcome, Stats) {
    let (mut rt, net) = network(case);
    // (A neuron that is watched does the same.)
    rt.observe(net.neurons[7].id(), case.by_actor);
    for &stop in stops {
        rt.run_until(ms(stop));
    }
    let stats = rt.stats();
    assert_eq!(stats.lookahead_violations, 0, "{case:?}");
    (outcome(&mut rt, &net), stats)
}

fn check(own_input: bool, jitter: bool) {
    let case = Case {
        by_actor: false,
        shards: 1,
        own_input,
        jitter,
    };
    let (expected, stats) = run(case, &[400.0]);
    let spikes: usize = expected.events.values().map(Vec::len).sum();
    assert!(spikes > 5_000 && stats.delivered > 30_000, "{spikes} events, {stats:?}");
    let often: Vec<f64> = (1..=250).map(|k| f64::from(k) * 1.437).chain([400.0]).collect();
    std::thread::scope(|s| {
        for (shards, stops) in [(1, &[400.0][..]), (4, &[400.0]), (3, &often)] {
            let expected = &expected;
            s.spawn(move || {
                let case = Case {
                    by_actor: true,
                    shards,
                    ..case
                };
                same(expected, &run(case, stops).0, &format!("{case:?}"));
            });
        }
    });
}

#[test]
fn with_input_as_messages() {
    check(false, false);
}

#[test]
fn with_input_they_draw_themselves() {
    check(true, false);
}

#[test]
fn with_jitter() {
    check(false, true);
    check(true, true);
}

/// A saved network goes on the same whichever way it ran before, and runs after.
#[test]
fn a_saved_network_can_go_on_either_way() {
    let case = Case {
        by_actor: false,
        shards: 2,
        own_input: true,
        jitter: false,
    };
    let (mut rt, net) = network(case);
    rt.run_until(ms(150.0));
    rt.take_events();
    rt.run_until(ms(300.0));
    let expected = outcome(&mut rt, &net);
    for before in [false, true] {
        let (mut rt, net) = network(Case {
            by_actor: before,
            ..case
        });
        rt.run_until(ms(150.0));
        rt.take_events();
        let saved = rt.snapshot(&snapshot_codec()).expect("a snapshot");
        rt.run_until(ms(300.0));
        same(
            &expected,
            &outcome(&mut rt, &net),
            &format!("saved on the way, by actor {before}"),
        );
        for after in [false, true] {
            let (mut rt, net) = network(Case {
                by_actor: after,
                shards: 3,
                ..case
            });
            rt.restore(&snapshot_codec(), &saved).expect("restored");
            rt.run_until(ms(300.0));
            same(
                &expected,
                &outcome(&mut rt, &net),
                &format!("by actor {before}, then {after}"),
            );
        }
    }
}

/// Where connections are too short for turns, neurons that draw their own input still wake in time.
#[test]
fn short_connections_added_on_the_way() {
    let results: Vec<Outcome> = [false, true]
        .into_iter()
        .map(|by_actor| {
            let (mut rt, net) = network(Case {
                by_actor,
                shards: 1,
                own_input: true,
                jitter: false,
            });
            rt.run_until(ms(100.0));
            let (pre, post) = (net.neurons[0].id(), net.neurons[1].id());
            let route = rt.actor::<NeuronActor>(pre).and_then(|a| a.out).expect("a route");
            let edge = tempo_runtime::RouteEdge {
                target: post,
                delay: SimDuration::from_micros(3),
                edge: tempo_runtime::EdgeIdx(0),
            };
            assert!(rt.change_route(route, tempo_runtime::TopologyOp::Connect(edge)));
            for k in 0..20 {
                rt.inject(
                    pre,
                    ms(110.0 + 5.0 * f64::from(k)),
                    NeuronMsg::External { mv: 30.0 }.into(),
                );
            }
            rt.run_until(ms(250.0));
            assert_eq!(rt.stats().lookahead_violations, 0);
            outcome(&mut rt, &net)
        })
        .collect();
    same(&results[0], &results[1], "a short connection");
}
