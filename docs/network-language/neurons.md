# Neurons

*Part of [the network language](README.md).*

There are four kinds of neuron, chosen with `dynamics`:

| `dynamics` | Below threshold | At threshold |
| --- | --- | --- |
| `monostable_integrator` (default) | integrates inputs, leaks toward 0 | one spike, reset, refractory period |
| `bistable_integrator` | as above | fires steadily (tonic firing) until the potential has leaked below `tonic_off_threshold` |
| `monostable_resonator` | a damped oscillation: inputs in phase add up, out of phase cancel | one spike, reset |
| `bistable_resonator` | a damped oscillation | fires once per cycle on a stable limit cycle until a pulse knocks it inside the separatrix |

Nothing is simulated on a clock: each neuron is updated when an input reaches it, in closed form, and a resonator
that will cross its threshold between inputs is woken at the exact moment.

## When a neuron fires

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

## Integrators: leak and input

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

## Integrators: the spike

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

## Bistable integrators: tonic firing

A bistable integrator that reaches `tonic_on_threshold` fires steadily at `tonic_rate`, ignoring the refractory
period and rise time. Its potential is capped at `tonic_on_threshold` and keeps leaking; input tops it up. At each
steady spike, if it has leaked below `tonic_off_threshold`, the firing stops. After its refractory period, enough input
starts it again. Without input, it lasts about

$$
\tau_m \ln \frac{\theta_\text{on}}{\theta_\text{off}}
$$

(about 100 ms with the defaults: 250 ms, 15 mV and 10 mV).

## Resonators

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

## Intrinsic plasticity

With `intrinsic_plasticity=(amplitude=…, step=…, decay_time=…)`, each spike makes the neuron more excitable (LTP-IE),
by less as it builds up, and the gain fades between spikes:

$$
b \leftarrow b + a\, e^{-(b + b_0)} \quad \text{at each spike},
\qquad
b \leftarrow b\, e^{-\Delta/\tau_b} \quad \text{between spikes}
$$

with $a$ = `amplitude`, $b_0$ = `step` and $\tau_b$ = `decay_time`. Since $b$ is added to the potential in the
threshold test, a larger $b$ makes the neuron easier to fire.

## Homeostasis

With `homeostasis=(target_rate=…, strength=…)`, the neuron nudges its excitability so its firing rate approaches a
target $r^*$. It keeps an estimate $r$ of its own rate: each spike adds $1/\tau_w$ (`window`), which then fades with
time constant $\tau_w$. Between events,

$$
\frac{db}{dt} = \kappa\,(r^* - r)
$$

with $\kappa$ = `strength` (mV per Hz per second), integrated exactly, and $b$ kept within
[`min_shift`, `max_shift`]. Firing above the target lowers $b$; silence raises it. The intrinsic plasticity's
`decay_time` also applies to the shift built up this way.
