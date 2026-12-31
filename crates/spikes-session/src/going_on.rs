//! Going on after a failure.
//!
//! A run that fails, because a machine of its cluster is lost for example, can go on from the last save there is of it
//! ([`Session::go_on`]): on the machines that are left, or on others, and otherwise as it was started. What it did after the
//! save it does again. And what it recorded of that is cut off first, so there is one recording, as if nothing had happened.
//!
//! For that, each save comes with [what there was of the run](SoFar) besides its state at that moment: how often its neurons
//! had fired until then, which is in its file, and [how far its recording had got](Recorded), which the session knows as long
//! as it's there.

use std::path::{Path, PathBuf};

use spikes_record::{Marker, Marks, RecordError, Recorder, SensorMarks};
use tempo_runtime::{SimDuration, SimTime};

use crate::cluster::{NodeSplit, answers};
use crate::overview::CountsThen;
use crate::parts::{Leftover, Part};
use crate::{RunSettings, Session, SessionError};

/// What to go on with after a failure (see [`Session::go_on`]).
#[derive(Clone, Debug, Default)]
pub struct GoOn {
    /// How many shards run here.
    pub shards: usize,
    /// The node agents to go on with, as for [`Session::set_nodes`]. Those that don't answer are left out.
    pub nodes: Vec<String>,
    /// How the network is divided between them (see [`Session::set_split`]).
    pub split: NodeSplit,
    /// The shortest delay between them (see [`Session::set_node_delay`]).
    pub node_delay: SimDuration,
}

/// How a run went on after a failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WentOn {
    /// From when on.
    pub from: SimTime,
    /// The node agents that were left out, each with why.
    pub without: Vec<(String, String)>,
    /// The run is recorded, but not where it was before, and why not: this is another recording.
    pub new_recording: Option<String>,
}

/// How a run was started.
#[derive(Clone, Debug)]
pub(crate) struct Started {
    /// It was to end then.
    pub(crate) end: SimTime,
    /// The recording's directory.
    pub(crate) record: Option<PathBuf>,
}

/// A run that failed.
#[derive(Debug)]
pub(crate) struct Failed {
    pub(crate) why: String,
    pub(crate) started: Started,
    /// Copies of the other nodes' parts of the recording: nobody needs them once it can't go on any more.
    pub(crate) copies: Option<Leftover>,
}

/// How far a run's recording had got at the moment of a save.
#[derive(Clone, Debug)]
pub(crate) struct Recorded {
    pub(crate) dir: PathBuf,
    /// How many neurons and synapses it lists.
    pub(crate) listed: (u64, u64),
    pub(crate) own: Marks,
    pub(crate) sensors: SensorMarks,
    /// What the other nodes had recorded.
    pub(crate) parts: Vec<Part>,
}

/// Where a run is to be recorded.
#[derive(Clone, Debug)]
pub(crate) enum RecordInto {
    /// In a new recording.
    New(PathBuf),
    /// Where it was before, from there on.
    Again(Recorded),
}

impl RecordInto {
    pub(crate) fn dir(&self) -> &Path {
        match self {
            Self::New(dir) | Self::Again(Recorded { dir, .. }) => dir,
        }
    }

    /// What there is already of what other nodes recorded.
    pub(crate) fn parts(&self) -> Vec<Part> {
        match self {
            Self::New(_) => Vec::new(),
            Self::Again(recorded) => recorded.parts.clone(),
        }
    }
}

/// The recording of the run that goes on.
#[derive(Clone)]
pub(crate) struct Recording {
    pub(crate) dir: PathBuf,
    pub(crate) listed: (u64, u64),
    pub(crate) marker: Marker,
    /// What other nodes recorded of it before a failure, from which it has gone on.
    pub(crate) earlier: Vec<Part>,
}

impl Recording {
    pub(crate) fn new(recorder: &Recorder, dir: &Path, earlier: Vec<Part>) -> Self {
        Self {
            dir: dir.to_path_buf(),
            listed: recorder.listed(),
            marker: recorder.marker(),
            earlier,
        }
    }
}

/// What there was of a run besides its state, at the moment it was saved.
#[derive(Default)]
pub(crate) struct SoFar {
    /// How often its neurons had fired.
    pub(crate) counts: Option<CountsThen>,
    /// How far its recording had got, if there is one: what was recorded here, and what sensors sent.
    pub(crate) recorded: Option<Result<(Marks, SensorMarks), RecordError>>,
}

impl Session {
    /// After a failure: the time of the last save there is of the run, from which it can [go on](Self::go_on).
    pub fn can_go_on_from(&self) -> Option<SimTime> {
        self.saves().can_go_on_from()
    }

    /// Goes on with the run that failed, from the last save there is of it (its own or one that was asked for): builds the
    /// network with these settings, on those of the node agents that answer, and starts it as it was: at the same speed, until
    /// the same time. If it was recorded, the recording goes on, too: what came after the save is cut off, and the run records
    /// it again. If that can't be, there's a new one from there on.
    ///
    /// The result is the same as without the failure, but for input from outside, which isn't repeated, and for best-effort
    /// runs, which are never the same twice.
    ///
    /// # Errors
    /// If no run failed, or there's no save of it; those of [`Self::load_saved`] and [`Self::start`]. It can then be tried
    /// again, with other nodes for example.
    pub fn go_on(&self, with: GoOn) -> Result<WentOn, SessionError> {
        let Some((failed, saves)) = self.saves().take_failed() else {
            return Err(SessionError::State {
                state: self.state(),
                action: "go on after a failure of",
            });
        };
        let went_on = self.go_on_after(&failed, &saves, with);
        if went_on.is_ok() || self.saves().why_it_failed().is_some() {
            // It's another run now (which may have failed, too).
            if let Some(copies) = failed.copies {
                copies.keep_if(|dir| self.records_into(dir));
            }
        } else {
            self.saves().put_back(failed, saves);
            self.fail_again();
        }
        went_on
    }

    fn go_on_after(&self, failed: &Failed, saves: &[Taken], with: GoOn) -> Result<WentOn, SessionError> {
        let Some(last) = last_of(saves, &failed.started) else {
            return Err(SessionError::Invalid(
                "there's no save of the run to go on from: it has to start again".into(),
            ));
        };
        let save = &saves[last];
        let file = std::fs::File::open(&save.file).map_err(crate::pieces::not_restored)?;
        let without = self.build_on_those_that_answer(&with)?;
        self.load_saved_from(file, with.shards)?;
        self.saves().go_on_from(saves[..=last].to_vec());

        let Started { end, record } = &failed.started;
        let run = |record| RunSettings {
            speed: self.speed(),
            duration: (*end != SimTime::MAX).then(|| end.saturating_duration_since(save.at)),
            record,
        };
        let new = |dir: &Path| {
            let dir = dir.with_file_name(self.recording_name(""));
            (Some(dir.clone()), Some(RecordInto::New(dir)))
        };
        let mut new_recording = None;
        match (record, &save.recorded) {
            (None, _) => self.start(run(None))?,
            (Some(dir), Ok(Some(recorded))) if recorded.dir == *dir => {
                let started = self.start_into(run(Some(dir.clone())), Some(RecordInto::Again(recorded.clone())));
                match started {
                    // (It hasn't started: the recording can't go on.)
                    Err(SessionError::Record(why)) if self.state() == crate::State::Ready => {
                        let (record, into) = new(dir);
                        self.start_into(run(record), into)?;
                        new_recording = Some(why);
                    }
                    started => started?,
                }
            }
            (Some(dir), recorded) => {
                let (record, into) = new(dir);
                self.start_into(run(record), into)?;
                new_recording = Some(match recorded {
                    Err(why) => why.clone(),
                    Ok(_) => "the save is from before the recording began".into(),
                });
            }
        }
        Ok(WentOn {
            from: save.at,
            without,
            new_recording,
        })
    }

    /// From the next build on, runs on those of the nodes that answer. The others, and why each doesn't.
    fn build_on_those_that_answer(&self, with: &GoOn) -> Result<Vec<(String, String)>, SessionError> {
        let there: Vec<Result<(), String>> = std::thread::scope(|scope| {
            let asked: Vec<_> = (with.nodes.iter())
                .map(|node| scope.spawn(move || answers(node)))
                .collect();
            asked.into_iter().map(|asked| asked.join().expect("no panic")).collect()
        });
        let (mut nodes, mut split, mut without) = (Vec::new(), with.split.clone(), Vec::new());
        for (node, there) in with.nodes.iter().zip(there) {
            match there {
                Ok(()) => nodes.push(node.clone()),
                Err(why) => {
                    split.leave_out(nodes.len());
                    without.push((node.clone(), why));
                }
            }
        }
        self.set_nodes(nodes)?;
        self.set_split(split)?;
        self.set_node_delay(with.node_delay)?;
        Ok(without)
    }
}

/// A file with a save of a run, and what else there is to know to go on from it.
#[derive(Clone, Debug)]
pub(crate) struct Taken {
    pub(crate) file: PathBuf,
    pub(crate) at: SimTime,
    /// How far the recording had got, if there was one; or why that isn't known.
    pub(crate) recorded: Result<Option<Recorded>, String>,
}

/// The save to go on from with a run that `started` like that: the last one that's still there. If the run was recorded, it's the
/// last one its recording can go on from, if any can. (A machine that was lost during a save may have taken its part of
/// the recording along, and only the save before has that.)
pub(crate) fn last_of(saves: &[Taken], started: &Started) -> Option<usize> {
    let of_this = |save: &Taken| matches!(&save.recorded, Ok(Some(r)) if started.record.as_ref() == Some(&r.dir));
    let last = |wanted: &dyn Fn(&Taken) -> bool| saves.iter().rposition(|save| wanted(save) && save.file.exists());
    last(&of_this).or_else(|| last(&|_| true))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    use spikes_record::EventTable;

    use super::*;
    use crate::{AutoSave, BuildSettings, Engine, InputSpec, OverviewQuery, SessionNotice, Speed, State};

    const NET: &str = "(
time_step=0.1 ms,
synapse_types=[
    (name=stdp_hard, release=(), learning=stdp_hard),
    (name=fixed, release=()),
],
populations=[
    (name=exc, membrane_noise=0 mV, refractory_period=3 ms, conduction_speed=1 m/s, count=120,
        random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
    (name=inh, membrane_noise=0 mV, refractory_period=3 ms, inhibitory=true, count=30,
        random=(box=(corner=[0, 0, 0], size=[300 µm, 300 µm, 300 µm]))),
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

    /// The same, computed event by event.
    fn event_by_event() -> String {
        NET.replacen("time_step=0.1 ms,\n", "", 1)
            .replace("membrane_noise=0 mV, refractory_period=3 ms, ", "")
    }

    const END: SimDuration = SimDuration::from_millis(400);

    /// Where a node agent in a process of its own puts its files.
    const PARTS: &str = "SPIKES_TEST_PARTS";

    #[test]
    fn a_recorded_run_goes_on_from_a_save_that_its_recording_can_go_on_from() {
        let dir = directory("last-of");
        let save = |ms: u64, recorded: Result<Option<&str>, &str>| {
            let file = dir.join(ms.to_string());
            std::fs::write(&file, "").unwrap();
            let recorded = recorded.map(|into| {
                into.map(|into| Recorded {
                    dir: into.into(),
                    listed: (0, 0),
                    own: Marks::default(),
                    sensors: SensorMarks::default(),
                    parts: Vec::new(),
                })
            });
            Taken {
                file,
                at: SimTime::from_start(SimDuration::from_millis(ms)),
                recorded: recorded.map_err(Into::into),
            }
        };
        let started = |record: Option<&str>| Started {
            end: SimTime::MAX,
            record: record.map(Into::into),
        };
        // Of an earlier recording, between runs, twice of this one, and as a machine was lost.
        let saves = [
            save(1, Ok(Some("before"))),
            save(2, Ok(None)),
            save(3, Ok(Some("this"))),
            save(4, Ok(Some("this"))),
            save(5, Err("it's lost")),
        ];
        let last = |up_to: usize, record| last_of(&saves[..up_to], &started(record));
        assert_eq!((last(5, Some("this")), last(5, None)), (Some(3), Some(4)));
        assert_eq!((last(2, Some("this")), last(0, Some("this"))), (Some(1), None));
        std::fs::remove_file(&saves[3].file).unwrap();
        assert_eq!(last(5, Some("this")), Some(2));
        std::fs::remove_file(&saves[2].file).unwrap();
        assert_eq!(last(5, Some("this")), Some(4), "with a new recording");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Not a test: what those processes do.
    #[test]
    #[ignore = "the others run it in processes of their own"]
    fn serves_as_a_node() {
        let Ok(parts) = std::env::var(PARTS) else { return };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("\nserves at {}", listener.local_addr().unwrap());
        crate::cluster::serve_node(listener, parts.into()).unwrap();
    }

    /// A machine of a cluster that can be lost.
    struct Machine {
        process: Child,
        address: String,
    }

    impl Machine {
        fn new(parts: &Path) -> Self {
            let mut process = Command::new(std::env::current_exe().unwrap())
                .args([
                    "going_on::tests::serves_as_a_node",
                    "--exact",
                    "--ignored",
                    "--nocapture",
                ])
                .env(PARTS, parts)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
            let address = lines.find_map(|line| Some(line.unwrap().strip_prefix("serves at ")?.to_string()));
            Self {
                process,
                address: address.expect("it serves"),
            }
        }

        /// It's switched off: whoever is connected to it hears of that.
        fn dies(&mut self) {
            self.process.kill().unwrap();
            self.process.wait().unwrap();
        }

        /// It says nothing any more, as if it had lost its power or its network.
        #[cfg(unix)]
        fn falls_silent(&self) {
            let id = self.process.id().to_string();
            assert!(Command::new("kill").args(["-STOP", &id]).status().unwrap().success());
        }
    }

    impl Drop for Machine {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    fn directory(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("spikes-going-on-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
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
                duration: Some(SimDuration::from_millis(350)),
            })
            .unwrap();
        session
    }

    fn start(session: &Session, speed: Speed, record: Option<PathBuf>) {
        session
            .start(RunSettings {
                speed,
                duration: Some(END),
                record,
            })
            .unwrap();
    }

    /// A run that has ended: every neuron's state, how often they fired when, and what was recorded.
    type Run = (Vec<crate::NeuronSnapshot>, crate::Overview, Vec<Vec<String>>);

    fn run_of(session: &Session, recording: &Path) -> Run {
        let neurons = (0..session.network().neurons.len() as u32).map(|i| session.query_neuron(i).unwrap());
        let whole = OverviewQuery {
            from: SimTime::ZERO,
            to: None,
            bin: SimDuration::from_millis(10),
            rows: 20,
        };
        (neurons.collect(), session.overview(whole).unwrap(), rows(recording))
    }

    /// A recording's rows as text, sorted.
    fn rows(recording: &Path) -> Vec<Vec<String>> {
        let table = |table: &EventTable| {
            let table = spikes_record::read_table(&recording.join(table.file())).unwrap();
            let mut rows: Vec<String> = (0..table.num_rows())
                .map(|i| (table.slice(i, 1).columns().iter()).map(|c| format!("{c:?}")).collect())
                .collect();
            rows.sort_unstable();
            rows
        };
        EventTable::ALL.iter().map(table).collect()
    }

    fn finish(session: &Session) {
        assert!(session.wait_for_run(Duration::from_secs(60)), "the run should end");
        assert_eq!((session.failure(), session.state()), (None, State::Ready));
    }

    /// As it would be without any failure.
    fn reference(text: &str, dir: &Path) -> Run {
        let session = built(text, Vec::new());
        let recording = dir.join("reference");
        start(&session, Speed::AsFastAsPossible, Some(recording.clone()));
        finish(&session);
        let run = run_of(&session, &recording);
        assert!(run.0.iter().map(|n| n.spikes).sum::<u64>() > 300, "it's active");
        assert!(
            run.2.iter().take(2).all(|rows| rows.len() > 300),
            "so is what was recorded"
        );
        run
    }

    /// The time of its last save, once it has saved itself so many times.
    fn saved(notices: &std::sync::mpsc::Receiver<SessionNotice>, times: usize) -> SimTime {
        let saves = std::iter::from_fn(|| notices.recv_timeout(Duration::from_secs(20)).ok());
        let saves = saves.filter_map(|notice| match notice {
            SessionNotice::RunSaved(save) => Some(SimTime::from_start(SimDuration::from_millis_f64(save.at_ms))),
            SessionNotice::SaveFailed(why) | SessionNotice::Failed { why, .. } => panic!("{why}"),
            _ => None,
        });
        saves.take(times).last().expect("it saves itself")
    }

    /// Why the run failed, and the time of its last save.
    fn failed(session: &Session, notices: &std::sync::mpsc::Receiver<SessionNotice>) -> (String, SimTime) {
        assert!(session.wait_for_run(Duration::from_secs(60)), "it notices");
        assert_eq!(session.state(), State::Failed);
        let told = notices.try_iter().find_map(|notice| match notice {
            SessionNotice::Failed { why, go_on_from } => Some((why, go_on_from)),
            _ => None,
        });
        let (why, from) = told.expect("it says so");
        assert_eq!((session.failure(), session.can_go_on_from()), (Some(why.clone()), from));
        (why, from.expect("there's a save"))
    }

    /// A recorded run on three machines loses one, and then another, which dies. Each time it goes on with those there are.
    fn goes_on(name: &str, text: &str, lose: impl Fn(&mut Machine), says: &str) {
        let dir = directory(name);
        let expected = reference(text, &dir);
        let parts = dir.join("on-the-machines");
        let mut machines: Vec<Machine> = (0..2).map(|_| Machine::new(&parts)).collect();
        let nodes: Vec<String> = machines.iter().map(|m| m.address.clone()).collect();
        let session = built(text, nodes.clone());
        let recording = dir.join("recording");
        let auto = AutoSave {
            every: Duration::from_millis(20),
            into: dir.join("saves"),
        };
        session.set_auto_save(Some(auto)).unwrap();
        let notices = session.notices();
        // (The others say that they are there every 5 seconds.)
        let watch_closely = || {
            let cluster = session.coordinator().unwrap();
            cluster.link.set_silence(Duration::from_secs(7));
        };
        watch_closely();
        start(&session, Speed::Factor(0.1), Some(recording.clone()));
        let mut with = GoOn {
            shards: 2,
            nodes,
            split: NodeSplit {
                shards: vec![1, 3],
                shares: vec![2.0, 1.0, 1.0],
            },
            ..GoOn::default()
        };
        for left in [1, 0] {
            saved(&notices, 3);
            // (Whatever it does until then, it does again.)
            std::thread::sleep(Duration::from_millis(100));
            let mut lost = machines.remove(0);
            if left > 0 {
                lose(&mut lost);
            } else {
                lost.dies();
            }
            let (why, from) = failed(&session, &notices);
            assert!(
                why.contains(&lost.address) && (left == 0 || why.contains(says)),
                "{why}"
            );
            assert!(from > SimTime::ZERO && from < SimTime::from_start(END), "{from}");
            let there = |name: &str| recording.join(name).exists();
            assert_eq!(
                (there("incomplete.txt"), there("parts")),
                (true, true),
                "{left} left, {why}"
            );

            // There's nothing to go on with if the network is pinned to a machine that isn't there, for example.
            let nothing = session.go_on(GoOn {
                shards: 65,
                ..with.clone()
            });
            assert!(nothing.unwrap_err().to_string().contains("shards"));
            assert_eq!((session.failure(), session.can_go_on_from()), (Some(why), Some(from)));
            // (Whoever watches hears that it still can.)
            assert_eq!(failed(&session, &notices).1, from);

            let begun = Instant::now();
            let went_on = session.go_on(with.clone()).unwrap();
            assert_eq!((went_on.from, went_on.new_recording), (from, None));
            assert_eq!((went_on.without.len(), &went_on.without[0].0), (1, &lost.address));
            assert!(begun.elapsed() < Duration::from_secs(5), "{:?}", begun.elapsed());
            assert_eq!((session.failure(), session.can_go_on_from()), (None, None));
            let on = session.cluster_status().map_or(0, |status| status.nodes.len());
            assert_eq!(on, left);
            if left > 0 {
                watch_closely();
                with.nodes.remove(0);
                with.split.leave_out(0);
            }
        }
        saved(&notices, 1);
        session.set_speed(Speed::AsFastAsPossible).unwrap();
        finish(&session);
        let run = run_of(&session, &recording);
        assert_eq!((run.0, run.1), (expected.0, expected.1));
        for (table, (rows, expected)) in EventTable::ALL.iter().zip(run.2.iter().zip(&expected.2)) {
            let not_in = |a: &[String], b: &[String]| {
                let b: std::collections::HashSet<_> = b.iter().collect();
                a.iter()
                    .filter(|row| !b.contains(row))
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let (more, less) = (not_in(rows, expected), not_in(expected, rows));
            assert!(
                rows == expected,
                "{table:?}: {} rows, not {}; it has {more:?}, but not {less:?}",
                rows.len(),
                expected.len()
            );
        }
        assert!(!recording.join("incomplete.txt").exists() && !recording.join("parts").exists());
        drop(session);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The machine is gone when the run is to go on after a pause; and the save is from before that, and not of its recording.
    #[test]
    fn a_run_goes_on_with_a_new_recording_if_it_must() {
        let dir = directory("new-recording");
        let expected = reference(NET, &dir);
        let mut machine = Machine::new(&dir.join("on-the-machine"));
        let session = built(NET, vec![machine.address.clone()]);
        let run = |ms, record: &str| {
            session.start(RunSettings {
                speed: Speed::AsFastAsPossible,
                duration: Some(SimDuration::from_millis(ms)),
                record: Some(dir.join(record)),
            })
        };
        run(100, "first").unwrap();
        finish(&session);
        assert_eq!(
            session.go_on(GoOn::default()).unwrap_err().to_string(),
            "can't go on after a failure of a session that is Ready"
        );
        session.save_in(&dir.join("saves"), "between").unwrap();
        run(100, "second").unwrap();
        finish(&session);
        machine.dies();
        let notices = session.notices();
        let refused = run(200, "third").unwrap_err().to_string();
        let (why, from) = failed(&session, &notices);
        assert_eq!(
            (why, from),
            (refused, SimTime::from_start(SimDuration::from_millis(100)))
        );

        let went_on = session
            .go_on(GoOn {
                shards: 3,
                ..GoOn::default()
            })
            .unwrap();
        assert_eq!((went_on.from, went_on.without), (from, Vec::new()));
        let why = went_on.new_recording.expect("another recording");
        assert_eq!(why, "the save is from before the recording began");
        assert!(session.wait_for_run(Duration::from_secs(60)));
        let recording = notices.try_iter().find_map(|notice| match notice {
            SessionNotice::RunEnded { recording, .. } => recording,
            _ => None,
        });
        let recording = recording.expect("it's recorded").dir;
        assert_eq!(recording.parent(), Some(dir.as_path()));
        assert!(
            ["first", "second", "third"]
                .iter()
                .all(|other| recording != dir.join(other))
        );
        let run = run_of(&session, &recording);
        assert_eq!((run.0, run.1), (expected.0, expected.1));
        // It has what came after the save. (The recording of the first run has a few spikes that were about to happen.)
        assert!(run.2[0].len() > 100 && run.2[0].iter().all(|row| expected.2[0].contains(row)));
        assert!(rows(&dir.join("first"))[0].len() + run.2[0].len() == expected.2[0].len());

        // Once it's built again, there's nothing to go on with.
        session.reset().unwrap();
        assert!(session.go_on(GoOn::default()).is_err());
        drop(session);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_run_goes_on_without_a_machine_that_died() {
        goes_on("died", NET, Machine::dies, "is lost");
    }

    #[test]
    #[cfg(unix)]
    fn a_run_goes_on_without_a_machine_that_fell_silent() {
        goes_on(
            "silent",
            &event_by_event(),
            |m| m.falls_silent(),
            "nothing has been heard",
        );
    }
}
