//! The recorder: static tables at the start, then a thread that streams events to disk.

use std::fs::File;
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use arrow::array::{
    ArrayRef, BooleanArray, Float32Array, Float64Array, Int64Array, RecordBatch, StringArray, UInt32Array, UInt64Array,
};
use arrow::datatypes::{DataType, Field, SchemaRef};
use arrow::ipc::writer::FileWriter;
use spikes_dna::NetworkDescription;
use spikes_model::Sign;
use spikes_network::{Network, NeuronActor, Runtime};
use tempo_runtime::{ActorId, SimTime};

use crate::tables::{Counts, EventTable, Marks, Streams, schema, t_ns};
use crate::{RecordError, Result};

/// Recording settings.
#[derive(Copy, Clone, Debug)]
pub struct RecordOptions {
    /// Rows per Arrow record batch in the streaming tables. Larger batches compress and load better; smaller ones
    /// reach the disk sooner.
    pub batch_rows: usize,
}

impl Default for RecordOptions {
    fn default() -> Self {
        Self { batch_rows: 65_536 }
    }
}

/// What the run is, for `run.arrow`.
#[derive(Copy, Clone, Debug)]
pub struct RunInfo<'a> {
    /// The runtime's seed.
    pub seed: u64,
    /// The network description's source text (`.boo`).
    pub description: &'a str,
}

/// What a finished recording holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The run directory.
    pub dir: PathBuf,
    /// Neurons in `neurons.arrow`.
    pub neurons: u64,
    /// Synapses in `synapses.arrow`.
    pub synapses: u64,
    /// Rows in each streaming table.
    pub rows: Counts,
}

/// Records a run: create it after building the network and before running, then call [`Recorder::finish`] after
/// the run.
#[derive(Debug)]
pub struct Recorder {
    dir: PathBuf,
    neurons: u64,
    synapses: u64,
    stop: Arc<AtomicBool>,
    marks: Sender<Asked>,
    thread: JoinHandle<Result<Streams>>,
}

/// Where to say how far the recording has got.
type Asked = Sender<Result<Marks>>;

/// How long the recording's thread waits for events before it looks for something else to do.
const WAIT: Duration = Duration::from_millis(5);

/// Notes how far a recording has got (see [`Recorder::marker`]).
#[derive(Clone, Debug)]
pub struct Marker(Sender<Asked>);

impl Marker {
    /// How far the recording has got with all that has been emitted before this. Everything until there is in its files when
    /// this returns.
    ///
    /// Ask while the run waits, such as when it has been saved (`tempo_runtime::Control::save`): otherwise it can be a little
    /// further.
    ///
    /// # Errors
    /// If it couldn't be written, or the recording is over.
    pub fn mark(&self) -> Result<Marks> {
        let (tell, told) = channel();
        self.0.send(tell).map_err(|_| RecordError::Over)?;
        told.recv().map_err(|_| RecordError::Over)?
    }
}

impl Recorder {
    /// Creates `dir` (and its parents), writes the static tables, and starts recording events.
    pub fn start(
        dir: impl AsRef<Path>,
        rt: &Runtime,
        network: &Network,
        description: &NetworkDescription,
        run: RunInfo<'_>,
        options: RecordOptions,
    ) -> Result<Self> {
        let synapses = |table: &mut SynapseTable| each_synapse(rt, network, |rows| table.add(rows));
        Self::start_with(dir, rt, network, description, run, options, Some(synapses))
    }

    /// Like [`Self::start`], with the synapses that `synapses` adds (on a cluster's coordinator: every node's). `None`: they
    /// aren't to be in it.
    pub fn start_with(
        dir: impl AsRef<Path>,
        rt: &Runtime,
        network: &Network,
        description: &NetworkDescription,
        run: RunInfo<'_>,
        options: RecordOptions,
        synapses: Option<impl FnOnce(&mut SynapseTable) -> Result<()>>,
    ) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        write_run(&dir, rt.shards(), run, (rt.now(), None))?;
        let neurons = write_neurons(&dir, network, description)?;
        let synapses = match synapses {
            Some(add) => {
                let mut table = SynapseTable::create(&dir)?;
                add(&mut table)?;
                table.finish()?
            }
            None => 0,
        };

        let streams = Streams::create(&dir, options.batch_rows, false)?;
        Self::record(dir, rt, streams, true, (neurons, synapses))
    }

    /// Records only the events of the neurons in `rt`: a cluster node's part of a recording, which the coordinator
    /// [adds](Stopped::add_part) to its own after the run. (It's compressed, as it goes over the network. The system
    /// notices are the coordinator's to record.)
    pub fn start_part(dir: impl AsRef<Path>, rt: &Runtime, options: RecordOptions) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        let streams = Streams::create(&dir, options.batch_rows, true)?;
        Self::record(dir, rt, streams, false, (0, 0))
    }

    /// Goes on with the recording in `dir` from where it had got at `marks`: what was recorded after that is cut off, as `rt`
    /// goes on from there. (For the summary: it has so many `neurons` and `synapses`.)
    ///
    /// # Errors
    /// If its tables aren't there or shorter, or can't be written.
    pub fn resume(
        dir: impl AsRef<Path>,
        rt: &Runtime,
        options: RecordOptions,
        marks: &Marks,
        (neurons, synapses): (u64, u64),
    ) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        let streams = Streams::reopen(&dir, options.batch_rows, marks)?;
        Self::record(dir, rt, streams, true, (neurons, synapses))
    }

    fn record(
        dir: PathBuf,
        rt: &Runtime,
        mut streams: Streams,
        with_notices: bool,
        (neurons, synapses): (u64, u64),
    ) -> Result<Self> {
        let events = rt.subscribe_lossless();
        let notices = with_notices.then(|| rt.system_events());
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let (marks, to_mark) = channel::<Asked>();
        let thread = std::thread::Builder::new()
            .name("spikes-record".into())
            .spawn(move || -> Result<Streams> {
                loop {
                    // (All that was emitted before this was asked is queued by now, too.)
                    let asked = to_mark.try_recv().ok();
                    // Read the flag first: everything sent before `finish` set it is then already queued.
                    let done = stopping.load(Ordering::Acquire);
                    let batches = if done || asked.is_some() {
                        vec![events.drain()]
                    } else {
                        events.next_batch_timeout(WAIT).into_iter().collect()
                    };
                    for batch in &batches {
                        for e in batch {
                            streams.event(e)?;
                        }
                    }
                    for notice in notices.iter().flat_map(|n| n.drain()) {
                        streams.notice(&notice)?;
                    }
                    if let Some(asked) = asked {
                        // (Who asked may not wait any more.)
                        let _ = asked.send(streams.mark());
                    }
                    if done {
                        return Ok(streams);
                    }
                }
            })?;
        Ok(Self {
            dir,
            neurons,
            synapses,
            stop,
            marks,
            thread,
        })
    }

    /// The run directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// How many neurons and synapses it lists.
    pub fn listed(&self) -> (u64, u64) {
        (self.neurons, self.synapses)
    }

    /// Notes how far the recording has got, as long as it goes on.
    pub fn marker(&self) -> Marker {
        Marker(self.marks.clone())
    }

    /// Writes everything recorded so far and closes the files. Call it after the run (e.g. after
    /// `Runtime::run_until` returns, or after the control plane has stopped the run).
    pub fn finish(self) -> Result<Summary> {
        self.stop()?.finish()
    }

    /// Stops recording, like [`Self::finish`], with everything recorded so far written, but leaves the files open for
    /// what other nodes of a cluster recorded.
    pub fn stop(self) -> Result<Stopped> {
        self.stop.store(true, Ordering::Release);
        let streams = self.thread.join().map_err(|_| RecordError::WriterPanicked)??;
        Ok(Stopped {
            dir: self.dir,
            neurons: self.neurons,
            synapses: self.synapses,
            streams,
        })
    }
}

/// A recording whose run is over (see [`Recorder::stop`]).
pub struct Stopped {
    dir: PathBuf,
    neurons: u64,
    synapses: u64,
    streams: Streams,
}

impl std::fmt::Debug for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stopped")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl Stopped {
    /// Where the recording is.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Adds what another node [recorded](Recorder::start_part); `open` reads the contents of a table's file. If any of
    /// it can't be added, none of it is. Otherwise it's in the files when this returns.
    pub fn add_part<R: Read>(&mut self, open: impl Fn(EventTable) -> R) -> Result<()> {
        self.streams.add_part(open)
    }

    /// Closes the files.
    pub fn finish(self) -> Result<Summary> {
        Ok(Summary {
            dir: self.dir,
            neurons: self.neurons,
            synapses: self.synapses,
            rows: self.streams.finish()?,
        })
    }
}

/// Writes a recording of a moment of a run after it happened, from spikes that were kept. It's a recording like any other
/// (its weight, membrane and other tables are empty), so whatever reads those reads it.
pub struct MomentRecorder {
    dir: PathBuf,
    neurons: u64,
    streams: Streams,
}

impl std::fmt::Debug for MomentRecorder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MomentRecorder")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl MomentRecorder {
    /// Creates `dir` (and its parents), and lists the network's neurons there.
    pub fn create(dir: impl AsRef<Path>, network: &Network, description: &NetworkDescription) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            neurons: write_neurons(&dir, network, description)?,
            streams: Streams::create(&dir, RecordOptions::default().batch_rows, false)?,
            dir,
        })
    }

    /// Adds spikes: each neuron's actor ID, and when.
    pub fn spikes(&mut self, spikes: impl IntoIterator<Item = (u64, SimTime)>) -> Result<()> {
        for (neuron, at) in spikes {
            self.streams.spike(neuron, at)?;
        }
        Ok(())
    }

    /// Closes the files. The moment was from `from` until `until`, of `run` on so many shards; `synapses` are as they are
    /// now, `None` if they aren't to be in it.
    pub fn finish(
        self,
        run: RunInfo<'_>,
        shards: usize,
        (from, until): (SimTime, SimTime),
        synapses: Option<&[SynapseRow]>,
    ) -> Result<Summary> {
        write_run(&self.dir, shards, run, (from, Some(until)))?;
        let synapses = match synapses {
            Some(rows) => {
                let mut table = SynapseTable::create(&self.dir)?;
                table.add(rows)?;
                table.finish()?
            }
            None => 0,
        };
        Ok(Summary {
            dir: self.dir,
            neurons: self.neurons,
            synapses,
            rows: self.streams.finish()?,
        })
    }
}

/// A table's file, open for more rows.
struct Table {
    schema: SchemaRef,
    writer: FileWriter<File>,
}

impl Table {
    fn create(dir: &Path, name: &str, fields: Vec<Field>) -> Result<Self> {
        let schema = schema(fields);
        let file = File::create(dir.join(format!("{name}.arrow")))?;
        Ok(Self {
            writer: FileWriter::try_new(file, &schema)?,
            schema,
        })
    }

    fn add(&mut self, columns: Vec<ArrayRef>) -> Result<()> {
        Ok((self.writer).write(&RecordBatch::try_new(self.schema.clone(), columns)?)?)
    }

    fn finish(mut self) -> Result<()> {
        Ok(self.writer.finish()?)
    }
}

fn write_table(dir: &Path, name: &str, fields: Vec<Field>, columns: Vec<ArrayRef>) -> Result<()> {
    let mut table = Table::create(dir, name, fields)?;
    table.add(columns)?;
    table.finish()
}

fn col(name: &str, data_type: DataType) -> Field {
    Field::new(name, data_type, false)
}

/// `span` is when the recording begins and, if that is known, ends.
fn write_run(dir: &Path, shards: usize, run: RunInfo<'_>, span: (SimTime, Option<SimTime>)) -> Result<()> {
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX));
    write_table(
        dir,
        "run",
        vec![
            col("seed", DataType::UInt64),
            col("shards", DataType::UInt32),
            col("started_unix_ns", DataType::Int64),
            col("recorder", DataType::Utf8),
            col("description", DataType::Utf8),
            col("from_ns", DataType::UInt64),
            Field::new("to_ns", DataType::UInt64, true),
        ],
        vec![
            Arc::new(UInt64Array::from(vec![run.seed])),
            Arc::new(UInt32Array::from(vec![shards as u32])),
            Arc::new(Int64Array::from(vec![started])),
            Arc::new(StringArray::from(vec![concat!(
                "spikes-record ",
                env!("CARGO_PKG_VERSION")
            )])),
            Arc::new(StringArray::from(vec![run.description])),
            Arc::new(UInt64Array::from(vec![t_ns(span.0)])),
            Arc::new(UInt64Array::from(vec![span.1.map(t_ns)])),
        ],
    )
}

/// The rows of a table of neurons or synapses that are made at once: a large network's take far more memory than a machine
/// has.
const ROWS_AT_ONCE: usize = 1 << 20;

fn write_neurons(dir: &Path, network: &Network, description: &NetworkDescription) -> Result<u64> {
    let fields = vec![
        col("neuron", DataType::UInt64),
        col("name", DataType::Utf8),
        col("population", DataType::Utf8),
        col("kind", DataType::Utf8),
        col("inhibitory", DataType::Boolean),
        col("x", DataType::Float64),
        col("y", DataType::Float64),
        col("z", DataType::Float64),
    ];
    let mut table = Table::create(dir, "neurons", fields)?;
    let n = description.neurons.len().min(network.ids.len());
    for first in (0..n.max(1)).step_by(ROWS_AT_ONCE) {
        let some = first..n.min(first + ROWS_AT_ONCE);
        let neurons = || some.clone().filter_map(|i| description.neurons.get(i));
        let position = |axis: usize| Float64Array::from_iter_values(neurons().map(|d| d.location_um()[axis]));
        table.add(vec![
            Arc::new(UInt64Array::from_iter_values(
                some.clone().map(|i| network.ids.at(i as u32).raw()),
            )),
            Arc::new(StringArray::from_iter_values(neurons().map(|d| d.id()))),
            Arc::new(StringArray::from_iter_values(
                neurons().map(|d| d.population().unwrap_or_default()),
            )),
            Arc::new(StringArray::from_iter_values(neurons().map(|d| d.params().kind.name()))),
            Arc::new(BooleanArray::from_iter(neurons().map(|d| Some(d.inhibitory())))),
            Arc::new(position(0)),
            Arc::new(position(1)),
            Arc::new(position(2)),
        ])?;
    }
    table.finish()?;
    Ok(n as u64)
}

/// One trial of a run's input protocol (a row of `trials.arrow`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrialRow {
    /// Its number, from 1.
    pub trial: u32,
    /// Its condition (empty without conditions).
    pub condition: String,
    /// When it starts and ends (simulation time, ns).
    pub start_ns: u64,
    pub end_ns: u64,
}

/// Writes `trials.arrow` into a run directory: the run's trials, in order.
///
/// # Errors
/// If the file can't be written.
pub fn write_trials(dir: impl AsRef<Path>, trials: &[TrialRow]) -> Result<()> {
    write_table(
        dir.as_ref(),
        "trials",
        vec![
            col("trial", DataType::UInt32),
            col("condition", DataType::Utf8),
            col("start_ns", DataType::UInt64),
            col("end_ns", DataType::UInt64),
        ],
        vec![
            Arc::new(UInt32Array::from_iter_values(trials.iter().map(|t| t.trial))),
            Arc::new(StringArray::from_iter_values(
                trials.iter().map(|t| t.condition.as_str()),
            )),
            Arc::new(UInt64Array::from_iter_values(trials.iter().map(|t| t.start_ns))),
            Arc::new(UInt64Array::from_iter_values(trials.iter().map(|t| t.end_ns))),
        ],
    )
}

/// One synapse as it is now (a row of the `synapses` table).
#[derive(Copy, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SynapseRow {
    /// The receiving neuron's actor ID.
    pub post: u64,
    /// The synapse's index on it.
    pub synapse: u32,
    /// The sending neuron's actor ID.
    pub pre: u64,
    /// Weight.
    pub weight: f32,
    /// Equilibrium weight.
    pub equilibrium: f32,
    /// Inhibitory.
    pub inhibitory: bool,
    /// How long after a spike of the sender it arrives, if known (not while the network runs, nor for a pruned one).
    pub delay_ns: Option<u32>,
}

/// How long the synapses of the neurons stored in a runtime take: that is with the routes, not with the neurons.
#[derive(Clone, Debug)]
pub struct Delays {
    /// By the block of a neuron's actor and its index there, where in `delays` its synapses' begin.
    first: Vec<Vec<usize>>,
    /// In ns, [`Self::UNKNOWN`] if it isn't known (of a pruned synapse).
    delays: Vec<u32>,
}

impl Delays {
    const UNKNOWN: u32 = u32::MAX;

    /// Those of the neurons in `rt`.
    pub fn of(rt: &Runtime, network: &Network) -> Self {
        let mut first: Vec<Vec<usize>> = Vec::new();
        let mut count = 0;
        for (neurons, _) in network.ids.stretches().filter(|(_, first)| rt.is_local(*first)) {
            for id in neurons.map(|i| network.ids.at(i)) {
                let Some(neuron) = rt.actor::<NeuronActor>(id) else {
                    continue;
                };
                let (block, index) = (id.block().raw() as usize, usize::from(id.index_in_block()));
                if first.len() <= block {
                    first.resize_with(block + 1, Vec::new);
                }
                if first[block].len() <= index {
                    first[block].resize(index + 1, 0);
                }
                first[block][index] = count;
                count += neuron.synapses.len();
            }
        }
        let mut delays = vec![Self::UNKNOWN; count];
        for (pre, edge) in rt.edges_here() {
            let (post, index) = (edge.target, edge.edge.0 as usize);
            if let Some(neuron) = rt.actor::<NeuronActor>(post)
                && index < neuron.pre.len()
                && neuron.pre.get(index) == pre
            {
                let first = first[post.block().raw() as usize][usize::from(post.index_in_block())];
                delays[first + index] = u32::try_from(edge.delay.as_nanos()).unwrap_or(Self::UNKNOWN);
            }
        }
        Self { first, delays }
    }

    fn get(&self, post: ActorId, synapse: usize) -> Option<u32> {
        let neurons = self.first.get(post.block().raw() as usize)?;
        let first = neurons.get(usize::from(post.index_in_block()))?;
        self.delays
            .get(first + synapse)
            .copied()
            .filter(|&d| d != Self::UNKNOWN)
    }
}

/// How many synapses the neurons stored in `rt` have, without pruned ones.
pub fn synapse_count(rt: &Runtime, network: &Network) -> u64 {
    let here = network.ids.stretches().filter(|(_, first)| rt.is_local(*first));
    here.flat_map(|(neurons, _)| neurons)
        .filter_map(|i| rt.actor::<NeuronActor>(network.ids.at(i)))
        .map(|neuron| neuron.pre.iter().filter(|&pre| pre != ActorId::WORLD).count() as u64)
        .sum()
}

/// The synapses of those of `neurons` that are stored in `rt`, which `delays` are of.
pub fn synapses_of(rt: &Runtime, network: &Network, delays: &Delays, neurons: Range<u32>) -> Vec<SynapseRow> {
    let mut rows = Vec::new();
    let some = (network.ids.stretches_from(neurons.start)).take_while(|(some, _)| some.start < neurons.end);
    for (some, _) in some.filter(|(_, first)| rt.is_local(*first)) {
        for id in (some.start..some.end.min(neurons.end)).map(|i| network.ids.at(i)) {
            if let Some(neuron) = rt.actor::<NeuronActor>(id) {
                rows.extend(synapse_rows_of(id, neuron).map(|row| SynapseRow {
                    delay_ns: delays.get(id, row.synapse as usize),
                    ..row
                }));
            }
        }
    }
    rows
}

/// All neurons of a network with so many synapses, in pieces, in order: of so many neurons at once that their synapses don't
/// take much memory.
pub fn in_pieces(neurons: u32, synapses: u64) -> impl Iterator<Item = Range<u32>> {
    let each = synapses.div_ceil(u64::from(neurons.max(1))).max(1);
    let at_once = (ROWS_AT_ONCE as u64).div_ceil(each) as usize;
    (0..neurons)
        .step_by(at_once)
        .map(move |first| first..neurons.min(first.saturating_add(at_once as u32)))
}

/// Gives `each` the synapses of the neurons stored in `rt` (on a node of a cluster, only its own), piece by piece.
pub fn each_synapse<E>(
    rt: &Runtime,
    network: &Network,
    mut each: impl FnMut(&[SynapseRow]) -> std::result::Result<(), E>,
) -> std::result::Result<(), E> {
    let delays = Delays::of(rt, network);
    for neurons in in_pieces(network.ids.len() as u32, delays.delays.len() as u64) {
        each(&synapses_of(rt, network, &delays, neurons))?;
    }
    Ok(())
}

/// The synapses of the neurons stored in `rt` (on a node of a cluster, only its own).
pub fn synapse_rows(rt: &Runtime, network: &Network) -> Vec<SynapseRow> {
    synapses_of(rt, network, &Delays::of(rt, network), 0..network.ids.len() as u32)
}

/// One neuron's synapses, for example of a network that runs (see `tempo_runtime::Control::visit`).
pub fn synapse_rows_of(id: ActorId, neuron: &NeuronActor) -> impl Iterator<Item = SynapseRow> + '_ {
    let synapses = neuron.synapses.iter().zip(neuron.pre.iter());
    synapses.enumerate().map(move |(i, (syn, from))| SynapseRow {
        post: id.raw(),
        synapse: i as u32,
        pre: from.raw(),
        weight: syn.weight,
        equilibrium: syn.equilibrium,
        inhibitory: syn.sign == Sign::Inhibitory,
        delay_ns: None,
    })
}

/// A recording's synapses, which are added piece by piece.
pub struct SynapseTable {
    table: Table,
    rows: u64,
}

impl std::fmt::Debug for SynapseTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SynapseTable")
            .field("rows", &self.rows)
            .finish_non_exhaustive()
    }
}

impl SynapseTable {
    fn create(dir: &Path) -> Result<Self> {
        let fields = vec![
            col("post", DataType::UInt64),
            col("synapse", DataType::UInt32),
            col("pre", DataType::UInt64),
            col("weight", DataType::Float32),
            col("equilibrium", DataType::Float32),
            col("inhibitory", DataType::Boolean),
            Field::new("delay_ns", DataType::UInt32, true),
        ];
        Ok(Self {
            table: Table::create(dir, "synapses", fields)?,
            rows: 0,
        })
    }

    /// Adds these at the end.
    ///
    /// # Errors
    /// If they can't be written.
    pub fn add(&mut self, rows: &[SynapseRow]) -> Result<()> {
        for some in rows.chunks(ROWS_AT_ONCE) {
            self.table.add(vec![
                Arc::new(some.iter().map(|r| Some(r.post)).collect::<UInt64Array>()),
                Arc::new(some.iter().map(|r| Some(r.synapse)).collect::<UInt32Array>()),
                Arc::new(some.iter().map(|r| Some(r.pre)).collect::<UInt64Array>()),
                Arc::new(some.iter().map(|r| Some(r.weight)).collect::<Float32Array>()),
                Arc::new(some.iter().map(|r| Some(r.equilibrium)).collect::<Float32Array>()),
                Arc::new(some.iter().map(|r| Some(r.inhibitory)).collect::<BooleanArray>()),
                Arc::new(some.iter().map(|r| r.delay_ns).collect::<UInt32Array>()),
            ])?;
        }
        self.rows += rows.len() as u64;
        Ok(())
    }

    fn finish(self) -> Result<u64> {
        self.table.finish()?;
        Ok(self.rows)
    }
}
