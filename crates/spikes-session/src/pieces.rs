//! The file of a saved run, and that of a machine's part of one.
//!
//! First [`MAGIC`], then the pieces of the run's state (see [`tempo_runtime::Snapshot`]), one after another and each
//! compressed, then the contents: how long each piece is and which partition it is about, and what else there is to know. Some
//! pieces have the run's [counts](crate::overview) so far instead. The last bytes say how long the contents are, and that this is the end ([`END`]): a file without them isn't complete. So a file
//! is written from its beginning to its end, on several threads, with only a few pieces in memory; and whoever opens it reads
//! only the pieces of the partitions that run there. (Compressed data has a checksum: damage is noticed.)

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tempo_runtime::{Moment, Partition};

use crate::SessionError;

/// The first bytes (with the format's version).
pub(crate) const MAGIC: &[u8; 8] = b"SPKSAVE5";

/// Those of the version before: it has no [`COUNTS`].
pub(crate) const MAGIC_WITHOUT_COUNTS: &[u8; 8] = b"SPKSAVE4";

/// What the pieces with counts are about, instead of a partition.
const COUNTS: Partition = Partition(u32::MAX);

/// The last bytes.
const END: &[u8; 8] = b"SPKSEND4";

/// Before [`END`]: how long the contents are, as a number of 8 bytes.
const TAIL: u64 = 16;

/// Pieces of a file that are copied as they are, are copied so many bytes at a time.
pub(crate) const AT_ONCE: usize = 4 << 20;

/// What follows the pieces.
#[derive(Serialize, Deserialize)]
struct Contents<T> {
    at: Moment,
    pieces: Vec<Piece>,
    /// Whatever else there is to know.
    more: T,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
struct Piece {
    /// The partition it is about, or none: about what every machine has.
    partition: Option<Partition>,
    /// How many bytes it takes in the file.
    length: u32,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn damaged(why: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

/// Why a run couldn't be saved.
pub(crate) fn not_saved(e: impl std::fmt::Display) -> SessionError {
    SessionError::Invalid(format!("couldn't save: {e}"))
}

/// Why a saved run couldn't be opened.
pub(crate) fn not_restored(e: io::Error) -> SessionError {
    SessionError::Invalid(match e.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => format!("the saved run is damaged: {e}"),
        _ => format!("couldn't open the saved run: {e}"),
    })
}

fn pack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut packer = zstd::bulk::Compressor::new(1)?;
    packer.include_checksum(true)?;
    packer.compress(bytes)
}

fn unpack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    zstd::stream::decode_all(bytes).map_err(damaged)
}

/// Writes such a file, on several threads at once.
pub(crate) struct Writer<W> {
    /// The file, and the pieces in it. (None once it's finished.)
    writing: Mutex<Option<(W, Vec<Piece>)>>,
    written: AtomicU64,
}

impl<W: Write> Writer<W> {
    pub(crate) fn new(mut out: W) -> io::Result<Self> {
        out.write_all(MAGIC)?;
        Ok(Self {
            writing: Mutex::new(Some((out, Vec::new()))),
            written: AtomicU64::new(0),
        })
    }

    /// How many bytes of pieces it has so far.
    pub(crate) fn written(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }

    /// Adds a piece.
    pub(crate) fn add(&self, partition: Option<Partition>, bytes: &[u8]) -> io::Result<()> {
        self.add_packed(partition, &pack(bytes)?)
    }

    /// Adds a piece with counts.
    pub(crate) fn add_counts(&self, bytes: &[u8]) -> io::Result<()> {
        self.add(Some(COUNTS), bytes)
    }

    fn add_packed(&self, partition: Option<Partition>, bytes: &[u8]) -> io::Result<()> {
        let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
        self.write(bytes, &[Piece { partition, length }])
    }

    /// Adds some of another file's pieces, as they are.
    pub(crate) fn add_some_of(&self, other: &Reader<'_>, which: &[usize]) -> io::Result<()> {
        which
            .iter()
            .try_for_each(|&i| self.add_packed(other.pieces[i].partition, &other.packed(i)?))
    }

    /// Adds all of another file's pieces, as they are.
    pub(crate) fn add_all_of(&self, other: &Reader<'_>) -> io::Result<()> {
        let mut from = other.starts[0];
        let end = other.starts[other.pieces.len()];
        while from < end {
            let to = end.min(from + AT_ONCE as u64);
            let last = to == end;
            // (The list of them comes with the last bytes.)
            self.write(&other.read(from, to)?, if last { &other.pieces } else { &[] })?;
            from = to;
        }
        Ok(())
    }

    fn write(&self, bytes: &[u8], pieces: &[Piece]) -> io::Result<()> {
        let mut writing = lock(&self.writing);
        let (out, all) = writing
            .as_mut()
            .ok_or_else(|| io::Error::other("the file is finished"))?;
        out.write_all(bytes)?;
        all.extend_from_slice(pieces);
        self.written.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    /// Completes the file, with when the run was saved and whatever else there is to know.
    pub(crate) fn finish<T: Serialize>(&self, at: Moment, more: T) -> io::Result<W> {
        let (mut out, pieces) = lock(&self.writing)
            .take()
            .ok_or_else(|| io::Error::other("the file is finished"))?;
        let contents = Contents { at, pieces, more };
        let contents = pack(&postcard::to_stdvec(&contents).map_err(io::Error::other)?)?;
        out.write_all(&contents)?;
        out.write_all(&(contents.len() as u64).to_le_bytes())?;
        out.write_all(END)?;
        out.flush()?;
        Ok(out)
    }
}

/// Where such a file is read from.
pub(crate) trait Source: Read + Seek + Send {}

impl<T: Read + Seek + Send> Source for T {}

/// Reads such a file, on several threads at once.
pub(crate) struct Reader<'a> {
    file: Mutex<Box<dyn Source + 'a>>,
    /// When the run was saved.
    pub(crate) at: Moment,
    pieces: Vec<Piece>,
    /// Where each piece begins, and where the last ends.
    starts: Vec<u64>,
}

impl<'a> Reader<'a> {
    /// Opens a file, and says what else there is to know.
    pub(crate) fn open<T: DeserializeOwned>(mut file: impl Source + 'a) -> io::Result<(Self, T)> {
        let cut_off = || damaged("it ends too early");
        let length = file.seek(SeekFrom::End(0))?;
        let tail_at = (length.checked_sub(TAIL))
            .filter(|&at| at >= MAGIC.len() as u64)
            .ok_or_else(cut_off)?;
        file.seek(SeekFrom::Start(tail_at))?;
        let mut size = [0; 8];
        let mut end = [0; 8];
        file.read_exact(&mut size)?;
        file.read_exact(&mut end)?;
        if &end != END {
            return Err(cut_off());
        }
        let contents_at = (tail_at.checked_sub(u64::from_le_bytes(size)))
            .filter(|&at| at >= MAGIC.len() as u64)
            .ok_or_else(cut_off)?;
        file.seek(SeekFrom::Start(contents_at))?;
        let mut contents = vec![0; (tail_at - contents_at) as usize];
        file.read_exact(&mut contents)?;
        let Contents { at, pieces, more } = postcard::from_bytes(&unpack(&contents)?).map_err(damaged)?;
        let mut starts = vec![MAGIC.len() as u64];
        starts.extend(pieces.iter().scan(MAGIC.len() as u64, |end, piece: &Piece| {
            *end += u64::from(piece.length);
            Some(*end)
        }));
        if starts.last() != Some(&contents_at) {
            return Err(damaged("its contents don't fit"));
        }
        let file = Mutex::new(Box::new(file) as Box<dyn Source>);
        Ok((
            Self {
                file,
                at,
                pieces,
                starts,
            },
            more,
        ))
    }

    /// The pieces about these partitions, and those about what every machine has.
    pub(crate) fn pieces_of(&self, partitions: impl Fn(Partition) -> bool) -> Vec<usize> {
        self.those(|piece| piece.is_none_or(|p| p != COUNTS && partitions(p)))
    }

    /// The pieces with counts, those of every machine.
    pub(crate) fn counts(&self) -> Vec<usize> {
        self.those(|piece| piece == Some(COUNTS))
    }

    fn those(&self, wanted: impl Fn(Option<Partition>) -> bool) -> Vec<usize> {
        let pieces = self.pieces.iter().enumerate();
        pieces.filter(|(_, p)| wanted(p.partition)).map(|(i, _)| i).collect()
    }

    /// A piece.
    pub(crate) fn piece(&self, i: usize) -> io::Result<Vec<u8>> {
        unpack(&self.packed(i)?)
    }

    fn packed(&self, i: usize) -> io::Result<Vec<u8>> {
        self.read(self.starts[i], self.starts[i + 1])
    }

    fn read(&self, from: u64, to: u64) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; (to - from) as usize];
        let mut file = lock(&self.file);
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn moment() -> Moment {
        Moment::default()
    }

    /// Seven pieces, the second about what every machine has, and one of them empty.
    fn written(from: u8) -> Vec<u8> {
        let writer = Writer::new(Vec::new()).unwrap();
        for i in 0..7u8 {
            let partition = (i != 1).then_some(Partition(u32::from(i)));
            writer.add(partition, &vec![from + i; usize::from(i) * 1000]).unwrap();
        }
        writer.finish(moment(), format!("from {from}")).unwrap()
    }

    #[test]
    fn a_file_has_what_was_written() {
        let bytes = written(10);
        let (file, more) = Reader::open::<String>(Cursor::new(&bytes)).unwrap();
        assert_eq!(more, "from 10");
        assert_eq!(file.pieces_of(|_| true), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(file.pieces_of(|p| p.0 == 3 || p.0 == 6), [1, 3, 6]);
        for i in 0..7 {
            assert_eq!(file.piece(i).unwrap(), vec![10 + i as u8; i * 1000]);
        }
    }

    #[test]
    fn parts_are_put_together_and_taken_apart() {
        let (a, b) = (written(10), written(20));
        let writer = Writer::new(Vec::new()).unwrap();
        writer.add(Some(Partition(9)), b"first").unwrap();
        writer.add_counts(b"so many").unwrap();
        for part in [&a, &b] {
            let (part, _) = Reader::open::<String>(Cursor::new(part)).unwrap();
            writer.add_all_of(&part).unwrap();
        }
        let all = writer.finish(moment(), ()).unwrap();
        let (all, ()) = Reader::open(Cursor::new(&all)).unwrap();
        assert_eq!(all.piece(0).unwrap(), b"first");
        assert_eq!(all.piece(15).unwrap(), vec![26; 6000]);
        // (Counts aren't about any partition.)
        assert_eq!((all.counts(), all.pieces_of(|_| true).len()), (vec![1], 15));
        let writer = Writer::new(Vec::new()).unwrap();
        writer.add_some_of(&all, &all.pieces_of(|p| p.0 == 5)).unwrap();
        let some = writer.finish(moment(), ()).unwrap();
        let (some, ()) = Reader::open(Cursor::new(&some)).unwrap();
        let pieces: Vec<_> = (0..4).map(|i| some.piece(i).unwrap()).collect();
        assert_eq!(pieces, [vec![11; 1000], vec![15; 5000], vec![21; 1000], vec![25; 5000]]);
    }

    /// Wherever it's cut off, and whichever byte is another one. (Unless that says nothing: a few bits have no meaning.)
    #[test]
    fn damage_is_noticed() {
        let bytes = written(10);
        let read = |bytes: &[u8]| {
            let (file, more) = Reader::open::<String>(Cursor::new(bytes))?;
            let pieces: io::Result<Vec<_>> = (0..file.pieces.len()).map(|i| file.piece(i)).collect();
            io::Result::Ok((more, pieces?))
        };
        let all = read(&bytes).unwrap();
        for length in 0..bytes.len() {
            assert!(read(&bytes[..length]).is_err(), "cut off at {length}");
        }
        for i in MAGIC.len()..bytes.len() {
            let mut other = bytes.clone();
            other[i] ^= 0x10;
            assert!(read(&other).map_or(true, |read| read == all), "another byte at {i}");
        }
    }
}
