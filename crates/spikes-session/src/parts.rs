//! What a cluster's other nodes recorded, as far as it's here.
//!
//! Each node writes what its neurons do to a disk of its own, and after the run all of that is put together in one
//! recording. But a machine that is lost takes its part along. So whenever the run is saved, what the nodes have recorded
//! until then is copied to the recording's directory: to [`PARTS`], which has a directory for each node of each run, with the
//! same tables as far as they had got. So a run that goes on from a save after a failure can go on with its recording, too:
//! all tables are cut back to how long they were then ([`cut`]), and the nodes there are now have parts of their own.
//!
//! The recording itself has all parts once the run is over, after a failure those of the lost machines as far as they are
//! here. The copies stay as long as the run can still go on from a save.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Take};
use std::path::{Path, PathBuf};

use spikes_record::{EventTable, Stopped};
use tempo_runtime::SimTime;

/// In a recording's directory, where the parts are.
const PARTS: &str = "parts";

/// How long each of a part's tables is ([`EventTable::ALL`]).
pub(crate) type Lengths = [u64; EventTable::ALL.len()];

/// The lengths that were told for each table; 0 for one that wasn't.
pub(crate) fn lengths(told: &[(EventTable, u64)]) -> Lengths {
    EventTable::ALL.map(|table| told.iter().find(|(t, _)| *t == table).map_or(0, |(_, bytes)| *bytes))
}

/// What one node recorded in one run.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    /// Its directory's name.
    number: u32,
    /// As long as its tables are known to be. (The files can be longer: a copy may have broken off.)
    bytes: Lengths,
}

impl Part {
    pub(crate) fn is_empty(&self) -> bool {
        self.bytes == Lengths::default()
    }

    /// How many bytes there are.
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes.iter().sum()
    }

    /// How many bytes of a table there are.
    pub(crate) fn has(&self, table: EventTable) -> u64 {
        self.bytes[table as usize]
    }
}

/// The parts of a recording.
#[derive(Debug, Default)]
pub(crate) struct Parts {
    dir: PathBuf,
    all: Vec<Part>,
    /// So many are from runs before the one that goes on now.
    earlier: usize,
    /// What the nodes recorded before this time is there.
    pub(crate) until: Option<SimTime>,
}

fn path(parts: &Path, part: &Part) -> PathBuf {
    parts.join(part.number.to_string())
}

impl Parts {
    /// For a run with so many other nodes that is recorded in this directory. `earlier`: what's there already.
    pub(crate) fn new(recording: &Path, earlier: Vec<Part>, nodes: usize) -> Self {
        let next = earlier.iter().map(|part| part.number + 1).max().unwrap_or(0);
        let new = (next..).take(nodes).map(|number| Part {
            number,
            bytes: Lengths::default(),
        });
        Self {
            dir: recording.join(PARTS),
            earlier: earlier.len(),
            all: earlier.iter().copied().chain(new).collect(),
            until: None,
        }
    }

    /// Those of the nodes there are now, in order.
    pub(crate) fn now(&self) -> &[Part] {
        &self.all[self.earlier..]
    }

    /// All of them.
    pub(crate) fn all(&self) -> &[Part] {
        &self.all
    }

    /// Adds what a node has recorded since the last time, until its tables are so long. `read` gives a table's contents from
    /// some place on.
    pub(crate) fn add<R: Read>(
        &mut self,
        node: usize,
        until: Lengths,
        read: impl Fn(EventTable, u64) -> R,
    ) -> io::Result<()> {
        let part = &mut self.all[self.earlier + node];
        let dir = path(&self.dir, part);
        std::fs::create_dir_all(&dir)?;
        for (table, until) in EventTable::ALL.into_iter().zip(until) {
            let from = part.has(table);
            let mut file = File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(dir.join(table.file()))?;
            file.set_len(from)?;
            file.seek(SeekFrom::End(0))?;
            let more = until.saturating_sub(from);
            if io::copy(&mut read(table, from).take(more), &mut file)? < more {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        part.bytes = until;
        Ok(())
    }

    /// A table of a part, as far as it's here.
    pub(crate) fn read(&self, part: &Part, table: EventTable) -> Copied {
        let bytes = part.has(table);
        let open = || File::open(path(&self.dir, part).join(table.file()));
        Copied((bytes > 0).then(|| open().map(|file| file.take(bytes))))
    }
}

/// A table of a part that's here; none if nothing of it is.
pub(crate) struct Copied(Option<io::Result<Take<File>>>);

impl Read for Copied {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        match &mut self.0 {
            None => Ok(0),
            Some(Ok(file)) => file.read(out),
            Some(Err(e)) => Err(io::Error::new(e.kind(), e.to_string())),
        }
    }
}

/// Cuts a recording's parts back to these. What came later goes.
pub(crate) fn cut(recording: &Path, to: &[Part]) -> io::Result<()> {
    let dir = recording.join(PARTS);
    for part in to.iter().filter(|part| !part.is_empty()) {
        for table in EventTable::ALL {
            let file = File::options().write(true).open(path(&dir, part).join(table.file()))?;
            if file.metadata()?.len() < part.has(table) {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            file.set_len(part.has(table))?;
        }
    }
    let entries = match std::fs::read_dir(&dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?.path();
        if !to.iter().any(|part| path(&dir, part) == entry) {
            std::fs::remove_dir_all(entry)?;
        }
    }
    Ok(())
}

/// Adds parts from before a run went on to its recording, now that it has ended.
pub(crate) fn add_earlier(recording: &mut Stopped, parts: &[Part]) -> Result<(), String> {
    let there = Parts::new(recording.dir(), parts.to_vec(), 0);
    let mut added = parts
        .iter()
        .map(|part| recording.add_part(|table| there.read(part, table)));
    added.try_for_each(|added| added.map_err(|e| format!("it lacks a part from before the run went on: {e}")))
}

/// The copies in a recording's directory, which nobody needs any more when this is dropped.
#[derive(Debug)]
pub(crate) struct Leftover(Option<PathBuf>);

impl Leftover {
    pub(crate) fn of(recording: &Path) -> Self {
        Self(Some(recording.to_path_buf()))
    }

    /// They are needed after all, if `needed` says so of the recording.
    pub(crate) fn keep_if(mut self, needed: impl FnOnce(&Path) -> bool) {
        self.0 = self.0.take().filter(|dir| !needed(dir));
    }
}

impl Drop for Leftover {
    fn drop(&mut self) {
        if let Some(recording) = &self.0 {
            // (If they can't be deleted, they only take space. Mostly there are none.)
            let _ = std::fs::remove_dir_all(recording.join(PARTS));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of what a node recorded: its number, again and again.
    fn table(node: u8, bytes: u64) -> impl Read {
        io::repeat(node).take(bytes)
    }

    fn read(parts: &Parts, part: &Part, table: EventTable) -> Vec<u8> {
        let mut bytes = Vec::new();
        parts.read(part, table).read_to_end(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn parts_grow_and_are_cut_back() {
        let recording = std::env::temp_dir().join(format!("spikes-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&recording);
        let mut parts = Parts::new(&recording, Vec::new(), 2);
        assert!(parts.now().iter().all(Part::is_empty) && parts.all().len() == 2);
        parts.add(0, [5, 0, 1, 2], |_, from| table(0, 5 - from)).unwrap();
        parts.add(1, [7, 3, 0, 0], |_, from| table(1, 9 - from)).unwrap();
        let then = parts.all().to_vec();

        // One that breaks off doesn't count, whatever is in the file.
        assert!(parts.add(0, [9, 9, 9, 9], |_, from| table(2, 7 - from)).is_err());
        assert_eq!(parts.all(), then);
        assert_eq!(read(&parts, &parts.now()[0], EventTable::Spikes), [0; 5]);
        parts.add(0, [8, 1, 1, 2], |_, _| table(3, 9)).unwrap();
        assert_eq!(
            read(&parts, &parts.now()[0], EventTable::Spikes),
            [0, 0, 0, 0, 0, 3, 3, 3]
        );
        assert_eq!(read(&parts, &parts.now()[0], EventTable::Weights), [3]);

        // The next run has other nodes, and what there was goes on being there.
        cut(&recording, &then).unwrap();
        let mut next = Parts::new(&recording, then.clone(), 1);
        assert_eq!((next.all().len(), &next.all()[..2]), (3, &then[..]));
        next.add(0, [2, 2, 2, 2], |_, _| table(4, 2)).unwrap();
        assert_eq!(read(&next, &next.all()[0], EventTable::Spikes), [0; 5]);
        assert_eq!(read(&next, &next.all()[1], EventTable::Weights), [1; 3]);
        assert_eq!(read(&next, &next.now()[0], EventTable::Transitions), [4; 2]);

        // Its own go when it's cut back to before.
        cut(&recording, &then).unwrap();
        let mut there: Vec<_> = std::fs::read_dir(recording.join(PARTS)).unwrap().flatten().collect();
        there.sort_by_key(std::fs::DirEntry::file_name);
        assert_eq!(
            there.iter().map(std::fs::DirEntry::file_name).collect::<Vec<_>>(),
            ["0", "1"]
        );
        std::fs::write(there[1].path().join("spikes.arrows"), [1; 6]).unwrap();
        assert!(cut(&recording, &then).is_err(), "it's shorter than it was");

        Leftover::of(&recording).keep_if(|dir| dir == recording);
        assert!(recording.join(PARTS).exists());
        drop(Leftover::of(&recording));
        assert!(!recording.join(PARTS).exists());
        cut(&recording, &[]).unwrap();
        std::fs::remove_dir_all(&recording).unwrap();
    }
}
