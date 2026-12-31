//! One client's connection to the engine, independent of transport (app plan 01 §4).
//!
//! The WebSocket server and the Tauri app both wrap a [`Connection`]: they hand it JSON requests and binary sensor
//! batches, and send on whatever comes out of its outgoing stream: responses, session notices, and the frames of
//! the viewers this client attached. Dropping the connection detaches its viewers and disconnects its sensors.
//!
//! Requests run in order, on the caller's thread; some block briefly (stopping a run waits for it to end).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use spikes_api::input::InputBatch;
use spikes_api::protocol::{
    self as api, ApiError, ClientMessage, ErrorCode, Notice, Outcome, Request, Response, ServerMessage, SourceError,
};
use spikes_dna::NeuronRuns;
use tempo_runtime::{SimDuration, SimTime};

use crate::cluster::NodeSplit;
use crate::going_on::GoOn;
use crate::inputs::InputSpec;
use crate::moments::{SavedMoment, Trigger, TriggerOf};
use crate::network::NEURON_LIST_LIMIT;
use crate::overview::OverviewQuery;
use crate::saves::{AutoSave, SaveFile, saved_runs};
use crate::sensors::{Encoding, OnPause, SampleBatch, Sensor, SensorSpec, SpikeBatch};
use crate::session::{BuildSettings, InputSource, RunSettings, Session, SessionNotice, Speed, State};
use crate::viewer::{Selection, ViewSettings, Viewer};
use crate::{Engine, SessionError, SessionId};

/// Something to send to the client.
#[derive(Clone, Debug, PartialEq)]
pub enum Outgoing {
    /// A JSON message (a response or a notice).
    Message(ServerMessage),
    /// A binary frame.
    Frame(Vec<u8>),
}

/// How long background forwarders wait before checking whether the connection is gone.
const POLL: Duration = Duration::from_millis(100);

/// The most spikes listed one by one at once.
const MOST_SPIKES: u32 = 100_000;

struct Forwarder {
    stop: Arc<AtomicBool>,
}

impl Drop for Forwarder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// One client's view of an engine.
pub struct Connection {
    engine: Arc<Engine>,
    recordings: PathBuf,
    out: Sender<Outgoing>,
    /// (session, viewer) → the thread forwarding its frames (it owns the viewer), and the viewer's id for updates.
    viewers: BTreeMap<(u32, u32), (Forwarder, u64)>,
    /// Connection-wide sensor id → sensor.
    sensors: BTreeMap<u32, Sensor>,
    next_sensor: u32,
    /// Sessions whose notices this connection forwards.
    watched: BTreeMap<u32, Forwarder>,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection")
            .field("viewers", &self.viewers.len())
            .field("sensors", &self.sensors.len())
            .finish_non_exhaustive()
    }
}

impl Connection {
    /// A connection to `engine`; recorded runs go under `recordings`. Returns the stream of things to send.
    pub fn new(engine: Arc<Engine>, recordings: impl Into<PathBuf>) -> (Self, Receiver<Outgoing>) {
        let (out, rx) = channel();
        (
            Self {
                engine,
                recordings: recordings.into(),
                out,
                viewers: BTreeMap::new(),
                sensors: BTreeMap::new(),
                next_sensor: 0,
                watched: BTreeMap::new(),
            },
            rx,
        )
    }

    /// Handles a JSON text message; the response also goes to the outgoing stream. A message that isn't valid
    /// JSON for a [`ClientMessage`] gets an error response with id 0.
    pub fn handle_text(&mut self, text: &str) {
        let message = match serde_json::from_str::<ClientMessage>(text) {
            Ok(message) => message,
            Err(e) => {
                let _ = self.out.send(Outgoing::Message(ServerMessage::Response {
                    id: 0,
                    result: Outcome::Error(error(ErrorCode::Invalid, format!("not a valid request: {e}"))),
                }));
                return;
            }
        };
        let response = self.handle(message);
        let _ = self.out.send(Outgoing::Message(response));
    }

    /// Handles a binary message: a sensor input batch.
    pub fn handle_binary(&mut self, bytes: &[u8]) -> Result<(), ApiError> {
        let batch = InputBatch::decode(bytes).map_err(|e| error(ErrorCode::Invalid, e.to_string()))?;
        let sensor = self
            .sensors
            .get(&batch.sensor())
            .ok_or_else(|| error(ErrorCode::NotFound, format!("sensor {}", batch.sensor())))?;
        match batch {
            InputBatch::Samples {
                t0_ns, dt_ns, values, ..
            } => sensor.send_samples(&SampleBatch {
                t0_ns,
                dt_ns: u64::from(dt_ns),
                values,
            }),
            InputBatch::Events { t0_ns, events, .. } => sensor.send_spikes(&SpikeBatch {
                t0_ns,
                events: events.into_iter().map(|(c, o)| (c, u64::from(o))).collect(),
            }),
        }
        .map_err(api_error)
    }

    /// Handles a request and returns the response.
    pub fn handle(&mut self, message: ClientMessage) -> ServerMessage {
        let result = match self.dispatch(message.request) {
            Ok(response) => Outcome::Ok(response),
            Err(e) => Outcome::Error(e),
        };
        ServerMessage::Response { id: message.id, result }
    }

    fn session(&mut self, id: u32) -> Result<Session, ApiError> {
        let session = self.engine.session(SessionId(id)).map_err(api_error)?;
        self.watch(&session);
        Ok(session)
    }

    /// Forwards a session's notices to this client (once per session).
    fn watch(&mut self, session: &Session) {
        let id = session.id().0;
        if self.watched.contains_key(&id) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let notices = session.notices();
        let out = self.out.clone();
        let stopping = Arc::clone(&stop);
        let spawned = std::thread::Builder::new()
            .name(format!("notices-{id}"))
            .spawn(move || {
                while !stopping.load(Ordering::Relaxed) {
                    match notices.recv_timeout(POLL) {
                        Ok(notice) => {
                            let message = ServerMessage::Notice {
                                session: id,
                                notice: notice_dto(notice),
                            };
                            if out.send(Outgoing::Message(message)).is_err() {
                                return;
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
        if spawned.is_ok() {
            self.watched.insert(id, Forwarder { stop });
        }
    }

    fn dispatch(&mut self, request: Request) -> Result<Response, ApiError> {
        match request {
            Request::ListSessions => Ok(Response::Sessions {
                sessions: self.engine.sessions().iter().map(summary).collect(),
            }),
            Request::CreateSession { name, description } => {
                let session = self.engine.create(name, description).map_err(api_error)?;
                self.watch(&session);
                Ok(Response::Session {
                    session: summary(&session),
                })
            }
            Request::UpdateDescription { session, description } => {
                self.session(session)?
                    .update_description(description)
                    .map_err(api_error)?;
                Ok(Response::Done)
            }
            Request::CloseSession { session } => {
                self.viewers.retain(|(s, _), _| *s != session);
                self.watched.remove(&session);
                self.engine.close(SessionId(session)).map_err(api_error)?;
                Ok(Response::Done)
            }
            Request::Build { session, settings } => {
                let s = self.session(session)?;
                let defaults = BuildSettings::default();
                let min_delay = match settings.min_delay_ms {
                    Some(ms) if !(ms.is_finite() && ms >= 0.0) => {
                        return Err(error(ErrorCode::Invalid, format!("minDelayMs must be ≥ 0, not {ms}")));
                    }
                    Some(ms) => SimDuration::from_millis_f64(ms),
                    None => defaults.min_delay,
                };
                let time_step = match settings.time_step_ms {
                    Some(ms) if !(ms.is_finite() && ms >= 0.0) => {
                        return Err(error(ErrorCode::Invalid, format!("timeStepMs must be ≥ 0, not {ms}")));
                    }
                    step => step.map(SimDuration::from_millis_f64),
                };
                let node_delay = node_delay(settings.node_delay_ms)?;
                s.set_nodes(settings.nodes.clone().unwrap_or_default())
                    .map_err(api_error)?;
                s.set_split(node_split(settings.node_shards.clone(), settings.node_shares.clone()))
                    .map_err(api_error)?;
                s.set_node_delay(node_delay).map_err(api_error)?;
                s.build(BuildSettings {
                    seed: settings.seed.map_or(defaults.seed, u64::from),
                    shards: settings.shards.map_or(defaults.shards, |n| n as usize),
                    min_delay,
                    record_weights: settings.record_weights.unwrap_or(defaults.record_weights),
                    time_step,
                    ..defaults
                })
                .map_err(api_error)?;
                Ok(Response::Done)
            }
            Request::Reset { session } => {
                self.session(session)?.reset().map_err(api_error)?;
                Ok(Response::Done)
            }
            Request::GetDescription { session } => Ok(Response::Description {
                text: self.session(session)?.description_text(),
            }),
            Request::GetCluster { session } => {
                let s = self.session(session)?;
                let status = s
                    .cluster_status()
                    .ok_or_else(|| error(ErrorCode::Invalid, "the session isn't built on nodes"))?;
                let stats = &status.link;
                let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
                let links: Vec<api::ClusterLink> = status
                    .links
                    .iter()
                    .map(|(from, to, a)| api::ClusterLink {
                        from: *from,
                        to: *to,
                        events: a.events,
                        late: a.late,
                        max_late_ms: ms(a.max_late),
                        p99_late_ms: ms(a.p99_late),
                    })
                    .collect();
                let nodes = std::iter::once("coordinator".to_string())
                    .chain(status.nodes.clone())
                    .enumerate()
                    .map(|(i, address)| api::ClusterNode {
                        address,
                        events_sent: stats.sent.get(i).copied().unwrap_or(0),
                        bytes_sent: stats.bytes_sent.get(i).copied().unwrap_or(0),
                        run_ms: status.activity.get(i).map_or(0.0, |a| ms(a.run)),
                        shards_waited_ms: status
                            .activity
                            .get(i)
                            .map(|a| a.waited.iter().map(|&w| ms(w)).collect())
                            .unwrap_or_default(),
                        partition_events: status.activity.get(i).map(|a| a.events.clone()).unwrap_or_default(),
                        cores: status.activity.get(i).map_or(0, |a| a.cores as u32),
                        behind_ms: status.behind.get(i).copied().flatten().map(ms),
                        partitions: status.partitions.get(i).copied().unwrap_or(0),
                        pinned: status.pinned.get(i).copied().unwrap_or(0.0),
                    })
                    .collect();
                Ok(Response::Cluster {
                    cluster: api::Cluster {
                        nodes,
                        rounds: stats.rounds,
                        waited_ms: stats.waited.as_secs_f64() * 1e3,
                        received: stats.received,
                        late: links.iter().map(|l| l.late).sum(),
                        lockstep: status.lockstep,
                        flat_out: status.flat_out,
                        network_ms: ms(stats.network),
                        node_delay_ms: status.node_delay.as_millis_f64(),
                        links,
                        failure: stats.failure.clone(),
                    },
                })
            }
            Request::GetDeployment { session } => {
                let session = self.session(session)?;
                let d = session
                    .deployment()
                    .ok_or_else(|| error(ErrorCode::Invalid, "the network isn't built"))?;
                let homes = session.neuron_homes(&session.network().shown()).unwrap_or_default();
                Ok(Response::Deployment {
                    deployment: api::Deployment {
                        nodes: d
                            .nodes
                            .into_iter()
                            .map(|n| api::DeployedNode {
                                name: n.name,
                                address: n.address,
                                shard_neurons: n.shard_neurons,
                                synapses: n.synapses,
                            })
                            .collect(),
                        neuron_nodes: homes.iter().map(|h| h.node).collect(),
                        neuron_shards: homes.iter().map(|h| h.shard).collect(),
                        neuron_pins: homes.into_iter().map(|h| h.pin).collect(),
                        groups: d
                            .groups
                            .into_iter()
                            .map(|g| api::DeployedGroup {
                                name: g.name,
                                kind: match g.kind {
                                    crate::GroupKind::Population => "population",
                                    crate::GroupKind::Set => "set",
                                    crate::GroupKind::Neuron => "neuron",
                                }
                                .into(),
                                pinned: g.pinned,
                                per_node: g.per_node,
                            })
                            .collect(),
                        declared_nodes: d.declared_nodes,
                        warnings: d.warnings,
                    },
                })
            }
            Request::GetNetwork { session } => {
                let network = self.session(session)?.network();
                Ok(Response::Network {
                    network: Box::new(api_network(&network, &network.shown())),
                })
            }
            Request::GetNeurons { session, neurons } => {
                if neurons.len() > NEURON_LIST_LIMIT {
                    return Err(error(
                        ErrorCode::Invalid,
                        format!("at most {NEURON_LIST_LIMIT} neurons at once"),
                    ));
                }
                let network = self.session(session)?.network();
                let neurons = neurons
                    .into_iter()
                    .map(|i| {
                        api_neuron(&network, i).ok_or_else(|| error(ErrorCode::NotFound, format!("no neuron {i}")))
                    })
                    .collect::<Result<_, _>>()?;
                Ok(Response::Neurons { neurons })
            }
            Request::CheckNodes { nodes } => {
                if nodes.len() > 64 {
                    return Err(error(ErrorCode::Invalid, "at most 64 nodes"));
                }
                // All at once: one that doesn't answer takes a while.
                let results = std::thread::scope(|scope| {
                    let checks: Vec<_> = nodes
                        .iter()
                        .map(|node| scope.spawn(|| crate::cluster::check_node(node)))
                        .collect();
                    checks.into_iter().map(|c| c.join()).collect::<Vec<_>>()
                });
                let ms = |d: std::time::Duration| Some(d.as_secs_f64() * 1e3);
                let checks = results
                    .into_iter()
                    .map(|result| match result {
                        Ok(Ok(found)) => api::NodeCheck {
                            round_trip_ms: ms(found.average),
                            slowest_ms: ms(found.slowest),
                            times_ms: found.times.iter().map(|t| t.as_secs_f64() * 1e3).collect(),
                            cores: Some(found.cores),
                            error: None,
                        },
                        failed => api::NodeCheck {
                            round_trip_ms: None,
                            slowest_ms: None,
                            times_ms: Vec::new(),
                            cores: None,
                            error: Some(match failed {
                                Ok(Err(e)) => e.to_string(),
                                _ => "the check failed".into(),
                            }),
                        },
                    })
                    .collect();
                Ok(Response::NodeChecks {
                    checks,
                    cores: tempo_runtime::fast_cores() as u32,
                })
            }
            Request::PreviewNetwork { text } => {
                let p = crate::preview(&text).map_err(api_error)?;
                let shown = p.network.shown();
                let split = |v: &[(u32, u32)]| -> (Vec<u32>, Vec<u32>) { shown.iter().map(|&i| v[i as usize]).unzip() };
                let (incoming, incoming_inhibitory) = split(&p.incoming);
                let (outgoing, outgoing_inhibitory) = split(&p.outgoing);
                Ok(Response::Preview {
                    preview: Box::new(api::NetworkPreview {
                        network: api_network(&p.network, &shown),
                        incoming,
                        incoming_inhibitory,
                        outgoing,
                        outgoing_inhibitory,
                        pinned: shown.iter().map(|&i| p.pinned[i as usize].clone()).collect(),
                    }),
                })
            }
            Request::Start {
                session,
                speed,
                duration_ms,
                record,
                lockstep,
                auto_slowdown,
            } => {
                let s = self.session(session)?;
                if let Some(on) = auto_slowdown {
                    s.set_auto_slowdown(on);
                }
                if let Some(lockstep) = lockstep {
                    s.set_lockstep(lockstep);
                }
                let record = record.then(|| self.recording_dir(&s));
                s.start(RunSettings {
                    speed: speed_of(speed)?,
                    duration: duration_ms.map(duration).transpose()?,
                    record,
                })
                .map_err(api_error)?;
                Ok(Response::Done)
            }
            Request::Pause { session } => self.session(session)?.pause().map(done).map_err(api_error),
            Request::Resume { session } => self.session(session)?.resume().map(done).map_err(api_error),
            Request::Step { session, ms } => self.session(session)?.step(duration(ms)?).map(done).map_err(api_error),
            Request::SetSpeed { session, speed } => self
                .session(session)?
                .set_speed(speed_of(speed)?)
                .map(done)
                .map_err(api_error),
            Request::SetAutoSlowdown { session, on } => {
                self.session(session)?.set_auto_slowdown(on);
                Ok(Response::Done)
            }
            Request::Stop { session } => self.session(session)?.stop_or_leave().map(done).map_err(api_error),
            Request::Stimulate { session, neurons, mv } => self
                .session(session)?
                .stimulate(&neurons, mv)
                .map(done)
                .map_err(api_error),
            Request::ReleaseModulator {
                session,
                modulator,
                amount,
            } => self
                .session(session)?
                .release_modulator(modulator, amount)
                .map(done)
                .map_err(api_error),
            Request::AddInput { session, input } => {
                let input = input_spec(input, &[])?;
                self.session(session)?.add_input(input).map(done).map_err(api_error)
            }
            Request::SetInputs {
                session,
                sources,
                trials,
                data,
            } => {
                let files = data_files(data)?;
                let (sources, trials) = input_set(sources, trials, &files)?;
                self.session(session)?
                    .set_inputs(sources, trials)
                    .map(done)
                    .map_err(api_error)
            }
            Request::TestRun {
                session,
                sources,
                trials,
                duration_ms,
                bin_ms,
                groups,
                budget_ms,
                seed,
                data,
            } => {
                let files = data_files(data)?;
                let (sources, trials) = input_set(sources, trials, &files)?;
                let plan = crate::TestPlan {
                    sources,
                    trials,
                    duration: duration(duration_ms)?,
                    bin: duration(bin_ms)?,
                    groups: groups.into_iter().map(|g| (g.name, g.neurons)).collect(),
                    budget: budget_ms.map(|ms| std::time::Duration::from_millis(u64::from(ms))),
                    seed: seed.map(u64::from),
                };
                let r = crate::test_run(&self.session(session)?, plan).map_err(api_error)?;
                Ok(Response::TestRun {
                    result: Box::new(api::TestRunResult {
                        sim_ms: r.sim.as_millis_f64(),
                        elapsed_ms: r.elapsed.as_secs_f64() * 1000.0,
                        complete: r.complete,
                        bin_ms,
                        spikes: r.spikes as f64,
                        counts: r.counts,
                        groups: r
                            .groups
                            .into_iter()
                            .map(|g| api::TestGroupResult {
                                name: g.name,
                                neurons: g.neurons,
                                spikes: g.spikes as f64,
                                counts: g.counts,
                            })
                            .collect(),
                    }),
                })
            }
            Request::GetTrials { session } => Ok(Response::Trials {
                trials: self
                    .session(session)?
                    .trials()
                    .into_iter()
                    .map(|t| api::Trial {
                        number: t.number,
                        condition: t.condition,
                        start_ms: t.start.as_millis_f64(),
                        end_ms: t.end.as_millis_f64(),
                    })
                    .collect(),
            }),
            Request::GetOverview {
                session,
                from_ms,
                to_ms,
                bin_ms,
                rows,
            } => {
                let query = OverviewQuery {
                    from: SimTime::from_start(duration(from_ms)?),
                    to: to_ms.map(|ms| duration(ms).map(SimTime::from_start)).transpose()?,
                    bin: duration(bin_ms)?,
                    rows: rows as usize,
                };
                let o = self.session(session)?.overview(query).map_err(api_error)?;
                Ok(Response::Overview {
                    overview: api::Overview {
                        began_ms: ms_of(o.began),
                        from_ms: ms_of(o.from),
                        until_ms: ms_of(o.until),
                        bin_ms: o.bin.as_millis_f64(),
                        rows: o
                            .rows
                            .into_iter()
                            .map(|r| api::OverviewRow {
                                population: r.population,
                                neurons: r.neurons,
                            })
                            .collect(),
                        counts: o.counts,
                    },
                })
            }
            Request::GetSpikes {
                session,
                from_ms,
                to_ms,
                most,
            } => {
                let session = self.session(session)?;
                let (from, to) = stretch(from_ms, to_ms)?;
                let list = session
                    .spikes(from, to, u64::from(most.min(MOST_SPIKES)))
                    .map_err(api_error)?;
                Ok(Response::Spikes {
                    spikes: api::Spikes {
                        from_ms: ms_of(list.from),
                        until_ms: ms_of(list.until),
                        count: list.count,
                        neurons: list.spikes.iter().map(|s| s.0).collect(),
                        places: session.overview_places(list.spikes.iter().map(|s| s.0)),
                        times_ms: list.spikes.iter().map(|s| ms_of(s.1)).collect(),
                    },
                })
            }
            Request::SaveMoment {
                session,
                from_ms,
                to_ms,
            } => {
                let (from, to) = stretch(from_ms, to_ms)?;
                let saved = self.session(session)?.save_moment(&self.recordings, from, to);
                Ok(Response::Moment {
                    moment: moment_dto(&saved.map_err(api_error)?),
                })
            }
            Request::SetTrigger { session, trigger } => {
                let trigger = trigger.map(|t| {
                    Ok(Trigger {
                        above_hz: t.above_hz,
                        of: match t.of {
                            api::TriggerOf::Network => TriggerOf::Network,
                            api::TriggerOf::AnyPopulation => TriggerOf::AnyPopulation,
                            api::TriggerOf::Population { name } => TriggerOf::Population(name),
                        },
                        before: duration(t.before_ms)?,
                        after: duration(t.after_ms)?,
                        into: self.recordings.clone(),
                    })
                });
                let session = self.session(session)?;
                session.set_trigger(trigger.transpose()?).map(done).map_err(api_error)
            }
            Request::Fire { session, source } => self.session(session)?.fire(&source).map(done).map_err(api_error),
            Request::Connect {
                session,
                pre,
                post,
                weight,
                inhibitory,
                learning,
            } => self
                .session(session)?
                .connect(pre, post, weight, inhibitory, learning.as_deref())
                .map(done)
                .map_err(api_error),
            Request::Prune { session, pre, post } => {
                self.session(session)?.prune(pre, post).map(done).map_err(api_error)
            }
            Request::QueryNeuron { session, neuron } => {
                let session = self.session(session)?;
                let now = session.sim_time();
                let n = session.query_neuron(neuron).map_err(api_error)?;
                Ok(Response::Neuron {
                    neuron: api::NeuronState {
                        membrane_mv: n.membrane_mv,
                        intrinsic_mv: n.intrinsic_mv,
                        rate_hz: n.rate_hz,
                        last_event_ms: ms_of(n.last_event),
                        last_spike_ms: n.last_spike.map(ms_of),
                        now_ms: ms_of(now),
                        tonic: n.tonic,
                        spikes: u32::try_from(n.spikes).unwrap_or(u32::MAX),
                        synapses: n
                            .synapses
                            .iter()
                            .map(|&(pre, weight, eligibility)| api::SynapseState {
                                pre,
                                weight,
                                eligibility,
                            })
                            .collect(),
                    },
                })
            }
            Request::Observe { session, neurons, on } => self
                .session(session)?
                .observe(&neurons, on)
                .map(done)
                .map_err(api_error),
            Request::Attach { session, view } => {
                let s = self.session(session)?;
                let viewer = s.attach(view_settings(&view)?);
                let full_id = viewer.id();
                let id = u32::try_from(full_id).unwrap_or(u32::MAX);
                let forwarder = self.forward_frames(session, id, viewer)?;
                self.viewers.insert((session, id), (forwarder, full_id));
                Ok(Response::Viewer { viewer: id })
            }
            Request::UpdateView { session, viewer, view } => {
                let s = self.session(session)?;
                let &(_, full_id) = self
                    .viewers
                    .get(&(session, viewer))
                    .ok_or_else(|| error(ErrorCode::NotFound, format!("viewer {viewer}")))?;
                s.update_view_id(full_id, view_settings(&view)?);
                Ok(Response::Done)
            }
            Request::Detach { session, viewer } => {
                self.viewers
                    .remove(&(session, viewer))
                    .ok_or_else(|| error(ErrorCode::NotFound, format!("viewer {viewer}")))?;
                Ok(Response::Done)
            }
            Request::ConnectSensor { session, sensor } => {
                let s = self.session(session)?;
                let spec = SensorSpec {
                    name: sensor.name,
                    targets: sensor.targets,
                    encoding: match sensor.encoding {
                        api::Encoding::Current { gain_mv } => Encoding::Current { gain_mv },
                        api::Encoding::Rate { max_hz, mv } => Encoding::Rate { max_hz, mv },
                        api::Encoding::Threshold { level, mv } => Encoding::Threshold { level, mv },
                        api::Encoding::Spikes { mv } => Encoding::Spikes { mv },
                    },
                    ingress_delay: match sensor.ingress_delay_ms {
                        Some(ms) => duration(ms)?,
                        None => SimDuration::from_millis(20),
                    },
                    on_pause: if sensor.buffer_while_paused {
                        OnPause::Buffer
                    } else {
                        OnPause::Drop
                    },
                };
                let connected = s.connect_sensor(spec).map_err(api_error)?;
                let id = self.next_sensor;
                self.next_sensor += 1;
                self.sensors.insert(id, connected);
                Ok(Response::Sensor { sensor: id })
            }
            Request::ListSensors { session } => Ok(Response::Sensors {
                sensors: self
                    .session(session)?
                    .sensors()
                    .into_iter()
                    .map(|s| api::SensorInfo {
                        id: s.key,
                        name: s.spec.name.clone(),
                        channels: s.spec.targets.clone(),
                        encoding: match s.spec.encoding {
                            Encoding::Current { .. } => "current",
                            Encoding::Rate { .. } => "rate",
                            Encoding::Threshold { .. } => "threshold",
                            Encoding::Spikes { .. } => "spikes",
                        }
                        .into(),
                        samples: s.stats.samples,
                        inputs: s.stats.inputs,
                        batches: s.stats.batches,
                        late_batches: s.stats.late_batches,
                        dropped: s.stats.dropped,
                    })
                    .collect(),
            }),
            Request::ClaimSensor { session, name } => {
                let claimed = self.session(session)?.claim_sensor(&name).map_err(api_error)?;
                let id = self.next_sensor;
                self.next_sensor += 1;
                self.sensors.insert(id, claimed);
                Ok(Response::Sensor { sensor: id })
            }
            Request::DisconnectSensor { sensor, .. } => {
                self.sensors
                    .remove(&sensor)
                    .ok_or_else(|| error(ErrorCode::NotFound, format!("sensor {sensor}")))?;
                Ok(Response::Done)
            }
            Request::ListRecordings => Ok(Response::Recordings {
                recordings: list_recordings(&self.recordings),
            }),
            Request::OpenRecording { id } => {
                let dir = self.recording(&id)?;
                let session = self.engine.open_recording(&dir).map_err(api_error)?;
                self.watch(&session);
                Ok(Response::Session {
                    session: summary(&session),
                })
            }
            Request::ExportParquet { id } => {
                let dir = self.recording(&id)?;
                spikes_record::to_parquet(&dir).map_err(|e| error(ErrorCode::Io, e.to_string()))?;
                Ok(Response::Done)
            }
            Request::Seek { session, ms } => self
                .session(session)?
                .seek(SimTime::from_start(duration(ms)?))
                .map(done)
                .map_err(api_error),
            Request::SaveRun { session, name } => {
                let session = self.session(session)?;
                let save = session
                    .save_in(&self.recordings.join(SAVES_DIR), &name)
                    .map_err(api_error)?;
                Ok(Response::Saved { save: save_dto(save) })
            }
            Request::SetAutoSave { session, every_minutes } => {
                let every = |minutes: f64| {
                    let every = Duration::try_from_secs_f64(minutes * 60.0)
                        .ok()
                        .filter(|d| !d.is_zero());
                    every.ok_or_else(|| {
                        error(
                            ErrorCode::Invalid,
                            format!("everyMinutes must be more than 0, not {minutes}"),
                        )
                    })
                };
                let auto = every_minutes.map(every).transpose()?.map(|every| AutoSave {
                    every,
                    into: self.recordings.join(SAVES_DIR),
                });
                self.session(session)?.set_auto_save(auto).map(done).map_err(api_error)
            }
            Request::ListSaves => Ok(Response::Saves {
                saves: (saved_runs(&self.recordings.join(SAVES_DIR)).into_iter())
                    .map(save_dto)
                    .collect(),
            }),
            Request::OpenSave {
                id,
                shards,
                nodes,
                node_shards,
                node_shares,
                node_delay_ms,
            } => {
                let node_delay = node_delay(node_delay_ms)?;
                let save = saved_runs(&self.recordings.join(SAVES_DIR))
                    .into_iter()
                    .find(|s| s.id == id)
                    .ok_or_else(|| error(ErrorCode::NotFound, format!("saved run '{id}'")))?;
                let path = self.recordings.join(SAVES_DIR).join(&save.id);
                let file = std::fs::File::open(&path).map_err(|e| error(ErrorCode::Io, e.to_string()))?;
                let shards = shards.map_or(BuildSettings::default().shards, |n| n as usize);
                let session = self
                    .engine
                    .open_saved(
                        save.name,
                        file,
                        shards,
                        nodes.unwrap_or_default(),
                        node_split(node_shards, node_shares),
                        node_delay,
                    )
                    .map_err(api_error)?;
                session.saves().opened(path, session.sim_time());
                self.watch(&session);
                Ok(Response::Session {
                    session: summary(&session),
                })
            }
            Request::GoOn {
                session,
                shards,
                nodes,
                node_shards,
                node_shares,
                node_delay_ms,
            } => {
                let with = GoOn {
                    shards: shards.map_or(BuildSettings::default().shards, |n| n as usize),
                    nodes: nodes.unwrap_or_default(),
                    split: node_split(node_shards, node_shares),
                    node_delay: node_delay(node_delay_ms)?,
                };
                let went_on = self.session(session)?.go_on(with).map_err(api_error)?;
                let left_out = |(node, why)| api::LeftOut { node, why };
                Ok(Response::WentOn {
                    from_ms: ms_of(went_on.from),
                    without: went_on.without.into_iter().map(left_out).collect(),
                    new_recording: went_on.new_recording,
                })
            }
        }
    }

    /// A recording's directory, from its id (one plain path segment under the recordings folder).
    fn recording(&self, id: &str) -> Result<PathBuf, ApiError> {
        let mut parts = Path::new(id).components();
        let plain = matches!(parts.next(), Some(std::path::Component::Normal(_))) && parts.next().is_none();
        let dir = self.recordings.join(id);
        if !plain || !dir.is_dir() {
            return Err(error(ErrorCode::NotFound, format!("recording '{id}'")));
        }
        Ok(dir)
    }

    fn recording_dir(&self, session: &Session) -> PathBuf {
        self.recordings.join(session.recording_name(""))
    }

    /// Forwards a viewer's frames on a thread of its own, which owns the viewer (updates go through the session by
    /// the viewer's id, so they never wait for this thread). Stopping the forwarder drops, so detaches, the viewer.
    fn forward_frames(&self, session: u32, id: u32, viewer: Viewer) -> Result<Forwarder, ApiError> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let out = self.out.clone();
        std::thread::Builder::new()
            .name(format!("frames-{session}-{id}"))
            .spawn(move || {
                while !stopping.load(Ordering::Relaxed) {
                    if let Some(frame) = viewer.recv_timeout(Duration::from_millis(20))
                        && out.send(Outgoing::Frame(frame)).is_err()
                    {
                        break;
                    }
                }
                drop(viewer);
            })
            .map_err(|e| error(ErrorCode::Internal, format!("couldn't start a frame forwarder: {e}")))?;
        Ok(Forwarder { stop })
    }
}

fn done(_: ()) -> Response {
    Response::Done
}

fn error(code: ErrorCode, message: impl Into<String>) -> ApiError {
    ApiError {
        code,
        message: message.into(),
        spans: Vec::new(),
    }
}

/// The protocol form of an engine error.
pub fn api_error(e: SessionError) -> ApiError {
    let code = match &e {
        SessionError::Parse(_) => ErrorCode::Parse,
        SessionError::State { .. } => ErrorCode::InvalidState,
        SessionError::NotFound(_) => ErrorCode::NotFound,
        SessionError::Invalid(_) => ErrorCode::Invalid,
        SessionError::Record(_) => ErrorCode::Io,
        SessionError::Timeout => ErrorCode::Timeout,
    };
    let spans = match &e {
        SessionError::Parse(errors) => errors
            .iter()
            .map(|p| SourceError {
                line: p.span.line,
                column: p.span.column,
                message: p.message.clone(),
            })
            .collect(),
        _ => Vec::new(),
    };
    ApiError {
        code,
        message: e.to_string(),
        spans,
    }
}

fn state_dto(state: State) -> api::State {
    match state {
        State::Loaded => api::State::Loaded,
        State::Ready => api::State::Ready,
        State::Running => api::State::Running,
        State::Paused => api::State::Paused,
        State::Failed => api::State::Failed,
    }
}

fn summary(s: &Session) -> api::SessionSummary {
    api::SessionSummary {
        id: s.id().0,
        name: s.name().to_string(),
        state: state_dto(s.state()),
        sim_ms: ms_of(s.sim_time()),
        speed: match s.speed() {
            Speed::AsFastAsPossible => None,
            Speed::Factor(f) => Some(f),
        },
        neurons: s.network().neurons.len() as u32,
        replay_end_ms: s.replay_end().map(ms_of),
        replay_start_ms: s.replay_start().map(ms_of),
        nodes: s.cluster_status().map_or(1, |c| c.nodes.len() as u32 + 1),
        failure: s.failure(),
        go_on_from_ms: s.can_go_on_from().map(ms_of),
    }
}

fn notice_dto(notice: SessionNotice) -> Notice {
    match notice {
        SessionNotice::StateChanged(state) => Notice::StateChanged {
            state: state_dto(state),
        },
        SessionNotice::RunEnded { at, recording } => Notice::RunEnded {
            sim_ms: ms_of(at),
            recording: recording.map(|r| recording_id(&r.dir)),
        },
        SessionNotice::Collecting { done, total } => Notice::Collecting {
            done_bytes: done,
            total_bytes: total,
        },
        SessionNotice::RecordingFailed(message) => Notice::RecordingFailed { message },
        SessionNotice::MomentDue { at, until } => Notice::MomentDue {
            at_ms: ms_of(at),
            until_ms: ms_of(until),
        },
        SessionNotice::MomentSaved { at, moment, last } => Notice::MomentSaved {
            at_ms: ms_of(at),
            moment: moment_dto(&moment),
            last,
        },
        SessionNotice::MomentFailed { at, why } => Notice::MomentFailed {
            at_ms: ms_of(at),
            message: why,
        },
        SessionNotice::RunSaved(save) => Notice::RunSaved { save: save_dto(save) },
        SessionNotice::SaveFailed(message) => Notice::SaveFailed { message },
        SessionNotice::Failed { why, go_on_from } => Notice::Failed {
            message: why,
            go_on_from_ms: go_on_from.map(ms_of),
        },
        SessionNotice::NetworkChanged => Notice::NetworkChanged,
        SessionNotice::SensorsChanged => Notice::SensorsChanged,
    }
}

/// The id of the recording in `dir`.
fn recording_id(dir: &Path) -> String {
    dir.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string())
}

fn moment_dto(moment: &SavedMoment) -> api::Moment {
    api::Moment {
        recording: recording_id(&moment.recording.dir),
        from_ms: ms_of(moment.from),
        until_ms: ms_of(moment.until),
        spikes: moment.recording.rows.spikes,
    }
}

/// A stretch of simulated time.
fn stretch(from_ms: f64, to_ms: f64) -> Result<(SimTime, SimTime), ApiError> {
    Ok((
        SimTime::from_start(duration(from_ms)?),
        SimTime::from_start(duration(to_ms)?),
    ))
}

fn ms_of(t: SimTime) -> f64 {
    t.since_start().as_millis_f64()
}

/// An API list of neurons as ranges.
fn neurons(list: api::Neurons) -> Result<NeuronRuns, ApiError> {
    let invalid = |why: String| error(ErrorCode::Invalid, why);
    let (mut runs, mut count) = (NeuronRuns::new(), 0u32);
    for some in list.0 {
        let (first, last) = match some {
            api::Neighbors::One(neuron) => (neuron, neuron),
            api::Neighbors::All(first, last) => (first, last),
        };
        if first > last || last == u32::MAX {
            return Err(invalid(format!("neurons {first} to {last}: not a range of neurons")));
        }
        count = (count.checked_add(last - first + 1)).ok_or_else(|| invalid("too many neurons in a list".into()))?;
        runs.push_range(first..last + 1);
    }
    Ok(runs)
}

/// An API input as the engine runs it.
fn input_spec(input: api::Input, files: &[spikes_signal::DataFile]) -> Result<InputSpec, ApiError> {
    Ok(match input {
        api::Input::Poisson {
            targets,
            rate_hz,
            mv,
            duration_ms,
            in_neurons,
        } => {
            let duration = duration_ms.map(duration).transpose()?;
            if in_neurons {
                InputSpec::Background {
                    targets: neurons(targets)?,
                    rate_hz,
                    mv,
                    duration,
                }
            } else {
                InputSpec::Poisson {
                    targets: neurons(targets)?,
                    rate_hz,
                    mv,
                    duration,
                }
            }
        }
        api::Input::Periodic {
            targets,
            period_ms,
            mv,
            duration_ms,
        } => InputSpec::Periodic {
            targets: neurons(targets)?,
            period: duration(period_ms)?,
            mv,
            duration: duration_ms.map(duration).transpose()?,
        },
        api::Input::Pulses { targets, at_ms, mv } => InputSpec::Pulses {
            targets: neurons(targets)?,
            times: at_ms.into_iter().map(duration).collect::<Result<_, _>>()?,
            mv,
        },
        api::Input::Signal {
            channels,
            formula,
            sample_ms,
            encoding,
            duration_ms,
        } => InputSpec::Signal {
            data: used_data(&formula, files),
            channels: channels.into_iter().map(neurons).collect::<Result<_, _>>()?,
            formula,
            sample: duration(sample_ms)?,
            encoding: match encoding {
                api::Encoding::Current { gain_mv } => spikes_signal::SampleEncoding::Current { gain_mv },
                api::Encoding::Rate { max_hz, mv } => spikes_signal::SampleEncoding::Rate { max_hz, mv },
                api::Encoding::Threshold { level, mv } => spikes_signal::SampleEncoding::Threshold { level, mv },
                api::Encoding::Spikes { .. } => {
                    return Err(error(
                        ErrorCode::Invalid,
                        "a signal's encoding is current, rate or threshold, not spikes",
                    ));
                }
            },
            key: 0,
            duration: duration_ms.map(duration).transpose()?,
        },
    })
}

/// The engine's form of an input file's sources and trials (a signal keeps the data files it uses).
pub(crate) fn input_set(
    sources: Vec<api::InputSource>,
    trials: Vec<api::Trial>,
    files: &[spikes_signal::DataFile],
) -> Result<(Vec<InputSource>, Vec<crate::Trial>), ApiError> {
    let trials = trials
        .into_iter()
        .map(|t| {
            Ok(crate::Trial {
                number: t.number,
                condition: t.condition,
                start: duration(t.start_ms)?,
                end: duration(t.end_ms)?,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    let sources = sources
        .into_iter()
        .map(|s| {
            Ok(InputSource {
                start: duration(s.start_ms)?,
                input: input_spec(s.input, files)
                    .map_err(|e| error(ErrorCode::Invalid, format!("input '{}': {}", s.name, e.message)))?,
                name: s.name,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok((sources, trials))
}

/// The data files of a request, decoded.
fn data_files(data: Vec<api::DataFile>) -> Result<Vec<spikes_signal::DataFile>, ApiError> {
    data.into_iter()
        .map(|f| {
            spikes_signal::data::decode_base64(&f.base64)
                .map(|bytes| spikes_signal::DataFile {
                    name: f.name.clone(),
                    bytes,
                })
                .map_err(|e| error(ErrorCode::Invalid, format!("data file '{}': {e}", f.name)))
        })
        .collect()
}

/// The data files a formula looks up (a malformed formula looks up none; it fails when checked).
fn used_data(formula: &str, files: &[spikes_signal::DataFile]) -> Vec<spikes_signal::DataFile> {
    let Ok(f) = spikes_signal::Formula::compile(formula) else {
        return Vec::new();
    };
    files
        .iter()
        .filter(|file| f.data_uses().iter().any(|u| u.name == file.name))
        .cloned()
        .collect()
}

/// How a network is divided between a cluster's nodes, as the API gives it.
fn node_split(shards: Option<Vec<u32>>, shares: Option<Vec<f64>>) -> NodeSplit {
    NodeSplit {
        shards: shards.unwrap_or_default().into_iter().map(|s| s as usize).collect(),
        shares: shares.unwrap_or_default(),
    }
}

/// The shortest delay between nodes, as the API gives it: at most a second.
fn node_delay(ms: Option<f64>) -> Result<SimDuration, ApiError> {
    match ms {
        None => Ok(SimDuration::ZERO),
        Some(ms) if (0.0..=1000.0).contains(&ms) => Ok(SimDuration::from_millis_f64(ms)),
        Some(ms) => Err(error(
            ErrorCode::Invalid,
            format!("nodeDelayMs must be from 0 to 1000, not {ms}"),
        )),
    }
}

fn duration(ms: f64) -> Result<SimDuration, ApiError> {
    if ms.is_finite() && ms >= 0.0 {
        Ok(SimDuration::from_millis_f64(ms))
    } else {
        Err(error(
            ErrorCode::Invalid,
            format!("a duration must be ≥ 0 ms, not {ms}"),
        ))
    }
}

fn speed_of(speed: Option<f64>) -> Result<Speed, ApiError> {
    match speed {
        None => Ok(Speed::AsFastAsPossible),
        Some(f) if f.is_finite() && f > 0.0 => Ok(Speed::Factor(f)),
        Some(f) => Err(error(ErrorCode::Invalid, format!("speed must be positive, not {f}"))),
    }
}

fn selection(s: &api::Selection) -> Selection {
    match s {
        api::Selection::All => Selection::All,
        api::Selection::Neurons { neurons } => Selection::Neurons(neurons.clone()),
        api::Selection::Nothing => Selection::Nothing,
    }
}

fn view_settings(view: &api::View) -> Result<ViewSettings, ApiError> {
    if !(view.frame_ms.is_finite() && view.frame_ms >= 1.0) {
        return Err(error(
            ErrorCode::Invalid,
            format!("frameMs must be ≥ 1, not {}", view.frame_ms),
        ));
    }
    Ok(ViewSettings {
        frame: Duration::from_secs_f64(view.frame_ms / 1e3),
        budget_bytes_per_s: view.budget_bytes_per_s as usize,
        spikes: selection(&view.spikes),
        membrane: view.membrane.clone(),
        weights: selection(&view.weights),
    })
}

/// Saved runs live in this folder of the recordings folder.
const SAVES_DIR: &str = "saved-runs";

fn save_dto(save: SaveFile) -> api::SavedRun {
    api::SavedRun {
        id: save.id,
        name: save.name,
        at_ms: save.at_ms,
        bytes: save.bytes as f64,
        automatic: save.automatic,
    }
}

fn list_recordings(root: &Path) -> Vec<api::Recording> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut recordings: Vec<api::Recording> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir() && e.file_name() != SAVES_DIR)
        .map(|e| {
            let path = e.path();
            // Tables, and the parts of partitioned ones (`spikes/part-00000.parquet`).
            let mut files: Vec<api::RecordingFile> = Vec::new();
            for f in std::fs::read_dir(&path).into_iter().flatten().filter_map(Result::ok) {
                let name = f.file_name().to_string_lossy().to_string();
                let Ok(meta) = f.metadata() else { continue };
                if meta.is_dir() {
                    for part in std::fs::read_dir(f.path()).into_iter().flatten().filter_map(Result::ok) {
                        if let Ok(m) = part.metadata()
                            && m.is_file()
                        {
                            files.push(api::RecordingFile {
                                name: format!("{name}/{}", part.file_name().to_string_lossy()),
                                bytes: m.len() as f64,
                            });
                        }
                    }
                } else {
                    files.push(api::RecordingFile {
                        name,
                        bytes: meta.len() as f64,
                    });
                }
            }
            files.sort_by(|a, b| a.name.cmp(&b.name));
            api::Recording {
                id: e.file_name().to_string_lossy().to_string(),
                path: path.to_string_lossy().to_string(),
                files,
            }
        })
        .collect();
    recordings.sort_by(|a, b| a.id.cmp(&b.id));
    recordings
}

/// A neuron as the API shows it.
fn api_neuron(network: &crate::NetworkInfo, index: u32) -> Option<api::Neuron> {
    let n = network.neurons.get(index)?;
    Some(api::Neuron {
        index: n.index,
        name: n.name,
        population: n.population,
        kind: n.kind.to_string(),
        position: n.position,
        inhibitory: n.inhibitory,
        spike_mv: n.spike_mv,
        cell: network.cell(n.index),
    })
}

/// A network as the API shows it, with these of its neurons (see [`crate::NetworkInfo::shown`]).
fn api_network(network: &crate::NetworkInfo, shown: &[u32]) -> api::Network {
    let whole = shown.len() == network.neurons.len();
    let populations = if whole {
        Vec::new()
    } else {
        network.neurons.populations()
    };
    let mut corners = network.corners_of_paths().into_iter();
    api::Network {
        neuron_count: network.neurons.len() as u32,
        neurons: shown.iter().filter_map(|&i| api_neuron(network, i)).collect(),
        populations: populations
            .into_iter()
            .map(|p| api::Population {
                name: p.name,
                first: p.first,
                count: p.count,
                names: p.names,
                kind: p.kind.to_string(),
                inhibitory: p.inhibitory,
                spike_mv: p.spike_mv,
            })
            .collect(),
        synapses: network
            .synapses
            .iter()
            .map(|s| api::Synapse {
                post: s.post,
                synapse: s.synapse,
                pre: s.pre,
                weight: s.weight,
                inhibitory: s.inhibitory,
                delay_ms: s.delay_ns.map(|ns| f64::from(ns) / 1e6),
                corners: (corners.next().filter(|c| !c.is_empty()))
                    .map(|c| c.into_iter().map(|p| p.map(|x| (x * 100.0).round() / 100.0)).collect()),
            })
            .collect(),
        synapse_count: network.synapse_count,
        modulators: network.modulators.clone(),
        learning_rules: network.learning_rules.clone(),
        sets: network
            .sets
            .iter()
            .map(|(name, members)| api::NeuronSet {
                name: name.clone(),
                members: members.ranges().map(|r| (r.start, r.end)).collect(),
            })
            .collect(),
        time_step_ms: network.time_step.map(SimDuration::as_millis_f64),
        not_in_steps: network.not_in_steps.clone(),
        shape: network
            .shape
            .as_ref()
            .map(|spikes_dna::Shape::Tube(tube)| api::Shape::Tube {
                points: tube.line().iter().map(|&(p, _)| p).collect(),
                radii: tube.line().iter().map(|&(_, r)| r).collect(),
            })
            .map(Box::new),
        background: (network.background.iter())
            .map(|b| api::Background {
                rate_hz: b.rate_hz,
                input_mv: b.input_mv,
                members: b.neurons.ranges().map(|r| (r.start, r.end)).collect(),
            })
            .collect(),
        body: network.body.as_ref().map(|b| {
            Box::new(api::Body {
                pull_ms: b.pull_ms,
                follow_ms: b.follow_ms,
                full_difference_hz: b.full_difference_hz,
                most_bend: b.most_bend,
                muscles: (b.muscles.iter())
                    .map(|m| api::Muscles {
                        side: match m.side {
                            spikes_dna::BodySide::Back => api::BodySide::Back,
                            spikes_dna::BodySide::Belly => api::BodySide::Belly,
                        },
                        strength: m.strength,
                        members: m.neurons.ranges().map(|r| (r.start, r.end)).collect(),
                    })
                    .collect(),
                touch: (b.touch.iter())
                    .map(|t| api::Touch {
                        ahead_um: t.ahead_um,
                        behind_um: t.behind_um,
                        rate_hz: t.rate_hz,
                        input_mv: t.input_mv,
                        members: t.neurons.ranges().map(|r| (r.start, r.end)).collect(),
                    })
                    .collect(),
            })
        }),
    }
}
