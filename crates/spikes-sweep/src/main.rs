//! Runs a network event by event and neuron by neuron, and compares the results.
//!
//! `spikes-sweep FILE.boo MS [PREFIX:HZ:MV]... [--seed N] [--only]`: each neuron whose name starts with the prefix
//! draws signals of `MV` at `HZ`. `--only` leaves out the run event by event.

use std::time::Instant;

use spikes_network::{BackgroundInput, BuildOptions, Runtime, build};
use spikes_sweep::Sweep;
use tempo_runtime::{RuntimeConfig, SimDuration, SimTime};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut take = |name: &str, values: usize| {
        let i = args.iter().position(|a| a == name)?;
        args.drain(i..=i + values).next_back()
    };
    let only = take("--only", 0).is_some();
    let seed: u64 = take("--seed", 1).map_or(1, |s| s.parse().expect("a number"));
    let text = std::fs::read_to_string(&args[0]).expect("a network file");
    let description = spikes_dna::parse(&text).expect("a network");
    let ms: f64 = args[1].parse().expect("a time in ms");
    let end = SimTime::ZERO + SimDuration::from_millis_f64(ms);
    let inputs: Vec<(String, f32, f32)> = args[2..]
        .iter()
        .map(|a| {
            let parts: Vec<&str> = a.split(':').collect();
            (
                parts[0].into(),
                parts[1].parse().expect("Hz"),
                parts[2].parse().expect("mV"),
            )
        })
        .collect();
    let options = BuildOptions {
        seed,
        record_weights: false,
        ..BuildOptions::default()
    };
    let config = RuntimeConfig {
        seed,
        ..RuntimeConfig::default()
    };
    let mut rt = Runtime::new(config);
    let net = build(&mut rt, &description, &options);
    let names: Vec<String> = (0..net.neurons.len())
        .map(|i| net.name_of(i as u32).expect("a name").into_owned())
        .collect();
    let input = |i: u32| {
        let name = &names[i as usize];
        inputs
            .iter()
            .find(|(p, ..)| name.starts_with(p.as_str()))
            .map(|&(_, hz, mv)| (hz, mv))
    };
    let mut sweep = Sweep::new(&mut rt, &net, input);
    println!("{} neurons, {} synapses", net.neurons.len(), sweep.synapses());

    let started = Instant::now();
    sweep.run_until(end);
    let s = started.elapsed().as_secs_f64();
    let c = sweep.counts;
    println!(
        "neuron by neuron: {s:.3} s, {} spikes, {} signals ({} released), {} wake-ups: {:.3} µs per signal",
        sweep.spikes.len(),
        c.signals,
        c.released,
        c.wakeups,
        s * 1e6 / c.signals as f64
    );
    if only {
        return;
    }

    for (prefix, hz, mv) in &inputs {
        let targets = net.matching(|name| name.starts_with(prefix.as_str()));
        rt.spawn(BackgroundInput {
            hz: *hz,
            targets,
            mv: *mv,
            delay: SimDuration::ZERO,
            start: SimTime::ZERO,
            until: SimTime::MAX,
        });
    }
    let started = Instant::now();
    let result = sweep.compare(&mut rt, &net);
    println!(
        "event by event:   {:.3} s, {} spikes",
        started.elapsed().as_secs_f64(),
        result.spikes
    );
    println!("{}: {result:?}", if result.same() { "THE SAME" } else { "DIFFERENT" });
    if !result.same() {
        std::process::exit(1);
    }
}
