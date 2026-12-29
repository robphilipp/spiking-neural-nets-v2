//! `spikes measure`: what a connection, a neuron and a signal cost on this machine.
//!
//! Three kinds of networks are built and run, each in a process of its own so that they don't share memory. Their
//! connections are too weak to matter, so every machine does the same work: neurons fire when their input makes them.

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use spikes_session::{BuildSettings, Engine, InputSpec, RunSettings, Speed};
use tempo_runtime::SimDuration;

use crate::Result;

#[derive(clap::Args)]
pub(crate) struct MeasureArgs {
    /// Neurons in each network.
    #[arg(long, default_value_t = 10_000)]
    neurons: usize,
    /// Connections onto each neuron.
    #[arg(long, default_value_t = 1000)]
    connections: usize,
    /// Simulated time of each run, ms.
    #[arg(long, default_value_t = 200.0)]
    ms: f64,
    /// Worker threads of the second run (the first has one). By default one per fast core.
    #[arg(long)]
    shards: Option<usize>,
    /// Measure only this kind, in this process, and print the bare numbers (used by the command itself).
    #[arg(long, hide = true)]
    only: Option<Kind>,
}

/// The kinds of connections measured.
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
enum Kind {
    /// Weights that never change.
    Fixed,
    /// Learning from pairs of spikes.
    Pairs,
    /// As in a cortical sheet: signals can fail, slow currents, learning from triplets of spikes and by the inhibitory
    /// rule, adaptation.
    Cortex,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Fixed, Self::Pairs, Self::Cortex];

    fn name(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Pairs => "learning by pairs of spikes",
            Self::Cortex => "like a cortical sheet",
        }
    }

    fn arg(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Pairs => "pairs",
            Self::Cortex => "cortex",
        }
    }

    /// The network: `n` neurons with `k` connections onto each.
    fn network(self, n: usize, k: usize) -> String {
        let inh = n / 5;
        let exc = n - inh;
        let (k_exc, k_inh) = (k - k / 5, k / 5);
        let cell = "leak_reversal=-70 mV, threshold=-50 mV, membrane_noise=0 mV, reset_potential=-60 mV, \
                    resting_potential=-90 mV, decay_time=20 ms, refractory_period=2 ms, conduction_speed=0.3 m/s";
        let place = "random=(box=(corner=[0, 0, 0], size=[3000, 3000, 100]))";
        let one_kind = |rule: &str, synapse: &str| {
            format!(
                "(neuron_types=[(name=cell, {cell})],\n{rule}synapse_types=[(name=ee, weight=0.0001, delay=1 ms{synapse})],\n\
                 populations=[(name=cells, type=cell, count={n}, {place})],\n\
                 connections=[(from=cells, to=cells, pattern=fan_in, count={k}, type=ee)])"
            )
        };
        match self {
            Self::Fixed => one_kind("", ""),
            Self::Pairs => one_kind(
                "learning_rules=[(name=pairs, rule=stdp_soft, depression=0.00001, depression_time=20 ms, \
                 potentiation=0.00001, potentiation_time=20 ms)],\n",
                ", limits=(min=0, max=0.001), learning=pairs",
            ),
            Self::Cortex => {
                let fails = "release=(facilitation_base=0.036, facilitation_step=0.007, depletion_time=200 ms)";
                format!(
                    "(neuron_types=[\n\
                     (name=exc, {cell}, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV, adaptation=(amount=1 mV, time=300 ms)),\n\
                     (name=inh, inhibitory=true, {cell}, excitatory_reversal=0 mV, inhibitory_reversal=-80 mV)],\n\
                     learning_rules=[(name=istdp, rule=istdp, rate=0.00001, time=20 ms, target_rate=5 Hz),\n\
                     (name=triplet, rule=stdp_triplet, potentiation=0, triplet_potentiation=0.00001, depression=0.00001, \
                     potentiation_time=18 ms, depression_time=32 ms, triplet_time=114 ms, homeostatic_rate=8 Hz, \
                     homeostatic_window=1.3 s)],\n\
                     synapse_types=[\n\
                     (name=ee, weight=0.0001, delay=0.8 ms, limits=(min=0, max=0.001), {fails}, \
                     current=(time=96 ms, magnesium=1, ratio=13), learning=triplet),\n\
                     (name=ei, weight=0.0001, delay=0.8 ms, {fails}),\n\
                     (name=ie, weight=0.0001, delay=0.8 ms, limits=(min=0, max=0.001), current=(time=6 ms), {fails}, \
                     learning=istdp),\n\
                     (name=ii, weight=0.0001, delay=0.8 ms, current=(time=6 ms), {fails})],\n\
                     populations=[(name=e, type=exc, count={exc}, {place}), (name=i, type=inh, count={inh}, {place}, seed=2)],\n\
                     connections=[(from=e, to=e, pattern=fan_in, count={k_exc}, type=ee), \
                     (from=e, to=i, pattern=fan_in, count={k_exc}, type=ei), \
                     (from=i, to=e, pattern=fan_in, count={k_inh}, type=ie), \
                     (from=i, to=i, pattern=fan_in, count={k_inh}, type=ii)])"
                )
            }
        }
    }
}

/// How often each neuron is made to fire.
const HZ: f64 = 8.0;

/// What one run took.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
struct Measured {
    connections: f64,
    /// Memory for the network while it runs, and at most while it was built. Zero where the system doesn't tell.
    bytes: f64,
    peak: f64,
    build_s: f64,
    signals: f64,
    run_s: f64,
}

impl Measured {
    fn line(&self) -> String {
        let Self {
            connections,
            bytes,
            peak,
            build_s,
            signals,
            run_s,
        } = self;
        format!("measured {connections} {bytes} {peak} {build_s} {signals} {run_s}")
    }

    fn from_line(line: &str) -> Option<Self> {
        let numbers: Vec<f64> = line
            .strip_prefix("measured ")?
            .split(' ')
            .map(str::parse)
            .collect::<std::result::Result<_, _>>()
            .ok()?;
        let [connections, bytes, peak, build_s, signals, run_s] = numbers[..] else {
            return None;
        };
        Some(Self {
            connections,
            bytes,
            peak,
            build_s,
            signals,
            run_s,
        })
    }

    fn us_per_signal(&self) -> f64 {
        self.run_s * 1e6 / self.signals
    }
}

/// This process's memory, in bytes (from `ps`, which Linux and macOS have); 0 if it can't be told.
fn memory() -> u64 {
    Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

/// Runs `work`, and returns with its result the most memory seen meanwhile.
fn watching_memory<T>(work: impl FnOnce() -> T) -> (T, u64) {
    let (done, most) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    let watcher = {
        let (done, most) = (Arc::clone(&done), Arc::clone(&most));
        std::thread::spawn(move || {
            while !done.load(Ordering::Acquire) {
                most.fetch_max(memory(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    let result = work();
    done.store(true, Ordering::Release);
    let _ = watcher.join();
    (result, most.load(Ordering::Relaxed).max(memory()))
}

/// Builds and runs one kind in this process.
fn one(kind: Kind, args: &MeasureArgs) -> Result<Measured> {
    let (n, k) = (args.neurons, args.connections);
    let engine = Engine::new();
    let session = engine.create("measure", kind.network(n, k))?;
    let empty = memory();
    let building = Instant::now();
    let (built, peak) = watching_memory(|| {
        session.build(BuildSettings {
            shards: args.shards.unwrap_or(1),
            record_weights: false,
            ..BuildSettings::default()
        })
    });
    let connections = built?.synapse_count as f64;
    let build_s = building.elapsed().as_secs_f64();
    // One strong event makes a neuron fire.
    session.add_input(InputSpec::Poisson {
        targets: (0..n as u32).collect(),
        rate_hz: HZ * n as f64,
        mv: 60.0,
        duration: None,
    })?;
    let running = Instant::now();
    session.start(RunSettings {
        speed: Speed::AsFastAsPossible,
        duration: Some(SimDuration::from_millis_f64(args.ms)),
        record: None,
    })?;
    while !session.wait_for_run(Duration::from_secs(60)) {}
    let run_s = running.elapsed().as_secs_f64();
    let used = memory();
    // Every neuron has about as many connections from it as onto it.
    let mut spikes = 0u64;
    let some = (0..n as u32).step_by(n.div_ceil(2000)).collect::<Vec<_>>();
    for &i in &some {
        spikes += session.query_neuron(i)?.spikes;
    }
    Ok(Measured {
        connections,
        bytes: used.saturating_sub(empty) as f64,
        peak: peak.max(used).saturating_sub(empty) as f64,
        build_s,
        signals: spikes as f64 / some.len() as f64 * connections,
        run_s,
    })
}

/// The same in a process of its own.
fn apart(kind: Kind, neurons: usize, connections: usize, shards: usize, ms: f64) -> Result<Measured> {
    let out = Command::new(std::env::current_exe()?)
        .args(["measure", "--only", kind.arg()])
        .args(["--neurons", &neurons.to_string()])
        .args(["--connections", &connections.to_string()])
        .args(["--shards", &shards.to_string()])
        .args(["--ms", &ms.to_string()])
        .output()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(Measured::from_line)
        .ok_or_else(|| format!("{}: {}", kind.name(), String::from_utf8_lossy(&out.stderr).trim()).into())
}

/// `x` with about three digits.
fn short(x: f64) -> String {
    match x {
        x if !x.is_finite() || x <= 0.0 => "?".into(),
        x if x >= 99.5 => format!("{x:.0}"),
        x if x >= 9.95 => format!("{x:.1}"),
        x if x >= 0.995 => format!("{x:.2}"),
        x => format!("{x:.3}"),
    }
}

pub(crate) fn measure(args: &MeasureArgs) -> Result<()> {
    if args.neurons < 10 || args.connections < 5 || args.connections >= args.neurons / 5 {
        return Err(
            "needs at least 10 neurons and 5 connections, and more than 5 times as many neurons as connections".into(),
        );
    }
    if let Some(kind) = args.only {
        println!("{}", one(kind, args)?.line());
        return Ok(());
    }
    if cfg!(debug_assertions) {
        eprintln!(
            "note: this isn't a release build, which is several times as fast (cargo run --release -p spikes-cli …)"
        );
    }
    let shards = args.shards.unwrap_or_else(tempo_runtime::fast_cores).clamp(1, 64);
    let (n, k) = (args.neurons, args.connections);
    println!(
        "{n} neurons with {k} connections each, firing about {HZ:.0} times a second, for {:.0} ms\n",
        args.ms
    );
    println!(
        "{:<30}{:>13}{:>13}{:>11}{:>16}{:>16}",
        "", "bytes per", "at most, in", "building", "µs per signal", "µs per signal"
    );
    println!(
        "{:<30}{:>13}{:>13}{:>11}{:>16}{:>16}",
        "connections",
        "connection",
        "building",
        "",
        "1 thread",
        format!("{shards} threads")
    );
    let mut all = Vec::new();
    for kind in Kind::ALL {
        let single = apart(kind, n, k, 1, args.ms)?;
        let many = if shards > 1 {
            apart(kind, n, k, shards, args.ms)?
        } else {
            single
        };
        println!(
            "{:<30}{:>13}{:>13}{:>11}{:>16}{:>16}",
            kind.name(),
            short(single.bytes / single.connections),
            short(single.peak / single.connections),
            format!("{} s", short(single.build_s)),
            short(single.us_per_signal()),
            short(many.us_per_signal()),
        );
        all.push((kind, single, many));
    }
    // Many neurons with few connections, less what the connections take.
    let few = apart(Kind::Fixed, n * 10, 10, 1, args.ms / 4.0)?;
    let connection = all[0].1.bytes / all[0].1.connections;
    println!(
        "\nA neuron takes {} bytes besides its connections.",
        short((few.bytes - few.connections * connection) / (n * 10) as f64)
    );
    println!(
        "\nOn this machine with {shards} threads, a million neurons with 1,000 connections each, at 5 Hz, would take:"
    );
    for (kind, single, many) in &all {
        println!(
            "  {:<28}{:>6} GB, {:>5} s for one simulated second",
            kind.name(),
            short(single.bytes / single.connections),
            short(many.us_per_signal() * 5e9 / 1e6)
        );
    }
    println!("(An estimate: with more memory in use, less of it is in the processor's cache.)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_builds_and_runs_and_says_what_it_took() {
        for kind in Kind::ALL {
            let args = MeasureArgs {
                neurons: 500,
                connections: 50,
                ms: 100.0,
                shards: Some(2),
                only: Some(kind),
            };
            let m = one(kind, &args).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert_eq!(m.connections, 25_000.0, "{kind:?}");
            let spikes = m.signals / 50.0 / 500.0;
            assert!(
                (0.5..1.1).contains(&spikes),
                "{kind:?}: {spikes} spikes per neuron, of 0.8 events"
            );
            assert_eq!(Measured::from_line(&m.line()), Some(m));
        }
    }
}
