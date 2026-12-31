//! A body that neurons feel: the muscles' spikes bend it, and the bend drives the neurons that feel it there, the same
//! however the work is shared out, wherever runs stop, and by the same rule as the app draws it.

use std::path::Path;

use serde_json::{Value, json};
use spikes_network::body::{Body, SECTIONS};
use spikes_network::{
    BuildOptions, Event, Network, PeriodicInput, PoissonInput, Runtime, build, direct_delay, snapshot_codec,
};
use tempo_runtime::{RuntimeConfig, SimDuration, SimTime, Snapshot};

fn ms(v: f64) -> SimTime {
    SimTime::ZERO + SimDuration::from_millis_f64(v)
}

/// A body 1000 µm long with 21 muscles on each side, and these neurons besides (`x`: a place in the middle of it).
fn text(neurons: &str) -> String {
    format!(
        "(body=(),
        neuron_types=[(name=still, membrane_noise=0 mV, decay_time=50 ms)],
        neurons=[{}],
        populations=[
            (name=back, type=still, muscle=(side=back), count=21, line=(from=[0, 20, 0], to=[1000, 20, 0])),
            (name=belly, type=still, muscle=(side=belly), count=21, line=(from=[0, -20, 0], to=[1000, -20, 0]))])",
        neurons.replace('@', "position=[500, 0, 0]")
    )
}

#[derive(Copy, Clone)]
struct How {
    step_us: u64,
    shards: usize,
    tick_ms: f64,
}

const EXACT: How = How {
    step_us: 0,
    shards: 1,
    tick_ms: 1.0,
};

fn network(text: &str, how: How) -> (Runtime, Network) {
    let description = spikes_dna::parse(text).unwrap_or_else(|e| panic!("{e:#?}"));
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 4,
        shards: how.shards,
        by_actor: true,
        min_remote_delay: Some(direct_delay(&description)),
        ..RuntimeConfig::default()
    });
    rt.buffer_events();
    let options = BuildOptions {
        time_step: (how.step_us > 0).then(|| SimDuration::from_micros(how.step_us)),
        body_tick: SimDuration::from_millis_f64(how.tick_ms),
        ..BuildOptions::default()
    };
    let net = build(&mut rt, &description, &options);
    assert_eq!(net.not_in_steps, None);
    (rt, net)
}

/// Makes these neurons fire 40 times a second, from `start` until `until`.
fn drive(rt: &mut Runtime, net: &Network, prefix: &str, start: f64, until: f64) {
    rt.spawn(PeriodicInput {
        period: SimDuration::from_millis(25),
        targets: net.matching(|name| name.starts_with(prefix)),
        mv: 15.0,
        delay: SimDuration::from_millis(1),
        start: ms(start),
        until: ms(until),
    });
}

/// Every spike: when, and whose.
fn spikes(rt: &mut Runtime, net: &Network) -> Vec<(SimTime, String)> {
    let mut all: Vec<_> = (rt.take_events().into_iter())
        .filter_map(|e| match e.event {
            Event::Spike { at } => Some((at, net.name(e.src)?.into_owned())),
            _ => None,
        })
        .collect();
    all.sort();
    all
}

/// How often this neuron fired from one time to another.
fn count(spikes: &[(SimTime, String)], name: &str, from: f64, to: f64) -> usize {
    let own = spikes
        .iter()
        .filter(|(at, n)| n == name && (ms(from)..ms(to)).contains(at));
    own.count()
}

#[test]
fn a_neuron_feels_the_bend_toward_its_side() {
    let neurons = "(name=up, type=still, stretch=[(side=back, strength=1 mV/ms, ahead=100 µm)], @),
        (name=down, type=still, stretch=[(side=belly, strength=1 mV/ms, ahead=100 µm)], @),
        (name=both, type=still, @,
            stretch=[(side=back, strength=1 mV/ms, ahead=100 µm), (side=belly, strength=1 mV/ms, ahead=100 µm)]),
        (name=weak, type=still, stretch=[(side=back, strength=0.1 mV/ms, ahead=100 µm)], @)";
    for step_us in [0, 100] {
        let (mut rt, net) = network(&text(neurons), How { step_us, ..EXACT });
        drive(&mut rt, &net, "back", 0.0, 1000.0);
        drive(&mut rt, &net, "belly", 2000.0, 3000.0);
        rt.run_until(ms(4000.0));
        let s = spikes(&mut rt, &net);
        let of = |name| (count(&s, name, 0.0, 1500.0), count(&s, name, 1500.0, 4000.0));
        let (up, down) = (of("up"), of("down"));
        assert!(up.0 > 20 && up.1 == 0, "{up:?}");
        assert!(down.0 == 0 && down.1 > 20, "{down:?}");
        // What two opposite stretches do cancels out; and 0.1 mV/ms can't lift a potential that decays in 50 ms by 10
        // mV.
        assert_eq!((of("both"), of("weak")), ((0, 0), (0, 0)));
        // A spike pulls 5 ms later, the bend takes time to follow, and the way back is 1 ms.
        let first = s.iter().find(|(_, n)| n == "up").unwrap().0;
        assert!(first > ms(15.0) && first < ms(200.0), "{first:?}");
    }
}

#[test]
fn it_feels_only_its_own_stretch() {
    let mut neurons = String::new();
    for (name, stretch) in [
        ("ahead", "ahead=200 µm"),
        ("behind", "behind=200 µm"),
        ("far", "ahead=5 mm"),
    ] {
        neurons += &format!("(name={name}, type=still, stretch=[(side=back, strength=2 mV/ms, {stretch})], @),");
    }
    // At the ends, facing out: what the end does.
    neurons += "(name=nose, type=still, stretch=[(side=back, strength=2 mV/ms, ahead=200 µm)], position=[0, 0, 0]),
        (name=tail, type=still, stretch=[(side=back, strength=2 mV/ms, behind=200 µm)], position=[1000, 0, 0])";
    for (muscles, felt) in [
        // Muscles 6 to 9 are ahead of the middle (300 to 450 µm), 11 to 14 behind it, and the rest near an end.
        (vec![6, 7, 8], vec!["ahead", "far"]),
        (vec![12, 13, 14], vec!["behind"]),
        (vec![0, 1], vec!["nose", "far"]),
        (vec![19, 20], vec!["tail"]),
    ] {
        let (mut rt, net) = network(&text(&neurons), EXACT);
        for m in muscles {
            let own = format!("back-{m}");
            rt.spawn(PeriodicInput {
                period: SimDuration::from_millis(12),
                targets: net.matching(|name| name == own),
                mv: 15.0,
                delay: SimDuration::from_millis(1),
                start: ms(0.0),
                until: ms(1000.0),
            });
        }
        rt.run_until(ms(1000.0));
        let s = spikes(&mut rt, &net);
        for name in ["ahead", "behind", "far", "nose", "tail"] {
            let n = count(&s, name, 0.0, 1000.0);
            assert_eq!(n > 0, felt.contains(&name), "{name}: {n}, driven: {felt:?}");
        }
    }
}

#[test]
fn a_bend_that_stays_fades_if_it_should() {
    let neurons = "(name=stays, type=still, stretch=[(side=back, strength=1 mV/ms, ahead=100 µm)], @),
        (name=fades, type=still, stretch=[(side=back, strength=1 mV/ms, ahead=100 µm, fade_time=0.5 s)], @),
        (name=after, type=still, stretch=[(side=belly, strength=1 mV/ms, ahead=100 µm, fade_time=0.5 s)], @)";
    let (mut rt, net) = network(&text(neurons), EXACT);
    drive(&mut rt, &net, "back", 0.0, 4000.0);
    rt.run_until(ms(6000.0));
    let s = spikes(&mut rt, &net);
    let early = |name| count(&s, name, 0.0, 1000.0);
    let late = |name| count(&s, name, 3000.0, 4000.0);
    assert!(early("stays") > 20 && late("stays") > 20);
    assert!(early("fades") > 5 && late("fades") == 0);
    // When the bend ends, it's as if it bent the other way.
    assert_eq!(count(&s, "after", 0.0, 4000.0), 0);
    assert!(count(&s, "after", 4000.0, 6000.0) > 5);
}

/// A loop: neurons along the body feel the bend ahead of them, and drive the muscles where they are.
fn worm() -> String {
    let mut populations = String::new();
    let mut connections = String::new();
    for (side, y) in [("back", 20), ("belly", -20)] {
        populations += &format!(
            "(name={side}, type=still, muscle=(side={side}), count=20, line=(from=[0, {y}, 0], to=[1000, {y}, 0])),
             (name={side}_motor, type=still, stretch=[(side={side}, strength=2 mV/ms, ahead=200 µm, fade_time=2 s)], count=20,
                line=(from=[0, {y}, 9], to=[1000, {y}, 9])),"
        );
        connections += &format!("(from={side}_motor, to={side}, pattern=one_to_one, weight=12),");
    }
    format!(
        "(body=(), neuron_types=[(name=still, membrane_noise=0 mV, decay_time=50 ms)],
        populations=[{populations}], connections=[{connections}])"
    )
}

/// The worm with a rhythm at its head, and noise everywhere.
fn crawling(how: How) -> (Runtime, Network) {
    let (mut rt, net) = network(&worm(), how);
    for k in 0..6 {
        let at = 500.0 * f64::from(k);
        let side = if k % 2 == 0 { "back_motor" } else { "belly_motor" };
        for i in 0..3 {
            drive(&mut rt, &net, &format!("{side}-{i}"), at, at + 400.0);
        }
    }
    rt.spawn(PoissonInput {
        rate_hz: 2000.0,
        targets: net.matching(|name| name.contains("motor")),
        mv: 2.0,
        delay: SimDuration::from_millis(1),
        start: SimTime::ZERO,
        until: SimTime::MAX,
    });
    (rt, net)
}

#[test]
fn it_is_the_same_on_any_number_of_threads_and_wherever_runs_stop() {
    for step_us in [0, 100] {
        let run = |shards, stops: &[f64]| {
            let (mut rt, net) = crawling(How {
                step_us,
                shards,
                ..EXACT
            });
            for &stop in stops {
                rt.run_until(ms(stop));
            }
            assert_eq!(rt.stats().lookahead_violations, 0);
            spikes(&mut rt, &net)
        };
        let one = run(1, &[1500.0]);
        assert!(count(&one, "back_motor-10", 0.0, 1500.0) > 3, "it gets to the middle");
        assert!(run(1, &[0.3, 7.77, 801.0, 1500.0]) == one);
        assert!(run(3, &[1500.0]) == one);
        assert!(run(4, &[333.3, 1500.0]) == one);
    }
}

#[test]
fn a_saved_body_goes_on_as_it_would_have() {
    let codec = snapshot_codec();
    let (mut rt, net) = crawling(EXACT);
    rt.run_until(ms(700.5));
    spikes(&mut rt, &net);
    let saved: Snapshot = rt.snapshot(&codec).unwrap();
    rt.run_until(ms(1500.0));
    let on = spikes(&mut rt, &net);
    assert!(on.len() > 500, "{}", on.len());
    for shards in [1, 3] {
        let (mut rt, net) = crawling(How { shards, ..EXACT });
        rt.restore(&codec, &saved).unwrap();
        rt.run_until(ms(1500.0));
        assert!(spikes(&mut rt, &net) == on, "{shards} shards");
    }
}

/// How often the bend is worked out isn't part of the model.
#[test]
fn the_tick_makes_no_difference_to_speak_of() {
    let spikes_with = |tick_ms, step_us| {
        let (mut rt, net) = crawling(How {
            tick_ms,
            step_us,
            ..EXACT
        });
        rt.run_until(ms(3000.0));
        let s = spikes(&mut rt, &net);
        // (The rear half, which only gets what comes from the front, and noise.)
        s.iter()
            .filter(|(_, n)| n.contains("motor-1"))
            .filter(|(_, n)| n.len() > "back_motor-1".len())
            .count() as f64
    };
    let usual = spikes_with(1.0, 0);
    assert!(usual > 300.0, "{usual}");
    for (tick_ms, step_us) in [(0.5, 0), (5.0, 0), (1.0, 100)] {
        let other = spikes_with(tick_ms, step_us);
        assert!(
            (other / usual - 1.0).abs() < 0.1,
            "{tick_ms} ms, {step_us} µs: {other}, usually {usual}"
        );
    }
}

/// A body that nothing feels isn't simulated, and nor is one that is felt with a strength of 0.
#[test]
fn a_body_that_does_nothing_changes_nothing() {
    let run = |text: &str| {
        let (mut rt, net) = network(text, EXACT);
        drive(&mut rt, &net, "back", 0.0, 1000.0);
        rt.spawn(PoissonInput {
            rate_hz: 2000.0,
            targets: net.matching(|_| true),
            mv: 4.0,
            delay: SimDuration::from_millis(1),
            start: SimTime::ZERO,
            until: SimTime::MAX,
        });
        rt.run_until(ms(1000.0));
        let handled = rt.stats().delivered;
        (spikes(&mut rt, &net), handled)
    };
    let without = run(&text("(name=x, @)"));
    let muted = run(&text(
        "(name=x, stretch=[(side=back, strength=0 mV/ms, ahead=100 µm)], @)",
    ));
    assert!(without.0.len() > 100);
    assert!(muted == without);
    let no_body = text("(name=x, @)")
        .replace("body=(),", "")
        .replace("muscle=(side=back), ", "")
        .replace("muscle=(side=belly), ", "");
    assert!(run(&no_body) == without);
}

/// The engine's bend and the app's (`apps/spikes-ui/src/body.ts`) for the same spikes, recorded for the app's test
/// (`test/body.test.ts`). To record it anew: `UPDATE_GOLDEN=1 cargo test -p spikes-network --test body`.
#[test]
fn the_app_bends_the_body_the_same_way() {
    let text = "(shape=(tube=(points=[[0, 0, 0], [300, 80, 0], [700, -60, 20]], radius=150)),
        body=(pull_time=120 ms, follow_time=60 ms, full_difference=20 Hz, most_bend=9 rad),
        neurons=[(name=strong, muscle=(side=back, strength=2.5), position=[420, 60, 10]),
            (name=x, stretch=[(side=back, strength=1 mV/ms, ahead=9 µm)], position=[1, 0, 0])],
        populations=[
            (name=back, muscle=(side=back), count=9, line=(from=[20, 25, 0], to=[690, -30, 20])),
            (name=belly, muscle=(side=belly), count=7, line=(from=[40, -20, 0], to=[640, -70, 15]))])";
    let (_, net) = network(text, EXACT);
    let description = spikes_dna::parse(text).unwrap();
    let Some(spikes_dna::Shape::Tube(tube)) = &description.shape else {
        unreachable!()
    };
    let mut body = Body::of(&description, |i| net.ids.at(i), SimDuration::from_millis(1))
        .expect("it's felt")
        .bend()
        .clone();
    // Spikes at times from nowhere in particular, more of the back's in front and of the belly's behind.
    let mut spiked: Vec<(u32, f64)> = Vec::new();
    for k in 0..400_u32 {
        let muscle = [2 + k * 7 % 9, 11 + k * 5 % 7, 0, 2 + k % 3, 14 + k % 3][k as usize % 5];
        spiked.push((muscle, 0.5 + f64::from(k) * 1.37 + f64::from(k * k % 11) * 0.09));
    }
    spiked.sort_by(|a, b| a.1.total_cmp(&b.1));
    let order: Vec<u32> = (description.body.as_ref().unwrap().muscles.iter())
        .flat_map(|m| m.neurons.iter().collect::<Vec<_>>())
        .collect();
    let mut now = 0.0;
    let mut rest = spiked.iter().peekable();
    let mut bends: Vec<Value> = Vec::new();
    for tick in 1..=600 {
        let end = f64::from(tick);
        while let Some(&&(neuron, at)) = rest.peek().filter(|s| s.1 <= end) {
            let muscle = order.iter().position(|&n| n == neuron).unwrap();
            body.pull(muscle as u32, at - now);
            rest.next();
        }
        body.pass(1.0);
        now = end;
        if tick % 100 == 0 {
            let rounded: Vec<f64> = body.sections().iter().map(|b| (b * 1e6).round() / 1e6).collect();
            assert_eq!(rounded.len(), SECTIONS);
            bends.push(json!({ "ms": tick, "bend": rounded }));
        }
    }
    let muscles = |side: spikes_dna::BodySide| -> Vec<Value> {
        let own = description
            .body
            .as_ref()
            .unwrap()
            .muscles
            .iter()
            .filter(|m| m.side == side);
        own.flat_map(|m| m.neurons.iter().map(|i| (i, m.strength)).collect::<Vec<_>>())
            .map(|(i, strength)| {
                let position = description.neurons.get(i as usize).unwrap().location_um();
                json!({ "index": i, "position": position, "strength": strength })
            })
            .collect()
    };
    let value = json!({
        "shape": {
            "points": tube.line().iter().map(|p| p.0).collect::<Vec<_>>(),
            "radii": tube.line().iter().map(|p| p.1).collect::<Vec<_>>(),
        },
        "motion": { "pullMs": 120, "followMs": 60, "fullDifferenceHz": 20, "mostBend": 9 },
        "back": muscles(spikes_dna::BodySide::Back),
        "belly": muscles(spikes_dna::BodySide::Belly),
        "spikes": spiked,
        "bends": bends,
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/spikes-ui/test/fixtures/body-parity.json");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, serde_json::to_string(&value).unwrap() + "\n").unwrap();
    }
    let recorded: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for (now, then) in value["bends"]
        .as_array()
        .unwrap()
        .iter()
        .zip(recorded["bends"].as_array().unwrap())
    {
        for (a, b) in now["bend"]
            .as_array()
            .unwrap()
            .iter()
            .zip(then["bend"].as_array().unwrap())
        {
            assert!((a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-5, "{a} {b}");
        }
    }
}
