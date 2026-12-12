# Neuromodulation

*Part of [the network language](README.md).*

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
