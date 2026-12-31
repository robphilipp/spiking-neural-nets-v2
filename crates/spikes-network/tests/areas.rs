//! Networks that are divided by area (`placement=by_area`).

use std::collections::BTreeMap;

use spikes_dna::{NetworkDescription, Neurons, Placement, Places};
use spikes_network::{BuildOptions, Event, Network, NeuronActor, PoissonInput, Runtime, build, partitions};
use tempo_runtime::{NodePlacement, RuntimeConfig, SimDuration, SimTime};

fn text(more: &str) -> String {
    format!(
        "(placement=by_area, {more}
        neuron_types=[(name=cell, threshold=8 mV, membrane_noise=0 mV, refractory_period=3 ms, conduction_speed=0.3 m/s),
            (name=inh, extends=cell, inhibitory=true, conduction_speed=0.2 m/s)],
        neurons=[(name=one, type=cell, position=[100, 200, 3]), (name=two, type=inh, position=[700, 650, 3])],
        populations=[
            (name=exc, type=cell, count=2400, random=(box=(corner=[0, 0, 0], size=[1000, 900, 20]))),
            (name=inh, type=inh, count=600, random=(box=(corner=[0, 0, 0], size=[1000, 900, 20])), seed=2),
            (name=grid, type=cell, grid=(origin=[5, 5, 30], spacing=[25, 30, 10], shape=[38, 30, 1])),
            (name=row, type=cell, count=500, line=(from=[0, 0, 40], to=[1000, 900, 40])),
            (name=ball, type=cell, count=300, random=(ball=(center=[500, 500, 0], radius=80))),
            (name=pair, type=inh, positions=[(name=left, at=[5, 5, 5]), (name=right, at=[900, 5, 5])])],
        sets=[(name=some, members=[one, exc-7, exc-8, exc-1100, ball, grid-17, left])],
        connections=[
            (from=exc, to=[exc, inh], pattern=fan_in, count=40, within=150, weight=uniform(0, 0.6)),
            (from=inh, to=[exc, grid], pattern=random, probability=0.4, within=90, weight=normal(1, 0.5)),
            (from=[grid, one, two], to=ball, pattern=all_to_all, within=60, weight=0.3),
            (from=[two, grid], to=some, pattern=all_to_all, within=300, weight=0.1),
            (from=row, to=row, pattern=one_to_one, self=true, weight=0.2),
            (from=[row, exc], to=[pair, some], pattern=fan_in, count=70, weight=0.4),
            (from=some, to=row, pattern=random, probability=0.03, weight=0.4)])"
    )
}

/// The same network with every neuron's place in the file, and divided neuron by neuron.
fn listed(description: &NetworkDescription) -> NetworkDescription {
    let mut neurons = Neurons::new();
    description
        .neurons
        .listed()
        .iter()
        .for_each(|n| neurons.push(n.clone()));
    for p in description.neurons.populations() {
        let places = (p.first..p.first + p.count)
            .map(|i| description.neurons.place(i))
            .collect();
        neurons.push_population(
            p.name.into(),
            p.template.clone(),
            Places::Listed(places),
            p.names.map(Into::into),
        );
    }
    NetworkDescription {
        placement: Placement::ByNeuron,
        neurons,
        ..description.clone()
    }
}

fn built(description: &NetworkDescription, shards: usize, nodes: Vec<u32>, node: u32) -> (Runtime, Network) {
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 1,
        shards,
        by_actor: true,
        min_remote_delay: Some(SimDuration::from_micros(500)),
        partitions: partitions(description),
        cluster: (!nodes.is_empty()).then(|| NodePlacement {
            node,
            shards_per_node: vec![shards; nodes.len()],
            partitions_per_node: nodes,
        }),
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let options = BuildOptions {
        seed: 5,
        ..BuildOptions::default()
    };
    let net = build(&mut rt, description, &options);
    (rt, net)
}

/// The connections onto a node's neurons, by receiver and synapse: from whom, with which weight and delay.
type Connections = BTreeMap<(u32, u32), (u32, f32, u64)>;

fn connections(rt: &Runtime, net: &Network) -> Connections {
    let mut all = Connections::new();
    let index = |id| net.index(id).expect("a neuron");
    for (from, edge) in rt.edges_here() {
        let actor = rt.actor::<NeuronActor>(edge.target).expect("it's here");
        let weight = actor
            .synapses
            .iter()
            .nth(edge.edge.0 as usize)
            .expect("a synapse")
            .weight;
        assert_eq!(actor.pre.iter().nth(edge.edge.0 as usize), Some(from));
        let known = (index(from), weight, edge.delay.as_nanos());
        assert_eq!(all.insert((index(edge.target), edge.edge.0), known), None);
    }
    assert_eq!(all.len() as u64, net.synapse_count);
    all
}

/// However it's divided, a network has the same connections; and each node makes those onto its neurons.
#[test]
fn a_network_by_area_has_the_connections_that_its_neurons_places_give() {
    for more in [
        "",
        "wiring=by_position, shape=(tube=(points=[[-50, 450, 0], [500, 350, 0], [1050, 450, 0]], radius=900)),",
    ] {
        let by_area = spikes_dna::parse(&text(more)).unwrap();
        let by_neuron = listed(&by_area);
        let (rt, net) = built(&by_neuron, 1, Vec::new(), 0);
        let expected = connections(&rt, &net);
        assert!(expected.len() > 100_000, "{}", expected.len());

        let (rt, net) = built(&by_area, 3, Vec::new(), 0);
        assert!(connections(&rt, &net) == expected);
        for i in 0..net.ids.len() as u32 {
            let actor = rt.actor::<NeuronActor>(net.ids.at(i)).expect("a neuron");
            assert_eq!(actor.position, by_area.neurons.place(i));
            assert_eq!(net.name_of(i), by_neuron.neurons.get(i as usize).map(|n| n.id()));
        }

        let mut together = Connections::new();
        for node in 0..3 {
            let (rt, net) = built(&by_area, 1, vec![40, 1, 23], node);
            let own = connections(&rt, &net);
            assert!(!own.is_empty() && own.len() < expected.len());
            together.extend(own);
        }
        assert!(together == expected);
    }
}

/// Every neuron's spikes and the end weights, with noise and learning.
fn run(description: &NetworkDescription, shards: usize) -> (Vec<(u32, SimTime)>, Connections) {
    let (mut rt, net) = built(description, shards, Vec::new(), 0);
    let targets = (0..net.ids.len() as u32).step_by(3);
    rt.spawn(PoissonInput {
        rate_hz: 60_000.0,
        targets: targets.map(|i| spikes_network::NeuronRef::new(net.ids.at(i))).collect(),
        mv: 6.0,
        delay: SimDuration::from_millis(1),
        start: SimTime::ZERO,
        until: SimTime::from_nanos(60_000_000),
    });
    rt.run_until(SimTime::from_nanos(80_000_000));
    let mut spikes: Vec<(u32, SimTime)> = (rt.take_events().iter())
        .filter_map(|e| match e.event {
            Event::Spike { at } => Some((net.index(e.src)?, at)),
            _ => None,
        })
        .collect();
    spikes.sort_unstable();
    (spikes, connections(&rt, &net))
}

#[test]
fn a_network_by_area_runs_the_same_on_any_number_of_shards() {
    let noisy = text("").replacen("membrane_noise=0 mV", "membrane_noise=0.2 mV", 1);
    let description = spikes_dna::parse(&noisy).unwrap();
    let expected = run(&description, 1);
    assert!(expected.0.len() > 2_000, "{}", expected.0.len());
    for shards in [2, 5] {
        assert!(run(&description, shards) == expected, "{shards} shards");
    }
}

/// One small part of a billion neurons takes no longer than of a few: nobody goes through all of them.
#[test]
fn a_part_of_a_billion_neurons_is_built_at_once() {
    let description = spikes_dna::parse(
        "(placement=by_area, populations=[
            (name=exc, count=8e8, random=(box=(corner=[0, 0, 0], size=[1e5, 1e5, 100]))),
            (name=grid, grid=(spacing=[1000, 1000, 1], shape=[100, 100, 1]))],
        connections=[(from=[exc, grid], to=exc, pattern=fan_in, count=5, within=100, weight=1)])",
    )
    .unwrap();
    let partitions = partitions(&description);
    assert_eq!(partitions, 50_048);
    let (rt, net) = built(&description, 1, vec![25_000, 1, partitions - 25_001], 1);
    let made = connections(&rt, &net);
    let receivers = made.iter().filter(|((_, synapse), _)| *synapse == 0).count();
    assert!((14_000..18_000).contains(&receivers), "{receivers}");
    assert_eq!(made.len(), 5 * receivers);
    for (&(to, _), &(from, _, _)) in made.iter().step_by(100) {
        let (a, b) = (description.neurons.place(from), description.neurons.place(to));
        assert!((0..3).map(|d| (a[d] - b[d]).powi(2)).sum::<f64>().sqrt() <= 100.0);
    }
}
