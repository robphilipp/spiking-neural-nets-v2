//! Live frames.

use std::path::Path;
use std::time::{Duration, Instant};

use spikes_api::frame::{Frame, Lod, decode};
use spikes_session::{BuildSettings, Engine, RunSettings, Selection, Session, Speed, ViewSettings, Viewer};
use tempo_runtime::SimDuration;

fn v1(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/networks")
            .join(name),
    )
    .unwrap()
}

fn ring(engine: &Engine) -> Session {
    let session = engine.create("ring", v1("ring.boo")).unwrap();
    session.build(BuildSettings::default()).unwrap();
    session
}

/// Starts the ring (group 1 stimulated) and runs 200 ms as fast as possible.
fn run_ring(session: &Session) {
    let network = session.network();
    let group1: Vec<u32> = network
        .neurons
        .iter()
        .filter(|n| n.name.starts_with("hidden-10"))
        .map(|n| n.index)
        .collect();
    session.stimulate(&group1, 10.0).unwrap();
    session
        .start(RunSettings {
            speed: Speed::AsFastAsPossible,
            duration: Some(SimDuration::from_millis(200)),
            record: None,
        })
        .unwrap();
    assert!(session.wait_for_run(Duration::from_secs(10)));
}

/// Frames until none arrive for 150 ms.
fn collect(viewer: &Viewer) -> Vec<Frame> {
    let mut frames = Vec::new();
    while let Some(bytes) = viewer.recv_timeout(Duration::from_millis(150)) {
        frames.push(decode(&bytes).unwrap());
    }
    frames
}

#[test]
fn frames_carry_every_spike_with_its_time() {
    let engine = Engine::new();
    let session = ring(&engine);
    let viewer = session.attach(ViewSettings::default());
    run_ring(&session);
    let frames = collect(&viewer);
    let mut spikes: Vec<(u32, u64)> = frames
        .iter()
        .flat_map(|f| f.spikes.iter().map(move |&(n, o)| (n, f.time_ns(o))))
        .collect();
    spikes.sort_by_key(|s| s.1);
    assert_eq!(spikes.len(), 25, "the ring's 25 spikes");
    assert_eq!(spikes[0].1, 2_000_000, "first spike at 2 ms");
    assert!(frames.iter().all(|f| f.header.lod == Lod::Exact));
    let seqs: Vec<u32> = frames.iter().map(|f| f.header.seq).collect();
    assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "{seqs:?}");
    assert_eq!(frames.last().unwrap().header.t1_ns, 200_000_000);
}

#[test]
fn a_tight_budget_switches_to_counts_then_cells() {
    let engine = Engine::new();
    let session = ring(&engine);
    // The ring's 25 spikes (25 neurons) arrive in one frame: exactly they take 2 × 104 = 208 bytes, as counts
    // 104 + 56 = 160. 12 kB/s at 16 ms frames is 192 bytes: counts fit, exact spikes don't.
    let tight = session.attach(ViewSettings {
        budget_bytes_per_s: 12_000,
        weights: Selection::Nothing, // spikes only, so the whole budget is theirs
        ..ViewSettings::default()
    });
    let tiny = session.attach(ViewSettings {
        budget_bytes_per_s: 10,
        weights: Selection::Nothing,
        ..ViewSettings::default()
    });
    run_ring(&session);
    for (viewer, lod) in [(&tight, Lod::Counts), (&tiny, Lod::Binned)] {
        let frames = collect(viewer);
        let total: u32 = frames
            .iter()
            .map(|f| {
                f.spikes.len() as u32
                    + f.spike_counts.iter().map(|c| u32::from(c.1)).sum::<u32>()
                    + f.spike_bins.iter().map(|c| c.1).sum::<u32>()
            })
            .sum();
        assert_eq!(total, 25, "{lod:?}: every spike is counted");
        let summary: Vec<_> = frames
            .iter()
            .map(|f| (f.header.lod, f.spikes.len(), f.spike_counts.len(), f.spike_bins.len()))
            .collect();
        assert!(frames.iter().any(|f| f.header.lod == lod), "{lod:?} used: {summary:?}");
    }
}

#[test]
fn membrane_and_weight_selections() {
    let engine = Engine::new();
    let session = engine.create("stdp", v1("stdp-test.boo")).unwrap();
    // Attached before the build: the membrane neuron is observed when the network is built.
    let viewer = session.attach(ViewSettings {
        spikes: Selection::Nothing,
        membrane: vec![2],
        weights: Selection::Neurons(vec![2]),
        ..ViewSettings::default()
    });
    session.build(BuildSettings::default()).unwrap();
    for t in 0..20 {
        session.stimulate(&[0, 1], 10.0).unwrap();
        session
            .step(SimDuration::from_millis(if t % 2 == 0 { 30 } else { 70 }))
            .unwrap();
    }
    let frames = collect(&viewer);
    assert!(frames.iter().all(|f| f.spikes.is_empty()));
    let membrane: Vec<_> = frames.iter().flat_map(|f| f.membrane.clone()).collect();
    assert!(!membrane.is_empty());
    assert!(membrane.iter().all(|m| m.0 == 2), "only the selected neuron");
    let weights: Vec<_> = frames.iter().flat_map(|f| f.weights.clone()).collect();
    assert!(!weights.is_empty() && weights.iter().all(|w| w.0 == 2));
    // The latest weights in the frames match the neuron's synapses.
    let snapshot = session.query_neuron(2).unwrap();
    for (synapse, &(_, w, _)) in snapshot.synapses.iter().enumerate() {
        let last = weights.iter().rev().find(|x| x.1 == synapse as u32).map(|x| x.2);
        assert_eq!(last, Some(w), "synapse {synapse}");
    }
}

#[test]
fn weight_changes_are_reported_only_while_something_uses_them() {
    let engine = Engine::new();
    let session = engine.create("stdp", v1("stdp-test.boo")).unwrap();
    let no_weights = ViewSettings {
        weights: Selection::Nothing,
        ..ViewSettings::default()
    };
    let viewer = session.attach(no_weights.clone());
    session.build(BuildSettings::default()).unwrap();
    let run = |record: Option<std::path::PathBuf>| {
        let notices = session.notices();
        let before = session.frame_stats().events;
        session.stimulate(&[0, 1], 10.0).unwrap();
        session
            .start(RunSettings {
                speed: Speed::AsFastAsPossible,
                duration: Some(SimDuration::from_millis(100)),
                record,
            })
            .unwrap();
        assert!(session.wait_for_run(Duration::from_secs(10)));
        let frames = collect(&viewer);
        let recorded = notices.try_iter().find_map(|n| match n {
            spikes_session::SessionNotice::RunEnded { recording, .. } => recording.map(|r| r.rows.weights),
            _ => None,
        });
        let spikes: usize = frames.iter().map(|f| f.spikes.len()).sum();
        let weights: usize = frames.iter().map(|f| f.weights.len()).sum();
        let events = session.frame_stats().events - before;
        assert!(spikes > 0);
        (events > spikes as u64, weights > 0, recorded)
    };
    // (reported at all, shown, recorded)
    assert_eq!(run(None), (false, false, None), "nothing uses them");
    session.update_view(&viewer, ViewSettings::default());
    assert_eq!(run(None), (true, true, None), "a viewer shows them");
    session.update_view(&viewer, no_weights);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("weights-on-demand");
    let _ = std::fs::remove_dir_all(&dir);
    let (reported, shown, recorded) = run(Some(dir));
    assert!(
        reported && !shown && recorded.unwrap() > 0,
        "a recording gets them without a viewer"
    );
    assert_eq!(run(None), (false, false, None), "the recording ended");
}

/// The latest weights in some frames.
fn latest_weights(frames: &[Frame]) -> std::collections::BTreeMap<(u32, u32), f32> {
    let weights = frames.iter().flat_map(|f| &f.weights);
    weights.map(|&(post, synapse, w)| ((post, synapse), w)).collect()
}

/// A viewer has the weights looked at from time to time: it isn't told of every change, but of where they came to.
#[test]
fn a_viewer_hears_where_the_weights_came_to() {
    let engine = Engine::new();
    let session = engine.create("line", v1("line-sensor-layers-wta.boo")).unwrap();
    let network = session.build(BuildSettings::default()).unwrap();
    let first: std::collections::BTreeMap<_, _> = network
        .synapses
        .iter()
        .map(|s| ((s.post, s.synapse), s.weight))
        .collect();
    let inputs: Vec<u32> = (0..network.neurons.len() as u32)
        .filter(|&i| network.neurons.get(i).unwrap().name.starts_with("input-"))
        .collect();
    session
        .add_input(spikes_session::InputSpec::Poisson {
            targets: inputs.into(),
            rate_hz: 2_000.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    let run = |record: Option<std::path::PathBuf>| {
        let (notices, before) = (session.notices(), session.frame_stats().events);
        session
            .start(RunSettings {
                speed: Speed::AsFastAsPossible,
                duration: Some(SimDuration::from_millis(500)),
                record,
            })
            .unwrap();
        assert!(session.wait_for_run(Duration::from_secs(20)));
        let changes = notices.try_iter().find_map(|n| match n {
            spikes_session::SessionNotice::RunEnded { recording, .. } => recording.map(|r| r.rows.weights),
            _ => None,
        });
        (session.frame_stats().events - before, changes)
    };
    let weights_only = ViewSettings {
        spikes: Selection::Nothing,
        ..ViewSettings::default()
    };
    let viewer = session.attach(weights_only);
    let check = |latest: &std::collections::BTreeMap<(u32, u32), f32>| {
        for i in 0..network.neurons.len() as u32 {
            let now = session.query_neuron(i).unwrap();
            for (synapse, &(_, w, _)) in (0..).zip(&now.synapses) {
                let key = (i, synapse);
                assert_eq!(latest.get(&key).unwrap_or(&first[&key]), &w, "{key:?}");
            }
        }
    };
    let (events, _) = run(None);
    let mut latest = latest_weights(&collect(&viewer));
    assert!(latest.len() > 500, "{} weights changed", latest.len());
    check(&latest);
    // Recorded, every change is told, and the viewer has the last of them.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("weights-every-change");
    let _ = std::fs::remove_dir_all(&dir);
    let changes = run(Some(dir)).1.unwrap();
    latest.append(&mut latest_weights(&collect(&viewer)));
    check(&latest);
    assert!(events < changes / 2, "{events} events, {changes} changes");
    // The weights as they are when it's paused, and then nothing more.
    session
        .start(RunSettings {
            speed: Speed::Factor(1.0),
            duration: None,
            record: None,
        })
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    session.pause().unwrap();
    latest.append(&mut latest_weights(&collect(&viewer)));
    check(&latest);
    let events = session.frame_stats().events;
    assert!(collect(&viewer).is_empty() && session.frame_stats().events == events);
    session.stop().unwrap();
    assert!(session.wait_for_run(Duration::from_secs(10)));
    engine.close(session.id()).unwrap();
}

/// A viewer that can't take all the weights in each frame gets them in fewer.
#[test]
fn weights_come_as_often_as_the_budget_allows() {
    let engine = Engine::new();
    let session = engine.create("line", v1("line-sensor-layers-wta.boo")).unwrap();
    let network = session.build(BuildSettings::default()).unwrap();
    session
        .add_input(spikes_session::InputSpec::Poisson {
            targets: (0..network.neurons.len() as u32).collect(),
            rate_hz: 2_000.0,
            mv: 6.0,
            duration: None,
        })
        .unwrap();
    // Each look finds a few hundred weights changed, 12 bytes each.
    let view = |budget| ViewSettings {
        frame: Duration::from_millis(10),
        budget_bytes_per_s: budget,
        spikes: Selection::Nothing,
        ..ViewSettings::default()
    };
    let count = |budget| {
        let viewer = session.attach(view(budget));
        session
            .start(RunSettings {
                speed: Speed::Factor(1.0),
                duration: Some(SimDuration::from_millis(500)),
                record: None,
            })
            .unwrap();
        let mut frames = Vec::new();
        while !session.wait_for_run(Duration::from_millis(5)) {
            frames.extend(std::iter::from_fn(|| viewer.try_recv()));
        }
        let with_weights = |f: &Vec<u8>| !decode(f).unwrap().weights.is_empty();
        frames.iter().filter(|f| with_weights(f)).count()
    };
    let (plenty, little) = (count(8 << 20), count(20_000));
    assert!(plenty > 15 && (1..=6).contains(&little), "{plenty} and {little}");
    engine.close(session.id()).unwrap();
}

#[test]
fn a_slow_viewer_loses_frames_not_time() {
    let engine = Engine::new();
    let session = ring(&engine);
    let viewer = session.attach(ViewSettings {
        frame: Duration::from_millis(5),
        ..ViewSettings::default()
    });
    session
        .start(RunSettings {
            speed: Speed::Factor(1.0),
            duration: None,
            record: None,
        })
        .unwrap();
    std::thread::sleep(Duration::from_millis(300)); // not reading
    // Now read promptly for 150 ms (the run is still going, so frames keep coming).
    let mut frames = Vec::new();
    let until = std::time::Instant::now() + Duration::from_millis(150);
    while std::time::Instant::now() < until {
        if let Some(bytes) = viewer.recv_timeout(Duration::from_millis(20)) {
            frames.push(decode(&bytes).unwrap());
        }
    }
    session.stop().unwrap();
    let last = &frames.last().unwrap().header;
    assert!(last.dropped_frames > 10, "{last:?}");
    assert!(
        last.t1_ns >= 400_000_000,
        "the run kept to the clock: {} ms",
        last.t1_ns / 1_000_000
    );
    assert!((0.9..1.1).contains(&last.speed));
}

#[test]
fn viewers_survive_a_rebuild() {
    let engine = Engine::new();
    let session = ring(&engine);
    let viewer = session.attach(ViewSettings::default());
    run_ring(&session);
    let first = collect(&viewer).iter().map(|f| f.spikes.len()).sum::<usize>();
    session.build(BuildSettings::default()).unwrap();
    run_ring(&session);
    let second = collect(&viewer).iter().map(|f| f.spikes.len()).sum::<usize>();
    assert_eq!((first, second), (25, 25));
}

#[test]
fn frames_keep_coming_after_stop_and_rebuild() {
    // Rebuilding resets simulation time to zero. A frame made from the old run's clock just after the reset
    // used to make a frame end before it started: an overflow that killed the session's frames for good.
    let engine = Engine::new();
    let session = ring(&engine);
    let viewer = session.attach(ViewSettings {
        frame: Duration::from_millis(2),
        ..ViewSettings::default()
    });
    for round in 0..15 {
        session
            .build(BuildSettings {
                shards: 2,
                ..BuildSettings::default()
            })
            .unwrap();
        session
            .start(RunSettings {
                speed: Speed::Factor(1.0),
                duration: None,
                record: None,
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(40 + round * 7));
        session.stop().unwrap();
        // Frames arrive for this run: at least one ends past 20 ms of this run's time.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut latest = 0;
        while std::time::Instant::now() < deadline && latest < 20_000_000 {
            if let Some(bytes) = viewer.recv_timeout(Duration::from_millis(20)) {
                latest = latest.max(decode(&bytes).unwrap().header.t1_ns);
            }
        }
        assert!(
            latest >= 20_000_000,
            "round {round}: frames stopped (latest t1 {latest} ns)"
        );
        while viewer.try_recv().is_some() {}
    }
}

#[test]
fn behind_the_clock_keeps_the_runs_lag_once_it_has_ended() {
    // A run's clock keeps going after its simulation stops: a frame made later used to report the time since the
    // end as lag. A viewer attached well after the end gets a frame at once; it shows the lag the run had.
    tempo_testkit::with_timeout(Duration::from_secs(60), "behind_the_clock", || {
        let engine = Engine::new();
        let session = ring(&engine);
        session
            .start(RunSettings {
                speed: Speed::Factor(1.0),
                duration: Some(SimDuration::from_millis(100)),
                record: None,
            })
            .unwrap();
        assert!(session.wait_for_run(Duration::from_secs(10)));
        std::thread::sleep(Duration::from_millis(400));
        let viewer = session.attach(ViewSettings {
            frame: Duration::from_millis(5),
            ..ViewSettings::default()
        });
        let frame = decode(&viewer.recv_timeout(Duration::from_secs(2)).expect("a frame")).unwrap();
        assert!(
            frame.header.lag_ms < 100.0,
            "lag {} ms: it counts the time since the run ended",
            frame.header.lag_ms
        );
    })
}

/// The thread that makes the frames holds the lock on the run's events nearly all the time. A rebuild needs that lock, and
/// waited for it by chance, up to minutes.
#[test]
fn rebuilding_an_open_session_does_not_wait_for_the_frame_thread() {
    let session = Engine::new()
        .create("t", "(neurons=[(name=a, position=[0, 0, 0])])")
        .unwrap();
    let mut slowest = Duration::ZERO;
    for _ in 0..40 {
        let started = Instant::now();
        session.build(BuildSettings::default()).unwrap();
        slowest = slowest.max(started.elapsed());
        // Long enough for the thread to be waiting for events of the new run.
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        slowest < Duration::from_secs(1),
        "the slowest of 40 builds took {slowest:?}"
    );
}

/// A viewer that doesn't read for a while misses frames. If the run's last frame was among them, no other followed, and
/// the viewer went on showing the time of the last one it got.
#[test]
fn a_viewer_that_fell_behind_still_learns_where_the_run_ended() {
    let engine = Engine::new();
    let session = ring(&engine);
    let viewer = session.attach(ViewSettings {
        frame: Duration::from_millis(2),
        ..ViewSettings::default()
    });
    session
        .start(RunSettings {
            speed: Speed::Factor(1.0),
            duration: Some(SimDuration::from_millis(60)),
            record: None,
        })
        .unwrap();
    assert!(session.wait_for_run(Duration::from_secs(10)));
    std::thread::sleep(Duration::from_millis(50));
    let frames = collect(&viewer);
    let last = &frames.last().expect("frames").header;
    assert_eq!(last.t1_ns, 60_000_000);
    assert!(last.dropped_frames > 0);
    // Once it has the end, nothing more comes, and waiting for room didn't count as dropping.
    assert!(viewer.recv_timeout(Duration::from_millis(50)).is_none());
    assert!(last.dropped_frames < 40, "{} dropped", last.dropped_frames);
}
