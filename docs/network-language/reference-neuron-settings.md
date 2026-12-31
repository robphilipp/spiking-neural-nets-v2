<!-- Generated from the schema by `cargo test -p spikes-dna` (crates/spikes-dna/tests/reference.rs): edit crates/spikes-dna/src/schema.rs or record_details.rs, not this file. -->

# Reference: neuron settings

*Part of [the network language](README.md). The other reference pages: [the network and placement](reference-network.md) · [synapses, connections and learning](reference-synapses.md).*

Every setting of a neuron, and the records within them: intrinsic plasticity, resonance, homeostasis, adaptation, threshold adaptation, receptors and releases, the modulators they refer to, muscles, and
         what neurons feel of a body, and the random input they always get. A key marked *required* must be given; one with no default is off when absent.

## Record: neuronSettings

*Every [neuronType](reference-network.md#record-neurontype), [neuron](reference-network.md#record-neuron), [population](reference-network.md#record-population) takes these keys. Which keys apply depends on `dynamics`.*

**Purpose:** every setting a neuron can have. Neuron types, single neurons and populations all take these keys, and anything not given has the default shown.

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

After an integrator crosses the threshold, the spike leaves after $\tau_\text{rise}\,(\min(\theta, u_\text{after}) - u_\text{before})/\theta$, where $\tau_\text{rise}$ is `rise_time` and $u_\text{before}$, $u_\text{after}$ are the tested potentials just before and after the input. The potential then resets to `reset_potential` ($u_\text{rest}$ unless given) and inputs are lost for `refractory_period`. Resonators follow [resonance](#record-resonance) instead of the leak.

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
| `leak_reversal` | potential (mV) | – | The potential the membrane relaxes to (default: 0 mV, starting at the resting potential). *Only for `monostable_integrator`, `bistable_integrator`.* |
| `reset_potential` | potential (mV) | – | The potential after a spike and during the refractory period (default: the resting potential). |
| `excitatory_reversal` | potential (mV) | – | Excitatory reversal potential: excitatory inputs shrink as the potential nears it (conductance-like). *Only for `monostable_integrator`, `bistable_integrator`.* |
| `inhibitory_reversal` | potential (mV) | – | Inhibitory reversal potential: inhibitory inputs shrink as the potential nears it, and reverse below. *Only for `monostable_integrator`, `bistable_integrator`.* |
| `decay_time` | time (ms) | `250 ms` | Membrane potential decay time constant. |
| `rise_time` | time (ms) | `2 ms` | How long a crossing input takes to make the spike. |
| `membrane_noise` | potential (mV) | `0.1 mV` | Membrane noise: an Ornstein–Uhlenbeck process of this magnitude per √ms. |
| `spike_potential` | potential (mV) | `1 mV` | Spike amplitude sent along outgoing connections (scaled by each synapse's weight). |
| `conduction_speed` | speed (m/s) | `10 m/s` | Axon conduction speed: an outgoing connection's delay is its synaptic delay plus distance / speed. |
| `intrinsic_plasticity` | record: [intrinsicPlasticity](#record-intrinsicplasticity) | – | Intrinsic plasticity: the threshold shifts with each spike. |
| `homeostasis` | record: [homeostasis](#record-homeostasis) | – | Homeostatic intrinsic plasticity: steer the firing rate toward a target. |
| `adaptation` | record: [adaptation](#record-adaptation) | – | Integrators: a spike-triggered adaptation current that holds firing down and fades after it stops. |
| `threshold_adaptation` | record: [thresholdAdaptation](#record-thresholdadaptation) | – | A spike-triggered rise of the threshold that fades after firing stops. |
| `resonance` | record: [resonance](#record-resonance) | – | Resonator settings. *Only for `monostable_resonator`, `bistable_resonator`.* |
| `receptors` | list of [receptor](#record-receptor) | – | Neuromodulator receptors: how modulators change this neuron. |
| `releases` | record: [modulatorRelease](#record-modulatorrelease) | – | A modulator this neuron releases when it spikes. |
| `muscle` | record: [muscle](#record-muscle) | – | Makes the neuron a muscle of the network's `body`. |
| `touch` | record: [touch](#record-touch) | – | Makes the neuron feel a touch on the network's `body`, which you give it with the mouse. |
| `stretch` | list of [stretch](#record-stretch) | – | Makes the neuron feel the network's `body` bend. |
| `background` | list of [background](#record-background) | – | Random input that the neuron gets all the time, whatever the run's inputs are: it can be active at rest. |

## Record: intrinsicPlasticity

*Written as `intrinsic_plasticity=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** intrinsic plasticity of excitability (LTP-IE): a neuron that fires becomes easier to fire for a while, independently of its synapses.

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

The same decay applies to the shift built up by [homeostasis](#record-homeostasis).

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `step` | potential (mV) | `0 mV` | Offset $b_0$ in each spike's increment, $a\, e^{-(b + b_0)}$. |
| `amplitude` | potential (mV) | `0 mV` | Excitability gained per spike (0: off). |
| `decay_time` | time (ms) | `10 min` | Decay time constant between spikes. |
| `ceiling` | potential (mV) | – | A soft bound $b_\text{max}$ on the excitability gained: each spike adds $a\,(1 - b/b_\text{max})$ instead of $a\, e^{-(b + b_0)}$. |

## Record: resonance

*Written as `resonance=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** makes a neuron a resonator (resonate-and-fire): its potential rings at a frequency as it decays, so it responds best to inputs at that rhythm.

**What it does:** the potential $u$ and a partner $x$ turn together in a circle as they shrink:

$$
(x + i u)(t + \Delta) = (x + i u)(t)\; e^{\left(-1/\tau_d \,+\, i\, 2\pi f\right)\Delta}
$$

- $u$: the membrane potential, compared with the threshold; $x$: its partner in the oscillation
- $i$: the imaginary unit
- $f$: `frequency`; $\tau_d$: `damping_time` (0 or less: no damping)
- $\Delta$: the time since the last event

An input adds to $u$, so inputs about $1/f$ apart add up and others partly cancel. A crossing between inputs, as the ringing swings up, is found exactly. A **bistable** resonator that fires settles onto a limit cycle of radius `limit_cycle`, firing once per cycle at the peak. A pulse that leaves the state $(x, u)$ inside the separatrix, $\sqrt{x^2 + u^2} <$ `separatrix`, stops the firing and the neuron rings down to rest.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `frequency` | frequency (Hz) | *required* | Resonant frequency. |
| `damping_time` | time (ms) | *required* | Damping time constant of the oscillation. |
| `limit_cycle` | potential (mV) | – | Bistable resonator: radius of the tonic limit cycle. |
| `separatrix` | potential (mV) | – | Bistable resonator: separatrix radius; pulses that leave the state inside it stop tonic firing. |

## Record: homeostasis

*Written as `homeostasis=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** homeostatic intrinsic plasticity: steers a neuron's firing rate toward a target by adjusting its excitability.

**What it does:** the neuron estimates its own rate $r$ (each spike adds $1/\tau_w$, which then fades with time constant $\tau_w$) and its excitability shift $b$ drifts by

$$
\frac{db}{dt} = \kappa\,(r^* - r), \qquad b_\text{min} \le b \le b_\text{max}
$$

- $b$: the excitability shift (mV), added to the potential in the threshold test
- $r^*$: `target_rate`; $r$: the rate estimate (Hz)
- $\kappa$: `strength`, in mV per Hz of error per second
- $\tau_w$: `window`
- $b_\text{min}$, $b_\text{max}$: `min_shift`, `max_shift` (unlimited by default)

It is integrated exactly between events. Firing above the target lowers $b$; silence raises it. [Intrinsic plasticity](#record-intrinsicplasticity)'s `decay_time` also pulls $b$ back toward 0.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `target_rate` | frequency (Hz) | *required* | Target firing rate. |
| `strength` | number | *required* | mV of threshold shift per Hz of error per second. |
| `window` | time (ms) | `1 s` | Window over which the rate is estimated. |
| `min_shift` | potential (mV) | – | Lowest threshold shift. |
| `max_shift` | potential (mV) | – | Highest threshold shift. |

## Record: adaptation

*Written as `adaptation=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** spike-frequency adaptation: a current that holds a neuron's firing down while it fires, and fades after it stops.

**What it does:** between events the potential follows

$$
\frac{du}{dt} = -\frac{u}{\tau_m} + I_a(t), \qquad I_a \leftarrow I_a - \frac{a}{\tau_a} \text{ at each spike}, \qquad I_a(t) \propto e^{-t/\tau_a}
$$

- $u$: the membrane potential (mV); $\tau_m$: `decay_time`
- $I_a$: the adaptation current (mV/ms)
- $a$: `amount`; $\tau_a$: `time`

solved exactly between events. Firing steadily at rate $r$, it lowers the potential by about $\tau_m\, r\, a$. Integrators only.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `amount` | potential (mV) | *required* | Charge per spike: the drop in potential if the current were instantaneous. |
| `time` | time (ms) | *required* | Decay time constant of the current. |

## Record: thresholdAdaptation

*Written as `threshold_adaptation=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** spike-frequency adaptation through the threshold: a neuron that keeps firing needs more input to fire again, and recovers after it stops.

**What it does:** the neuron fires when $u + b + h - \theta \ge \vartheta$, with

$$
\theta \leftarrow \theta + a \text{ at each spike}, \qquad \frac{d\theta}{dt} = -\frac{\theta}{\tau_\theta}
$$

- $\vartheta$: `threshold`; $u$: the membrane potential; $b$, $h$: the intrinsic and homeostatic shifts
- $a$: `amount`; $\tau_\theta$: `time`

solved exactly between events, and included when the next threshold crossing is predicted. Firing steadily at rate $r$, the threshold sits about $\tau_\theta\, r\, a$ higher. It leaves the potential alone.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `amount` | potential (mV) | *required* | Rise of the threshold per spike. |
| `time` | time (ms) | *required* | Decay time constant of the rise. |

## Record: receptor

*Written as `receptors=[…]` in [neuronSettings](#record-neuronsettings).*

**Purpose:** lets a neuron respond to a neuromodulator: how strongly it is excited or inhibited, how easily it fires, and how fast its synapses learn.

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
$$

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `modulator` | name of a modulator | *required* | The modulator. |
| `excitatory_gain` | number | `0` | Excitatory input $\times\, (1 + \alpha_e c)$. |
| `inhibitory_gain` | number | `0` | Inhibitory input $\times\, (1 + \alpha_i c)$. |
| `threshold_gain` | number | `0` | Threshold $\times\, (1 + \alpha_\theta c)$. |
| `plasticity_gain` | number | `0` | STDP changes $\times\, (1 + \alpha_\eta c)$. |
| `rules` | name of a learning rule, or a list of them | – | The learning rules $g_\eta$ and $\alpha_\delta$ apply to: a name or a list. Without it, every rule for $g_\eta$, and every decaying synapse for $\alpha_\delta$. |
| `decay_gain` | number | `0` | Weight decay rate $\times\, (1 + \alpha_\delta c)$, with $\alpha_\delta \ge 0$. |
| `eligibility_time` | time (ms) | – | Three-factor learning: eligibility trace time constant (with `learning_rate`). |
| `learning_rate` | number | – | Three-factor learning: weight change per unit eligibility $\times$ concentration $\times$ second. |
| `direct_potential` | potential (mV) | `0 mV` | $m\,c$ added to the membrane potential, with $m$ this setting. |

## Record: modulatorRelease

*Written as `releases=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** makes a neuron release a neuromodulator each time it spikes.

**What it does:** each spike releases `amount` $A$ of the [modulator](#record-modulator), which spreads out from the neuron and fades as that modulator's settings say. A neuron at distance $d$ then has

$$
c(t) = A\, e^{-d/\lambda}\; e^{-(t - t_\text{arrival})/\tau_c}
$$

from that release, where $\lambda$ is the modulator's `falloff`, $\tau_c$ its `clearance_time` and $t_\text{arrival}$ when the release reached the neuron. Releases add up.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `modulator` | name of a modulator | *required* | The modulator. |
| `amount` | number | `1` | Amount per spike. |

## Record: modulator

*Written as `modulators=[…]` in [network](reference-network.md#record-network).*

**Purpose:** a neuromodulator (dopamine, acetylcholine, …): a chemical that neurons with `releases` send out when they spike and that neurons with `receptors` respond to.

**What it does:** a release by a neuron at distance $d$ reaches another neuron at $t_\text{spike} + t_\text{lat} + d/v$, unless $d$ is beyond the `reach`, and then fades:

$$
c(t) = A\, e^{-d/\lambda}\; e^{-(t - t_\text{arrival})/\tau_c}
$$

- $c(t)$: the concentration from that release; a neuron's concentration is the sum over releases
- $A$: the released `amount`
- $\lambda$: `falloff` (none by default)
- $\tau_c$: `clearance_time`
- $t_\text{lat}$: `latency`; $v$: `speed` (instant by default)

Nothing runs on a clock: each release is computed exactly where and when it's needed, and is kept for 60 s or 20 clearance times, whichever is longer.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `name` | name | *required* | Its name, for receptors' and releases' `modulator`. |
| `clearance_time` | time (ms) | *required* | Clearance time constant. |
| `reach` | length (µm) | – | How far a release reaches (default: everywhere). |
| `speed` | speed (m/s) | – | Spreading speed (default: instantaneous). |
| `latency` | time (ms) | `1 ms` | Latency from release to spreading (with several shards, at least the lookahead). |
| `falloff` | length (µm) | – | Falloff length $\lambda$: amplitude $\times\, e^{-d/\lambda}$ at distance $d$. |

## Record: muscle

*Written as `muscle=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** makes a neuron a muscle, which pulls on the network's [body](reference-network.md#record-body).

**What it does:** the neuron is simulated like any other, and each of its spikes is also a twitch that bends the body toward its `side`, near the neuron's place along the body.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `side` | `back`, `belly` | *required* | The side of the body it pulls on, and bends it toward. |
| `strength` | number | `1` | How strongly it pulls, times the usual. |

## Record: touch

*Written as `touch=(…)` in [neuronSettings](#record-neuronsettings).*

**Purpose:** lets you touch the network's [body](reference-network.md#record-body) with the mouse, and see what it does about it.

**What it does:** the neuron feels the stretch of the body from `behind` it to `ahead` of it. While you touch that, it gets random input: a Poisson process with `rate`, each of `input`. So all neurons that feel the place get input, at times of their own.

A neuron needn't feel where its cell body is: many touch neurons feel along a fiber that runs far from it. With `ahead` alone, it feels from its cell body forward.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `ahead` | length (µm) | `0 µm` | How far it feels from its own place toward the body's start (its head). |
| `behind` | length (µm) | `0 µm` | How far it feels from its own place toward the body's end (its tail). |
| `rate` | frequency (Hz) | `100 Hz` | How often it gets input while it's touched, at random times. |
| `input` | potential (mV) | `12 mV` | Each of these inputs. |

## Record: stretch

*Written as `stretch=[…]` in [neuronSettings](#record-neuronsettings).*

**Purpose:** lets a neuron feel the network's [body](reference-network.md#record-body) bend, which closes the loop from the neurons to the muscles, the body and back.

**What it does:** the neuron's potential $u$ gets a drive that goes with the bend $\kappa$, averaged over the stretch from `behind` the neuron to `ahead` of it:

$$
\frac{du}{dt} = \dots + S\,(b - \bar b), \qquad b = \pm\frac{\langle\kappa\rangle}{\kappa_\text{max}}, \qquad \tau \frac{d\bar b}{dt} = b - \bar b
$$

- $S$: `strength`
- $\pm$: + for `side=back`, − for `side=belly`
- $\kappa_\text{max}$: the body's `most_bend`
- $\tau$: `fade_time`; without it, $\bar b = 0$

**When:** the body feels a muscle's spike 5 ms later, and the neurons get their drive once a millisecond, 1 ms after it is worked out.

**Input lost:** as all input from outside, what arrives during a neuron's refractory period does nothing.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `side` | `back`, `belly` | *required* | A bend toward this side excites the neuron, one toward the other side inhibits it. |
| `strength` | drive (mV/ms) | *required* | How fast it moves the neuron's potential when the body bends the most it can. |
| `ahead` | length (µm) | `0 µm` | How far it feels from its own place toward the body's start (its head). |
| `behind` | length (µm) | `0 µm` | How far it feels from its own place toward the body's end (its tail). |
| `fade_time` | time (ms) | – | How long a bend that stays is felt: the time constant with which it stops. |

## Record: background

*Written as `background=[…]` in [neuronSettings](#record-neuronsettings).*

**Purpose:** a neuron that is active at rest, or that gets what the rest of a brain would send it, without an input file.

**What it does:** the same as an input file's `poisson` source for these neurons, with `rate` as its `hz` and `input` as its `mv`: each neuron gets its inputs at the times of a Poisson process of its own, from the start of the run to its end.

**Speed:** from 200 Hz on, an integrator (`monostable_integrator`) with `membrane_noise=0 mV`, and without modulator receptors that move its potential or threshold, draws these inputs itself, which is about twice as fast. The others get them as events. It's the same random process either way.

**In a replay:** the recorded spikes are played, so the background does nothing.

| Key | Value | Default | Meaning |
| --- | --- | --- | --- |
| `rate` | frequency (Hz) | *required* | How often it comes, at random times. |
| `input` | potential (mV) | *required* | Each of these inputs. Below 0, it inhibits. |
