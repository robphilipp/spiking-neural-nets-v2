//! Builds one machine's share of a large network that is divided by area, and tells how long it takes and how much memory:
//!
//! ```text
//! cargo run --release -p spikes-network --example share -- <neurons> <machines> <connections> <random|grid|list> <by_area|by_neuron>
//! ```
//!
//! The neurons are in a sheet, 100,000 to a square millimeter, each with so many connections from within 500 µm.

use std::time::Instant;

use spikes_dna::{Neurons, Places};
use spikes_network::{BuildOptions, Runtime, build, partitions};
use tempo_runtime::{NodePlacement, RuntimeConfig, SimDuration};

/// This process's memory now, and the most it had, in MB (on Linux; elsewhere nothing).
fn memory() -> (f64, f64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |key: &str| {
        let line = status.lines().find_map(|line| line.strip_prefix(key))?;
        Some(line.trim().strip_suffix(" kB")?.parse::<f64>().ok()? / 1024.0)
    };
    (of("VmRSS:").unwrap_or(f64::NAN), of("VmHWM:").unwrap_or(f64::NAN))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, default: f64| args.get(i).map_or(default, |s| s.parse().expect("a number"));
    let (neurons, machines, connections) = (number(0, 1e6), number(1, 16.0) as u32, number(2, 0.0) as u32);
    let placement = args.get(4).map_or("by_area", String::as_str);
    let places = args.get(3).map_or("random", String::as_str);
    let side = (neurons / 100_000.0).sqrt() * 1000.0;
    let place = match places {
        "grid" => {
            let across = neurons.sqrt().round();
            let apart = side / across;
            format!("grid=(spacing=[{apart}, {apart}, 1], shape=[{across}, {across}, 1])")
        }
        _ => format!("count={neurons}, random=(box=(corner=[0, 0, 0], size=[{side}, {side}, 100]))"),
    };
    let connected = if connections > 0 {
        format!("connections=[(from=cells, to=cells, pattern=fan_in, count={connections}, within=500, weight=1)]")
    } else {
        String::new()
    };
    let text = format!("(placement={placement}, populations=[(name=cells, {place})], {connected})");
    let mut description = spikes_dna::parse(&text).expect("a network");
    if places == "list" {
        // (The same places, but every one is in the file.)
        let mut listed = Neurons::new();
        for p in description.neurons.populations() {
            let places = (0..p.count).map(|i| description.neurons.place(i)).collect();
            listed.push_population(p.name.into(), p.template.clone(), Places::Listed(places), None);
        }
        description.neurons = listed;
    }
    let partitions = partitions(&description);
    let shards = (partitions / machines).clamp(1, 4) as usize;
    let mut rt = Runtime::new(RuntimeConfig {
        shards,
        by_actor: true,
        min_remote_delay: Some(SimDuration::from_micros(500)),
        partitions,
        cluster: Some(NodePlacement {
            node: machines / 3,
            shards_per_node: vec![shards; machines as usize],
            partitions_per_node: Vec::new(),
        }),
        ..RuntimeConfig::default()
    });
    let before = memory().0;
    let started = Instant::now();
    let net = build(&mut rt, &description, &BuildOptions::default());
    let took = started.elapsed().as_secs_f64();
    let (built, most) = memory();
    rt.shrink_to_fit();
    let after = memory().0;
    println!(
        "{} neurons ({places}, {placement}), {partitions} partitions, machine {} of {machines}: {} connections in {took:.2} s; \
         {:.0} MB (at most {:.0}, before shrinking {:.0})",
        net.ids.len(),
        machines / 3,
        net.synapse_count,
        after - before,
        most - before,
        built - before,
    );
}
