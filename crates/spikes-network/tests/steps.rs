//! Neurons computed together in steps of time: the same results however the work is shared out and wherever runs stop, as
//! many spikes as event by event, and a word about what can't be computed so.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use spikes_model::Synapse;
use spikes_network::{
    BackgroundInput, BuildOptions, Event, Network, NeuronActor, NeuronMsg, PoissonInput, Runtime, SimMsg, build,
    direct_delay,
};
use tempo_runtime::{Emitted, RuntimeConfig, SimDuration, SimTime, Visit};

/// A cortical sheet with all that the big ones have: slow currents with a gate, unreliable transmission, three ways to
/// learn, adaptation, moving thresholds, and cells without input from outside.
const SHEET: &str = "(
neuron_types=[
    (name=exc, leak_reversal=-70 mV, threshold=-52 mV, membrane_noise=0 mV, reset_potential=-60 mV,
        resting_potential=-90 mV, decay_time=20 ms, refractory_period=2 ms, excitatory_reversal=0 mV,
        inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s, spike_potential=1 mV,
        adaptation=(amount=20 mV, time=100 ms)),
    (name=inh, inhibitory=true, leak_reversal=-70 mV, threshold=-52 mV, membrane_noise=0 mV, reset_potential=-60 mV,
        resting_potential=-90 mV, decay_time=10 ms, refractory_period=1 ms, excitatory_reversal=0 mV,
        inhibitory_reversal=-80 mV, conduction_speed=0.3 m/s, spike_potential=2 mV),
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
        homeostasis=(target_rate=5 Hz, strength=0.05, window=1 s, min_shift=-10 mV, max_shift=10 mV)),
    (name=follower, type=exc, count=50, threshold=-58 mV, random=(box=(corner=[0, 0, 0], size=[500, 500, 100]))),
    (name=inh, type=inh, count=50, random=(box=(corner=[0, 0, 0], size=[500, 500, 100])), seed=2),
],
connections=[
    (from=driven, to=driven, pattern=fan_in, count=30, type=slow),
    (from=driven, to=follower, pattern=fan_in, count=40, type=slow),
    (from=driven, to=follower, pattern=fan_in, count=40, type=quick),
    (from=follower, to=driven, pattern=fan_in, count=10, type=quick),
    (from=driven, to=inh, pattern=fan_in, count=40, type=quick),
    (from=inh, to=driven, pattern=fan_in, count=10, type=calm),
    (from=inh, to=follower, pattern=fan_in, count=5, type=calm),
],
)";

fn ms(v: f64) -> SimTime {
    SimTime::ZERO + SimDuration::from_millis_f64(v)
}

/// The network in steps of so many µs (0: each event at its own time), with random input of all kinds.
fn network(text: &str, step_us: u64, shards: usize, seed: u64) -> (Runtime, Network) {
    let description = spikes_dna::parse(text).expect("a network");
    let mut rt = Runtime::new(RuntimeConfig {
        seed,
        shards,
        by_actor: true,
        min_remote_delay: Some(direct_delay(&description)),
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let options = BuildOptions {
        seed: 3,
        time_step: (step_us > 0).then(|| SimDuration::from_micros(step_us)),
        ..BuildOptions::default()
    };
    let net = build(&mut rt, &description, &options);
    let delay = SimDuration::from_millis(1);
    for (prefix, hz, mv, until) in [
        ("driven", 2_500.0_f32, 0.35, SimTime::MAX),
        ("inh", 4_000.0, 0.35, SimTime::MAX),
        // (For a while, some get more of it.)
        ("driven-1", 500.0, 0.3, ms(210.0)),
        ("follower-1", 1_500.0, 0.35, ms(170.0)),
    ] {
        rt.spawn(BackgroundInput {
            hz,
            targets: net.matching(|name| name.starts_with(prefix)),
            mv,
            delay,
            start: if until < SimTime::MAX { ms(60.3) } else { SimTime::ZERO },
            until,
        });
    }
    // (And some comes as messages.)
    rt.spawn(PoissonInput {
        rate_hz: 300.0,
        targets: net.matching(|name| name.starts_with("driven-2")),
        mv: 3.0,
        delay,
        start: SimTime::ZERO,
        until: SimTime::MAX,
    });
    (rt, net)
}

/// All that can be seen of a run, apart from potentials.
#[derive(Debug, PartialEq)]
struct Outcome {
    /// Spikes and changes of weights: for each neuron, in order.
    events: BTreeMap<u64, Vec<(SimTime, String)>>,
    synapses: Vec<Vec<Synapse>>,
    /// Each neuron's state.
    neurons: Vec<String>,
}

fn outcome(rt: &mut Runtime, net: &Network) -> Outcome {
    let mut events: BTreeMap<u64, Vec<(SimTime, String)>> = BTreeMap::new();
    for e in rt.take_events() {
        if !matches!(e.event, Event::Membrane { .. }) {
            let own = events.entry(e.src.raw()).or_default();
            own.push((e.at, format!("{:?}", e.event)));
        }
    }
    let actors: Vec<&NeuronActor> = net.ids.iter().map(|id| rt.actor(id).expect("a neuron")).collect();
    // (What random input comes next is another draw after each stop: it isn't used in steps.)
    let neurons = actors.iter().map(|a| {
        let mut state = a.state.clone();
        state.background = Default::default();
        format!("{state:?}")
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
        let first = first.map(|k| (events.get(k), others.get(k)));
        assert_eq!(first, None, "{what}: neuron {neuron}");
    }
    for (i, (a, b)) in a.neurons.iter().zip(&b.neurons).enumerate() {
        assert_eq!(a, b, "{what}: neuron {i}");
    }
    assert!(a == b, "{what}");
}

fn spikes(events: &[Emitted<Event>]) -> usize {
    events.iter().filter(|e| matches!(e.event, Event::Spike { .. })).count()
}

#[test]
fn results_are_the_same_on_any_number_of_shards_and_with_stops() {
    let run = |shards, stops: &[f64]| {
        let (mut rt, net) = network(SHEET, 100, shards, 3);
        assert_eq!(
            (net.time_step, &net.not_in_steps),
            (Some(SimDuration::from_micros(100)), &None)
        );
        for &stop in stops {
            rt.run_until(ms(stop));
        }
        assert_eq!(rt.stats().lookahead_violations, 0);
        outcome(&mut rt, &net)
    };
    let expected = run(1, &[400.0]);
    let kinds = |what: &str| {
        let events = expected.events.values().flatten();
        events.filter(|(_, e)| e.starts_with(what)).count()
    };
    assert!(
        kinds("Spike") > 500 && kinds("Weight") > 10_000,
        "{} {}",
        kinds("Spike"),
        kinds("Weight")
    );
    let often: Vec<f64> = (1..=250).map(|k| f64::from(k) * 1.437).chain([400.0]).collect();
    std::thread::scope(|s| {
        for (shards, stops) in [(2, &[400.0][..]), (4, &[400.0]), (3, &often), (1, &often)] {
            let (run, expected) = (&run, &expected);
            s.spawn(move || {
                let what = format!("{shards} shards, {} stops", stops.len());
                same(expected, &run(shards, stops), &what);
            });
        }
    });
}

/// Steps of any length give as many spikes as events at their own times: over many seeds, as each run is another.
#[test]
fn neurons_spike_as_often_as_event_by_event() {
    const SEEDS: u64 = 120;
    let rates = |step_us| {
        let mut rates = [0.0; 3];
        for seed in 1..=SEEDS {
            let (mut rt, net) = network(SHEET, step_us, 1, seed);
            assert_eq!(net.time_step.is_some(), step_us > 0, "{:?}", net.not_in_steps);
            rt.run_until(ms(700.0));
            for e in rt.take_events() {
                if matches!(e.event, Event::Spike { .. }) {
                    // (Populations of 150, 50 and 50.)
                    let i = net.index(e.src).expect("a neuron") as usize;
                    let (k, n) = if i < 150 { (0, 150.0) } else { ((i - 100) / 50, 50.0) };
                    rates[k] += 1.0 / n / 0.7 / SEEDS as f64;
                }
            }
        }
        rates
    };
    let steps = [0, 50, 100, 125, 330];
    let all: Vec<[f64; 3]> = std::thread::scope(|s| {
        let rates = &rates;
        let threads = steps.map(|step| s.spawn(move || rates(step)));
        threads.into_iter().map(|t| t.join().expect("it runs")).collect()
    });
    for (step, rates) in steps.iter().zip(&all) {
        println!("{step} µs: {rates:.3?} Hz");
        for (rate, exact) in rates.iter().zip(&all[0]) {
            // (Each is known to about 3 %.)
            let most = if *step > 200 { 0.2 } else { 0.1 };
            assert!(
                (rate / exact - 1.0).abs() < most,
                "{step} µs: {rates:?}, exact {:?}",
                all[0]
            );
        }
    }
}

/// A neuron's potential can be watched, which changes nothing.
#[test]
fn a_watched_neuron_tells_its_potential_at_each_step() {
    let run = |watched: bool| {
        let (mut rt, net) = network(SHEET, 100, 2, 3);
        let (one, other) = (net.ids.at(7), net.ids.at(210));
        rt.run_until(ms(50.0));
        rt.take_events();
        if watched {
            rt.observe(one, true);
            rt.observe(other, true);
        }
        rt.run_until(ms(150.0));
        let events = rt.take_events();
        for id in [one, other] {
            let of = events.iter().filter(|e| e.src == id);
            let potentials = of.filter_map(|e| match e.event {
                Event::Membrane { mv } => Some((e.at, mv)),
                _ => None,
            });
            let potentials: Vec<_> = potentials.collect();
            assert_eq!(potentials.len(), if watched { 1_000 } else { 0 });
            for (k, (at, mv)) in potentials.iter().enumerate() {
                assert_eq!(*at, ms(50.0 + k as f64 * 0.1));
                assert!((-90.0..0.0).contains(mv), "{mv}");
            }
        }
        rt.observe(one, false);
        rt.run_until(ms(300.0));
        (spikes(&events), outcome(&mut rt, &net))
    };
    let (plain, watched) = (run(false), run(true));
    assert_eq!(plain.0, watched.0);
    same(&plain.1, &watched.1, "watched");
}

/// What is changed between runs, or comes from outside, counts.
#[test]
fn changes_between_runs_count() {
    let run = |shards| {
        let (mut rt, net) = network(SHEET, 100, shards, 3);
        rt.run_until(ms(100.0));
        let strong = net.ids.at(3);
        let neuron: &mut NeuronActor = rt.actor_mut(strong).expect("a neuron");
        neuron.state.u = -60.0;
        neuron.state.h = 1.0;
        for k in 0..10 {
            let at = ms(110.0 + 5.0 * f64::from(k));
            rt.inject(strong, at, NeuronMsg::External { mv: 40.0 }.into());
        }
        rt.take_events();
        rt.run_until(ms(160.0));
        let events = rt.take_events();
        let own: Vec<SimTime> = events
            .iter()
            .filter(|e| e.src == strong)
            .filter_map(|e| match e.event {
                Event::Spike { at } => Some(at),
                _ => None,
            })
            .collect();
        for k in 0..10 {
            let at = ms(110.0 + 5.0 * f64::from(k));
            let near = own
                .iter()
                .any(|&s| s >= at && s.saturating_duration_since(at) < SimDuration::from_millis(1));
            assert!(near, "{at}: {own:?}");
        }
        outcome(&mut rt, &net)
    };
    same(&run(1), &run(3), "changed on the way");
}

/// Neurons can be looked at during a run, which changes nothing. After it, nothing is kept twice.
#[test]
fn looks_during_a_run_change_nothing() {
    let undisturbed = {
        let (mut rt, net) = network(SHEET, 100, 2, 3);
        rt.run_until(ms(100.0));
        outcome(&mut rt, &net)
    };
    let (mut rt, net) = network(SHEET, 100, 2, 3);
    rt.run_until(ms(1.0));
    let (memory, control) = (rt.memory_bytes(), rt.control());
    let running = AtomicBool::new(true);
    let looks = std::thread::scope(|scope| {
        let looker = scope.spawn(|| {
            let mut looks: Vec<f32> = Vec::new();
            while running.load(Ordering::Relaxed) {
                let shards = control.visit(|visit: &mut Visit<'_, NeuronActor, SimMsg, Event>| {
                    let mut sum = 0.0;
                    visit.each(|neuron, _| sum += neuron.synapses.weights().sum::<f32>());
                    sum
                });
                let sums = shards
                    .into_iter()
                    .map(|s| s.wait_timeout(Duration::from_millis(100))?.ok());
                looks.extend(sums.sum::<Option<f32>>());
            }
            looks
        });
        rt.clock().set_time_factor(1.0);
        rt.run_until(ms(100.0));
        running.store(false, Ordering::Relaxed);
        looker.join().expect("it looks")
    });
    assert!(looks.windows(2).any(|w| w[0] != w[1]), "it learns: {looks:?}");
    same(&undisturbed, &outcome(&mut rt, &net), "looked at");
    assert_eq!(rt.memory_bytes(), memory);
}

/// Learning can be switched off for a while; and weights that nobody wants to hear of aren't told.
#[test]
fn a_network_that_does_not_learn_keeps_its_weights() {
    let description = spikes_dna::parse(SHEET).expect("a network");
    for (freeze_plasticity, record_weights) in [(true, true), (false, false)] {
        let mut rt = Runtime::new(RuntimeConfig {
            by_actor: true,
            ..RuntimeConfig::default()
        });
        rt.buffer_events();
        let options = BuildOptions {
            freeze_plasticity,
            record_weights,
            time_step: Some(SimDuration::from_micros(100)),
            ..BuildOptions::default()
        };
        let net = build(&mut rt, &description, &options);
        rt.spawn(BackgroundInput {
            hz: 4_000.0,
            targets: net.matching(|_| true),
            mv: 0.5,
            delay: SimDuration::from_millis(1),
            start: SimTime::ZERO,
            until: SimTime::MAX,
        });
        let weights = |rt: &Runtime| -> Vec<f32> {
            let neurons = net.ids.iter().map(|id| rt.actor::<NeuronActor>(id).expect("a neuron"));
            neurons.flat_map(|n| n.synapses.iter().map(|s| s.weight)).collect()
        };
        let before = weights(&rt);
        rt.run_until(ms(200.0));
        let events = rt.take_events();
        assert!(spikes(&events) > 500);
        assert!(!events.iter().any(|e| matches!(e.event, Event::Weight { .. })));
        assert_eq!(before == weights(&rt), freeze_plasticity);
    }
}

/// Each part that can't be computed in steps is named, and the network then runs as without them.
#[test]
fn what_can_not_be_computed_in_steps_is_told() {
    let changed = |from: &str, to: &str| {
        assert!(SHEET.contains(from), "{from}");
        SHEET.replacen(from, to, 1)
    };
    let cases = [
        (
            changed("(name=inh, type=inh,", "(name=inh, type=inh, membrane_noise=0.1 mV,"),
            100,
            "'inh' has membrane noise",
        ),
        (
            changed(
                "spike_potential=2 mV)",
                "spike_potential=2 mV, dynamics=bistable_integrator)",
            ),
            100,
            "'inh' has bistable integrators",
        ),
        (
            changed("refractory_period=1 ms", "refractory_period=0.15 ms"),
            100,
            "'inh' has a refractory period of 0.15 ms, and it takes 0.2 ms (the rise time and 2 steps)",
        ),
        (
            changed("learning=pairs)", "learning=pairs, weight_noise=0.1)"),
            100,
            "the connections from 'driven' to 'follower' have weight noise",
        ),
        (SHEET.to_string(), 600, "a connection takes only 576.919 µs"),
    ];
    for (text, step_us, why) in cases {
        let (mut rt, net) = network(&text, step_us, 2, 3);
        assert_eq!((net.time_step, net.not_in_steps.as_deref()), (None, Some(why)));
        rt.run_until(ms(100.0));
        let (mut plain, other) = network(&text, 0, 2, 3);
        assert_eq!((other.time_step, &other.not_in_steps), (None, &None));
        plain.run_until(ms(100.0));
        same(&outcome(&mut plain, &other), &outcome(&mut rt, &net), why);
    }
}
