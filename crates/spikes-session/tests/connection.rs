//! The transport-independent protocol connection, driven with JSON and binary messages as a client would.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use spikes_api::frame::decode;
use spikes_api::input::InputBatch;
use spikes_api::protocol::{ErrorCode, Notice, Outcome, Response, ServerMessage};
use spikes_session::{Connection, Engine, Outgoing};

fn ring() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/networks/ring.boo")).unwrap()
}

struct Client {
    connection: Connection,
    out: Receiver<Outgoing>,
    next_id: u32,
    frames: Vec<Vec<u8>>,
    notices: Vec<(u32, Notice)>,
}

impl Client {
    fn new(recordings: &Path) -> Self {
        Self::on(Arc::new(Engine::new()), recordings)
    }

    /// A client of an engine that others share.
    fn on(engine: Arc<Engine>, recordings: &Path) -> Self {
        let (connection, out) = Connection::new(engine, recordings);
        Self {
            connection,
            out,
            next_id: 1,
            frames: Vec::new(),
            notices: Vec::new(),
        }
    }

    /// Sends a request (as JSON text) and waits for its response, collecting frames and notices meanwhile.
    fn call(&mut self, request: Value) -> Outcome {
        let id = self.next_id;
        self.next_id += 1;
        self.connection
            .handle_text(&json!({ "id": id, "request": request }).to_string());
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match self
                .out
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("a response")
            {
                Outgoing::Message(ServerMessage::Response { id: got, result }) if got == id => return result,
                other => self.keep(other),
            }
        }
    }

    fn ok(&mut self, request: Value) -> Response {
        match self.call(request.clone()) {
            Outcome::Ok(r) => r,
            Outcome::Error(e) => panic!("{request} failed: {e:?}"),
        }
    }

    fn keep(&mut self, o: Outgoing) {
        match o {
            Outgoing::Frame(f) => self.frames.push(f),
            Outgoing::Message(ServerMessage::Notice { session, notice }) => self.notices.push((session, notice)),
            Outgoing::Message(other) => panic!("unexpected {other:?}"),
        }
    }

    fn drain(&mut self, for_ms: u64) {
        let until = Instant::now() + Duration::from_millis(for_ms);
        while let Ok(o) = self.out.recv_timeout(until.saturating_duration_since(Instant::now())) {
            self.keep(o);
        }
    }
}

#[test]
fn the_app_gets_the_networks_shape() {
    let mut c = Client::new(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("shape-recordings"));
    let mut network = |description: &str| {
        let Response::Session { session } =
            c.ok(json!({"type": "createSession", "name": "tube", "description": description}))
        else {
            panic!()
        };
        c.ok(json!({"type": "build", "session": session.id}));
        let Response::Network { network } = c.ok(json!({"type": "getNetwork", "session": session.id})) else {
            panic!()
        };
        network
    };
    let tube = "(shape=(tube=(points=[[0, 0, 0], [50, 20, 0], [100, 0, 0]], radius=[5, 10, 20])), neurons=[(name=a, position=[0, 0, 0])])";
    let Some(spikes_api::protocol::Shape::Tube { points, radii }) = network(tube).shape.map(|shape| *shape) else {
        panic!()
    };
    assert_eq!(points.len(), radii.len());
    assert_eq!((points[0], radii[0]), ([0.0; 3], 5.0));
    assert!(
        points
            .iter()
            .zip(&radii)
            .any(|(p, r)| *p == [50.0, 20.0, 0.0] && *r == 10.0)
    );
    assert_eq!((points.last(), radii.last()), (Some(&[100.0, 0.0, 0.0]), Some(&20.0)));
    assert_eq!(network("(neurons=[(name=a, position=[0, 0, 0])])").shape, None);
}

#[test]
fn the_app_gets_the_networks_body() {
    use spikes_api::protocol::BodySide::{Back, Belly};
    let mut c = Client::new(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("body-recordings"));
    let description = "(body=(follow_time=40 ms), neuron_types=[(name=up, muscle=(side=back))], \
         neurons=[(name=a, type=up, position=[0, 0, 0]), (name=b, muscle=(side=belly, strength=2), touch=(behind=5 µm, rate=50 Hz), position=[0, 0, 0])], \
         populations=[(name=p, type=up, count=3, line=(from=[0, 0, 0], to=[9, 0, 0]))])";
    let Response::Session { session } =
        c.ok(json!({"type": "createSession", "name": "body", "description": description}))
    else {
        panic!()
    };
    c.ok(json!({"type": "build", "session": session.id}));
    let Response::Network { network } = c.ok(json!({"type": "getNetwork", "session": session.id})) else {
        panic!()
    };
    let body = network.body.unwrap();
    assert_eq!(
        (body.pull_ms, body.follow_ms, body.full_difference_hz, body.most_bend),
        (150.0, 40.0, 25.0, 11.0)
    );
    let touch: Vec<_> = (body.touch.iter())
        .map(|t| (t.ahead_um, t.behind_um, t.rate_hz, t.input_mv, t.members.clone()))
        .collect();
    assert_eq!(touch, [(0.0, 5.0, 50.0, 12.0, vec![(1, 2)])]);
    let muscles: Vec<_> = body
        .muscles
        .into_iter()
        .map(|m| (m.side, m.strength, m.members))
        .collect();
    assert_eq!(muscles, [(Back, 1.0, vec![(0, 1), (2, 5)]), (Belly, 2.0, vec![(1, 2)])]);
}

#[test]
fn the_app_gets_the_ways_and_delays_of_connections() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ways-recordings");
    let _ = std::fs::remove_dir_all(&dir);
    let mut c = Client::new(&dir);
    // Around the bottom of a U from `a` to `b`; straight to `near`.
    let description = "(shape=(tube=(points=[[0, 100, 0], [0, 0, 0], [50, -50, 0], [100, 0, 0], [100, 100, 0]], radius=10)), \
         neuron_types=[(name=n, conduction_speed=0.1 m/s)], \
         neurons=[(name=a, type=n, position=[0, 100, 0]), (name=b, type=n, position=[100, 100, 0]), \
         (name=near, type=n, position=[0, 60, 0])], \
         connections=[(from=a, to=b, weight=1), (from=a, to=near, weight=1, delay=2 ms)])";
    let Response::Session { session } =
        c.ok(json!({"type": "createSession", "name": "ways", "description": description}))
    else {
        panic!()
    };
    let s = session.id;
    c.ok(json!({"type": "build", "session": s, "settings": {"shards": 2}}));
    // Every connection as (from, to): its length and corners; checked against its delay.
    let ways = |c: &mut Client, s: u32| {
        let Response::Network { network } = c.ok(json!({"type": "getNetwork", "session": s})) else {
            panic!()
        };
        let mut ways = Vec::new();
        for syn in &network.synapses {
            let at = |i: u32| network.neurons[i as usize].position;
            let corners = syn.corners.clone().unwrap_or_default();
            let path = [vec![at(syn.pre)], corners.clone(), vec![at(syn.post)]].concat();
            let length: f64 = (path.windows(2))
                .map(|w| (0..3).map(|d| (w[0][d] - w[1][d]).powi(2)).sum::<f64>().sqrt())
                .sum();
            let synaptic = if (syn.pre, syn.post) == (0, 2) { 2.0 } else { 0.5 };
            // (0.1 m/s: 10 µs for each µm.)
            let delay = syn.delay_ms.expect("a delay");
            assert!(
                (delay - synaptic - length * 0.01).abs() < 1e-3,
                "{delay} ms for {length} µm"
            );
            ways.push(((syn.pre, syn.post), length.round(), corners.len()));
        }
        ways.sort_by_key(|w| w.0);
        ways
    };
    let built = ways(&mut c, s);
    assert_eq!(built.len(), 2);
    assert!(built[0].1 > 250.0 && built[0].2 > 1, "{built:?}");
    assert_eq!(built[1], ((0, 2), 40.0, 0));
    // One that is made later, the other way: as long.
    c.ok(json!({"type": "connect", "session": s, "pre": 1, "post": 0, "weight": 1.0}));
    let more = ways(&mut c, s);
    assert_eq!((more.len(), more[2]), (3, ((1, 0), built[0].1, built[0].2)));
    // A recording has them, too.
    c.ok(json!({"type": "start", "session": s, "speed": null, "durationMs": 10.0, "record": true}));
    while !c.notices.iter().any(|(_, n)| matches!(n, Notice::RunEnded { .. })) {
        c.drain(50);
    }
    let Response::Recordings { recordings } = c.ok(json!({"type": "listRecordings"})) else {
        panic!()
    };
    let Response::Session { session } = c.ok(json!({"type": "openRecording", "id": recordings[0].id})) else {
        panic!()
    };
    c.ok(json!({"type": "build", "session": session.id}));
    assert_eq!(ways(&mut c, session.id), more);
}

#[test]
fn a_session_through_the_protocol() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("connection-recordings");
    let _ = std::fs::remove_dir_all(&dir);
    let mut c = Client::new(&dir);

    let Response::Session { session } = c.ok(json!({"type": "createSession", "name": "ring", "description": ring()}))
    else {
        panic!()
    };
    let s = session.id;
    c.ok(json!({"type": "build", "session": s, "settings": {"shards": 2}}));
    let Response::Network { network } = c.ok(json!({"type": "getNetwork", "session": s})) else {
        panic!()
    };
    assert_eq!(network.neurons.len(), 25);
    let Response::Viewer { viewer } = c.ok(json!({
        "type": "attach", "session": s,
        "view": {"spikes": {"type": "all"}, "weights": {"type": "nothing"}}
    })) else {
        panic!()
    };

    let group1: Vec<u32> = network
        .neurons
        .iter()
        .filter(|n| n.name.starts_with("hidden-10"))
        .map(|n| n.index)
        .collect();
    c.ok(json!({"type": "stimulate", "session": s, "neurons": group1, "mv": 10.0}));
    c.ok(json!({"type": "start", "session": s, "speed": null, "durationMs": 200.0, "record": true}));
    c.drain(400);

    let spikes: usize = c
        .frames
        .iter()
        .map(|f| decode(f).unwrap())
        .inspect(|f| assert_eq!(u32::from(f.header.viewer), viewer))
        .map(|f| f.spikes.len())
        .sum();
    assert_eq!(spikes, 25);
    let recording = c.notices.iter().find_map(|(_, n)| match n {
        Notice::RunEnded { sim_ms, recording } => {
            assert_eq!(*sim_ms, 200.0);
            recording.clone()
        }
        _ => None,
    });
    let recording = recording.expect("a recording id");
    let Response::Recordings { recordings } = c.ok(json!({"type": "listRecordings"})) else {
        panic!()
    };
    assert!(
        recordings
            .iter()
            .any(|r| r.id == recording && r.files.iter().any(|f| f.name == "spikes.arrows"))
    );
    // A partitioned table's parts are listed with their folder.
    spikes_record::to_parquet_in_parts(dir.join(&recording), 5).unwrap();
    let Response::Recordings { recordings } = c.ok(json!({"type": "listRecordings"})) else {
        panic!()
    };
    let files = &recordings.iter().find(|r| r.id == recording).unwrap().files;
    assert!(files.iter().any(|f| f.name.starts_with("spikes/part-")), "{files:?}");

    let Response::Neuron { neuron } = c.ok(json!({"type": "queryNeuron", "session": s, "neuron": 0})) else {
        panic!()
    };
    assert_eq!(neuron.spikes, 1);
    let Response::Sessions { sessions } = c.ok(json!({"type": "listSessions"})) else {
        panic!()
    };
    assert_eq!(sessions[0].sim_ms, 200.0);

    // Errors carry codes (and spans for parse errors).
    let Outcome::Error(e) =
        c.call(json!({"type": "createSession", "name": "bad", "description": "(neurons=[(name=a, threshold=1 parsec, position=[0, 0, 0])])"}))
    else {
        panic!()
    };
    assert_eq!(serde_json::to_value(e.code).unwrap(), "parse");
    assert!(!e.spans.is_empty());
    let Outcome::Error(e) = c.call(json!({"type": "pause", "session": s})) else {
        panic!()
    };
    assert_eq!(serde_json::to_value(e.code).unwrap(), "invalidState");
    let Outcome::Error(e) = c.call(json!({"type": "queryNeuron", "session": 99, "neuron": 0})) else {
        panic!()
    };
    assert_eq!(serde_json::to_value(e.code).unwrap(), "notFound");
    c.connection.handle_text("{not json");
    match c.out.recv_timeout(Duration::from_secs(1)).unwrap() {
        Outgoing::Message(ServerMessage::Response {
            id: 0,
            result: Outcome::Error(_),
        }) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_time_step_through_the_protocol() {
    let mut client = Client::new(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let cell = |noise: &str| {
        format!(
            "(time_step=0.2 ms, neurons=[(name=a, membrane_noise={noise} mV, refractory_period=3 ms, position=[0, 0, 0])])"
        )
    };
    let mut built = |text: &str, settings: Value| {
        let created = client.ok(json!({"type": "createSession", "name": "steps", "description": text}));
        let Response::Session { session } = created else {
            panic!("{created:?}")
        };
        match client.call(json!({"type": "build", "session": session.id, "settings": settings})) {
            Outcome::Ok(_) => {}
            Outcome::Error(e) => return Err(e.message),
        }
        let got = client.ok(json!({"type": "getNetwork", "session": session.id}));
        let Response::Network { network } = got else {
            panic!("{got:?}")
        };
        Ok((network.time_step_ms, network.not_in_steps))
    };
    // As the network says, or as the build does.
    assert_eq!(built(&cell("0"), json!({})), Ok((Some(0.2), None)));
    assert_eq!(built(&cell("0"), json!({"timeStepMs": 0.1})), Ok((Some(0.1), None)));
    assert_eq!(built(&cell("0"), json!({"timeStepMs": 0})), Ok((None, None)));
    let why = "'a' has membrane noise".to_string();
    assert_eq!(built(&cell("0.1"), json!({"timeStepMs": 0.1})), Ok((None, Some(why))));
    let error = built(&cell("0"), json!({"timeStepMs": 5})).unwrap_err();
    assert!(error.contains("a time step must be from 0.02 ms to 1 ms"), "{error}");
    let error = built(&cell("0"), json!({"timeStepMs": -1})).unwrap_err();
    assert!(error.contains("timeStepMs must be ≥ 0"), "{error}");
}

#[test]
fn sensors_send_binary_batches() {
    let mut c = Client::new(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let Response::Session { session } = c.ok(json!({"type": "createSession", "name": "ring", "description": ring()}))
    else {
        panic!()
    };
    let s = session.id;
    c.ok(json!({"type": "build", "session": s}));
    c.ok(json!({"type": "attach", "session": s, "view": {"spikes": {"type": "all"}, "weights": {"type": "nothing"}}}));
    let Response::Sensor { sensor } = c.ok(json!({
        "type": "connectSensor", "session": s,
        "sensor": {"name": "probe", "targets": [[0], [1]], "encoding": {"type": "current", "gainMv": 20.0}}
    })) else {
        panic!()
    };
    c.ok(json!({"type": "start", "session": s, "speed": 1.0}));
    // One sample on each channel, strong enough to fire neurons 0 and 1.
    let batch = InputBatch::Samples {
        sensor,
        seq: 0,
        t0_ns: 0,
        dt_ns: 1_000_000,
        channels: 2,
        values: vec![1.0, 1.0],
    };
    c.connection.handle_binary(&batch.encode()).unwrap();
    assert!(
        c.connection
            .handle_binary(
                &InputBatch::Samples {
                    sensor: 9,
                    seq: 1,
                    t0_ns: 0,
                    dt_ns: 1_000_000,
                    channels: 2,
                    values: vec![1.0, 1.0],
                }
                .encode()
            )
            .is_err()
    );
    c.drain(200);
    c.ok(json!({"type": "stop", "session": s}));
    let fired: std::collections::BTreeSet<u32> = c
        .frames
        .iter()
        .flat_map(|f| decode(f).unwrap().spikes.into_iter().map(|(n, _)| n))
        .collect();
    assert!(fired.contains(&0) && fired.contains(&1), "{fired:?}");
    assert!(c.notices.iter().any(|(_, n)| matches!(n, Notice::StateChanged { .. })));
}

#[test]
fn a_connection_claims_a_sensor_another_declared_and_the_list_counts_its_batches() {
    let engine = Arc::new(Engine::new());
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let mut ui = Client::on(Arc::clone(&engine), dir);
    let mut program = Client::on(engine, dir);
    let Response::Session { session } = ui.ok(json!({"type": "createSession", "name": "ring", "description": ring()}))
    else {
        panic!()
    };
    let s = session.id;
    ui.ok(json!({"type": "build", "session": s}));
    ui.ok(json!({
        "type": "connectSensor", "session": s,
        "sensor": {"name": "probe", "targets": [[0], [1]], "encoding": {"type": "current", "gainMv": 1.0}}
    }));
    // Nothing of that name on another session, or by another name.
    assert!(matches!(
        program.call(json!({"type": "claimSensor", "session": s, "name": "other"})),
        Outcome::Error(_)
    ));
    let Response::Sensor { sensor } = program.ok(json!({"type": "claimSensor", "session": s, "name": "probe"})) else {
        panic!()
    };
    let batch = |seq: u32, t0_ns: u64| {
        InputBatch::Samples {
            sensor,
            seq,
            t0_ns,
            dt_ns: 1_000_000,
            channels: 2,
            values: vec![0.1; 6],
        }
        .encode()
    };
    // Not running: dropped, but counted.
    program.connection.handle_binary(&batch(0, 0)).unwrap();
    ui.ok(json!({"type": "start", "session": s, "speed": 1.0}));
    program.connection.handle_binary(&batch(1, 3_000_000)).unwrap();
    ui.ok(json!({"type": "pause", "session": s}));
    program.connection.handle_binary(&batch(2, 6_000_000)).unwrap();
    let Response::Sensors { sensors } = ui.ok(json!({"type": "listSensors", "session": s})) else {
        panic!()
    };
    assert_eq!(sensors.len(), 1, "one sensor, two handles");
    let info = &sensors[0];
    assert_eq!((info.name.as_str(), info.batches, info.samples), ("probe", 3, 9));
    assert_eq!(
        (info.late_batches, info.dropped),
        (0, 6),
        "the first and last batches were dropped"
    );
    assert_eq!(info.inputs, 6, "the batch while running became inputs");
    ui.ok(json!({"type": "stop", "session": s}));
}

#[test]
fn a_run_saved_through_the_protocol_opens_as_a_new_session() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("connection-saves");
    let _ = std::fs::remove_dir_all(&dir);
    let mut c = Client::new(&dir);
    let Response::Session { session } = c.ok(json!({"type": "createSession", "name": "ring", "description": ring()}))
    else {
        panic!()
    };
    let s = session.id;
    // Not built yet: nothing to save.
    let Outcome::Error(e) = c.call(json!({"type": "saveRun", "session": s, "name": "early"})) else {
        panic!()
    };
    assert_eq!(serde_json::to_value(e.code).unwrap(), "invalidState");

    c.ok(json!({"type": "build", "session": s, "settings": {"shards": 1}}));
    c.ok(json!({"type": "stimulate", "session": s, "neurons": [0, 1, 2], "mv": 10.0}));
    c.ok(json!({"type": "start", "session": s, "speed": null, "durationMs": 120.0}));
    c.drain(300);
    let Response::Saved { save } = c.ok(json!({"type": "saveRun", "session": s, "name": "ring at 120 ms"})) else {
        panic!()
    };
    assert_eq!(save.name, "ring_at_120_ms");
    assert_eq!(save.at_ms, 120.0);
    assert!(save.bytes > 0.0);
    let Response::Saves { saves } = c.ok(json!({"type": "listSaves"})) else {
        panic!()
    };
    assert_eq!(saves, std::slice::from_ref(&save));
    // Saved runs aren't recordings.
    let Response::Recordings { recordings } = c.ok(json!({"type": "listRecordings"})) else {
        panic!()
    };
    assert!(recordings.is_empty(), "{recordings:?}");

    let Response::Session { session: opened } = c.ok(json!({"type": "openSave", "id": save.id, "shards": 2})) else {
        panic!()
    };
    assert_ne!(opened.id, s);
    assert_eq!(opened.sim_ms, 120.0);
    let Response::Network { network } = c.ok(json!({"type": "getNetwork", "session": opened.id})) else {
        panic!()
    };
    assert_eq!(network.neurons.len(), 25);
    let Outcome::Error(e) = c.call(json!({"type": "openSave", "id": "nope.spksave"})) else {
        panic!()
    };
    assert_eq!(serde_json::to_value(e.code).unwrap(), "notFound");
}

#[test]
fn inputs_carry_their_data_files_as_base64() {
    let mut c = Client::new(&Path::new(env!("CARGO_TARGET_TMPDIR")).join("connection-data"));
    let Response::Session { session } = c.ok(json!({"type": "createSession", "name": "ring", "description": ring()}))
    else {
        panic!()
    };
    let s = session.id;
    c.ok(json!({"type": "build", "session": s, "settings": {"shards": 1}}));
    let source = json!({"name": "odour", "input": {
        "type": "signal", "channels": [[0], [1]], "formula": "data(\"d\", t, c)", "sampleMs": 1.0,
        "encoding": {"type": "current", "gainMv": 1.0}, "durationMs": null
    }});
    // "t,a,b\n0,1,2\n10,3,4\n"
    let file = json!({"name": "d", "base64": "dCxhLGIKMCwxLDIKMTAsMyw0Cg=="});
    let Outcome::Error(e) = c.call(json!({"type": "setInputs", "session": s, "sources": [source]})) else {
        panic!("the data file is missing")
    };
    assert!(
        e.message.contains("input 'odour': no data file named 'd'"),
        "{}",
        e.message
    );
    let bad = json!({"name": "d", "base64": "t$"});
    let Outcome::Error(e) = c.call(json!({"type": "setInputs", "session": s, "sources": [source], "data": [bad]}))
    else {
        panic!()
    };
    assert!(e.message.contains("data file 'd'"), "{}", e.message);
    c.ok(json!({"type": "setInputs", "session": s, "sources": [source], "data": [file]}));
}

#[test]
fn node_agents_can_be_checked_before_building_on_them() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || spikes_session::cluster::serve_node(listener, std::env::temp_dir()));
    let mut client = Client::new(Path::new(env!("CARGO_TARGET_TMPDIR")));
    let request = json!({ "type": "checkNodes", "nodes": [format!("helper={agent}"), "nowhere"] });
    let Outcome::Ok(Response::NodeChecks { checks, cores }) = client.call(request) else {
        panic!("checked");
    };
    let [there, nowhere] = &checks[..] else {
        panic!("{checks:?}")
    };
    assert!(there.error.is_none() && there.round_trip_ms.unwrap() > 0.0, "{there:?}");
    assert!(there.slowest_ms >= there.round_trip_ms, "{there:?}");
    assert!(
        (5..=200).contains(&there.times_ms.len()) && nowhere.times_ms.is_empty(),
        "{checks:?}"
    );
    let slowest = there.times_ms.iter().copied().fold(0.0, f64::max);
    assert_eq!(there.slowest_ms, Some(slowest));
    // The same machine as the engine's.
    assert!(cores >= 1 && there.cores == Some(cores), "{there:?}, {cores}");
    assert_eq!(nowhere.cores, None);
    assert!(nowhere.error.as_ref().unwrap().contains("nowhere"), "{nowhere:?}");
    assert_eq!((nowhere.round_trip_ms, nowhere.slowest_ms), (None, None));
    let many = json!({ "type": "checkNodes", "nodes": vec!["nowhere"; 65] });
    assert!(matches!(client.call(many), Outcome::Error(_)));
}

#[test]
fn moments_through_the_protocol() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("connection-moments");
    let _ = std::fs::remove_dir_all(&dir);
    let mut c = Client::new(&dir);
    let Response::Session { session } = c.ok(json!({"type": "createSession", "name": "ring", "description": ring()}))
    else {
        panic!()
    };
    let s = session.id;
    let trigger = |of: Value| {
        json!({"type": "setTrigger", "session": s,
               "trigger": {"aboveHz": 5.0, "of": of, "beforeMs": 100.0, "afterMs": 200.0}})
    };
    c.ok(json!({"type": "build", "session": s, "settings": {}}));
    let everyone: Vec<u32> = (0..25).collect();
    // (One spike each within 100 ms is 10 Hz.)
    c.ok(json!({"type": "addInput", "session": s,
                "input": {"type": "pulses", "targets": everyone, "atMs": [450.0], "mv": 25.0}}));
    let refused = c.call(trigger(json!({"type": "population", "name": "nobody"})));
    assert!(matches!(refused, Outcome::Error(_)), "{refused:?}");
    c.ok(trigger(json!({"type": "network"})));
    c.ok(json!({"type": "start", "session": s, "speed": null, "durationMs": 1000.0, "record": false}));
    let mut waits = 0;
    while !c.notices.iter().any(|(_, n)| matches!(n, Notice::RunEnded { .. })) {
        assert!(waits < 100, "{:?}", c.notices);
        waits += 1;
        c.drain(100);
    }
    let of_moments = c.notices.iter().filter_map(|(_, n)| match n {
        Notice::MomentDue { at_ms, until_ms } => Some((*at_ms, *until_ms, 0)),
        Notice::MomentSaved {
            at_ms,
            moment,
            last: false,
        } => Some((*at_ms, moment.until_ms, moment.spikes)),
        _ => None,
    });
    let of_moments: Vec<_> = of_moments.collect();
    let [(400.0, 600.0, 0), (400.0, 600.0, made)] = of_moments[..] else {
        panic!("{of_moments:?}")
    };
    assert!(made >= 25, "{made}");

    // The same, asked for: one by one, and as a recording.
    let of = |ty: &str, more: Value| {
        let mut request = json!({"type": ty, "session": s, "fromMs": 300.0, "toMs": 600.0});
        request
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        request
    };
    let Response::Spikes { spikes } = c.ok(of("getSpikes", json!({"most": 1000}))) else {
        panic!()
    };
    assert_eq!((spikes.from_ms, spikes.until_ms, spikes.count), (300.0, 600.0, made));
    let lengths = [spikes.neurons.len(), spikes.places.len(), spikes.times_ms.len()];
    assert_eq!(lengths, [made as usize; 3]);
    assert!(spikes.times_ms.is_sorted());
    let Response::Spikes { spikes } = c.ok(of("getSpikes", json!({"most": 3}))) else {
        panic!()
    };
    assert_eq!((spikes.count, spikes.neurons.len()), (made, 0));
    let Response::Moment { moment } = c.ok(of("saveMoment", json!({}))) else {
        panic!()
    };
    assert_eq!((moment.from_ms, moment.until_ms, moment.spikes), (300.0, 600.0, made));

    let Response::Recordings { recordings } = c.ok(json!({"type": "listRecordings"})) else {
        panic!()
    };
    assert_eq!(recordings.len(), 2);
    assert!(recordings.iter().any(|r| r.id == moment.recording));
    let opened = c.ok(json!({"type": "openRecording", "id": moment.recording}));
    let Response::Session { session } = opened else {
        panic!("{opened:?}")
    };
    assert_eq!(
        (session.replay_start_ms, session.replay_end_ms),
        (Some(300.0), Some(600.0))
    );
    let backwards = json!({"type": "saveMoment", "session": s, "fromMs": 600.0, "toMs": 300.0});
    assert!(matches!(c.call(backwards), Outcome::Error(_)));
}

#[test]
fn a_big_network_lists_its_populations_and_some_of_its_neurons() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("connection-big");
    let mut c = Client::new(&dir);
    let text = |many: u32| {
        format!(
            r#"(
                neuron_types=[(name=cell, threshold=10 mV), (name=other, extends=cell, inhibitory=true)],
                neurons=[(name=alone, type=cell, position=[5, 0, 0])],
                populations=[
                    (name=few, type=other, count=150, random=(box=(corner=[0, 0, 0], size=[800, 800, 200]))),
                    (name=many, type=cell, count={many}, random=(box=(corner=[0, 0, 0], size=[800, 800, 200]))),
                ],
            )"#
        )
    };
    let mut networks = Vec::new();
    for many in [2_000, 80_000] {
        let created = c.ok(json!({"type": "createSession", "name": "big", "description": text(many)}));
        let Response::Session { session } = created else {
            panic!()
        };
        c.ok(json!({"type": "build", "session": session.id, "settings": {}}));
        let Response::Network { network } = c.ok(json!({"type": "getNetwork", "session": session.id})) else {
            panic!()
        };
        assert_eq!(network.neuron_count, 1 + 150 + many);
        networks.push((session.id, network));
    }
    let (_, small) = &networks[0];
    assert_eq!((small.neurons.len(), small.populations.len()), (2_151, 0));

    assert_eq!(
        small.neurons_named("few-14"),
        [15, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150]
    );

    let (session, big) = &networks[1];
    let [few, many] = &big.populations[..] else { panic!() };
    assert_eq!(
        (few.name.as_str(), few.first, few.count, few.inhibitory),
        ("few", 1, 150, true)
    );
    assert_eq!(
        (many.name.as_str(), many.first, many.count, many.inhibitory),
        ("many", 151, 80_000, false)
    );
    assert_eq!((&few.names, &many.names), (&None, &None));
    // The one in no population, all of the small one, and a part of the big one, from all over it.
    let shown: Vec<u32> = big.neurons.iter().map(|n| n.index).collect();
    assert!(shown.is_sorted_by(|a, b| a < b));
    assert_eq!(shown[..151], (0..151).collect::<Vec<_>>());
    assert!((49_000..51_000).contains(&shown.len()), "{}", shown.len());
    assert!(shown[151..].windows(2).all(|w| w[1] - w[0] <= 4));
    assert!(shown[shown.len() - 1] > 80_100);

    // By name, those that aren't listed, too.
    assert_eq!(big.neurons_named("few-14"), small.neurons_named("few-14"));
    assert_eq!(
        big.neurons_named("many-7999"),
        std::iter::once(8_150).chain(80_141..=80_150).collect::<Vec<_>>()
    );
    assert_eq!(big.neurons_named("alone"), [0]);
    assert_eq!(big.neurons_named("").len(), 80_151);

    // Any others when asked for, in that order: like those of the small one but for the index.
    let asked = [80_150, 7, 152];
    let Response::Neurons { neurons } = c.ok(json!({"type": "getNeurons", "session": session, "neurons": asked}))
    else {
        panic!()
    };
    assert_eq!(neurons.iter().map(|n| n.index).collect::<Vec<_>>(), asked);
    assert_eq!(
        neurons.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(),
        ["many-79999", "few-6", "many-1"]
    );
    assert_eq!(neurons[1], big.neurons[7]);
    let refused = c.call(json!({"type": "getNeurons", "session": session, "neurons": [80_151]}));
    assert!(matches!(refused, Outcome::Error(e) if e.code == ErrorCode::NotFound));

    // Where they run, for the same ones.
    let Response::Deployment { deployment } = c.ok(json!({"type": "getDeployment", "session": session})) else {
        panic!()
    };
    assert_eq!(deployment.neuron_nodes.len(), shown.len());
    assert_eq!(deployment.nodes[0].shard_neurons.iter().sum::<u64>(), 80_151);
}
