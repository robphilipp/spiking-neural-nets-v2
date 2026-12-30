# Synapses and learning

*Part of [the network language](README.md).*

A synapse carries a sender's spikes to a receiver: how much each spike moves the receiver's potential (its weight and sign), how long it takes to arrive, and whether it gets through. Its weight can change: by decay, noise and normalization, and by a learning rule.

## Delay

A spike reaches the receiver after the synapse's `delay` plus the time to travel the distance $d$ at the sender's
`conduction_speed` $v$ (a straight line, or the shortest way inside the network's
[shape](README.md#a-shape-around-the-network), if it has one):

$$
t_\text{arrival} = t_\text{spike} + \text{delay} + d / v
$$

## Weight decay, stickiness and noise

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

## Limits

`limits=(min=…, max=…)` bounds the weight. With `stdp_hard`, changes stop at a bound; with `stdp_soft`, they shrink
as the weight nears it.

## Stochastic release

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

## Synaptic normalization

With `normalize=true`, each time the receiver fires (after STDP) it shifts all its normalized incoming synapses by
the same amount, so their total returns to the total of their equilibrium weights:

$$
w_k \leftarrow w_k - \frac{\sum_j w_j - \sum_j w_{\text{eq},j}}{n}
$$

over its $n$ normalized synapses. A weight that would cross its limits stops there, and the rest of the shift is
shared among the others. One synapse can then only grow at the expense of the others onto the same neuron.

## Synaptic scaling

With `scaling=(target_rate=…, time=…)`, a receiver that fires less than its target strengthens these synapses, and one
that fires more weakens them, all by the same factor (Turrigiano et al. 1998). With the receiver's rate $r$, target
$r_0$ and time constant $T$:

$$
\frac{d \ln w}{dt} = \frac{1}{T} \left( 1 - \frac{r}{r_0} \right)
$$

There is no estimate of the rate. Over a time $\Delta$ each weight grows by $e^{\Delta/T}$, also in a silent neuron, and
at each of the receiver's spikes it shrinks by $e^{-1/(r_0 T)}$. The two cancel at the target rate. Normalization, in
contrast, acts only when the receiver fires, and holds its total input rather than its rate.

Give these synapses an upper limit: in a neuron that stays silent they grow until they reach it.

## The learning rules

A synapse learns with `learning=<name>`, a rule defined in `learning_rules`. Without one it doesn't learn. In
spike-timing-dependent plasticity (STDP), a synapse changes when its receiver fires (**potentiation**: the inputs
that arrived since the receiver's previous spike strengthen it) and when an input arrives after the receiver fired
(**depression**; an input that causes a new spike gets both). Only the receiver's most recent spike counts.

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
$r_0$. Neuromodulation scales it like any rule; a receptor that should leave it alone names the other rules in its `rules`.
