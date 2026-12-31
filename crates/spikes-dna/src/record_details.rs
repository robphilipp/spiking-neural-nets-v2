//! What each record of the description language is for, for the reference pages in `docs/network-language/`
//! (written by `crates/spikes-dna/tests/reference.rs`): its purpose, what it does, and, where one applies, its
//! equation with every symbol defined. Markdown with LaTeX math (`$…$`, `$$…$$`), which the app's help drawer and
//! GitHub render; the editor never shows it (its hover help is [`crate::schema_details`]).
//!
//! [`MATH_SUMMARIES`] gives the reference's tables a typeset version of the one-line key summaries that contain a
//! formula (the schema's own summaries stay plain text, for the editor's completions and hover).
//!
//! Every record has an entry, and every summary with a formula a typeset one (the reference's tests check). Keep the
//! equations true to `spikes-model`.

/// `(record, details)`.
pub static RECORD_DETAILS: &[(&str, &str)] = &[
    (
        "network",
        r#"**Purpose:** the whole description: one record per file, holding lists of everything in the network.

**What it does:** each key is a list of one kind of thing. Types, learning rules, stickiness functions and modulators are defined once by name and referred to elsewhere. Neurons are numbered in the order written: the `neurons` list first, then each population in turn. Sets are read in order, so a set can only include sets above it. A network needs at least one neuron, in `neurons` or `populations`; every other list is optional.

The network file doesn't hold the network's input, how long it runs, what is recorded or the seed: those are set on the Inputs and Run pages (or on the command line)."#,
    ),
    (
        "node",
        r#"**Purpose:** names another machine (a node agent) that part of the network may run on, besides the engine itself (`main`).

**What it does:** neurons, populations and sets can then be pinned to it with `node=<name>`. Only the name is given here; which machine each name means is set in Settings, so the same file works on different clusters. On the engine alone, pins to other nodes are dropped."#,
    ),
    (
        "neuronSettings",
        r#"**Purpose:** every setting a neuron can have. Neuron types, single neurons and populations all take these keys, and anything not given has the default shown.

**What it does:** `dynamics` picks the kind of neuron, and with it which other keys apply (a key marked *Only for* is ignored for other dynamics). A neuron fires when its tested potential reaches its threshold:

$$
u + \eta + b + h - \vartheta_a + m\,c \;\ge\; \theta \cdot g_\theta
$$

- $u$: the membrane potential (mV)
- $\eta$: relative refractoriness, $\eta(s) = -\eta_0 / s$, where $\eta_0$ is `relative_refractoriness` and $s$ the ms since the refractory period ended
- $b$, $h$: the excitability shifts from `intrinsic_plasticity` and `homeostasis` (mV)
- $\vartheta_a$: the threshold rise from `threshold_adaptation` (mV)
- $m\,c$: direct excitation from modulators: a receptor's `direct_potential` $m$ times the concentration $c$, summed over receptors
- $\theta$: `threshold` (`tonic_on_threshold` for a bistable integrator)
- $g_\theta$: the receptors' threshold gain, $\max(0, 1 + \alpha_\theta c)$ multiplied over receptors; 1 without modulators

An integrator's potential leaks toward its leak reversal $E_L$ between inputs, with Ornstein–Uhlenbeck noise, and never falls below its resting potential; an arriving spike adds its value:

$$
u(t + \Delta) = \max\!\Big(u_\text{rest},\; E_L + \big(u(t) - E_L\big)\, e^{-\Delta/\tau_m} + \sigma \sqrt{\tfrac{\tau_m}{2}\big(1 - e^{-2\Delta/\tau_m}\big) / 1\,\text{ms}}\;\xi\Big),
\qquad
u \leftarrow \max\!\big(u_\text{rest},\; u + J\big), \quad J = s\, w\, V_\text{spike}\, g
$$

With a reversal potential $E$ for the input's sign (`excitatory_reversal`, `inhibitory_reversal`), the jump is scaled by the driving force, the exact effect of a brief conductance pulse: $J \cdot (E - u)/(E - E_L)$, never past $E$.

- $\Delta$: the time since the neuron's previous event
- $u_\text{rest}$: `resting_potential`, the floor; $E_L$: `leak_reversal` (0 unless given); $\tau_m$: `decay_time`; $\sigma$: `membrane_noise`
- $\xi$: a standard normal random number
- $s$: $+1$ for an excitatory synapse, $-1$ for an inhibitory one; $w$: the synapse's weight
- $V_\text{spike}$: the *sender's* `spike_potential`
- $g$: the receiver's excitatory or inhibitory gain from its receptors, $\max(0, 1 + \alpha c)$; 1 without modulators

After an integrator crosses the threshold, the spike leaves after $\tau_\text{rise}\,(\min(\theta, u_\text{after}) - u_\text{before})/\theta$, where $\tau_\text{rise}$ is `rise_time` and $u_\text{before}$, $u_\text{after}$ are the tested potentials just before and after the input. The potential then resets to `reset_potential` ($u_\text{rest}$ unless given) and inputs are lost for `refractory_period`. Resonators follow [resonance](#record-resonance) instead of the leak."#,
    ),
    (
        "neuronType",
        r#"**Purpose:** a named set of neuron settings, so many neurons can share them.

**What it does:** neurons and populations take it with `type=<name>`, and can override any setting. A type can start from another with `extends=<name>`. A setting's value is the first of: the neuron's (or population's) own; its type's; the types that type extends, nearest first; the default. An override replaces the whole key (a neuron's `resonance=(…)` replaces its type's entire `resonance`)."#,
    ),
    (
        "neuron",
        r#"**Purpose:** a single neuron, with its own name and position. Use it for a few special neurons (a gate, a teacher, a readout); use [population](#record-population) for groups.

**What it does:** the neuron takes its settings from its `type`, overridden by any written here. Its name is how connections and sets refer to it. Its position sets conduction delays, `within` limits and how far modulators reach it."#,
    ),
    (
        "population",
        r#"**Purpose:** many neurons that share settings, placed in one go.

**What it does:** it makes neurons named `<name>-0`, `<name>-1`, …, `<name>-(n−1)` (unless `positions` names them), and its name stands for all of them in connections and sets. It takes one placement: `positions`, `random`, `grid`, `line` or `ring`. `count` gives $n$ for `random`, `line` and `ring`; a grid's size comes from its shape, and listed positions from their number. Like a single neuron, it takes a `type` and can override any neuron setting."#,
    ),
    (
        "shape",
        r#"**Purpose:** says what the network has to fit in, such as a curved body.

**What it does:** every neuron has to be inside the shape. One that isn't is an error, with its name, its coordinates and how far outside it is. (Of a population's neurons, the first ten are named and the rest counted.) The 3D view draws the shape around the network. It doesn't move or place neurons.

Each connection takes the shortest way inside the shape: a straight line where that fits, and otherwise around the bend, along the inner wall. That way's length $d$ sets the connection's delay, $\text{delay} + d / v$ (with $v$ the sender's `conduction_speed`), and is what `within` limits. It is at most about half a percent longer than the shortest there is. The 3D view draws the ways they take: point at one for its length and delay."#,
    ),
    (
        "body",
        r#"**Purpose:** says how the network's muscles bend a body, such as a worm's, so that the body chart and the 3D view can draw it.

**What it does:** it bends, at each place, toward the side whose [muscles](#record-muscle) fire more. Each muscle's pull $p$ is its recent rate in Hz, times its strength:

$$
p \leftarrow p + \frac{s}{\tau_p} \ \text{at each spike},
\qquad
p \leftarrow p\, e^{-\Delta/\tau_p} \ \text{between spikes}
$$

At each place along the body, $P_\text{back}$ and $P_\text{belly}$ are the pulls of each side's muscles near it, averaged. The bend $\kappa$ there follows them:

$$
\tau_f \frac{d\kappa}{dt} = \kappa_\text{max} \tanh\!\left(\frac{P_\text{back} - P_\text{belly}}{D}\right) - \kappa
$$

- $s$: the muscle's `strength`
- $\tau_p$: `pull_time`; $\Delta$: the time since the muscle's last spike
- $\tau_f$: `follow_time`
- $D$: `full_difference`
- $\kappa_\text{max}$: `most_bend`; $\kappa$ is above 0 where it bends toward the back

It's a picture of what the muscles do, not a simulation of a body: it has no weight and nothing to push against. The neurons stay where they are for connections and delays. They only feel the bend if their [stretch](reference-neuron-settings.md#record-stretch) says so; without that, the simulation is the same as without a body."#,
    ),
    (
        "muscle",
        r#"**Purpose:** makes a neuron a muscle, which pulls on the network's [body](#record-body).

**What it does:** the neuron is simulated like any other, and each of its spikes is also a twitch that bends the body toward its `side`, near the neuron's place along the body."#,
    ),
    (
        "touch",
        r#"**Purpose:** lets you touch the network's [body](reference-network.md#record-body) with the mouse, and see what it does about it.

**What it does:** the neuron feels the stretch of the body from `behind` it to `ahead` of it. While you touch that, it gets random input: a Poisson process with `rate`, each of `input`. So all neurons that feel the place get input, at times of their own.

A neuron needn't feel where its cell body is: many touch neurons feel along a fiber that runs far from it. With `ahead` alone, it feels from its cell body forward."#,
    ),
    (
        "stretch",
        r#"**Purpose:** lets a neuron feel the network's [body](reference-network.md#record-body) bend, which closes the loop from the neurons to the muscles, the body and back.

**What it does:** the neuron's potential $u$ gets a drive that goes with the bend $\kappa$, averaged over the stretch from `behind` the neuron to `ahead` of it:

$$
\frac{du}{dt} = \dots + S\,(b - \bar b), \qquad b = \pm\frac{\langle\kappa\rangle}{\kappa_\text{max}}, \qquad \tau \frac{d\bar b}{dt} = b - \bar b
$$

- $S$: `strength`
- $\pm$: + for `side=back`, − for `side=belly`
- $\kappa_\text{max}$: the body's `most_bend`
- $\tau$: `fade_time`; without it, $\bar b = 0$

**When:** the body feels a muscle's spike 5 ms later, and the neurons get their drive once a millisecond, 1 ms after it is worked out.

**Input lost:** as all input from outside, what arrives during a neuron's refractory period does nothing."#,
    ),
    (
        "background",
        r#"**Purpose:** a neuron that is active at rest, or that gets what the rest of a brain would send it, without an input file.

**What it does:** the same as an input file's `poisson` source for these neurons, with `rate` as its `hz` and `input` as its `mv`: each neuron gets its inputs at the times of a Poisson process of its own, from the start of the run to its end.

**Speed:** from 200 Hz on, an integrator (`monostable_integrator`) with `membrane_noise=0 mV`, and without modulator receptors that move its potential or threshold, draws these inputs itself, which is about twice as fast. The others get them as events. It's the same random process either way.

**In a replay:** the recorded spikes are played, so the background does nothing."#,
    ),
    (
        "tube",
        r#"**Purpose:** a tube around a line that may bend, with one radius or a changing one.

**What it does:** it is every point $\mathbf p$ within the radius of the center line,

$$
\lVert \mathbf p - \mathbf c(s) \rVert \le R(s) \quad \text{for some } s
$$

- $\mathbf c(s)$: the center line, a smooth curve through `points` (a centripetal Catmull–Rom spline), or $\mathbf c(s) = (x(s), y(s), z(s))$ with the formulas `x`, `y` and `z`
- $R(s)$: `radius`; when it is a list, it changes evenly from each point to the next, and it can be a formula like the others
- $s$: the place along the line; in formulas, from 0 at one end to 1 at the other

So the ends are round, and reach $R$ beyond the first and last point. Where the radius grows fast, as from 0 at an end, the places a little further along reach around it: such an end is blunt, not pointed. (Formulas are looked up at 4,097 places when the file is read, and the tube is made of straight pieces, off by at most a thousandth of its largest radius.)"#,
    ),
    (
        "namedPosition",
        r#"**Purpose:** gives one of a population's neurons its own name, as well as its position.

**What it does:** written as an item of `positions=[(name=…, at=…), …]`, it replaces the usual `<population>-<i>` name, so connections and sets can refer to that neuron directly."#,
    ),
    (
        "randomPlacement",
        r#"**Purpose:** places a population's neurons at random, uniformly in a box or a ball.

**What it does:** each of the $n$ neurons (`count`) is placed independently with uniform density over the region. The positions come from the population's `seed` and name only, so they don't change when other parts of the file change, and a different `seed` gives a different layout. Give exactly one of `box` or `ball`."#,
    ),
    (
        "box",
        r#"**Purpose:** a rectangular region, for random placement.

**What it does:** a neuron's position is drawn as

$$
\mathbf p = \mathbf c + (u_1 s_x,\; u_2 s_y,\; u_3 s_z), \qquad u_1, u_2, u_3 \sim \mathcal U(0, 1)
$$

- $\mathbf c$: `corner`, the lowest corner
- $s_x, s_y, s_z$: `size`, the box's sides (none negative)
- $u_1, u_2, u_3$: independent uniform random numbers between 0 and 1"#,
    ),
    (
        "ball",
        r#"**Purpose:** a spherical region, for random placement.

**What it does:** neurons are spread uniformly through its volume, the points with

$$
\lVert \mathbf p - \mathbf c \rVert \le R
$$

- $\mathbf p$: a neuron's position
- $\mathbf c$: `center`
- $R$: `radius` (positive)"#,
    ),
    (
        "grid",
        r#"**Purpose:** places a population on a regular 3D grid.

**What it does:** it makes $n_x n_y n_z$ neurons, at

$$
\mathbf p_{ijk} = \mathbf o + (i\, d_x,\; j\, d_y,\; k\, d_z),
\qquad 0 \le i < n_x,\; 0 \le j < n_y,\; 0 \le k < n_z
$$

- $\mathbf o$: `origin`, the first neuron's position
- $d_x, d_y, d_z$: `spacing`
- $n_x, n_y, n_z$: `shape`, whole numbers of at least 1

They are numbered with $i$ changing fastest, then $j$, then $k$. No `count`: the shape sets it."#,
    ),
    (
        "line",
        r#"**Purpose:** places a population evenly along a straight line, both ends included.

**What it does:** with $n$ neurons (`count`),

$$
\mathbf p_i = \mathbf a + \frac{i}{n - 1} (\mathbf b - \mathbf a), \qquad i = 0, 1, \dots, n - 1
$$

- $\mathbf a$: `from`, the first neuron's position
- $\mathbf b$: `to`, the last neuron's position

A single neuron goes at $\mathbf a$."#,
    ),
    (
        "ring",
        r#"**Purpose:** places a population evenly around a circle.

**What it does:** with $n$ neurons (`count`), neuron $i$ sits at angle

$$
\varphi_i = \varphi_0 + \frac{2\pi i}{n}, \qquad i = 0, 1, \dots, n - 1,
$$

offset from the center by $(R\cos\varphi_i,\; R\sin\varphi_i)$ in the plane across the axis: $(x, y)$ for `axis=z`, $(y, z)$ for `axis=x`, and $(z, x)$ for `axis=y`.

- $\varphi_0$: `start_angle`
- $R$: `radius`
- the center: `center`"#,
    ),
    (
        "set",
        r#"**Purpose:** a named group of neurons that can mix populations, single neurons, ranges of names and earlier sets.

**What it does:** its name can then be used wherever neurons are expected (a connection's `from` and `to`, another set's `members`). A neuron listed twice is included once. With `node=`, the set's neurons run on that machine, unless they're pinned themselves or by their population; a neuron in several pinned sets goes with the first."#,
    ),
    (
        "intrinsicPlasticity",
        r#"**Purpose:** intrinsic plasticity of excitability (LTP-IE): a neuron that fires becomes easier to fire for a while, independently of its synapses.

**What it does:** the neuron keeps an excitability shift $b$, added to its potential in the threshold test. Each spike raises it, by less as it builds up, and it fades between events:

$$
b \leftarrow b + a\, e^{-(b + b_0)} \quad \text{at each spike},
\qquad
b \leftarrow b\, e^{-\Delta/\tau_b} \quad \text{between events}
$$

- $b$: the excitability shift (mV), 0 to start with
- $a$: `amplitude`, the gain per spike (0 turns it off)
- $b_0$: `step`, which makes every increase $e^{-b_0}$ times smaller
- $\tau_b$: `decay_time`
- $\Delta$: the time since the neuron's previous event

The same decay applies to the shift built up by [homeostasis](#record-homeostasis)."#,
    ),
    (
        "resonance",
        r#"**Purpose:** makes a neuron a resonator (resonate-and-fire): its potential rings at a frequency as it decays, so it responds best to inputs at that rhythm.

**What it does:** the potential $u$ and a partner $x$ turn together in a circle as they shrink:

$$
(x + i u)(t + \Delta) = (x + i u)(t)\; e^{\left(-1/\tau_d \,+\, i\, 2\pi f\right)\Delta}
$$

- $u$: the membrane potential, compared with the threshold; $x$: its partner in the oscillation
- $i$: the imaginary unit
- $f$: `frequency`; $\tau_d$: `damping_time` (0 or less: no damping)
- $\Delta$: the time since the last event

An input adds to $u$, so inputs about $1/f$ apart add up and others partly cancel. A crossing between inputs, as the ringing swings up, is found exactly. A **bistable** resonator that fires settles onto a limit cycle of radius `limit_cycle`, firing once per cycle at the peak. A pulse that leaves the state $(x, u)$ inside the separatrix, $\sqrt{x^2 + u^2} <$ `separatrix`, stops the firing and the neuron rings down to rest."#,
    ),
    (
        "adaptation",
        r#"**Purpose:** spike-frequency adaptation: a current that holds a neuron's firing down while it fires, and fades after it stops.

**What it does:** between events the potential follows

$$
\frac{du}{dt} = -\frac{u}{\tau_m} + I_a(t), \qquad I_a \leftarrow I_a - \frac{a}{\tau_a} \text{ at each spike}, \qquad I_a(t) \propto e^{-t/\tau_a}
$$

- $u$: the membrane potential (mV); $\tau_m$: `decay_time`
- $I_a$: the adaptation current (mV/ms)
- $a$: `amount`; $\tau_a$: `time`

solved exactly between events. Firing steadily at rate $r$, it lowers the potential by about $\tau_m\, r\, a$. Integrators only."#,
    ),
    (
        "thresholdAdaptation",
        r#"**Purpose:** spike-frequency adaptation through the threshold: a neuron that keeps firing needs more input to fire again, and recovers after it stops.

**What it does:** the neuron fires when $u + b + h - \theta \ge \vartheta$, with

$$
\theta \leftarrow \theta + a \text{ at each spike}, \qquad \frac{d\theta}{dt} = -\frac{\theta}{\tau_\theta}
$$

- $\vartheta$: `threshold`; $u$: the membrane potential; $b$, $h$: the intrinsic and homeostatic shifts
- $a$: `amount`; $\tau_\theta$: `time`

solved exactly between events, and included when the next threshold crossing is predicted. Firing steadily at rate $r$, the threshold sits about $\tau_\theta\, r\, a$ higher. It leaves the potential alone."#,
    ),
    (
        "synapticCurrent",
        r#"**Purpose:** a slow synapse, like an NMDA receptor: each signal injects a current with its own time course instead of a jump in the potential.

**What it does:** a signal of weight $w$ (after short-term plasticity and modulation) adds $w/\tau_s$ to a current $I_s$ that then decays, and the potential follows

$$
\frac{du}{dt} = -\frac{u}{\tau_m} + g(u)\,I_s(t), \qquad I_s(t) \propto e^{-t/\tau_s},
\qquad
g(u) = \frac{1}{1 + e^{-(u - u_{1/2})/k}}
$$

- $\tau_s$: `time`; $\tau_m$: the neuron's `decay_time`
- $u_{1/2}$: `half_activation`; $k$: `slope` (without `half_activation`, $g = 1$)
- $u$: the present potential; $g$ is held between updates and taken again at each event at the neuron, and at least every 2 ms while the current could carry the neuron over threshold

Without a gate, one signal raises the potential by $w\,\kappa(t)/\tau_s$ with $\kappa(t) = (e^{-t/\tau_s} - e^{-t/\tau_m})/(1/\tau_m - 1/\tau_s)$, the same total drive as a jump of $w$, spread over about $\tau_s$. Currents with the same time constant and gate add up; crossings of the threshold between events are found and the neuron fires then. Integrators only.

With `ratio` $r$ the synapse is fast and slow at once: the signal also makes its usual jump of $w$, and the current carries $r\,w$ in place of $w$."#,
    ),
    (
        "normalization",
        r#"**Purpose:** settings for synaptic normalization (`normalize`): how a neuron holds the total weight of a group of its incoming synapses.

**What it does:** at each of the receiver's spikes, the total $W = \sum w$ of the synapses with these settings moves toward the target $T$:

$$
W' = W + (T - W)\,\big(1 - e^{-\Delta/\tau}\big),
\qquad
w \leftarrow w - \frac{W - W'}{n} \;\;\text{(subtractive)}
\quad\text{or}\quad
w \leftarrow w\,\frac{W'}{W} \;\;\text{(multiplicative)}
$$

- $T$: `target` (default: the total of the equilibrium weights); $\tau$: `time` (without it, $W' = T$)
- $\Delta$: the time since the receiver's previous spike; $n$: the number of synapses in the group

A weight that would cross its limits stops there, and the others take up the rest."#,
    ),
    (
        "scaling",
        r#"**Purpose:** settings for synaptic scaling: a neuron steers its firing rate toward a target by scaling all these incoming synapses together (Turrigiano et al. 1998).

**What it does:** with the receiver's firing rate $r$,

$$
\frac{d \ln w}{dt} = \frac{1}{T} \left( 1 - \frac{r}{r_0} \right)
$$

The rate isn't estimated: each spike counts on its own. Over a time $\Delta$ a weight grows, and at each of the receiver's spikes it shrinks:

$$
w \leftarrow w\, e^{\Delta/T},
\qquad
w \leftarrow w\, e^{-1/(r_0 T)}
$$

- $r_0$: `target_rate`; $T$: `time`

The growth is computed when a signal arrives at the synapse or the receiver fires, exactly for the time since the last change. A weight stops at its limits."#,
    ),
    (
        "shortTerm",
        r#"**Purpose:** deterministic short-term plasticity (Tsodyks & Markram): signals in quick succession facilitate or depress.

**What it does:** each signal transmits

$$
w \cdot \frac{u\,x}{U}, \quad\text{then}\quad u \leftarrow u + U(1 - u), \quad x \leftarrow x - u\,x
$$

and between signals $u$ relaxes to $U$ with time constant $\tau_F$ and $x$ to 1 with $\tau_D$.

- $U$: `use`; $\tau_F$: `facilitation_time`; $\tau_D$: `recovery_time`
- $u$: the current use; $x$: the fraction of resources available

A signal at rest transmits $w$. Not with `release`."#,
    ),
    (
        "homeostasis",
        r#"**Purpose:** homeostatic intrinsic plasticity: steers a neuron's firing rate toward a target by adjusting its excitability.

**What it does:** the neuron estimates its own rate $r$ (each spike adds $1/\tau_w$, which then fades with time constant $\tau_w$) and its excitability shift $b$ drifts by

$$
\frac{db}{dt} = \kappa\,(r^* - r), \qquad b_\text{min} \le b \le b_\text{max}
$$

- $b$: the excitability shift (mV), added to the potential in the threshold test
- $r^*$: `target_rate`; $r$: the rate estimate (Hz)
- $\kappa$: `strength`, in mV per Hz of error per second
- $\tau_w$: `window`
- $b_\text{min}$, $b_\text{max}$: `min_shift`, `max_shift` (unlimited by default)

It is integrated exactly between events. Firing above the target lowers $b$; silence raises it. [Intrinsic plasticity](#record-intrinsicplasticity)'s `decay_time` also pulls $b$ back toward 0."#,
    ),
    (
        "receptor",
        r#"**Purpose:** lets a neuron respond to a neuromodulator: how strongly it is excited or inhibited, how easily it fires, and how fast its synapses learn.

**What it does:** with $c$ the [modulator](#record-modulator)'s concentration at the neuron, each effect is linear in $c$:

$$
g_e = \max(0, 1 + \alpha_e c), \quad
g_i = \max(0, 1 + \alpha_i c), \quad
g_\theta = \max(0, 1 + \alpha_\theta c), \quad
g_\eta = \max(0, 1 + \alpha_\eta c)
$$

- $g_e$, $g_i$: multiply the neuron's excitatory and inhibitory synaptic input; $\alpha_e$, $\alpha_i$: `excitatory_gain`, `inhibitory_gain`
- $g_\theta$: multiplies its threshold; $\alpha_\theta$: `threshold_gain`
- $g_\eta$: multiplies the STDP changes of its incoming synapses (with `rules`, only of synapses with those learning rules; without, of all); $\alpha_\eta$: `plasticity_gain`
- $m\,c$ is added to the tested potential, with $m$ the `direct_potential`
- a decaying synapse relaxes toward its equilibrium at $1 + \alpha_\delta c$ times its usual rate (with `rules`, only synapses with those learning rules); $\alpha_\delta \ge 0$: `decay_gain`

Gains of several receptors multiply; direct potentials add. `plasticity_gain=-1` switches learning off while $c \ge 1$.

**Three-factor learning:** with `eligibility_time` $\tau_e$ and `learning_rate` $\kappa$, STDP changes go into an eligibility trace $e(t)$ on each synapse, fading with $\tau_e$, and the weight changes only while the modulator is present:

$$
\Delta w = \kappa \int e(t)\, c(t)\, dt \qquad (t \text{ in seconds})
$$"#,
    ),
    (
        "modulatorRelease",
        r#"**Purpose:** makes a neuron release a neuromodulator each time it spikes.

**What it does:** each spike releases `amount` $A$ of the [modulator](#record-modulator), which spreads out from the neuron and fades as that modulator's settings say. A neuron at distance $d$ then has

$$
c(t) = A\, e^{-d/\lambda}\; e^{-(t - t_\text{arrival})/\tau_c}
$$

from that release, where $\lambda$ is the modulator's `falloff`, $\tau_c$ its `clearance_time` and $t_\text{arrival}$ when the release reached the neuron. Releases add up."#,
    ),
    (
        "synapseSettings",
        r#"**Purpose:** every setting a synapse can have. Synapse types and connections take these keys.

**What it does:** when a spike crosses the synapse, the receiver's potential changes by

$$
s \cdot w \cdot V_\text{spike} \cdot g
$$

- $s$: `sign`, $+1$ excitatory or $-1$ inhibitory (by default from the sender's `inhibitory`)
- $w$: the weight: starts at `weight` (a number, or drawn with `uniform(low, high)` or `normal(mean, sd)`), then changes by learning, decay, noise and normalization within `limits`
- $V_\text{spike}$: the sender's `spike_potential`
- $g$: the receiver's excitatory or inhibitory gain from its [receptors](#record-receptor)

It arrives after

$$
t_\text{arrival} = t_\text{spike} + \text{delay} + d / v
$$

- delay: this `delay`
- $d$: the straight-line distance between the two neurons, or the length of the shortest way inside the network's [shape](#record-shape), if it has one
- $v$: the sender's `conduction_speed`

Weight noise of size $\sigma_w$ (`weight_noise`) adds $\sigma_w\sqrt{\Delta/1\,\text{ms}}\;\xi$ over a gap $\Delta$, with $\xi$ a standard normal number."#,
    ),
    (
        "synapseType",
        r#"**Purpose:** a named set of synapse settings, so many connections can share them.

**What it does:** connections take it with `type=<name>` and can override any setting; a type can start from another with `extends=<name>`. A setting's value is the first of: the connection's own; its type's; the types that type extends; the default. An override replaces the whole key. Every connection needs a `weight`, from itself or its type."#,
    ),
    (
        "decay",
        r#"**Purpose:** makes a weight relax back toward its equilibrium when nothing changes it, so learning fades unless it's renewed.

**What it does:** over a gap $\Delta$ the weight becomes

$$
w \leftarrow w_\text{eq} + (w - w_\text{eq})\, \delta, \qquad \delta = e^{-\Delta/\tau}
$$

- $w$: the weight; $w_\text{eq}$: the synapse's `equilibrium` (by default its initial weight)
- $\tau$: `time`, the decay time constant
- $\Delta$: the time since the synapse was last brought up to date
- $\delta$: the fraction of the distance to equilibrium that remains (raised by [stickiness](#record-stickiness), if any)"#,
    ),
    (
        "limits",
        r#"**Purpose:** bounds a synapse's weight.

**What it does:** the weight is kept within

$$
w_\text{min} \le w \le w_\text{max}
$$

where $w_\text{min}$ is `min` and $w_\text{max}$ is `max`. With `stdp_hard` and `stdp_alpha`, learning stops at a bound; with `stdp_soft`, potentiation is scaled by $(w_\text{max} - w)$ and depression by $(w - w_\text{min})$, so changes shrink near the bounds. Normalization stops a weight at its bounds too. Without limits, a weight is unbounded."#,
    ),
    (
        "release",
        r#"**Purpose:** stochastic transmitter release with short-term plasticity: a spike only sometimes gets through, more often after recent spikes (facilitation) and less often once vesicles run out (depletion).

**What it does:** each arriving spike is transmitted with probability

$$
p = 1 - e^{-C V},
\qquad
C = C_0 + \sum_i \alpha_C\, e^{-\Delta_i/\tau_C},
\qquad
V = \max\!\Big(0,\; V_0 - \sum_j \beta_V\, e^{-\Delta_j/\tau_V}\Big)
$$

- $p$: the release probability
- $C$: facilitation; $C_0$: `facilitation_base`; $\alpha_C$: `facilitation_step`; $\tau_C$: `facilitation_time`; the sum is over every earlier spike that arrived, $\Delta_i$ ago
- $V$: the available vesicles; $V_0$: `depletion_base`; $\beta_V$: `depletion_step`; $\tau_V$: `depletion_time`; the sum is over every earlier successful release, $\Delta_j$ ago

With the defaults, a rested synapse releases with $p = 1 - e^{-50} \approx 1$. `release=()` turns it on with the defaults."#,
    ),
    (
        "connection",
        r#"**Purpose:** wires neurons together: from some senders to some receivers, in a pattern, with synapses of a type.

**What it does:** with $N_\text{pre}$ senders (`from`) and $N_\text{post}$ receivers (`to`), it makes about this many synapses:

| `pattern` | Synapses |
| --- | --- |
| `all_to_all` | $N_\text{pre} N_\text{post}$ |
| `one_to_one` | $N$, the $i$-th sender to the $i$-th receiver ($N_\text{pre} = N_\text{post} = N$) |
| `fan_in` | $N_\text{post} \cdot \min(k, N_\text{pre})$, $k$ different senders per receiver at random, with $k$ the `count` |
| `random` | $p\, N_\text{pre} N_\text{post}$ on average, each pair with probability $p$ (`probability`) |

less any pairs a neuron would make with itself (unless `self=true`) and any farther apart than `within` (random patterns then choose among nearby senders only). The synapses belong to the receivers and take every [synapse setting](#record-synapsesettings), usually from a `type`. Random choices come from the run's seed."#,
    ),
    (
        "learningRule",
        r#"**Purpose:** spike-timing-dependent plasticity (STDP): a rule for how synapses that use it (`learning=<name>`) strengthen and weaken with the timing of spikes.

**What it does:** a synapse changes when its receiver fires (potentiation, from the inputs since the receiver's previous spike) and when an input arrives after the receiver fired (depression; an input that causes a spike gets both). Only the receiver's most recent spike counts (nearest-neighbor pairing; `stdp_triplet` is all-to-all). Below, $d_k$ is how long before the receiver's spike input $k$ arrived, and $\Delta$ the time from the receiver's last spike to an input's arrival.

`stdp_hard` and `stdp_soft`:

$$
\Delta w_\text{receiver spike} = A_+ \sum_k e^{-d_k/\tau_+},
\qquad
\Delta w_\text{input} = -A_-\, e^{-\Delta/\tau_-}
$$

- $A_+$, $\tau_+$: `potentiation`, `potentiation_time`; $A_-$, $\tau_-$: `depression`, `depression_time`
- `stdp_hard` stops at the [limits](#record-limits); `stdp_soft` scales potentiation by $(w_\text{max} - w)$ and depression by $(w - w_\text{min})$

`stdp_alpha`, with learning rate $\eta$ (`rate`), time constant $\tau$ (`time`) and baseline $\beta$ (`baseline`):

$$
\alpha(t) = \max\!\Big(\beta,\; e\,(1 - \beta)\, x\, e^{-x} + \beta\Big),
\qquad x = \frac{t_0 - t}{\tau}
$$

- $t_0$: the offset where $\alpha$ crosses zero, solving $e\,(1-\beta)\,y\,e^{-y} + \beta = 0$ for $y = t_0/\tau$
- a receiver spike adds $\eta \sum_k \alpha(-d_k)$, in total at least $\eta\beta$ per input and never negative; an input adds $\eta\, \alpha(\Delta)\, e^{-\Delta/\tau}$ when that is negative

`istdp` (Vogels et al. 2011), with learning rate $\eta$ (`rate`), time constant $\tau$ (`time`) and target rate $r_0$ (`target_rate`):

$$
\Delta w_\text{receiver spike} = \eta \sum_k e^{-d_k/\tau},
\qquad
\Delta w_\text{input} = \eta \left( e^{-\Delta/\tau} - \alpha \right),
\qquad
\alpha = \frac{2 r_0 \tau}{1 + r_0 \tau}
$$

It holds the receiver near $r_0$: above it inhibition grows, below it shrinks. Neuromodulation scales it like any rule.

`stdp_mu` (Gütig et al. 2003) uses the exponential windows of `stdp_hard`, each change multiplied by the room left before the limit it moves toward, as a fraction of the range, to the power $\mu$ (`mu`):

$$
\Delta w^{+} \propto \Big(\frac{w_\text{max} - w}{w_\text{max} - w_\text{min}}\Big)^{\mu},
\qquad
\Delta w^{-} \propto \Big(\frac{w - w_\text{min}}{w_\text{max} - w_\text{min}}\Big)^{\mu}
$$

`stdp_triplet` (Pfister & Gerstner 2006), all-to-all, with traces $r_1 = \sum e^{-d/\tau_+}$ of the synapse's inputs and $o_1 = \sum e^{-d/\tau_-}$, $o_2 = \sum e^{-d/\tau_y}$ of the receiver's spikes:

$$
\Delta w_\text{receiver spike} = r_1 \big(A_2^+ + A_3^+\, o_2\big),
\qquad
\Delta w_\text{input} = -A_2^-\, o_1 \cdot \big(\bar\nu / \nu_0\big)^2
$$

- $A_2^+$: `potentiation`; $A_3^+$: `triplet_potentiation`; $A_2^-$: `depression`
- $\tau_+$, $\tau_-$, $\tau_y$: `potentiation_time`, `depression_time`, `triplet_time`; $o_2$ is taken just before the spike
- $\bar\nu$: the receiver's rate averaged over `homeostatic_window`; $\nu_0$: `homeostatic_rate` (without it, the factor is 1)"#,
    ),
    (
        "stickiness",
        r#"**Purpose:** protects learned weights from [decay](#record-decay): a synapse left alone for long stops fading.

**What it does:** over a gap $\Delta$, it raises the fraction $\delta$ of the distance to equilibrium that the weight keeps:

$$
\delta \leftarrow \delta + (1 - \delta)\, \sigma(\Delta),
\qquad
\sigma(\Delta) = 2\left(\frac{1}{1 + e^{-\Delta/\tau_s}} - \frac12\right)
$$

- $\delta$: the decay's factor, $e^{-\Delta/\tau}$
- $\sigma(\Delta)$: the stickiness, from 0 (no gap) toward 1 (a long gap)
- $\tau_s$: `time`
- $\Delta$: the time since the synapse was last brought up to date

Synapses use it with `stickiness=<name>`; `none` is built in and is the default."#,
    ),
    (
        "modulator",
        r#"**Purpose:** a neuromodulator (dopamine, acetylcholine, …): a chemical that neurons with `releases` send out when they spike and that neurons with `receptors` respond to.

**What it does:** a release by a neuron at distance $d$ reaches another neuron at $t_\text{spike} + t_\text{lat} + d/v$, unless $d$ is beyond the `reach`, and then fades:

$$
c(t) = A\, e^{-d/\lambda}\; e^{-(t - t_\text{arrival})/\tau_c}
$$

- $c(t)$: the concentration from that release; a neuron's concentration is the sum over releases
- $A$: the released `amount`
- $\lambda$: `falloff` (none by default)
- $\tau_c$: `clearance_time`
- $t_\text{lat}$: `latency`; $v$: `speed` (instant by default)

Nothing runs on a clock: each release is computed exactly where and when it's needed, and is kept for 60 s or 20 clearance times, whichever is longer."#,
    ),
];

/// Typeset versions of the one-line key summaries that contain a formula: `(record, key, summary)`.
pub static MATH_SUMMARIES: &[(&str, &str, &str)] = &[
    (
        "synapticCurrent",
        "magnesium",
        r"Voltage gate from the NMDA receptor's Mg²⁺ block (Jahr & Stevens 1990) at this concentration in mM, for neurons with real potentials (`leak_reversal`): $1/(1 + [\text{Mg}]/3.57\, e^{-0.062\,u})$. Instead of `half_activation` and `slope`.",
    ),
    (
        "intrinsicPlasticity",
        "step",
        r"Offset $b_0$ in each spike's increment, $a\, e^{-(b + b_0)}$.",
    ),
    (
        "intrinsicPlasticity",
        "ceiling",
        r"A soft bound $b_\text{max}$ on the excitability gained: each spike adds $a\,(1 - b/b_\text{max})$ instead of $a\, e^{-(b + b_0)}$.",
    ),
    (
        "receptor",
        "excitatory_gain",
        r"Excitatory input $\times\, (1 + \alpha_e c)$.",
    ),
    (
        "receptor",
        "inhibitory_gain",
        r"Inhibitory input $\times\, (1 + \alpha_i c)$.",
    ),
    (
        "receptor",
        "threshold_gain",
        r"Threshold $\times\, (1 + \alpha_\theta c)$.",
    ),
    (
        "receptor",
        "plasticity_gain",
        r"STDP changes $\times\, (1 + \alpha_\eta c)$.",
    ),
    (
        "receptor",
        "rules",
        r"The learning rules $g_\eta$ and $\alpha_\delta$ apply to: a name or a list. Without it, every rule for $g_\eta$, and every decaying synapse for $\alpha_\delta$.",
    ),
    (
        "receptor",
        "decay_gain",
        r"Weight decay rate $\times\, (1 + \alpha_\delta c)$, with $\alpha_\delta \ge 0$.",
    ),
    (
        "receptor",
        "learning_rate",
        r"Three-factor learning: weight change per unit eligibility $\times$ concentration $\times$ second.",
    ),
    (
        "receptor",
        "direct_potential",
        r"$m\,c$ added to the membrane potential, with $m$ this setting.",
    ),
    (
        "modulator",
        "falloff",
        r"Falloff length $\lambda$: amplitude $\times\, e^{-d/\lambda}$ at distance $d$.",
    ),
];
