//! Saving a run and continuing it later, in another session and on another number of shards.

use std::time::Duration;

use spikes_session::{BuildSettings, Engine, InputSpec, NeuronSnapshot, RunSettings, Session, SessionError, Speed};
use tempo_runtime::{SimDuration, SimTime};

const NET: &str = "(
synapse_types=[
    (name=stdp_hard, decay=(time=1500 ms), release=(), learning=stdp_hard),
    (name=fixed, decay=(time=1500 ms), release=()),
],
populations=[
    (name=exc, conduction_speed=1 m/s, count=120, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=inh, inhibitory=true, count=30, random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
],
connections=[
    (from=exc, to=exc, pattern=fan_in, count=15, type=stdp_hard, weight=uniform(0.5, 1.5)),
    (from=inh, to=exc, pattern=random, probability=0.2, type=fixed, weight=1),
    (from=exc, to=inh, pattern=fan_in, count=8, type=fixed, weight=1),
],
learning_rules=[
    (name=stdp_hard, rule=stdp_hard, depression=0.01, depression_time=10 ms, potentiation=0.02, potentiation_time=10 ms),
],
)";

fn ms(v: u64) -> SimDuration {
    SimDuration::from_millis(v)
}

fn run_for(session: &Session, duration: SimDuration) {
    session
        .start(RunSettings {
            speed: Speed::AsFastAsPossible,
            duration: Some(duration),
            record: None,
        })
        .unwrap();
    assert!(session.wait_for_run(Duration::from_secs(30)));
}

fn neurons(session: &Session) -> Vec<NeuronSnapshot> {
    (0..session.network().neurons.len() as u32)
        .map(|i| session.query_neuron(i).unwrap())
        .collect()
}

#[test]
fn a_saved_run_continues_exactly_in_another_session_on_other_shards() {
    let engine = Engine::new();
    let original = engine.create("net", NET).unwrap();
    original
        .build(BuildSettings {
            seed: 9,
            shards: 2,
            ..BuildSettings::default()
        })
        .unwrap();
    original
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: None,
        })
        .unwrap();
    run_for(&original, ms(150));
    // A connection made while running, and an input added later: both are part of the saved run.
    original.connect(3, 140, 2.0, None, Some("stdp_hard")).unwrap();
    original
        .add_input(InputSpec::Periodic {
            targets: vec![5, 6, 7].into(),
            period: ms(7),
            mv: 15.0,
            duration: Some(ms(400)),
        })
        .unwrap();
    run_for(&original, ms(50));
    let saved = original.save().unwrap();
    let synapses = original.network().synapse_count;
    run_for(&original, ms(300));
    let expected = neurons(&original);
    assert!(
        expected.iter().map(|n| n.spikes).sum::<u64>() > 1_000,
        "the network is active"
    );

    for shards in [1, 3] {
        let restored = engine
            .create("restored", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
            .unwrap();
        let network = restored.load_saved(&saved, shards).unwrap();
        assert_eq!(
            network.synapse_count, synapses,
            "the connection made while running is there"
        );
        assert_eq!(restored.sim_time(), SimTime::from_start(ms(200)));
        assert_eq!(restored.description_text(), NET);
        run_for(&restored, ms(300));
        assert_eq!(neurons(&restored), expected, "{shards} shard(s)");
    }
}

#[test]
fn saving_needs_a_ready_session_and_loading_checks_the_file() {
    let engine = Engine::new();
    let session = engine.create("net", NET).unwrap();
    assert!(matches!(session.save(), Err(SessionError::State { .. })));
    session.build(BuildSettings::default()).unwrap();
    let saved = session.save().unwrap();
    let err = session.load_saved(b"not a saved run", 1).unwrap_err();
    assert!(err.to_string().contains("not a saved run"), "{err}");
    let err = session.load_saved(&saved[..saved.len() / 2], 1).unwrap_err();
    assert!(err.to_string().contains("damaged"), "{err}");
    session.load_saved(&saved, 1).unwrap();
}

#[test]
fn a_paused_run_is_saved_where_it_waits_and_keeps_running_after() {
    let engine = Engine::new();
    let reference = engine.create("reference", NET).unwrap();
    reference
        .build(BuildSettings {
            seed: 4,
            shards: 2,
            ..BuildSettings::default()
        })
        .unwrap();
    let input = InputSpec::Poisson {
        targets: (0..120).collect(),
        rate_hz: 3_000.0,
        mv: 12.0,
        duration: None,
    };
    reference.add_input(input.clone()).unwrap();
    run_for(&reference, ms(300));
    let expected = neurons(&reference);

    // The same run, paused at 100 ms (paced, so it waits for its clock), saved while paused.
    let session = engine.create("paused", NET).unwrap();
    session
        .build(BuildSettings {
            seed: 4,
            shards: 2,
            ..BuildSettings::default()
        })
        .unwrap();
    session.add_input(input).unwrap();
    run_for(&session, ms(100));
    session
        .start(RunSettings {
            speed: Speed::Factor(1.0),
            duration: Some(ms(200)),
            record: None,
        })
        .unwrap();
    session.pause().unwrap();
    // Running and not paused: refused.
    session.resume().unwrap();
    assert!(matches!(session.save(), Err(SessionError::State { .. })));
    session.pause().unwrap();
    let saved = session.save().unwrap();
    assert_eq!(session.state(), spikes_session::State::Paused, "still paused");
    session.stop().unwrap();

    let restored = engine
        .create("restored", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
        .unwrap();
    restored.load_saved(&saved, 3).unwrap();
    let at = restored.sim_time();
    assert!(
        at >= SimTime::from_start(ms(100)) && at < SimTime::from_start(ms(300)),
        "{at}"
    );
    run_for(&restored, SimTime::from_start(ms(300)) - at);
    assert_eq!(neurons(&restored), expected);
}

/// An input added after the last run and before saving starts in the continued run, as it would have here.
#[test]
fn an_input_added_just_before_saving_starts_after_opening() {
    let engine = Engine::new();
    let session = engine.create("net", NET).unwrap();
    session.build(BuildSettings::default()).unwrap();
    run_for(&session, ms(20));
    session
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: None,
        })
        .unwrap();
    let saved = session.save().unwrap();
    run_for(&session, ms(100));
    let expected = neurons(&session);
    assert!(expected.iter().any(|n| n.spikes > 0));
    for shards in [1, 3] {
        let restored = engine.create("restored", NET).unwrap();
        restored.load_saved(&saved, shards).unwrap();
        run_for(&restored, ms(100));
        assert_eq!(neurons(&restored), expected, "{shards} shard(s)");
    }
}

/// What earlier versions saved still opens, and goes on as it did there: a network that learns, with a modulator, every
/// kind of input, depleted synapses and a connection made while it ran. (What it did was written down then.)
#[test]
fn a_run_saved_by_an_earlier_version_goes_on() {
    #[rustfmt::skip]
    const AT_201_MS: [u64; 40] = [
        7, 8, 7, 6, 8, 7, 7, 8, 7, 7, 9, 9, 9, 9, 9, 9, 9, 9, 8, 8, 8, 8, 8, 7, 8, 8, 8, 8, 8, 8, 6, 6, 6, 6, 6, 5, 5, 4, 4, 5,
    ];
    #[rustfmt::skip]
    const AT_501_MS: [u64; 40] = [
        20, 20, 20, 18, 20, 19, 19, 20, 19, 19, 21, 22, 22, 22, 21, 22, 21, 21, 20, 20, 20, 20, 20, 19, 20, 20, 20, 20, 20, 20,
        15, 15, 15, 15, 15, 11, 11, 11, 11, 11,
    ];
    // (The weights' file, by its FNV-1a hash.)
    let weights = |session: &Session| {
        let bytes = session.save_weights().unwrap();
        let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        (bytes.len(), hash)
    };
    let spikes = |session: &Session| neurons(session).iter().map(|n| n.spikes).collect::<Vec<_>>();
    let last = |session: &Session| neurons(session)[0].last_spike.unwrap().as_nanos();
    for shards in [1, 3] {
        let engine = Engine::new();
        let session = engine.create("restored", NET).unwrap();
        session
            .load_saved(include_bytes!("golden/everything-SPKSAVE3.save"), shards)
            .unwrap();
        assert_eq!(session.sim_time(), SimTime::from_start(ms(201)));
        assert_eq!(spikes(&session), AT_201_MS);
        assert_eq!(last(&session), 179_851_457);
        assert_eq!(weights(&session), (4_020, 0x09bc_06a5_a86f_d0d8));
        // Saved again, it's the same run.
        let again = engine.create("again", NET).unwrap();
        again.load_saved(&session.save().unwrap(), 2).unwrap();
        for session in [session, again] {
            run_for(&session, ms(300));
            assert_eq!(spikes(&session), AT_501_MS);
            assert_eq!(last(&session), 496_237_196);
            assert_eq!(weights(&session), (4_020, 0x7eed_cbab_affa_0f89));
        }
    }
}

/// What a network learned carries into a fresh run of it through saved weights: the fresh run starts at time zero,
/// at rest, and behaves as the trained network would from rest.
#[test]
fn weights_carry_learning_into_a_fresh_run() {
    let engine = Engine::new();
    let build = |session: &Session, seed: u64| {
        session
            .build(BuildSettings {
                seed,
                ..BuildSettings::default()
            })
            .unwrap();
    };
    let trained = engine.create("trained", NET).unwrap();
    build(&trained, 9);
    let fresh_bytes = trained.save_weights().unwrap();
    trained
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: Some(SimDuration::from_millis(450)),
        })
        .unwrap();
    run_for(&trained, SimDuration::from_millis(500));
    let learned = trained.save_weights().unwrap();
    assert_ne!(learned, fresh_bytes, "the run changed some weights");

    // Into a fresh build of the same network: the weights are the learned ones, the clock and state at rest.
    let tested = engine.create("tested", NET).unwrap();
    build(&tested, 9);
    let loaded = tested.load_weights(&learned).unwrap();
    assert!(
        loaded.set > 0 && loaded.unmatched == 0 && loaded.unsaved == 0,
        "{loaded:?}"
    );
    assert_eq!(tested.save_weights().unwrap(), learned);
    assert_eq!(tested.sim_time(), SimTime::ZERO);
    assert!(neurons(&tested).iter().all(|n| n.spikes == 0));

    // With plasticity frozen, a test run leaves the loaded weights as they were (here without weight decay, which
    // freezing leaves alone).
    let frozen = engine
        .create("frozen", NET.replace("decay=(time=1500 ms), ", ""))
        .unwrap();
    frozen
        .build(BuildSettings {
            seed: 9,
            freeze_plasticity: true,
            ..BuildSettings::default()
        })
        .unwrap();
    frozen.load_weights(&learned).unwrap();
    frozen
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: Some(SimDuration::from_millis(300)),
        })
        .unwrap();
    run_for(&frozen, SimDuration::from_millis(300));
    assert!(neurons(&frozen).iter().any(|n| n.spikes > 0), "the test run was active");
    assert_eq!(frozen.save_weights().unwrap(), learned, "nothing learned");

    // Another seed wires another network: refused.
    let other = engine.create("other", NET).unwrap();
    build(&other, 10);
    let err = other.load_weights(&learned).unwrap_err();
    assert!(err.to_string().contains("don't fit"), "{err}");
    assert!(other.load_weights(b"nonsense").is_err());
}

/// `NET` with a neuron added above the populations and a connection added above the others.
fn grown(net: &str) -> String {
    net.replacen(
        "populations=[",
        "neurons=[(name=gate, position=[0 µm, 0 µm, 0 µm])],\npopulations=[",
        1,
    )
    .replacen(
        "connections=[",
        "connections=[\n    (from=gate, to=inh, pattern=all_to_all, type=fixed, weight=1),",
        1,
    )
}

/// The weights file of a network built from `net` with seed 9 and trained for 300 ms.
fn trained_weights(engine: &Engine, net: &str) -> Vec<u8> {
    let trained = engine.create("trained", net).unwrap();
    trained
        .build(BuildSettings {
            seed: 9,
            ..BuildSettings::default()
        })
        .unwrap();
    trained
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: Some(SimDuration::from_millis(300)),
        })
        .unwrap();
    run_for(&trained, SimDuration::from_millis(300));
    trained.save_weights().unwrap()
}

/// With `wiring=by_name`, adding a neuron and a connection leaves every other synapse as it was: the trained
/// weights all find their synapses, and only the new connection's keep their initial weights.
#[test]
fn weights_fit_a_grown_network_wired_by_name() {
    let engine = Engine::new();
    let net = NET.replacen("(\n", "(\nwiring=by_name,\n", 1);
    let learned = trained_weights(&engine, &net);

    let tested = engine.create("tested", grown(&net)).unwrap();
    tested
        .build(BuildSettings {
            seed: 9,
            ..BuildSettings::default()
        })
        .unwrap();
    let loaded = tested.load_weights(&learned).unwrap();
    assert_eq!(loaded.unmatched, 0, "{loaded:?}");
    assert_eq!(
        loaded.unsaved, 30,
        "only the gate's synapses onto inh are new: {loaded:?}"
    );
    assert!(loaded.set > 1000, "{loaded:?}");
}

/// Wired by position (the default), the grown network is wired anew: the synapses it still has by chance are set,
/// and the counts say how much didn't match.
#[test]
fn weights_partly_fit_a_grown_network_wired_by_position() {
    let engine = Engine::new();
    let learned = trained_weights(&engine, NET);

    let tested = engine.create("tested", grown(NET)).unwrap();
    tested
        .build(BuildSettings {
            seed: 9,
            ..BuildSettings::default()
        })
        .unwrap();
    let loaded = tested.load_weights(&learned).unwrap();
    assert!(loaded.set > 0, "{loaded:?}");
    assert!(loaded.unmatched > 0 && loaded.unsaved > 30, "{loaded:?}");
}

/// A plasticity schedule switches learning off and on in one run: with gain 0 nothing is learned, and once it goes
/// back to 1 the weights change again.
#[test]
fn a_plasticity_schedule_switches_learning_in_a_run() {
    let engine = Engine::new();
    let net = NET.replace("decay=(time=1500 ms), ", "");
    let run = |schedule: Vec<(SimTime, f64)>| {
        let s = engine.create("scheduled", net.clone()).unwrap();
        s.build(BuildSettings {
            seed: 9,
            ..BuildSettings::default()
        })
        .unwrap();
        let fresh = s.save_weights().unwrap();
        s.set_plasticity_schedule(schedule).unwrap();
        s.add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: None,
        })
        .unwrap();
        run_for(&s, SimDuration::from_millis(300));
        (fresh, s.save_weights().unwrap())
    };
    let (fresh, off) = run(vec![(SimTime::ZERO, 0.0)]);
    assert_eq!(off, fresh, "gain 0: nothing learned");
    let (fresh, later) = run(vec![(SimTime::ZERO, 0.0), (SimTime::from_start(ms(150)), 1.0)]);
    assert_ne!(later, fresh, "learning resumes at 150 ms");
}

#[test]
fn a_run_saved_by_an_earlier_version_continues() {
    // 24 neurons in a ring, each connected to the next, saved at 201 ms with a wave going round. (What follows is what
    // the version that saved it did, but that refractory neurons stay at their reset potential since: the wave is a
    // quarter of a millisecond later in the end.)
    let saved = include_bytes!("golden/ring-SPKSAVE1.save");
    for shards in [1, 3] {
        let session = Engine::new()
            .create("restored", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
            .unwrap();
        session.load_saved(saved, shards).unwrap();
        assert_eq!(neurons(&session).iter().map(|n| n.spikes).sum::<u64>(), 50);
        run_for(&session, ms(300));
        let after = neurons(&session);
        assert_eq!(after.iter().map(|n| n.spikes).sum::<u64>(), 125);
        assert_eq!(after[0].last_spike, Some(SimTime::from_nanos(461_926_049)));
    }
}

#[test]
fn a_run_saved_when_inputs_had_lists_of_neurons_continues() {
    // 30 neurons with three inputs (one of them to neurons that aren't in order), saved at 201 ms. What follows is what the
    // version that saved it did.
    let saved = include_bytes!("golden/lists-SPKSAVE2.save");
    for shards in [1, 3] {
        let session = Engine::new()
            .create("restored", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
            .unwrap();
        session.load_saved(saved, shards).unwrap();
        assert_eq!(neurons(&session).iter().map(|n| n.spikes).sum::<u64>(), 120);
        run_for(&session, ms(300));
        let after = neurons(&session);
        let spikes: Vec<u64> = after.iter().map(|n| n.spikes).collect();
        assert_eq!(spikes[..12], [16, 16, 12, 14, 8, 20, 20, 18, 7, 15, 6, 8]);
        assert_eq!(spikes.iter().sum::<u64>(), 315);
        assert_eq!(after[0].last_spike, Some(SimTime::from_nanos(499_033_436)));
        // Saved again, in the form of this version.
        let again = Engine::new()
            .create("again", "(neurons=[(name=placeholder, position=[0, 0, 0])])")
            .unwrap();
        again.load_saved(&session.save().unwrap(), 2).unwrap();
        assert_eq!(neurons(&again), after);
    }
}
