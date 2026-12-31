//! Table schemas and the streaming table writers.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use arrow::array::{
    ArrayRef, BooleanBuilder, Float32Builder, Int64Builder, RecordBatch, StringBuilder, UInt32Builder, UInt64Builder,
};
use arrow::datatypes::{DataType, Field, Schema, SchemaRef};
use arrow::error::ArrowError;
use arrow::ipc::CompressionType;
use arrow::ipc::reader::StreamReader;
use arrow::ipc::writer::{IpcWriteOptions, StreamWriter};
use spikes_model::Transition;
use spikes_network::Event;
use tempo_runtime::{Emitted, SimTime, SystemNotice};

use crate::Result;

/// The recording format version, stored in every table's schema metadata.
pub(crate) const FORMAT_VERSION: &str = "1";

pub(crate) fn schema(fields: Vec<Field>) -> SchemaRef {
    let metadata = HashMap::from([
        ("spikes.format".to_string(), FORMAT_VERSION.to_string()),
        (
            "spikes.units".to_string(),
            "t_ns: simulation time in ns; mv: millivolts; x/y/z: micrometres".to_string(),
        ),
    ]);
    Arc::new(Schema::new_with_metadata(fields, metadata))
}

fn col(name: &str, data_type: DataType) -> Field {
    Field::new(name, data_type, false)
}

pub(crate) fn t_ns(t: SimTime) -> u64 {
    t.since_start().as_nanos()
}

/// Where a table's rows go.
struct Out {
    file: BufWriter<File>,
    /// What is written goes nowhere: the file has it already.
    mute: bool,
}

impl Write for Out {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.mute {
            return Ok(bytes.len());
        }
        self.file.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// One streaming table: an Arrow IPC stream file plus column builders that are flushed every `batch_rows` rows.
struct Stream<B> {
    writer: StreamWriter<Out>,
    schema: SchemaRef,
    builders: B,
    rows: usize,
    total: u64,
}

/// A length of a table.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(crate) bytes: u64,
    rows: u64,
}

trait Columns: Default {
    fn finish(&mut self) -> Vec<ArrayRef>;
}

impl<B: Columns> Stream<B> {
    fn create(dir: &Path, name: &str, compressed: bool, schema: SchemaRef) -> Result<Self> {
        let file = File::create(path(dir, name))?;
        Self::on(file, schema, compressed, false)
    }

    /// Goes on with the table where it was as long as `mark` says. What came after that goes.
    fn reopen(dir: &Path, name: &str, schema: SchemaRef, mark: Mark) -> Result<Self> {
        let mut file = File::options().write(true).open(path(dir, name))?;
        let length = file.metadata()?.len();
        if length < mark.bytes {
            let less = format!("{name}.arrows has {length} bytes, not {} or more", mark.bytes);
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, less).into());
        }
        file.set_len(mark.bytes)?;
        file.seek(SeekFrom::End(0))?;
        // (It begins with the schema already.)
        let mut stream = Self::on(file, schema, false, true)?;
        stream.writer.get_mut().mute = false;
        stream.total = mark.rows;
        Ok(stream)
    }

    fn on(file: File, schema: SchemaRef, compressed: bool, mute: bool) -> Result<Self> {
        let compression = compressed.then_some(CompressionType::LZ4_FRAME);
        let options = IpcWriteOptions::default().try_with_compression(compression)?;
        let out = Out {
            file: BufWriter::new(file),
            mute,
        };
        Ok(Self {
            writer: StreamWriter::try_new_with_options(out, &schema, options)?,
            schema,
            builders: B::default(),
            rows: 0,
            total: 0,
        })
    }

    fn row_added(&mut self, batch_rows: usize) -> Result<()> {
        self.rows += 1;
        self.total += 1;
        if self.rows >= batch_rows {
            self.flush()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.rows > 0 {
            let batch = RecordBatch::try_new(Arc::clone(&self.schema), self.builders.finish())?;
            self.writer.write(&batch)?;
            self.writer.flush()?;
            self.rows = 0;
        }
        Ok(())
    }

    /// How long the table is now, to go [`back_to`](Self::back_to).
    fn mark(&mut self) -> Result<Mark> {
        self.flush()?;
        let out = &mut self.writer.get_mut().file;
        out.flush()?;
        Ok(Mark {
            bytes: out.stream_position()?,
            rows: self.total,
        })
    }

    /// Takes back the rows added since `mark`.
    fn back_to(&mut self, mark: Mark) -> Result<()> {
        let out = &mut self.writer.get_mut().file;
        let mut file = out.get_ref().try_clone()?;
        // (What the old writer still held must not be written anymore: on a full disk it couldn't be.)
        drop(std::mem::replace(out, BufWriter::new(file.try_clone()?)).into_parts());
        file.set_len(mark.bytes)?;
        file.seek(SeekFrom::Start(mark.bytes))?;
        self.total = mark.rows;
        Ok(())
    }

    /// Adds the rows of the same table of another recording.
    fn append(&mut self, table: impl Read) -> Result<()> {
        self.flush()?;
        let reader = StreamReader::try_new(table, None)?;
        if reader.schema() != self.schema {
            return Err(ArrowError::SchemaError("the tables have different columns".into()).into());
        }
        for batch in reader {
            let batch = batch?;
            self.writer.write(&batch)?;
            self.total += batch.num_rows() as u64;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<u64> {
        self.flush()?;
        self.writer.finish()?;
        Ok(self.total)
    }
}

#[derive(Default)]
struct Spikes {
    t_ns: UInt64Builder,
    neuron: UInt64Builder,
}

impl Columns for Spikes {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![Arc::new(self.t_ns.finish()), Arc::new(self.neuron.finish())]
    }
}

#[derive(Default)]
struct Weights {
    t_ns: UInt64Builder,
    post: UInt64Builder,
    synapse: UInt32Builder,
    pre: UInt64Builder,
    before: Float32Builder,
    after: Float32Builder,
}

impl Columns for Weights {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![
            Arc::new(self.t_ns.finish()),
            Arc::new(self.post.finish()),
            Arc::new(self.synapse.finish()),
            Arc::new(self.pre.finish()),
            Arc::new(self.before.finish()),
            Arc::new(self.after.finish()),
        ]
    }
}

#[derive(Default)]
struct Membrane {
    t_ns: UInt64Builder,
    neuron: UInt64Builder,
    mv: Float32Builder,
}

impl Columns for Membrane {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![
            Arc::new(self.t_ns.finish()),
            Arc::new(self.neuron.finish()),
            Arc::new(self.mv.finish()),
        ]
    }
}

#[derive(Default)]
struct Transitions {
    t_ns: UInt64Builder,
    neuron: UInt64Builder,
    tonic: BooleanBuilder,
}

impl Columns for Transitions {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![
            Arc::new(self.t_ns.finish()),
            Arc::new(self.neuron.finish()),
            Arc::new(self.tonic.finish()),
        ]
    }
}

#[derive(Default)]
struct System {
    t_ns: UInt64Builder,
    wall_unix_ns: Int64Builder,
    severity: StringBuilder,
    kind: StringBuilder,
    detail: StringBuilder,
}

impl Columns for System {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![
            Arc::new(self.t_ns.finish()),
            Arc::new(self.wall_unix_ns.finish()),
            Arc::new(self.severity.finish()),
            Arc::new(self.kind.finish()),
            Arc::new(self.detail.finish()),
        ]
    }
}

fn path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.arrows"))
}

/// How far a recording had got at some moment of its run ([`crate::Marker::mark`]), to go on from there later
/// ([`crate::Recorder::resume`]).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub(crate) events: [Mark; 4],
    pub(crate) system: Mark,
}

impl Marks {
    /// How many bytes of each table of events there were.
    pub fn bytes(&self) -> [(EventTable, u64); 4] {
        let [spikes, weights, membrane, transitions] = self.events.map(|mark| mark.bytes);
        [
            (EventTable::Spikes, spikes),
            (EventTable::Weights, weights),
            (EventTable::Membrane, membrane),
            (EventTable::Transitions, transitions),
        ]
    }
}

/// How far the tables of what [sensors](SensorLog) sent had got.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct SensorMarks {
    samples: Mark,
    inputs: Mark,
}

/// Row counts per streaming table.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Rows in `spikes`.
    pub spikes: u64,
    /// Rows in `weights`.
    pub weights: u64,
    /// Rows in `membrane`.
    pub membrane: u64,
    /// Rows in `transitions`.
    pub transitions: u64,
    /// Rows in `system`.
    pub system: u64,
}

/// A table of the neurons' events.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EventTable {
    /// Every spike.
    Spikes,
    /// Every weight change.
    Weights,
    /// Every membrane update of observed neurons.
    Membrane,
    /// Starts and stops of tonic firing.
    Transitions,
}

impl EventTable {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Spikes, Self::Weights, Self::Membrane, Self::Transitions];

    /// Its file in a recording's directory.
    pub fn file(self) -> &'static str {
        match self {
            Self::Spikes => "spikes.arrows",
            Self::Weights => "weights.arrows",
            Self::Membrane => "membrane.arrows",
            Self::Transitions => "transitions.arrows",
        }
    }
}

/// All streaming tables of a run.
pub(crate) struct Streams {
    spikes: Stream<Spikes>,
    weights: Stream<Weights>,
    membrane: Stream<Membrane>,
    transitions: Stream<Transitions>,
    system: Stream<System>,
    batch_rows: usize,
}

/// The columns of the streaming tables.
mod columns {
    use DataType::{Boolean, Float32, Int64, UInt32, UInt64, Utf8};
    use arrow::datatypes::{DataType, SchemaRef};

    use super::{col, schema};

    pub(super) fn spikes() -> SchemaRef {
        schema(vec![col("t_ns", UInt64), col("neuron", UInt64)])
    }

    pub(super) fn weights() -> SchemaRef {
        schema(vec![
            col("t_ns", UInt64),
            col("post", UInt64),
            col("synapse", UInt32),
            col("pre", UInt64),
            col("before", Float32),
            col("after", Float32),
        ])
    }

    pub(super) fn membrane() -> SchemaRef {
        schema(vec![col("t_ns", UInt64), col("neuron", UInt64), col("mv", Float32)])
    }

    pub(super) fn transitions() -> SchemaRef {
        schema(vec![col("t_ns", UInt64), col("neuron", UInt64), col("tonic", Boolean)])
    }

    pub(super) fn system() -> SchemaRef {
        schema(vec![
            col("t_ns", UInt64),
            col("wall_unix_ns", Int64),
            col("severity", Utf8),
            col("kind", Utf8),
            col("detail", Utf8),
        ])
    }

    pub(super) fn sensor_samples() -> SchemaRef {
        schema(vec![
            col("sensor", UInt32),
            col("channel", UInt32),
            col("t_sensor_ns", UInt64),
            col("t_ns", UInt64),
            col("value", Float32),
        ])
    }

    pub(super) fn sensor_inputs() -> SchemaRef {
        schema(vec![
            col("t_ns", UInt64),
            col("neuron", UInt64),
            col("sensor", UInt32),
            col("mv", Float32),
        ])
    }
}

impl Streams {
    pub(crate) fn create(dir: &Path, batch_rows: usize, compressed: bool) -> Result<Self> {
        Ok(Self {
            spikes: Stream::create(dir, "spikes", compressed, columns::spikes())?,
            weights: Stream::create(dir, "weights", compressed, columns::weights())?,
            membrane: Stream::create(dir, "membrane", compressed, columns::membrane())?,
            transitions: Stream::create(dir, "transitions", compressed, columns::transitions())?,
            system: Stream::create(dir, "system", compressed, columns::system())?,
            batch_rows: batch_rows.max(1),
        })
    }

    /// Goes on with a recording's tables where they were `marks` long.
    pub(crate) fn reopen(dir: &Path, batch_rows: usize, marks: &Marks) -> Result<Self> {
        let [spikes, weights, membrane, transitions] = marks.events;
        Ok(Self {
            spikes: Stream::reopen(dir, "spikes", columns::spikes(), spikes)?,
            weights: Stream::reopen(dir, "weights", columns::weights(), weights)?,
            membrane: Stream::reopen(dir, "membrane", columns::membrane(), membrane)?,
            transitions: Stream::reopen(dir, "transitions", columns::transitions(), transitions)?,
            system: Stream::reopen(dir, "system", columns::system(), marks.system)?,
            batch_rows: batch_rows.max(1),
        })
    }

    /// How long the tables are now, with all of it written to their files.
    pub(crate) fn mark(&mut self) -> Result<Marks> {
        Ok(Marks {
            events: self.marks()?,
            system: self.system.mark()?,
        })
    }

    pub(crate) fn event(&mut self, e: &Emitted<Event>) -> Result<()> {
        let neuron = e.src.raw();
        match e.event {
            Event::Spike { at } => self.spike(neuron, at),
            Event::Weight {
                synapse,
                pre,
                before,
                after,
            } => {
                let b = &mut self.weights.builders;
                b.t_ns.append_value(t_ns(e.at));
                b.post.append_value(neuron);
                b.synapse.append_value(synapse);
                b.pre.append_value(pre.raw());
                b.before.append_value(before);
                b.after.append_value(after);
                self.weights.row_added(self.batch_rows)
            }
            Event::Membrane { mv } => {
                let b = &mut self.membrane.builders;
                b.t_ns.append_value(t_ns(e.at));
                b.neuron.append_value(neuron);
                b.mv.append_value(mv);
                self.membrane.row_added(self.batch_rows)
            }
            Event::Transition(transition) => {
                let b = &mut self.transitions.builders;
                b.t_ns.append_value(t_ns(e.at));
                b.neuron.append_value(neuron);
                b.tonic.append_value(transition == Transition::StartedTonic);
                self.transitions.row_added(self.batch_rows)
            }
        }
    }

    pub(crate) fn spike(&mut self, neuron: u64, at: SimTime) -> Result<()> {
        let b = &mut self.spikes.builders;
        b.t_ns.append_value(t_ns(at));
        b.neuron.append_value(neuron);
        self.spikes.row_added(self.batch_rows)
    }

    pub(crate) fn notice(&mut self, n: &SystemNotice) -> Result<()> {
        let b = &mut self.system.builders;
        b.t_ns.append_value(t_ns(n.sim_time));
        let wall = n
            .wall_time
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX));
        b.wall_unix_ns.append_value(wall);
        b.severity.append_value(format!("{:?}", n.severity).to_lowercase());
        let debug = format!("{:?}", n.event);
        let kind_end = debug.find([' ', '{', '(']).unwrap_or(debug.len());
        b.kind.append_value(&debug[..kind_end]);
        b.detail.append_value(debug[kind_end..].trim());
        self.system.row_added(self.batch_rows)
    }

    /// Adds the event tables another recorder wrote: all of them, written to the files, or, if one fails, none.
    pub(crate) fn add_part<R: Read>(&mut self, open: impl Fn(EventTable) -> R) -> Result<()> {
        let before = self.marks()?;
        let added = EventTable::ALL
            .into_iter()
            .try_for_each(|table| self.append(table, open(table)))
            .and_then(|()| self.marks());
        if let Err(e) = added {
            self.spikes.back_to(before[0])?;
            self.weights.back_to(before[1])?;
            self.membrane.back_to(before[2])?;
            self.transitions.back_to(before[3])?;
            return Err(e);
        }
        Ok(())
    }

    /// How long the event tables are now, with all of it written to their files.
    fn marks(&mut self) -> Result<[Mark; 4]> {
        Ok([
            self.spikes.mark()?,
            self.weights.mark()?,
            self.membrane.mark()?,
            self.transitions.mark()?,
        ])
    }

    fn append(&mut self, table: EventTable, rows: impl Read) -> Result<()> {
        match table {
            EventTable::Spikes => self.spikes.append(rows),
            EventTable::Weights => self.weights.append(rows),
            EventTable::Membrane => self.membrane.append(rows),
            EventTable::Transitions => self.transitions.append(rows),
        }
    }

    pub(crate) fn finish(self) -> Result<Counts> {
        Ok(Counts {
            spikes: self.spikes.finish()?,
            weights: self.weights.finish()?,
            membrane: self.membrane.finish()?,
            transitions: self.transitions.finish()?,
            system: self.system.finish()?,
        })
    }
}

#[derive(Default)]
struct SensorSamples {
    sensor: UInt32Builder,
    channel: UInt32Builder,
    t_sensor_ns: UInt64Builder,
    t_ns: UInt64Builder,
    value: Float32Builder,
}

impl Columns for SensorSamples {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![
            Arc::new(self.sensor.finish()),
            Arc::new(self.channel.finish()),
            Arc::new(self.t_sensor_ns.finish()),
            Arc::new(self.t_ns.finish()),
            Arc::new(self.value.finish()),
        ]
    }
}

#[derive(Default)]
struct SensorInputs {
    t_ns: UInt64Builder,
    neuron: UInt64Builder,
    sensor: UInt32Builder,
    mv: Float32Builder,
}

impl Columns for SensorInputs {
    fn finish(&mut self) -> Vec<ArrayRef> {
        vec![
            Arc::new(self.t_ns.finish()),
            Arc::new(self.neuron.finish()),
            Arc::new(self.sensor.finish()),
            Arc::new(self.mv.finish()),
        ]
    }
}

/// Records what external sensors sent during a run: every sample (`sensor_samples.arrows`: sensor, channel, the
/// sensor's own time, the simulation time it was mapped to, value) and every neuron input the samples were encoded
/// into (`sensor_inputs.arrows`: t_ns, neuron, sensor, mv). Replaying the inputs reproduces the run.
pub struct SensorLog {
    samples: Stream<SensorSamples>,
    inputs: Stream<SensorInputs>,
    batch_rows: usize,
}

impl std::fmt::Debug for SensorLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SensorLog")
            .field("samples", &self.samples.total)
            .field("inputs", &self.inputs.total)
            .finish()
    }
}

impl SensorLog {
    /// Creates the two sensor tables in `dir` (which must exist).
    pub fn create(dir: &Path, batch_rows: usize) -> Result<Self> {
        Ok(Self {
            samples: Stream::create(dir, "sensor_samples", false, columns::sensor_samples())?,
            inputs: Stream::create(dir, "sensor_inputs", false, columns::sensor_inputs())?,
            batch_rows: batch_rows.max(1),
        })
    }

    /// Goes on with the tables in `dir` where they were `marks` long. What came after that goes.
    ///
    /// # Errors
    /// If they aren't there, or shorter.
    pub fn resume(dir: &Path, batch_rows: usize, marks: &SensorMarks) -> Result<Self> {
        Ok(Self {
            samples: Stream::reopen(dir, "sensor_samples", columns::sensor_samples(), marks.samples)?,
            inputs: Stream::reopen(dir, "sensor_inputs", columns::sensor_inputs(), marks.inputs)?,
            batch_rows: batch_rows.max(1),
        })
    }

    /// How far they have got, with all of it written to their files.
    ///
    /// # Errors
    /// If they can't be written.
    pub fn mark(&mut self) -> Result<SensorMarks> {
        Ok(SensorMarks {
            samples: self.samples.mark()?,
            inputs: self.inputs.mark()?,
        })
    }

    /// Records a sample.
    pub fn sample(&mut self, sensor: u32, channel: u32, t_sensor_ns: u64, t: SimTime, value: f32) -> Result<()> {
        let b = &mut self.samples.builders;
        b.sensor.append_value(sensor);
        b.channel.append_value(channel);
        b.t_sensor_ns.append_value(t_sensor_ns);
        b.t_ns.append_value(t_ns(t));
        b.value.append_value(value);
        self.samples.row_added(self.batch_rows)
    }

    /// Records an input to a neuron (by actor id).
    pub fn input(&mut self, sensor: u32, t: SimTime, neuron: u64, mv: f32) -> Result<()> {
        let b = &mut self.inputs.builders;
        b.t_ns.append_value(t_ns(t));
        b.neuron.append_value(neuron);
        b.sensor.append_value(sensor);
        b.mv.append_value(mv);
        self.inputs.row_added(self.batch_rows)
    }

    /// Closes the tables; returns (samples, inputs) recorded.
    pub fn finish(self) -> Result<(u64, u64)> {
        Ok((self.samples.finish()?, self.inputs.finish()?))
    }
}
