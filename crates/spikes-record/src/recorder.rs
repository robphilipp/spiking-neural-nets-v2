//! The recorder: static tables at the start, then a thread that streams events to disk.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use arrow::array::{
    ArrayRef, BooleanArray, Float32Array, Float64Array, Int64Array, RecordBatch, StringArray, UInt32Array, UInt64Array,
};
use arrow::datatypes::{DataType, Field};
use arrow::ipc::writer::FileWriter;
use spikes_dna::NetworkDescription;
use spikes_model::Sign;
use spikes_network::{Network, NeuronActor, Runtime};
use tempo_runtime::{ActorId, SimTime};

use crate::tables::{Counts, EventTable, Streams, schema, t_ns};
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
    thread: JoinHandle<Result<Streams>>,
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
        let synapses = synapse_rows(rt, network);
        Self::start_with(dir, rt, network, description, run, options, &synapses)
    }

    /// Like [`Self::start`], with the synapses as given (on a cluster's coordinator: every node's, see
    /// [`synapse_rows`]).
    pub fn start_with(
        dir: impl AsRef<Path>,
        rt: &Runtime,
        network: &Network,
        description: &NetworkDescription,
        run: RunInfo<'_>,
        options: RecordOptions,
        synapses: &[SynapseRow],
    ) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        write_run(&dir, rt.shards(), run, (rt.now(), None))?;
        let neurons = write_neurons(&dir, network, description)?;
        let synapses = write_synapses(&dir, synapses)?;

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
        let thread = std::thread::Builder::new()
            .name("spikes-record".into())
            .spawn(move || -> Result<Streams> {
                loop {
                    // Read the flag first: everything sent before `finish` set it is then already queued.
                    let done = stopping.load(Ordering::Acquire);
                    let batches = if done {
                        vec![events.drain()]
                    } else {
                        events
                            .next_batch_timeout(Duration::from_millis(20))
                            .into_iter()
                            .collect()
                    };
                    for batch in &batches {
                        for e in batch {
                            streams.event(e)?;
                        }
                    }
                    for notice in notices.iter().flat_map(|n| n.drain()) {
                        streams.notice(&notice)?;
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
            thread,
        })
    }

    /// The run directory.
    pub fn dir(&self) -> &Path {
        &self.dir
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
        let synapses = synapses.map_or(Ok(0), |rows| write_synapses(&self.dir, rows))?;
        Ok(Summary {
            dir: self.dir,
            neurons: self.neurons,
            synapses,
            rows: self.streams.finish()?,
        })
    }
}

fn write_table(dir: &Path, name: &str, fields: Vec<Field>, columns: Vec<ArrayRef>) -> Result<()> {
    let schema = schema(fields);
    let batch = RecordBatch::try_new(schema.clone(), columns)?;
    let mut writer = FileWriter::try_new(File::create(dir.join(format!("{name}.arrow")))?, &schema)?;
    writer.write(&batch)?;
    writer.finish()?;
    Ok(())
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

fn write_neurons(dir: &Path, network: &Network, description: &NetworkDescription) -> Result<u64> {
    let n = description.neurons.len().min(network.ids.len());
    let neurons = || description.neurons.iter().take(n);
    let position = |axis: usize| Float64Array::from_iter_values(neurons().map(|d| d.location_um()[axis]));
    write_table(
        dir,
        "neurons",
        vec![
            col("neuron", DataType::UInt64),
            col("name", DataType::Utf8),
            col("population", DataType::Utf8),
            col("kind", DataType::Utf8),
            col("inhibitory", DataType::Boolean),
            col("x", DataType::Float64),
            col("y", DataType::Float64),
            col("z", DataType::Float64),
        ],
        vec![
            Arc::new(UInt64Array::from_iter_values(
                network.ids.iter().take(n).map(ActorId::raw),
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
        ],
    )?;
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

/// The synapses of the neurons stored in `rt` (on a node of a cluster, only its own).
pub fn synapse_rows(rt: &Runtime, network: &Network) -> Vec<SynapseRow> {
    let mut rows = Vec::new();
    // Where each neuron's begin.
    let mut first = Vec::with_capacity(network.ids.len());
    for id in network.ids.iter() {
        first.push(rows.len());
        if let Some(neuron) = rt.actor::<NeuronActor>(id) {
            rows.extend(synapse_rows_of(id, neuron));
        }
    }
    // The delays are with the routes.
    for (pre, edge) in rt.edges_here() {
        if let Some(post) = network.index(edge.target)
            && let Some(row) = rows.get_mut(first[post as usize] + edge.edge.0 as usize)
            && (row.post, row.pre) == (edge.target.raw(), pre.raw())
        {
            row.delay_ns = u32::try_from(edge.delay.as_nanos()).ok();
        }
    }
    rows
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

fn write_synapses(dir: &Path, rows: &[SynapseRow]) -> Result<u64> {
    let (mut post, mut index, mut pre, mut weight, mut equilibrium, mut inhibitory) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let delay: UInt32Array = rows.iter().map(|r| r.delay_ns).collect();
    for r in rows {
        post.push(r.post);
        index.push(r.synapse);
        pre.push(r.pre);
        weight.push(r.weight);
        equilibrium.push(r.equilibrium);
        inhibitory.push(Some(r.inhibitory));
    }
    let rows = post.len() as u64;
    write_table(
        dir,
        "synapses",
        vec![
            col("post", DataType::UInt64),
            col("synapse", DataType::UInt32),
            col("pre", DataType::UInt64),
            col("weight", DataType::Float32),
            col("equilibrium", DataType::Float32),
            col("inhibitory", DataType::Boolean),
            Field::new("delay_ns", DataType::UInt32, true),
        ],
        vec![
            Arc::new(UInt64Array::from(post)),
            Arc::new(UInt32Array::from(index)),
            Arc::new(UInt64Array::from(pre)),
            Arc::new(Float32Array::from(weight)),
            Arc::new(Float32Array::from(equilibrium)),
            Arc::new(BooleanArray::from(inhibitory)),
            Arc::new(delay),
        ],
    )?;
    Ok(rows)
}
