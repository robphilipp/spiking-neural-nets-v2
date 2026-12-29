//! Neuromodulation in running networks.

use spikes_network::{BuildOptions, Event, ModulatorMsg, NeuronActor, NeuronMsg, Runtime, build};
use tempo_runtime::{RuntimeConfig, SimDuration, SimTime};

fn ms(v: f64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis_f64(v))
}

fn runtime(shards: usize) -> Runtime {
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 1,
        shards,
        partitions: 4,
        min_remote_delay: Some(SimDuration::from_millis(1)),
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    rt
}

const REWARD: &str = "(
synapse_types=[
    (name=stdp_hard, release=(), learning=stdp_hard),
],
neurons=[
    (name=pre, threshold=5 mV, membrane_noise=0 mV, conduction_speed=10 m/s, position=[0, 0, 0]),
    (name=post, threshold=5 mV, membrane_noise=0 mV, receptors=[(modulator=dopamine, eligibility_time=1 s, learning_rate=1)], position=[100, 0, 0]),
],
connections=[
    (from=pre, to=post, type=stdp_hard, weight=1),
],
learning_rules=[
    (name=stdp_hard, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms),
],
modulators=[
    (name=dopamine, clearance_time=200 ms, latency=1 ms),
],
)";

/// Pairs pre before post, optionally releases dopamine at 100 ms, then fires pre again at 600 ms so the synapse
/// catches up. Returns the final weight.
fn reward_run(shards: usize, dopamine: bool) -> f32 {
    let mut rt = runtime(shards);
    let description = spikes_dna::parse(REWARD).unwrap();
    let net = build(&mut rt, &description, &BuildOptions::default());
    let (pre, post) = (net.neuron("pre").unwrap(), net.neuron("post").unwrap());
    let site = net.add_release_site(&mut rt, [50.0, 0.0, 0.0]);
    let da = net.modulator("dopamine").unwrap();
    rt.inject(pre.id(), ms(0.0), NeuronMsg::External { mv: 10.0 }.into()); // pre spikes at 2 ms (rise)
    rt.inject(post.id(), ms(3.0), NeuronMsg::External { mv: 10.0 }.into()); // post fires just after
    if dopamine {
        rt.inject(
            site.id(),
            ms(100.0),
            ModulatorMsg::Release { kind: da, amount: 1.0 }.into(),
        );
    }
    rt.inject(pre.id(), ms(600.0), NeuronMsg::External { mv: 10.0 }.into());
    rt.run_until(ms(700.0));
    assert_eq!(rt.stats().lookahead_violations, 0);
    rt.actor::<NeuronActor>(post.id())
        .unwrap()
        .synapses
        .get(0)
        .unwrap()
        .weight
}

#[test]
fn dopamine_turns_a_marked_synapse_into_learning() {
    assert_eq!(reward_run(1, false), 1.0, "STDP alone only marks the synapse");
    let rewarded = reward_run(1, true);
    assert!(rewarded > 1.0, "dopamine after the pairing strengthens it: {rewarded}");
    assert_eq!(reward_run(2, true), rewarded, "same result on two shards");
}

const DIRECT: &str = "(
neuron_types=[
    (name=neuron, threshold=5 mV, membrane_noise=0 mV, receptors=[(modulator=ach, direct_potential=6 mV)]),
],
neurons=[
    (name=near, type=neuron, position=[50, 0, 0]),
    (name=far, type=neuron, position=[500, 0, 0]),
    (name=deaf, threshold=5 mV, membrane_noise=0 mV, position=[60, 0, 0]),
],
modulators=[
    (name=ach, clearance_time=50 ms, reach=300 µm, speed=1 m/s, latency=1 ms),
],
)";

fn spike_times(rt: &mut Runtime, net: &spikes_network::Network) -> Vec<(String, f64)> {
    rt.take_events()
        .into_iter()
        .filter_map(|e| match e.event {
            Event::Spike { at } => Some((net.name(e.src)?.to_string(), at.since_start().as_millis_f64())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_direct_modulator_fires_neurons_it_reaches_on_arrival() {
    for shards in [1, 2] {
        let mut rt = runtime(shards);
        let net = build(&mut rt, &spikes_dna::parse(DIRECT).unwrap(), &BuildOptions::default());
        let site = net.add_release_site(&mut rt, [0.0, 0.0, 0.0]);
        let ach = net.modulator("ach").unwrap();
        rt.inject(
            site.id(),
            ms(10.0),
            ModulatorMsg::Release { kind: ach, amount: 1.0 }.into(),
        );
        rt.run_until(ms(100.0));
        // Released at 10 ms, latency 1 ms, 50 µm at 1 m/s = 50 µs: arrives at 11.05 ms, 6 mV ≥ 5 mV. "far" is beyond
        // the 300 µm reach; "deaf" has no receptor.
        let spikes = spike_times(&mut rt, &net);
        assert_eq!(spikes.len(), 1, "{shards} shards: {spikes:?}");
        assert_eq!(spikes[0].0, "near");
        assert!((spikes[0].1 - 11.05).abs() < 1e-9, "{}", spikes[0].1);
    }
}

const RELEASING_NEURON: &str = "(
neurons=[
    (name=cholinergic, threshold=5 mV, membrane_noise=0 mV, releases=(modulator=ach, amount=1), position=[0, 0, 0]),
    (name=target, threshold=5 mV, membrane_noise=0 mV, receptors=[(modulator=ach, direct_potential=6 mV)], position=[100, 0, 0]),
],
modulators=[
    (name=ach, clearance_time=50 ms, reach=300 µm, speed=1 m/s, latency=1 ms),
],
)";

#[test]
fn a_neuron_can_release_a_modulator_when_it_spikes() {
    let mut rt = runtime(1);
    let net = build(
        &mut rt,
        &spikes_dna::parse(RELEASING_NEURON).unwrap(),
        &BuildOptions::default(),
    );
    rt.inject(
        net.neuron("cholinergic").unwrap().id(),
        ms(0.0),
        NeuronMsg::External { mv: 10.0 }.into(),
    );
    rt.run_until(ms(50.0));
    let mut spikes = spike_times(&mut rt, &net);
    spikes.sort_by(|a, b| a.1.total_cmp(&b.1));
    // The cholinergic neuron spikes at 2 ms (its rise time) and releases then: arrival at 2 ms + 1 ms latency +
    // 100 µm at 1 m/s = 3.1 ms.
    assert_eq!(spikes.len(), 2, "{spikes:?}");
    assert_eq!(spikes[0], ("cholinergic".to_string(), 2.0));
    assert_eq!(spikes[1].0, "target");
    assert!((spikes[1].1 - 3.1).abs() < 1e-9, "{}", spikes[1].1);
}

const GATED: &str = "(
synapse_types=[
    (name=slow, release=(), learning=slow, weight=1, limits=(min=0, max=10)),
    (name=fast, release=(), learning=fast, weight=1, limits=(min=0, max=10)),
],
neurons=[
    (name=pre, threshold=5 mV, membrane_noise=0 mV, conduction_speed=10 m/s, position=[0, 0, 0]),
    (name=post, threshold=5 mV, membrane_noise=0 mV, position=[100, 0, 0],
        receptors=[(modulator=freeze, plasticity_gain=-1, rules=fast)]),
],
connections=[
    (from=pre, to=post, type=slow),
    (from=pre, to=post, type=fast),
],
learning_rules=[
    (name=slow, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms),
    (name=fast, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms),
],
modulators=[
    (name=freeze, clearance_time=200 ms, latency=1 ms),
],
)";

/// Pairs pre before post, with or without `freeze` present; returns the post's (slow, fast) weights.
fn gated_run(freeze: bool) -> (f32, f32) {
    let mut rt = runtime(1);
    let description = spikes_dna::parse(GATED).unwrap();
    let net = build(&mut rt, &description, &BuildOptions::default());
    let (pre, post) = (net.neuron("pre").unwrap(), net.neuron("post").unwrap());
    if freeze {
        let site = net.add_release_site(&mut rt, [100.0, 0.0, 0.0]);
        let m = net.modulator("freeze").unwrap();
        rt.inject(
            site.id(),
            ms(0.0),
            ModulatorMsg::Release { kind: m, amount: 5.0 }.into(),
        );
    }
    rt.inject(pre.id(), ms(5.0), NeuronMsg::External { mv: 10.0 }.into());
    rt.inject(post.id(), ms(8.0), NeuronMsg::External { mv: 10.0 }.into());
    rt.run_until(ms(50.0));
    let actor = rt.actor::<NeuronActor>(post.id()).unwrap();
    let mut weights: Vec<(u16, f32)> = actor.synapses.iter().map(|s| (s.params, s.weight)).collect();
    // The two connections have their own parameter sets: slow's comes first.
    weights.sort_by_key(|w| w.0);
    (weights[0].1, weights[1].1)
}

#[test]
fn a_receptor_that_names_a_rule_gates_only_that_rule() {
    let (slow, fast) = gated_run(false);
    assert!(
        slow > 1.0 && fast > 1.0,
        "both learn without the modulator: {slow}, {fast}"
    );
    let (slow, fast) = gated_run(true);
    assert!(slow > 1.0, "the slow rule isn't named, so it still learns: {slow}");
    assert_eq!(fast, 1.0, "the fast rule is frozen");
}

const FORGETTING: &str = "(
synapse_types=[
    (name=slow, release=(), learning=slow, weight=1, limits=(min=0, max=10), decay=(time=1 s)),
    (name=fast, release=(), learning=fast, weight=1, limits=(min=0, max=10), decay=(time=1 s)),
],
neurons=[
    (name=pre, threshold=5 mV, membrane_noise=0 mV, conduction_speed=10 m/s, position=[0, 0, 0]),
    (name=post, threshold=5 mV, membrane_noise=0 mV, position=[100, 0, 0],
        receptors=[(modulator=forget, decay_gain=1000, rules=fast)]),
],
connections=[
    (from=pre, to=post, type=slow),
    (from=pre, to=post, type=fast),
],
learning_rules=[
    (name=slow, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.2, potentiation_time=10 ms),
    (name=fast, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.2, potentiation_time=10 ms),
],
modulators=[
    (name=forget, clearance_time=20 ms, latency=1 ms),
],
)";

/// Pairs pre before post (both weights grow), releases `forget` at 30 ms or not, and brings the synapses up to date
/// with a pre spike at 300 ms; returns the post's (slow, fast) weights.
fn forgetting_run(forget: bool) -> (f32, f32) {
    let mut rt = runtime(1);
    let description = spikes_dna::parse(FORGETTING).unwrap();
    let net = build(&mut rt, &description, &BuildOptions::default());
    let (pre, post) = (net.neuron("pre").unwrap(), net.neuron("post").unwrap());
    rt.inject(pre.id(), ms(5.0), NeuronMsg::External { mv: 10.0 }.into());
    rt.inject(post.id(), ms(8.0), NeuronMsg::External { mv: 10.0 }.into());
    if forget {
        let site = net.add_release_site(&mut rt, [100.0, 0.0, 0.0]);
        let m = net.modulator("forget").unwrap();
        rt.inject(
            site.id(),
            ms(30.0),
            ModulatorMsg::Release { kind: m, amount: 5.0 }.into(),
        );
    }
    rt.inject(pre.id(), ms(300.0), NeuronMsg::External { mv: 10.0 }.into());
    rt.run_until(ms(400.0));
    let actor = rt.actor::<NeuronActor>(post.id()).unwrap();
    let mut weights: Vec<(u16, f32)> = actor.synapses.iter().map(|s| (s.params, s.weight)).collect();
    weights.sort_by_key(|w| w.0);
    (weights[0].1, weights[1].1)
}

#[test]
fn a_receptor_with_a_decay_gain_erases_only_its_rules_weights() {
    let (slow, fast) = forgetting_run(false);
    assert!(
        slow > 1.05 && fast > 1.05,
        "both learn, and decay slowly: {slow}, {fast}"
    );
    let (slow_forgot, fast_forgot) = forgetting_run(true);
    // 5 × 20 ms of concentration × 1000: the fast weight decays as if 100 s had passed.
    assert!(
        (fast_forgot - 1.0).abs() < 1e-4,
        "the fast weight is back at its start: {fast_forgot}"
    );
    assert_eq!(slow_forgot, slow, "the slow rule isn't named, so it decays as usual");
}
