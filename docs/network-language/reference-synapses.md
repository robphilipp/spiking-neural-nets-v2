<!-- Generated from the schema by `cargo test -p spikes-dna` (crates/spikes-dna/tests/reference.rs): edit crates/spikes-dna/src/schema.rs or record_details.rs, not this file. -->

# Reference: synapses, connections and learning

*Part of [the network language](README.md). The other reference pages: [the network and placement](reference-network.md) · [neuron settings](reference-neuron-settings.md).*

Every setting of a synapse and the records within them, connections, learning rules and stickiness functions. A key marked *required* must be given; one with no default is off when absent.

## Record: synapseSettings

*Every [synapseType](#record-synapsetype), [connection](#record-connection) takes these keys.*

**Purpose:** every setting a synapse can have. Synapse types and connections take these keys.

**What it does:** when a spike crosses the synapse, the receiver's potential changes by

$$
s \cdot w \cdot V_\text{spike} \cdot g
$$

- $s$: `sign`, $+1$ excitatory or $-1$ inhibitory (by default from the sender's `inhibitory`)
- $w$: the weight: starts at `weight` (a number, or drawn with `uniform(low, high)` or `normal(mean, sd)`), then changes by learning, decay, noise and normalization within `limits`
- $V_\text{spike}$: the sender's `spike_potential`
- $g$: the receiver's excitatory or inhibitory gain from its [receptors](reference-neuron-settings.md#record-receptor)

It arrives after

$$
t_\text{arrival} = t_\text{spike} + \text{delay} + d / v
$$

- delay: this `delay`
- $d$: the straight-line distance between the two neurons
- $v$: the sender's `conduction_speed`

Weight noise of size $\sigma_w$ (`weight_noise`) adds $\sigma_w\sqrt{\Delta/1\,\text{ms}}\;\xi$ over a gap $\Delta$, with $\xi$ a standard normal number.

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
| `normalization` | record: [normalization](#record-normalization) | – | How normalization works: subtractive or multiplicative, to which total, how fast (turns it on). |
| `scaling` | record: [scaling](#record-scaling) | – | Synaptic scaling: the receiver strengthens these synapses while it fires below a target rate, and weakens them while it fires above it. |
| `current` | record: [synapticCurrent](#record-synapticcurrent) | – | A slow synapse (NMDA-like): each signal injects a current with this time course instead of a jump in the potential (integrators only). |
| `short_term` | record: [shortTerm](#record-shortterm) | – | Deterministic short-term plasticity (Tsodyks–Markram): facilitation and depression of each signal. |

## Record: synapseType

*Written as `synapse_types=[…]` in [network](reference-network.md#record-network). Also takes every key of [synapseSettings](#record-synapsesettings).*

**Purpose:** a named set of synapse settings, so many connections can share them.

**What it does:** connections take it with `type=<name>` and can override any setting; a type can start from another with `extends=<name>`. A setting's value is the first of: the connection's own; its type's; the types that type extends; the default. An override replaces the whole key. Every connection needs a `weight`, from itself or its type.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for `type=`. |
| `extends` | name of a synapse type | – | Another synapse type whose settings this one starts from. |

## Record: decay

*Written as `decay=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** makes a weight relax back toward its equilibrium when nothing changes it, so learning fades unless it's renewed.

**What it does:** over a gap $\Delta$ the weight becomes

$$
w \leftarrow w_\text{eq} + (w - w_\text{eq})\, \delta, \qquad \delta = e^{-\Delta/\tau}
$$

- $w$: the weight; $w_\text{eq}$: the synapse's `equilibrium` (by default its initial weight)
- $\tau$: `time`, the decay time constant
- $\Delta$: the time since the synapse was last brought up to date
- $\delta$: the fraction of the distance to equilibrium that remains (raised by [stickiness](#record-stickiness), if any)

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `time` | time (ms) | *required* | Decay time constant. |

## Record: limits

*Written as `limits=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** bounds a synapse's weight.

**What it does:** the weight is kept within

$$
w_\text{min} \le w \le w_\text{max}
$$

where $w_\text{min}$ is `min` and $w_\text{max}$ is `max`. With `stdp_hard` and `stdp_alpha`, learning stops at a bound; with `stdp_soft`, potentiation is scaled by $(w_\text{max} - w)$ and depression by $(w - w_\text{min})$, so changes shrink near the bounds. Normalization stops a weight at its bounds too. Without limits, a weight is unbounded.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `min` | number | *required* | Lowest weight. |
| `max` | number | *required* | Highest weight. |

## Record: release

*Written as `release=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** stochastic transmitter release with short-term plasticity: a spike only sometimes gets through, more often after recent spikes (facilitation) and less often once vesicles run out (depletion).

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

With the defaults, a rested synapse releases with $p = 1 - e^{-50} \approx 1$. `release=()` turns it on with the defaults.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `facilitation_base` | number | `5` | Facilitation base C₀. |
| `facilitation_step` | number | `0.1` | Facilitation added per signal. |
| `facilitation_time` | time (ms) | `100 ms` | Facilitation decay time constant. |
| `depletion_base` | number | `10` | Available vesicles V₀ when rested. |
| `depletion_step` | number | `1` | Depletion per release. |
| `depletion_time` | time (ms) | `100 ms` | Depletion recovery time constant. |

## Record: synapticCurrent

*Written as `current=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** a slow synapse, like an NMDA receptor: each signal injects a current with its own time course instead of a jump in the potential.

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

With `ratio` $r$ the synapse is fast and slow at once: the signal also makes its usual jump of $w$, and the current carries $r\,w$ in place of $w$.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `time` | time (ms) | *required* | Decay time constant of the current (about 100 ms for NMDA). |
| `half_activation` | potential (mV) | – | Voltage gate: the potential at which it is half open (default: no gate). |
| `slope` | potential (mV) | `2 mV` | Voltage gate: how sharply it opens. |
| `magnesium` | number | – | Voltage gate from the NMDA receptor's Mg²⁺ block (Jahr & Stevens 1990) at this concentration in mM, for neurons with real potentials (`leak_reversal`): $1/(1 + [\text{Mg}]/3.57\, e^{-0.062\,u})$. Instead of `half_activation` and `slope`. |
| `ratio` | number | – | Makes the synapse fast and slow at once, like AMPA and NMDA receptors side by side: a signal also makes its usual jump, and the current carries this many times its charge (default: the current carries the signal instead of the jump). |

## Record: shortTerm

*Written as `short_term=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** deterministic short-term plasticity (Tsodyks & Markram): signals in quick succession facilitate or depress.

**What it does:** each signal transmits

$$
w \cdot \frac{u\,x}{U}, \quad\text{then}\quad u \leftarrow u + U(1 - u), \quad x \leftarrow x - u\,x
$$

and between signals $u$ relaxes to $U$ with time constant $\tau_F$ and $x$ to 1 with $\tau_D$.

- $U$: `use`; $\tau_F$: `facilitation_time`; $\tau_D$: `recovery_time`
- $u$: the current use; $x$: the fraction of resources available

A signal at rest transmits $w$. Not with `release`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `use` | number | *required* | Baseline use U, above 0 and at most 1: low U facilitates, high U depresses. |
| `facilitation_time` | time (ms) | *required* | Facilitation time constant. |
| `recovery_time` | time (ms) | *required* | Recovery (depression) time constant. |

## Record: normalization

*Written as `normalization=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** settings for synaptic normalization (`normalize`): how a neuron holds the total weight of a group of its incoming synapses.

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

A weight that would cross its limits stops there, and the others take up the rest.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `mode` | `subtractive`, `multiplicative` | `subtractive` | `subtractive`: every weight shifts by the same amount; `multiplicative`: every weight scales by the same factor. |
| `target` | number | – | The total weight to hold (default: the total of the equilibrium weights). |
| `time` | time (ms) | – | Relax toward the target with this time constant instead of all at once. |

## Record: scaling

*Written as `scaling=(…)` in [synapseSettings](#record-synapsesettings).*

**Purpose:** settings for synaptic scaling: a neuron steers its firing rate toward a target by scaling all these incoming synapses together (Turrigiano et al. 1998).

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

The growth is computed when a signal arrives at the synapse or the receiver fires, exactly for the time since the last change. A weight stops at its limits.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `target_rate` | frequency (Hz) | *required* | The receiver's target firing rate. |
| `time` | time (ms) | *required* | In a silent receiver the weights grow by a factor e (2.7) in this time. |

## Record: connection

*Written as `connections=[…]` in [network](reference-network.md#record-network). Also takes every key of [synapseSettings](#record-synapsesettings).*

**Purpose:** wires neurons together: from some senders to some receivers, in a pattern, with synapses of a type.

**What it does:** with $N_\text{pre}$ senders (`from`) and $N_\text{post}$ receivers (`to`), it makes about this many synapses:

| `pattern` | Synapses |
| --- | --- |
| `all_to_all` | $N_\text{pre} N_\text{post}$ |
| `one_to_one` | $N$, the $i$-th sender to the $i$-th receiver ($N_\text{pre} = N_\text{post} = N$) |
| `fan_in` | $N_\text{post} \cdot \min(k, N_\text{pre})$, $k$ different senders per receiver at random, with $k$ the `count` |
| `random` | $p\, N_\text{pre} N_\text{post}$ on average, each pair with probability $p$ (`probability`) |

less any pairs a neuron would make with itself (unless `self=true`) and any farther apart than `within` (random patterns then choose among nearby senders only). The synapses belong to the receivers and take every [synapse setting](#record-synapsesettings), usually from a `type`. Random choices come from the run's seed.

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

## Record: learningRule

*Written as `learning_rules=[…]` in [network](reference-network.md#record-network). Which keys apply depends on `rule`.*

**Purpose:** spike-timing-dependent plasticity (STDP): a rule for how synapses that use it (`learning=<name>`) strengthen and weaken with the timing of spikes.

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
- $\bar\nu$: the receiver's rate averaged over `homeostatic_window`; $\nu_0$: `homeostatic_rate` (without it, the factor is 1)

With $w_0$ (`reference_weight`), potentiation is also multiplied by $(w/w_0)^{p_+}$ and depression by $(w/w_0)^{p_-}$ ($p_+$: `potentiation_power`, $p_-$: `depression_power`; van Rossum et al. 2000, Morrison et al. 2007). If gains are $g$ times the losses at $w_0$, the weight settles at

$$
w = w_0\, g^{1/(p_- - p_+)}
$$

With `own_reference`, $w_0$ is each synapse's own `equilibrium` where that is larger than `reference_weight`.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for synapses' `learning`. |
| `rule` | `stdp_hard`, `stdp_soft`, `stdp_alpha`, `istdp`, `stdp_mu`, `stdp_triplet` | *required* | `stdp_hard`: STDP with hard weight bounds; `stdp_soft`: STDP scaled by the distance to the bounds; `stdp_alpha`: alpha-function STDP; `istdp`: inhibitory STDP toward a target rate; `stdp_mu`: STDP with Gütig's μ soft bounds; `stdp_triplet`: the all-to-all triplet rule (Pfister & Gerstner 2006). |
| `depression` | number | *required* | Depression amplitude (post before pre). *Only for `stdp_hard`, `stdp_soft`, `stdp_mu`, `stdp_triplet`.* |
| `depression_time` | time (ms) | *required* | Depression time constant. *Only for `stdp_hard`, `stdp_soft`, `stdp_mu`, `stdp_triplet`.* |
| `potentiation` | number | *required* | Potentiation amplitude (pre before post). *Only for `stdp_hard`, `stdp_soft`, `stdp_mu`, `stdp_triplet`.* |
| `potentiation_time` | time (ms) | *required* | Potentiation time constant. *Only for `stdp_hard`, `stdp_soft`, `stdp_mu`, `stdp_triplet`.* |
| `baseline` | number | *required* | Baseline. *Only for `stdp_alpha`.* |
| `time` | time (ms) | *required* | Time constant of the timing window. *Only for `stdp_alpha`, `istdp`.* |
| `rate` | number | *required* | Learning rate. *Only for `stdp_alpha`, `istdp`.* |
| `target_rate` | frequency (Hz) | *required* | The receiver's target firing rate. *Only for `istdp`.* |
| `mu` | number | *required* | How soft the bounds are: 0 additive (hard bounds), 1 multiplicative; in between, the changes scale by the room left, as a fraction of the range, to this power. *Only for `stdp_mu`.* |
| `triplet_potentiation` | number | `0` | Triplet potentiation amplitude A₃⁺: potentiation grows with the receiver's recent spikes. *Only for `stdp_triplet`.* |
| `triplet_time` | time (ms) | `114 ms` | Time constant of the receiver's slow trace for triplet potentiation. *Only for `stdp_triplet`.* |
| `homeostatic_rate` | frequency (Hz) | – | Sliding depression: depression scales with (rate/homeostatic_rate)², so the receiver settles near this rate (default: fixed depression). *Only for `stdp_triplet`.* |
| `homeostatic_window` | time (ms) | `1 s` | Sliding depression: the window over which the receiver's rate is averaged. *Only for `stdp_triplet`.* |
| `reference_weight` | number | – | Makes changes depend on the weight, so that strong synapses gain relatively less and settle without a limit: at this weight they are as given (default: the same changes at any weight). *Only for `stdp_triplet`.* |
| `own_reference` | `true` or `false` | `false` | With `reference_weight`: each synapse's own `equilibrium` takes its place where that is larger, as a lasting value around which the weight settles. *Only for `stdp_triplet`.* |
| `potentiation_power` | number | `0.4` | With `reference_weight`: potentiation scales with (weight/reference_weight) to this power. *Only for `stdp_triplet`.* |
| `depression_power` | number | `1` | With `reference_weight`: depression scales with (weight/reference_weight) to this power. *Only for `stdp_triplet`.* |

## Record: stickiness

*Written as `stickiness=[…]` in [network](reference-network.md#record-network).*

**Purpose:** protects learned weights from [decay](#record-decay): a synapse left alone for long stops fading.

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

Synapses use it with `stickiness=<name>`; `none` is built in and is the default.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for synapses' `stickiness`. |
| `time` | time (ms) | *required* | Time constant. |
