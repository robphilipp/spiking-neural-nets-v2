//! The description language: the test networks, types and overrides, placements, sets, connections, synapse
//! types, nodes, and error reporting (see docs/plans/dna/README.md).

use std::path::Path;

use spikes_dna::{Pattern, WeightSpec, parse};
use spikes_model::{LearningRule, NeuronKind, Sign, Stickiness, WeightDecay, WeightLimit};

fn network_file(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn every_test_network_and_example_parses() {
    let mut failures = Vec::new();
    let mut count = 0;
    for dir in ["networks", "examples"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data").join(dir);
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "boo"))
            .collect();
        files.sort();
        for file in &files {
            count += 1;
            if let Err(errors) = parse(&std::fs::read_to_string(file).unwrap()) {
                failures.push(format!(
                    "{}:\n  {}",
                    file.display(),
                    errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n  ")
                ));
            }
        }
    }
    assert!(count >= 28, "{count} files");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_ring_has_its_types_positions_and_connections() {
    let d = parse(&network_file("networks/ring.boo")).unwrap();
    assert_eq!(d.neurons.len(), 25);
    let n = d.neuron("hidden-205").unwrap();
    assert_eq!(n.params().threshold_mv, 5.0);
    let [x, y, z] = n.location_um();
    assert!(
        close(x, 40.0 * 2.1f64.cos()) && close(y, 40.0 * 2.1f64.sin()) && close(z, 40.0),
        "{x} {y} {z}"
    );
    assert_eq!(d.neuron("hidden-401").unwrap().params().decay_ms, 2400.0);
    // Five all-to-all connections of 5 × 5.
    assert_eq!(d.connections.len(), 5);
    assert!(
        d.connections
            .iter()
            .all(|c| c.pattern == Pattern::AllToAll && c.from.len() == 5 && c.to.len() == 5)
    );
    let s = &d.connections[0].synapse;
    assert_eq!(s.weight, WeightSpec::Fixed(1.5));
    assert_eq!(s.limit, WeightLimit::Bounded { lower: 0.0, upper: 5.0 });
    assert_eq!(s.decay, WeightDecay::Exponential { tau_ms: 10_000.0 });
    assert!(
        s.release.is_some(),
        "migrated from the old form, which released stochastically by default"
    );
    assert_eq!(s.learning, "stdp");
    assert!(matches!(d.learning["stdp"], LearningRule::HardLimit(_)));
    assert_eq!(d.stickiness["sig"], Stickiness::Sigmoid { tau_ms: 10_000.0 });
}

const TYPES: &str = "(
neuron_types=[
    (name=base, threshold=5 mV, decay_time=20 ms, conduction_speed=1 m/s),
    (name=inhibitory_cell, extends=base, inhibitory=true, threshold=8 mV),
    (name=burster, dynamics=bistable_integrator, tonic_on_threshold=12 mV, tonic_rate=50 Hz),
],
neurons=[
    (name=a, type=base, position=[0, 0, 0]),
    (name=b, type=inhibitory_cell, position=(r=10, phi=90 deg, z=5), decay_time=50 ms),
    (name=c, type=burster, position=(r=10, theta=90 deg, phi=0)),
    (name=d, position=[1 mm, 0, 0]),
],
)";

#[test]
fn types_extend_and_are_overridden() {
    let d = parse(TYPES).unwrap();
    let a = d.neuron("a").unwrap();
    assert_eq!(a.params().threshold_mv, 5.0);
    assert!(!a.inhibitory());
    let b = d.neuron("b").unwrap();
    assert_eq!(b.params().threshold_mv, 8.0, "its type's own setting over the base's");
    assert_eq!(b.params().decay_ms, 50.0, "its own setting over its type's");
    assert_eq!(b.conduction_m_per_s(), 1.0, "from the base type");
    assert!(b.inhibitory());
    let [x, y, z] = b.location_um();
    assert!(close(x, 0.0) && close(y, 10.0) && close(z, 5.0), "{x} {y} {z}");
    let c = d.neuron("c").unwrap();
    assert!(matches!(c.params().kind, NeuronKind::BistableIntegrator { tonic_rate_hz, .. } if tonic_rate_hz == 50.0));
    assert_eq!(c.params().threshold_mv, 12.0);
    let [x, _, z] = c.location_um();
    assert!(close(x, 10.0) && close(z, 0.0));
    let n = d.neuron("d").unwrap();
    assert_eq!(n.location_um(), [1000.0, 0.0, 0.0]);
    assert_eq!(n.params().threshold_mv, 10.0, "the default");
}

const POPULATIONS: &str = "(
neuron_types=[(name=cell, threshold=5 mV)],
populations=[
    (name=row, type=cell, count=5, line=(from=[0, 0, 0], to=[40, 0, 0])),
    (name=circle, type=cell, count=4, ring=(center=[0, 0, 10], radius=20)),
    (name=sheet, type=cell, grid=(origin=[0, 0, 0], spacing=[10, 10, 1], shape=[3, 2, 1])),
    (name=cloud, type=cell, count=50, random=(ball=(center=[0, 0, 0], radius=100)), seed=3),
    (name=slab, count=40, random=(box=(corner=[0, 0, 0], size=[100, 100, 10]))),
    (name=named, positions=[(name=left, at=[-5, 0, 0]), (name=right, at=[5, 0, 0])]),
    (name=points, positions=[[1, 2, 3], [4, 5, 6]]),
],
sets=[(name=edges, members=[row-0, row-4, left])],
)";

#[test]
fn populations_are_placed_and_named() {
    let d = parse(POPULATIONS).unwrap();
    assert_eq!(d.neurons.len(), 5 + 4 + 6 + 50 + 40 + 2 + 2);
    assert_eq!(d.neuron("row-2").unwrap().location_um(), [20.0, 0.0, 0.0]);
    let q = d.neuron("circle-1").unwrap().location_um();
    assert!(close(q[0], 0.0) && close(q[1], 20.0) && close(q[2], 10.0), "{q:?}");
    assert_eq!(
        d.neuron("sheet-4").unwrap().location_um(),
        [10.0, 10.0, 0.0],
        "x fastest"
    );
    for i in 0..50 {
        let p = d.neuron(&format!("cloud-{i}")).unwrap().location_um();
        assert!(p.iter().map(|v| v * v).sum::<f64>().sqrt() <= 100.0);
    }
    assert_eq!(d.neuron("right").unwrap().location_um(), [5.0, 0.0, 0.0]);
    assert!(d.neuron("named-0").is_none(), "named neurons go by their names");
    assert_eq!(d.neuron("points-1").unwrap().location_um(), [4.0, 5.0, 6.0]);
    assert_eq!(d.neuron("row-0").unwrap().params().threshold_mv, 5.0);
    assert_eq!(d.members("sheet").unwrap().len(), 6);
    let edges = d.members("edges").unwrap();
    assert_eq!(edges.len(), 3);
    // The same file places them the same way.
    assert_eq!(parse(POPULATIONS).unwrap().neurons, d.neurons);
}

/// Placed by area, only neurons at random in a box are elsewhere; and no neuron's place takes memory if a formula gives it.
#[test]
fn placed_by_area_only_random_neurons_in_a_box_move() {
    let by_neuron = parse(POPULATIONS).unwrap();
    let by_area = parse(&POPULATIONS.replacen('(', "(placement=by_area,", 1)).unwrap();
    let mut moved = 0;
    for (a, b) in by_neuron.neurons.iter().zip(by_area.neurons.iter()) {
        assert_eq!(a.id(), b.id());
        if a.population() == Some("slab") {
            moved += usize::from(a.location_um() != b.location_um());
            let inside = b
                .location_um()
                .iter()
                .zip([100.0, 100.0, 10.0])
                .all(|(v, size)| (0.0..=size).contains(v));
            assert!(inside, "{b:?}");
        } else {
            assert_eq!(a.location_um(), b.location_um(), "{}", a.id());
        }
    }
    assert_eq!(moved, 40);

    let large = parse(
        "(placement=by_area, populations=[
            (name=sheet, grid=(spacing=[10, 10, 1], shape=[30000, 30000, 1])),
            (name=slab, count=3e9, random=(box=(corner=[0, 0, 0], size=[1e6, 1e6, 100])), seed=5),
            (name=row, count=1e8, line=(from=[0, 0, 0], to=[1e6, 0, 0]))],
        connections=[(from=[sheet, slab], to=slab, pattern=fan_in, count=10, within=100, weight=1)])",
    )
    .unwrap();
    assert_eq!(large.neurons.len(), 4_000_000_000);
    let last = large.neuron("sheet-899999999").unwrap().location_um();
    assert_eq!(last, [299_990.0, 299_990.0, 0.0]);
    let i = large.neurons.names().index("slab-2999999999").unwrap();
    assert_eq!(large.neurons.get(i as usize).unwrap().id(), "slab-2999999999");
    let areas = [
        ([500.0, 500.0, 0.0], [600.0, 600.0, 100.0]),
        ([550.0, 500.0, 0.0], [610.0, 600.0, 100.0]),
    ];
    let near = large.neurons.around(&large.connections[0].from, &areas);
    assert_eq!(near, near.ascending());
    assert!((30..2_000).contains(&near.len()), "{}", near.len());
    assert_eq!(large.connection_keys().len(), 1);
    assert_eq!(large.neurons.corners().unwrap().1, [1e6, 1e6, 100.0]);
}

/// The key of a connection doesn't depend on where it or its neurons are in the file.
#[test]
fn the_keys_of_connections_stay_when_others_are_added() {
    for placement in ["by_neuron", "by_area"] {
        let keys = |before: &str, from: &str| {
            let text = format!(
                "(placement={placement}, neurons=[{before}(name=one, position=[0, 0, 0])], populations=[
                    (name=a, count=100, line=(from=[0, 0, 0], to=[90, 0, 0])),
                    (name=b, positions=[(name=left, at=[-5, 0, 0]), (name=right, at=[5, 0, 0])])],
                sets=[(name=some, members=[a-3, a-4, a-5, left, one])],
                connections=[(from={from}, to=b, weight=1)])"
            );
            parse(&text).unwrap().connection_keys()[0]
        };
        let more = "(name=another, position=[1, 1, 1]), ";
        let all = [
            "a",
            "b",
            "one",
            "some",
            "[a, b]",
            "[b, a]",
            "[one, some]",
            "a-0",
            "a-99",
            "left",
        ];
        for from in all {
            assert_eq!(keys("", from), keys(more, from), "{from}");
        }
        let different: std::collections::HashSet<u64> = all.iter().map(|from| keys("", from)).collect();
        assert_eq!(different.len(), all.len(), "{placement}");
    }
}

#[test]
fn placed_by_area_no_neuron_is_pinned_to_a_machine() {
    let text = |placement: &str| {
        format!(
            "(placement={placement}, nodes=[(name=helper)], neurons=[(name=one, position=[0, 0, 0])],
            populations=[(name=a, node=helper, count=100, line=(from=[0, 0, 0], to=[90, 0, 0]))],
            sets=[(name=some, members=[one], node=main)])"
        )
    };
    parse(&text("by_neuron")).unwrap();
    let errors = parse(&text("by_area")).unwrap_err();
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(
        errors.iter().all(|e| e.message.contains("different shares")),
        "{errors:?}"
    );
    // Only a large network placed by area can have that many neurons.
    let many = |placement: &str, count: &str| {
        parse(&format!(
            "(placement={placement}, populations=[
                (name=a, count={count}, line=(from=[0, 0, 0], to=[90, 0, 0])),
                (name=b, count={count}, random=(box=(corner=[0, 0, 0], size=[1, 1, 1])))])"
        ))
    };
    assert!(many("by_neuron", "2e8").unwrap_err()[0].message.contains("1e8"));
    assert_eq!(many("by_area", "2e9").unwrap().neurons.len(), 4_000_000_000);
    let errors = many("by_area", "3e9").unwrap_err();
    assert!(
        errors[0].message.contains("at most 4,294,967,294 neurons"),
        "{errors:?}"
    );
}

const CONNECTIONS: &str = "(
learning_rules=[(name=stdp, rule=stdp_hard, depression=0.01, depression_time=20 ms, potentiation=0.02, potentiation_time=20 ms)],
stickiness=[(name=sticky, time=1 s)],
synapse_types=[
    (name=plastic, weight=uniform(0.2, 0.6), learning=stdp, limits=(min=0, max=2), decay=(time=1 s), release=()),
    (name=strong, extends=plastic, weight=2, stickiness=sticky),
    (name=inhibitory_synapse, weight=normal(1, 0.1), sign=inhibitory, delay=1 ms),
],
populations=[
    (name=a, count=10, line=(from=[0, 0, 0], to=[90, 0, 0])),
    (name=b, count=10, line=(from=[0, 10, 0], to=[90, 10, 0])),
],
sets=[(name=firsts, members=[a-0, b-0])],
connections=[
    (from=a, to=b, type=plastic),
    (from=a, to=b, pattern=one_to_one, type=strong, limits=(min=0, max=9)),
    (from=a, to=b, pattern=fan_in, count=3, within=50 µm, type=inhibitory_synapse, self=true),
    (from=[a, b], to=firsts, pattern=random, probability=0.5, weight=1),
],
)";

#[test]
fn connections_take_patterns_types_and_overrides() {
    let d = parse(CONNECTIONS).unwrap();
    let [all, one, fan, random] = &d.connections[..] else {
        panic!("{:?}", d.connections.len())
    };
    assert_eq!(all.pattern, Pattern::AllToAll);
    assert_eq!((all.from.len(), all.to.len()), (10, 10));
    assert_eq!(all.synapse.weight, WeightSpec::Uniform { low: 0.2, high: 0.6 });
    assert_eq!(all.synapse.learning, "stdp");
    assert_eq!(all.synapse.delay_ms, 0.5, "the default synaptic delay");
    assert!(all.synapse.sign.is_none(), "from the sender");

    assert_eq!(one.pattern, Pattern::OneToOne);
    assert_eq!(
        one.synapse.weight,
        WeightSpec::Fixed(2.0),
        "the type's own over its base's"
    );
    assert_eq!(one.synapse.stickiness, "sticky");
    assert_eq!(one.synapse.learning, "stdp", "from the base type");
    assert_eq!(
        one.synapse.limit,
        WeightLimit::Bounded { lower: 0.0, upper: 9.0 },
        "the connection's own limits replace the type's whole"
    );
    assert_eq!(one.synapse.decay, WeightDecay::Exponential { tau_ms: 1000.0 });

    assert_eq!(fan.pattern, Pattern::FanIn(3));
    assert_eq!(fan.within_um, Some(50.0));
    assert!(fan.autapses);
    assert_eq!(fan.synapse.sign, Some(Sign::Inhibitory));
    assert_eq!(fan.synapse.weight, WeightSpec::Normal { mean: 1.0, sd: 0.1 });
    assert_eq!(fan.synapse.delay_ms, 1.0);
    assert!(fan.synapse.release.is_none(), "release is off unless asked for");

    assert_eq!(random.pattern, Pattern::Random(0.5));
    assert_eq!(random.from.len(), 20);
    assert_eq!(random.to.len(), 2);
    assert_eq!(
        random.synapse.decay,
        WeightDecay::None,
        "a connection without a type: plain"
    );
}

const NODES: &str = "(
nodes=[(name=camera), (name=cortex)],
neurons=[(name=eye, position=[0, 0, 0], node=camera), (name=free, position=[1, 0, 0])],
populations=[
    (name=v1, count=4, line=(from=[0, 0, 0], to=[30, 0, 0]), node=cortex),
    (name=rest, count=3, line=(from=[0, 10, 0], to=[30, 10, 0])),
],
sets=[(name=pinned, members=[rest-0, free], node=main)],
)";

#[test]
fn neurons_populations_and_sets_can_be_pinned_to_nodes() {
    let d = parse(NODES).unwrap();
    assert_eq!(d.nodes, ["camera", "cortex"]);
    let nodes = d.pinned_nodes();
    let at = |name: &str| nodes[d.neurons.names().index(name).unwrap() as usize].clone();
    assert_eq!(at("eye").as_deref(), Some("camera"));
    assert_eq!(at("v1-3").as_deref(), Some("cortex"));
    assert_eq!(at("rest-0").as_deref(), Some("main"));
    assert_eq!(at("free").as_deref(), Some("main"));
    assert_eq!(at("rest-1"), None, "placed automatically");
}

// ---------- errors ----------

#[test]
fn all_problems_are_reported_with_positions() {
    let text = "(\n\
        neurons=[\n\
        (name=a, threshold=5 ms, position=[0, 0, 0]),\n\
        (name=a, xyz=1, position=[0, 0, 0]),\n\
        (name=b, dynamics=monostable_resonator, position=[0, 0, 0], node=nowhere),\n\
        ],\n\
        connections=[(from=a, to=zz, weight=1, learning=nope, type=missing)],\n\
        )";
    let errors = parse(text).unwrap_err();
    let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
    let has = |line: u32, text: &str| {
        assert!(
            errors.iter().any(|e| e.span.line == line && e.message.contains(text)),
            "no error on line {line} containing {text:?}; got:\n{}",
            messages.join("\n")
        );
    };
    has(3, "'ms' is not a unit for 'threshold'");
    has(4, "unknown key 'xyz'");
    has(4, "neuron 'a' is already defined at 3:1");
    has(5, "needs 'resonance'");
    has(5, "node 'nowhere' isn't defined");
    has(7, "learning rule 'nope' isn't defined");
    has(7, "'zz' isn't a neuron");
    has(7, "synapse type 'missing' isn't defined");
}

#[test]
fn syntax_errors_point_at_the_spot() {
    let errors = parse("(\nneurons=[\n  (name=a position=[0, 0, 0])\n])").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!((errors[0].span.line, errors[0].span.column), (3, 11));
    assert!(errors[0].message.contains("expected ','"), "{}", errors[0]);
}

#[test]
fn mistakes_are_explained() {
    for (bad, says) in [
        ("populations=[(name=a, count=10)]", "needs a placement"),
        (
            "populations=[(name=a, count=1.5, line=(from=[0, 0, 0], to=[1, 0, 0]))]",
            "whole number",
        ),
        (
            "populations=[(name=a, count=2, line=(from=[0,0,0], to=[1,0,0]), ring=(radius=1))]",
            "one placement",
        ),
        (
            "populations=[(name=a, count=2, grid=(spacing=[1, 1, 1], shape=[2, 1, 1]))]",
            "comes from the grid",
        ),
        (
            "populations=[(name=a, count=2, line=(from=[0,0,0], to=[1,0,0]))], connections=[(from=a, to=a, pattern=random, probability=2, weight=1)]",
            "from 0 to 1",
        ),
        (
            "populations=[(name=a, count=2, line=(from=[0,0,0], to=[1,0,0]))], connections=[(from=a, to=a, pattern=one_to_one, weight=1, count=3)]",
            "doesn't apply",
        ),
        (
            "populations=[(name=a, count=2, line=(from=[0,0,0], to=[1,0,0]))], connections=[(from=a, to=a-0, pattern=one_to_one, weight=1)]",
            "as many senders as receivers",
        ),
        (
            "populations=[(name=a, count=2, line=(from=[0,0,0], to=[1,0,0]))], connections=[(from=a, to=a)]",
            "needs a 'weight'",
        ),
        (
            "populations=[(name=a, count=2, line=(from=[0,0,0], to=[1,0,0]))], connections=[(from=a, to=a, weight=r0:1)]",
            "uniform(0, 1)",
        ),
        (
            "neuron_types=[(name=x, extends=y)], neurons=[(name=n, type=x, position=[0,0,0])]",
            "'y' isn't defined",
        ),
        (
            "neuron_types=[(name=x, extends=x)], neurons=[(name=n, type=x, position=[0,0,0])]",
            "extends itself",
        ),
        ("neurons=[(name=n, position=[0, 0])]", "a point is"),
    ] {
        let errors = parse(&format!("({bad})")).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains(says)), "{bad}: {errors:?}");
    }
}

#[test]
fn modulators_receptors_and_releases() {
    let d = parse(
        "(
modulators=[(name=dopamine, clearance_time=200 ms, reach=300 µm, speed=0.01 m/s, latency=2 ms, falloff=100 µm)],
neurons=[
    (name=vta, position=[0, 0, 0], releases=(modulator=dopamine, amount=2)),
    (name=pyr, position=[50, 0, 0], receptors=[(modulator=dopamine, excitatory_gain=0.5, eligibility_time=1 s, learning_rate=20)]),
],
)",
    )
    .unwrap();
    let m = &d.modulators[0];
    assert_eq!(
        (m.clearance_ms, m.radius_um, m.latency_ms, m.falloff_um),
        (200.0, 300.0, 2.0, Some(100.0))
    );
    assert_eq!(d.neuron("vta").unwrap().release(), Some((0, 2.0)));
    let r = &d.neuron("pyr").unwrap().receptors()[0];
    assert_eq!(r.excitatory_gain, 0.5);
    assert_eq!(r.three_factor.unwrap().eligibility_ms, 1000.0);
    let errors = parse("(neurons=[(name=x, position=[0,0,0], releases=(modulator=nope))])").unwrap_err();
    assert!(
        errors[0].message.contains("modulator 'nope' isn't defined"),
        "{errors:?}"
    );
}

#[test]
fn a_receptor_can_name_the_learning_rules_it_gates() {
    // Rules are indexed in name order, "flat" included: fast 0, flat 1, slow 2.
    let d = parse(
        "(
learning_rules=[
    (name=slow, rule=stdp_hard, potentiation=0.01, potentiation_time=20 ms, depression=0.01, depression_time=20 ms),
    (name=fast, rule=stdp_hard, potentiation=0.1, potentiation_time=20 ms, depression=0.1, depression_time=20 ms),
],
modulators=[(name=freeze, clearance_time=50 ms)],
neurons=[
    (name=a, position=[0, 0, 0], receptors=[(modulator=freeze, plasticity_gain=-1, rules=fast)]),
    (name=b, position=[0, 0, 0], receptors=[(modulator=freeze, plasticity_gain=-1, rules=[fast, slow])]),
    (name=c, position=[0, 0, 0], receptors=[(modulator=freeze, plasticity_gain=-1)]),
],
)",
    )
    .unwrap();
    assert_eq!(d.neuron("a").unwrap().receptors()[0].rules, 0b001);
    assert_eq!(d.neuron("b").unwrap().receptors()[0].rules, 0b101);
    assert_eq!(d.neuron("c").unwrap().receptors()[0].rules, 0);

    for (bad, says) in [
        ("rules=nope", "learning rule 'nope' isn't defined"),
        ("rules=[]", "'rules' is empty"),
        ("rules=1", "'rules' takes"),
    ] {
        let text = format!(
            "(modulators=[(name=m, clearance_time=50 ms)], neurons=[(name=x, position=[0,0,0], receptors=[(modulator=m, plasticity_gain=-1, {bad})])])"
        );
        let errors = parse(&text).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains(says)), "{bad}: {errors:?}");
    }
    let five = (0..5)
        .map(|_| "(modulator=m, plasticity_gain=-1, rules=flat)")
        .collect::<Vec<_>>()
        .join(", ");
    let errors = parse(&format!(
        "(modulators=[(name=m, clearance_time=50 ms)], neurons=[(name=x, position=[0,0,0], receptors=[{five}])])"
    ))
    .unwrap_err();
    assert!(
        errors.iter().any(|e| e.message.contains("at most 4 receptors")),
        "{errors:?}"
    );
}

#[test]
fn a_receptor_can_speed_up_weight_decay() {
    let d = parse(
        "(
learning_rules=[(name=fast, rule=stdp_hard, potentiation=0.1, potentiation_time=20 ms, depression=0.1, depression_time=20 ms)],
modulators=[(name=forget, clearance_time=20 ms)],
neurons=[
    (name=a, position=[0, 0, 0], receptors=[(modulator=forget, decay_gain=200, rules=fast)]),
    (name=b, position=[0, 0, 0], receptors=[(modulator=forget)]),
],
)",
    )
    .unwrap();
    let a = &d.neuron("a").unwrap().receptors()[0];
    assert_eq!((a.decay, a.rules), (200.0, 0b01));
    assert_eq!(d.neuron("b").unwrap().receptors()[0].decay, 0.0);

    let errors = parse(
        "(modulators=[(name=m, clearance_time=50 ms)], neurons=[(name=x, position=[0,0,0], receptors=[(modulator=m, decay_gain=-1)])])",
    )
    .unwrap_err();
    assert!(
        errors.iter().any(|e| e.message.contains("can't be negative")),
        "{errors:?}"
    );
}

#[test]
fn slow_synapses_short_term_plasticity_and_adaptation() {
    let d = parse(
        "(
neuron_types=[(name=pyr, decay_time=20 ms, adaptation=(amount=1 mV, time=150 ms))],
synapse_types=[
    (name=nmda, weight=0.5, current=(time=100 ms, half_activation=5 mV)),
    (name=slow, weight=0.5, current=(time=80 ms, ratio=15)),
    (name=fac, weight=0.5, short_term=(use=0.1, facilitation_time=1500 ms, recovery_time=200 ms)),
],
populations=[(name=p, type=pyr, count=2, random=(box=(corner=[0, 0, 0], size=[1, 1, 1])))],
connections=[
    (from=p, to=p, pattern=all_to_all, type=nmda),
    (from=p, to=p, pattern=all_to_all, type=slow),
    (from=p, to=p, pattern=all_to_all, type=fac),
],
)",
    )
    .unwrap();
    let a = d.neurons.iter().next().unwrap().params().adaptation.unwrap();
    assert_eq!((a.amount_mv, a.tau_ms), (1.0, 150.0));
    let nmda = d.connections[0].synapse.current.unwrap();
    assert_eq!(nmda.tau_ms, 100.0);
    let gate = nmda.gate.unwrap();
    assert_eq!((gate.half_mv, gate.slope_mv), (5.0, 2.0));
    assert_eq!(nmda.ratio, None);
    let slow = d.connections[1].synapse.current.unwrap();
    assert!(slow.gate.is_none());
    assert_eq!(slow.ratio, Some(15.0));
    let st = d.connections[2].synapse.short_term.unwrap();
    assert_eq!(
        (st.use_base, st.facilitation_tau_ms, st.recovery_tau_ms),
        (0.1, 1500.0, 200.0)
    );

    let x = "neurons=[(name=x, position=[0,0,0])], connections=[(from=x, to=x, pattern=all_to_all, type=s)]";
    for (text, message) in [
        (
            format!("synapse_types=[(name=s, weight=1, current=(time=0 ms))], {x}"),
            "'time' above 0",
        ),
        (
            format!("synapse_types=[(name=s, weight=1, current=(time=100 ms, ratio=0))], {x}"),
            "'ratio' must be above 0",
        ),
        (
            format!(
                "synapse_types=[(name=s, weight=1, short_term=(use=1.5, facilitation_time=1 s, recovery_time=1 s))], {x}"
            ),
            "at most 1",
        ),
        (
            format!(
                "synapse_types=[(name=s, weight=1, release=(), short_term=(use=0.5, facilitation_time=1 s, recovery_time=1 s))], {x}"
            ),
            "not both",
        ),
        (
            "neuron_types=[(name=r, dynamics=monostable_resonator, resonance=(frequency=40 Hz, damping_time=50 ms), \
             adaptation=(amount=1 mV, time=100 ms))], \
             neurons=[(name=y, type=r, position=[0,0,0])]"
                .to_string(),
            "for integrators",
        ),
    ] {
        let errors = parse(&format!("({text})")).unwrap_err();
        assert!(errors.iter().any(|e| e.message.contains(message)), "{text}: {errors:?}");
    }
}

/// `wiring` picks what seeds the connections' draws; connection keys follow names, not places in the lists.
#[test]
fn wiring_is_by_position_unless_by_name_and_connection_keys_follow_names() {
    use spikes_dna::WiringSeed;
    let net = |extra_neuron: &str, extra_connection: &str, wiring: &str| {
        format!(
            "({wiring}
neurons=[{extra_neuron}(name=b, position=[0, 0, 0])],
populations=[(name=p, count=4, line=(from=[0, 0, 0], to=[30 µm, 0, 0]))],
connections=[
    {extra_connection}
    (from=p, to=b, pattern=all_to_all, weight=1),
    (from=p, to=p, pattern=fan_in, count=2, weight=1),
    (from=p, to=p, pattern=fan_in, count=2, weight=1),
],
)"
        )
    };
    let plain = parse(&net("", "", "")).unwrap();
    assert_eq!(plain.wiring, WiringSeed::ByPosition);
    assert_eq!(
        parse(&net("", "", "wiring=by_name,")).unwrap().wiring,
        WiringSeed::ByName
    );
    let errors = parse(&net("", "", "wiring=by_chance,")).unwrap_err();
    assert!(
        errors.iter().any(|e| e.to_string().contains("by_position, by_name")),
        "{errors:?}"
    );

    // A neuron and a connection added above the others: their keys stay; the two identical connections differ.
    let grown = parse(&net(
        "(name=a, position=[0, 0, 0]), ",
        "(from=a, to=p, pattern=all_to_all, weight=1),",
        "",
    ))
    .unwrap();
    let (keys, grown_keys) = (plain.connection_keys(), grown.connection_keys());
    assert_eq!(keys, grown_keys[1..]);
    assert_ne!(keys[1], keys[2]);
}

#[test]
fn defaults_choose_what_neurons_get_for_settings_they_leave_out() {
    let net = |defaults: &str| {
        format!(
            "({defaults}
neuron_types=[(name=t, membrane_noise=0.3 mV)],
neurons=[(name=a, position=[0, 0, 0]), (name=b, type=t, position=[1 µm, 0, 0])],
)"
        )
    };
    let v1 = parse(&net("")).unwrap();
    let a = v1.neuron("a").unwrap().params();
    assert_eq!(
        (a.decay_ms, a.refractory_ms, a.rise_ms, a.noise_mv),
        (250.0, 20.0, 2.0, 0.1)
    );
    assert_eq!(a.base_refractoriness, 0.08);
    let cortical = parse(&net("defaults=cortical,")).unwrap();
    let a = cortical.neuron("a").unwrap().params();
    assert_eq!(
        (a.decay_ms, a.refractory_ms, a.rise_ms, a.noise_mv),
        (20.0, 2.0, 0.0, 0.0)
    );
    assert_eq!(a.base_refractoriness, 0.0);
    assert_eq!(
        cortical.neuron("b").unwrap().params().noise_mv,
        0.3,
        "a setting given is kept"
    );
    assert!(parse(&net("defaults=v3,")).is_err());
}

#[test]
fn the_time_step_is_in_bounds() {
    let parsed = |step: &str| spikes_dna::parse(&format!("({step}neurons=[(name=a, position=[0, 0, 0])])"));
    assert_eq!(parsed("").unwrap().time_step_ms, None);
    for (step, ms) in [("0.1 ms", 0.1), ("125 µs", 0.125), ("20 us", 0.02), ("1 ms", 1.0)] {
        let own = parsed(&format!("time_step={step}, ")).unwrap().time_step_ms.unwrap();
        assert!(close(own, ms), "{step}: {own}");
    }
    for step in ["0 ms", "0.01 ms", "1.1 ms", "-0.1 ms"] {
        let errors = parsed(&format!("time_step={step}, ")).unwrap_err();
        assert_eq!(errors.len(), 1, "{step}: {errors:?}");
        let message = errors[0].to_string();
        assert!(
            message.contains("'time_step' must be from 0.02 ms to 1 ms"),
            "{message}"
        );
    }
}

/// A network of these neurons and populations, in a bent tube.
fn in_a_tube(tube: &str, rest: &str) -> Result<spikes_dna::NetworkDescription, Vec<spikes_dna::ParseError>> {
    parse(&format!("(shape=(tube=({tube})),\n{rest})"))
}

#[test]
fn neurons_have_to_be_inside_the_shape() {
    let bent = "points=[[0, 0, 0], [100, 50, 0], [0.2 mm, 0, 0]], radius=20 µm";
    let d = in_a_tube(
        bent,
        "neurons=[(name=a, position=[100, 60, 0]), (name=b, position=[-20, 0, 0])]",
    )
    .unwrap();
    let Some(spikes_dna::Shape::Tube(tube)) = &d.shape else {
        panic!("{:?}", d.shape)
    };
    assert_eq!(tube.line().first(), Some(&([0.0; 3], 20.0)));
    assert_eq!(tube.line().last(), Some(&([200.0, 0.0, 0.0], 20.0)));

    // Every neuron listed on its own that is outside, where it is written; of a population, the first ten.
    let neurons = "neurons=[(name=a, position=[100, 0, 0]),\n(name=b, position=[100, 60, 0]),\n(name=c, position=[-30, 0, 0])],\n\
                   populations=[(name=p, positions=[[0, 0, 0], [0, 0, 1 mm]]),\n(name=q, count=15, line=(from=[0, 500, 0], to=[0, 900, 0]))]";
    let errors = in_a_tube(bent, neurons).unwrap_err();
    let messages: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(errors.len(), 2 + 1 + 11, "{messages:#?}");
    assert!(
        messages[0].starts_with("line 2")
            && messages[0].contains("neuron 'a' at [100, 0, 0] µm is outside the shape, by")
    );
    assert!(
        messages[1].starts_with("line 4")
            && messages[1].contains("neuron 'c' at [-30, 0, 0] µm is outside the shape, by 10 µm")
    );
    assert!(messages[2].contains("neuron 'p-1' at [0, 0, 1000] µm is outside the shape, by 980 µm"));
    assert!(messages[3].contains("neuron 'q-0' at [0, 500, 0]"), "{}", messages[3]);
    assert!(
        messages[13].contains("5 more of population 'q' are outside the shape"),
        "{}",
        messages[13]
    );
}

#[test]
fn neurons_on_the_wall_are_inside() {
    let ring = "populations=[(name=r, count=360, ring=(center=[50, 0, 0], radius=20, axis=x))]";
    in_a_tube("points=[[0, 0, 0], [100, 0, 0]], radius=20", ring).unwrap();
}

#[test]
fn a_tube_can_be_written_as_formulas() {
    let neurons = "neurons=[(name=a, position=[0, 100, 5]), (name=b, position=[0, -109, 5])]";
    // Half a circle of radius 100.
    let d = in_a_tube(
        r#"x="100*sin(pi*s)", y="100*cos(pi*s)", z=0.005 mm, radius="10""#,
        neurons,
    )
    .unwrap();
    let Some(spikes_dna::Shape::Tube(tube)) = &d.shape else {
        panic!("{:?}", d.shape)
    };
    assert!((20..200).contains(&tube.line().len()), "{}", tube.line().len());
    for ([x, y, z], r) in tube.line() {
        assert!((x.hypot(*y) - 100.0).abs() < 1e-9 && (*z, *r) == (5.0, 10.0));
    }
    // Narrow at both ends, where the radius is 0 (but grows so fast that they are blunt).
    let narrow = r#"x="200*s", radius="40*sin(pi*s)^0.3""#;
    in_a_tube(
        narrow,
        "neurons=[(name=a, position=[0, 0, 0]), (name=b, position=[100, 39.9, 0])]",
    )
    .unwrap();
    let errors = in_a_tube(narrow, "neurons=[(name=a, position=[0, 30, 0])]").unwrap_err();
    assert!(
        errors[0].message.contains("neuron 'a' at [0, 30, 0] µm is outside"),
        "{errors:?}"
    );
}

#[test]
fn mistakes_in_formulas_are_marked_where_they_are() {
    let neuron = "neurons=[(name=a, position=[0, 0, 0])]";
    // The part of the tube that the mark (^) is before is where the error has to be.
    for (tube, expected) in [
        (r#"x="100*^q", radius=5"#, "unknown name 'q' (use s, pi"),
        (r#"x="100*s", y="sin(s^", radius=5"#, "expected ')'"),
        (r#"x="100*s", radius="5 ^µm""#, "unexpected 'µ'"),
        (
            r#"x="100*s", y=^"1/(s - 0.5)", radius=5"#,
            "'y' is too large at s = 0.5",
        ),
        (
            r#"x="100*s", y=^"sqrt(0.5 - s)", radius=5"#,
            "'y' isn't a number at s = 0.5",
        ),
        (r#"x="100*s", radius=^"10 - 20*s""#, "'radius' is negative at s = 0.5"),
        (r#"x="100*s", radius=^"0*s""#, "must be positive"),
        (r#"^x="100*s", radius=5, points=[[0, 0, 0], [9, 0, 0]]"#, "not both"),
        (
            r#"points=[[0, 0, 0], [9, 0, 0]], radius=^"5*s""#,
            "goes with formulas for",
        ),
        (r#"x=^s, radius=5"#, "in double quotes"),
        (r#"x=100^*s, radius=5"#, "a formula goes in double quotes"),
        (r#"x=^"100*s, radius=5"#, "closing quote is missing"),
        (r#"x="100*s""#, "needs 'radius'"),
        (r#"x=100, radius=5"#, "stays in one place"),
    ] {
        // (A `^` that isn't a power: all but the marks are gone from the text.)
        let marked = tube.find('^');
        let text = tube.replacen('^', "", 1);
        let errors = in_a_tube(&text, neuron).unwrap_err();
        assert_eq!(errors.len(), 1, "{tube}: {errors:?}");
        assert!(errors[0].message.contains(expected), "{tube}: {errors:?}");
        // ("not both" is at `points`, and the parentheses of `(shape=(tube=(` come first.)
        if let Some(at) = marked.filter(|_| expected != "not both") {
            let column = "(shape=(tube=(".len() + tube[..at].chars().count() + 1;
            assert_eq!(
                (errors[0].span.line, errors[0].span.column as usize),
                (1, column),
                "{tube}: {errors:?}"
            );
        }
    }
    let long = format!("x=\"100*s{}\", radius=5", "+0".repeat(500));
    assert!(
        in_a_tube(&long, neuron).unwrap_err()[0]
            .message
            .contains("up to 1000 characters")
    );
}

#[test]
fn mistakes_in_a_shape_are_explained() {
    let neuron = "neurons=[(name=a, position=[0, 0, 0])]";
    for (tube, expected) in [
        ("points=[[0, 0, 0]], radius=5", "at least two points"),
        ("points=[[0, 0, 0], [0, 0, 0]], radius=5", "same as the one before"),
        ("points=[[0, 0, 0], [9, 0, 0]], radius=0", "must be positive"),
        (
            "points=[[0, 0, 0], [9, 0, 0]], radius=[5, 5, 5]",
            "one for each point (3 for 2 points)",
        ),
        ("points=[[0, 0, 0], [9, 0, 0]]", "needs 'radius'"),
        ("radius=5", "needs 'points', or formulas"),
        ("points=[[0, 0, 0], [9, 0, 0]], radius=5 ms", "not a unit"),
    ] {
        let errors = in_a_tube(tube, neuron).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains(expected)),
            "{tube}: {errors:?}"
        );
        assert!(
            !errors.iter().any(|e| e.message.contains("outside")),
            "{tube}: {errors:?}"
        );
    }
    assert!(
        parse(&format!("(shape=(), {neuron})")).unwrap_err()[0]
            .message
            .contains("needs 'tube'")
    );
    assert!(in_a_tube("points=[[0, 0, 0], [0, 9, 0]], radius=[5, 2 µm]", neuron).is_ok());
}

#[test]
fn a_body_has_the_muscles_on_its_sides() {
    use spikes_dna::BodySide::{Back, Belly};
    let d = parse(
        "(body=(pull_time=0.2 s, most_bend=180 deg),
          neuron_types=[(name=up, muscle=(side=back)), (name=down, muscle=(side=belly, strength=2))],
          neurons=[(name=a, position=[0, 0, 0]), (name=b, type=down, position=[0, 0, 0]),
              (name=c, type=up, position=[0, 0, 0]), (name=d, type=up, muscle=(side=belly, strength=2), position=[0, 0, 0])],
          populations=[(name=p, type=up, count=3, line=(from=[0, 0, 0], to=[9, 0, 0]))])",
    )
    .unwrap();
    let body = d.body.unwrap();
    assert_eq!(
        (body.pull_ms, body.follow_ms, body.full_difference_hz),
        (200.0, 80.0, 25.0)
    );
    assert!((body.most_bend - std::f64::consts::PI).abs() < 1e-12);
    let muscles: Vec<_> = (body.muscles.iter())
        .map(|m| (m.side, m.strength, m.neurons.iter().collect::<Vec<_>>()))
        .collect();
    assert_eq!(muscles, [(Belly, 2.0, vec![1, 3]), (Back, 1.0, vec![2, 4, 5, 6])]);
    assert_eq!(parse("(neurons=[(name=a, position=[0, 0, 0])])").unwrap().body, None);
}

#[test]
fn a_body_and_its_muscles_need_each_other() {
    let messages = |text: &str| -> Vec<String> { parse(text).unwrap_err().iter().map(ToString::to_string).collect() };
    let at = "position=[0, 0, 0]";
    let back = format!("(name=a, muscle=(side=back), {at})");
    let belly = format!("(name=b, muscle=(side=belly), {at})");

    let found = messages(&format!("(neurons=[{back}, {belly}])"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].contains("'a' and 1 more are muscles, but the network has no 'body'"),
        "{found:#?}"
    );
    let found = messages(&format!("(body=(), neurons=[{back}])"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains("no neuron has `muscle=(side=belly)`"), "{found:#?}");

    let found = messages(&format!(
        "(body=(pull_time=0 ms, most_bend=-1), neurons=[{back}, {belly}, (name=c, muscle=(side=left), {at}), \
         (name=d, muscle=(strength=2), {at}), (name=e, muscle=(side=back, strength=0), {at})])"
    ));
    assert_eq!(found.len(), 5, "{found:#?}");
    for part in [
        "'pull_time' must be above 0",
        "'most_bend' must be above 0",
        "'strength' must be above 0",
        "side",
    ] {
        assert!(found.iter().any(|m| m.contains(part)), "{part}: {found:#?}");
    }
}

/// Neurons with the same `touch` are together, and say how far along the body they feel.
#[test]
fn neurons_feel_touch_on_a_stretch_of_the_body() {
    let messages = |text: &str| -> Vec<String> { parse(text).unwrap_err().iter().map(ToString::to_string).collect() };
    let at = "position=[0, 0, 0]";
    let muscles = format!("(name=a, muscle=(side=back), {at}), (name=b, muscle=(side=belly), {at})");
    let d = parse(&format!(
        "(body=(), neuron_types=[(name=feels, touch=(ahead=0.2 mm))],
          neurons=[{muscles}, (name=c, type=feels, {at}), (name=d, touch=(ahead=1 µm, behind=2 µm, rate=50 Hz, input=3 mV), {at})],
          populations=[(name=p, type=feels, count=2, line=(from=[0, 0, 0], to=[9, 0, 0]))])"
    ))
    .unwrap();
    let touch: Vec<_> = (d.body.unwrap().touch.iter())
        .map(|t| {
            (
                t.ahead_um,
                t.behind_um,
                t.rate_hz,
                t.input_mv,
                t.neurons.iter().collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        touch,
        [(200.0, 0.0, 100.0, 12.0, vec![2, 4, 5]), (1.0, 2.0, 50.0, 3.0, vec![3])]
    );

    let found = messages(&format!("(neurons=[(name=c, touch=(ahead=1 µm), {at})])"));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].contains("'c' feels touch, but the network has no 'body'"),
        "{found:#?}"
    );
    let found = messages(&format!(
        "(body=(), neurons=[{muscles}, (name=c, touch=(), {at}), (name=d, touch=(ahead=-1 µm), {at}), \
         (name=e, touch=(ahead=1 µm, rate=0 Hz), {at})])"
    ));
    assert_eq!(found.len(), 3, "{found:#?}");
    for text in [
        "needs `ahead` or `behind`",
        "'ahead' can't be below 0",
        "'rate' must be above 0",
    ] {
        assert!(found.iter().any(|f| f.contains(text)), "{text}: {found:#?}");
    }
}

/// Neurons with the same `stretch` are together; a neuron can feel several.
#[test]
fn neurons_feel_the_body_bend() {
    use spikes_dna::BodySide;
    let messages = |text: &str| -> Vec<String> { parse(text).unwrap_err().iter().map(ToString::to_string).collect() };
    let at = "position=[0, 0, 0]";
    let muscles = format!("(name=a, muscle=(side=back), {at}), (name=b, muscle=(side=belly), {at})");
    let of = |rest: &str| format!("(body=(), {rest})");
    let d = parse(&of(&format!(
        "neuron_types=[(name=feels, stretch=[(side=back, strength=2 mV/ms, ahead=0.2 mm, fade_time=3 s)])],
          neurons=[{muscles}, (name=c, type=feels, {at}),
            (name=d, stretch=[(side=belly, strength=500 uV/ms, behind=5 µm), (side=back, strength=2 mV/ms, ahead=200 µm, fade_time=3 s)], {at})],
          populations=[(name=p, type=feels, count=2, line=(from=[0, 0, 0], to=[9, 0, 0]))]"
    )))
    .unwrap();
    let body = d.body.unwrap();
    assert!(body.is_felt());
    let stretch: Vec<_> = (body.stretch.iter())
        .map(|s| {
            (
                s.side,
                s.strength,
                s.ahead_um,
                s.behind_um,
                s.fade_ms,
                s.neurons.iter().collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        stretch,
        [
            (BodySide::Back, 2.0, 200.0, 0.0, Some(3000.0), vec![2, 3, 4, 5]),
            (BodySide::Belly, 0.5, 0.0, 5.0, None, vec![3])
        ]
    );
    let off = parse(&of(&format!(
        "neurons=[{muscles}, (name=c, stretch=[(side=back, strength=0 mV/ms, ahead=1 µm)], {at})]"
    )));
    assert!(!off.unwrap().body.unwrap().is_felt());

    let found = messages(&format!(
        "(neurons=[(name=c, stretch=[(side=back, strength=1 mV/ms, ahead=1 µm)], {at})])"
    ));
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].contains("'c' feels a body bend, but the network has no 'body'"),
        "{found:#?}"
    );
    let found = messages(&of(&format!(
        "neurons=[{muscles}, (name=c, stretch=[(side=back, strength=1 mV/ms)], {at}), \
         (name=d, stretch=[(side=back, strength=-1 mV/ms, ahead=1 µm)], {at}), \
         (name=e, stretch=[(side=back, strength=1 mV, ahead=1 µm, fade_time=0 ms)], {at}), \
         (name=f, stretch=(side=back, strength=1 mV/ms, ahead=1 µm), {at})]"
    )));
    for text in [
        "a 'stretch' needs `ahead` or `behind`",
        "'strength' can't be below 0",
        "'fade_time' must be above 0",
        "mV/ms",
        "'stretch' must be a list",
    ] {
        assert!(found.iter().any(|f| f.contains(text)), "{text}: {found:#?}");
    }
}

/// Neurons with the same `background` are together; a neuron can have several, also the same one twice.
#[test]
fn neurons_get_random_input_all_the_time() {
    let at = "position=[0, 0, 0]";
    let d = parse(&format!(
        "(neuron_types=[(name=busy, background=[(rate=1 kHz, input=0.25 mV)])],
          neurons=[(name=a, {at}), (name=b, type=busy, {at}),
            (name=c, background=[(rate=5 Hz, input=-2 mV), (rate=5 Hz, input=-2 mV), (rate=1 kHz, input=0.25 mV)], {at})],
          populations=[(name=p, type=busy, count=2, line=(from=[0, 0, 0], to=[9, 0, 0])),
            (name=calm, type=busy, background=[], count=2, line=(from=[0, 0, 0], to=[9, 0, 0]))])"
    ))
    .unwrap();
    let background: Vec<_> = (d.background.iter())
        .map(|b| (b.rate_hz, b.input_mv, b.neurons.iter().collect::<Vec<_>>()))
        .collect();
    assert_eq!(
        background,
        [
            (1_000.0, 0.25, vec![1, 2, 3, 4]),
            (5.0, -2.0, vec![2]),
            (5.0, -2.0, vec![2])
        ]
    );

    let found: Vec<String> = parse(&format!(
        "(neurons=[(name=a, background=[(rate=0 Hz, input=1 mV)], {at}), (name=b, background=[(rate=1 Hz, input=0 mV)], {at}),
           (name=c, background=[(rate=1 Hz)], {at})])"
    ))
    .unwrap_err()
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(found.len(), 3, "{found:#?}");
    for text in ["'rate' must be above 0", "'input' can't be 0", "input"] {
        assert!(found.iter().any(|f| f.contains(text)), "{text}: {found:#?}");
    }
}
