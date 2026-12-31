//! The long help for every key of the description language (the editor shows it on hover, under the key's one-line
//! [`Key::doc`](crate::schema::Key)): what it does, how it changes the network, equations, limits, when it's needed
//! and when it's ignored. Keyed by the record that defines the key (a population's `threshold` is
//! `neuronSettings.threshold`). Markdown, written for readers who know neurons but not this code.
//!
//! Each entry follows the same shape: for a key named for a term of art (potentiation, refractory period, eligibility
//! trace, …), first the term in bold and what it is, in neuroscience; then what the setting is for and what changing
//! it does, in plain words; then, where it helps, the equation (on its own line, symbols explained); then short
//! labeled notes — **Values**, **Ignored**, **Tip**, **Note**.
//!
//! Every key has an entry (a test checks), so a new key can't go undocumented. Keep the text true to the model:
//! the equations are the ones `spikes-model` computes.

/// `(record, key, details)`.
pub static DETAILS: &[(&str, &str, &str)] = &[
    // ----- the network -----
    (
        "network",
        "defaults",
        r"Which values neurons get for the settings they leave out.

| Setting | `v1` | `cortical` |
| --- | --- | --- |
| `decay_time` | 250 ms | 20 ms |
| `refractory_period` | 20 ms | 2 ms |
| `relative_refractoriness` | 0.08 | 0 (none) |
| `rise_time` | 2 ms | 0 (none) |
| `membrane_noise` | 0.1 mV | 0 (none) |

`v1` keeps the original simulator's defaults, so older descriptions run as they always have. `cortical` uses
time scales closer to cortical neurons and leaves out the mechanisms you didn't ask for: there is no hidden noise,
rise delay or refractoriness kernel, so what a description says is what the neurons do.

**Tip:** for a new network, use `defaults=cortical` and give anything else you need explicitly.

**Values:** `v1` (default) or `cortical`. Every other default is the same in both.",
    ),
    (
        "network",
        "nodes",
        r"The other machines this network can run on, by name. Naming them here lets you pin neurons, populations and sets to them with `node=` (for example, keep the sensor neurons on the machine the sensors are attached to).

You only give names here. Which machine each name means is set in **Settings → Cluster**, so the same file works on different clusters.

**Note:** on the engine alone, pins to other nodes are dropped (the Deployment page says so). On a cluster, a pin to a node that no agent is named refuses the build. `main` is the engine itself and can't be declared.",
    ),
    (
        "network",
        "neuron_types",
        r"Reusable sets of neuron settings. Define a type once (say `pyramidal` or `fast_inhibitory`), then give neurons and populations `type=` instead of repeating the same settings.

A neuron or population can still override any setting of its type. A type can build on another with `extends`.

**Note:** an override replaces the whole key. Writing `resonance=(frequency=20 Hz, …)` on a neuron replaces the type's entire `resonance`, so give every field you need.",
    ),
    (
        "network",
        "synapse_types",
        r"Reusable sets of synapse settings (weight, delay, learning, limits, …). Connections use one with `type=` and can override any of its settings. A type can build on another with `extends`.

**Note:** every connection needs a `weight`, from the connection or its type. An override replaces the whole key (a connection's `limits=(…)` replaces the type's `limits`).",
    ),
    (
        "network",
        "neurons",
        r"Neurons defined one at a time, each with its own name and position. Use this for a handful of special neurons; use `populations` for groups.

A network needs at least one neuron here or in `populations`. Neurons are numbered in the order written: these first, then each population's.",
    ),
    (
        "network",
        "populations",
        r"Groups of neurons that share settings, placed in one go: at listed points, at random in a box or ball, on a grid, along a line or around a ring.

Neurons are named `<name>-0`, `<name>-1`, … and the population's name stands for all of them in connections and sets.",
    ),
    (
        "network",
        "sets",
        r"Named groups of neurons that can mix populations and single neurons. Use them to connect groups that aren't a single population, or to pin a group to a machine.

**Note:** sets are read in order, so a set can include only sets defined above it.",
    ),
    (
        "network",
        "connections",
        r"The wiring: each connection makes synapses from some neurons (`from`) to others (`to`) by a pattern, with the synapse settings given (or taken from a synapse type).

**Note:** random weights and random patterns come from the Run page's seed. The same seed builds exactly the same network, however many shards or machines run it. Moving a connection to another place in the list changes its random draws. Two connections between the same pair of neurons make two separate synapses.",
    ),
    (
        "network",
        "learning_rules",
        r"Spike-timing-dependent plasticity (STDP) rules, so synapses can strengthen or weaken with use. Define a rule here and give synapses `learning=<name>`. Without one, synapses don't learn (`flat`, built in).",
    ),
    (
        "network",
        "stickiness",
        r"**Synaptic consolidation:** the process by which a synapse's learned change becomes stable over time, so that it resists fading. Stickiness is a simple model of it.

Functions that protect learned weights from fading. A synapse with `decay` slowly returns to its equilibrium weight; stickiness slows that return for synapses left alone for a long time. Give synapses `stickiness=<name>`. `none` is built in and is the default.",
    ),
    (
        "network",
        "modulators",
        r"**Neuromodulator:** a chemical, such as dopamine, acetylcholine, serotonin or noradrenaline, that a few neurons release to many others at once, and that changes how those neurons behave (their excitability, or how they learn) rather than making them fire directly.

Neuromodulators such as dopamine or acetylcholine. Neurons that `releases` one send it out when they spike; it spreads through space and fades; neurons with `receptors` for it change how they respond (more or less excitable, faster or slower learning, reward-driven learning).

**Note:** nothing is simulated on a clock. Each release reaches each neuron at a computed time and then fades exponentially. Releases are remembered for 60 s (or 20 clearance times, if longer).",
    ),
    (
        "network",
        "shape",
        r"A shape that the network has to fit in, such as a tube around a worm's curved body. The 3D view draws it, see-through, around the neurons.

A neuron outside it is an error, which says which neuron, where it is and how far outside.

Connections stay inside it too. Each takes the shortest way there is: a straight line where that fits, and otherwise around the bend, along the inner wall. The length of that way sets the connection's delay (`length / conduction_speed`) and is what a connection's `within` limits.

**Note:** it doesn't move neurons or place them. Modulators spread straight, through the wall. The 3D view draws the ways they take: point at one for its length and delay.

**Ignored:** when absent, neurons may be anywhere.",
    ),
    (
        "network",
        "body",
        r"A body that bends as the network's muscles pull, such as a worm's. Its muscles are the neurons with a `muscle` setting. `body=()` takes every default.

At each place, it bends toward the side whose muscles fire more. The body chart and the 3D view draw it.

**Note:** it's for drawing only. The bend doesn't change the neurons' positions or their connections, and no neuron feels it.

**Values:** needs muscles on both sides. The other way around, muscles need a `body`.",
    ),
    (
        "body",
        "pull_time",
        r"Each spike of a muscle is a twitch: a pull that fades with this time constant. So a muscle that keeps firing pulls about as hard as its rate over the last `pull_time`.

**Values:** above 0.",
    ),
    (
        "body",
        "follow_time",
        r"The body doesn't jump to where its muscles pull it: it comes closer with this time constant. A longer one makes it slower and smooths out quick changes.

**Values:** above 0.",
    ),
    (
        "body",
        "full_difference",
        r"The body bends by the difference between the sides' rates at each place, `most_bend × tanh(difference / full_difference)`. So at this difference it bends about 3/4 of the most it can, and never more than that. A lower one makes it bend more easily.

**Values:** above 0.",
    ),
    (
        "body",
        "most_bend",
        r"How far the body can bend, in all from one end to the other: with `6.28 rad` (or `360 deg`), a body whose back pulls as hard as it can along its whole length rolls up into a full circle. One that bends one way in front and the other way behind bends each part by its share.

**Values:** above 0.",
    ),
    (
        "neuronSettings",
        "muscle",
        r"Makes the neuron one of the muscles of the network's `body`: `muscle=(side=back)`. It fires like any other neuron, and each of its spikes also pulls the body toward its side, near where it is.

Where a muscle is along the body follows from its position: along the network's `shape`, if it has one, and otherwise along the longest side of the space that the muscles take up.

**Tip:** give it to a neuron type for each side, and the muscles their side's type.

**Ignored:** for the simulation, unless neurons feel the body bend (`stretch`). Otherwise it's for drawing the body only.",
    ),
    (
        "muscle",
        "side",
        r"A body bends toward the side whose muscles pull harder: with `back`, the ends come up and with `belly`, down. In the body chart, the back is at the top.",
    ),
    (
        "muscle",
        "strength",
        r"How strongly each of its spikes pulls, times the usual: a muscle with 2 pulls as hard as one with 1 that fires twice as fast.

**Values:** above 0.",
    ),
    (
        "neuronSettings",
        "touch",
        r"Makes the neuron feel a touch on the network's `body`: `touch=(ahead=200 µm)` feels it from the neuron's own place to 200 µm toward the head. In the 3D view of the Run page, switch **Touch** on and press the mouse on the body: as long as you hold it, the neurons that feel that place get input.

A neuron feels its stretch all the way around the body, whichever side is touched. Its own place along the body follows from its position, like a muscle's.

**Values:** needs a `body`, and `ahead` or `behind`.

**Ignored:** for the simulation, until you touch the body.",
    ),
    (
        "touch",
        "ahead",
        r"Along the body's center line, from the neuron's own place toward where the body starts: the first point of the network's `shape`, or without a shape, the end with the lowest coordinate. For a worm, start with the head.

**Values:** 0 or more. It may reach beyond the body's end.",
    ),
    (
        "touch",
        "behind",
        r"As `ahead`, but the other way: toward the last point of the network's `shape`.

**Values:** 0 or more.",
    ),
    (
        "touch",
        "rate",
        r"While the neuron is touched, it gets inputs at random times (a Poisson process), this many a second on average, in simulated time.

**Values:** above 0.",
    ),
    (
        "touch",
        "input",
        r"How far each input moves the membrane potential up, as with an input file's `mv`.

**Values:** above 0.",
    ),
    (
        "neuronSettings",
        "stretch",
        r"Makes the neuron feel the network's `body` bend: with `stretch=[(side=back, strength=1 mV/ms, ahead=200 µm)]`, it's excited while the body bends toward the back between the neuron's own place and 200 µm toward the head, and inhibited while it bends toward the belly there.

So the muscles' spikes bend the body, and the bend acts on the neurons, which may drive the muscles. That's how a wave can travel along a body: each part follows the one ahead of it.

It's a list, so a neuron can feel several stretches, each with its own strength. They add up. Its own place along the body follows from its position, like a muscle's.

**Values:** needs a `body`.",
    ),
    (
        "stretch",
        "side",
        r"Bent toward this side, the body excites the neuron; bent toward the other side, it inhibits it as much.",
    ),
    (
        "stretch",
        "strength",
        r"The drive when the whole stretch bends the most it can (the body's `most_bend`); with half that bend, it's half. The neuron gets it as many small inputs, one a millisecond: `1 mV/ms` adds 1 mV each.

**Example:** a neuron whose potential decays with `decay_time=50 ms` settles about 50 mV higher with a steady `1 mV/ms`, if it doesn't fire before that.

**Values:** 0 or more. With 0 the neuron feels nothing, and the simulation is the same as without the `stretch`.",
    ),
    (
        "stretch",
        "ahead",
        r"Along the body's center line, from the neuron's own place toward where the body starts: the first point of the network's `shape`, or without a shape, the end with the lowest coordinate. The neuron feels the bend averaged over the stretch.

**Values:** 0 or more, and `ahead` or `behind` above 0. Where it reaches beyond the first or last muscle, only the part between them counts.",
    ),
    (
        "stretch",
        "behind",
        r"As `ahead`, but the other way: toward the last point of the network's `shape`.

**Values:** 0 or more.",
    ),
    (
        "stretch",
        "fade_time",
        r"With it, the neuron feels how much the bend differs from what it has been lately: a bend that stays is felt less and less, and when it ends, the neuron feels the opposite for a while. Without it, a bend is felt for as long as it lasts.

**Values:** above 0. Seconds, for a body that swings about once a second.",
    ),
    (
        "neuronSettings",
        "background",
        r"Input from outside the network that belongs to the neuron, not to an input file: with `background=[(rate=1000 Hz, input=0.3 mV)]`, each neuron gets 0.3 mV about 1,000 times a second, at random times of its own, from the start of every run. That can keep it firing at rest, so that others can quiet it.

It's a list, so a neuron can have several, such as one that excites and one that inhibits. They add up, also with a run's inputs.

**Example:** with `decay_time=50 ms`, 1,000 Hz of 0.3 mV is a push of 1000 × 0.3 × 0.05 = 15 mV on average. With a threshold of 10 mV the neuron fires about 17 times a second.",
    ),
    (
        "background",
        "rate",
        r"The mean rate of a Poisson process, in simulated time. Each neuron has its own.

**Tip:** many small inputs make a neuron fire more regularly than a few large ones with the same average push (`rate` × `input` × `decay_time`), but take longer to compute.

**Values:** above 0.",
    ),
    (
        "background",
        "input",
        r"How far each input moves the membrane potential, as with an input file's `mv`.

**Values:** not 0. Below 0, it inhibits.",
    ),
    (
        "shape",
        "tube",
        r#"A tube around a center line: `tube=(points=[…], radius=…)`, or with formulas, `tube=(x="600*s", y="60*sin(2*pi*s)", radius=30)`. It is every point within `radius` of the line, so its ends are round and reach `radius` beyond the first and last point."#,
    ),
    (
        "tube",
        "points",
        r"Points that the tube's center line goes through, in order from one end to the other, each written like any position. Between them the line is a smooth curve, so a few points are enough for a gentle bend; add more where it bends sharply.

**Values:** at least two, with no point given twice in a row. Not with `x`, `y` or `z`.",
    ),
    (
        "tube",
        "x",
        r#"How `x` changes along the tube's center line. A formula in double quotes, of `s`, which goes from 0 at one end of the tube to 1 at the other. It gives µm. For example, a body that is 600 µm long and waves once: `x="600*s", y="60*sin(2*pi*s)"`.

**In a formula:**

- `s` and `pi`, numbers, `+ - * / % ^` (power) and parentheses
- `sin cos tan exp log sqrt abs floor ceil round step min max pow clamp pulse` (angles are in radians)
- `s < 0.5 ? a : b`: one of two, with `< <= > >= == !=`

**Values:** a formula, or one length (with a unit, if you like). At least one of `x`, `y` and `z` has to change with `s`. Not with `points`."#,
    ),
    (
        "tube",
        "y",
        r#"How `y` changes along the tube's center line: a formula of `s` in double quotes, as for `x`, or one length. For example `"60*sin(2*pi*s)"`."#,
    ),
    (
        "tube",
        "z",
        r#"How `z` changes along the tube's center line: a formula of `s` in double quotes, as for `x`, or one length. For example `"20*cos(2*pi*s)"`."#,
    ),
    (
        "tube",
        "radius",
        r#"How far the tube reaches from its center line, in µm. One length makes it equally wide everywhere. A list, with a length for each of `points`, makes it narrower or wider along the way (`radius=[15, 40, 40, 10]`); between two points it changes evenly. With `x`, `y` and `z`, it can be a formula of `s` too: `"40*sin(pi*s)^0.3"` narrows toward both ends.

**Values:** positive (a formula may be 0 in places)."#,
    ),
    (
        "network",
        "wiring",
        r"What seeds the random draws that build the network: each connection's random weights, and which senders a random pattern (`fan_in`, `random`) picks for each receiving neuron.

- `by_position` (default): the connection's place in `connections` and the receiving neuron's place among all the neurons. Adding a neuron to `neurons`, a population above others or a connection above others renumbers the rest, so their synapses are drawn again: a different network.
- `by_name`: the connection's senders, receivers (by name), pattern, `within` and `autapses`, and the receiving neuron's name. Adding neurons or connections leaves every other connection's synapses and weights as they were, so weights saved from a run still fit (see the CLI's `--load-weights`).

**Note:** the seed (Run page, or `--seed`) still applies either way. Switching between the two builds a different network from the same seed. Changing a connection's senders, receivers or pattern draws that connection again under either setting; changing only its synapse settings doesn't change which synapses it makes.",
    ),
    (
        "network",
        "placement",
        r"How the network's neurons are divided among the threads and machines that run it, and how `random` places them.

- `by_neuron` (default): each neuron counts for itself, so the parts are as compact as possible. Every machine knows the place of every neuron. That is best up to about a million neurons.
- `by_area`: the network is divided into patches of neurons that are close together, and each machine gets an area. It works out the neurons in that area and near it from the description, and knows nothing of the others: for networks of 10 million neurons and more, on several machines. A population can then have up to 4 billion neurons.

**Note:** with `by_area`, neurons placed at random in a box (`random=(box=(…))`) are in other places than with `by_neuron`: each one's place follows from its number, and neurons with close numbers are close together. It is a different network, but as good a sample of the same description. Neurons placed in any other way stay where they are. Neurons can't be pinned to a machine (`node`): give the machines different shares instead.",
    ),
    (
        "network",
        "time_step",
        r"**Time grid:** instead of taking each neuron through one signal at a time, whenever it comes, the engine takes all neurons through a short step of time together, then through the next.

Without `time_step`, every signal counts at its exact time. That is best for small networks and quiet ones, and for studying timing. In a large network where all neurons are active, the processor then spends most of its time waiting for memory: with a time grid it computes many neurons and synapses at once, several times as fast.

**What changes:** a signal counts from the beginning of the step it comes in, delays are rounded to whole steps, and a neuron fires at most once a step. Spikes come up to about a step earlier or later than they would, so a run isn't the same spike by spike. Rates stay the same to a percent or two with steps of 0.1 ms. Where neurons fire hundreds of times a second, as in a seizure, they can differ by several percent. Compare with a run without `time_step` when it matters.

**On the Run page:** **Time step** builds the network with another one, or with none, without changing the file.

**Values:** 0.02 ms to 1 ms. 0.1 ms is usual. It should be well below the shortest delay and the refractory period.

**Note:** not everything can be computed on a grid yet. Networks with resonators, bistable neurons, `membrane_noise`, neuromodulators, weight decay, weight noise, normalization, `stdp_alpha`, `stdp_mu`, connections shorter than a step, or refractory periods shorter than the rise time and two steps run as if there were no `time_step`. The engine says so, and why.",
    ),
    // ----- nodes -----
    (
        "node",
        "name",
        r"The name used in `node=` to pin neurons to this machine. The table in Settings → Cluster gives the name to an actual machine.

**Values:** any name except `main`, which is the engine itself.",
    ),
    // ----- neuron settings -----
    (
        "neuronSettings",
        "dynamics",
        r"**Neuron dynamics:** how a neuron's membrane potential changes between spikes. An *integrator* adds up its inputs and leaks back toward rest, so it fires when enough input arrives close together; a *resonator*'s potential oscillates after an input, so it responds best to inputs at a particular frequency. A *monostable* neuron has one stable state, rest, and fires once each time it reaches the threshold; a *bistable* one also has a state of steady firing that it can be switched into and out of.

Integrators add up their inputs; resonators respond to their rhythm. Monostable neurons fire once when they reach the threshold; bistable ones switch into steady firing.

- `monostable_integrator` (default): the classic leaky integrate-and-fire neuron. Inputs add up and leak away (`decay_time`); reaching `threshold` fires one spike and resets it.
- `bistable_integrator`: like the above, but reaching `tonic_on_threshold` switches it into **steady firing** at `tonic_rate`, which lasts until its potential has leaked below `tonic_off_threshold`. A memory of a strong input.
- `monostable_resonator`: its potential rings at a frequency (`resonance`) as it fades. Inputs that arrive in step with the ringing build up; out-of-step inputs cancel. So it responds to input *rhythms*, not just input strength.
- `bistable_resonator`: a resonator that, once it fires, keeps firing once per cycle until a well-timed input knocks it back to rest.

**Ignored:** settings that don't belong to the chosen dynamics are ignored: `threshold` for bistable integrators; `resonance` for integrators; `decay_time` and `rise_time` for resonators; the `tonic_*` settings for everything but bistable integrators.",
    ),
    (
        "neuronSettings",
        "inhibitory",
        r"**Inhibitory neuron:** a neuron whose spikes make the neurons it connects to less likely to fire (in the brain, mostly by releasing the neurotransmitter GABA), as opposed to an excitatory neuron, whose spikes push them toward firing.

Makes this neuron's outgoing connections inhibitory: its spikes push the neurons it connects to *away* from firing instead of toward it.

It only sets the default; a connection's `sign=` can override it. It doesn't change how this neuron reacts to its own inputs. In the 3D view, inhibitory neurons have their own color.",
    ),
    (
        "neuronSettings",
        "threshold",
        r"**Firing threshold:** the membrane potential at which a neuron fires an action potential (a spike).

How high the potential must get for the neuron to fire. A higher threshold needs more (or better-timed) input; a lower one makes the neuron fire more easily.

The neuron fires when

`u + η + b + m ≥ θ × g`

- `u`: the membrane potential
- `η`: relative refractoriness, briefly negative after a spike
- `b`: the excitability shift from intrinsic plasticity and homeostasis
- `m`: direct excitation from modulators
- `θ`: this threshold
- `g`: the receptors' threshold gain (1 without modulators)

**Note:** an integrator can only reach the threshold when an input arrives (or a modulator pushes it). A resonator can also cross on its own, as its ringing swings up after an input; that moment is computed exactly.

**Ignored:** for `bistable_integrator`, which uses `tonic_on_threshold`.",
    ),
    (
        "neuronSettings",
        "tonic_on_threshold",
        r"**Tonic firing:** steady, repetitive firing that, once started, keeps going without further input, as opposed to *phasic* firing, a single spike or brief burst in response to an input.

For bistable integrators: the potential that switches the neuron into steady (tonic) firing. It takes the place of `threshold`.

**Note:** the potential can't rise above this value. Extra input while the neuron fires steadily keeps it topped up (prolonging the firing) rather than raising it further.

**Values:** keep it above `tonic_off_threshold`.

**Ignored:** for other dynamics.",
    ),
    (
        "neuronSettings",
        "tonic_off_threshold",
        r"**Tonic firing:** steady, repetitive firing that keeps going without further input (see `tonic_on_threshold`).

For bistable integrators: steady firing stops once the potential has leaked below this value. The lower it is, the longer the neuron keeps firing after its input stops.

Without further input, steady firing lasts about

`decay_time × ln(tonic_on_threshold / tonic_off_threshold)`

- `ln`: the natural logarithm. With the defaults (15 mV and 10 mV, 250 ms), about 100 ms.

**Note:** the potential keeps leaking during steady firing, and inputs still add to it, so ongoing input extends the firing. The check happens at each steady spike.

**Values:** keep it below `tonic_on_threshold`. At or above it, firing stops after one spike.

**Ignored:** for other dynamics.",
    ),
    (
        "neuronSettings",
        "tonic_rate",
        r"**Tonic firing:** steady, repetitive firing that keeps going without further input (see `tonic_on_threshold`).

For bistable integrators: how fast the neuron fires while firing steadily, one spike every `1 / tonic_rate` (10 Hz: every 100 ms).

**Note:** steady spikes ignore the refractory period and the rise time.

**Values:** must be positive.

**Ignored:** for other dynamics. A bistable resonator fires once per resonance cycle instead.",
    ),
    (
        "neuronSettings",
        "refractory_period",
        r"**Absolute refractory period:** the brief time after a spike during which a neuron can't fire again, however strong its input, while the ion channels that make the spike recover.

A dead time after each spike, during which the neuron can't fire again. It caps how fast the neuron can fire (20 ms: at most about 50 Hz).

**Note:** input that arrives during this time is **lost**, not saved for later. Integrators are held at `resting_potential`; resonators keep ringing but ignore inputs. Signals arriving then still count for learning (STDP depression). Afterwards, `relative_refractoriness` makes firing harder for a little longer.

**Values:** 0 turns it off. Steady (tonic) firing ignores it.",
    ),
    (
        "neuronSettings",
        "relative_refractoriness",
        r"**Relative refractory period:** the time just after the absolute refractory period during which a neuron can fire again, but only with stronger input than usual, because its membrane is still recovering from the spike.

Makes the neuron harder to fire just after the refractory period ends, easing off over time. It softens the hard cut-off of the refractory period.

A term is added to the potential when it's compared with the threshold:

`η(s) = −η₀ / s`

- `η₀`: this setting (1 µWb is 1 mV·ms)
- `s`: milliseconds since the refractory period ended

With the default 0.08 µWb, firing needs 0.08 mV more 1 ms after the refractory period, and 0.008 mV more after 10 ms. Small unless you raise it.

**Values:** 0 turns it off.",
    ),
    (
        "neuronSettings",
        "leak_reversal",
        r"**Leak reversal potential:** the potential the membrane relaxes to without input, set by the ion channels that are always open.

Integrators relax toward this value with `decay_time`. A new neuron starts here (or at `resting_potential`, if that is higher).

Without it, integrators relax toward 0 mV and start at `resting_potential`, as in the original simulator. To model a cortical neuron, give a leak reversal, a threshold above it and a `resting_potential` well below it, so that `resting_potential` is only a safety floor: for example `leak_reversal=-65 mV, threshold=-50 mV, reset_potential=-70 mV, resting_potential=-90 mV`.

**Only for** integrators. **Values:** default: none (0 mV).",
    ),
    (
        "neuronSettings",
        "reset_potential",
        r"**Reset potential:** where the membrane potential goes right after a spike.

After a spike, and during the `refractory_period`, the potential is held here.

**Values:** not below `resting_potential`, and best a few mV below `threshold`: a neuron that is reset to its threshold can fire again as soon as the refractory period ends. Default: `resting_potential`.",
    ),
    (
        "neuronSettings",
        "excitatory_reversal",
        r"**Excitatory reversal potential:** the potential at which excitatory (glutamate) receptor channels pass no net current, about 0 mV.

Makes excitatory input conductance-like: an input that raises the potential by `w` at the leak reversal raises it by

`w × (E − u) / (E − E_L)`

at potential `u`, where `E` is this setting and `E_L` the `leak_reversal`. Inputs shrink as the potential nears `E`, and never carry it past `E`. This is the exact effect of a brief conductance pulse. A slow (`current`) synapse takes the driving force when the signal arrives and keeps it for the current's course.

Weights keep their meaning: the jump at rest.

**Only for** integrators. **Values:** above the leak reversal. Default: none (current-based input).",
    ),
    (
        "neuronSettings",
        "inhibitory_reversal",
        r"**Inhibitory reversal potential:** the potential at which inhibitory (GABA-A) receptor channels pass no net current, about −70 mV.

Makes inhibitory input conductance-like: an input that lowers the potential by `w` at the leak reversal changes it by

`−w × (E − u) / (E − E_L)`

at potential `u`, where `E` is this setting and `E_L` the `leak_reversal`. Inhibition fades as the potential nears `E`, does nothing at `E`, and pushes the potential up below it, as shunting inhibition does. A pulse never carries the potential past `E`.

**Only for** integrators. **Values:** below the leak reversal. Default: none (current-based input).",
    ),
    (
        "neuronSettings",
        "resting_potential",
        r"**Resting potential:** the membrane potential of a neuron that isn't receiving input: the level its potential settles back to.

Where the potential goes after a spike, and (for integrators) the lowest it can go.

**Note:** unless `leak_reversal` is given, integrators leak toward **0 mV**, not toward this value, and reset here (unless `reset_potential` is given). With a negative resting potential, inhibition can pull the neuron below 0 down to this floor, so it then needs extra input to recover. With a positive one, the potential never drops below it. During the refractory period an integrator is held here. The floor is applied when something happens to the neuron (an input, a wake-up), not continuously, so with slow `current` synapses or modulators the potential can dip below it between events.

Resonators reset here after a spike, but their ringing isn't limited by it.",
    ),
    (
        "neuronSettings",
        "decay_time",
        r"**Membrane time constant (τ):** how quickly a neuron's membrane potential leaks back toward rest after an input. In a real neuron it's set by the membrane's resistance and capacitance.

How quickly an integrator forgets its input: the membrane time constant τ. With a long τ, inputs spread out in time still add up; with a short one, only inputs that arrive close together can make the neuron fire, so it acts as a coincidence detector.

Between inputs the potential leaks toward 0 mV:

`u(t + Δ) = u(t) × e^(−Δ/τ)`

- `u(t)`: the potential at time `t`
- `Δ`: the time since then (until the next input)
- `τ`: this setting, `decay_time`

After τ, about 37% of the potential remains; after 3τ, about 5%.

**Values:** 0 or less means no leak.

**Ignored:** for resonators, which use `resonance.damping_time`.",
    ),
    (
        "neuronSettings",
        "rise_time",
        r"For integrators: a short delay between reaching the threshold and the spike leaving, standing in for the time a real membrane takes to rise. An input that only just tips the neuron over fires it sooner than one that lifts it all the way from rest:

`delay = rise_time × (min(θ, u_after) − u_before) / θ`

- `delay`: how long after the input the spike leaves
- `θ`: the threshold
- `u_before`: the potential just before the input (counting the refractoriness, excitability and modulator terms of the threshold test)
- `u_after`: the potential just after it

**Values:** 0 fires at the moment of the input.

**Ignored:** for resonators, and for steady (tonic) spikes.",
    ),
    (
        "neuronSettings",
        "membrane_noise",
        r"**Membrane noise:** random fluctuation of a neuron's membrane potential. In real neurons it comes from ion channels opening and closing at random, and from background synaptic input.

Random jitter in the potential, so identical neurons don't behave identically and firing isn't perfectly regular.

The noise is an Ornstein–Uhlenbeck process: the potential is kicked at random and the leak pulls it back, so the
spread doesn't grow without limit. Over a long quiet spell it settles at `σ × √(τ / 2 ms)`, where `τ` is the
`membrane_decay`. At each event the potential gets

`σ × √((τ / 2) × (1 − e^(−2Δ/τ)) / 1 ms) × N(0, 1)`

- `σ`: this setting
- `Δ`: milliseconds since the neuron's previous event
- `τ`: the membrane decay time constant in ms
- `N(0, 1)`: a standard normal random number

This is the exact solution, so the result doesn't depend on how often the neuron has events. For short gaps it is
close to `σ × √(Δ / 1 ms) × N(0, 1)`. Resonators, which have no simple leak, use that random-walk form at every gap.

**Note:** noise is added only when something happens to the neuron, so it can't make a quiet integrator fire by itself. The random numbers come from the Run page's seed.

**Values:** 0 turns it off.",
    ),
    (
        "neuronSettings",
        "spike_potential",
        r"**Spike (action potential):** the brief, all-or-nothing electrical pulse a neuron fires when its potential reaches the threshold. It travels along the neuron's axon to the neurons it connects to.

The size of the signal this neuron's spikes send. Each neuron it connects to receives

`sign × weight × spike_potential`

- `sign`: +1 for an excitatory synapse, −1 for an inhibitory one
- `weight`: the synapse's current weight
- `spike_potential`: this setting, on the sending neuron

(scaled by the receiver's modulator gains, if any), after the connection's delay.

**Tip:** with the default 1 mV, a synapse's weight is simply how many mV a spike adds to the receiver.",
    ),
    (
        "neuronSettings",
        "conduction_speed",
        r"**Conduction speed:** how fast an action potential travels along an axon: under 1 m/s in thin axons without myelin, and over 100 m/s in thick, myelinated ones.

How fast this neuron's spikes travel along its axon. Together with the distance to each receiver, it sets how long spikes take to arrive:

`arrival delay = delay + distance / conduction_speed`

- `delay`: the synapse's own delay (0.5 ms by default)
- `distance`: the straight-line distance between the two neurons, or, if the network has a `shape`, the length of the shortest way inside it

At 10 m/s, 100 µm takes 10 µs, small next to the synaptic delay. Slow it down (like unmyelinated axons, around 0.5 m/s) to make distance matter.

**Note:** no connection is faster than the build's minimum delay of 100 µs, which keeps multi-shard runs efficient.

**Values:** must be positive.",
    ),
    (
        "neuronSettings",
        "intrinsic_plasticity",
        r"**Intrinsic plasticity:** a lasting change in a neuron's own excitability (how readily it fires for a given input), as opposed to synaptic plasticity, which changes the strength of its connections.

Lets a neuron become easier to fire the more it fires: a simple form of learning within the neuron itself (long-term potentiation of intrinsic excitability).

The neuron keeps an excitability shift `b` that is added to its potential when it's compared with the threshold, so a positive `b` works like a lower threshold. At each spike

`b ← b + amplitude × e^(−(b + step))`

- `b`: the excitability shift, in mV (0 to start with)
- `amplitude`, `step`: settings of this record
- `←`: “becomes”: the new `b` is computed from the old one

so each increase is smaller than the last. Between spikes, `b` fades back toward 0 with `decay_time` (10 minutes by default).

With a `ceiling`, each spike adds `amplitude × (1 − b / ceiling)` instead, so `b` approaches the ceiling.

**Note:** off unless `amplitude` is non-zero. `homeostasis` keeps its own shift, `h`; the neuron uses `b + h`.",
    ),
    (
        "neuronSettings",
        "homeostasis",
        r"**Homeostatic plasticity:** slow adjustments a neuron makes to keep its activity within a working range, counteracting changes, such as learning, that would otherwise drive it to fire too much or too little.

Keeps the neuron's firing rate near a target by adjusting its excitability: a neuron that fires too little becomes easier to fire, and one that fires too much becomes harder to fire. Useful to stop learning networks from going silent or running away.

The neuron estimates its own rate `r` and moves its homeostatic shift `h` (added to the potential when it's compared with the threshold) by

`dh/dt = strength × (target_rate − r)`

- `h`: the homeostatic shift, in mV, kept apart from intrinsic plasticity's `b`
- `dh/dt`: how fast `h` changes, in mV per second
- `r`: the neuron's current estimate of its own firing rate, in Hz (see `window`)
- `strength`, `target_rate`: settings of this record

within `min_shift` and `max_shift`. Between events the engine uses the exact solution of this equation together
with the fade below, so the result doesn't depend on how often the neuron has events. The bounds are applied at
events.

**Note:** `h` also fades with `intrinsic_plasticity.decay_time` (10 minutes by default), even without `intrinsic_plasticity`. A neuron that never gets any input still can't fire, however excitable it becomes.

**Tip:** set `max_shift`, or a long-silent neuron's excitability grows without limit.",
    ),
    (
        "neuronSettings",
        "threshold_adaptation",
        r"**Threshold adaptation:** a neuron that keeps firing becomes harder to fire because its threshold rises with each spike and recovers once it stops, as sodium channels inactivate and slow potassium channels open.

Each spike raises the threshold by `amount`; the rise fades with time constant `time`:

`θ ← θ + amount` at each spike, `θ ← θ × e^(−Δ/time)` between events

- `θ`: the rise of the threshold, in mV (the neuron fires when `u + b + h − θ` reaches the threshold)
- `Δ`: the time since the neuron's previous event

Firing steadily at rate `r`, the threshold sits about `time × r × amount` higher. The engine solves it exactly and includes the fading rise when it predicts the next crossing.

Unlike `adaptation`, it leaves the potential alone: it changes when the neuron fires, not how input adds up.

**Values:** default: none.",
    ),
    (
        "thresholdAdaptation",
        "amount",
        r"How much each spike raises the threshold, in mV. A negative amount lowers it instead.

**Values:** required.",
    ),
    (
        "thresholdAdaptation",
        "time",
        r"How fast the raised threshold comes back down: the time constant of its decay.

**Values:** required, above 0.",
    ),
    (
        "intrinsicPlasticity",
        "ceiling",
        r"A soft bound on intrinsic plasticity, in mV. With it, each spike raises `b` by

`amplitude × (1 − b / ceiling)`

so increases shrink as `b` nears the ceiling, and `b` never passes it. Without it, the original rule `amplitude × e^(−(b + step))` applies, whose saturation depends on `b` in millivolts.

**Values:** above 0. Default: none.",
    ),
    (
        "neuronSettings",
        "adaptation",
        r"**Spike-frequency adaptation:** a neuron that keeps firing becomes harder to drive, and recovers once it stops, as pyramidal cells do through slow potassium currents.

Each spike adds a negative current that decays over `time`. The potential follows

`du/dt = −u / decay_time + I(t)`, with `I` dropping by `amount / time` at each spike and decaying as `e^(−t / time)`

- `u`: the membrane potential, in mV
- `I`: the adaptation current, in mV per ms

Firing steadily at rate `r`, it holds the potential down by about `decay_time × r × amount` (20 ms × 50 Hz × 1 mV = 1 mV). Unlike `homeostasis`, it acts through the potential, so it also delays the next spike rather than only shifting the threshold.

**Only for** integrators.

**Values:** default: none.",
    ),
    (
        "neuronSettings",
        "resonance",
        r"**Resonance:** a neuron's tendency to respond most strongly to inputs at a particular frequency, because its membrane potential oscillates (rings) after an input instead of simply leaking back to rest.

Makes the neuron ring at a frequency, like a tuning fork, instead of simply leaking. Inputs that arrive in time with the ringing add up; inputs out of step cancel. So the neuron prefers inputs that repeat at its frequency.

The state is a damped oscillation (potential `u` plus a hidden partner `x`):

`(x + i·u)(t + Δ) = (x + i·u)(t) × e^((−1/damping_time + i·2π·frequency) × Δ)`

- `u`: the membrane potential (what's compared with the threshold)
- `x`: its partner in the oscillation (when `u` is at a peak, `x` is 0, and vice versa)
- `i`: the imaginary unit; the pair `x + i·u` turns in a circle as it shrinks
- `t`: a moment; `Δ`: the time since then
- `damping_time`, `frequency`: settings of this record

In other words: `u` swings up and down at `frequency`, and the swings shrink by `e^(−Δ/damping_time)`. Each input bumps `u`.

**Values:** required for `monostable_resonator` and `bistable_resonator`.

**Ignored:** for integrators.",
    ),
    (
        "neuronSettings",
        "receptors",
        r"**Neuromodulator receptor:** a protein on a neuron that a neuromodulator binds to, through which the modulator changes the neuron's behavior: its excitability, for example, or how its synapses learn.

How this neuron responds to neuromodulators, one entry per modulator. Each effect is proportional to the modulator's concentration `c` where the neuron is. When there's no modulator, nothing changes.

With several receptors, gains multiply and direct effects add. A gain never goes below zero.

**Note:** the input gains change input from other neurons only. External input (sensors, background input, stimulation from the Run page) isn't scaled.",
    ),
    (
        "neuronSettings",
        "releases",
        r"**Neuromodulator release:** a neuron sending out a neuromodulator when it fires. The modulator spreads to the neurons around it (volume transmission), not only to the ones it's connected to.

Makes this neuron release a modulator each time it spikes, from where it is. The release spreads as the modulator describes (`reach`, `speed`, `latency`, `falloff`). It affects only neurons that have a receptor for it, the releasing neuron included.

**Tip:** for reward learning, have a small group of “reward” neurons release dopamine, and give the learning neurons a receptor with three-factor learning.",
    ),
    // ----- neuron types, neurons -----
    (
        "neuronType",
        "name",
        r"The type's name, used in `type=` on neurons and populations, and in `extends` on other types.

**Values:** unique among neuron types.",
    ),
    (
        "neuronType",
        "extends",
        r"Starts this type from another type's settings, so you only write what's different.

**Note:** a setting given here replaces the base type's whole setting (a `resonance` here replaces the base's entire `resonance`). Chains of types are fine; a loop is an error.",
    ),
    (
        "neuron",
        "name",
        r"The neuron's name, used to connect it, to put it in sets, and in the raster and tooltips.

**Values:** unique, and not the name of a population's neuron (`<population>-<i>`).",
    ),
    (
        "neuron",
        "type",
        r"A neuron type to take settings from. Settings written on the neuron replace the type's. Without a type, any setting not given takes its default.",
    ),
    (
        "neuron",
        "position",
        r"Where the neuron is, in µm. Positions matter for timing and reach:

- spikes take longer to reach distant neurons (`distance / conduction_speed`);
- connections can be limited by distance (`within`);
- modulators spread out from where they're released, and may weaken with distance.

**Values:** `[x, y, z]`; or cylindrical `(r=…, phi=…, z=…)`; or spherical `(r=…, theta=…, phi=…)` with θ measured from the +z axis. Other length units are fine (`[0, 0, 1 mm]`).",
    ),
    (
        "neuron",
        "node",
        r"Runs this neuron on a particular machine (a name from `nodes`, or `main` for the engine). Without it, the neuron is placed automatically.

**Note:** a neuron's own pin wins over a set's. On the engine alone, the pin is ignored; on a cluster, pinning to a node that no agent is named refuses the build.",
    ),
    // ----- populations -----
    (
        "population",
        "name",
        r"The population's name. Its neurons are called `<name>-0`, `<name>-1`, … (unless `positions` names them), and the name on its own stands for all of them in `from`, `to` and `members`.

**Values:** unique among populations, sets and neurons.",
    ),
    (
        "population",
        "type",
        r"A neuron type for all of the population's neurons. Settings written on the population replace the type's.",
    ),
    (
        "population",
        "count",
        r"How many neurons the population has.

**Values:** a whole number from 1 to 100,000,000. Needed for `random`, `line` and `ring`. Leave it out for `positions` and `grid`, which set the count themselves.",
    ),
    (
        "population",
        "positions",
        r"Places the neurons at exactly these points, in order. Write `[[x, y, z], …]` for neurons named `<name>-0`, `<name>-1`, …, or `[(name=…, at=…), …]` to name each one.

**Note:** the number of points is the population's size; don't give `count`.",
    ),
    (
        "population",
        "random",
        r"Scatters `count` neurons at random, evenly, inside a box (`box=(…)`) or a ball (`ball=(…)`).

**Note:** the positions depend only on the population's name and `seed`. Changing the Run page's seed or other parts of the file doesn't move them.",
    ),
    (
        "population",
        "grid",
        r"Places neurons on a regular 3D grid: `shape` says how many along each axis, `spacing` how far apart, `origin` where the first one is.

**Note:** neurons are numbered along x first, then y, then z. The size is nx × ny × nz; don't give `count`.",
    ),
    (
        "population",
        "line",
        r"Places `count` neurons evenly along a straight line from `from` to `to`, with one neuron at each end. A single neuron sits at `from`.",
    ),
    (
        "population",
        "ring",
        r"Places `count` neurons evenly around a circle. Neuron `i` (counting from 0) is at angle `start_angle + 360° × i / count`.",
    ),
    (
        "population",
        "seed",
        r"Chooses a different random arrangement for `random` placement. Two populations with the same seed still get different positions, because the name is mixed in.

**Values:** a whole number (default 1).

**Ignored:** for other placements. It never affects the run itself.",
    ),
    (
        "population",
        "node",
        r"Runs all of the population's neurons on one machine (a name from `nodes`, or `main`). Without it, they're spread over the machines automatically.

**Ignored:** on the engine alone.",
    ),
    (
        "namedPosition",
        "name",
        r"This neuron's name, instead of `<population>-<i>`. Must be unique.",
    ),
    (
        "namedPosition",
        "at",
        r"Where this neuron is, written like any position: `[x, y, z]` in µm.",
    ),
    (
        "randomPlacement",
        "box",
        r"A rectangular box: `corner` is its lowest corner, `size` its lengths along x, y and z. Neurons are spread evenly through it.",
    ),
    (
        "randomPlacement",
        "ball",
        r"A ball: `center` and `radius`. Neurons are spread evenly through its volume.",
    ),
    (
        "box",
        "corner",
        r"The box's lowest corner: the smallest x, y and z, in µm.",
    ),
    (
        "box",
        "size",
        r"The box's lengths along x, y and z, in µm.

**Values:** none negative. A length of 0 flattens the box (a sheet or a line).",
    ),
    ("ball", "center", r"The ball's center, in µm."),
    (
        "ball",
        "radius",
        r"The ball's radius, in µm.

**Values:** must be positive.",
    ),
    (
        "grid",
        "origin",
        r"Where the first neuron of the grid is (default `[0, 0, 0]`).",
    ),
    (
        "grid",
        "spacing",
        r"The distance between neighboring neurons along x, y and z, in µm: `[dx, dy, dz]`.

**Note:** a spacing of 0 stacks that axis's neurons in the same place.",
    ),
    (
        "grid",
        "shape",
        r"How many neurons along x, y and z: `[10, 10, 1]` is a flat 10 × 10 sheet of 100 neurons.

**Values:** three whole numbers of at least 1, with a product of at most 100,000,000.",
    ),
    ("line", "from", r"Where the first neuron is."),
    ("line", "to", r"Where the last neuron is (when `count` is 2 or more)."),
    ("ring", "center", r"The circle's center (default `[0, 0, 0]`)."),
    ("ring", "radius", r"The circle's radius, in µm."),
    (
        "ring",
        "axis",
        r"Which axis the circle goes around, which sets the plane it lies in: `z` (default) lies flat in the x–y plane, `x` in the y–z plane, `y` in the z–x plane.",
    ),
    (
        "ring",
        "start_angle",
        r"Where around the circle the first neuron is. Measured in the circle's plane, from its first axis (x, for the default `axis=z`).

**Values:** radians, or degrees with `deg` (`90 deg`).",
    ),
    // ----- sets -----
    (
        "set",
        "name",
        r"The set's name, used in `from`, `to`, and the `members` of later sets.

**Values:** unique among sets, populations and neurons.",
    ),
    (
        "set",
        "members",
        r"The neurons in the set: populations, earlier sets, neuron names and ranges of names, or a list of them. A neuron listed twice is included once.

Ranges add numbers to a name: `input-1{1:7:3}` is `input-11`, `input-14` and `input-17` (start:end:step, end included), and `inhib-{1,3,5}` is `inhib-1`, `inhib-3` and `inhib-5`.",
    ),
    (
        "set",
        "node",
        r"Runs the set's neurons on one machine (a name from `nodes`), except neurons pinned by themselves or by their population.

**Note:** if a neuron is in several pinned sets, the first set wins.

**Ignored:** on the engine alone.",
    ),
    // ----- intrinsic plasticity -----
    (
        "intrinsicPlasticity",
        "step",
        r"Shrinks every increase in excitability: each spike raises the neuron's excitability shift `b` (in mV, added to its potential when it's compared with the threshold) by `amplitude × e^(−(b + step))`, so a larger step means smaller increases (`e^(−step)` times smaller).

**Note:** despite its name, it isn't added to `b`. It has no effect while `amplitude` is 0.",
    ),
    (
        "intrinsicPlasticity",
        "amplitude",
        r"How much easier to fire the neuron becomes with each spike, in mV. Each spike raises the excitability shift `b` by `amplitude × e^(−(b + step))`, and `b` is added to the potential when it's compared with the threshold.

**Values:** 0 (the default) turns it off. Positive values make neurons that fire more likely to fire again.",
    ),
    (
        "intrinsicPlasticity",
        "decay_time",
        r"How long gained excitability lasts. Between spikes, `b` fades back toward 0:

`b ← b × e^(−Δ/τ)`

- `b`: the excitability shift
- `Δ`: the time since the neuron's previous event
- `τ`: this setting, `decay_time`

The default, 10 minutes, makes it long-lasting.

**Note:** it also applies to the shift built up by `homeostasis`.",
    ),
    // ----- resonance -----
    (
        "resonance",
        "frequency",
        r"**Resonant frequency:** the frequency at which a resonator's membrane potential oscillates after an input, and so the input frequency it responds to most strongly.

The frequency the neuron rings at. Inputs about `1 / frequency` apart add up best (at 20 Hz, every 50 ms); inputs at other intervals partly cancel. A bistable resonator fires once per cycle while firing steadily.

**Values:** must be positive.",
    ),
    (
        "resonance",
        "damping_time",
        r"**Damping:** the gradual shrinking of an oscillation over time. The damping time constant is how long it takes the oscillation to shrink to 1/e (about 37%) of its size.

How long the ringing lasts: its size fades as `e^(−Δ/τ)`. When this is several cycles long, the neuron is sharply tuned to its frequency. When it's short, the ringing dies before it matters, and the neuron behaves more like an integrator.

**Values:** 0 or less means the ringing never fades.",
    ),
    (
        "resonance",
        "limit_cycle",
        r"**Limit cycle:** a stable, repeating oscillation that a system settles into, and returns to after small disturbances. In a bistable resonator, it's the state of steady firing.

For bistable resonators: the size, in mV, of the steady oscillation the neuron settles into once it fires. It fires once per cycle, at the peak.

**Values:** required for bistable resonators, and larger than `separatrix`.

**Ignored:** for monostable resonators.",
    ),
    (
        "resonance",
        "separatrix",
        r"**Separatrix:** the boundary between the states that lead to one outcome and those that lead to another: here, between the states that keep firing steadily and those that return to rest.

For bistable resonators: how hard it is to stop the steady firing. An input pulse knocks the oscillation off its cycle. If that leaves it smaller than this radius (in mV), steady firing stops and the neuron rings down to rest. Otherwise it carries on, but with its timing shifted.

**Tip:** a smaller separatrix needs a bigger or better-timed inhibitory pulse to stop the firing.

**Values:** required for bistable resonators, and smaller than `limit_cycle`.",
    ),
    // ----- adaptation -----
    (
        "adaptation",
        "amount",
        r"The charge each spike adds to the adaptation current: how far the potential would drop if the current were instantaneous. The steady drop when firing at rate `r` is about `decay_time × r × amount`. A negative amount makes each spike excite the neuron instead.

**Values:** required, in mV.",
    ),
    (
        "adaptation",
        "time",
        r"How long the adaptation current lasts: its decay time constant. Longer adapts to slower changes in rate, and takes longer to recover.

**Values:** required, above 0, in ms.",
    ),
    // ----- synaptic current -----
    (
        "synapticCurrent",
        "time",
        r"How long each signal's current lasts: its decay time constant. About 100 ms for NMDA receptors, 2–5 ms for AMPA receptors (which is close to a jump).

**Values:** required, above 0, in ms.",
    ),
    (
        "synapticCurrent",
        "half_activation",
        r"Makes the current voltage-gated, like an NMDA receptor's magnesium block. While the current flows, what reaches the neuron is scaled by

`1 / (1 + e^(−(u − half_activation) / slope))`

- `u`: the receiving neuron's present potential, in mV

so a neuron near rest gets little of it, and a depolarized one most, and a neuron the current depolarizes lets more of it in: a threshold effect. The current itself decays whatever the potential. The gate is held between updates and taken again at each event at the neuron, and at least every 2 ms while the current could carry the neuron over threshold.

**Values:** default: no gate, in mV.",
    ),
    (
        "synapticCurrent",
        "slope",
        r"How sharply the voltage gate opens around `half_activation`: over about 4 × slope it goes from 12% to 88% open.

**Values:** default 2 mV; above 0. The default is much steeper than the real magnesium block (about 16 mV): see `magnesium`.",
    ),
    (
        "synapticCurrent",
        "magnesium",
        r"Gates the current by the NMDA receptor's magnesium block as measured (Jahr & Stevens 1990), at this extracellular Mg²⁺ concentration in mM:

`1 / (1 + [Mg] / 3.57 × e^(−0.062 × u))`

- `u`: the membrane potential in mV

It is a sigmoid half open at `ln([Mg] / 3.57) / 0.062` (−20.5 mV at 1 mM) with a slope of about 16 mV. The potentials are real ones, so use it with neurons that have a `leak_reversal` near −65 mV; with the original 0 mV rest the channel would be open from the start.

**Values:** above 0; 1 to 2 mM is physiological. Not with `half_activation` or `slope`. Default: none.",
    ),
    (
        "synapticCurrent",
        "ratio",
        r"Makes the synapse fast and slow at once. A signal of weight `w` then

- makes the potential jump by `w`, as without `current`, and
- injects the charge `ratio × w` as the current.

Both follow the same weight, so learning changes them together, and a release that fails loses both. Without `ratio` there is no jump, and the current carries `w`.

With `magnesium` this is an excitatory synapse with AMPA and NMDA receptors. The charge is that of an open gate; near −55 mV only about a tenth of it flows. NMDA receptors carry less current than AMPA receptors at their peak, but for some 50 times as long, so ratios of about 5 to 25 are plausible.

**Values:** above 0. Default: none (slow only).",
    ),
    // ----- short-term plasticity -----
    (
        "shortTerm",
        "use",
        r"The baseline use `U`: the fraction of the resources a signal at rest uses. Low (0.05–0.2) gives facilitating synapses, whose later signals in a burst are stronger; high (0.5–0.9) gives depressing ones, whose first signal is the strongest.

**Values:** required, above 0 and at most 1.",
    ),
    (
        "shortTerm",
        "facilitation_time",
        r"How long the increased use lasts after a signal (`τF`): how long the synapse stays facilitated. About 1.5 s in Mongillo, Barak and Tsodyks's working-memory model.

**Values:** required, above 0, in ms.",
    ),
    (
        "shortTerm",
        "recovery_time",
        r"How long the used resources take to recover (`τD`): how long the synapse stays depressed. About 0.2 s in Mongillo, Barak and Tsodyks's model.

**Values:** required, above 0, in ms.",
    ),
    // ----- homeostasis -----
    (
        "homeostasis",
        "target_rate",
        r"The firing rate the neuron is nudged toward. Below it the neuron becomes more excitable; above it, less.

**Values:** required, in Hz.",
    ),
    (
        "homeostasis",
        "strength",
        r"How hard the neuron is nudged toward its target rate, in mV of excitability per Hz of error per second:

`db/dt = strength × (target_rate − r)`

- `b`: the excitability shift, in mV
- `db/dt`: how fast it changes, in mV per second
- `r`: the neuron's estimate of its firing rate, in Hz
- `target_rate`: the rate aimed for

Stronger corrects faster but can overshoot and oscillate.

**Tip:** start well below 1.

**Values:** required.",
    ),
    (
        "homeostasis",
        "window",
        r"How long the neuron averages its firing over when estimating its rate (the time constant of the estimate). Each spike adds `1 / window` to the estimate, which then fades.

**Note:** longer windows give a steadier estimate but react more slowly.

**Values:** default 1 s.",
    ),
    (
        "homeostasis",
        "min_shift",
        r"The least excitable the neuron can become, as a limit on the shift `b` in mV. Stops a fast-firing neuron from being shut down completely.

**Values:** default unlimited.",
    ),
    (
        "homeostasis",
        "max_shift",
        r"The most excitable the neuron can become, as a limit on the shift `b` in mV.

**Tip:** worth setting. Otherwise a neuron that stays silent keeps becoming more excitable, and eventually fires at the slightest input.

**Values:** default unlimited.",
    ),
    // ----- receptors -----
    (
        "receptor",
        "modulator",
        r"Which modulator (from `modulators`) this receptor responds to. Its concentration at the neuron, `c`, drives the effects below.

**Values:** required.",
    ),
    (
        "receptor",
        "excitatory_gain",
        r"Turns excitatory input up or down while the modulator is present. Excitatory input from other neurons is multiplied by

`max(0, 1 + excitatory_gain × c)`

- `c`: the modulator's concentration at the neuron (0 when there's none)
- `max(0, …)`: never below 0, so input is never reversed

Positive values amplify it; negative ones damp it, down to nothing.

**Note:** external input (sensors, background input, stimulation) isn't affected.",
    ),
    (
        "receptor",
        "inhibitory_gain",
        r"Turns inhibitory input up or down while the modulator is present. Inhibitory input from other neurons is multiplied by

`max(0, 1 + inhibitory_gain × c)`

- `c`: the modulator's concentration at the neuron

**Note:** external input isn't affected.",
    ),
    (
        "receptor",
        "threshold_gain",
        r"Raises or lowers the threshold while the modulator is present. The threshold (or a bistable integrator's tonic thresholds) is multiplied by

`max(0, 1 + threshold_gain × c)`

- `c`: the modulator's concentration at the neuron

Negative values make the neuron easier to fire; positive values make it harder.",
    ),
    (
        "receptor",
        "plasticity_gain",
        r"**Metaplasticity:** a change in how readily synapses learn, rather than in the synapses themselves. Neuromodulators such as acetylcholine and dopamine are thought to gate learning this way.

Speeds up or slows down learning on the neuron's incoming synapses while the modulator is present. STDP weight changes are multiplied by

`max(0, 1 + plasticity_gain × c)`

- `c`: the modulator's concentration at the neuron

**Note:** without the modulator, learning runs at its normal rate. With a negative gain, learning stops once the concentration reaches `−1 / plasticity_gain`.

**Applies to:** the rules named in `rules`; without `rules`, every rule.

**Ignored:** with three-factor learning (`eligibility_time`), which has its own rate.",
    ),
    (
        "receptor",
        "rules",
        r"**Rule-specific gating:** different receptors on one neuron can gate different kinds of plasticity, as different neuromodulator receptors do in real neurons.

Limits this receptor's `plasticity_gain` and `decay_gain` to synapses whose learning rule is named here: one rule (`rules=stdp_fast`) or a list (`rules=[stdp_fast, stdp_ee]`). Other receptors still apply as usual. Without `rules`, `plasticity_gain` applies to every rule, `istdp` included, and `decay_gain` to every synapse that decays. To gate excitatory learning but leave `istdp` running, name the excitatory rules: `rules=[stdp_ee, stdp_seq]`.

**Example:** a gate that freezes a fast learning layer while leaving the slow one alone: `receptors=[(modulator=freeze, plasticity_gain=-1, rules=stdp_fast)]`.

**Note:** At most 4 receptors of a neuron can name rules.",
    ),
    (
        "receptor",
        "decay_gain",
        r"**Active forgetting:** a signal that erases what a synapse has learned, rather than waiting for it to fade. A clear or reset signal in a working-memory network can wipe the short-term traces this way.

Speeds up the weight decay of the neuron's incoming synapses while the modulator is present: a synapse with a `decay` relaxes toward its starting weight at

`1 + decay_gain × c`

times its usual rate.

- `c`: the modulator's concentration at the neuron

**Applies to:** synapses whose connection type has a `decay`; with `rules`, only those with the rules named.

**Example:** a short burst of `forget` wipes a fast layer that decays over 4 s: `receptors=[(modulator=forget, decay_gain=200, rules=stdp_fast)]`. With the modulator at `c = 1` for 20 ms, the weights decay as if 4 s had passed.

**Note:** it can't be negative. It needs the releases' history, so the modulator's releases are kept for a minute.",
    ),
    (
        "receptor",
        "eligibility_time",
        r"**Eligibility trace:** a short-lived, fading mark that well-timed spikes leave on a synapse, recording that it could be strengthened or weakened if a reward signal arrives before the mark fades. **Three-factor learning** needs three things to change a synapse: the presynaptic spike, the postsynaptic spike, and a third, neuromodulatory signal, such as dopamine for reward.

Turns on **reward-based (three-factor) learning**, together with `learning_rate`. Spike timing alone no longer changes the weights. Instead it *marks* the synapses involved (an eligibility trace), and the marks fade with this time constant. Weights only change while the modulator (the reward signal) is present:

`Δw = learning_rate × ∫ e(t) × c(t) dt`

- `Δw`: the change in the synapse's weight
- `e(t)`: the synapse's eligibility trace at time `t`: the STDP changes it has collected, fading with `eligibility_time`
- `c(t)`: the modulator's concentration at the neuron at time `t`
- `∫ … dt`: summed over time (in seconds), so both the size and the duration of the reward count

So a reward that arrives within roughly this time after some activity reinforces that activity.

**Values:** give both `eligibility_time` and `learning_rate`, or neither.

**Note:** synapses need a `learning` rule to be marked at all. Only the neuron's first three-factor receptor is used.",
    ),
    (
        "receptor",
        "learning_rate",
        r"**Learning rate:** how large each weight change is for a given learning signal.

For reward-based learning (with `eligibility_time`): how much the weights change per unit of eligibility × concentration × second.

**Values:** negative values make the modulator act as punishment instead of reward.

**Note:** changes still respect the synapse's `limits`.",
    ),
    (
        "receptor",
        "direct_potential",
        r"Lets the modulator excite (positive) or inhibit (negative) the neuron directly, as if it were an input. While present, `direct_potential × c` is added to the potential when it's compared with the threshold, where `c` is the modulator's concentration at the neuron. It rises and fades with the modulator.

**Note:** it can make the neuron fire between inputs (the moment is computed exactly), but not during the refractory period.",
    ),
    // ----- releases -----
    (
        "modulatorRelease",
        "modulator",
        r"Which modulator (from `modulators`) this neuron releases at each spike.

**Values:** required.",
    ),
    (
        "modulatorRelease",
        "amount",
        r"How much modulator each spike releases (default 1): the concentration added where it's released, before any weakening with distance.

**Note:** concentrations have no unit; receptor gains are per unit of concentration.",
    ),
    // ----- synapse settings -----
    (
        "synapseSettings",
        "weight",
        r"**Synaptic weight:** the strength of a connection: how much a spike arriving through it changes the receiving neuron's membrane potential. In the brain, it's set by how much neurotransmitter is released and how many receptors receive it.

How strong the connection is. Each spike that arrives through it changes the receiver's potential by

`sign × weight × spike_potential`

- `sign`: +1 for excitatory, −1 for inhibitory (see `sign`)
- `spike_potential`: the sending neuron's setting

(with the default spike_potential of 1 mV, the weight is that change in mV).

**Values:** a number, or a random value per synapse: `uniform(low, high)` or `normal(mean, sd)`. Random weights are drawn when the network is built, from the Run page's seed. A negative weight reverses the connection's effect.

**Note:** required, on the connection or its synapse type. Learning, decay and noise change it during a run; `limits` keeps it in bounds.",
    ),
    (
        "synapseSettings",
        "equilibrium",
        r"**Equilibrium weight:** the weight a synapse returns to when nothing changes it: the resting point of its weight decay.

The weight that `decay` slowly pulls the synapse back to, so learned changes fade toward it.

**Values:** default: the synapse's own starting weight. A distribution draws a separate value for each synapse.

**Ignored:** without `decay`.",
    ),
    (
        "synapseSettings",
        "sign",
        r"**Excitatory and inhibitory synapses:** an excitatory synapse makes the receiving neuron more likely to fire, by raising its membrane potential; an inhibitory one makes it less likely, by lowering it.

Whether the connection excites (`excitatory`) or inhibits (`inhibitory`) the receiver.

**Values:** default: inhibitory if the sending neuron is `inhibitory`, excitatory otherwise. Setting it lets one neuron make both kinds of connection.",
    ),
    (
        "synapseSettings",
        "delay",
        r"**Synaptic delay:** the time between a spike reaching the end of the sender's axon and the receiver responding: the time the neurotransmitter takes to be released, cross the gap between the neurons, and act (about 0.5 to 1 ms in the brain).

The time a spike takes to cross the synapse. The total time from spike to arrival is

`delay + distance / conduction_speed`

- `delay`: this setting
- `distance`: the straight-line distance between the two neurons' positions, or, if the network has a `shape`, the length of the shortest way inside it
- `conduction_speed`: the sending neuron's setting

and never less than 100 µs (the build's minimum delay).

Delays shape timing-dependent behavior: STDP, resonance, and waves of activity. Longer delays also let shards run more in parallel.

**Values:** default 0.5 ms; not negative.",
    ),
    (
        "synapseSettings",
        "learning",
        r"**Spike-timing-dependent plasticity (STDP):** learning in which a synapse's change in strength depends on the timing of the presynaptic and postsynaptic neurons' spikes: a presynaptic spike shortly before a postsynaptic one strengthens the synapse (potentiation), and one shortly after weakens it (depression).

The STDP rule (a name from `learning_rules`) that changes this synapse's weight according to spike timing.

**Values:** default `flat`, no learning.

**Note:** if the receiving neuron has a three-factor receptor, the rule's changes mark the synapse for reward-based learning instead of changing it directly.",
    ),
    (
        "synapseSettings",
        "stickiness",
        r"A stickiness function (a name from `stickiness`) that protects this synapse's weight from `decay` when it's left alone for a long time. Synapses that are used often decay as usual.

**Values:** default `none`.

**Ignored:** without `decay`.",
    ),
    (
        "synapseSettings",
        "decay",
        r"**Weight decay:** the gradual return of a synapse's weight toward its equilibrium over time, so that changes not reinforced by further learning fade: a simple model of forgetting.

Makes the weight drift back toward `equilibrium` over time, so learning fades unless it's refreshed:

`w ← w_eq + (w − w_eq) × e^(−Δ/τ)`

- `w`: the weight; `←` means the new weight is computed from the old one
- `w_eq`: the `equilibrium` weight
- `Δ`: the time since the synapse was last used
- `τ`: the decay's `time`

**Note:** applied whenever the synapse is next used (a spike arrives or the receiver fires), covering the time since its last use.

**Values:** default no decay.",
    ),
    (
        "synapseSettings",
        "limits",
        r"Keeps the weight within `min` and `max`. It's re-applied after every change: learning, decay and noise.

**Note:** the bounds also shape learning. `stdp_hard` and `stdp_alpha` stop at them, and `stdp_soft` slows down as the weight gets close.

**Values:** default no limits.",
    ),
    (
        "synapseSettings",
        "release",
        r"**Transmitter release:** when a spike reaches a synapse, the sender releases neurotransmitter from small sacs (vesicles). In real synapses this is probabilistic: a spike sometimes releases nothing.

Makes the synapse **unreliable**, like a real one: each arriving spike gets through only with some probability, which rises with recent use (facilitation) and falls as the synapse runs out of vesicles (depletion):

`p = 1 − e^(−C × V)`

- `p`: the probability that a spike gets through
- `C`: facilitation, which grows with recent spikes (see `facilitation_base`)
- `V`: available vesicles, used up by recent releases (see `depletion_base`)

With large `C × V`, `p` is close to 1; as `V` runs out, `p` falls toward 0.

**Values:** `release=()` uses standard settings (C₀ = 5, V₀ = 10). With these the synapse nearly always transmits, until a burst wears it out. Default: no `release`, every spike gets through.

**Note:** a spike that isn't released has no effect at all, not even on learning. Random numbers come from the Run page's seed.",
    ),
    (
        "synapseSettings",
        "weight_noise",
        r"Random drift of the weight over time. At each use, the weight changes by

`σ × √(Δ_eff / 1 ms) × N(0, 1)`

- `σ`: this setting
- `Δ`: the time since the synapse was last used
- `N(0, 1)`: a standard normal random number (from the Run page's seed)

Without `decay`, `Δ_eff = Δ`, a random walk. With `decay`, the noise is an Ornstein–Uhlenbeck process about the
equilibrium: `Δ_eff = (τ / 2) × (1 − e^(−2Δ/τ))`, so over a long spell the spread settles at `σ × √(τ / 2 ms)`.
The noise is added after the decay, and the weight is then clamped to the `limits`.

**Tip:** without `decay` or `limits`, the weight wanders without bound.

**Values:** default 0, no noise.",
    ),
    (
        "synapseSettings",
        "normalize",
        r"**Synaptic normalization.** Each time the receiving neuron fires, it shifts the weights of all its incoming synapses that have `normalize=true` by the same amount, so that their total is back at the total of their `equilibrium` weights (by default, their initial weights):

`w ← w − (Σ w − Σ w_eq) / n`

- `n`: the number of those synapses
- a weight that would cross its `limits` stops there, and the rest of the shift is shared among the others

So when learning strengthens some of a neuron's inputs, the others weaken to make room, and the neuron's total input can't grow: a group of neurons that learns to excite each other can't capture inputs without giving up others. Between spikes the total may drift (STDP depression happens as signals arrive); the next spike restores it.

**Use it** on learning excitatory synapses, as in Litwin-Kumar & Doiron (2014). It ignores neuromodulation: it only undoes changes, so it does nothing while learning is gated off.

**Values:** `true` or `false`. Default `false`.",
    ),
    (
        "synapseSettings",
        "normalization",
        r"Changes how `normalize` works, and turns it on. `normalization=(mode=multiplicative, target=4, time=10 s)`:

- `mode`: `subtractive` (the default) shifts every weight by the same amount; `multiplicative` scales every weight by the same factor, so strong synapses give back more than weak ones and none is driven to zero by the others' growth.
- `target`: the total to hold, in weight units, instead of the total of the `equilibrium` weights.
- `time`: instead of restoring the total at once, each spike moves it a fraction `1 − e^(−Δ/time)` of the way, where `Δ` is the time since the previous spike, so the total relaxes with this time constant.

Synapses with the same settings are normalized together; synapses with different settings form separate groups.

**Values:** a record; default: none (with `normalize=true`: subtractive, to the equilibrium total, at once).",
    ),
    (
        "normalization",
        "mode",
        r"`subtractive`: `w ← w − (Σ w − T) / n`, the same shift for each synapse. `multiplicative`: `w ← w × T / Σ w`, the same factor for each. `T` is the target total; `n` the number of synapses. Either way, a weight stops at its `limits` and the others take up the rest.

**Values:** `subtractive` (default) or `multiplicative`.",
    ),
    (
        "normalization",
        "target",
        r"The total weight the receiver holds these synapses to, in weight units.

**Values:** default: the total of the synapses' `equilibrium` weights (by default, their initial weights).",
    ),
    (
        "normalization",
        "time",
        r"How fast the total returns to the target. At each of the receiver's spikes, the total moves a fraction `1 − e^(−Δ/time)` of the way, where `Δ` is the time since the receiver's previous spike. A short time is close to the default (restored at once); a long one lets learning move the total for a while.

**Values:** above 0. Default: none (at once).",
    ),
    (
        "synapseSettings",
        "scaling",
        r"**Synaptic scaling** (Turrigiano et al. 1998). A neuron that fires too little strengthens its synapses, and one that fires too much weakens them, all by the same factor. `scaling=(target_rate=8 Hz, time=100 s)`:

- all the time, silence included, each weight grows by `e^(Δt/time)`
- at each of the receiver's spikes, it shrinks by `e^(−1/(target_rate × time))`

The two cancel when the receiver fires at `target_rate`. Weights stop at their `limits`, so give an upper one: in a neuron that stays silent the weights grow until they reach it. A weight of 0 stays 0.

**Use it** on excitatory synapses, to keep quiet neurons in play and to stop runaway learning. Because every weight changes by the same factor, their ratios, and with them what was learned, are kept. It ignores neuromodulation. In the brain scaling takes hours to days; a shorter `time` makes runs shorter, but it should stay much longer than the activity it averages over.

If other rules steer the same neuron (inhibitory plasticity, `homeostasis`), their targets must agree, or both run into their limits.

**Values:** a record; default: none.",
    ),
    (
        "scaling",
        "target_rate",
        r"The firing rate at which the weights stop changing on average. Below it they grow, above it they shrink.

**Values:** above 0 Hz.",
    ),
    (
        "scaling",
        "time",
        r"How fast the weights change: `d(ln w)/dt = (1 − rate/target_rate)/time`. In a silent neuron they grow by a factor e in this time; at twice the target rate they shrink by the same factor.

**Values:** above 0. Hours in the brain; 100 s or so in short runs.",
    ),
    (
        "synapseSettings",
        "current",
        r"**A slow synapse**, like an NMDA receptor: instead of moving the potential at once, each signal injects a current that decays over `current.time`. The signal's weight `w` becomes a charge, so the total drive is the same as a fast synapse of the same weight, but it peaks later and lower and lasts about `time` (for 100 ms into a 20 ms membrane: about 0.13 w, 40 ms after the signal). Slow input from many signals adds up over a long window, so it can carry activity from one moment to the next.

With `half_activation` it is also voltage-gated, so it adds most to neurons that are already depolarized.

**Only for** integrators: a resonator's input is always a jump.

**Values:** default: none (the signal moves the potential at once).",
    ),
    (
        "synapseSettings",
        "short_term",
        r"**Short-term plasticity**, deterministic (Tsodyks & Markram): each signal is scaled by how much of the synapse's resources it uses, so a run of signals facilitates or depresses. A signal at rest transmits the weight. Unlike `release`, which draws whether each signal gets through, it never drops a signal.

**Values:** default: none. Not with `release`.",
    ),
    (
        "synapseType",
        "name",
        r"The type's name, used in `type=` on connections and in `extends` on other synapse types.

**Values:** unique.",
    ),
    (
        "synapseType",
        "extends",
        r"Starts this type from another synapse type's settings, so you only write what's different. A setting given here replaces the base's whole setting.

**Note:** a loop of types is an error.",
    ),
    (
        "decay",
        "time",
        r"How quickly the weight returns to equilibrium: after this time, about two-thirds of any learned change has faded (after three times as long, 95%).

**Values:** required.

**Note:** with `stickiness`, synapses left alone fade more slowly.",
    ),
    (
        "limits",
        "min",
        r"The lowest the weight can go.

**Values:** required; not above `max`, and not below 0: a weight is a magnitude, and the synapse's sign makes it excitatory or inhibitory.

**Note:** a starting weight below it is raised to it the first time the synapse is used.",
    ),
    (
        "limits",
        "max",
        r"The highest the weight can go.

**Values:** required; not below `min`.",
    ),
    // ----- stochastic release -----
    (
        "release",
        "facilitation_base",
        r"**Short-term facilitation:** a temporary rise in a synapse's chance of releasing neurotransmitter after recent spikes, lasting tens to hundreds of milliseconds, caused by calcium that builds up in the sender's terminal.

C₀, how reliable the synapse is when it hasn't been used recently. Higher means more spikes get through. Recent spikes add to it:

`C = C₀ + Σ facilitation_step × e^(−Δ/facilitation_time)`

- `C`: the current facilitation
- `C₀`: this setting
- `Σ`: a sum over every earlier spike that arrived at the synapse (released or not)
- `Δ`: how long ago that spike arrived

**Values:** default 5.",
    ),
    (
        "release",
        "facilitation_step",
        r"**Short-term facilitation:** a temporary rise in a synapse's chance of releasing neurotransmitter after recent spikes (see `facilitation_base`).

How much each arriving spike (released or not) boosts reliability for the next ones. This is what makes bursts more likely to get through.

**Values:** default 0.1.",
    ),
    (
        "release",
        "facilitation_time",
        r"**Short-term facilitation:** a temporary rise in a synapse's chance of releasing neurotransmitter after recent spikes (see `facilitation_base`).

How long the boost from a spike lasts (its time constant).

**Values:** default 100 ms.",
    ),
    (
        "release",
        "depletion_base",
        r"**Vesicle depletion:** a temporary drop in what a synapse can release after a burst of releases, because its ready supply of vesicles is used up faster than it's replaced. It's one cause of short-term synaptic depression.

V₀, the vesicles available when the synapse is fully rested. Each release uses some up:

`V = max(0, V₀ − Σ depletion_step × e^(−Δ/depletion_time))`

- `V`: the vesicles available now
- `V₀`: this setting
- `Σ`: a sum over every earlier successful release
- `Δ`: how long ago that release was

When none are left, nothing is released.

**Values:** default 10.",
    ),
    (
        "release",
        "depletion_step",
        r"**Vesicle depletion:** a temporary drop in what a synapse can release after a burst, as its ready vesicles are used up (see `depletion_base`).

How many vesicles each successful release uses. With the defaults (V₀ = 10, step 1), about ten releases in quick succession exhaust the synapse.

**Values:** default 1.",
    ),
    (
        "release",
        "depletion_time",
        r"**Vesicle depletion:** a temporary drop in what a synapse can release after a burst, as its ready vesicles are used up (see `depletion_base`).

How quickly used vesicles are replaced (time constant). Longer means a burst leaves the synapse weak for longer.

**Values:** default 100 ms.",
    ),
    // ----- connections -----
    (
        "connection",
        "from",
        r"The neurons that send: populations, sets, neuron names or ranges of names (`in-{1:5:1}`), or a list of them.

**Note:** for `one_to_one`, the order written pairs them with the receivers. Random patterns choose among them.",
    ),
    (
        "connection",
        "to",
        r"The neurons that receive. Written like `from`. The synapses belong to these neurons.",
    ),
    (
        "connection",
        "pattern",
        r"Which senders connect to which receivers:

- `all_to_all` (default): every sender to every receiver.
- `one_to_one`: the first sender to the first receiver, the second to the second, and so on. Needs as many senders as receivers.
- `fan_in`: each receiver gets `count` different senders, picked at random (all of them, if there are fewer).
- `random`: each sender–receiver pair is connected with `probability`.

**Note:** a neuron never connects to itself unless `self=true`. `within` drops pairs that are too far apart (random patterns then choose only among nearby senders). Random choices come from the Run page's seed.",
    ),
    (
        "connection",
        "count",
        r"For `fan_in`: how many senders each receiver gets. If fewer are available (after `within` and `self`), the receiver gets all of them.

**Values:** a whole number; required for `fan_in`, and an error with other patterns.",
    ),
    (
        "connection",
        "probability",
        r"For `random`: the chance that each sender–receiver pair is connected. Each receiver gets about `probability × number of senders` connections.

**Values:** from 0 to 1; required for `random`, and an error with other patterns.",
    ),
    (
        "connection",
        "within",
        r"Only connects neurons at most this far apart (in µm, measured between their positions). Use it for local wiring, such as each neuron connecting only to its neighbors.

If the network has a `shape`, the distance is the length of the shortest way inside it: how far the axon has to reach.

**Note:** for `fan_in` and `random`, the random choice is made only among senders within range.

**Values:** default: any distance.",
    ),
    (
        "connection",
        "self",
        r"Lets a neuron that is in both `from` and `to` connect to itself (an autapse).

**Values:** default false.",
    ),
    (
        "connection",
        "type",
        r"A synapse type to take settings from. Settings written on the connection replace the type's.",
    ),
    // ----- learning rules -----
    (
        "learningRule",
        "name",
        r"The rule's name, used in synapses' `learning=`.

**Values:** unique, and not `flat` (built in: no learning).",
    ),
    (
        "learningRule",
        "rule",
        r"**Spike-timing-dependent plasticity (STDP):** learning in which a synapse's change in strength depends on the timing of the presynaptic neuron's (the sender's) and the postsynaptic neuron's (the receiver's) spikes. A presynaptic spike shortly before a postsynaptic one strengthens the synapse (potentiation); one shortly after weakens it (depression). These rules are variants of it.

Which spike-timing rule to use. All but `istdp` follow the same idea: a synapse that helped make the receiver fire gets stronger, and one whose spike came just after the receiver fired gets weaker. The fourth, `istdp`, is for inhibitory synapses and works differently (see below).

- **Strengthening**, when the receiver fires: every spike that arrived through the synapse since the receiver last fired counts, more the closer it was to this spike.
- **Weakening**, when a spike arrives soon after the receiver fired: more the sooner it came; only the receiver's most recent spike counts.

This is **nearest-neighbor** pairing: each spike pairs with the other neuron's spikes back to the previous one of its own. `stdp_triplet` pairs every spike with every other (all-to-all). A spike that makes the receiver fire again is weakened for the earlier spike and strengthened for the new one.

The rules differ in their timing windows and in how they treat the weight limits:

- `stdp_hard`: exponential windows; changes simply stop at the synapse's `limits`.
- `stdp_soft`: like `stdp_hard`, but changes shrink as the weight approaches a limit, so weights settle smoothly. Without `limits` it behaves like `stdp_hard`.
- `stdp_alpha`: an alpha-shaped window (`baseline`, `time`, `rate`).
- `stdp_mu`: Gütig et al.'s (2003) **μ soft bounds**: each change is scaled by the room left before the limit it moves toward, as a fraction of the range between the limits, to the power `mu`. `mu=0` is `stdp_hard`; `mu=1` is multiplicative; values in between (0.02 to 0.1 in the paper) let weights spread out instead of piling up at the limits. Unlike `stdp_soft`, the scale doesn't depend on the units of the weights. Needs finite `limits` (without them it behaves like `stdp_hard`).
- `stdp_triplet`: the **triplet rule** (Pfister & Gerstner 2006), all-to-all: potentiation grows with how much the receiver fired recently (`triplet_potentiation`, `triplet_time`), which captures the frequency dependence of real STDP. With `homeostatic_rate`, depression scales with the square of the receiver's recent rate over that rate, so a learning neuron settles near it (sliding threshold, as in Clopath et al. 2010). Changes stop at the `limits`.
- `istdp`: **inhibitory plasticity** (Vogels et al. 2011), for inhibitory synapses onto excitatory neurons (`time`, `rate`, `target_rate`). It holds the receiver near a target rate: a receiver that fires too much gets more inhibition, one that fires too little gets less. Spike order doesn't matter: inhibition that arrives close to a receiver spike, before or after, strengthens, and every arriving spike also weakens the synapse by a fixed amount. With an excitatory synapse it would do the opposite of what's wanted.

**Note:** a receiver's `plasticity_gain` scales the changes. With three-factor learning, they become marks for reward-based learning instead. Both apply to `istdp` like any rule; a receptor with `rules` that doesn't name it leaves it alone.",
    ),
    (
        "learningRule",
        "mu",
        r"For `stdp_mu`: how soft the bounds are. A change toward the upper limit is multiplied by

`((max − w) / (max − min))^mu`

and one toward the lower limit by `((w − min) / (max − min))^mu`.

- `w`: the weight; `min`, `max`: the synapse's `limits`

`mu=0` gives additive STDP with hard bounds: weights pile up at the limits. `mu=1` gives multiplicative STDP: weights settle in the middle and competition is weak. Small values (Gütig et al. use 0.02 to 0.1) keep competition while spreading the weights out.

**Values:** required; 0 or more.",
    ),
    (
        "learningRule",
        "triplet_potentiation",
        r"For `stdp_triplet`: the triplet term A₃⁺. When the receiver fires, the weight changes by

`r₁ × (potentiation + triplet_potentiation × o₂)`

- `r₁`: the synapse's trace of its inputs, `Σ e^(−d/potentiation_time)` over all earlier inputs
- `o₂`: the receiver's slow trace of its own earlier spikes, `Σ e^(−d/triplet_time)`, taken just before this spike

and when an input arrives, by `−depression × o₁`, where `o₁ = Σ e^(−d/depression_time)` over all the receiver's earlier spikes. So potentiation grows with the receiver's rate: low rates give net depression, high rates net potentiation. With `triplet_potentiation=0` this is all-to-all pair STDP.

The minimal visual-cortex fit of Pfister & Gerstner (2006): `potentiation≈0`, `triplet_potentiation=6.5e-3`, `depression=7.1e-3`, `potentiation_time=16.8 ms`, `depression_time=33.7 ms`, `triplet_time=114 ms` (for weights between 0 and 1).

**Values:** default 0.",
    ),
    (
        "learningRule",
        "triplet_time",
        r"For `stdp_triplet`: the time constant of the receiver's slow trace `o₂` (see `triplet_potentiation`).

**Values:** default 114 ms.",
    ),
    (
        "learningRule",
        "homeostatic_rate",
        r"For `stdp_triplet`: turns on sliding depression. Depression is multiplied by

`(ν̄ / homeostatic_rate)²`

- `ν̄`: the receiver's firing rate averaged over `homeostatic_window`

so a neuron firing above this rate depresses its inputs more, and one firing below it less, until learning holds it near this rate (a sliding threshold, as in the BCM theory and Clopath et al. 2010).

**Values:** above 0. Default: none (fixed depression).",
    ),
    (
        "learningRule",
        "homeostatic_window",
        r"For `stdp_triplet` with `homeostatic_rate`: the time over which the receiver's rate is averaged. Long windows (seconds) are stable; short ones make depression follow every burst.

**Values:** default 1 s.",
    ),
    (
        "learningRule",
        "depression",
        r"**Depression:** long-term depression, or LTD, weakens a synapse when a presynaptic neuron (the sender) fires shortly after a postsynaptic neuron (the receiver).

For `stdp_hard` and `stdp_soft`: how much a badly timed spike weakens the synapse. A spike arriving Δ after the receiver fired changes the weight by

`−depression × e^(−Δ/depression_time)`

- `Δ`: the time between the receiver's last spike and this spike's arrival
- `depression`, `depression_time`: settings of this rule

For `stdp_soft`, the change is also multiplied by `w − min`: the weight's distance above its lower limit.

**Values:** required; in weight units, so choose it relative to your weights. A negative value makes late spikes strengthen the synapse instead: the change then heads for `max`, so `max` stops it (and `stdp_soft` scales it by `max − w`).",
    ),
    (
        "learningRule",
        "depression_time",
        r"**Depression window:** how long after a postsynaptic spike a presynaptic spike can come and still cause long-term depression. Its time constant sets how quickly the effect falls off as the gap grows.

For `stdp_hard` and `stdp_soft`: how long after the receiver fires a spike still weakens the synapse (the window's time constant). Spikes arriving several times later than this barely matter.

**Values:** required.",
    ),
    (
        "learningRule",
        "potentiation",
        r"**Potentiation:** long-term potentiation, or LTP, strengthens a synapse when a presynaptic neuron (the sender) fires shortly before a postsynaptic neuron (the receiver).

For `stdp_hard` and `stdp_soft`: how much well-timed spikes strengthen the synapse. When the receiver fires, the weight changes by

`potentiation × Σ e^(−d/potentiation_time)`

- `Σ`: a sum over every spike that came through this synapse since the receiver's previous spike
- `d`: for each of those spikes, how long before the receiver's new spike it arrived (so recent inputs count most)
- `potentiation`, `potentiation_time`: settings of this rule

For `stdp_soft`, the change is also multiplied by `max − w`: the weight's distance below its upper limit.

**Values:** required; in weight units. A negative value (anti-Hebbian) makes well-timed spikes weaken the synapse: the change then heads for `min`, so `min` stops it (and `stdp_soft` scales it by `w − min`).",
    ),
    (
        "learningRule",
        "potentiation_time",
        r"**Potentiation window:** how far before a postsynaptic spike a presynaptic spike can come and still cause long-term potentiation. Its time constant sets how quickly the effect falls off as the gap grows.

For `stdp_hard` and `stdp_soft`: how far before the receiver's spike an input still counts for strengthening (the window's time constant). Inputs much earlier than this barely count.

**Values:** required.",
    ),
    (
        "learningRule",
        "baseline",
        r"**STDP window:** the curve that gives the weight change for each time difference between a presynaptic and a postsynaptic spike. The baseline is its value for time differences far from zero.

For `stdp_alpha`: the window's value far from the spike, β. The window is

`α(t) = max(β, e × (1 − β) × x × e^(−x) + β)`, with `x = (t₀ − t) / time`

- `α(t)`: the window's value for a spike `t` away from the receiver's spike
- `β`: this setting, `baseline`
- `e`: Euler's number, 2.718…
- `t₀`: a shift, computed from `β`, that makes α(0) = 0 (no change for exactly simultaneous spikes)
- `time`: this rule's `time` setting

Strengthening sums the window over the inputs since the receiver's previous spike; weakening uses `α(Δ) × e^(−Δ/time)` for a spike arriving Δ after the receiver's spike. Both are multiplied by `rate`.

**Note:** a negative baseline makes poorly timed pairings weaken the synapse.

**Values:** required.",
    ),
    (
        "learningRule",
        "time",
        r"For `stdp_alpha`: the width of the timing window. The window peaks about this long from the spike and fades after a few times this.

For `istdp`: the time constant τ of the timing window. Inhibition arriving within a few τ of a receiver spike, before or after it, strengthens the synapse.

**Values:** required.",
    ),
    (
        "learningRule",
        "rate",
        r"**Learning rate:** a factor that scales the size of every weight change.

For `stdp_alpha`: scales every weight change. Strengthening is never negative and weakening never positive.

For `istdp`: η in the rule's changes:

- when an inhibitory spike arrives Δ after the receiver's last spike: `η × (e^(−Δ/τ) − α)`, so a spike long after weakens the synapse by `η × α`
- when the receiver fires: `η × Σ e^(−d/τ)`, over the inhibitory spikes that arrived since its previous spike, `d` before this one

with `α = 2·r₀·τ / (1 + r₀·τ)` (`r₀`: `target_rate`; `τ`: `time`). For independent spike trains the changes then cancel when the receiver fires at the target rate.

**Values:** required; in weight units.",
    ),
    (
        "learningRule",
        "target_rate",
        r"**Inhibitory plasticity:** the adjustment of inhibitory synapses, which in cortex helps keep excitation and inhibition in balance and holds neurons near a preferred firing rate.

For `istdp`: the receiver's target firing rate `r₀`. Inhibition onto a receiver that fires faster than this strengthens; onto one that fires slower, it weakens, until the receiver fires at about this rate (as far as the synapse's `limits` allow).

**Note:** only the receiver's most recent spike counts in the timing window (Vogels et al. use a trace over all its spikes). The offset `α` is chosen so that the rule still balances at this rate; at very high rates or with a long `time` the two differ a little.

**Values:** required.",
    ),
    // ----- stickiness -----
    (
        "stickiness",
        "name",
        r"The function's name, used in synapses' `stickiness=`.

**Values:** unique; `none` is built in.",
    ),
    (
        "stickiness",
        "time",
        r"How long a synapse must be left alone before its weight starts to stick. Over a gap Δ, the decay factor `d` becomes

`d + (1 − d) × s(Δ)`, with `s(Δ) = 2 × (1 / (1 + e^(−Δ/time)) − ½)`

- `d`: the fraction of the distance to equilibrium the weight would keep under plain `decay` (`e^(−Δ/τ)`)
- `Δ`: the time since the synapse was last used
- `s(Δ)`: the stickiness, from 0 to 1
- `time`: this setting

`s` runs from 0 for short gaps (normal decay) to 1 for gaps much longer than this time (no decay at all). So synapses that are used often decay normally, while one that isn't used for a long time keeps its weight.

**Values:** required.",
    ),
    // ----- modulators -----
    (
        "modulator",
        "name",
        r"The modulator's name, used by `receptors` and `releases`.

**Values:** unique.",
    ),
    (
        "modulator",
        "clearance_time",
        r"**Clearance:** the removal of a neuromodulator after its release, by reuptake into cells and by enzymes that break it down. It limits how long the modulator's effect lasts.

How quickly the modulator is cleared away after a release. Each release that reaches a neuron adds

`c(t) = amplitude × e^(−(t − arrival) / clearance_time)`

- `c(t)`: that release's concentration at the neuron at time `t`
- `amplitude`: the released `amount`, weakened by `falloff` over the distance
- `arrival`: when the release reached the neuron (after `latency` and travel at `speed`)

and the concentration is the sum of all of them. Longer clearance lets releases overlap and build up; shorter makes each one a brief pulse.

**Values:** required; positive.",
    ),
    (
        "modulator",
        "reach",
        r"How far a release spreads, in µm. Neurons farther than this from the releasing neuron aren't affected at all. Use it for local signaling.

**Values:** default: everywhere.",
    ),
    (
        "modulator",
        "speed",
        r"How fast a release spreads. A neuron at distance `d` (from the releasing neuron) receives it `latency + d / speed` after the spike.

**Values:** default: instantly.",
    ),
    (
        "modulator",
        "latency",
        r"The delay between a spike and its release starting to spread.

**Note:** with several shards, the shortest latency in the network (or 1 ms, whichever is less) limits how far ahead shards can run independently. Very short latencies therefore slow down multi-shard runs.

**Values:** default 1 ms.",
    ),
    (
        "modulator",
        "falloff",
        r"Weakens releases with distance. A neuron at distance `d` receives

`amount × e^(−d / falloff)`

- `amount`: what the releasing neuron releases (its `releases.amount`)
- `d`: the distance between the releasing neuron and the receiving one

so at a distance of `falloff`, about a third of the release arrives.

**Values:** default: no weakening (full strength everywhere within `reach`).",
    ),
];

#[cfg(test)]
mod tests {
    use super::DETAILS;
    use crate::schema::RECORDS;

    #[test]
    fn every_key_has_details_and_every_detail_a_key() {
        for r in RECORDS {
            for k in r.keys {
                assert!(
                    DETAILS.iter().any(|(rec, key, _)| *rec == r.name && *key == k.key),
                    "no details for {}.{}",
                    r.name,
                    k.key
                );
            }
        }
        for (rec, key, _) in DETAILS {
            assert!(
                RECORDS
                    .iter()
                    .any(|r| r.name == *rec && r.keys.iter().any(|k| k.key == *key)),
                "details for {rec}.{key}, which isn't a key"
            );
        }
    }
}
