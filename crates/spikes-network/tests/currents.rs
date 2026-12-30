//! Slow synaptic currents in a running network: the threshold crossing they cause between events is scheduled as
//! a wake-up.

use spikes_network::{BuildOptions, NeuronActor, NeuronMsg, Runtime, build};
use tempo_runtime::{RuntimeConfig, SimDuration, SimTime};

fn ms(v: f64) -> SimTime {
    SimTime::from_start(SimDuration::from_millis_f64(v))
}

/// `pre` fires once (at 2 ms, its rise); the signal reaches `post` 5 ms later through a synapse of weight 100,
/// slow or not. Returns when `post` first fired (to 0.1 ms) and how many times it fired in 200 ms.
fn post_fires(current: &str) -> (Option<f64>, u64) {
    let text = format!(
        "(
neurons=[
    (name=pre, threshold=5 mV, membrane_noise=0 mV, position=[0, 0, 0]),
    (name=post, threshold=10 mV, decay_time=20 ms, refractory_period=5 ms, membrane_noise=0 mV, position=[0, 0, 0]),
],
connections=[(from=pre, to=post, weight=100, delay=5 ms{current})],
)"
    );
    let mut rt = Runtime::new(RuntimeConfig {
        seed: 1,
        shards: 1,
        ..RuntimeConfig::default()
    });
    let description = spikes_dna::parse(&text).unwrap();
    let net = build(&mut rt, &description, &BuildOptions::default());
    let (pre, post) = (net.neuron("pre").unwrap(), net.neuron("post").unwrap());
    rt.inject(pre.id(), ms(0.0), NeuronMsg::External { mv: 10.0 }.into());
    let mut first = None;
    for step in 1..=2000 {
        rt.run_until(ms(f64::from(step) * 0.1));
        let actor = rt.actor::<NeuronActor>(post.id()).unwrap();
        if first.is_none() && actor.state.spikes > 0 {
            first = actor.state.last_fire.map(|t| t.since_start().as_millis_f64());
        }
    }
    (first, rt.actor::<NeuronActor>(post.id()).unwrap().state.spikes)
}

#[test]
fn a_slow_synapse_fires_its_target_later_and_for_longer() {
    let (fast, once) = post_fires("");
    let fast = fast.expect("a 100 mV jump fires at once");
    assert_eq!(once, 1);
    let (slow, burst) = post_fires(", current=(time=100 ms)");
    let slow = slow.expect("the slow current carries it over threshold later");
    // The current reaches 10 mV 15.8 ms after it arrives (25·(e^(−t/100) − e^(−t/20)) = 10), and keeps driving the
    // neuron after it fires: a short burst, like an NMDA plateau.
    assert!((slow - fast - 15.8).abs() < 0.2, "fast {fast} ms, slow {slow} ms");
    assert!(burst > 1, "{burst}");
    // Gated shut at rest, the same charge does nothing.
    assert_eq!(
        post_fires(", current=(time=100 ms, half_activation=8 mV, slope=1 mV)"),
        (None, 0)
    );
}
