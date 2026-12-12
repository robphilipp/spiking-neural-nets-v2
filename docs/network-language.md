# The network language

A network is described in a `.boo` file: its neurons, where they are, how they connect, how their synapses learn,
and the neuromodulators they share. This page explains the language and the model behind it, with the equations the
engine computes. [The reference](#reference) at the end lists every key with its units and default.

The editor helps as you type: it completes keys and values, and hovering over a key shows its full help.

What a network file doesn't say: the input the network gets (stimuli and background noise are in an inputs file), how
long it runs, what is recorded, and the random seed. Those are set on the Inputs and Run pages, or on the command line.

## A first example

Two populations, excitatory and inhibitory, wired at random, with learning on the excitatory synapses:

```
// A small balanced network.
(
neuron_types=[
    (name=exc, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms, resting_potential=-10 mV),
    (name=inh, inhibitory=true, threshold=10 mV, decay_time=10 ms, refractory_period=1 ms, resting_potential=-10 mV),
],
synapse_types=[
    (name=ee, weight=0.2, learning=stdp, limits=(min=0, max=1.8)),
    (name=ei, weight=0.5),
    (name=ie, weight=6),
],
populations=[
    (name=exc, type=exc, count=800, random=(box=(corner=[0, 0, 0], size=[500, 500, 500]))),
    (name=inh, type=inh, count=200, random=(box=(corner=[0, 0, 0], size=[500, 500, 500])), seed=2),
],
connections=[
    (from=exc, to=exc, pattern=random, probability=0.1, type=ee),
    (from=exc, to=inh, pattern=random, probability=0.1, type=ei),
    (from=inh, to=exc, pattern=random, probability=0.1, type=ie),
],
learning_rules=[
    (name=stdp, rule=stdp_hard, potentiation=0.02, potentiation_time=20 ms, depression=0.012, depression_time=40 ms),
],
)
```

## Syntax

A file is one **record**: `(key=value, key=value, …)`. A value is a number (with or without a unit), a word, a
record, a **list** `[value, value, …]`, or a call such as `uniform(0, 2)`. A trailing comma is allowed. Comments are
`// to the end of the line` or `/* between these */`. Spaces and line breaks don't matter.

### Numbers and units

A quantity may carry a unit. Without one it is in the base unit (the first one listed below). `u` and `μ` may be
written for `µ`.

| Quantity | Base unit | Also accepted |
| --- | --- | --- |
| potential | mV | V, µV, nV |
| time | ms | h, min, s, µs, ns |
| length | µm | m, cm, mm, nm |
| speed | m/s | cm/s, mm/s, µm/s |
| frequency | Hz | kHz, mHz |
| flux (mV·ms) | µWb | Wb, mWb, nWb |
| angle | rad | deg, ° |

Weights, gains, amplitudes and probabilities are plain numbers.

### Random values

A synapse's `weight` and `equilibrium` can be drawn for each synapse: `uniform(low, high)` or `normal(mean, sd)`.
Random draws come from the run's seed, so the same seed always builds the same network, on any number of shards or
machines.

### Points

Positions are in µm: `[x, y, z]`, cylindrical `(r=…, phi=…, z=…)`, or spherical `(r=…, theta=…, phi=…)` with
$\theta$ measured from the $+z$ axis. Any length unit may be used: `[0, 0, 1 mm]`.

### Naming neurons

Wherever neurons are expected (`from`, `to`, a set's `members`), you may write:

- a population's name, for all its neurons; a population `exc` has neurons `exc-0`, `exc-1`, …
- a set's name;
- a neuron's name;
- a range of names: `input-1{1:7:3}` is `input-11`, `input-14` and `input-17` (start:end:step, end included), and
  `inhib-{1,3,5}` is `inhib-1`, `inhib-3` and `inhib-5`;
- or a list of any of these: `[exc, gate]`.

## How a network is put together

The top-level record has these lists, all optional except that there must be at least one neuron:

| Key | What it holds |
| --- | --- |
| `neuron_types` | Named sets of neuron settings |
| `synapse_types` | Named sets of synapse settings |
| `neurons` | Single neurons, each with a name and a position |
| `populations` | Groups of neurons of one type, placed together |
| `sets` | Named groups of neurons, mixing populations and single neurons |
| `connections` | Which neurons connect to which, and with what synapses |
| `learning_rules` | STDP rules, for synapses' `learning` |
| `stickiness` | Functions that protect learned weights from decay |
| `modulators` | Neuromodulators, for neurons' `receptors` and `releases` |
| `nodes` | Other machines the network may run on, for `node=` |

### Types, overrides and defaults

Every neuron setting has a default (listed in [the reference](#record-neuronsettings)). A **neuron type** gathers
settings under a name; a neuron or population takes them with `type=` and may override any of them. A type may
start from another with `extends=`. The same holds for **synapse types** and connections. So a setting's value is the
first of: the neuron's (or connection's) own, its type's, the types it extends, the default.

An override replaces the whole key: a connection's `limits=(…)` replaces its type's `limits`, so give every field.

### Placing neurons

A neuron in `neurons` has a `position`. A population is placed by one of:

- `positions=[…]`: listed points, in order (or `[(name=…, at=…), …]` to name the neurons too);
- `random=(box=(corner=…, size=…))` or `random=(ball=(center=…, radius=…))`: `count` neurons uniformly at random,
  drawn from the population's `seed`;
- `grid=(origin=…, spacing=[dx, dy, dz], shape=[nx, ny, nz])`: a regular grid;
- `line=(from=…, to=…)`: `count` neurons evenly along a line, both ends included;
- `ring=(center=…, radius=…, axis=z, start_angle=0)`: `count` neurons evenly around a circle.

Positions matter: they set conduction delays, limit connections with `within`, and set how far modulators reach.

Neurons are numbered in the order written: the `neurons` list first, then each population.

## Connections

A connection connects `from` neurons to `to` neurons with a **pattern**:

| Pattern | Connects |
| --- | --- |
| `all_to_all` (default) | every sender to every receiver |
| `one_to_one` | the $i$-th sender to the $i$-th receiver; needs as many senders as receivers |
| `fan_in` | each receiver to `count` different senders, chosen at random |
| `random` | each sender–receiver pair, with `probability` |

`within=150 µm` keeps only pairs at most that far apart (random patterns then choose among nearby senders only). A
neuron doesn't connect to itself unless `self=true`. A connection also takes every synapse setting, usually from a
synapse type (`type=ee`), and needs a `weight` from one or the other.

```
connections=[
    (from=input, to=exc, pattern=fan_in, count=10, weight=uniform(0.5, 1.5), delay=1 ms),
    (from=exc, to=exc, pattern=random, probability=0.05, within=200 µm, type=ee),
    (from=teacher, to=readout, pattern=one_to_one, weight=8, sign=excitatory),
],
```

The synapses belong to the receiving neurons. Two connections between the same pair make two separate synapses.

## The neuron

There are four kinds of neuron, chosen with `dynamics`:

| `dynamics` | Below threshold | At threshold |
| --- | --- | --- |
| `monostable_integrator` (default) | integrates inputs, leaks toward 0 | one spike, reset, refractory period |
| `bistable_integrator` | as above | fires steadily (tonic firing) until the potential has leaked below `tonic_off_threshold` |
| `monostable_resonator` | a damped oscillation: inputs in phase add up, out of phase cancel | one spike, reset |
| `bistable_resonator` | a damped oscillation | fires once per cycle on a stable limit cycle until a pulse knocks it inside the separatrix |

Nothing is simulated on a clock: each neuron is updated when an input reaches it, in closed form, and a resonator
that will cross its threshold between inputs is woken at the exact moment.

### When a neuron fires

A neuron fires when

$$
u + \eta + b + m\,c \;\ge\; \theta \cdot g_\theta
$$

- $u$: the membrane potential
- $\eta$: relative refractoriness, briefly negative after a spike (below)
- $b$: the excitability shift from intrinsic plasticity and homeostasis (below)
- $m\,c$: direct excitation from modulators, `direct_potential` × concentration, summed over receptors
- $\theta$: `threshold` (`tonic_on_threshold` for a bistable integrator)
- $g_\theta$: the receptors' threshold gain, $\max(0, 1 + \alpha_\theta c)$ multiplied over receptors (1 without
  modulators)

### Integrators: leak and input

Between inputs, an integrator's potential leaks toward 0 mV with time constant $\tau_m$ (`decay_time`), with noise
of size $\sigma$ (`membrane_noise`) added, and never falls below the resting potential $u_\text{rest}$:

$$
u(t + \Delta) = \max\!\Big(u_\text{rest},\; \big(u(t) + \sigma \sqrt{\Delta / 1\,\text{ms}}\; \xi\big)\, e^{-\Delta/\tau_m}\Big),
\qquad \xi \sim \mathcal N(0, 1)
$$

An arriving spike adds its value at once, again floored at $u_\text{rest}$:

$$
u \leftarrow \max\!\big(u_\text{rest},\; u + s \cdot w \cdot V_\text{spike} \cdot g\big)
$$

- $s$: $+1$ for an excitatory synapse, $-1$ for an inhibitory one (the synapse's `sign`, by default from the sender's
  `inhibitory`)
- $w$: the synapse's weight at that moment
- $V_\text{spike}$: the sender's `spike_potential`
- $g$: the receiver's excitatory or inhibitory gain from its receptors, $\max(0, 1 + \alpha c)$ (1 without modulators)

Note that integrators leak toward **0**, not toward `resting_potential`. A negative resting potential lets inhibition
pull the potential below 0; a positive one is a floor the potential never leaves.

### Integrators: the spike

When an input lifts the potential over the threshold, the spike leaves after a **rise time** that is shorter when
the input only just tips it over:

$$
\text{delay} = \tau_\text{rise} \cdot \frac{\min(\theta, u_\text{after}) - u_\text{before}}{\theta}
$$

where $u_\text{before}$ and $u_\text{after}$ are the tested potentials just before and after the input, and
$\tau_\text{rise}$ is `rise_time`. Then the potential resets to `resting_potential` and the neuron is **refractory**
for `refractory_period` $\tau_r$: inputs arriving then are lost. After it, **relative refractoriness** makes firing
harder for a while:

$$
\eta(s) = -\frac{\eta_0}{s}
$$

where $\eta_0$ is `relative_refractoriness` (in µWb, which is mV·ms) and $s$ is the time in ms since the refractory
period ended.

### Bistable integrators: tonic firing

A bistable integrator that reaches `tonic_on_threshold` fires steadily at `tonic_rate`, ignoring the refractory
period and rise time. Its potential is capped at `tonic_on_threshold` and keeps leaking; input tops it up. At each
steady spike, if it has leaked below `tonic_off_threshold`, the firing stops. Without input, it lasts about

$$
\tau_m \ln \frac{\theta_\text{on}}{\theta_\text{off}}
$$

(about 100 ms with the defaults: 250 ms, 15 mV and 10 mV).

### Resonators

A resonator's potential $u$ rings as it decays: with its partner $x$, the pair turns in a circle as it shrinks, at
frequency $f$ (`resonance.frequency`) with damping time $\tau_d$ (`resonance.damping_time`):

$$
(x + i u)(t + \Delta) = (x + i u)(t)\; e^{\left(-1/\tau_d \,+\, i\, 2\pi f\right)\Delta}
$$

An input adds to $u$ (as for integrators), so inputs about $1/f$ apart add up and inputs at other intervals partly
cancel. A monostable resonator that crosses the threshold, whether at an input or as its ringing swings up, fires
and resets to `resting_potential`. Noise is added to $u$ as for integrators; there is no leak floor.

A **bistable resonator** that fires settles onto a **limit cycle** of radius `limit_cycle`, firing once per cycle at
the peak. A later input pulse knocks the state off the cycle: if it ends up inside the **separatrix** (radius
`separatrix`), the neuron rings down to rest; otherwise it is pulled back onto the cycle, with its timing shifted.

### Intrinsic plasticity

With `intrinsic_plasticity=(amplitude=…, step=…, decay_time=…)`, each spike makes the neuron more excitable (LTP-IE),
by less as it builds up, and the gain fades between spikes:

$$
b \leftarrow b + a\, e^{-(b + b_0)} \quad \text{at each spike},
\qquad
b \leftarrow b\, e^{-\Delta/\tau_b} \quad \text{between spikes}
$$

with $a$ = `amplitude`, $b_0$ = `step` and $\tau_b$ = `decay_time`. Since $b$ is added to the potential in the
threshold test, a larger $b$ makes the neuron easier to fire.

### Homeostasis

With `homeostasis=(target_rate=…, strength=…)`, the neuron nudges its excitability so its firing rate approaches a
target $r^*$. It keeps an estimate $r$ of its own rate: each spike adds $1/\tau_w$ (`window`), which then fades with
time constant $\tau_w$. Between events,

$$
\frac{db}{dt} = \kappa\,(r^* - r)
$$

with $\kappa$ = `strength` (mV per Hz per second), integrated exactly, and $b$ kept within
[`min_shift`, `max_shift`]. Firing above the target lowers $b$; silence raises it. The intrinsic plasticity's
`decay_time` also applies to the shift built up this way.

## The synapse

### Delay

A spike reaches the receiver after the synapse's `delay` plus the time to travel the straight-line distance $d$ at
the sender's `conduction_speed` $v$:

$$
t_\text{arrival} = t_\text{spike} + \text{delay} + d / v
$$

### Weight decay, stickiness and noise

With `decay=(time=τ)`, a weight relaxes toward its `equilibrium` $w_\text{eq}$ (by default, its initial weight)
whenever time passes, with noise of size $\sigma_w$ (`weight_noise`) added, and is then kept within `limits`:

$$
w \leftarrow w_\text{eq} + \left(w + \sigma_w \sqrt{\Delta / 1\,\text{ms}}\;\xi - w_\text{eq}\right) \delta,
\qquad \delta = e^{-\Delta/\tau}
$$

A **stickiness** function (`stickiness=…`, defined in the network's `stickiness` list with a `time` $\tau_s$) slows
that decay for synapses left alone for long, so learned weights are kept:

$$
\delta \leftarrow \delta + (1 - \delta)\, \sigma(\Delta),
\qquad
\sigma(\Delta) = 2\left(\frac{1}{1 + e^{-\Delta/\tau_s}} - \frac12\right)
$$

### Limits

`limits=(min=…, max=…)` bounds the weight. With `stdp_hard`, changes stop at a bound; with `stdp_soft`, they shrink
as the weight nears it.

### Stochastic release

With `release=(…)` (or `release=()` for the defaults), a spike gets through only with probability

$$
p = 1 - e^{-C V}
$$

where facilitation $C$ grows with recent spikes and the available vesicles $V$ are used up by recent releases:

$$
C = C_0 + \sum_i \alpha_C\, e^{-\Delta_i/\tau_C},
\qquad
V = \max\!\Big(0,\; V_0 - \sum_j \beta_V\, e^{-\Delta_j/\tau_V}\Big)
$$

- $C_0$, $\alpha_C$, $\tau_C$: `facilitation_base`, `facilitation_step`, `facilitation_time`; the sum is over every
  earlier spike that arrived, $\Delta_i$ ago
- $V_0$, $\beta_V$, $\tau_V$: `depletion_base`, `depletion_step`, `depletion_time`; the sum is over every earlier
  successful release, $\Delta_j$ ago

### Synaptic normalization

With `normalize=true`, each time the receiver fires (after STDP) it shifts all its normalized incoming synapses by
the same amount, so their total returns to the total of their equilibrium weights:

$$
w_k \leftarrow w_k - \frac{\sum_j w_j - \sum_j w_{\text{eq},j}}{n}
$$

over its $n$ normalized synapses. A weight that would cross its limits stops there, and the rest of the shift is
shared among the others. One synapse can then only grow at the expense of the others onto the same neuron.

## Learning rules

A synapse learns with `learning=<name>`, a rule defined in `learning_rules`. Without one it doesn't learn. In
spike-timing-dependent plasticity (STDP), a synapse changes when its receiver fires (**potentiation**: the inputs
that arrived since the receiver's previous spike strengthen it) and when an input arrives after the receiver fired
without causing a new spike (**depression**). Only the receiver's most recent spike counts.

Let $d_k$ be how long before the receiver's spike input $k$ arrived (for each input since the receiver's previous
spike), and $\Delta$ the time from the receiver's last spike to an input's arrival.

### `stdp_hard` and `stdp_soft`

With $A_+$, $\tau_+$ (`potentiation`, `potentiation_time`) and $A_-$, $\tau_-$ (`depression`, `depression_time`):

$$
\Delta w_\text{receiver spike} = A_+ \sum_k e^{-d_k/\tau_+},
\qquad
\Delta w_\text{input} = -A_-\, e^{-\Delta/\tau_-}
$$

With `stdp_hard`, a change toward a bound stops once the weight is at it. With `stdp_soft`, potentiation is scaled by
$(w_\text{max} - w)$ and depression by $(w - w_\text{min})$, so every synapse drifts toward
$w_\text{max} A_+ / (A_+ + A_-)$ when pairings are frequent, whatever their timing.

For uncorrelated input at rate $r_\text{pre}$ and a receiver firing at $r_\text{post}$, the mean drift is about

$$
\frac{dw}{dt} \approx r_\text{pre}\, r_\text{post} \left[ \frac{A_+ \tau_+}{1 + r_\text{post} \tau_+} - \frac{A_- \tau_-}{1 + r_\text{post} \tau_-} \right]
$$

so a depression window longer than the potentiation window makes the sign depend on the receiver's rate: synapses
onto fast-firing cells grow and synapses onto slow ones shrink.

### `stdp_alpha`

An alpha-function window with learning rate $\eta$ (`rate`), time constant $\tau$ (`time`) and baseline $\beta$
(`baseline`):

$$
\alpha(t) = \max\!\Big(\beta,\; e\,(1 - \beta)\, x\, e^{-x} + \beta\Big),
\qquad x = \frac{t_0 - t}{\tau}
$$

where the offset $t_0$ makes $\alpha$ cross zero: $e\,(1-\beta)\,y\,e^{-y} + \beta = 0$ with $y = t_0/\tau$. A
receiver spike adds $\eta \sum_k \alpha(-d_k)$ (in total at least $\eta\beta$ times the number of inputs, and never
negative), and an input arriving adds $\eta\, \alpha(\Delta)\, e^{-\Delta/\tau}$ when that is negative. Changes stop at
the limits, as with `stdp_hard`.

### `istdp`

Inhibitory plasticity after Vogels et al. (2011), for inhibitory synapses onto excitatory cells. It holds the
receiver near a target rate $r_0$ (`target_rate`), with learning rate $\eta$ (`rate`) and time constant $\tau$
(`time`):

$$
\Delta w_\text{receiver spike} = \eta \sum_k e^{-d_k/\tau},
\qquad
\Delta w_\text{input} = \eta \left( e^{-\Delta/\tau} - \alpha \right),
\qquad
\alpha = \frac{2 r_0 \tau}{1 + r_0 \tau}
$$

Inhibition near a receiver spike, before or after, strengthens the synapse, and every input costs a little, so a
receiver firing above $r_0$ gets more inhibition and one below gets less. For independent Poisson trains the mean
change per input is $\eta \left( \frac{2x}{1+x} - \alpha \right)$ with $x = r_\text{post}\tau$, zero exactly at
$r_0$. Unlike the other rules, `istdp` ignores neuromodulation.

## Neuromodulation

A **modulator** (`modulators=[(name=…, clearance_time=…)]`) is released by neurons with
`releases=(modulator=…, amount=…)` each time they spike. Each release reaches a neuron at distance $d$ after
`latency` $+\, d / v$ (`speed`; instantly by default), unless it is beyond `reach`, and then fades with time
constant $\tau_c$ (`clearance_time`):

$$
c(t) = A\, e^{-d/\lambda}\; e^{-(t - t_\text{arrival})/\tau_c}
$$

with $A$ the released `amount` and $\lambda$ the `falloff` (no falloff by default). A neuron's concentration is the
sum over releases.

A neuron's **receptors** (`receptors=[(modulator=…, …)]`) turn the concentration $c$ into effects, each linear in
$c$:

| Key | Effect |
| --- | --- |
| `excitatory_gain` $\alpha_e$ | excitatory input $\times \max(0, 1 + \alpha_e c)$ |
| `inhibitory_gain` $\alpha_i$ | inhibitory input $\times \max(0, 1 + \alpha_i c)$ |
| `threshold_gain` $\alpha_\theta$ | threshold $\times \max(0, 1 + \alpha_\theta c)$ |
| `plasticity_gain` $\alpha_\eta$ | STDP changes $\times \max(0, 1 + \alpha_\eta c)$ |
| `direct_potential` $m$ | $m\,c$ added to the potential in the threshold test |

Gains of several receptors multiply; direct potentials add. Negative gains reduce an effect: `plasticity_gain=-1`
switches learning off while $c \ge 1$, a learning gate.

**Three-factor learning.** A receptor with `eligibility_time` $\tau_e$ and `learning_rate` $\kappa$ doesn't apply
STDP changes at once: they go into an **eligibility trace** $e(t)$ on each synapse, fading with $\tau_e$, and the
weight changes only while the modulator is present:

$$
\Delta w = \kappa \int e(t)\, c(t)\, dt
$$

with $t$ in seconds. This is how a delayed reward signal (dopamine, say) can reinforce the synapses that were active
before it.

## Reference

Generated from the language's schema (`crates/spikes-dna/src/schema.rs`) by `cargo test -p spikes-dna`, so it always
matches what the parser accepts and what the editor suggests. Each record lists its own keys; where a record takes
every neuron or synapse setting as well, it says so. A key marked *required* must be given; one with no default is
off when absent.

<!-- BEGIN GENERATED REFERENCE -->

### Record: network

A whole network description. The whole file is this record.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `nodes` | list of [node](#record-node) | – | Machines (node agents) the network may run on besides the engine, named so neurons can be pinned to them with `node=`. Which machine each is, is set where the network runs (Settings). |
| `neuron_types` | list of [neuronType](#record-neurontype) | – | Neuron types: every neuron setting, for neurons and populations to use (`type=`) and override. |
| `synapse_types` | list of [synapseType](#record-synapsetype) | – | Synapse types: every synapse setting, for connections to use (`type=`) and override. |
| `neurons` | list of [neuron](#record-neuron) | – | Neurons one by one. |
| `populations` | list of [population](#record-population) | – | Populations: many neurons of one type, placed together (named `<name>-0`, `<name>-1`, …). |
| `sets` | list of [set](#record-set) | – | Named sets of neurons, for connections and placement on nodes. |
| `connections` | list of [connection](#record-connection) | – | Connections: from some neurons to others, with a pattern and a synapse type. |
| `learning_rules` | list of [learningRule](#record-learningrule) | – | Learning rules, referred to by synapses' `learning`. |
| `stickiness` | list of [stickiness](#record-stickiness) | – | Weight-stickiness functions, referred to by synapses' `stickiness`. |
| `modulators` | list of [modulator](#record-modulator) | – | Neuromodulators (dopamine, acetylcholine, …), referred to by receptors and releases. |

### Record: node

A machine the network may run on (besides the engine, `main`). Written as `nodes=[…]` in [network](#record-network).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for `node=`. |

### Record: neuronSettings

Every setting of a neuron. Every [neuronType](#record-neurontype), [neuron](#record-neuron), [population](#record-population) takes these keys. Which keys apply depends on `dynamics`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `dynamics` | `monostable_integrator`, `bistable_integrator`, `monostable_resonator`, `bistable_resonator` | `monostable_integrator` | How the neuron behaves: integrates or resonates, fires once or keeps firing. |
| `inhibitory` | `true` or `false` | `false` | Its outgoing connections are inhibitory (unless their synapse type says otherwise). |
| `threshold` | potential (mV) | `10 mV` | Firing threshold. *Only for `monostable_integrator`, `monostable_resonator`, `bistable_resonator`.* |
| `tonic_on_threshold` | potential (mV) | `15 mV` | The threshold that starts tonic firing. *Only for `bistable_integrator`.* |
| `tonic_off_threshold` | potential (mV) | `10 mV` | The threshold below which tonic firing stops. *Only for `bistable_integrator`.* |
| `tonic_rate` | frequency (Hz) | `10 Hz` | The tonic firing rate. *Only for `bistable_integrator`.* |
| `refractory_period` | time (ms) | `20 ms` | Absolute refractory period after a spike: input is lost and the potential held at rest. |
| `relative_refractoriness` | flux (µWb) | `0.08 µWb` | Relative refractoriness after the absolute period: a kernel of this area (mV·ms) lowering the potential, decaying with time since the spike. |
| `resting_potential` | potential (mV) | `0 mV` | Minimum (resting) membrane potential. |
| `decay_time` | time (ms) | `250 ms` | Membrane potential decay time constant. |
| `rise_time` | time (ms) | `2 ms` | How long a crossing input takes to make the spike. |
| `membrane_noise` | potential (mV) | `0.1 mV` | Membrane noise: a Wiener process of this magnitude per √ms. |
| `spike_potential` | potential (mV) | `1 mV` | Spike amplitude sent along outgoing connections (scaled by each synapse's weight). |
| `conduction_speed` | speed (m/s) | `10 m/s` | Axon conduction speed: an outgoing connection's delay is its synaptic delay plus distance / speed. |
| `intrinsic_plasticity` | record: [intrinsicPlasticity](#record-intrinsicplasticity) | – | Intrinsic plasticity: the threshold shifts with each spike. |
| `homeostasis` | record: [homeostasis](#record-homeostasis) | – | Homeostatic intrinsic plasticity: steer the firing rate toward a target. |
| `resonance` | record: [resonance](#record-resonance) | – | Resonator settings. *Only for `monostable_resonator`, `bistable_resonator`.* |
| `receptors` | list of [receptor](#record-receptor) | – | Neuromodulator receptors: how modulators change this neuron. |
| `releases` | record: [modulatorRelease](#record-modulatorrelease) | – | A modulator this neuron releases when it spikes. |

### Record: neuronType

A neuron type: settings for neurons and populations to use and override. Written as `neuron_types=[…]` in [network](#record-network). Also takes every key of [neuronSettings](#record-neuronsettings). Which keys apply depends on `dynamics`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for `type=`. |
| `extends` | name of a neuron type | – | Another neuron type whose settings this one starts from. |

### Record: neuron

A neuron: a type, its own settings (overriding the type's), and where it is. Written as `neurons=[…]` in [network](#record-network). Also takes every key of [neuronSettings](#record-neuronsettings). Which keys apply depends on `dynamics`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name; connections and sets refer to it. |
| `type` | name of a neuron type | – | Its neuron type. |
| `position` | point | *required* | Where its soma is. |
| `node` | name of a node | – | The machine it runs on (default: placed automatically). |

### Record: population

Many neurons of one type, placed together: by a list of positions, at random in a box or ball, on a grid, along a line, or around a ring. Written as `populations=[…]` in [network](#record-network). Also takes every key of [neuronSettings](#record-neuronsettings). Which keys apply depends on `dynamics`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name; its neurons are `<name>-0`, `<name>-1`, … (unless named in `positions`). |
| `type` | name of a neuron type | – | Its neuron type. |
| `count` | number | – | How many neurons (for `random`, `line`, `ring`). |
| `positions` | list of points | – | These points, in order; or `[(name=…, at=…), …]` to name the neurons too. |
| `random` | record: [randomPlacement](#record-randomplacement) | – | At random in a box or a ball. |
| `grid` | record: [grid](#record-grid) | – | On a regular grid. |
| `line` | record: [line](#record-line) | – | Evenly along a line. |
| `ring` | record: [ring](#record-ring) | – | Evenly around a circle. |
| `seed` | number | `1` | Seed for random positions. |
| `node` | name of a node | – | The machine it runs on (default: placed automatically). |

### Record: namedPosition

A neuron of a population, named, and where it is. Written as an item of `positions=[…]` in [population](#record-population).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name. |
| `at` | point | *required* | Where it is. |

### Record: randomPlacement

Neurons placed uniformly at random: in a box or a ball. Written as `random=(…)` in [population](#record-population).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `box` | record: [box](#record-box) | – | A box. |
| `ball` | record: [ball](#record-ball) | – | A ball. |

### Record: box

A box, from a corner. Written as `box=(…)` in [randomPlacement](#record-randomplacement).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `corner` | point | *required* | Its lowest corner. |
| `size` | point | *required* | Its sides: `[x, y, z]`. |

### Record: ball

A ball. Written as `ball=(…)` in [randomPlacement](#record-randomplacement).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `center` | point | *required* | Its center. |
| `radius` | length (µm) | *required* | Its radius. |

### Record: grid

A regular grid of nx × ny × nz neurons. Written as `grid=(…)` in [population](#record-population).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `origin` | point | `[0, 0, 0]` | The first neuron's position. |
| `spacing` | point | *required* | Distance between neighbours along x, y and z: `[dx, dy, dz]`. |
| `shape` | point | *required* | How many along x, y and z: `[nx, ny, nz]`. |

### Record: line

`count` neurons evenly along a line, both ends included. Written as `line=(…)` in [population](#record-population).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `from` | point | *required* | The first neuron's position. |
| `to` | point | *required* | The last neuron's position. |

### Record: ring

`count` neurons evenly around a circle. Written as `ring=(…)` in [population](#record-population).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `center` | point | `[0, 0, 0]` | The circle's center. |
| `radius` | length (µm) | *required* | Its radius. |
| `axis` | `x`, `y`, `z` | `z` | The axis it goes around. |
| `start_angle` | angle (rad) | `0` | Where the first neuron is. |

### Record: set

A named set of neurons. Written as `sets=[…]` in [network](#record-network).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name; connections and other sets refer to it. |
| `members` | neurons | *required* | Populations, sets, neuron names and id ranges. |
| `node` | name of a node | – | The machine its neurons run on (unless they're pinned themselves). |

### Record: intrinsicPlasticity

Intrinsic plasticity: the threshold shifts with each spike, and relaxes between spikes. Written as `intrinsic_plasticity=(…)` in [neuronSettings](#record-neuronsettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `step` | potential (mV) | `0 mV` | Offset b₀ in each spike's increment, amplitude·e^(−(b + b₀)). |
| `amplitude` | potential (mV) | `0 mV` | Excitability gained per spike (0: off). |
| `decay_time` | time (ms) | `10 min` | Decay time constant between spikes. |

### Record: resonance

Resonate-and-fire dynamics: the potential oscillates as it decays. Written as `resonance=(…)` in [neuronSettings](#record-neuronsettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `frequency` | frequency (Hz) | *required* | Resonant frequency. |
| `damping_time` | time (ms) | *required* | Damping time constant of the oscillation. |
| `limit_cycle` | potential (mV) | – | Bistable resonator: radius of the tonic limit cycle. |
| `separatrix` | potential (mV) | – | Bistable resonator: separatrix radius; pulses that leave the state inside it stop tonic firing. |

### Record: homeostasis

Homeostatic intrinsic plasticity: the threshold drifts so the firing rate approaches a target. Written as `homeostasis=(…)` in [neuronSettings](#record-neuronsettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `target_rate` | frequency (Hz) | *required* | Target firing rate. |
| `strength` | number | *required* | mV of threshold shift per Hz of error per second. |
| `window` | time (ms) | `1 s` | Window over which the rate is estimated. |
| `min_shift` | potential (mV) | – | Lowest threshold shift. |
| `max_shift` | potential (mV) | – | Highest threshold shift. |

### Record: receptor

A neuromodulator receptor: each effect is linear in the modulator's concentration c at the neuron. Written as `receptors=[…]` in [neuronSettings](#record-neuronsettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `modulator` | name of a modulator | *required* | The modulator. |
| `excitatory_gain` | number | `0` | Excitatory input × (1 + gain·c). |
| `inhibitory_gain` | number | `0` | Inhibitory input × (1 + gain·c). |
| `threshold_gain` | number | `0` | Threshold × (1 + gain·c). |
| `plasticity_gain` | number | `0` | STDP changes × (1 + gain·c). |
| `eligibility_time` | time (ms) | – | Three-factor learning: eligibility trace time constant (with `learning_rate`). |
| `learning_rate` | number | – | Three-factor learning: weight change per unit eligibility × concentration × second. |
| `direct_potential` | potential (mV) | `0 mV` | c × this added to the membrane potential. |

### Record: modulatorRelease

Releasing a modulator at each spike. Written as `releases=(…)` in [neuronSettings](#record-neuronsettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `modulator` | name of a modulator | *required* | The modulator. |
| `amount` | number | `1` | Amount per spike. |

### Record: synapseSettings

Every setting of a synapse. Every [synapseType](#record-synapsetype), [connection](#record-connection) takes these keys.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `weight` | number, `uniform(…)` or `normal(…)` | – | Initial weight: a number, `uniform(low, high)` or `normal(mean, sd)`. |
| `equilibrium` | number, `uniform(…)` or `normal(…)` | – | The weight decay relaxes toward (default: the initial weight). |
| `sign` | `excitatory`, `inhibitory` | – | `excitatory` or `inhibitory` (default: from the sending neuron's `inhibitory`). |
| `delay` | time (ms) | `0.5 ms` | Synaptic delay; the connection's delay adds distance / the sender's conduction speed. |
| `learning` | name of a learning rule | – | A learning rule (default: none). |
| `stickiness` | name of a stickiness function | – | A stickiness function (default: none). |
| `decay` | record: [decay](#record-decay) | – | Weight decay toward the equilibrium (default: none). |
| `limits` | record: [limits](#record-limits) | – | Weight bounds (default: unbounded). |
| `release` | record: [release](#record-release) | – | Stochastic transmitter release (default: none; `release=()` for the standard model). |
| `weight_noise` | number | `0` | Noise added to the weight at each signal. |
| `normalize` | `true` or `false` | `false` | Synaptic normalization: the receiver holds the total weight of these synapses fixed. |

### Record: synapseType

A synapse type: settings for connections to use and override. Written as `synapse_types=[…]` in [network](#record-network). Also takes every key of [synapseSettings](#record-synapsesettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for `type=`. |
| `extends` | name of a synapse type | – | Another synapse type whose settings this one starts from. |

### Record: decay

Exponential weight decay toward the equilibrium weight. Written as `decay=(…)` in [synapseSettings](#record-synapsesettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `time` | time (ms) | *required* | Decay time constant. |

### Record: limits

Weight bounds. Written as `limits=(…)` in [synapseSettings](#record-synapsesettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `min` | number | *required* | Lowest weight. |
| `max` | number | *required* | Highest weight. |

### Record: release

Stochastic transmitter release: each signal is transmitted with probability 1 − e^(−C·V), where facilitation C and depletion V follow recent use. Written as `release=(…)` in [synapseSettings](#record-synapsesettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `facilitation_base` | number | `5` | Facilitation base C₀. |
| `facilitation_step` | number | `0.1` | Facilitation added per signal. |
| `facilitation_time` | time (ms) | `100 ms` | Facilitation decay time constant. |
| `depletion_base` | number | `10` | Available vesicles V₀ when rested. |
| `depletion_step` | number | `1` | Depletion per release. |
| `depletion_time` | time (ms) | `100 ms` | Depletion recovery time constant. |

### Record: connection

Connections from some neurons to others: a pattern, and a synapse type (with overrides). Written as `connections=[…]` in [network](#record-network). Also takes every key of [synapseSettings](#record-synapsesettings).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `from` | neurons | *required* | Sending neurons: populations, sets, names, id ranges, or a list of them. |
| `to` | neurons | *required* | Receiving neurons. |
| `pattern` | `all_to_all`, `one_to_one`, `fan_in`, `random` | `all_to_all` | `all_to_all`; `one_to_one` (the i-th sender to the i-th receiver); `fan_in` (each receiver gets `count` inputs from different senders, at random); `random` (each pair with `probability`). |
| `count` | number | – | `fan_in`: inputs per receiver. |
| `probability` | number | – | `random`: the probability of each pair. |
| `within` | length (µm) | – | Only pairs closer than this. |
| `self` | `true` or `false` | `false` | A neuron may connect to itself. |
| `type` | name of a synapse type | – | The synapse type. |

### Record: learningRule

A learning rule. Written as `learning_rules=[…]` in [network](#record-network). Which keys apply depends on `rule`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for synapses' `learning`. |
| `rule` | `stdp_hard`, `stdp_soft`, `stdp_alpha`, `istdp` | *required* | `stdp_hard`: STDP with hard weight bounds; `stdp_soft`: STDP scaled by the distance to the bounds; `stdp_alpha`: alpha-function STDP; `istdp`: inhibitory STDP toward a target rate. |
| `depression` | number | *required* | Depression amplitude (post before pre). *Only for `stdp_hard`, `stdp_soft`.* |
| `depression_time` | time (ms) | *required* | Depression time constant. *Only for `stdp_hard`, `stdp_soft`.* |
| `potentiation` | number | *required* | Potentiation amplitude (pre before post). *Only for `stdp_hard`, `stdp_soft`.* |
| `potentiation_time` | time (ms) | *required* | Potentiation time constant. *Only for `stdp_hard`, `stdp_soft`.* |
| `baseline` | number | *required* | Baseline. *Only for `stdp_alpha`.* |
| `time` | time (ms) | *required* | Time constant of the timing window. *Only for `stdp_alpha`, `istdp`.* |
| `rate` | number | *required* | Learning rate. *Only for `stdp_alpha`, `istdp`.* |
| `target_rate` | frequency (Hz) | *required* | The receiver's target firing rate. *Only for `istdp`.* |

### Record: stickiness

Sigmoid weight stickiness: how firmly learned weights resist decay. Written as `stickiness=[…]` in [network](#record-network).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for synapses' `stickiness`. |
| `time` | time (ms) | *required* | Time constant. |

### Record: modulator

A neuromodulator: how a release spreads and clears. Written as `modulators=[…]` in [network](#record-network).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for receptors' and releases' `modulator`. |
| `clearance_time` | time (ms) | *required* | Clearance time constant. |
| `reach` | length (µm) | – | How far a release reaches (default: everywhere). |
| `speed` | speed (m/s) | – | Spreading speed (default: instantaneous). |
| `latency` | time (ms) | `1 ms` | Latency from release to spreading (with several shards, at least the lookahead). |
| `falloff` | length (µm) | – | Falloff length: amplitude × e^(−distance/falloff). |

<!-- END GENERATED REFERENCE -->
