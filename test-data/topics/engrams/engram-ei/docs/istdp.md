# Vogels' inhibitory plasticity (`istdp`)

What the rule is, how the engine implements it, why it balances at its target rate, and what it does for this
network: it keeps assemblies encoded one after another from binding to each other. The rule was added to the v2
engine for [step 5](notes.md#step-5-several-assemblies) of these notes.

Contents: [The idea](#the-idea) · [The rule](#the-rule) · [Why it settles at the target rate](#why-it-settles-at-the-target-rate) ·
[How it helps this network](#how-it-helps-this-network) · [Why it ignores the learning gate](#why-it-ignores-the-learning-gate) ·
[What it costs, and what it doesn't fix](#what-it-costs-and-what-it-doesnt-fix) · [In the engine](#in-the-engine) ·
[References](#references)

## The idea

In cortex, excitation and inhibition onto a neuron are balanced: when one goes up, the other follows. Vogels et al.
(2011) proposed a learning rule for inhibitory synapses that produces this balance by itself. An inhibitory synapse
onto an excitatory cell strengthens whenever the two fire close together in time, and weakens a little with every
inhibitory spike. A cell that fires too much is often near inhibitory spikes, so its inhibition grows; a cell that
fires too little loses inhibition. Each excitatory cell ends up near a **target rate**, whatever excitation it gets.

That makes it a homeostatic rule, but a local and specific one: it acts on each synapse from what that synapse's two
neurons do, so the inhibition grows where excitation has grown, not everywhere. For memory networks, Vogels et al.
showed it lets an assembly with strong learned excitation sit quietly in the background until it is cued, instead of
taking over the network.

## The rule

![The istdp rule: its timing window, and its mean weight change against the receiver's firing rate](img/istdp-rule.png)

On a synapse from an inhibitory cell onto an excitatory one (the **receiver**), with learning rate $\eta$, time
constant $\tau$ and target rate $r_0$:

- **When the receiver fires**, the weight grows by the inhibitory spikes that arrived since the receiver's previous
  spike, each $d_k$ before now:

  $$
  \Delta w = \eta \sum_k e^{-d_k/\tau}
  $$

- **When an inhibitory spike arrives**, $\Delta$ after the receiver last fired:

  $$
  \Delta w = \eta \left( e^{-\Delta/\tau} - \alpha \right),
  \qquad
  \alpha = \frac{2 r_0 \tau}{1 + r_0 \tau}
  $$

The weight is kept within its limits.

So, as the left panel shows, an inhibitory spike near a receiver spike strengthens the synapse, whether it comes just
before or just after it (the window is symmetric). That is unlike excitatory STDP, where order matters. And every
inhibitory spike also costs $\eta\alpha$, whenever it comes. Inhibition that arrives at random times, unrelated to the
receiver's firing, therefore weakens; inhibition that keeps company with the receiver's spikes strengthens.

In `network.boo` it is on the I→E synapses:

```
(name=ie, weight=6, learning=istdp, limits=(min=0, max=30)),
...
(name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz),
```

so $\eta = 0.02$, $\tau = 20\ \text{ms}$, $r_0 = 5\ \text{Hz}$ and $\alpha = 0.182$. The weights start at 6 mV and may
range from 0 to 30 mV. The target, 5 Hz, is just above the background's 4.5 Hz.

## Why it settles at the target rate

Take an inhibitory cell firing at rate $r_I$ and a receiver firing at rate $r$, independently, as Poisson processes,
and write $x = r\tau$.

- When an inhibitory spike arrives, the time since the receiver last fired is exponentially distributed with mean
  $1/r$, so

  $$
  \left\langle e^{-\Delta/\tau} \right\rangle = \int_0^\infty r e^{-r\Delta} e^{-\Delta/\tau}\, d\Delta = \frac{x}{1 + x},
  $$

  and each inhibitory spike changes the weight by $\eta \left( \frac{x}{1+x} - \alpha \right)$ on average.
- Over an interval $T$ between two receiver spikes, the inhibitory spikes add up to
  $r_I \tau \left( 1 - e^{-T/\tau} \right)$ on average. Averaged over the receiver's intervals, that is
  $\frac{r_I \tau}{1 + x}$ per receiver spike, or $\eta \frac{x}{1 + x}$ per inhibitory spike.

Together, each inhibitory spike changes the weight on average by

$$
\langle \Delta w \rangle = \eta \left( \frac{2x}{1 + x} - \alpha \right), \qquad x = r\tau,
$$

the curve in the right panel. It is zero exactly when $x = r_0 \tau$, which is what $\alpha$ was chosen for. Above the
target the weight grows, more inhibition brings the rate down, and it settles back at $r_0$; below, the weight shrinks.

Vogels et al. use traces over *all* spikes, which gives $\alpha = 2 r_0 \tau$. The v2 engine's STDP rules count only
the receiver's most recent spike, so the engine's version uses $\alpha = \frac{2 r_0 \tau}{1 + r_0 \tau}$, which
balances at exactly $r_0$ with that pairing. A unit test simulates the rule on Poisson trains and checks the drift's
sign below, at and above the target. The rule doesn't need the two cells to be independent: correlations (an
inhibitory cell driven by the receiver's own assembly) make it strengthen faster, which is what lets it act where
excitation has grown.

## How it helps this network

![Three assemblies encoded one after another, without istdp and with it, and the inhibition onto each assembly](img/istdp-in-action.png)

**The problem** ([step 5](notes.md#step-5-several-assemblies)): the E→E rule strengthens a synapse whenever its
target fires above about 12 Hz. Once an assembly is encoded, its strong internal synapses make it idle above the
background. When the next assembly is encoded, the stimulus drives the network harder, and the previous assembly
fires more too: above the threshold, at the same time as the new one. The rule then sees the two as co-active and
binds them. With three assemblies in turn, each binding makes the next one stronger.

The figure shows `three-assemblies.inputs.toml` (encode A at 0–20 s, B at 20–40 s, C at 40–60 s; B and C share 20
cells), seed 1, with the same network except for I→E. In the top panel I→E is fixed at −6 mV; in the middle panel it
learns with `istdp`.

| Seed 1 | Without `istdp` | With `istdp` |
| --- | --- | --- |
| A's rate while B is encoded (38–39 s) | 10.4 Hz | 5.4 Hz |
| A's rate while C is encoded (58–59 s) | 17.4 Hz | 4.0 Hz |
| Idle rates of A, B, C (60–65 s) | 12.7–15.3 Hz | 6.4–7.4 Hz |
| E→E weights A↔B / A↔C / B↔C at 60 s (mV) | 0.49 / 0.54 / 1.06 | 0.26 / 0.26 / 0.90 |
| Half cue to A → B / C (extra spikes per cell) | 0.13 / 0.12 | 0.01 / −0.01 |
| Half cue to B → C (they share 20 cells) | 0.34 | 0.10 |
| Own recall, half cue | 0.51–0.61 | 0.28–0.35 |

What happens with `istdp` (bottom panel):

- **While an assembly is encoded, its inhibition grows.** Its cells fire at 40–65 Hz, far above the target, and the
  inhibitory cells they drive fire with them. So the inhibition onto A rises from 6.0 to 7.1 mV during A's 20 s, in
  steps, one per presentation.
- **Afterwards it stays.** Between and after encodings, A fires near the target, so its inhibition hardly changes.
  The extra 1.1 mV is what holds A down: it idles at 6–7 Hz instead of 13–15, and fires at 4–5 Hz while B and C are
  encoded, well below the E→E rule's threshold. A doesn't look co-active with B, so they don't bind.
- **The rest of the network loses a little inhibition.** The other cells fire just below 5 Hz, so their inhibition
  drifts down, from 6.0 to 5.3 mV over 95 s, and their rate comes up toward the target.
- **B and C share cells**, so C fires at 13–18 Hz during B's encoding and its inhibition starts rising before its own
  encoding (40 s). B↔C stays at 0.90 mV with `istdp`: overlapping assemblies are meant to be linked.

On seeds 1–3 the result holds: with `istdp` and the 1.8 mV cap, the weights between A and the others stay at
0.26–0.43 mV, and a cue to one assembly makes the others fire at most 0.06 extra spikes per cell
([the table](notes.md#with-inhibitory-plasticity-three-assemblies-seeds-13)).

## Why it ignores the learning gate

In this network the `consolidate` gate switches the E→E rule off except while a memory is encoded. `istdp` ignores
the gate: `plasticity_gain` doesn't scale it and three-factor learning doesn't defer it. That is deliberate:

- It is homeostatic: its job is to hold rates near the target, which matters as much between encodings as during
  them. An encoded assembly that idles high between encodings needs holding down then too.
- If it were gated like the E→E rule, the inhibition would only grow during encoding and could never adjust after.

## What it costs, and what it doesn't fix

- **Weaker recall.** During encoding the stimulated cells fire far above the target, so their inhibition grows while
  they learn; that weakens both the encoding and later recall. Half-cue recall falls from 0.51–0.61 extra spikes per
  cell to 0.28–0.35. The learning rate sets the trade-off: a faster rule keeps the assemblies apart just as well, but
  recall falls steeply (with two assemblies, from 0.54 at $\eta = 0.02$ to 0.17 at 0.1 and 0.08 at 0.2;
  [the two-assembly table](notes.md#with-inhibitory-plasticity-two-assemblies)). $\eta = 0.02$ is the compromise used.
- **It needs a weight cap as well.** With `istdp` alone the three assemblies still merged on seeds 2 and 3; it takes
  `istdp` and the 1.8 mV cap on E→E together.
- **It can be overwhelmed.** With LTP-IE excitability ([step 6](notes.md#excitability-and-the-three-assemblies)) the
  assemblies become more excitable faster than `istdp` can add inhibition, and they merge again.
- **It doesn't stop slow capture.** With learning always on ([step 7](notes.md#step-7-continual-learning)), the
  assemblies slowly capture their inputs over minutes even with `istdp`. Synaptic normalization fixes that; `istdp`
  alone holds rates, not the weights that drive them.

## In the engine

- The rule: `LearningRule::Inhibitory(InhibitoryStdp)` in `crates/spikes-model/src/stdp.rs` (`potentiation`,
  `depression`, `offset` for $\alpha$, and `depression_before_any_spike`: an inhibitory spike reaching a receiver that has
  never fired changes the weight by $-\eta\alpha$).
- Ignoring modulation: `LearningRule::ignores_modulation`, used by `learn` in `crates/spikes-model/src/neuron.rs`.
- In the network language: `rule=istdp` with `rate`, `time` and `target_rate` (`crates/spikes-dna`); the editor's
  hover help describes each key.
- Tests: `inhibitory_offset_and_changes` and `inhibitory_rule_balances_at_the_target_rate` in `stdp.rs`, and
  `inhibitory_stdp_ignores_a_plasticity_gate` in `crates/spikes-model/tests/modulation.rs`.

The figures are drawn by `code/diagrams.py` (`istdp-rule.png` from the formulas; `istdp-in-action.png` from seed 1
recordings of `three-assemblies.inputs.toml` with `network.boo` and with I→E fixed, passed with `--three`).

## References

- Vogels TP, Sprekeler H, Zenke F, Clopath C, Gerstner W (2011). Inhibitory plasticity balances excitation and
  inhibition in sensory pathways and memory networks. *Science* 334:1569–1573.
  [doi:10.1126/science.1211095](https://doi.org/10.1126/science.1211095)
- Litwin-Kumar A, Doiron B (2014). Formation and maintenance of neuronal assemblies through synaptic plasticity.
  *Nat Commun* 5:5319. (Assemblies kept apart by inhibitory plasticity and normalization.)
- Zenke F, Agnes EJ, Gerstner W (2015). Diverse synaptic plasticity mechanisms orchestrated to form and retrieve
  memories in spiking neural networks. *Nat Commun* 6:6922.
