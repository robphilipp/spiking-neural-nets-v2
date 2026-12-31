//! Saving a run while it goes on, by hand or by itself: the run is none the worse for it, and what was saved is the run as
//! it was then, in one process and on clusters.

use std::io::Cursor;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use spikes_record::EventTable;
use spikes_session::{
    AutoSave, BuildSettings, Engine, InputSpec, NeuronSnapshot, RunSettings, SaveFile, Session, SessionNotice, Speed,
    State, saved_runs,
};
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

/// The same, computed in steps. (Nothing with noise or decay can be.)
fn in_steps() -> String {
    NET.replacen("(\n", "(\ntime_step=0.1 ms,\n", 1)
        .replace("decay=(time=1500 ms), ", "")
        .replace(
            "random=(box",
            "membrane_noise=0 mV, refractory_period=3 ms, random=(box",
        )
}

const END: u64 = 300;

fn ms(v: u64) -> SimDuration {
    SimDuration::from_millis(v)
}

fn at(v: u64) -> SimTime {
    SimTime::from_start(ms(v))
}

/// A directory of its own for a test.
fn directory(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("saves-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Starts `n` node agents in this process, which put their files in `parts`; returns their addresses.
fn agents(n: usize, parts: &Path) -> Vec<String> {
    (0..n)
        .map(|_| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let parts = parts.to_path_buf();
            std::thread::spawn(move || spikes_session::cluster::serve_node(listener, parts));
            addr
        })
        .collect()
}

fn neurons(session: &Session) -> Vec<NeuronSnapshot> {
    (0..session.network().neurons.len() as u32)
        .map(|i| session.query_neuron(i).unwrap())
        .collect()
}

/// The network with its input, built on these nodes (none: this process).
fn built(text: &str, nodes: Vec<String>) -> Session {
    let session = Engine::new().create("a run", text).unwrap();
    session.set_nodes(nodes).unwrap();
    session
        .build(BuildSettings {
            seed: 9,
            shards: 2,
            ..BuildSettings::default()
        })
        .unwrap();
    session
        .add_input(InputSpec::Poisson {
            targets: (0..120).collect(),
            rate_hz: 3_000.0,
            mv: 12.0,
            duration: Some(ms(250)),
        })
        .unwrap();
    session
}

fn start(session: &Session, speed: Speed, record: Option<PathBuf>) {
    let duration = at(END) - session.sim_time();
    session
        .start(RunSettings {
            speed,
            duration: Some(duration),
            record,
        })
        .unwrap();
}

fn finish(session: &Session) {
    assert!(session.wait_for_run(Duration::from_secs(60)), "the run should end");
    assert_eq!((session.failure(), session.state()), (None, State::Ready));
}

/// Saves a paused run until that's at the same time again and again: a run that couldn't keep up first gets to where it was
/// paused, and nodes that go by their own clocks take a moment to hear of it. After that, it's a paused run that doesn't get
/// any further by being saved.
fn save_paused(session: &Session) -> (Vec<u8>, SimTime) {
    let mut times = Vec::new();
    loop {
        let (bytes, then) = session.save_to(Cursor::new(Vec::new())).unwrap();
        times.push(then);
        if times.len() > 3 && times[times.len() - 4..].iter().all(|&t| t == then) {
            return (bytes.into_inner(), then);
        }
        assert!(times.len() < 200, "it isn't paused: {times:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A recording's rows as text, sorted.
fn rows(dir: &Path) -> Vec<Vec<String>> {
    let table = |table: &EventTable| {
        let table = spikes_record::read_table(&dir.join(table.file())).unwrap();
        let mut rows: Vec<String> = (0..table.num_rows())
            .map(|i| (table.slice(i, 1).columns().iter()).map(|c| format!("{c:?}")).collect())
            .collect();
        rows.sort_unstable();
        rows
    };
    EventTable::ALL.iter().map(table).collect()
}

/// A saved run, continued to the end on other nodes: every neuron's state then.
fn continued(saved: &[u8], nodes: Vec<String>) -> Vec<NeuronSnapshot> {
    let session = Engine::new().create("continued", NET).unwrap();
    session.set_nodes(nodes).unwrap();
    session.load_saved(saved, 3).unwrap();
    start(&session, Speed::AsFastAsPossible, None);
    finish(&session);
    let states = neurons(&session);
    session.leave_cluster();
    states
}

/// The run saves itself again and again, on so many machines, while it's recorded.
fn saves_itself(test: &'static str, text: String, machines: &'static [usize]) {
    tempo_testkit::with_timeout(Duration::from_secs(120), test, move || {
        let dir = directory(test);
        let reference = built(&text, Vec::new());
        start(&reference, Speed::AsFastAsPossible, Some(dir.join("reference")));
        finish(&reference);
        let (expected, recorded) = (neurons(&reference), rows(&dir.join("reference")));
        let spikes: u64 = expected.iter().map(|n| n.spikes).sum();
        assert!(spikes > 300, "the network is active: {spikes}");
        for &there in machines {
            let what = format!("{there} agents");
            let parts = dir.join("parts");
            let session = built(&text, agents(there, &parts));
            let notices = session.notices();
            let into = dir.join(format!("saves-{there}"));
            let every = Duration::from_millis(20);
            session
                .set_auto_save(Some(AutoSave {
                    every,
                    into: into.clone(),
                }))
                .unwrap();
            let recording = dir.join(format!("recording-{there}"));
            // Slowly, until it has saved itself a few times; the rest as fast as it can.
            start(&session, Speed::Factor(0.1), Some(recording.clone()));
            let mut told: Vec<SaveFile> = Vec::new();
            let mut hear = |notice: SessionNotice| match notice {
                SessionNotice::RunSaved(save) => told.push(save),
                SessionNotice::SaveFailed(why) => panic!("{what}: {why}"),
                _ => {}
            };
            let mut heard = 0;
            while heard < 4 {
                let notice = notices.recv_timeout(Duration::from_secs(20)).expect("a notice");
                heard += usize::from(matches!(notice, SessionNotice::RunSaved(_)));
                hear(notice);
            }
            assert_eq!(session.state(), State::Running, "{what}");
            session.set_speed(Speed::AsFastAsPossible).unwrap();
            finish(&session);
            assert_eq!(neurons(&session), expected, "{what}");
            assert!(rows(&recording) == recorded, "{what}: another recording");
            session.leave_cluster();
            // It told of each save, and the last two are there.
            notices.try_iter().for_each(&mut hear);
            let kept = saved_runs(&into);
            assert_eq!(kept[..], told[told.len() - 2..], "{what}");
            assert!(kept.iter().all(|s| s.automatic && s.name == "a_run" && s.at_ms > 0.0));
            assert_eq!(std::fs::read_dir(&into).unwrap().count(), kept.len());
            if there > 0 {
                let left = std::fs::read_dir(&parts).unwrap().count();
                assert_eq!(left, 0, "the nodes' files are gone");
            }
            for (save, on) in kept.iter().zip([0, 2]) {
                let bytes = std::fs::read(into.join(&save.id)).unwrap();
                let states = continued(&bytes, agents(on, &parts));
                let from = save.at_ms;
                assert_eq!(states, expected, "{what}, continued from {from} ms on {on} agents");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    })
}

#[test]
fn a_run_that_saves_itself_goes_like_one_that_doesnt() {
    saves_itself(
        "a_run_that_saves_itself_goes_like_one_that_doesnt",
        NET.into(),
        &[0, 1, 3],
    );
}

#[test]
fn a_run_in_steps_that_saves_itself_does_too() {
    saves_itself("a_run_in_steps_that_saves_itself_does_too", in_steps(), &[0, 2]);
}

/// Paused, a run can be saved without getting any further by that.
#[test]
fn a_paused_run_is_saved_where_it_is_and_goes_on() {
    tempo_testkit::with_timeout(
        Duration::from_secs(120),
        "a_paused_run_is_saved_where_it_is_and_goes_on",
        || {
            let dir = directory("paused");
            let reference = built(NET, Vec::new());
            start(&reference, Speed::AsFastAsPossible, None);
            finish(&reference);
            let expected = neurons(&reference);
            for there in [0, 2] {
                let session = built(NET, agents(there, &dir));
                start(&session, Speed::Factor(0.2), None);
                std::thread::sleep(Duration::from_millis(200));
                session.pause().unwrap();
                let (first, then) = save_paused(&session);
                assert!(at(10) < then && then < at(200), "{there} agents: {then}");
                // (At the end of a window, or where the next would begin.)
                let paused_at = session.sim_time();
                assert!(then <= paused_at + ms(10), "{there} agents: {then}, not {paused_at}");
                assert_eq!(session.state(), State::Paused);
                // Requests are still answered, and it can be stepped.
                let before = neurons(&session);
                assert!(before.iter().any(|n| n.spikes > 0));
                session.step(ms(30)).unwrap();
                let begun = Instant::now();
                let later = loop {
                    let (_, later) = save_paused(&session);
                    if later > paused_at + ms(20) {
                        break later;
                    }
                    assert!(begun.elapsed() < Duration::from_secs(20), "it doesn't get on: {later}");
                };
                assert!(later <= paused_at + ms(40), "{there} agents: {later}");
                session.set_speed(Speed::AsFastAsPossible).unwrap();
                session.resume().unwrap();
                finish(&session);
                assert_eq!(neurons(&session), expected, "{there} agents");
                session.leave_cluster();
                assert_eq!(continued(&first, agents(2 - there, &dir)), expected, "{there} agents");
            }
            std::fs::remove_dir_all(&dir).unwrap();
        },
    )
}

/// Each node by its own clock: they come together for each save, and go on from there.
#[test]
fn a_best_effort_run_can_be_saved_too() {
    tempo_testkit::with_timeout(Duration::from_secs(120), "a_best_effort_run_can_be_saved_too", || {
        let dir = directory("best-effort");
        let session = built(NET, agents(2, &dir));
        session.set_lockstep(false);
        let began = Instant::now();
        start(&session, Speed::Factor(0.2), None);
        let mut saved = Vec::new();
        for _ in 0..6 {
            let (bytes, then) = session.save_to(Cursor::new(Vec::new())).unwrap();
            assert!(saved.last().is_none_or(|&(_, before)| then > before));
            saved.push((bytes.into_inner(), then));
            std::thread::sleep(Duration::from_millis(20));
        }
        // Paused, too.
        session.pause().unwrap();
        save_paused(&session);
        session.resume().unwrap();
        finish(&session);
        assert_eq!(session.sim_time(), at(END));
        // It took the time it should: the clock stood still during the saves, and only then.
        let took = began.elapsed();
        assert!(took >= Duration::from_millis(1500), "{took:?}");
        let spikes: u64 = neurons(&session).iter().map(|n| n.spikes).sum();
        session.leave_cluster();
        assert!(spikes > 300, "the network is active: {spikes}");
        for (bytes, then) in [&saved[1], saved.last().unwrap()] {
            let states = continued(bytes, Vec::new());
            let again: u64 = states.iter().map(|n| n.spikes).sum();
            // (Not the same: some spikes were late. But the same kind of run.)
            assert!(
                again.abs_diff(spikes) < spikes / 5,
                "from {then}: {again} spikes, not {spikes}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    })
}

/// However a run ends while someone wants to save it, the save has an answer, and is the run as it was then or at its end.
#[test]
fn a_run_can_end_while_it_is_saved() {
    tempo_testkit::with_timeout(Duration::from_secs(120), "a_run_can_end_while_it_is_saved", || {
        let dir = directory("ends");
        for (there, lockstep) in [(0, true), (2, true), (2, false)] {
            let session = built(NET, agents(there, &dir));
            session.set_lockstep(lockstep);
            let mut last = SimTime::ZERO;
            for i in 0..20u64 {
                // It ends by itself or is stopped, paced or not, sooner or later.
                let speed = if i % 4 == 3 {
                    Speed::AsFastAsPossible
                } else {
                    Speed::Factor(1.0)
                };
                session
                    .start(RunSettings {
                        speed,
                        duration: (i % 2 == 0).then_some(ms(8)),
                        record: None,
                    })
                    .unwrap();
                let saving = session.clone();
                let saved = std::thread::spawn(move || saving.save_to(Cursor::new(Vec::new())));
                std::thread::sleep(Duration::from_micros(i * 500));
                if i % 2 == 1 {
                    session.stop().unwrap();
                }
                let (bytes, then) = saved.join().unwrap().unwrap();
                finish(&session);
                assert!(
                    last <= then && then <= session.sim_time(),
                    "{last} {then} {}",
                    session.sim_time()
                );
                assert!(!bytes.get_ref().is_empty());
                last = then;
            }
            session.leave_cluster();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    })
}

/// One that can't save itself says so, goes on, and saves itself once it can.
#[test]
fn a_run_that_cant_save_itself_goes_on() {
    tempo_testkit::with_timeout(Duration::from_secs(120), "a_run_that_cant_save_itself_goes_on", || {
        let dir = directory("cant");
        // (There are files where directories should be: here, and on the other node.)
        let (into, parts) = (dir.join("saves"), dir.join("parts"));
        std::fs::write(&into, b"in the way").unwrap();
        std::fs::write(&parts, b"in the way").unwrap();
        let session = built(NET, agents(1, &parts));
        let notices = session.notices();
        start(&session, Speed::Factor(0.2), None);
        let every = Duration::from_millis(20);
        session
            .set_auto_save(Some(AutoSave {
                every,
                into: into.clone(),
            }))
            .unwrap();
        let next = |wanted: &dyn Fn(&SessionNotice) -> bool| loop {
            let notice = notices.recv_timeout(Duration::from_secs(20)).expect("a notice");
            if wanted(&notice) {
                break;
            }
        };
        next(
            &|n| matches!(n, SessionNotice::SaveFailed(why) if why.contains("couldn't save") && !why.contains("node ")),
        );
        std::fs::remove_file(&into).unwrap();
        next(
            &|n| matches!(n, SessionNotice::SaveFailed(why) if why.contains("couldn't save") && why.contains("node ")),
        );
        assert_eq!(session.state(), State::Running);
        std::fs::remove_file(&parts).unwrap();
        next(&|n| matches!(n, SessionNotice::RunSaved(_)));
        // Switched off, it saves no more.
        session.set_auto_save(None).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let before = saved_runs(&into);
        std::thread::sleep(Duration::from_millis(100));
        assert!(!before.is_empty() && saved_runs(&into) == before);
        // One made by hand isn't automatic, and stays.
        let by_hand = session.save_in(&into, "by hand").unwrap();
        assert_eq!((by_hand.name.as_str(), by_hand.automatic), ("by_hand", false));
        session.set_speed(Speed::AsFastAsPossible).unwrap();
        finish(&session);
        session.leave_cluster();
        assert!(saved_runs(&into).contains(&by_hand));
        std::fs::remove_dir_all(&dir).unwrap();
    })
}
