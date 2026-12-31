//! Files of saved runs, and runs that save themselves every so often.
//!
//! A run that saves itself ([`Session::set_auto_save`]) goes on as if it didn't: it waits while its state is written, and
//! its clock with it. (On a cluster, the parts of the other nodes are collected while it goes on.) So whatever ends it, at
//! most the time since the last save is lost. The last two saves are kept: an older one is only deleted once a newer one is
//! complete, and never one that another session made, or that was asked for.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tempo_runtime::SimTime;

use crate::going_on::{Failed, Taken, last_of};
use crate::pieces::{Writer, not_saved};
use crate::session::SavedTo;
use crate::{Session, SessionError, SessionNotice};

const EXTENSION: &str = "spksave";
/// So many of a session's automatic saves are kept.
const KEPT: usize = 2;
/// How long a run that got no further since its last save is left alone.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// How a run saves itself (see [`Session::set_auto_save`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoSave {
    /// How long the run goes on from one save to the next, in real time.
    pub every: Duration,
    /// Where the files go.
    pub into: PathBuf,
}

/// The file of a saved run.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveFile {
    /// Its name in its directory: `{when, in Unix ms}-{name}-{simulated time}ms.spksave`, or `…ms-auto.spksave`.
    pub id: String,
    /// The name it was given.
    pub name: String,
    /// The simulated time it was saved at, in ms.
    pub at_ms: f64,
    /// Its size.
    pub bytes: u64,
    /// The run saved itself.
    pub automatic: bool,
}

/// What a session knows about saving its runs.
#[derive(Default)]
pub(crate) struct Saves {
    /// Whoever saves a run has this.
    pub(crate) one: Mutex<()>,
    /// How many bytes of runs' states were written.
    pub(crate) written: AtomicU64,
    /// Whether a run goes on (what follows it doesn't count: its recording may still be collected).
    running: AtomicBool,
    order: Mutex<Order>,
    changed: Condvar,
}

#[derive(Default)]
struct Order {
    auto: Option<AutoSave>,
    /// How many runs there were.
    runs: u64,
    /// How long runs have gone on since the last automatic save.
    since: Duration,
    /// The automatic saves there are, the oldest first.
    kept: Vec<PathBuf>,
    /// The files with saves of this run since the network was built, the oldest first.
    taken: Vec<Taken>,
    /// It failed.
    failed: Option<Failed>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Session {
    /// Has runs save themselves every so often (off at first): the current run from now on, and later ones. Each save is
    /// told of ([`SessionNotice::RunSaved`]), or why it failed ([`SessionNotice::SaveFailed`]): the run goes on either way.
    ///
    /// # Errors
    /// For a replay.
    pub fn set_auto_save(&self, auto: Option<AutoSave>) -> Result<(), SessionError> {
        self.not_replay("save")?;
        let saves = self.saves();
        let mut order = lock(&saves.order);
        if order.auto.is_none() {
            order.since = Duration::ZERO;
        }
        order.auto = auto;
        saves.changed.notify_all();
        Ok(())
    }

    /// How runs save themselves, if they do.
    pub fn auto_save(&self) -> Option<AutoSave> {
        lock(&self.saves().order).auto.clone()
    }

    /// Saves the run ([`Self::save_to`]) in a file in this directory. While it's being written, it has another name: only a
    /// complete one is [listed](saved_runs).
    ///
    /// # Errors
    /// Those of [`Self::save`], and if the file can't be written.
    pub fn save_in(&self, dir: &Path, name: &str) -> Result<SaveFile, SessionError> {
        let saved = self.write_save(dir, name, false, |file| self.save_all_to(file).map(Some))?;
        let (save, taken) = saved.expect("not left out");
        lock(&self.saves().order).taken.push(taken);
        Ok(save)
    }

    fn write_save(
        &self,
        dir: &Path,
        name: &str,
        automatic: bool,
        save: impl FnOnce(std::fs::File) -> Result<Option<SavedTo<std::fs::File>>, SessionError>,
    ) -> Result<Option<(SaveFile, Taken)>, SessionError> {
        std::fs::create_dir_all(dir).map_err(not_saved)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let name = plain_name(name);
        let kind = if automatic { "-auto" } else { "" };
        let begun = dir.join(format!("{stamp}-{name}{kind}.{EXTENSION}-begun"));
        let write = || {
            let file = std::fs::File::create(&begun).map_err(not_saved)?;
            let Some(SavedTo {
                out: file,
                at,
                recorded,
            }) = save(file)?
            else {
                return Ok(None);
            };
            // (Once it has its name, it's all there, even if the power fails.)
            file.sync_all().map_err(not_saved)?;
            let bytes = file.metadata().map_err(not_saved)?.len();
            let at_ms = at.since_start().as_millis_f64().round();
            let id = format!("{stamp}-{name}-{at_ms}ms{kind}.{EXTENSION}");
            let file = dir.join(&id);
            std::fs::rename(&begun, &file).map_err(not_saved)?;
            let taken = Taken { file, at, recorded };
            let file = SaveFile {
                id,
                name,
                at_ms,
                bytes,
                automatic,
            };
            Ok(Some((file, taken)))
        };
        let saved = write();
        if !matches!(saved, Ok(Some(_))) {
            // (If it can't be deleted, it only takes space.)
            let _ = std::fs::remove_file(&begun);
        }
        saved
    }

    /// A run begins, at this time: from now on it saves itself, when it's to.
    pub(crate) fn watch_the_clock(&self, began: SimTime) -> std::io::Result<()> {
        let run = {
            let mut order = lock(&self.saves().order);
            if began == SimTime::ZERO {
                order.since = Duration::ZERO;
            }
            order.runs += 1;
            order.runs
        };
        let session = self.clone();
        std::thread::Builder::new()
            .name(format!("saves-{}", self.id()))
            .spawn(move || session.save_every_so_often(run, began))
            .map(|_| ())
    }

    /// It's over.
    pub(crate) fn stop_saving(&self) {
        let saves = self.saves();
        // (With the lock, so that whoever has just looked isn't left waiting.)
        let _order = lock(&saves.order);
        saves.run_goes_on(false);
        saves.changed.notify_all();
    }

    fn save_every_so_often(&self, run: u64, began: SimTime) {
        let saves = self.saves();
        let mut saved_at = began;
        let mut order = lock(&saves.order);
        while saves.is_running() && order.runs == run {
            let Some(auto) = order.auto.clone() else {
                order = saves.changed.wait(order).unwrap_or_else(|p| p.into_inner());
                continue;
            };
            let due = order.since >= auto.every;
            // (Whoever holds the session may want the order next, not the other way round.)
            drop(order);
            if due && self.sim_time() > saved_at {
                let saved = self.write_save(&auto.into, self.name(), true, |file| {
                    let _one_at_a_time = lock(&saves.one);
                    let file = Arc::new(Writer::new(file).map_err(not_saved)?);
                    self.save_during_run(&file)
                });
                order = lock(&saves.order);
                order.since = Duration::ZERO;
                // (None: the run ended first.)
                let Some(saved) = saved.transpose() else { continue };
                let saved = saved.map(|(save, taken)| {
                    saved_at = taken.at;
                    order.keep(taken.file.clone());
                    order.taken.push(taken);
                    save
                });
                drop(order);
                self.notify(match saved {
                    Ok(save) => SessionNotice::RunSaved(save),
                    Err(e) => SessionNotice::SaveFailed(e.to_string()),
                });
                order = lock(&saves.order);
                continue;
            }
            order = lock(&saves.order);
            if !saves.is_running() || order.auto.as_ref() != Some(&auto) {
                continue;
            }
            let wait = if due {
                LOOK_AGAIN
            } else {
                auto.every.saturating_sub(order.since)
            };
            let began = Instant::now();
            order = (saves.changed)
                .wait_timeout(order, wait)
                .unwrap_or_else(|p| p.into_inner())
                .0;
            order.since += began.elapsed();
        }
    }
}

impl Saves {
    pub(crate) fn run_goes_on(&self, running: bool) {
        self.running.store(running, Ordering::Release);
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// The network is another one from now on: the last run can't go on from its saves any more.
    pub(crate) fn forget(&self) {
        let mut order = lock(&self.order);
        let gone = (std::mem::take(&mut order.taken), order.failed.take());
        drop(order);
        drop(gone);
    }

    /// The run was opened from this file.
    pub(crate) fn opened(&self, file: PathBuf, at: SimTime) {
        lock(&self.order).taken = vec![Taken {
            file,
            at,
            recorded: Ok(None),
        }];
    }

    pub(crate) fn failed(&self, failed: Failed) {
        lock(&self.order).failed = Some(failed);
    }

    pub(crate) fn why_it_failed(&self) -> Option<String> {
        lock(&self.order).failed.as_ref().map(|failed| failed.why.clone())
    }

    /// See [`Session::can_go_on_from`].
    pub(crate) fn can_go_on_from(&self) -> Option<SimTime> {
        let order = lock(&self.order);
        let failed = order.failed.as_ref()?;
        last_of(&order.taken, &failed.started).map(|i| order.taken[i].at)
    }

    /// Whether the run that failed was recorded there.
    pub(crate) fn failed_into(&self, dir: &Path) -> bool {
        let order = lock(&self.order);
        (order.failed.as_ref()).is_some_and(|failed| failed.started.record.as_deref() == Some(dir))
    }

    /// The run that failed is about to go on: it, and its saves.
    pub(crate) fn take_failed(&self) -> Option<(Failed, Vec<Taken>)> {
        let mut order = lock(&self.order);
        let failed = order.failed.take()?;
        Some((failed, std::mem::take(&mut order.taken)))
    }

    /// It couldn't.
    pub(crate) fn put_back(&self, failed: Failed, taken: Vec<Taken>) {
        let mut order = lock(&self.order);
        (order.failed, order.taken) = (Some(failed), taken);
    }

    /// It goes on from the last of these.
    pub(crate) fn go_on_from(&self, taken: Vec<Taken>) {
        let mut order = lock(&self.order);
        (order.since, order.taken) = (Duration::ZERO, taken);
    }
}

impl Order {
    /// There is another automatic save: those before the last ones go.
    fn keep(&mut self, save: PathBuf) {
        self.kept.push(save);
        let old = self.kept.len().saturating_sub(KEPT);
        for old in self.kept.drain(..old) {
            // (If it can't be deleted, it only takes space.)
            let _ = std::fs::remove_file(old);
        }
    }
}

/// A name as a plain file-name part.
fn plain_name(name: &str) -> String {
    let plain = |c: char| {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            c
        } else {
            '_'
        }
    };
    let plain: String = name.chars().take(60).map(plain).collect();
    if plain.is_empty() { "run".into() } else { plain }
}

/// The saved runs in a directory, the oldest first: what there is to know about them is in their files' names.
pub fn saved_runs(dir: &Path) -> Vec<SaveFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut saves: Vec<SaveFile> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            let stem = id.strip_suffix(&format!(".{EXTENSION}"))?;
            let (_stamp, rest) = stem.split_once('-')?;
            let (rest, automatic) = match rest.strip_suffix("ms-auto") {
                Some(rest) => (rest, true),
                None => (rest.strip_suffix("ms")?, false),
            };
            let (name, at) = rest.rsplit_once('-')?;
            Some(SaveFile {
                name: name.to_string(),
                at_ms: at.parse().ok()?,
                bytes: e.metadata().ok()?.len(),
                automatic,
                id,
            })
        })
        .collect();
    saves.sort_by(|a, b| a.id.cmp(&b.id));
    saves
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_say_what_was_saved() {
        let dir = std::env::temp_dir().join(format!("spikes-saves-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in [
            "1700000000002-my-net-1500ms.spksave",
            "1700000000001-my-net-20ms-auto.spksave",
            "1700000000003-auto-7ms.spksave",
            // Not complete, or something else.
            "1700000000004-my-net-auto.spksave-begun",
            "1700000000005-my-net.spksave",
            "notes.txt",
        ] {
            std::fs::write(dir.join(name), b"1234").unwrap();
        }
        let saves = saved_runs(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let saves: Vec<_> = saves
            .iter()
            .map(|s| (s.name.as_str(), s.at_ms, s.bytes, s.automatic))
            .collect();
        assert_eq!(
            saves,
            [
                ("my-net", 20.0, 4, true),
                ("my-net", 1500.0, 4, false),
                ("auto", 7.0, 4, false)
            ]
        );
        assert_eq!(plain_name("a b/ü"), "a_b__");
        assert_eq!(plain_name(""), "run");
    }
}
