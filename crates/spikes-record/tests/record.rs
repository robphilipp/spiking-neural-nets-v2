//! Recording a run and reading it back.

use std::path::{Path, PathBuf};

use arrow::array::{Array, AsArray, RecordBatch};
use arrow::datatypes::{Float32Type, UInt32Type, UInt64Type};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use spikes_dna::NetworkDescription;
use spikes_network::{BuildOptions, Event, Network, PoissonInput, Runtime, build};
use spikes_record::{
    Delays, EventTable, RecordError, RecordOptions, Recorder, RunInfo, in_pieces, read_table, synapse_count,
    synapse_rows, synapses_of, to_parquet, to_parquet_in_parts,
};
use tempo_runtime::{Emitted, RuntimeConfig, SimDuration, SimTime};

const SEED: u64 = 7;

fn source() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/networks/stdp-test.boo");
    std::fs::read_to_string(path).unwrap()
}

fn out_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The STDP test network, driven by Poisson input for 2 s, with the output neuron observed.
fn driven(shards: usize) -> (Runtime, Network, NetworkDescription) {
    let description = spikes_dna::parse(&source()).unwrap();
    let mut rt = Runtime::new(RuntimeConfig {
        seed: SEED,
        shards,
        min_remote_delay: Some(SimDuration::from_millis(1)),
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let net = build(
        &mut rt,
        &description,
        &BuildOptions {
            record_weights: true,
            ..BuildOptions::default()
        },
    );
    rt.observe(net.neuron("output-1").unwrap().id(), true);
    rt.spawn(PoissonInput {
        rate_hz: 40.0,
        targets: net.matching(|n| n.starts_with("input")),
        mv: 3.0,
        delay: SimDuration::from_millis(1),
        start: SimTime::ZERO,
        until: SimTime::from_start(SimDuration::from_secs(2)),
    });
    (rt, net, description)
}

/// Starts to record a [`driven`] network. Returns the directory, too.
fn start(
    name: &str,
    (rt, net, description): (&Runtime, &Network, &NetworkDescription),
    batch_rows: usize,
) -> (PathBuf, Recorder) {
    let dir = out_dir(name);
    let info = RunInfo {
        seed: SEED,
        description: &source(),
    };
    let recorder = Recorder::start(&dir, rt, net, description, info, RecordOptions { batch_rows }).unwrap();
    (dir, recorder)
}

/// Records 2 s of a [`driven`] network. Returns the directory and the events the runtime buffered, for comparison.
fn record(name: &str, shards: usize, batch_rows: usize) -> (PathBuf, Vec<Emitted<Event>>) {
    let (mut rt, net, description) = driven(shards);
    let (dir, recorder) = start(name, (&rt, &net, &description), batch_rows);
    rt.run_until(SimTime::from_start(SimDuration::from_secs(2)));
    let summary = recorder.finish().unwrap();
    assert_eq!((summary.neurons, summary.synapses), (3, 2));
    (dir, rt.take_events())
}

fn u64s(batch: &RecordBatch, column: &str) -> Vec<u64> {
    batch
        .column_by_name(column)
        .unwrap()
        .as_primitive::<UInt64Type>()
        .values()
        .to_vec()
}

#[test]
fn every_event_is_recorded() {
    let (dir, events) = record("every_event", 1, 7); // tiny batches: many record batches per stream
    let count = |f: fn(&Event) -> bool| events.iter().filter(|e| f(&e.event)).count();
    let spikes = read_table(&dir.join("spikes.arrows")).unwrap();
    let weights = read_table(&dir.join("weights.arrows")).unwrap();
    let membrane = read_table(&dir.join("membrane.arrows")).unwrap();
    assert!(spikes.num_rows() > 50, "{}", spikes.num_rows());
    assert_eq!(spikes.num_rows(), count(|e| matches!(e, Event::Spike { .. })));
    assert_eq!(weights.num_rows(), count(|e| matches!(e, Event::Weight { .. })));
    assert_eq!(membrane.num_rows(), count(|e| matches!(e, Event::Membrane { .. })));
    assert!(weights.num_rows() > 0 && membrane.num_rows() > 0);

    // Values survive: the spike times and the last weight change of each synapse.
    let mut expected: Vec<(u64, u64)> = events
        .iter()
        .filter_map(|e| match e.event {
            Event::Spike { at } => Some((at.since_start().as_nanos(), e.src.raw())),
            _ => None,
        })
        .collect();
    let mut got: Vec<(u64, u64)> = u64s(&spikes, "t_ns").into_iter().zip(u64s(&spikes, "neuron")).collect();
    expected.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, expected);

    // On one shard rows are in emission order, so the weight changes match one for one.
    let after = weights.column_by_name("after").unwrap().as_primitive::<Float32Type>();
    let synapse = weights.column_by_name("synapse").unwrap().as_primitive::<UInt32Type>();
    let expected: Vec<(u32, f32)> = events
        .iter()
        .filter_map(|e| match e.event {
            Event::Weight { synapse, after, .. } => Some((synapse, after)),
            _ => None,
        })
        .collect();
    let got: Vec<(u32, f32)> = synapse
        .values()
        .iter()
        .copied()
        .zip(after.values().iter().copied())
        .collect();
    assert_eq!(got, expected);
}

#[test]
fn static_tables_describe_the_network() {
    let (dir, _) = record("static_tables", 1, 1024);
    let neurons = read_table(&dir.join("neurons.arrow")).unwrap();
    let names = neurons.column_by_name("name").unwrap().as_string::<i32>();
    let names: Vec<&str> = (0..names.len()).map(|i| names.value(i)).collect();
    assert_eq!(names, ["input-1", "input-2", "output-1"]);
    let x = neurons
        .column_by_name("x")
        .unwrap()
        .as_primitive::<arrow::datatypes::Float64Type>();
    assert_eq!(x.value(0), 1000.0, "1 mm in µm");
    let kinds = neurons.column_by_name("kind").unwrap().as_string::<i32>();
    assert_eq!(kinds.value(2), "monostable_integrator");

    let synapses = read_table(&dir.join("synapses.arrow")).unwrap();
    let ids = u64s(&neurons, "neuron");
    assert_eq!(u64s(&synapses, "post"), [ids[2], ids[2]]);
    assert_eq!(u64s(&synapses, "pre"), [ids[0], ids[1]]);

    let run = read_table(&dir.join("run.arrow")).unwrap();
    assert_eq!(u64s(&run, "seed"), [SEED]);
    assert!(
        run.column_by_name("description")
            .unwrap()
            .as_string::<i32>()
            .value(0)
            .contains("output-1")
    );
    assert_eq!(
        run.schema().metadata().get("spikes.format").map(String::as_str),
        Some("1")
    );
}

fn parquet_table(path: &Path) -> RecordBatch {
    let reader = ParquetRecordBatchReaderBuilder::try_new(std::fs::File::open(path).unwrap())
        .unwrap()
        .build()
        .unwrap();
    let batches: Vec<RecordBatch> = reader.map(Result::unwrap).collect();
    arrow::compute::concat_batches(&batches[0].schema(), &batches).unwrap()
}

#[test]
fn parquet_is_sorted_and_independent_of_shard_count() {
    let mut tables = Vec::new();
    for shards in [1, 3] {
        let (dir, _) = record(&format!("parquet_{shards}"), shards, 1024);
        let written = to_parquet(&dir).unwrap();
        assert_eq!(written.len(), 8, "{written:?}");
        let spikes = parquet_table(&dir.join("spikes.parquet"));
        let t = u64s(&spikes, "t_ns");
        assert!(t.is_sorted());
        let weights = parquet_table(&dir.join("weights.parquet"));
        tables.push((spikes, weights));
    }
    assert_eq!(tables[0], tables[1], "same spikes and weights on 1 and 3 shards");
}

#[test]
fn large_tables_become_partitioned_datasets_with_the_same_rows() {
    // Three shards: rows arrive in time order only per shard, so some parts may get late rows.
    let (dir, _) = record("parquet_parts", 3, 16);
    to_parquet(&dir).unwrap();
    let whole = parquet_table(&dir.join("spikes.parquet"));
    assert!(whole.num_rows() > 60, "{} spikes", whole.num_rows());

    // In parts of ~20 rows: the single file gives way to a directory of sorted parts, in time order.
    let written = to_parquet_in_parts(&dir, 20).unwrap();
    assert!(!dir.join("spikes.parquet").exists(), "replaced by the dataset");
    let mut parts: Vec<PathBuf> = written
        .iter()
        .filter(|p| p.parent() == Some(dir.join("spikes").as_path()))
        .cloned()
        .collect();
    assert!(parts.len() >= 3, "{parts:?}");
    parts.sort();
    let mut tables = Vec::new();
    let mut previous_main_end = None;
    for part in &parts {
        let table = parquet_table(part);
        let t = u64s(&table, "t_ns");
        assert!(t.is_sorted(), "{} is sorted", part.display());
        // `part-00003.parquet` is a span's main file; `part-00003-1.parquet` holds its late rows.
        let main = part.file_name().unwrap().len() == "part-00000.parquet".len();
        if main {
            if let Some(end) = previous_main_end {
                assert!(t[0] >= end, "spans are in time order");
            }
            previous_main_end = t.last().copied();
        }
        tables.push(table);
    }
    let all = arrow::compute::concat_batches(&whole.schema(), &tables).unwrap();
    let mut rows: Vec<(u64, u64)> = u64s(&all, "t_ns").into_iter().zip(u64s(&all, "neuron")).collect();
    rows.sort_unstable();
    let expected: Vec<(u64, u64)> = u64s(&whole, "t_ns").into_iter().zip(u64s(&whole, "neuron")).collect();
    assert_eq!(rows, expected, "the parts hold exactly the table's rows");
    // Small tables stay single files; a new export replaces the dataset again.
    assert!(dir.join("neurons.parquet").exists());
    to_parquet(&dir).unwrap();
    assert!(dir.join("spikes.parquet").exists() && !dir.join("spikes").exists());
}

/// A node's part of a recording adds its rows to the coordinator's tables; one that breaks off, none.
#[test]
fn a_nodes_part_adds_to_a_recording() {
    let start = |dir: &Path, rt: &Runtime| Recorder::start_part(dir, rt, RecordOptions { batch_rows: 10 }).unwrap();
    let mut rt = Runtime::new(RuntimeConfig {
        seed: SEED,
        ..RuntimeConfig::default()
    });
    let net = build(
        &mut rt,
        &spikes_dna::parse(&source()).unwrap(),
        &BuildOptions::default(),
    );
    rt.spawn(PoissonInput {
        rate_hz: 400.0,
        targets: net.matching(|n| n.starts_with("input")),
        mv: 30.0,
        delay: SimDuration::from_millis(1),
        start: SimTime::ZERO,
        until: SimTime::MAX,
    });
    let (ours, theirs) = (out_dir("part-ours"), out_dir("part-theirs"));
    let recorder = start(&theirs, &rt);
    rt.run_until(SimTime::from_start(SimDuration::from_millis(150)));
    let half = recorder.marker().mark().unwrap().bytes();
    rt.run_until(SimTime::from_start(SimDuration::from_millis(300)));
    let there = recorder.finish().unwrap().rows.spikes;
    let recorder = start(&ours, &rt);
    rt.run_until(SimTime::from_start(SimDuration::from_millis(500)));
    let mut stopped = recorder.stop().unwrap();
    let read = |table: EventTable| std::fs::read(theirs.join(table.file())).unwrap();
    // A part that breaks off in its last table, or in its first; then the whole.
    for broken in [EventTable::Transitions, EventTable::Spikes] {
        let added = stopped.add_part(|table| {
            let bytes = read(table);
            let end = if table == broken { bytes.len() / 2 } else { bytes.len() };
            std::io::Cursor::new(bytes[..end].to_vec())
        });
        assert!(added.is_err());
    }
    stopped.add_part(|table| std::io::Cursor::new(read(table))).unwrap();
    // As far as it had got at some moment, it's a part, too.
    let first_half = |table: EventTable| {
        let (_, bytes) = half.into_iter().find(|half| half.0 == table).unwrap();
        read(table).into_iter().take(bytes as usize)
    };
    stopped
        .add_part(|table| std::io::Cursor::new(first_half(table).collect::<Vec<_>>()))
        .unwrap();
    let rows = stopped.finish().unwrap().rows;
    let times = |dir: &Path| u64s(&read_table(&dir.join(EventTable::Spikes.file())).unwrap(), "t_ns");
    let (all, first) = (times(&ours), times(&theirs));
    assert_eq!((all.len() as u64, first.len() as u64), (rows.spikes, there));
    let half = first.iter().filter(|t| **t < 150_000_000).count();
    let own = all.len() - first.len() - half;
    // (Enough for several batches of each.)
    assert!(own > 20 && there > 30, "{own} {there}");
    assert!(half > 10 && half < first.len());
    assert_eq!(all[own..], [&first[..], &first[..half]].concat());
    assert!(all[..own].iter().all(|t| *t >= 300_000_000));
    for table in EventTable::ALL {
        read_table(&ours.join(table.file())).unwrap();
    }
}

/// Whatever a recording had after some moment is cut off, and a run that goes on from there records it again.
#[test]
fn a_recording_goes_on_from_where_it_had_got() {
    let ms = |ms| SimTime::from_start(SimDuration::from_millis(ms));
    let (whole, _) = record("resume-whole", 1, 7);
    let (mut rt, net, description) = driven(1);
    let (dir, recorder) = start("resume", (&rt, &net, &description), 7);
    let marker = recorder.marker();
    let start = marker.mark().unwrap();
    rt.run_until(ms(700));
    let marks = marker.mark().unwrap();
    assert!(
        marks
            .bytes()
            .iter()
            .zip(start.bytes())
            .any(|(now, then)| now.1 > then.1)
    );
    rt.run_until(ms(900));
    let listed = recorder.listed();
    recorder.finish().unwrap();
    assert!(matches!(marker.mark(), Err(RecordError::Over)));

    // From 700 ms, from there once more, and from the start.
    for (from, marks, until) in [(700, marks, 1_300), (700, marks, 2_000), (0, start, 2_000)] {
        let (mut rt, ..) = driven(1);
        rt.run_until(ms(from));
        let options = RecordOptions { batch_rows: 7 };
        let recorder = Recorder::resume(&dir, &rt, options, &marks, listed).unwrap();
        rt.run_until(ms(until));
        let summary = recorder.finish().unwrap();
        assert_eq!((summary.neurons, summary.synapses), listed);
        let spikes = read_table(&dir.join("spikes.arrows")).unwrap();
        assert_eq!(spikes.num_rows() as u64, summary.rows.spikes);
        if until == 2_000 {
            for table in EventTable::ALL {
                let [there, here] = [&whole, &dir].map(|dir| read_table(&dir.join(table.file())).unwrap());
                assert_eq!(there, here, "{table:?} from {from} ms");
            }
        }
    }

    // It can't have been longer than it is.
    std::fs::write(dir.join("weights.arrows"), b"").unwrap();
    let resumed = Recorder::resume(&dir, &rt, RecordOptions::default(), &marks, listed);
    assert!(resumed.unwrap_err().to_string().contains("weights.arrows has 0 bytes"));
}

/// A large network's synapses are never all in memory as rows.
#[test]
fn synapses_are_listed_piece_by_piece() {
    let text = "(neurons=[(name=one, position=[1, 2, 3])],
        populations=[(name=a, count=50, random=(box=(corner=[0, 0, 0], size=[100, 100, 100])))],
        connections=[(from=a, to=[a, one], pattern=random, probability=0.3, weight=1, delay=2 ms)])";
    let description = spikes_dna::parse(text).unwrap();
    let mut rt = Runtime::new(RuntimeConfig {
        shards: 3,
        ..RuntimeConfig::default()
    });
    let net = build(&mut rt, &description, &BuildOptions::default());
    let all = synapse_rows(&rt, &net);
    assert!(all.len() > 500 && all.iter().all(|row| row.delay_ns.is_some()));
    assert_eq!(
        (all.len() as u64, synapse_count(&rt, &net)),
        (net.synapse_count, net.synapse_count)
    );

    let pieces: Vec<_> = in_pieces(51, 51 << 18).collect();
    assert_eq!(pieces.len(), 13, "of 4 neurons each: {pieces:?}");
    let delays = Delays::of(&rt, &net);
    let mut rows = Vec::new();
    for neurons in pieces {
        rows.extend(synapses_of(&rt, &net, &delays, neurons));
    }
    assert_eq!(rows, all);
    assert_eq!(
        in_pieces(10, 0).map(|r| (r.start, r.end)).collect::<Vec<_>>(),
        [(0, 10)]
    );
    assert_eq!(in_pieces(0, 0).count(), 0);
    assert_eq!(in_pieces(3, u64::MAX).count(), 3);
}
