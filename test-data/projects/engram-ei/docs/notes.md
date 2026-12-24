# Engram in a recurrent E-I network: notes

The other engram projects (`engrams`, `engrams-learning-off-neuromodulator`, `engram-assemblies`) use a teacher to
pick which neurons hold each memory. This project asks whether engrams can form the way they are thought to in
cortex and hippocampus: as cell assemblies in a large, randomly wired, balanced network of excitatory (E) and
inhibitory (I) neurons. Neurons that fire together during an experience strengthen their connections, so a partial
cue later reactivates the whole group. Inhibition keeps the network stable, makes assemblies compete, and stops recall
from spreading.

Recall is modelled as **burst-and-terminate**: a cue triggers a short burst in the assembly, which then goes quiet. The
memory is kept in the synapses, not in ongoing activity. Persistent (attractor) recall is a possible follow-on.

The ideas behind the design (why each part is needed, the two kinds of recall, and the synchrony measure) are in
[background.md](background.md). The inhibitory plasticity rule, `istdp`, has its own page: [istdp.md](istdp.md). How realistic each change
is, step by step: [realism.md](realism.md).

**Split into projects (2026-12-24).** The networks and input files of steps 8, 9 and phase 4 now have projects of
their own, so that each project's networks all take the same input files: `engram-working-memory` (step 8),
`engram-sequences-compressed`, `engram-sequences` and `engram-sequences-large` (step 9), and `engram-core` (phase 4).
These notes, the figures and the scripts cover them all. Networks that need trained weights or inputs of their own are
in a project's `command-line/` folder. Paths below are from this project's folder.

**Read with the review.** An adversarial review of the engine and of this project (2026-12-18,
[docs/reports/model-review.md](../../../../docs/reports/model-review.md)) finds that the network's stability and most
later functions rest on fixes tuned or timed by hand: the E→E caps, the learning gate timed to the teacher drive,
parallel synapse sets, the delay matched to the clock, step 8's wipe, and wiring that knows the assemblies. It also
finds many results tuned on one seed and ratio measures that favour the result. Claims below should be read with it.
Phase 1 of its plan has been done: steps 9d–9f are measured again as differences, over six seeds
([Phase 1](#phase-1-honest-measures)). Its clock controls show that the clocked chain replays only at the
trained timing ([Clock robustness](#clock-robustness-p8-p9)).

Contents: [Summary](#summary) · [The network at a glance](#the-network-at-a-glance) ·
[The phases of a run](#the-phases-of-a-run) · [Seeing recall in the app](#seeing-recall-in-the-app) · [Plan](#plan) · [Step 1: the balanced baseline](#step-1-the-balanced-baseline) ·
[Step 2: learning one assembly](#step-2-learning-one-assembly) · [Step 3: rate control](#step-3-rate-control) ·
[Step 4: recall](#step-4-recall) · [Step 5: several assemblies](#step-5-several-assemblies) ·
[The current network](#the-current-network) · [Step 6: allocation and linking](#step-6-allocation-and-linking) ·
[Step 7: continual learning](#step-7-continual-learning) ·
[Step 8: working memory](#step-8-working-memory) · [Step 9: sequences](#step-9-sequences) ·
[Steps 8 and 9: write-up](#steps-8-and-9-write-up) ·
[Step 9b: completion, amplification, timing, competition, interruption](#step-9b-completion-amplification-timing-competition-interruption) ·
[Step 9c: putting the pieces together](#step-9c-putting-the-pieces-together) ·
[Step 9d: completion through disinhibition](#step-9d-completion-through-disinhibition) ·
[Step 9e: stronger assemblies, a relay, a slow window](#step-9e-stronger-assemblies-a-relay-a-slow-window) ·
[Step 9f: larger assemblies with the inhibitory engram, and a learned relay](#step-9f-larger-assemblies-with-the-inhibitory-engram-and-a-learned-relay) ·
[Phase 1: honest measures](#phase-1-honest-measures) ·
[Clock robustness (P8, P9)](#clock-robustness-p8-p9) ·
[Phase 4: the core rebuilt on the principled models](#phase-4-the-core-rebuilt-on-the-principled-models) · [Open issues](#open-issues) · [Files](#files) ·
[How it was measured](#how-it-was-measured)

## Summary

- **A balanced baseline** (step 1): 1,000 E and 250 I cells, randomly wired, fire asynchronously and irregularly at
  about 4.5 Hz. It needs weak E→E synapses (0.2 mV); at an average of 0.4–0.5 mV the network falls into network-wide
  bursts.
- **Learning left on runs away** (step 2). With `stdp_soft` on every E→E synapse, the whole network ignited within
  about 10 s, and every weight converged to the same value, erasing the assembly. Making the rule depression-heavy
  didn't help. The soft bounds pull every synapse toward $w_\text{max} A_+ / (A_+ + A_-)$, correlated or not.
- **What works:** `stdp_hard` with a depression window twice the potentiation window (40 ms against 20 ms), and
  learning switched on only while a memory is being encoded (the `consolidate` gate). The assembly's internal
  synapses grow from 0.2 to 2.1–2.3 mV, synapses from the assembly to the rest *weaken* to 0.13 mV, and the rest of
  the network doesn't change (seeds 1–3).
- **Recall works** (step 4). A 20 ms kick to part of the assembly makes the rest of it fire within 25 ms, in
  proportion to the cue (0.2 extra spikes per uncued cell for a 10% cue, 1.1–1.5 for 80%). The rest of the network
  doesn't respond, and the same cues do nothing without learning. Each recall burst ends by itself within 25 ms.
- **Burst or persistent is set by the weight cap.** With assembly weights at about 2.1 mV recall is a burst; at 3 mV
  the assembly latches on at about 85 Hz (persistent recall). Vesicle depletion, meant to end bursts, stopped learning
  instead and isn't used.
- **Several assemblies merge unless something holds the old ones down** (step 5). An encoded assembly idles above the
  rule's 12 Hz threshold, so when the next one is encoded the two look co-active and bind. With three assemblies
  encoded one after another, the weights between them reached 1.85–1.92 mV, as strong as within them. A lower weight
  cap alone (1.8 mV) helped for two assemblies, but the binding still compounded with three.
- **Inhibitory plasticity fixes it.** A [Vogels-style rule](istdp.md), `istdp`, was added to the engine for this. It strengthens
  the inhibition onto any exc cell firing above 5 Hz and weakens it below, all the time (the gate doesn't switch it
  off). With it and the 1.8 mV cap, three assemblies stay separate on all three seeds: weights between A and the
  others 0.26–0.43 mV, a cue to one assembly makes the others fire at most 0.06 extra spikes per cell, and encoded
  assemblies idle at 6–9 Hz. The cost is weaker recall, about half the step 4 response.
- **Excitability links memories encoded close in time** (step 6). With LTP-IE (each spike makes a cell a little
  easier to fire, fading over 10 s), memory B encoded 2 s after A links to it more than B encoded 60 s after: the B→A
  weights are 0.16–0.18 mV higher on all three seeds, and cross-recall is higher in 5 of 6 comparisons. Without
  excitability there is no linking at either gap. But part of the linking doesn't depend on the gap (stronger engrams
  reignite each other through shared cells), and with three assemblies encoded in turn, excitability brings the
  merging back. So it is a variant (`variants/step6-excitability.boo`), not part of `network.boo`.
- **With learning always on, memories last but slowly merge** (step 7). Without the gate, spontaneous reactivation
  keeps each assembly's weights at 1.7 mV for 10 minutes, but from about 3 minutes on, the background and the other
  assemblies wire into them: by 610 s the links between assemblies have grown from 0.25 to 0.60–0.70 mV and the idle
  rates from 7 to 15–24 Hz, and still rising. Weight decay stops that but erases the memories (300 s decay: recall
  halves in 4 minutes), and rehearsal doesn't rescue them.
- **Synaptic normalization makes continual learning stable** (step 7). With `normalize=true` on E→E (added to the
  engine for this), each cell holds the total of its incoming E→E weights fixed, so an assembly can't capture inputs
  without giving others up. With learning always on, the links between assemblies stay at 0.06 mV for 10 minutes
  (seeds 1–3), the assemblies idle at 4–6 Hz, and recall stays separate. It weakens recall with the gate, so it is
  a variant (`variants/step7-normalize.boo`).
- **Working memory is held silently, in synapses** (step 8). Holding by firing failed: assemblies strong enough to
  latch also bind together. Short-term facilitation failed too: background firing keeps every synapse facilitated.
  What works is a fast E→E layer that learns from coincidences only for 1 s after a cue, an anti-Hebbian I→E layer
  for competition, and a `forget` signal that wipes both between trials. Two engine features were added for it:
  receptor `rules` and `decay_gain`. A weak readout pulse finds the cued item 1.5–2× above the other 4 s later
  (24 of 24 trials, seeds 1–3). The network holds two items through a distractor, and three cued 1 s apart.
- **Sequences: the order is learned, replay manages one step** (step 9). Trained on compressed sequences (30 ms
  elements), a cue drives the later assemblies and holds the earlier ones down, on every seed. But the link is an
  association, not a replay in time. With a 100 ms delay line clocked by weak pulses, a cue to A makes B answer the
  next pulse 1.8–2.1× more, on time and on every seed. The step after that is faint, because each element passes on
  only a fraction of its drive. The write-up, with figures, is in
  [Steps 8 and 9: write-up](#steps-8-and-9-write-up).
- **Step 9b: amplification is the bottleneck; inhibition helps most** (seed 1 unless noted). A half cue recruits
  almost none of the uncued half (completion 0.01–0.11, seeds 1–3), and the handover falls in proportion. Denser
  assemblies (capped low enough not to latch) amplify selectively; a replay gain amplifies everything. A slow,
  NMDA-like current (new in the engine, with adaptation currents, Tsodyks–Markram plasticity and saved weights)
  times the elements 20–40 ms apart without a long delay, but each step is weak. More inhibition (step 8's anti-Hebbian layer, or
  the same layer fixed) gives the best replay yet on seeds 1–3 (B 2.3–2.7×, C 1.3–1.6×). An interrupted sequence doesn't resume, a middle start works, and
  backward replay doesn't happen. See
  [Step 9b](#step-9b-completion-amplification-timing-competition-interruption).
- **Step 9c: denser assemblies and more inhibition add up.** Together on the clocked chain, they give the best replay
  so far: after a 30 ms cue to A, B answers the next pulse 3.4–4.0× more and C the one after 1.7–2.0× more (seeds
  1–3). The slow current doesn't combine with them: trained with the elements back to back, its sequence layer
  learns a weak A→B and a skip link from A to C. NMDA-like assemblies (the voltage gate now acts throughout) don't
  complete, and an interrupted sequence still doesn't resume, with or without short-term facilitation. See
  [Step 9c](#step-9c-putting-the-pieces-together).
- **Phase 1: honest measures.** Step 9d–9f measured again as cue − no-cue differences, with seeds as the unit, 20
  trials per condition and held-out seeds 4–6, on the fixed engine:
  - larger assemblies complete (28 Hz more in the uncued half, the old ratio 0.45, 0.42 on new seeds);
  - the inhibitory engram doubles C's extra answer two elements on, but costs completion and adds nothing to B's;
  - step 9d's "doubled handover" came only from the ratio's denominator;
  - the hand-wired relay doesn't carry a cue over the pause at 120 cells: it raises C's answer whatever the cue.

  The step 9d–9f bullets below are the original statements; where they disagree with phase 1, phase 1 holds. See
  [Phase 1](#phase-1-honest-measures).
- **Step 9d: disinhibition gates but doesn't complete.** VIP-like cells that silence inhibition when an assembly
  starts to fire raise completion only when they release shared inhibition, and then B and C ignite too. Released
  per assembly (an "inhibitory engram" for each, trained in), the release is selective but brings the uncued half
  only back to where it was without the engram (completion 0.00 against 0.16, seeds 1–3). The chain gets cleaner,
  though: with the rest held down, B's answer to the pulse after a cue to A rises 5.0–9.2× over no cue (3.9–4.5×
  without). The engine now wires networks by name (`wiring=by_name`), so a trained network can grow and keep its
  weights. See [Step 9d](#step-9d-completion-through-disinhibition).
- **Step 9e: more partners complete; a relay bridges a pause; a slow window loses order.** Assemblies of 120 cells,
  or twice the connection probability within each, nearly triple completion (0.48 and 0.43 against 0.16 for half
  cues, seeds 1–3) without latching or waking B and C, and the handover improves with them. Each element's dis cells
  releasing the next one's inhibition through a slow (GABA-B-like) synapse lets C remember a cue to A across a
  300 ms pause (1.5–1.9× its answer with no cue, against 0.8–1.0×), but the relay is wired by hand and keeps C open
  rather than timing it. A 100 ms STDP window, trained with the elements 100 ms apart, learns A→C as strongly as A→B
  and hardly B→C. See [Step 9e](#step-9e-stronger-assemblies-a-relay-a-slow-window).
- **Step 9f: the pieces combine; the relay can't yet be learned.** 120-cell assemblies with the inhibitory engram
  complete at 0.33 for half cues (twice step 9d's 0.16, two-thirds of step 9e's 0.48) and give the cleanest chain
  so far: C answers pulse 2 after a half cue at 5–7× its background. The hand-wired relay still carries C over a pause
  at that size (C after a cue to A at 0.9–1.0 spikes per cell, against 0.1–0.3 without), though with five trials the
  ratios are noisy. A relay learned onto the switch cells with the sequence layer's rule learns A → disB weakly and
  B → disC not at all, and learning faster learns everything. See
  [Step 9f](#step-9f-larger-assemblies-with-the-inhibitory-engram-and-a-learned-relay).

## The network at a glance

![The network: 1,000 excitatory and 250 inhibitory neurons where they are, the four kinds of connection, the inputs and the learning gate](img/network-overview.png)

`network.boo`, as drawn above (the positions are the real ones, seen from above):

| | What | Learns? |
| --- | --- | --- |
| **E cells** | 1,000, random in a 500 µm cube; threshold 10 mV, membrane time constant 20 ms, refractory 2 ms, resting at −10 mV (so inhibition can pull them below 0) | |
| **I cells** | 250, in the same cube; time constant 10 ms, refractory 1 ms | |
| **E→E** | each pair connected with probability 0.1, 0.2 mV at first | **yes**, `stdp_hard`, 0–1.8 mV, only while the gate is quiet |
| **E→I** | p = 0.1, 0.5 mV | no |
| **I→E** | p = 0.1, −6 mV at first | **yes**, `istdp` toward 5 Hz, 0–30 mV, always |
| **I→I** | p = 0.1, −6 mV | no |
| **Background** | every E and I cell gets its own Poisson input, 200 Hz × 2.5 mV | |
| **Gate** | one neuron; each spike releases `consolidate`, which switches E→E learning off on the E cells | |

An **assembly** is a group of E cells whose synapses onto each other have been strengthened. The protocols use
fixed groups so they can be measured: A is exc-0 … exc-79, B exc-80 … exc-159, C exc-140 … exc-219 (B and C share
20 cells). The cells of a group are scattered through the cube: nothing about position makes them an assembly,
only their learned synapses. With p = 0.1, each A cell gets about 8 synapses from the other 79 A cells, against
about 100 from E cells in total.

## The phases of a run

Every protocol is built from the same four phases. The input file sets them by what it drives and when the gate fires.

| Phase | Inputs | Gate | What happens in the network |
| --- | --- | --- | --- |
| **Background** | Poisson background only | firing: learning off | Asynchronous irregular firing: E about 4.5 Hz, I about 5 Hz, low synchrony. `istdp` slowly holds each E cell near 5 Hz. |
| **Encoding** | an assembly's cells get 400 Hz × 2.5 mV more, 1 s on, 1 s off, for 20 s | quiet while the stimulus is on, firing in the gaps | The driven cells fire together at 40–65 Hz. Their synapses onto each other grow (above the rule's 12 Hz threshold) by about 0.14 mV per presentation, to about 1.6 mV after ten; their synapses onto the rest, which fires slowly, shrink. `istdp` raises the inhibition onto the driven cells. |
| **Idle** | background only | firing | The new assembly idles a little above the rest (7–9 Hz against 4.5 Hz), held down by its learned inhibition. Nothing learns but `istdp`. |
| **Recall** | a 20 ms kick (500 Hz × 4 mV) to part of an assembly, every 500 ms | firing | Each kick fires the kicked cells about twice. If the assembly was learned, their strong synapses fire the rest of it within 25 ms; the burst recruits the I cells and ends. In the control, only the kicked cells fire. |

How each input file strings them together:

| Input file | Phases |
| --- | --- |
| `baseline` | Background, 30 s (learning off throughout). |
| `encode-and-recall` | Encoding A, 0–20 s → idle, 20–25 s → recall, 25–50 s: cues to 10, 20, 40, 60 and 80% of A (exc-0 up to exc-7, -15, -31, -47, -63), 5 s each. |
| `control` | The same inputs, but the gate fires throughout, so nothing is learned: what a cue does on its own. |
| `three-assemblies` | Encoding A 0–20 s, B 20–40 s, C 40–60 s → idle, 60–65 s → recall, 65–95 s: half of A, of B, of C, then a quarter of each, 5 s each. Tests whether the assemblies stay separate. |
| `link-short`, `link-long` | Encoding A (a random pool of 200 cells, driven less hard: 250 Hz) 0–20 s → encoding B (another pool, sharing 38 cells) after a 2 s or a 60 s gap → recall: cells only in A's pool, then only in B's. With `variants/step6-excitability.boo`. |
| `continual-310`, `continual-610`, `continual-rehearse` | The three assemblies, then background for 3½ or 8½ minutes (with `continual-rehearse`, 5 cue kicks to each assembly every 30 s), then the recall of `three-assemblies`, with the gate never firing: learning stays on in every phase. With `variants/step7-normalize.boo` (or `network.boo`, to see the merging). |

`encode-and-recall` with seed 1, in full:

![encode-and-recall: the stimulus, gate and cue timing, the raster of assembly A, other E cells and I cells, the rates, and the learned weight within A](img/phases.png)

- **Encoding (0–20 s):** the purple blocks are the stimulus. In the raster, A's rows are dark during each block (the
  cells fire at 40–65 Hz) and back to background between them. The learned weight (bottom) climbs only during the
  blocks, because the gate (gold) is firing in the gaps.
- **Idle (20–25 s):** the gate fires from 20 s on, so the weight stays where it is, at 1.62 mV. A fires a little
  more than the rest (7 Hz against 4.4 Hz).
- **Recall (25–50 s):** each cue kick is a thin vertical stripe through A's rows, every 500 ms. As the cue grows
  from 10% to 80%, the stripes cover more of A's rows and the population rate's spikes grow. Nothing changes in the
  other E cells' rows or the I cells', and the weight stays flat: recall doesn't change the memory.

## Seeing recall in the app

### In the raster

![One cue kick in the raster: the learned network with an 80% and a 40% cue, and the control; below, the rates averaged over the block's ten kicks](img/recall-raster.png)

What working recall looks like (above: one kick each, seed 1, at 45.5 s and 35.5 s):

- **The kicked cells (orange) fire** in the 20 ms of the kick, about twice each. That happens with or without
  learning: compare the control on the right.
- **The rest of the assembly (green) fires with them**, within 25 ms of the kick. That is the recall, and it is
  missing in the control. In the learned network an 80% cue fires 0.62 extra spikes in each uncued A cell (the
  rate of the uncued cells peaks at about 45 Hz, against 5 Hz in the control); a 40% cue 0.35, a 10% cue almost
  nothing (`code/recall_stats.py`; the
  [step 4 table](#step-4-recall) has the earlier network's stronger response).
- **Nothing else responds:** the other E cells (grey) and the I cells (red) look the same as before the kick.
- **Then it stops.** After about 25 ms the assembly is back to background. That is burst-and-terminate recall. If
  A's rows kept firing densely after the kick, the assembly would have latched on (persistent recall, as with a
  3 mV cap in step 4); if the stripe spread into the other E rows, the network would be on its way to a
  network-wide burst.

To see it in the app:

1. Open the `engram-ei` project, choose `encode-and-recall.inputs.toml`, and run it at ×1 (50 s).
2. On the Run page, set **Show neurons** to `exc-`: the raster's rows are then exc-0 … exc-299 (it shows 300 at
   most), so **assembly A is the top 80 rows**. (The rows below are cells outside every assembly.) To show only A,
   switch the field to regex and use `^exc-([0-9]|[1-7][0-9])$`.
3. With the **Time window** at 20 s, encoding shows as dark blocks in the top 80 rows, 1 s on and 1 s off. From
   25 s, each cue is a vertical stripe every 500 ms: at 10% it covers only the top 8 rows (the cued cells); by 40–80% it runs down
   through all 80 rows, past the cued ones, and stops at row 80.
4. To look at single kicks, set the time window to 1 s, or **Freeze charts** and zoom (shift + scroll) into one
   stripe: it is about 25 ms wide, and in the rows below the cued ones the ticks fall inside it.
5. For comparison, run `control.inputs.toml` the same way: the stripes stop exactly at the last cued row.

### In the 3D view

![The same kick as the 3D view would show it: the cells that fire in 25 ms before the kick, from an 80% kick in the learned network, and in the control](img/recall-3d.png)

The 3D view (the **3D view** toggle in the Run page's Network panel) draws each neuron where it is: E cells blue, I
cells pink. Each spike flashes its neuron orange, fading over 200 ms of *wall-clock* time. It is the better view
for encoding than for recall:

- **Encoding is easy to see.** While the stimulus is on, A's 80 cells fire at 40–65 Hz, against 4.5 Hz for the
  rest, so 80 scattered cells stay lit for a second and then go dark, every 2 s. That also shows what an assembly
  is here: scattered cells, not a cluster.
- **Recall barely shows.** Each kick lights the kicked cells and, with learning, most of the rest of A, about 70
  cells for an 80% cue (above, middle). But 25 ms of background firing lights over 100 other cells anyway (left),
  and the control's kick lights almost as many cells (right), because the kicked cells are most of the assembly. The
  recalled cells, the 16 or so uncued ones, can't be picked out by eye among them.
- **Slow the run down.** At ×1 a flash lasts 200 ms of simulated time, in which more than half of the E cells fire,
  so the whole cube flickers. At ×1/16 a flash covers 12.5 ms of simulated time: the background is a sparse twinkle, and
  each kick is a brief burst of about 100–150 orange cells every 8 s of wall time.

So use the 3D view to watch encoding and the kicks, and the raster to check recall: what tells recall apart from the
kick alone is *which* cells fire, and the raster's rows show that, while the 3D view's scattered positions don't.

## Plan

| Step | What | Status |
| --- | --- | --- |
| 1 | Balanced E-I baseline, no learning: asynchronous, irregular firing at a few Hz | **done** |
| 2 | STDP on E→E; stimulate one random subset of about 8% of the E cells | **done** (`stdp_hard`, not `stdp_soft`) |
| 3 | Rate control: damping-only homeostasis and the `consolidate` gate | **gate done**; homeostasis tried in step 5, not used |
| 4 | Recall: cue 10–80% of the assembly; completion against cue size; depletion (`release`) to end each burst | **done** (no depletion) |
| 5 | Several assemblies: interference, and the within- and between-assembly weights over time | **done**, with the new `istdp` rule and a 1.8 mV cap |
| 6 | Allocation and linking: LTP-IE (`intrinsic_plasticity`) with a short decay; encode B soon after A, or long after | **done**: a timing effect, but it merges sequences |
| 7 | Continual learning (no gate). If assemblies merge or drift, add a [Vogels-style inhibitory STDP rule](istdp.md) to the engine | **done**: they merge slowly even with `istdp`; synaptic normalization (added to the engine) fixes it |
| 8 | [Working memory](#step-8-working-memory): hold a cued assembly through a delay without new learning. Persistent (an attractor that keeps firing) against activity-silent (short-term facilitation on E→E, read out by a weak pulse). Cue, delay, distractor, readout; measure how long it holds, how many items, and whether a silent trace can be read out | **done**: activity-silent, in a fast E→E layer that learns only after a cue (receptor `rules`) and is wiped between trials (receptor `decay_gain`, added to the engine); holds 2–3 items for 4 s. Holding by firing: no |
| 9 | [Sequence memories](#step-9-sequences): chains of assemblies that recall in order (A → B → C), learned with asymmetric STDP across a short gap, or chained by facilitation; then replay, forward and from a middle element | **started**: learned from compressed sequences (30 ms elements), a cue drives the later assemblies and holds the earlier ones down, over seeds 1–3. Replay one step at a time: a 100 ms delay line, clocked by weak pulses, hands over to the next element on the next pulse, but the step after that is faint |

What the engine has and lacks for this (from the v2 source, `notes/engrams/notes.md` and the `spikes-app` session):
pair-based STDP only (`stdp_hard`, `stdp_soft`, `stdp_alpha`), settable per connection; no inhibitory STDP (added in
step 5 as `istdp`), synaptic normalization or scaling; homeostatic and LTP-IE intrinsic plasticity (an excitability offset); Maass-style stochastic
release with facilitation and depletion; neuromodulator gating of plasticity; no adaptation current; weights can't be
saved and reloaded, so encoding and recall have to happen in one run.

## Step 1: the balanced baseline

### The network

| | Excitatory (`exc-`) | Inhibitory (`inh-`) |
| --- | --- | --- |
| Neurons | 1,000 | 250 |
| Threshold, membrane τ, refractory period | 10 mV, 20 ms, 2 ms | 10 mV, 10 ms, 1 ms |
| Resting potential (also the floor) | −10 mV | −10 mV |
| Placement | at random in a 500 µm cube; conduction 1 m/s | the same |
| Background | Poisson, 200 Hz × 2.5 mV per neuron | the same |

Every pair of populations is wired at random with probability 0.1, so an E cell gets about 100 E inputs and 25 I
inputs. Weights (mV per spike): E→E 0.2, E→I 0.5, I→E 6, I→I 6. The background alone puts the mean potential at about
10 mV (200 Hz × 2.5 mV × 20 ms), right at threshold, so firing is driven by fluctuations.

### Result

30 s, the first second left out, seeds 1–3:

| | Rate (mean ± SD across cells) | CV of inter-spike intervals | Synchrony χ (independent cells) |
| --- | --- | --- | --- |
| Excitatory | 4.5–4.7 ± 2.0 Hz | 0.87–0.88 | 0.047–0.048 (0.032) |
| Inhibitory | 5.0 ± 1.7 Hz | 0.89–0.90 | 0.059 (0.063) |

No cell is silent, firing is nearly Poisson-like (a CV of 1 is Poisson), and synchrony is close to what independent
cells would give ($\chi \approx 1/\sqrt{N}$; 0 is asynchronous, 1 is fully synchronous). That is the asynchronous irregular state we need before adding learning.

### What it took

- **The first version fell into network-wide bursts.** With E→E at 0.5 mV and 600 Hz × 1 mV of background, almost
  every E cell fired within 1–2 ms about every 35 ms, followed by silence (about 22–28 Hz, χ = 0.80). Lowering the drive
  or doubling inhibition barely changed this: the bursts are an E→E runaway that inhibition only ends after the
  fact.
- **E→E strength is the lever.** At 0.2 mV the bursts disappear. A deeper resting floor (−30 mV) and slower
  conduction (0.2 m/s) made little difference. Fewer, larger background inputs (200 Hz × 2.5 mV instead of 600 Hz × 1
  mV) raised the CV from about 0.7 to 0.8–0.9.
- **Headroom for learning.** Raising every E→E synapse (same seed, 5 s):

  | E→E | Exc rate | Exc χ |
  | --- | --- | --- |
  | 0.2 mV | 4.5 Hz | 0.047 |
  | 0.3 mV | 5.4 Hz | 0.059 |
  | 0.4 mV | 7.1 Hz | 0.084 |
  | 0.5 mV | 10.5 Hz | 0.151 |

  So the *average* E→E weight has to stay below about 0.3 mV. Learning will raise weights only inside an assembly
  (about 8% of the cells, so under 1% of E→E synapses), which should be fine. But if potentiation spreads to synapses
  outside the assemblies (the drift found in `notes/engrams/notes.md`), the network will start to burst. That makes
  network synchrony a useful alarm in steps 2 to 7.

## Step 2: learning one assembly

Assembly A is `exc-0` to `exc-79`: 8% of the E cells, scattered at random (neurons are placed at random). During
encoding (0–20 s) A gets 400 Hz × 2.5 mV of extra Poisson input, 1 s on and 1 s off, 10 times, which drives it to
40–90 Hz while the rest stays at about 4 Hz. Weights are reported for four classes of E→E synapse: within A (about
660), into A from the rest (7,400), out of A to the rest (7,400), and among the rest (85,000).

### First try: `stdp_soft`, learning always on

Potentiation 0.01 × 20 ms, hard limit 0 to 2.5 mV, learning on throughout. The run below has depression = potentiation;
the other rows show the weights at 30 s with more depression.

| t | within A | rest→A | A→rest | rest→rest | |
| --- | --- | --- | --- | --- | --- |
| 0 s | 0.20 | 0.20 | 0.20 | 0.20 | |
| 5 s | 1.10 | 0.40 | 0.51 | 0.25 | the assembly forms, but everything else rises too |
| 10 s | 1.10 | 0.86 | 1.02 | 0.76 | the network has ignited: all cells at about 60 Hz, χ = 0.85 |
| 30 s | 0.94 | 0.94 | 0.94 | 0.94 | every weight the same: the assembly is gone |
| 30 s, depression 1.3× | 0.86 | 0.86 | 0.86 | 0.86 | |
| 30 s, depression 1.6× | 0.80 | 0.80 | 0.80 | 0.80 | |
| 30 s, depression 2× | 0.71 | 0.71 | 0.70 | 0.70 | |

Two things combine:

- **Soft bounds favour potentiation far more than the amplitudes suggest.** `stdp_soft` scales potentiation by
  $(w_\text{max} - w)$ and depression by $(w - w_\text{min})$. At $w = 0.2$ mV and $w_\text{max} = 2.5$ mV that is 2.3
  against 0.2, so potentiation is more than 10 times stronger. Every synapse that is paired at all is pulled toward
  roughly $w_\text{max} A_+ / (A_+ + A_-)$, whether
  its pairings are signal or noise, which is the same finding as in `notes/engrams/notes.md`. Here that equilibrium
  (0.7–1.25 mV) is far above the 0.3 mV the balanced network tolerates.
- **Recurrence closes the loop.** As background weights rise, rates rise, which means more pairings, which raise the
  weights further, until the network ignites. In a recurrent network every E→E synapse helps fire its target a
  little, so pairings are slightly causal everywhere, and even a balanced rule drifts upward.

### What works: `stdp_hard`, a longer depression window, and learning only during encoding

- **Gate learning to encoding.** The `consolidate` gate (as in `engrams-learning-off-neuromodulator`) fires whenever A
  is *not* being stimulated, so the weights change only during the 10 s of stimulation. This stands for a signal that
  marks an experience worth storing (acetylcholine, novelty, arousal). With `stdp_hard` and potentiation stronger
  than depression (0.02 × 20 ms against 0.016 × 20 ms), A's internal synapses reach 1.5 mV and the rest of the network
  stays at 0.22 mV, but A→rest rises to 0.44 mV, which would let recall spill over.
- **Make the depression window twice as long** (0.012 × 40 ms). For uncorrelated pre and post spikes, the drift is
  about (spikes-app's derivation from the rule)

  $$
  \frac{dw}{dt} \approx r_\text{pre}\, r_\text{post} \left[ \frac{A_+ \tau_+}{1 + r_\text{post} \tau_+} - \frac{A_- \tau_-}{1 + r_\text{post} \tau_-} \right].
  $$

  With the longer $\tau_-$ the depression term shrinks faster as the post rate rises, so the sign depends on how fast the *target*
  fires: net depression below about 12 Hz, net potentiation above. That is a rate threshold, like the BCM rule.
  Synapses onto A cells (firing at 40–90 Hz) grow; synapses onto background cells (4 Hz) weaken.

At 20 s (end of encoding) and 50 s (end of the run; learning is off after 20 s):

| Rule | within A | rest→A | A→rest | rest→rest | A when idle | exc χ when idle |
| --- | --- | --- | --- | --- | --- | --- |
| `stdp_hard` 0.02 / 0.016, both 20 ms | 1.51 | 0.29 | 0.44 | 0.218 | 9 Hz | 0.061 |
| **`stdp_hard` 0.02 × 20 ms / 0.012 × 40 ms** (seeds 1–3) | **2.11–2.25** | 0.29–0.30 | **0.12–0.13** | **0.196** | 14–18 Hz | 0.055–0.065 |
| the same, potentiation 0.04 / 0.024, max 3 mV | 2.99 | 0.39 | 0.13 | 0.196 | **82–87 Hz** | 0.147 |

The weights don't change after 20 s (to the third decimal), so the gate works. The last row is the persistent case:
see [Step 4](#step-4-recall).

## Step 3: rate control

Planned as damping-only homeostasis plus the `consolidate` gate. The gate turned out to be needed already in step 2.
With it, background rates and synchrony stay at their step 1 values through encoding and recall (exc 4.1–4.3 Hz, χ
0.055–0.073), so homeostasis isn't needed yet. It may be once several assemblies are stored (step 5) or learning stays
on (step 7).

## Step 4: recall

From 25 s, the first 8, 16, 32, 48 or 64 cells of A (10–80%) get a 20 ms kick (500 Hz × 4 mV) every 500 ms, 10 kicks
per cue size. Around each kick, spikes per cell are counted in each group and the cell's own rate just before the
kick is subtracted, so 0 means no response.

Extra spikes per uncued A cell in the 25 ms after the kick (seeds 1–3), and the control (same protocol, learning off):

| Cue | Learned | Control | Rest of exc, learned |
| --- | --- | --- | --- |
| 10% (8 cells) | 0.17–0.25 | −0.01 | 0.00 |
| 20% (16) | 0.42–0.52 | 0.01 | 0.00 to −0.02 |
| 40% (32) | 0.67–0.79 | −0.01 | −0.01 to −0.03 |
| 60% (48) | 0.98–1.23 | −0.04 | −0.02 to −0.03 |
| 80% (64) | 1.12–1.45 | 0.02 | −0.03 |

- **The assembly completes, in proportion to the cue.** The cued cells fire about 1.6–2.5 spikes each. The uncued A
  cells follow within 25 ms, and more strongly the larger the cue. The rest of the network doesn't respond (slightly
  negative: the recall burst recruits inhibition, which quietens everyone else for a moment).
- **The burst ends by itself.** 25–150 ms after the kick the uncued cells are back at their idle rate (within ±0.3
  spikes, no consistent sign). That is burst-and-terminate without any depletion: the burst recruits inhibition, which
  ends it.
- **Completion is graded, not all-or-none.** The response rises roughly in step with the cue instead of jumping once
  the cue passes a threshold. Each A cell receives only about 8 synapses from other A cells (8% × 0.1 × 1,000), so a
  cue of k cells reaches each uncued cell through about k/10 synapses on average, with a lot of scatter.
- **Persistent recall is one step away.** With assembly weights at their 3 mV cap (last row of the step 2 table), the
  assembly latches on after encoding and stays at 82–87 Hz without any cue. The cue makes no difference then. So the
  cap on the E→E weights (2.5 mV) is what keeps this network in the burst-and-terminate regime.

### Vesicle depletion: tried, not used

Depletion on E→E synapses (`release=(facilitation_base=1, facilitation_step=0, depletion_base=2 or 3,
depletion_step=1, depletion_time=150 or 100 ms)`) was meant to end recall bursts. It stopped learning instead: within
A reached only 0.48 or 0.78 mV, and recall disappeared (0.04 and 0.18 extra spikes for an 80% cue). In the engine a
spike that isn't released has no effect at all, including on learning, and A fires fast during encoding, so most of
its spikes go unreleased. Since inhibition already ends the bursts, depletion isn't needed.

## Step 5: several assemblies

`three-assemblies.inputs.toml` encodes A (`exc-0`–`exc-79`) at 0–20 s, B (`exc-80`–`exc-159`) at 20–40 s and C
(`exc-140`–`exc-219`, sharing 20 cells with B) at 40–60 s, each the same way as A in step 2. From 65 s it cues half and
then a quarter of each assembly, choosing cells that belong to no other assembly. `code/crosstalk_stats.py` measures
the extra spikes per uncued cell of *every* assembly after each cue. The weights between A and B, and between A and C,
measure merging cleanly. B↔C includes synapses onto the 20 shared cells, so it is high by construction.

### With the step 4 network: the assemblies merge

Seed 1, weight cap 2.5 mV. At 60 s the weights between assemblies are as strong as those within them (A↔B 1.85, A↔C
1.92, B↔C 2.00 mV, within each 2.3 mV). After encoding, all 220 cells stay on together at about 70 Hz (χ = 0.36): one
persistent attractor. Any cue recalls all three about equally. The run took 8.6 minutes for 95 s.

**Why:** an assembly that has been encoded idles above the rule's 12 Hz threshold (A at 14–18 Hz in step 4). When the
next assembly is encoded, the old one is pulled up further (A fired at 44 Hz while B was encoded), so the rule sees
both as active and strengthens the synapses between them. The gate doesn't help: it is open for the new memory, and
the old one is active at the same time.

### Two assemblies: the weight cap against homeostasis

A shorter test (A at 0–20 s, B at 20–40 s, then half of each cued; seed 1):

| Variant | A↔B at 40 s | A while B encoded | A cue → A / B | B cue → B / A |
| --- | --- | --- | --- | --- |
| cap 2.5 mV (step 4) | 0.76 | 41 Hz | 1.00 / 0.37 | 0.65 / 0.50 |
| cap 2.0 mV | 0.42 | 14 Hz | 0.65 / 0.03 | 0.51 / 0.12 |
| **cap 1.8 mV** | **0.34** | 10 Hz | **0.55 / 0.01** | **0.46 / 0.07** |
| cap 1.6 mV | 0.32 | 8 Hz | 0.42 / 0.00 | 0.35 / 0.05 |
| cap 2.5, homeostasis 6 Hz, strength 0.05, floor −4 mV | 0.21 | 3 Hz | 0.14 / −0.03 | 0.06 / 0.00 |
| cap 2.0, homeostasis 6 Hz, strength 0.01, floor −1.5 mV | 0.24 | 5 Hz | 0.41 / −0.01 | 0.23 / 0.06 |
| cap 2.0, homeostasis 8 Hz, strength 0.02, floor −1 mV | 0.27 | 7 Hz | 0.47 / 0.00 | 0.30 / 0.06 |

(Homeostasis: `homeostasis=(target_rate, strength, window=2 or 5 s, min_shift, max_shift=0 mV)` on the exc cells, so
it can only lower excitability.) A lower cap keeps an encoded assembly's idle rate lower, so it binds less to the next
one, but recall gets weaker. Homeostasis separates the assemblies more, but it also acts *during* encoding (the
stimulated cells fire far above any target), so it weakens learning, most of all for the later assembly. At a −4 mV
floor it almost abolished recall.

### Three assemblies with a 1.8 mV cap: still merging, and variable

| | A↔B | A↔C | B↔C | idle A / B / C after encoding | exc χ, idle |
| --- | --- | --- | --- | --- | --- |
| seed 1 | 0.49 | 0.54 | 1.06 | 13 / 14 / 15 Hz | 0.077 |
| seed 2 | 0.86 | 0.97 | 1.37 | 35 / 38 / 39 Hz | 0.180 |

Extra spikes per uncued cell after a cue to half of an assembly:

| Cue | → A | → B | → C |
| --- | --- | --- | --- |
| A, seed 1 | **0.51** | 0.13 | 0.12 |
| B, seed 1 | 0.08 | **0.55** | 0.34 |
| C, seed 1 | 0.20 | 0.34 | **0.61** |
| A, seed 2 | **0.59** | 0.38 | 0.43 |
| B, seed 2 | 0.41 | **0.66** | 0.66 |
| C, seed 2 | 0.52 | 0.71 | **0.85** |

Each new assembly binds a little to every earlier one, and the binding compounds: once the earlier ones idle higher,
the next encoding pulls them in more. In seed 2 the three are well on the way to merging. Most of the binding happens
while C is encoded: C shares cells with B, so encoding C ignites B, and B pulls in A through what they already share.
The weight cap alone can't fix this, so this is the point where the plan called for inhibitory plasticity
([Vogels et al. 2011](istdp.md)).

### The engine's new rule: `istdp`

Described in full, with figures, in [istdp.md](istdp.md). Added to the v2 engine for this step (`crates/spikes-model/src/stdp.rs`, `neuron.rs`; parsing and help in
`crates/spikes-dna`). On I→E synapses it holds each exc cell near a target rate $r_0$:

- an inhibitory spike arriving $\Delta$ after the receiver last fired changes the weight by
  $\eta \left( e^{-\Delta/\tau} - \alpha \right)$
- a receiver spike changes it by $\eta \sum_k e^{-d_k/\tau}$, over the inhibitory spikes since its previous spike,
  each $d_k$ before now

with $\alpha = \frac{2 r_0 \tau}{1 + r_0 \tau}$. So inhibition near a receiver spike, before or after, strengthens, and every inhibitory
spike also weakens the synapse a little. A receiver firing above $r_0$ gets more inhibition, one firing below gets
less. Vogels et al. use traces over all spikes and $\alpha = 2 r_0 \tau$. Here only the receiver's last spike counts (like the
other rules in the engine), and the $1 + r_0 \tau$ makes the rule balance at exactly $r_0$ for independent Poisson trains
(checked in a unit test).

**It ignores neuromodulation:** `plasticity_gain` doesn't scale it and three-factor learning doesn't defer it. So it
keeps running while the `consolidate` gate has switched the E→E rule off. It is homeostatic, and an assembly that idles
high between encodings needs holding down then too.

In the network: `(name=istdp, rule=istdp, rate=0.02, time=20 ms, target_rate=5 Hz)` on the I→E synapse type, with
limits 0–30 mV (starting at 6 mV).

### With inhibitory plasticity: two assemblies

The learning rate η sets a trade-off. The stimulated cells fire far above the target during encoding, so their
inhibition grows then too, which weakens the encoding (the same problem as homeostasis, more mildly). Seed 1, cap
2.5 mV:

| η | A↔B | A while B encoded | A cue → A / B | B cue → B / A |
| --- | --- | --- | --- | --- |
| off | 0.76 | 41 Hz | 1.00 / 0.37 | 0.65 / 0.50 |
| 0.02 | 0.29 | 6 Hz | 0.54 / −0.03 | 0.33 / 0.04 |
| 0.05 | 0.24 | 4 Hz | 0.32 / −0.02 | 0.16 / 0.01 |
| 0.1 | 0.23 | 4 Hz | 0.17 / −0.01 | 0.08 / −0.02 |
| 0.2 | 0.22 | 3 Hz | 0.08 / 0.03 | 0.07 / 0.03 |

### With inhibitory plasticity: three assemblies, seeds 1–3

Weights at 60 s, idle rates (60–65 s), and the extra spikes per uncued cell after a cue to half of an assembly. "Own":
the cued assembly; "A → B, C": the larger of B's and C's response to an A cue; "B, C → A": the larger of A's
responses to B and C cues. B↔C and the B–C responses include the 20 shared cells.

| Setting | A↔B | A↔C | B↔C | Idle A/B/C | Own A/B/C | A → B, C | B, C → A | B → C, C → B |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cap 2.5, η 0.02, s1 | 0.31 | 0.31 | 1.16 | 8/9/10 Hz | 0.59/0.47/0.56 | 0.01 | 0.04 | 0.23, 0.28 |
| cap 2.5, η 0.02, s2 | 0.77 | 0.91 | 1.46 | 30/33/35 Hz | 0.64/0.83/1.18 | 0.42 | 0.70 | 0.66, 0.86 |
| cap 2.5, η 0.02, s3 | 0.52 | 0.56 | 1.62 | 15/25/22 Hz | 0.74/1.05/0.97 | 0.24 | 0.19 | 0.66, 0.77 |
| cap 2.5, η 0.03, s1–3 | 0.28–0.49 | 0.28–0.56 | 1.05–1.41 | 7–13 Hz | 0.33–0.77 | ≤ 0.16 | ≤ 0.22 | 0.13–0.54 |
| cap 2.0, η 0.02, s1–3 | 0.28–0.44 | 0.29–0.48 | 0.97–1.19 | 7–11 Hz | 0.37–0.69 | ≤ 0.09 | ≤ 0.15 | 0.16–0.31 |
| **cap 1.8, η 0.02, s1** | **0.26** | **0.26** | 0.90 | 6/7/7 Hz | 0.35/0.29/0.28 | 0.01 | 0.01 | 0.10, 0.10 |
| **cap 1.8, η 0.02, s2** | **0.39** | **0.43** | 0.95 | 9/8/9 Hz | 0.34/0.30/0.45 | 0.04 | 0.06 | 0.15, 0.19 |
| **cap 1.8, η 0.02, s3** | **0.29** | **0.29** | 1.04 | 7/9/8 Hz | 0.51/0.59/0.39 | 0.05 | −0.01 | 0.24, 0.18 |

(For comparison, cap 1.8 without `istdp`: A↔B 0.49 and 0.86, A↔C 0.54 and 0.97 on seeds 1 and 2.)

Neither the cap nor the rule is enough alone. The rule holds encoded assemblies down, and the lower cap keeps them
from idling high enough for the rule to lose. Together they keep A separate from B and C on every seed, with cross-talk
under a tenth of the own response. That combination is now `network.boo`. The cost is recall: the own response is about
half of what one assembly gave in step 4.

## The current network

`network.boo` now has the 1.8 mV cap and `istdp` (the step 4 network is kept in `variants/step4-one-assembly.boo`).
The single-assembly protocols again, seeds 1–3:

| | Step 4 network | Current network |
| --- | --- | --- |
| Background (`baseline`, seed 1) | exc 4.5 Hz, CV 0.88, χ 0.047 | exc 4.5 Hz, CV 0.88, χ 0.048 |
| Within A after encoding | 2.11–2.25 mV | 1.62–1.70 mV |
| A→rest | 0.12–0.13 mV | 0.13–0.14 mV |
| A idle (21–25 s) | 14–18 Hz | 7–8 Hz |
| Uncued A, extra spikes after a 10 / 20 / 40 / 60 / 80% cue | 0.17–0.25 / 0.42–0.52 / 0.67–0.79 / 0.98–1.23 / 1.12–1.45 | 0.02–0.12 / 0.12–0.21 / 0.33–0.35 / 0.46–0.67 / 0.62–0.76 |
| Uncued A cells firing within 50 ms of an 80% cue (above baseline) | 29–34% | 41–44% |
| Control (no learning) | ≈ 0 | ≈ 0 |

Recall is weaker in spikes but more reliable: with A idling lower, a larger share of its cells respond.


## Step 6: allocation and linking

In the brain, which cells join an engram isn't decided by the input alone: cells that are more excitable at the time
win the competition (Han et al. 2007), and two memories encoded close in time share more cells, because the cells
recruited by the first are still excitable during the second. That links the memories: recalling one brings back the
other (Cai et al. 2016). See [background.md](background.md#the-pieces-and-why-each-is-needed).

### The protocol

So far a memory's stimulus picked its engram exactly. For allocation to matter, `link-short.inputs.toml` and
`link-long.inputs.toml` instead give each memory a **pool** of 200 random exc cells (A's and B's pools share 38 cells
by chance; `code/pools.json`) and drive the whole pool moderately (250 Hz × 2.5 mV of extra input, 1 s on and 1 s off,
10 times). Which pool cells fire fast enough to learn is then up to the network.

| | link-short | link-long |
| --- | --- | --- |
| Encode A | 0–20 s | 0–20 s |
| Encode B | 22–42 s (2 s after A) | 80–100 s (60 s after A) |
| Cue A, then cue B (half of the cells in one pool and not the other; 20 ms kicks every 500 ms) | 47–57 s | 105–115 s |

`code/link_stats.py` calls a pool cell part of its memory's **engram** if the mean weight it receives from the rest of
its pool has grown above 0.5 mV (from 0.2). **Linking** is measured by the weights between the two engrams and by
**cross-recall**: after a cue to A, the extra spikes per cell in B's engram cells that are *outside A's pool* (so they
can only be reached through learned synapses), and the same the other way.

Excitability is LTP-IE on the exc cells: `intrinsic_plasticity=(amplitude, step=0 mV, decay_time=10 s)`. Each spike
raises the cell's excitability $b$ by $a\, e^{-b}$ ($a$ is `amplitude`), and $b$ fades with a 10 s time constant, so 2 s after A
the cells that encoded it are still primed, and 60 s after they aren't. (In the brain this lasts hours; everything
here is scaled down.)

### The drive

Seed 1, short gap:

| Drive | Excitability | Pool rate, A encoded | Engram sizes A / B | A↔B weights | Cross-recall A→B / B→A |
| --- | --- | --- | --- | --- | --- |
| 150 Hz | off | 16 Hz | 2 / 3 | – | – |
| 150 Hz | 0.05 mV | 19 Hz | 12 / 16 | 0.56 / 0.52 | −0.02 / 0.00 |
| 250 Hz | off | 27 Hz | 119 / 123 | 0.29 / 0.27 | 0.01 / 0.01 |
| 250 Hz | 0.05 mV | 36 Hz | 172 / 189 | 0.61 / 1.38 | 0.70 / 0.79 |
| 350 Hz | off | 51 Hz | 195 / 198 | 0.56 / 1.63 | 0.63 / 1.03 |

At 150 Hz almost nothing is learned, and at 350 Hz the memories bind even without excitability, so 250 Hz is used.
Without excitability, about 60% of each pool joins its engram. With it, 75–95% do, and the engrams are stronger (the
weights within them 1.0–1.3 mV instead of 0.77).

### Linking depends on the gap, but not only on it

| Excitability | Seed | B→A weight, 2 s / 60 s gap | Cue A → B, 2 s / 60 s | Cue B → A, 2 s / 60 s | Own recall (A, B), 2 s gap |
| --- | --- | --- | --- | --- | --- |
| off | 1 | 0.27 / 0.27 | 0.01 / −0.03 | 0.01 / −0.02 | 0.17, 0.25 |
| off | 2 | 0.30 / 0.27 | 0.08 / −0.01 | 0.05 / 0.01 | 0.39, 0.26 |
| off | 3 | 0.29 / 0.27 | −0.02 / −0.02 | 0.03 / −0.02 | 0.17, 0.25 |
| 0.05 mV | 1 | 1.38 / 1.24 | 0.70 / 0.61 | 0.79 / 0.70 | 0.84, 0.93 |
| **0.02 mV** | 1 | **0.69 / 0.52** | **0.25 / 0.06** | **0.44 / 0.30** | 0.59, 0.70 |
| **0.02 mV** | 2 | **1.04 / 0.88** | **0.37 / 0.31** | 0.64 / 0.66 | 0.81, 0.66 |
| **0.02 mV** | 3 | **0.80 / 0.62** | **0.16 / 0.09** | **0.68 / 0.35** | 0.51, 0.93 |

(A→B weights: 0.26–0.30 mV without excitability; 0.34–0.46 with 0.02 mV, also a little higher after the short gap.)

- **Without excitability the memories stay separate** at either gap: the weights between them stay at their starting
  0.2–0.3 mV and neither cue recalls the other.
- **With 0.02 mV there is a timing effect:** after a 2 s gap B→A is 0.16–0.18 mV stronger than after 60 s on every
  seed, and cross-recall is higher in 5 of the 6 comparisons (equal in the sixth). That is the linking of Cai et al.
- **But much of the linking doesn't depend on the gap.** With 0.05 mV the 60 s gap links almost as much as the 2 s
  gap. Excitability doesn't only prime A's cells for B; it also makes every engram stronger. When B is encoded it
  drives the 38 shared cells, those reignite A's engram, A fires along with B, and the rule binds them. The
  asymmetry (B→A much stronger than A→B) fits this: it is A's cells firing fast *during B's encoding* that
  strengthens the synapses onto them.
- **The overlap measure doesn't show allocation here.** Almost all of the 38 shared cells end up in both engrams in
  every condition, with or without excitability, which is what chance predicts when 60–95% of each pool joins. Seeing
  excitability bias which cells are shared would need sparser engrams (more competition: bigger pools, a weaker
  drive, or stronger inhibition).
- **Excitability also strengthens recall** of the memory itself: 0.51–0.93 extra spikes per cell, against 0.17–0.39
  without it.

### Excitability and the three assemblies

The same 0.02 mV excitability in the three-assembly protocol (seeds 1–3) brings the merging back: A↔B 0.56–1.14,
A↔C 0.65–1.31 mV, the assemblies idle at 17–47 Hz, and a cue to A makes B or C fire 0.33–0.57 extra spikes per cell
(against ≤ 0.05 without excitability). The mechanism that links memories encoded close in time also binds each
assembly to the next one when they are encoded one after another, and `istdp` at η = 0.02 can't hold the more
excitable assemblies down. So `network.boo` doesn't have excitability; the step 6 network is
`variants/step6-excitability.boo`.

## Step 7: continual learning

Until now a gate switched E→E learning on only while a memory was presented. In the brain there is no such clean
switch, so step 7 asks what happens with learning always on: do the memories survive the network's own background
activity, and do they stay separate?

### The protocol

`continual-310.inputs.toml` and `continual-610.inputs.toml`: the three assemblies of step 5 (A 0–79, B 80–159,
C 140–219) encoded the same way at 0–60 s, then background only, then the step 5 cues in the last 30 s. The gate
never fires, so `stdp_ee` runs the whole time, during the background and the cues too. `istdp` runs as before.
Seed 1 throughout.

### Learning always on

| t (s) | Within A / B / C | Background → B / C | A↔B / A↔C / B↔C | Background → background | Idle rates A / B / C (Hz) |
| --- | --- | --- | --- | --- | --- |
| 60 | 1.67 / 1.61 / 1.68 | 0.30 / 0.29 | 0.25 / 0.25 / 0.91 | 0.17 | 6.6 / 6.9 / 7.6 |
| 180 | 1.69 / 1.64 / 1.71 | 0.30 / 0.31 | 0.26 / 0.26 / 0.93 | 0.12 | |
| 300 | 1.71 / 1.65 / 1.72 | 0.37 / 0.41 | 0.32 / 0.34 / 0.96 | 0.10 | 6.8 / 8.8 / 10.3 (at 270 s) |
| 420 | 1.72 / 1.66 / 1.73 | 0.50 / 0.58 | 0.42 / 0.47 / 1.01 | 0.10 | 11.2 / 13.2 / 15.9 |
| 610 | 1.73 / 1.69 / 1.74 | 0.75 / 0.88 | 0.60 / 0.70 / 1.13 | 0.10 | 15.0 / 19.5 / 23.5 (at 570 s) |

(Weights in mV. With the gate, the same 310 s run stays flat: every class within 0.01 mV of its 60 s value,
idle rates 6.0–7.4 Hz.)

- **The memories don't fade.** Each assembly fires above the rule's 12 Hz threshold in its spontaneous
  reactivations, so its own weights are kept up, even creep up. Recall at 280 s is as good as with the gate
  (0.31–0.39 extra spikes per cell to a half cue, against 0.28–0.32).
- **The background unlearns.** Background cells fire at 4–5 Hz, below the threshold, so the weights between them
  fall from 0.20 to 0.10 mV. That makes the assemblies stand out more at first.
- **Then the assemblies capture their inputs.** After about 3 minutes, the synapses from background cells and from
  the other assemblies onto B and C start to grow, because the assemblies now fire fast enough that any input which
  happens to precede their bursts gets potentiated. They fire more, which potentiates more. The idle rates triple by
  10 minutes, the links between assemblies more than double, and nothing in the table has levelled off. By 610 s a cue
  to A makes C fire 0.19 extra spikes per cell (about 0 in a 95 s run). `istdp` raises their inhibition, but more slowly than
  the excitation grows.

So the instability step 5 fixed at the timescale of encoding comes back, slower, when learning never stops.

### Weight decay and rehearsal

`variants/step7-decay.boo` adds `decay=(time=…)` to the E→E synapses: every weight relaxes toward 0.2 mV. Since
the recording only holds learning changes, `assembly_stats.py --decay-s` decays each weight from its last change.

| E→E decay | Within the assemblies at 310 s | Links between them | Idle rates at 270 s (Hz) | Recall to a half cue at the end |
| --- | --- | --- | --- | --- |
| none | 1.66–1.73 | 0.32–0.36, rising | 6.8–10.3 | 0.31–0.39 |
| 300 s | 0.99–1.16 | 0.15–0.16 | 4.6–5.5 | 0.13–0.17 |
| 100 s | 0.26–0.32 | 0.14 | 3.8–4.2 | ≈ 0 |
| 300 s, with rehearsal | 1.04–1.21 | 0.15–0.17 | 4.5–5.9 | 0.13–0.16 |
| none, with rehearsal | 1.67–1.73 | 0.34–0.37, rising | 7.2–10.9 | 0.29–0.34 |

- **Decay stops the merging, and the memories with it.** Spontaneous reactivation doesn't hold an assembly against
  decay: as it weakens it reactivates less, and decays faster. With a 300 s time constant the assemblies keep about
  60% of their learned weight at 310 s, and recall halves; with 100 s they are gone.
- **Rehearsal doesn't rescue them** (`continual-rehearse.inputs.toml`: five cue kicks to half of each assembly every
  30 s). A short cue makes the assembly fire one burst, about 2 spikes per cell, which isn't enough potentiation to
  outweigh the decay, and without decay it doesn't stop the drift either.

### What it means

With these rules alone there is no setting in which memories are both kept and kept apart while learning is on:
what keeps an assembly (it reactivates above the rate threshold) is the same thing that makes it capture its inputs,
and what stops the capture (decay) is indifferent to which weights matter.

### Synaptic normalization

The models that learn continually (Litwin-Kumar & Doiron 2014, Zenke et al. 2015) have a piece this network
lacked: **synaptic normalization**, which holds each cell's total excitatory input fixed. It is now in the engine as
`normalize=true` on synapse settings: each time a cell fires, after STDP, it shifts all its normalized incoming
weights by the same amount so that their total is back at the total of their initial weights (subtractive, as in
Litwin-Kumar & Doiron; a weight that reaches a limit stops there and the rest is shared out). It only undoes
changes, so it does nothing while learning is gated off, and a network without it runs exactly as before (the same
2,066,343 spikes in `continual-310`). `variants/step7-normalize.boo` is `network.boo` with `normalize=true` on E→E.

An assembly cell gets about 8 synapses from its own assembly and about 92 from elsewhere. When encoding raises the
8 to about 1.4 mV, the other 92 give up the difference and fall to about 0.08 mV. From then on any input that grows
has to take from the others, and the assembly's own synapses, being the strongest and the most often active, keep
winning.

Learning always on, seed 1, 610 s (`continual-610.inputs.toml`):

| t (s) | Within A / B / C | Background → A / B / C | A↔B / A↔C / B↔C | Idle rates A / B / C, rest (Hz) |
| --- | --- | --- | --- | --- |
| 60 | 1.41 / 1.29 / 1.33 | 0.094 / 0.091 / 0.089 | 0.054 / 0.050 / 0.56 | 4.1 / 3.8 / 4.0, 4.7 |
| 300 | 1.52 / 1.37 / 1.40 | 0.080 / 0.082 / 0.080 | 0.065 / 0.063 / 0.57 | 4.7 / 4.3 / 4.5, 5.4 (at 270 s) |
| 610 | 1.57 / 1.46 / 1.47 | 0.075 / 0.075 / 0.074 | 0.060 / 0.061 / 0.59 | 5.5 / 5.7 / 5.8, 5.8 (at 570 s) |

And the three seeds at 310 s (`continual-310.inputs.toml`), with and without normalization:

| Seed | Normalization | Within the assemblies | Background → assemblies | A↔B / A↔C | Idle rates at 270 s (Hz) | Own recall (half cue) | Largest cross-talk |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | off | 1.66–1.73 | 0.28–0.42, rising | 0.32 / 0.36 | 6.8–10.3 | 0.31–0.39 | 0.19 |
| 2 | off | 1.72–1.76 | 0.62–0.70, rising | 0.70 / 0.80 | 16.3–18.7 | 0.28–0.54 | 0.32 |
| 3 | off | 1.73–1.77 | 0.45–0.68, rising | 0.59 / 0.60 | 10.9–16.3 | 0.38–0.56 | 0.31 |
| 1 | **on** | 1.39–1.53 | 0.079–0.080 | 0.062 / 0.062 | 4.3–4.7 | 0.19–0.34 | 0.04 |
| 2 | **on** | 1.40–1.55 | 0.077–0.085 | 0.067 / 0.070 | 4.4–5.2 | 0.24–0.40 | 0.06 |
| 3 | **on** | 1.40–1.58 | 0.067–0.077 | 0.063 / 0.061 | 4.7–5.2 | 0.27–0.41 | 0.04 |

(Cross-talk: extra spikes per cell in another assembly's uncued members after a half cue. B↔C, which share 20
cells, is 0.57–0.61 mV with normalization and 0.97–1.21 without.)

- **The merging is gone.** With normalization, the inputs into the assemblies and the links between them stay flat
  or fall for 10 minutes, on all three seeds; without it they grow without levelling off, faster on seeds 2 and 3
  than on seed 1.
- **The memories are kept.** The weights within the assemblies even creep up (by about 0.1 mV per 5 minutes,
  slowing), because their own synapses win the competition for each cell's budget. Recall after 10 minutes is as
  good as after 5.
- **The background doesn't unlearn.** Without normalization the weights between background cells fell from 0.20 to
  0.10 mV; with it they stay at 0.20–0.21 (what depression takes, the next spike gives back).
- **Something still drifts slowly.** All exc cells, in the assemblies and out of them, fire faster over the 10
  minutes: from 4–5 Hz to about 5.7 Hz. It happens without normalization too (the background's rate rose from 4.3 to
  5.4 Hz there), so it isn't the assemblies; `istdp` is set for 5 Hz, and the network is settling toward it.
- **The price is weaker recall with the gate.** With normalization, the gated three-assembly test
  (`three-assemblies.inputs.toml`) still keeps the assemblies apart (cross-talk ≤ 0.01), but encoding takes their
  inputs away and the assemblies end at 1.22–1.31 mV instead of 1.57–1.63, so a half cue recalls 0.12–0.26 extra
  spikes per cell instead of 0.28–0.32. That is why `network.boo` doesn't have it; for continual learning, use
  `variants/step7-normalize.boo` with the `continual-*` protocols.

So the network can learn continually: the gate isn't needed once each cell's excitatory input is normalized, and
neither decay nor rehearsal is.

## Step 8: working memory

*Done*: the best network is `../engram-working-memory/step8-forget.boo` (see *Forgetting* below). Steps 1–7 store memories in learned weights, recalled as a burst that ends by itself
([burst-and-terminate](background.md#two-kinds-of-recall-burst-and-terminate-and-persistent)). Working memory holds
an item for seconds after one cue, with no new learning, until it is replaced or cleared. Two mechanisms, tried apart
on the same network and assemblies:

**8a: persistent (an attractor).** The assembly keeps firing through the delay on its own recurrent excitation. A
variant raises the E→E cap above 1.8 mV, so that learned assemblies can latch; shared inhibition lets one win. It
switches off on an inhibitory pulse (a drive to the I cells) or when another assembly is cued. Risks: spontaneous
ignition from the background, and an assembly that can't be switched off.

**8b: activity-silent (short-term facilitation).** After the cue's burst the assembly goes quiet, but its E→E
synapses stay facilitated for about a second (Mongillo, Barak and Tsodyks 2008). A weak pulse to all E cells then
reignites the facilitated assembly and not the others. The engine has this already, as `release`, with no change:
the release probability is `1 − e^(−C·V)`, and C rises by `facilitation_step` with each arriving spike (released or not), decaying
with `facilitation_time`. Facilitation only matters when release at rest is unreliable, so `../engram-working-memory/step8-silent.boo` sets
`facilitation_base` 0.01 and `facilitation_step` 0.006 (p ≈ 0.25 at the background rate), `facilitation_time` 1 s,
depletion as usual (`depletion_time` 200 ms) so each burst still ends, and a higher cap on E→E (3 mV, `potentiation`
0.03) to make up for the lower release. Learning happens as in steps 2–5, with release on; A→A reaches about 2.6 mV.

First results (`wm-hold`, seed 1): the readout gets 0.93 spikes per cell from the cued assembly 0.5 s after the cue,
against 0.54–0.60 from the other assembly or with no cue; about 0.7 at 1 s, and no difference at 2 s. Through the
delay the cued assembly fires at the background rate, so the trace is silent. With `facilitation_time` 2 s, both
assemblies fire at 10–18 Hz through the delay whatever was cued: not specific. A cap of 4 mV with `potentiation`
0.05 and a smaller `depletion_step` ran away into network-wide bursting.

Attempts to make the trace last longer (`make_inputs.py` takes `WM_CUE_MS`, `WM_READOUT_MS`, `WM_READOUT_HZ` and
`WM_REFRESH_MS` from the environment), none of which did:

| Change | Result |
| --- | --- |
| a 1 s cue instead of 300 ms | no better: 0.89 against about 0.6 at 0.5 s, gone by 1 s |
| `facilitation_time` 1.5 s | every response higher, the cued assembly less distinct; from 1 s like no cue |
| refresh pulses (the readout, every 400 ms through the delay) | nothing held: the pulses don't reignite the cued assembly, so they don't renew its trace |
| a stronger readout (450, 600 Hz) | every response higher; the cued assembly 10–25% ahead, inconsistently |
| a longer, weaker readout (150 ms at 100 or 150 Hz) | a small lead, sometimes reversed |

Why: background firing (about 4 Hz) keeps every E→E synapse partly facilitated, so a cue only about doubles its
assembly's release probability (about 0.3 to 0.6). That nudges the assembly's response to a readout, but doesn't tip
it into a burst that the unfacilitated assembly can't make. Longer facilitation tips both. With this network and
`release`, the silent trace lasts about a second. Ways on: stronger assemblies (cap 3.5 mV, usual depletion) closer
to the tipping point; 8a, persistent holding, likely more robust here; or a facilitation model in the engine that
background firing barely touches (Tsodyks–Markram's utilization), to be agreed first.

First results for 8a (`wm-hold` with a clear pulse, `WM_CLEAR_MS=200`: 400 Hz × 2.5 mV to every inh cell for 200
ms, 1 s before each trial ends; seed 1). `../engram-working-memory/step8-persistent.boo` raises the E→E cap and speeds up STDP:

| E→E cap, `stdp_ee` potentiation / depression | Encoding | Trials |
| --- | --- | --- |
| 3 mV, 0.03 / 0.012 | A latches by 7 s; then everything runs away, every E→E weight at the cap and every exc cell at 435 Hz by 13 s | — |
| 3 mV, 0.04 / 0.024 (step 4's) or 0.03 / 0.018 | no runaway, but A latches during its own encoding and binds with B while B is encoded; A+B fire at 100–200 Hz | — |
| 2.3 / 2.5 / 2.7 mV, 0.03 / 0.018 | A latches during its encoding, idles at about 10 Hz while B is encoded, then climbs with B's pulses and binds with it (from about 30 s) | A and B fire together at 10–16 / 20–45 / 50–75 Hz in every trial, cued or not; the clear pulse doesn't switch them off |
| 2.5 mV, 0.03 / 0.021 | A stays at 3–5 Hz while B is encoded: separate | nothing latches: delay at background, readout as with no cue |
| 2.5 mV, 0.03 / 0.024 | separate | nothing latches |

The runaway in the first row comes from the ratio: 0.03 / 0.012 lowers the rate above which STDP potentiates (about
12 Hz with network.boo's 5:3), so once A latched, the rest of the network, pushed above it, potentiated too. With
the 5:3 ratio kept, the trade-off is step 5's again: weights that let A hold on its own also keep A active enough to
bind with the next assembly encoded. The window between (depression 0.018–0.021) is narrow, if there is one. Ways on:
encode with network.boo's learning and raise the E→E gain only for the trials (an engine feature: a modulator that
scales E→E transmission, without learning); encode A and B far apart, with a clear pulse after each encoding; or
`istdp` faster, to hold A down while B is encoded.

Further attempts at 8a (seed 1; the `make_inputs.py` settings `WM_GAP_MS`, `WM_HOLD` are new). A correction to the
table above: the 2.3–2.7 mV rows count rates during the encoding pulses; between pulses A idles at 11–14 Hz, near
`stdp_hard`'s 12 Hz threshold, and that is what binds it to B while B is encoded.

| Change (cap 2.5 mV, 0.03 / 0.018 unless given) | A→A, A↔B (mV) | Result |
| --- | --- | --- |
| 20 s of background between encoding A and B | — | A still idles at 10–14 Hz through the gap; A and B bind from about 55 s |
| `istdp` rate 0.06 (with or without the gap) | — | A idles at 7–8 Hz; A and B stay separate; a cue gives a burst, nothing latches |
| `istdp` 0.06, cap 3 mV | 2.82, 0.84 | partly bound; no latch |
| `istdp` 0.06, cap 3.5 mV | 3.2–3.4, 3.0 | bound; both at about 250 Hz throughout |
| `istdp` 0.12, cap 3.5 mV | 2.78, 0.49 | separate; no latch |

Latching sets in at about 3 mV, and so does binding: an assembly that holds on its own is also active enough to bind
with the next one encoded.

So, learning and holding apart (`../engram-working-memory/step8-hold.boo`): `network.boo` learns as usual (A→A 1.64, B→B 1.58, A↔B
0.28 mV: separate), and a `hold` modulator, released by a holder neuron only through the trials, turns up excitatory
input from other neurons with a receptor `excitatory_gain` (background input isn't affected). Per trial, A / B rate
(Hz) from 1 s to 6.9 s after the cue, with no readout (`WM_READOUT_HZ=1`) and the clear pulse at 5 mV:

| Gain on exc / on inh cells | After cue A | After cue B | Rest of exc | Clear pulse |
| --- | --- | --- | --- | --- |
| ×1.9 / none | 20–37 / 16–28 | 19–32 / 15–25 | 4.6–5 | no effect |
| ×2.2 / none | 34–62 / 27–49 | 36–54 / 28–43 | — | no effect |
| ×2.2 / ×3, ×2.2 / ×5, ×2.5 / ×5 | 2–9 / 2–7 | the same | 1.6–3.4 | — |
| ×1.9 / ×1.5 | 11–18 / 9–14 | 11–18 / 9–13 | 3.6–4.6 | no effect |
| ×2.5 / ×2 | 16–40 / 11–24 | 15–33 / 10–18 | 2.4–4.4 | no effect |

With the gain the assemblies sit near ignition, and a cue to either lifts both, A always ahead (it is slightly
stronger), carried over from trial to trial: a shared raised state, not a memory of the cue. More inhibition lowers
both together rather than making them compete. The readout pulse made it worse (it ignites both); persistent holding
doesn't need it. What's missing is competition between assemblies: inhibition here is unspecific (E→I fixed, random).
Ways on: learned E→I, so that each assembly recruits inhibition that falls on the other (or a pool of inh cells per
assembly); larger or denser assemblies (80 cells with p = 0.1 gives each cell about 8 partners in its assembly), so
an assembly can hold at a gain that doesn't tip the other; or 8b with an engine facilitation model.

Coincidence instead of rate (`../engram-working-memory/command-line/step8-fast.boo`): a second E→E layer whose synapses start at 0, grow with
pre–post coincidence (`stdp_hard`, 0.1 / 0.025 over 20 ms), and fade back to 0 with `decay=(time=2 s)`. Unlike
facilitation (linear in the presynaptic rate) this grows only where both cells fire, roughly as the product of the
rates, so a cued assembly should strengthen itself and not its neighbours. Learning is on through the trials
(`WM_LEARN_TRIALS=1`, readout on, no clear pulse); 125 s, seed 1:

| Fast cap (mV) | During encoding | Through the trials |
| --- | --- | --- |
| 1.5 | runs away within 2 s (everything at 60–140 Hz) | — |
| 0.4 | runs away by 12 s; rest of exc at 50–80 Hz | everything at 20–60 Hz, slowly falling; no cue effect |
| 0.3 | B's encoding tips it: rest of exc at 60–75 Hz | A, B and rest at 16–45 Hz, falling; no cue effect |
| 0.2 | A holds between its pulses (8 → 12 Hz) and climbs during B's encoding (13 → 60 Hz); rest at 5 Hz | **A and B both hold at 45–53 Hz from the second trial on**, rest at 6 Hz, whatever the cue, also in the no-cue trials |

At 0.2 mV the fast layer does what the gain couldn't: activity that holds on its own and stays in the cued
assemblies (rest of exc at background). But it holds A and B together. A is already reverberating when B is
encoded, so A↔B pairs fire together and their fast synapses grow too; through the trials A and B keep each other up,
and a cue to either changes nothing. The first trial shows a little selectivity (cue A: A 34 Hz, B 28 Hz) before
the joint state takes over. So coincidence isn't enough while A and B overlap in time: something has to make them
compete, the same gap as before. (These runs needed weight events off: with one shard and no pacing, the engine
handed events to subscribers only at the end of the run, so a run's weight changes, 2 million a second here, piled up
in memory. Fixed in the runtime: windows are now at most `max_window`, 10 ms, long. A recorded 125 s run of this
network, with all 264 million weight changes, now peaks at 340 MB, with the same spikes.)

Adding competition. The diagnosis says A and B must compete; with fixed random inhibition they can't. Learned E→I
alone (`stdp_hard` on `ei`, gated like E→E) keeps A and B apart during encoding (A stays at 8–12 Hz through B's) but
nothing holds: with `istdp`, inhibition learned from A falls back on A, not on B. So an anti-Hebbian I→E layer
(`ie_anti`, `../engram-working-memory/command-line/step8-compete.boo`): synapses that weaken when the inh and exc cells fire together (`stdp_hard`
with negative potentiation; the upper limit above the start, since the rule stops at its limit) and recover over
3 s, so an inh cell driven by A ends up inhibiting B more than A. Same protocol as above, 125 s, seed 1; per trial
A / B rate (Hz) 0.3–1 s after the cue:

| Anti layer / fast cap (mV) | During B's encoding | Through the trials |
| --- | --- | --- |
| 3 / 0.2, 0.3, 0.4 | A pushed to 1–2.5 Hz (below the rest) | **the cued assembly leads, A or B**: cue A 4.2–5 / 2.3–3.1, cue B 3.5–6.9 / 2.4–3.6; gone after 1 s; no holding; rest at 2 Hz |
| 2.5 / 0.4 | A at 3–16 Hz | the cued one leads (cue B: 9.0 / 6.7, 13.6 / 10.5) but both drift up trial by trial; bound and holding at 45–50 Hz from the 7th trial, rest climbing to 21 Hz |
| 2 / 0.3 | A at 3–9 Hz | cued leads by 1.5–2 Hz; no holding |
| 2 / 0.4 | A climbs to 79 Hz with B | everything at 20–45 Hz from the first trial |
| 1.5 / 0.2, 0.25 | A at 4–11 Hz | cued leads by 1–2.5 Hz; no holding |
| 1.5 / 0.3 | A climbs to 31 Hz with B | both climb over three trials, then hold at about 50 Hz, rest to 15 Hz |
| E→I learning only (fast 0.2) | A at 8–12 Hz | A 8–10, B 6–8 whatever the cue; no holding |

For the first time the cued assembly wins whichever it is (before, A always led). But there is a cliff, not a sweet
spot: enough inhibition to keep A and B apart is enough to stop anything holding, and less lets them bind. The
2.5 / 0.4 run shows why: the fast layer learns through the trials too, and every time A and B fire together, even at
5–10 Hz, their fast synapses grow; trial by trial the two drift up together until they latch as one. Next: let the
fast layer learn only just after a cue, so A↔B links never grow during the delay and the anti layer only has to hold
the uncued assembly down. That needs the engine to gate one learning rule apart from the others (now only `istdp`
can ignore the gate).

Gating the fast layer to the cues (`../engram-working-memory/step8-gated.boo`). Receptors can now name the learning rules they gate
(`rules=…`), so the fast layer gets its own gate: a "freezer" neuron fires except for 1 s from each cue's start
(`WM_FREEZE_OPEN_MS=1000`), and its receptor names only `stdp_fast`. The `consolidate` receptor names only `stdp_ee`,
so the slow layer learns during encoding as in step 5 (the gate fires through the trials again), and the anti layer
is ungated. Weights recorded through the first trial: during the 300 ms cue, A→A fast synapses go from 0 to 0.84 mV
on average, A→B to 0.08, A→rest to 0.04. The trace is specific; and now A and B can't bind during the delay.

Through the trials nothing holds (both at 3–6 Hz after the cue, the rest at 3 Hz), and the cued assembly leads only
for 1–3 s; with the anti layer at 2.5–3 mV, fast caps 0.4 and 0.6 do the same. But a readout pulse finds the trace:
spikes per cell of A / B in the 30 ms readout pulse, fast cap 1 mV, anti layer 1.5 mV:

| Fast decay | Cue A, 0.5 / 1 / 2 / 4 s | Cue B, 0.5 / 1 / 2 / 4 s | No cue |
| --- | --- | --- | --- |
| 2 s | 1.61/0.97, 1.77/1.52, 1.24/0.90, 1.31/0.91 | 1.31/2.14, 1.23/1.69, 1.09/1.76, **1.27/0.93** | 1.14/1.11, 1.02/1.14 |
| **4 s** | 1.93/1.00, 1.56/1.39, 1.59/0.97, 1.07/0.85 | 1.05/1.88, 1.09/1.98, 1.15/1.51, 1.01/1.23 | 0.89/0.86, 1.16/1.04 |
| 8 s | 2.00/0.97, 2.19/1.59, 2.29/1.69, 1.60/1.34 | 1.39/2.16, 1.71/2.58, 1.62/2.60, 1.16/1.54 | 1.29/1.38, 0.85/1.18 |
| 4 s, cap 1.5 mV | 2.25/1.09, 1.90/1.23, 1.66/0.97, 1.36/0.96 | 0.95/2.04, 1.19/1.86, 1.00/1.68, 1.32/1.36 | 0.84/0.93, 1.05/1.12 |

**The cued assembly answers the readout more, A or B, at every delay** (with the 4 s decay, 1.8–1.9× at 0.5 s,
1.2–1.3× at 4 s; equal with no cue). Activity-silent working memory: the item is held in fast Hebbian synapses,
not in firing, and read out by an unspecific probe. Unlike 8b's facilitation (which a cue only doubles, and which
lasts about a second), the trace is specific to the cued assembly's own synapses and lasts as long as the fast
decay allows. With an 8 s decay the trace carries over into the next 8 s slot (the uncued assembly and the no-cue
trials answer more too) and the cued assembly fires at 7–11 Hz through the delay: a step toward holding by firing.

**Seeds.** With `step8-gated.boo` (4 s decay), readout A / B for cue A, then cue B:

| Seed | 0.5 s | 1 s | 2 s | 4 s | No cue |
| --- | --- | --- | --- | --- | --- |
| 1 | 1.93/1.00, 1.05/1.88 | 1.56/1.39, 1.09/1.98 | 1.59/0.97, 1.15/1.51 | 1.07/0.85, 1.01/1.23 | 0.89/0.86, 1.16/1.04 |
| 2 | 1.90/1.15, 0.94/1.71 | 1.60/1.27, 0.84/1.60 | 1.48/1.24, 0.94/1.48 | **0.88/1.04**, 0.60/1.19 | 0.97/1.14, 0.91/0.95 |
| 3 | 1.90/1.43, 1.21/2.08 | 2.10/0.96, 1.49/2.33 | 1.49/1.12, 1.23/2.20 | 1.20/1.10, 1.50/1.74 | 1.21/1.26, 0.97/0.99 |

The cued assembly answers more in all 18 trials up to 2 s, and in 5 of 6 at 4 s.

**Distractor** (`wm-distractor`, `step8-gated.boo`): a cue, the other assembly 1 s later, the readout 1 s after the
distractor ends (2 s after the first cue ends). Readout A / B:

| Seed | A then B | B then A | A alone | B alone | No cue |
| --- | --- | --- | --- | --- | --- |
| 1 | 2.21/2.16, 1.76/2.11 | 2.99/3.70, 2.56/2.71 | 2.58/2.09, 1.59/1.27 | 1.52/2.17, 0.93/1.24 | 0.89/1.00, 0.86/1.15 |
| 2 | 1.56/2.17, 1.65/2.25 | 1.65/2.00, 1.60/1.81 | 1.82/1.66, **0.86/1.11** | 0.81/1.54, 0.61/1.18 | 0.76/1.12, 0.95/0.74 |
| 3 | 2.20/2.26, 2.21/2.41 | **4.41/4.25**, 2.55/3.08 | 2.21/1.95, 1.75/1.25 | 1.76/2.35, 1.26/1.48 | 0.61/1.18, 0.80/0.66 |

**Both are held**: after two cues both assemblies answer about twice as much as with no cue, whichever came first.
The distractor doesn't replace the first item: competition (the anti layer) acts on firing, and the items are held
in fast synapses, which only grow, so each cue adds its own trace. B tends to answer a little more than A whatever
the order (it is slightly more excitable in these networks), so there's no clear primacy or recency: the network
holds a set, not a sequence. In seed 3's first B-then-A trial the two traces together ignited both assemblies,
which held at about 50 Hz through the delay (bold).

**Holding by firing.** With a 16 s decay, `WM_FREEZE_OPEN_MS=1000` and the clear pulse (`WM_CLEAR_MS=200`), seed 1:
the first two trials are selective and partly sustained (after cue A, A at 9.5 → 7.1 Hz through the delay and B at
6.4 → 4.8; after cue B, B at 12.7 → 8.8 and A at 8.9 → 7.3; readout 2.49/1.71 and 1.55/2.04). From the third
trial on, traces left from earlier trials (16 s decay, 8 s slots) add up: A and B ignite together and the whole
network climbs to 50–60 Hz; the clear pulse stops the firing but not the synapses, so it reignites, and it settles
only in the last no-cue trials as the traces fade. Holding by firing needs a trace that's kept up by the firing and
erased with it: the fast layer learning while its assembly fires (not only at the cue) with a short decay, so that
the clear pulse ends both. That reopens binding during the delay, which the anti layer would have to prevent.

**A trace kept up by firing: no.** `wm-hold` regenerated with `WM_FREEZE_ENCODING=1` (the freezer fires only until
the trials, so the fast layer learns all through them) and `WM_CLEAR_MS=200`, on `step8-gated.boo` with the fast
layer's cap and decay changed; seed 1. Readout A / B after cue A and cue B (0.5 s delay), and the no-cue trials:

| Fast cap, decay | Cue A, 0.5 s | Cue B, 0.5 s | No cue | Cued assembly through the delay |
| --- | --- | --- | --- | --- |
| 1.0 mV, 0.5 s | 1.07/1.05 | 1.23/1.51 | 0.93/1.07, 1.00/1.09 | 4–6 Hz |
| 1.0 mV, 1 s | 1.65/0.95 | 1.44/1.73 | 1.14/1.05, 1.07/1.24 | 4–6 Hz |
| 1.5 mV, 0.5 s | 1.34/1.01 | 1.05/1.48 | 0.96/1.07, 0.93/0.95 | 4–6 Hz |
| 1.5 mV, 1 s | 1.74/1.05 | 0.90/1.68 | 1.48/1.45, 1.02/1.23 | 4–7 Hz |

(Background is about 3 Hz.) Nothing holds by firing, and nothing runs away either: after the cue the assembly falls
to a few Hz, too slow for `stdp_fast` to keep its synapses up (they grow only when pre and post fire within 20 ms
of each other, often), so the trace decays as before and only faster. Learning all the time also learns from
every readout pulse, which drives every exc cell, so the no-cue readouts rise to about 1.0–1.5 spikes per cell
(less with the 1 s window) and the readout is less selective at every delay. The 1 s window from the cue is
better on both counts. A trace kept up by firing would need firing that is fast and selective by itself, which is
the problem the trace was meant to solve; the network holds items silently, in synapses, and that's where step 8
stops.

**Capacity** (`wm-capacity`, `step8-gated.boo`): three assemblies, cues 1 s apart, the readout 1 s after the last
cue ends. Readout A / B / C (spikes per cell; no cue is about 0.5–1.0):

| Window, seed | A B C | C B A | B C A | A alone | B alone | C alone |
| --- | --- | --- | --- | --- | --- | --- |
| 1 s, 1 | 2.48/1.96/2.08 | **5.62/5.58/5.54** | **5.47/5.50/5.56** | 2.31/2.15/2.30 | 0.84/0.95/0.89 | 0.66/0.82/1.04 |
| 1 s, 2 | 1.96/2.38/2.66 | **6.35/6.44/6.25** | **5.46/5.62/5.69** | 1.71/1.61/1.70 | 0.59/1.21/1.04 | 0.54/0.69/1.00 |
| 1 s, 3 | **4.71/4.91/4.62** | **5.55/5.45/5.56** | **6.60/6.54/6.59** | 2.35/1.89/2.06 | 0.61/0.91/0.71 | 0.79/0.61/0.76 |
| 500 ms, 1 | 1.82/1.54/1.23 | 2.27/2.27/2.05 | 2.67/2.29/2.01 | 2.17/1.55/1.70 | 1.35/1.43/1.25 | 1.00/1.12/1.35 |
| 500 ms, 2 | 1.59/1.96/2.14 | 1.74/2.19/1.98 | 1.61/1.70/1.86 | 1.30/0.91/0.91 | 0.71/1.35/1.25 | 0.89/1.41/1.82 |
| 500 ms, 3 | 2.09/2.06/2.50 | 2.64/2.69/2.92 | **4.03/3.98/3.69** | 2.19/1.66/1.43 | 0.82/1.27/1.09 | 1.40/1.31/1.76 |

(Bold: the assemblies ignite together and fire through the delay, at 36–60 Hz.) With the 1 s window, three cues
1 s apart make 3 s of learning without a break: what A is still doing when B is cued binds A to B, and so on. The
cross-links add up from trial to trial and by the second three-cue trial (the first in seed 3) all three ignite
together and the whole network climbs to 50–60 Hz. With a 500 ms window (`WM_FREEZE_OPEN_MS=500`) the windows don't
touch: **three items are held** in 8 of 9 three-cue trials, each at about 2–3× the no-cue level, with no clear
order effect (no primacy, no recency). Seed 3's last one ignites A, B and C together at about 36 Hz, though the rest
of the network stays at background. Alone, the cued assembly answers most in 9 of 9 trials, but by little, because
the trace has had 3 s to fade (wm-hold shows the same at 2–4 s; wiping the layers between trials, below, doesn't
change it). So the limit here isn't how many traces fit (they add) but how cleanly they stay apart: overlapping
learning windows bind items, and binding is what fails.

**Forgetting** (`../engram-working-memory/step8-forget.boo`). A new receptor effect in the engine, `decay_gain`: a decaying
synapse relaxes toward its starting weight `1 + decay_gain·c` times faster while the modulator is present (with
`rules`, only synapses with those rules; exact, from the integral of the releases). The network adds a "forgetter"
neuron that releases `forget`, and an exc receptor `(modulator=forget, decay_gain=50, rules=[stdp_fast, anti])`:
200 ms of forgetter firing at 100 Hz (`WM_FORGET_MS=200`, 1 s before each trial ends) decays the fast and anti
layers as if 30 s had passed, so each trial starts clean.

- *Capacity, 1 s windows, 4 s decay, with forgetting*, readout A / B / C:

  | Seed | A B C | C B A | B C A | A alone | B alone | C alone |
  | --- | --- | --- | --- | --- | --- | --- |
  | 1 | 2.29/2.58/2.30 | 2.39/2.02/1.89 | 2.10/2.16/2.38 | 1.19/0.90/1.05 | 0.65/1.30/0.96 | 1.12/1.18/1.50 |
  | 2 | 2.26/2.64/2.61 | 2.05/2.06/1.65 | 1.62/1.38/1.69 | 0.99/0.61/0.90 | 0.78/1.59/1.04 | 0.62/0.90/1.31 |
  | 3 | **5.20/5.06/5.09** | 1.73/2.12/1.35 | 2.49/2.42/2.49 | 0.97/0.74/0.81 | 0.88/1.26/0.74 | 0.93/0.78/1.18 |

  Without forgetting these ran away from the second three-cue trial on every seed; with it, three items are held
  in 8 of 9 trials. Seed 3's first one still binds within the trial (the 3 s of learning), but the wipe stops it
  from spreading to the next. (With 500 ms windows the items are held too, but more weakly, about 1.3–2×.)
- *Hold, 1 s window, 4 s decay* (seed 1): at 4 s the cued assembly answers 1.56/0.91 and 0.78/1.24, against
  1.07/0.85 and 1.01/1.23 without forgetting: the anti layer is reset too, so a cued assembly isn't still held down
  from the trial before.
- *Hold, 16 s decay, with the clear pulse* (`WM_CLEAR_MS=200`; the network file as it is now). Without forgetting
  this ran away from the third trial; with it, readout A / B for cue A, then cue B:

  | Seed | 0.5 s | 1 s | 2 s | 4 s | No cue |
  | --- | --- | --- | --- | --- | --- |
  | 1 | 2.66/1.30, 0.93/1.68 | 1.85/1.09, 1.32/2.29 | 2.05/1.29, 1.82/2.41 | 1.99/1.31, 0.71/1.31 | 0.93/1.04, 1.51/1.61 |
  | 2 | 2.00/0.96, 0.96/1.62 | 1.85/1.29, 0.72/1.88 | 1.55/0.74, 1.21/2.08 | 1.71/0.95, 0.70/1.39 | 1.05/1.32, 0.90/0.81 |
  | 3 | 2.52/1.21, 1.48/1.86 | 1.90/1.01, 1.12/1.76 | 2.45/1.88, 1.38/2.76 | 2.16/1.30, 1.45/2.66 | 1.11/1.14, 0.80/1.16 |

  The cued assembly answers most in 24 of 24 trials, still 1.5–2× the other at 4 s (with a 4 s decay and no
  forgetting, about 1.2–1.3×). Through the delay it fires a little faster than the rest (5–10 Hz against 3), but
  doesn't hold by firing.

**What step 8 found.** This network holds working memory silently, in synapses, not by firing. What works is a
fast Hebbian E→E layer that learns only for a moment after each cue (a `freeze` modulator, gated per rule with
`rules`), an anti-Hebbian I→E layer for competition between items, and a `forget` signal that wipes both between
trials (`decay_gain`). It holds two items through a distractor and three cued 1 s apart, for at least 4 s, with
no order effect. It fails by binding: learning windows that overlap link the items, and linked items ignite
together. Neither receptor effect existed in the engine before this step.

**Input files.** `wm-hold`, `wm-distractor` and `wm-capacity` exist. Each encodes disjoint assemblies (A is
exc-0 to exc-79, B exc-80 to exc-159, and C exc-160 to exc-239 when there is one), idles, then:

| Input file | After encoding | Status |
| --- | --- | --- |
| `wm-hold` | trials of 8 s: a 300 ms drive to all of A or B (the cue), then a readout pulse to every exc cell 0.5, 1, 2 or 4 s later. The last two trials have no cue: what a pulse ignites on its own | **exists** |
| `wm-distractor` | trials of 8 s: a cue (300 ms), the other assembly as a distractor 1 s later, the readout at 2.3 s (1 s after the distractor); A then B, B then A, A alone, B alone, twice each, then two with no cue. Replaced, or both held? Trials in `../engram-working-memory/code/wm-distractor.json` (set `WM_JSON` to it for `wm_stats.py`) | **exists** |
| `wm-capacity` | trials of 8 s: three cues (300 ms) 1 s apart, the readout at 3.3 s (1 s after the last cue ends); A B C, C B A, B C A, then A, B and C alone, then two with no cue. Which come back, and in what order? Trials in `../engram-working-memory/code/wm-capacity.json` | **exists** |

(A separate `wm-control` isn't needed: `wm-hold`'s no-cue trials are the control.) From this folder,
`NET=../engram-working-memory/step8-forget.boo code/run.sh ../engram-working-memory/wm-hold.inputs.toml DIR` runs one
network and prints `code/wm_stats.py`'s table.

`engram-working-memory`'s files drive every control neuron, so its five networks share them; the results hold
([the comparison](../../engram-working-memory/docs/notes.md#one-set-of-inputs-for-all-five)). The results in this step
were measured with each network's own settings of `make_inputs.py` (`OUT=DIR ONLY=wm` writes them elsewhere):

| Network | Settings |
| --- | --- |
| `step8-silent` | none |
| `step8-persistent` | `WM_CLEAR_MS=200` for the clear pulse |
| `step8-hold` | `WM_CLEAR_MS=200 WM_HOLD=1` |
| `command-line/step8-fast`, `command-line/step8-compete` | `WM_LEARN_TRIALS=1` |
| `step8-gated` | `WM_FREEZE_OPEN_MS=1000` (500 for `wm-capacity`); `WM_FREEZE_ENCODING=1` instead freezes the fast layer only during encoding |
| `step8-forget` | `WM_FREEZE_OPEN_MS=1000 WM_FORGET_MS=200 WM_CLEAR_MS=200` |

**Measures.** Each assembly's rate through the delay (persistent: high; silent: background); its response to the
readout pulse against the delay (the trace's decay, compared with `facilitation_time`); with a distractor, which
assembly answers; with several cued, how many answer; how often an uncued assembly ignites (from the control).

**From the app.** A working-memory layout: a rate line per assembly (A, B, C, others), the input bands for cues,
distractors and readouts, and the raster ordered by assembly. Nice to have, not needed: a chart of the mean
facilitation of an assembly's E→E synapses, to see the silent trace directly; for now the readout pulse measures it.

## Step 9: sequences

*Started.* A chain of assemblies that recalls in order: a cue to A sets B going, then C. Learned the simplest way:
A, B and C (as in `wm-capacity`) are shown one after another, again and again, with learning on, so that A's spikes
come just before B's and STDP strengthens A→B and weakens B→A.

**The protocol** (`seq-learn`): encode A, B and C (60 s); test: a 100 ms cue to all of A, B or C in turn, every
3 s, 5 each (45 s); train: the sequence shown 100 times, every 500 ms, each element 30 ms, back to back (50 s); test
again. `code/seq_stats.py` gives each assembly's rate during the cue and in bins after it, per block and cue, and
its timing within the cue (10 ms bins and the centre of its rise). `SEQ_STEP_MS`, `SEQ_REPS`, `SEQ_EVERY_MS`,
`SEQ_GAP_MS` (a gap between elements) and `SEQ_SPLIT=1` (for `step9-split.boo`) give the variants.

**First try: 200 ms elements** (`SEQ_STEP_MS=200 SEQ_REPS=20 SEQ_EVERY_MS=1500`; seed 1 unless noted). Rates
(Hz) during a cue, after training (before in brackets):

| Network | Cue A: B, C | Cue B: A, C | Cue C: A, B |
| --- | --- | --- | --- |
| `network.boo` (the slow layer learns in training) | 10.0 (4.9), 7.1 (4.7) | 3.1 (5.6), 11.7 (5.7) | 4.3 (5.4), 3.4 (4.1) |
| the same, 60 presentations | 35.4 (4.9), 40.6 (4.7) | 4.4 (5.6), 37.3 (5.7) | 6.8 (5.4), 7.5 (4.1) |
| the same, 60 presentations, seed 2 | 58.8 (6.0), 65.6 (5.4) | **35.1** (8.7), 59.5 (6.5) | **35.6** (11.8), **41.7** (5.4) |
| plus a sequence layer, balanced STDP, cap 0.5 | the whole network at 25–45 Hz from the start of training | | |
| `step9-seq.boo` (sequence layer, depression 1.5× potentiation) | 18.0 (8.2), 13.1 (5.8) | 7.8 (7.9), 18.1 (6.1) | 7.4 (8.2), 6.6 (6.9) |
| the same, seeds 2 and 3 | 11.7 (7.0), 9.9 (5.4); 25.4 (8.7), 21.7 (8.4) | 3.5 (5.3), 20.5 (5.6); 8.6 (9.2), 25.8 (8.8) | 4.8 (5.8), 5.7 (7.0); 10.4 (8.4), **15.5** (9.6) |
| `step9-split.boo` (only the sequence layer learns in training), 60 presentations, seeds 1–3 | 6.4, 4.5; 5.7, 4.8; 7.3, 5.9 | about as before | about as before |
| the same with balanced STDP | 8.5 (6.8), 8.0 (6.5) | 6.0 (7.2), 7.8 (5.6) | 8.1 (7.6), 6.8 (6.1) |
| the same with potentiation 2× depression | 14.9 (7.7), 11.9 (6.9) | **16.3** (9.8), 14.5 (7.3) | **16.8** (8.7), **15.6** (7.2) |

(Bold: backward.) The order is learned, a little: B and C during a cue to A, C during a cue to B, and the backward
ones even weaken. But it's fragile. More training merges the assemblies (once A drives B, the two fire together in
training and the slow layer binds them both ways; seed 2 binds every pair). A separate layer learns nothing, or
nothing in particular, or binds both ways, depending only on the balance of its STDP rule; with the slow layer
frozen in training (split gating, through receptor `rules`) the depression-heavy rule learns nothing at all, so the
order in `step9-seq` came mostly from the slow layer. A sequence layer with a 50 ms synaptic delay, trained with a
50 ms gap between elements (so that A's last spikes arrive at B as B starts), learns no more.

The reason: each 200 ms element gives only about 20 ms of ordered spike pairs at its boundary (A's last spikes, B's
first), and 600 ms of unordered pairs within and between the driven assemblies, about 30 times as many. The rule
would have to cancel those almost exactly, and in a recurrent network with correlated firing it can't.

**Compressed sequences** (the protocol as it is now: 30 ms elements, 100 presentations every 500 ms). Most pairs now
cross from one element to the next in order, as in theta sequences and replay:

| Network, seed | Cue A: B, C | Cue B: A, C | Cue C: A, B | Rest, idle |
| --- | --- | --- | --- | --- |
| `network.boo`, 1 | 7.2 (4.9), 10.2 (4.7) | 1.6 (5.6), 19.9 (5.7) | 2.5 (5.4), 2.6 (4.1) | 4.9 (4.5) |
| `network.boo`, 2 | 7.4 (6.0), 14.9 (5.4) | 6.1 (8.7), 24.8 (6.5) | 6.8 (11.8), 2.7 (5.4) | 5.2 (4.6) |
| `network.boo`, 3 | 10.2 (5.9), 14.9 (7.4) | 2.2 (5.4), 25.7 (6.0) | 3.0 (7.7), 2.5 (6.3) | 5.1 (4.5) |
| `step9-seq.boo`, 1 | 12.1 (8.2), 18.4 (5.8) | 5.5 (7.9), 28.3 (6.1) | 4.4 (8.2), 2.8 (6.9) | 5.3 (4.9) |
| `step9-seq.boo`, 2 | 10.9 (7.0), 16.5 (5.4) | 2.1 (5.3), 29.2 (5.6) | 2.6 (5.8), 3.3 (7.0) | 5.1 (4.8) |
| `step9-seq.boo`, 3 | 13.8 (8.7), 21.9 (8.4) | 4.4 (9.2), 31.2 (8.8) | 4.2 (8.4), 5.5 (9.6) | 5.1 (4.7) |
| `step9-split.boo`, 1 | 9.3 (6.1), 8.4 (5.6) | 5.8 (7.4), 9.1 (5.7) | 5.7 (6.9), 5.3 (6.2) | |
| `step9-split.boo`, balanced STDP, 1 | 8.8 (6.8), 10.9 (6.5) | 5.8 (7.2), 10.2 (5.6) | 6.5 (7.6), 5.4 (6.1) | 5.6 (4.7) |

- **The order is learned, every time.** In 6 of 6 runs a cue drives the assemblies after it and not the ones
  before; the ones before are pushed *below* their old rate (to 2–6 Hz), so the chain is one-way. The idle rates
  barely change (the rest of the network 4.9–5.3 Hz, from 4.5–4.9) and nothing merges, even with 100
  presentations. Even the separate layers, which learned nothing in order with 200 ms elements, now do.
- **`step9-seq.boo` is a little stronger than `network.boo`**: C at 28–31 Hz during a cue to B, against 20–26.
- **A drives C more than B**, in every run. Not followed up: C may get input from both A and B, or B, which has
  C after it, may be held down by `istdp` after training.
- **Nothing replays in order.** Within the cue, B and C rise in the first 10 ms and stay up with A (the centres of
  their rises are within 5–10 ms of A's), and all three fall back to background within 50 ms of the cue's end.
  The chain is an association, A → {B, C}, not a sequence in time: a forward link adds input to the next assembly
  but can't ignite it on its own, so nothing goes on after the drive (the "recall is weak" issue).

**Replay, first try: pulses and adaptation** (`seq-replay`, `../engram-sequences-compressed/step9-replay.boo`). Since nothing here
keeps firing by itself (step 8), the idea was to step through the chain with a rhythm instead, like theta cycles:
after the cue, 6 weak pulses to every exc cell (200 Hz × 2.5 mV for 20 ms), 100 ms apart, each igniting whichever
assembly is most primed. Adaptation would hold back the assembly that just fired, while the sequence links prime
the next: A on the cue, B on pulse 1, C on pulse 2. The engine has no adaptation current, but homeostatic intrinsic
plasticity can stand in for one: `homeostasis=(target_rate=5 Hz, strength=0.5, window=20 ms, min_shift=-5 mV,
max_shift=0 mV)` with `intrinsic_plasticity=(decay_time=150 ms)` lowers a cell's excitability by about 0.5 mV per
spike in a burst, recovering over 150 ms, and leaves idle firing alone. `seq-replay` has the same encoding and
training as `seq-learn`; its tests are a cue then the pulses, with pulse-only tests (no cue) as the control, and
`seq_stats.py` reports each assembly's answer to each pulse. Seed 1.

Spikes per cell per pulse (pulses 1–6 differ little, so the range is given):

| Network | Before training, no cue: A, B, C | After, cue A: A, B, C | After, no cue: A, B, C | Rest |
| --- | --- | --- | --- | --- |
| `step9-seq.boo` (no adaptation) | 0.82–0.89, 0.69–0.86, 0.69–0.80 | 0.48–0.62, 0.53–0.72, **0.94–1.11** | 0.48–0.59, 0.54–0.71, **0.94–1.07** | 0.45–0.51 |
| `step9-replay.boo` (adaptation 0.5) | 0.57–0.70, 0.56–0.64, 0.52–0.65 | 0.38–0.50, 0.44–0.59, **0.68–0.90** | 0.37–0.43, 0.38–0.60, **0.71–0.83** | 0.46–0.52 |
| adaptation 1.0 | | 0.34–0.42, 0.42–0.54, **0.58–0.73** | 0.34–0.44, 0.44–0.52, **0.66–0.72** | 0.46–0.50 |
| adaptation 0.5, pulses at 150 Hz | | 0.32–0.37, 0.39–0.49, **0.66–0.74** | 0.36–0.41, 0.39–0.46, **0.61–0.72** | 0.41–0.45 |

**It doesn't replay.** After training, C, the end of the chain, answers every pulse most, whatever the cue, and
just as much with no cue; A and B fall to about the background. Two things are missing:

- **No trace of the cue.** Already at the first pulse, 100 ms after the cue ends, a cued run looks like a no-cue
  one (with no adaptation, A 0.57 against 0.59 and C 1.11 against 1.00). These networks have nothing that outlasts
  the cue's burst by more than about 50 ms (step 8's fast layer isn't in them).
- **A pulse to every cell runs the whole chain.** Within one 20 ms pulse, whatever A and B fire drives C through
  the learned links, so C wins every pulse: the chain's end is a sink. Adaptation only lowers everything; it
  can't tell the elements apart without a trace of which one came last.

**Replay, second try: a clocked chain** (`../engram-sequences/step9-clock.boo`). Marking the cued element with step 8's fast
layer would make the pulses reignite it, which isn't what's wanted, and wouldn't stop the chain running to its end
within one pulse. Instead the handover is timed by a delay: the sequence layer gets a 100 ms synaptic delay, the
same as the pulse period, so A's spikes on the cue reach B at pulse 1, B's spikes on pulse 1 reach C at pulse 2, and
nothing can run ahead within a pulse. The training matches it: 30 ms elements 130 ms apart (`SEQ_GAP_MS=100`), so
A's delayed spikes arrive at B just before B fires, every pairing in order; and the slow layer, whose STDP windows
are 20–40 ms, can't link elements that far apart, so it builds none of the A→C and B→C links that made C the
sink. Tests: a 30 ms cue, the first pulse 100 ms from its start (`SEQ_CUE_MS=30 SEQ_PULSE_OFFSET_MS=100`).
Adaptation as in `step9-replay.boo`. Seed 1; spikes per cell at pulses 1 and 2 after training, against the no-cue
tests at the same pulse in brackets:

| Sequence layer cap, pulses | Cue A, pulse 1: B | Cue A, pulse 2: C | Cue B, pulse 1: C | Pulse 1, others (cue A: A, C) |
| --- | --- | --- | --- | --- |
| 0.6 mV, 200 Hz | 0.72 (0.58) | 0.92 (0.84) | 1.07 (0.85) | 0.34, 0.81 |
| 0.6 mV, 200 Hz, no adaptation | 0.97 (0.79) | 1.06 (1.20) | 1.17 (1.01) | 0.53, 0.96 |
| 1.0 mV, 200 Hz | 1.02 (0.65) | 0.91 (0.97) | 1.16 (0.89) | 0.34, 0.82 |
| 1.0 mV, 150 Hz | 0.90 (0.53) | 0.82 (0.79) | 1.07 (0.75) | 0.33, 0.74 |
| 1.0 mV, 120 Hz | 0.88 (0.51) | 0.76 (0.70) | 1.02 (0.68) | 0.29, 0.62 |
| 1.0 mV, 100 Hz | 0.76 (0.49) | 0.66 (0.67) | 0.96 (0.64) | 0.29, 0.50 |
| 1.5 mV, 120 Hz | 0.96 (0.45) | 0.81 (0.63) | 0.95 (0.67) | 0.33, 0.63 |
| 1.5 mV, 120 Hz, seed 2 | 0.89 (0.50) | 0.78 (0.75) | 1.06 (0.65) | 0.23, 0.63 |
| 1.5 mV, 120 Hz, seed 3 | 0.96 (0.55) | 0.81 (0.69) | 1.12 (0.69) | 0.31, 0.61 |
| 1.5 mV, 100 Hz | 0.85 (0.52) | 0.69 (0.64) | 0.98 (0.62) | 0.29, 0.62 |

(Before training, a cue changes nothing at pulse 1: with cap 1.0, B 0.58 after a cue to A against 0.55 with none.)

- **One step works.** After a cue, the next element answers pulse 1, the one its delayed input arrives at, 1.2–2.1
  times as much as with no cue; with weak pulses (100–120 Hz) it's the assembly that answers most. It's learned,
  it's timed (pulse 1, not 2) and it's one-way (a cue to C changes nothing).
- **The second step is faint.** C at pulse 2 after a cue to A is up by at most 0.18 spikes per cell (cap 1.5, 120 Hz;
  0.03 and 0.12 on seeds 2 and 3), and not at all in most settings. The first step holds on all three seeds. B's extra answer at pulse 1, about 0.3–0.5 spikes per cell, is a fraction of what
  the 30 ms cue gives A (about 1.7), so it passes on only a fraction of the drive. A chain that keeps going needs each
  element to fire as hard as the cue made the first one: the pulse plus the delayed input would have to ignite the
  whole assembly, which is completion, the "recall is weak" issue once more.
- **C still answers more than A and B with no cue** (0.6–0.7 against 0.3–0.5), now through the delayed links:
  each pulse makes A and B fire a little, and that reaches C at the next pulse. Weaker pulses shrink it.
- **Adaptation helps** (the cued A stays at 0.3 on pulse 1, against 0.5 without), and makes the next element stand
  out more.

**Next.** The handover works; what's missing is amplification, so that a primed element fires as a whole and
passes the same drive on. The options, ranked by biological plausibility, are in the write-up's
[Next steps](#next-steps): denser assemblies first. The 100 ms delay itself should give way to a realistic timing
mechanism. A partial cue (half of A) would show how much completion there is now.

## Steps 8 and 9: write-up

Steps 8 and 9 asked two questions of the same network, the step 5 network with three separate assemblies A, B and
C (exc-0 to exc-79, exc-80 to exc-159, exc-160 to exc-239):

- **Working memory (step 8):** can it hold an item for seconds after one cue, with no new long-term learning?
- **Sequences (step 9):** can it learn the order A → B → C and replay it?

This section gathers the results in figures, says what worked and what didn't and why, and ends with next steps. The
detail, and every variant tried, is in the two step sections above. All figures are from seeds 1–3 unless they say
otherwise, and are drawn by `code/step89_figures.py` (commands at the end of this section).

### Results

**Working memory is held in synapses, not in firing.** The best network, `../engram-working-memory/step8-forget.boo`, has three
parts:

- **A fast E→E layer.** Its synapses start at 0 and grow with pre–post coincidence. It learns only for 1 s after each
  cue (a `freeze` modulator, gated per rule with receptor `rules`) and decays over 16 s.
- **An anti-Hebbian I→E layer.** It makes the assemblies compete.
- **A `forget` signal.** It wipes both layers between trials (receptor `decay_gain`).

After a 300 ms cue the cued assembly goes back to near background, but a weak readout pulse to every exc cell finds
the trace. The cued assembly answers more than the other in 24 of 24 trials, still 1.5–2× as much 4 s after the cue
(figure 1).

![Step 8: readout response of the cued and the other assembly against delay](img/wm-forget.png)

*Figure 1. `step8-forget.boo` on `wm-hold` (with the forgetter and the clear pulse). Each trial cues A or B for
300 ms; a 30 ms readout pulse to every exc cell follows 0.5–4 s after the cue ends. Large dots: the mean over seeds
1–3 and both cued assemblies; small dots: each seed. The grey band is the range of the two no-cue trials.*

The same network holds two items through a distractor (both answer about twice the no-cue level, whichever came
first). It holds three items cued 1 s apart in 8 of 9 trials, with no primacy or recency (step 8's capacity tables).

**The order of a sequence is learned, if the sequence is compressed.** Training shows A, B and C for 30 ms each, back
to back, 100 times. Afterwards a cue drives the assemblies after it and pushes the ones before it *below* their old
rate (figure 2), on every seed:

- cue A: B 11–14 Hz, C 17–22 Hz;
- cue B: C 28–31 Hz;
- backward (cue C, or A during a cue to B): 2–6 Hz.

Before training all of these were 5–9 Hz. Nothing merges, and the rest of the network stays at 4–5 Hz.

![Step 9: rates during the cue, before and after training](img/seq-learn.png)

*Figure 2. `step9-seq.boo` on `seq-learn` (compressed). Each panel is one cued assembly; the bars are the other two
assemblies' rates during the 100 ms cue, before (hatched) and after (filled) training, averaged over 5 cues and
seeds 1–3 (dots: seeds).*

But the learned link is an association, not a sequence in time. B and C rise within 10 ms of A and fall with it
(figure 3). A forward link adds input to the next assembly but can't ignite it on its own, so nothing carries on
after the drive ends.

![Step 9: timing within the cue](img/seq-timing.png)

*Figure 3. The same runs, after training, cue A: each assembly's rate in 5 ms bins from the cue's start (grey: the
cue).*

**Replay by a rhythm, first try: the end of the chain wins.** `../engram-sequences-compressed/step9-replay.boo` adds adaptation and follows
each cue with 6 weak pulses to every exc cell, 100 ms apart, like theta cycles. Each pulse was meant to ignite the
next element. Instead C answers every pulse most, just as much with no cue as after a cue to A (figure 4).

![Step 9: answers to the pulses, first replay design](img/seq-replay-sink.png)

*Figure 4. `step9-replay.boo` on `seq-replay` (200 Hz pulses), after training, seed 1: each assembly's answer to
each pulse (spikes per cell from the pulse's start to 30 ms after its end), after a cue to A (left) and with no
cue (right).*

**Replay, second try: a clocked chain hands over one step.** `../engram-sequences/step9-clock.boo` gives the sequence layer a
100 ms synaptic delay, equal to the pulse period, and spaces the training elements 130 ms apart to match (figure 5).
A's spikes from the cue then arrive at B at pulse 1; B's spikes at pulse 1 arrive at C at pulse 2. Nothing can run
ahead within a pulse.

![Step 9: the clocked chain, training and replay](img/seq-clock-schematic.png)

*Figure 5. The clocked chain. Top: in training, each element's delayed spikes reach the next element just before it
fires, so every pairing is in order. Bottom: in replay, the delay hands each element's spikes to the next pulse. The
labels give the measured outcome (figures 6 and 7).*

After a cue to A, B answers pulse 1 far more than with no cue, on time and on every seed (figure 6). But C at
pulse 2 barely differs from the no-cue run.

![Step 9: the clocked chain, rates after a cue to A against no cue](img/seq-clock.png)

*Figure 6. `step9-clock.boo` (sequence layer cap 1.5 mV) on `seq-replay` with a 30 ms cue and 120 Hz pulses, after
training: each assembly's rate in 5 ms bins after a cue to A (colour) and with pulses only (grey), averaged over
5 tests and seeds 1–3. Blue band: the cue; grey bands: the pulses.*

Figure 7 puts the handovers side by side, per seed:

- **First step:** cue A → B and cue B → C at pulse 1 add 0.28–0.52 spikes per cell, 1.4–2.1× the no-cue answer.
- **Second step:** cue A → C at pulse 2 adds 0.03–0.18.
- **Backward:** cue C → A adds nothing.

![Step 9: the cue's effect at each handover, per seed](img/seq-clock-seeds.png)

*Figure 7. The same runs: each handover's extra answer (cue minus no cue, spikes per cell) at the pulse its
delayed input arrives at. Dots: seeds 1–3; bars: means.*

### What worked, and why

- **A coincidence trace, gated to the cue, is specific.** The fast layer grows only where the pre- and postsynaptic
  cells fire together, roughly as the product of their rates. So a cued assembly strengthens its own synapses (A→A
  0 → 0.84 mV during a cue) and hardly any others (A→B 0.08, A→rest 0.04). Facilitation (8b) was linear in the
  presynaptic rate and failed for exactly that reason.
- **Gating per rule is what made it usable.** With the fast layer learning all the time, items bound together during
  the delay and the network ran away within a few trials. Learning only for 1 s after a cue removes the delay-period
  binding. That needed a new engine feature, receptor `rules`: a modulator can gate one learning rule and leave the
  others alone.
- **Wiping between trials lets the trace last longer.** Without `forget`, a decay longer than the trial slot
  carried traces over and the network ran away. With the wipe (`decay_gain`, also new), the decay can be 16 s,
  which keeps the cued item at 1.5–2× the other at 4 s, against 1.2–1.3× with a 4 s decay. `decay_gain` uses the
  exact integral of the releases, so a 200 ms burst of the forgetter acts like a fixed amount of elapsed time
  whatever the step size.
- **Anti-Hebbian inhibition gives competition.** It's the first mechanism here that let the cued assembly lead
  whichever it was. Before it, the stronger assembly, A, always led.
- **Compressing the sequence makes the order learnable.** With 200 ms elements, only about 20 ms of each element's
  spike pairs cross into the next element in order, against about 600 ms of unordered pairs. The rule would have to
  cancel those almost exactly, and in a recurrent network it can't. With 30 ms elements most pairs cross in order,
  as in theta sequences and replay. The depression-heavy rule then weakens the backward links below their start,
  which is why the earlier assemblies are pushed down and the chain is one-way.
- **A delay line separates the steps in time.** Matching the synaptic delay to the pulse period does two things.
  Each element can only reach the next on the next pulse, so the chain can't run to its end within one pulse, which
  is what broke the first design. And training with elements 130 ms apart is too slow for the ordinary E→E layer
  (STDP windows of 20–40 ms), so it builds none of the A→C and B→C shortcuts that made C the sink.
- **The controls made the effects readable.** Before-training blocks, no-cue trials, backward cues and three seeds
  were part of every protocol. Every claim above is a difference from one of them, not an absolute rate.

### What didn't work, and why

- **Holding by firing (8a).** An assembly latches once its weights reach about 3 mV, but at that strength it is
  also active enough during the next encoding to bind with it. With inhibition that is fixed and random, nothing
  makes the assemblies compete. A global gain lifted all of them together: a shared raised state, not a memory of
  the cue.
- **Short-term facilitation (8b).** Background firing (about 4 Hz) keeps every E→E synapse partly facilitated. A
  cue only doubles release probability (about 0.3 to 0.6), which isn't enough to tip the cued assembly into a burst
  the others can't make. The trace lasted about a second.
- **A trace kept up by firing.** After the cue the assembly falls to a few Hz, too slow for coincidence learning
  to renew its synapses, and learning all the time also learns from every readout pulse. Holding by firing would
  need firing that is already fast and selective, the problem the trace was meant to solve.
- **Capacity fails by binding, not by space.** Traces add, so three fit. But learning windows that overlap link the
  items, and linked items ignite together.
- **The sequence is an association, not a timed replay** (figure 3). A forward link adds input but can't ignite the
  next assembly on its own. This is the project's standing weakness, recall is weak (completion is graded), seen
  from a new side.
- **Pulses alone can't step through the chain** (figure 4). Nothing in these networks outlasts the cue's burst by
  more than about 50 ms, so at the first pulse a cued run looks like a no-cue one. And within one 20 ms pulse
  whatever A and B fire drives C through the learned links, so the end of the chain is a sink. Adaptation lowers
  everything; it can't tell the elements apart.
- **The second handover is faint** (figures 6 and 7). B's extra answer at pulse 1, about 0.4 spikes per cell, is a
  fraction of what the cue gives A (about 1.7: A fires at about 56 Hz through the 30 ms cue). So B passes on only a fraction of the drive,
  and C's extra answer at pulse 2 is a fraction of a fraction. A chain that keeps going needs each element to fire
  as hard as the first, with the pulse and the delayed input together igniting the whole assembly. That is
  amplification, or completion, again. Without a cue, C still answers pulses more than A and B: each pulse makes A
  and B fire a little, and the delayed links pass that on.

### Next steps

These were followed up in [Step 9b](#step-9b-completion-amplification-timing-competition-interruption).

The options are ranked by how biologically plausible they are, not only by cost. The clocked chain shows that a
handover can work, but its 100 ms synaptic delay is not realistic: delays within a local circuit are a few
milliseconds, and long-range axons add a few tens at most.

1. **Measure completion in the clocked network** (cheap). Cue half of A and count how much of A, then B, fires. If a
   half cue gives much less than half the answer, amplification is clearly the bottleneck. If it gives about half,
   the problem is in the handover.
2. **Amplify each element**, most plausible first:
   - **Denser or stronger connections within each assembly** (now about 8 partners per cell in an assembly of 80),
     so that a partial ignition completes. This is realistic. Cortical pyramidal cells are wired in clusters, more
     often reciprocally than chance, and cells with similar responses connect more often. Unitary connection
     strengths have a heavy tail of strong connections. In the hippocampus, CA3's dense recurrent connections are
     the classic substrate for pattern completion. This also attacks the "recall is weak" issue that has limited
     steps 4–9.
   - **A neuromodulatory gain during replay.** Also plausible: acetylcholine is low during sharp-wave states, which
     strengthens recurrent excitation in CA3 (Hasselmo's account). The engine can do this now, with a receptor
     `excitatory_gain` on a modulator released only during replay, as `step8-hold.boo` did for holding. The risk is
     the step 8 result: a global gain lifted every assembly together. Here the chain itself would have to supply
     the specificity, and the gain would only need to be on during replay.
   - **Pulses timed to the delayed input's peak, or pulses that grow from one cycle to the next.** Not realistic:
     a real rhythm isn't tuned to one circuit's latency, and nothing in theta or gamma grows from cycle to cycle to
     make up for a chain's losses. Keep pulse timing as a diagnostic only, and drop growing pulses.
3. **Replace the 100 ms delay with a realistic timing mechanism.** There are two candidates:
   - **Fast replay.** Make the steps short, as in sharp-wave ripples (about 10–20 ms per element), with short delays.
     That is close to a synfire chain, which propagates reliably only when each group is large and densely connected
     to the next: the same requirement as item 2.
   - **A slow excitatory current carrying the handover**, like NMDA receptors (about 100 ms), at theta timescales.
     This needs an engine feature. The engine's receptors are neuromodulatory: they sit on the neuron and change how
     it responds to a modulator released by a gate (gain, threshold, plasticity per rule with `rules`, decay with
     `decay_gain`, three-factor learning, direct potential). A synapse has no transmitter receptor types: each
     spike adds its weight to the potential at once. NMDA-like transmission would need per-synapse kinetics: a
     synapse type with its own current time constant, and ideally a dependence on voltage, so that it amplifies
     only cells that are already depolarized. To be agreed first.
4. **Make assemblies compete through inhibition.** Learned E→I, or a pool of inh cells per assembly, would help
   both steps: holding by firing (8a), and stopping the end of a chain from winning.
5. **Put the two steps together.** Use step 8's trace to remember where a sequence was interrupted, and restart
   replay from there after a delay. Also test the plan's other step 9 items, replay from a middle element and
   backward replay, once two steps work forward.
6. **Other engine features this work points to:**
   - **Synaptic kinetics per synapse type** (item 3).
   - **An adaptation current.** Homeostatic intrinsic plasticity stands in for one now.
   - **A Tsodyks–Markram facilitation model**, which background firing barely touches. This would give 8b a fair
     test.
   - **Saving and reloading weights**, so that training and testing can be separate runs. Every protocol here
     re-encodes the assemblies first.

### How the figures were made

Each recording is a `spikes run` of a network on an input file regenerated by `code/make_inputs.py` with the
settings given. The runs use `--shards 1 --no-weights` and the run lengths given, seeds 1, 2 and 3:

| Figure | Network | Inputs (regenerate with) | Run | Test file |
| --- | --- | --- | --- | --- |
| 1 | `../engram-working-memory/step8-forget.boo` | `wm-hold` (`WM_FREEZE_OPEN_MS=1000 WM_FORGET_MS=200 WM_CLEAR_MS=200`) | 125 s | `../engram-working-memory/code/wm.json` |
| 2, 3 | `../engram-sequences-compressed/step9-seq.boo` | `seq-learn` (defaults) | 215 s | `../engram-sequences-compressed/code/seq.json` |
| 4 | `../engram-sequences-compressed/step9-replay.boo` | `seq-replay` (defaults), seed 1 only | 245 s | `../engram-sequences-compressed/code/seq-replay.json` |
| 6, 7 | `../engram-sequences/step9-clock.boo` | `seq-replay` (`SEQ_GAP_MS=100 SEQ_CUE_MS=30 SEQ_PULSE_OFFSET_MS=100 SEQ_PULSE_HZ=120`) | 245 s | `../engram-sequences/code/seq-replay.json` |

Copy each test file after regenerating, since the next run of `make_inputs.py` overwrites it. Then draw the figures
into `docs/img/`:

```
python3 code/step89_figures.py wm=R1,R2,R3 wm_json=WM.json learn=R1,R2,R3 learn_json=SEQ.json \
    replay=R1 replay_json=REPLAY.json clock=R1,R2,R3 clock_json=CLOCK.json schematic=1
```

Figure 5 is a diagram and needs no recording.

## Step 9b: completion, amplification, timing, competition, interruption

The write-up above ended with six next steps. Step 6, the engine features, came first, because the others need them:

- **Slow synaptic currents.** A synapse type can carry its weight as charge that flows in over a time constant
  (`current=(time=100 ms)`), optionally gated by the target's voltage, like NMDA receptors.
- **An adaptation current** (`adaptation=(amount, time)` on integrators).
- **Tsodyks–Markram short-term plasticity** (`short_term=(use, facilitation_time, recovery_time)`).
- **Saving and reloading learned weights** (`spikes run --save-weights FILE`, `--load-weights FILE`). With these,
  a network is trained once and then tested in short runs.

This section covers steps 1–5 on the clocked chain, `../engram-sequences/step9-clock.boo`. The answer to a pulse is measured as
in figure 6: spikes per cell from the pulse's start to 30 ms after it ends. It is compared with the same pulse in the
tests with no cue (×). Unless noted, a figure or number is seed 1 with 5 tests per cue.

### The test-only protocol

`code/make_seq_tests.py` writes a short input file of tests alone: no encoding, no training, learning off throughout.
Its `--load-weights` counterpart is any network with the same neurons and connections as the one that saved them. The
step 9 runs used the first weights format, which kept each synapse by its neurons' runtime ids. A neuron's id depends on
the whole set of neurons, and the random wiring depended on each neuron's place in the list. So the neurons had to be
exactly the same: a network with one extra gate neuron was wired differently, and the weights were refused.

That has since been fixed in the engine:

- Weights files now name each synapse's neurons and its connection (format `SPKWTS02`).
- `--load-weights` sets every synapse it finds by (receiving neuron, sending neuron, connection), leaves the rest at
  their initial weights, and prints both counts.
- A description can opt in to `wiring=by_name`. Each connection's random draws are then seeded by its senders,
  receivers and pattern and by the receiving neuron's name, not by places in the lists, so adding neurons or
  connections leaves every other synapse as it was. The default, `wiring=by_position`, wires as before, so every network
  here and its recorded results are unchanged. The old weights files still load into exactly the networks that saved
  them.

A quick check: a `wiring=by_name` copy of `step9-clock-combo.boo`, trained for 2 s, then given a second gate neuron
(listed first) and a connection from it to the inhibitory cells. All 284,204 trained synapses were set; only the 250
new ones kept their initial weights. `code/seq_weights.py` reads both formats.

A test run of `step9-clock.boo` with its own saved weights gives B 1.89× on the first pulse after a cue to A. The
training run's own tests give 2.16×. The protocol works, but its numbers sit a little below the training runs'.
Compare each with its own kind.

Options:

| Setting | What it does |
| --- | --- |
| `SEQ_CUE_FRACTION` | Cue only part of each assembly |
| `SEQ_PAUSE_AFTER`, `SEQ_PAUSE_MS` | Delay the later pulses |
| `SEQ_PULSES=0` | The cue alone |
| `SEQ_WM=1` | Open step 8's fast layer from each cue to the end of its pulses, and wipe it before the next test |

### 1. Completion: the bottleneck is amplification

**Protocol.** Rerun the clocked protocol (`seq-replay` with `SEQ_GAP_MS=100 SEQ_CUE_MS=30 SEQ_PULSE_OFFSET_MS=100
SEQ_PULSE_HZ=120`, 245 s) with `SEQ_CUE_FRACTION=0.5` (seeds 1–3) and `0.25` (seed 1). The cue drives only the
first half or quarter of each assembly. `seq_stats.py` reports the uncued part as "A-" and so on.

**Result.** During the cue, the cued cells fire at 42–45 Hz, as with a full cue. The uncued half of A fires at only
5–9 Hz, against 4.4–4.9 Hz for the rest of the network. Measured as the uncued cells' extra firing over the cued
cells', completion is 0.01–0.11 for a half cue and 0.05 for a quarter.

B's answer to the next pulse then falls in proportion to the cue (figure 8):

| Cue | B on pulse 1 | Seeds |
| --- | --- | --- |
| All of A | 1.75–2.16× | 1–3 |
| Half of A | 1.41–1.67× | 1–3 |
| A quarter of A | 1.13× | 1 |

So the handover passes on what the cue gives it, with no amplification. The B cells the cue never reached answer as
much as the others (the "B-" rows), so the handover itself spreads across the whole of B. What is missing is
completion within A.

![Step 9b: completion and the handover for full and partial cues](img/seq-partial.png)

*Figure 8. `step9-clock.boo` with full cues (seeds 1–3), half cues (seeds 1–3) and quarter cues (seed 1). Left: the
rate during the 30 ms cue to A, for the cued part of A, the uncued part, and the rest of the network (means over
seeds). Right: B's answer to the first pulse after the cue, over its answer with no cue; dots are seeds, and the
dashed line is a handover in proportion to the cue.*

This differs from step 4, where a 50% cue recruited the uncued half strongly. There, one assembly had grown to
2.1–2.3 mV with nothing holding it down. Here, three assemblies are capped at 1.8 mV, `istdp` holds every cell near
5 Hz, and the cells adapt. That is what keeps the three assemblies apart (step 5), and it costs completion.

### 2. Amplification

**Replay gain** (`../engram-sequences/command-line/step9-clock-gain.boo`). The exc cells' excitatory input from other neurons is multiplied
by 1 + g·c while `consolidate` is present (receptor `excitatory_gain`). In a test run the gate fires throughout, so
the gain stands for an offline state with less acetylcholine, as in Hasselmo's account of CA3 during rest and sleep.
It is a receptor on an existing modulator, not a new gate neuron, so the clock network's saved weights still fit.

Test runs on the seed 1 clock weights:

| Gain g | B on pulse 1 | C on pulse 2 | Rest of the network, no cue (spikes per cell) |
| --- | --- | --- | --- |
| 0 | 0.89 vs 0.47: 1.89× | 1.00× | 0.40 |
| 0.25 | 2.32 vs 0.83: 2.78× | 1.31× | 0.42 |
| 0.5 | 3.15 vs 1.52: 2.07× | 0.97× | 0.50 |
| 1 | 6.97 vs 3.88: 1.80× | 1.13× | 0.85 |

A small gain helps. At 0.25, B answers 2.6 times as many spikes as without the gain, and the ratio rises. But it
amplifies every assembly, cued or not: with no cue, C answers pulse 2 with 1.89 spikes per cell, against 0.67
without the gain. At 0.5 and above, every pulse ignites the assemblies whatever the cue, and the ratio falls back.

With a half cue and g = 0.5, completion rises to 0.35 and B to 2.18×. That happens only because the whole network is
near ignition: the rest of the network fires at 11.5 Hz during the cue, not 5. The gain amplifies, but it isn't
selective, as step 8 found for holding.

**Denser assemblies** (`../engram-sequences/step9-dense.boo`). Extra E→E connections within each assembly, with probability
0.2, give each assembly cell about 24 partners in its assembly instead of 8. They are trained with the clocked
protocol.

- **The extra connections as `ee`** (learning, cap 1.8 mV). The assemblies latch on: after any pulse A, B and C fire
  3.5–3.8 spikes per cell (60–80 Hz), with or without a cue, and already before the sequence is trained. Three times
  the recurrent capacity is well past the point where an assembly latches (step 4).
- **Capped at 0.3 mV** (`ee_dense`, about 1.3 times the capacity). This works:

  | Run | B on pulse 1 | C on pulse 2 | Completion (half cue) | B on pulse 1 (half cue) |
  | --- | --- | --- | --- | --- |
  | Training | 1.35 vs 0.58: 2.33× (clock 2.16×) | 1.34× (clock 1.28×) | | |
  | Test-only | 2.84× (clock 1.89×) | 1.17× (clock 1.00×) | 0.20 (clock 0.07) | 1.72× (clock 1.11×) |

  The rest of the network stays at 4.9 Hz during a cue.
- **Capped at 0.6 mV.** Completion is higher, 0.41, but the assemblies answer pulses more with no cue too, and the
  ratios are lower (1.92× and 0.95× in training, 1.43× with a half cue).

So denser assemblies amplify selectively, which the gain doesn't, as long as their total recurrent capacity stays
below the latching point. This is the realistic option (clustered cortical wiring, CA3's recurrent collaterals).
But the wiring here knows the assemblies in advance, and the second step, C on pulse 2, gains little.

### 3. Timing without the 100 ms delay

**A slow current on the sequence layer** (`../engram-sequences-compressed/step9-slow.boo`). This is `step9-replay.boo` with `ee_seq`
carried by a 100 ms current (`current=(time=100 ms)`), short delays only, and the cap raised to 1.5 mV. It is not
voltage-gated: the gate is taken when the signal arrives, which would block the priming of a resting cell. It is
trained on `seq-replay`, with elements back to back.

During a 100 ms cue the order comes out in time, which the fast synapses never managed. In the training run's tests,
the centre of each assembly's rise after the cue's start is:

| Cue to | A | B | C |
| --- | --- | --- | --- |
| A, slow current | 51 ms | 72 ms | 98 ms |
| A, fast synapses (`step9-replay.boo`) | 51 ms | 55 ms | 53 ms (both at once) |
| B, slow current | | 51 ms | 73 ms |

With a cue to B, C rises from 13 to about 25 Hz, starting about 40 ms in, and stays up to the cue's end.

With a 30 ms cue and no pulses (a test run), a cue to B lifts C to 16–19 Hz during the cue, and C stays at 13–14 Hz
for 30–50 ms after the cue ends: a delayed, lasting handover. A cue to A gives B only a blip at about 40 ms
(figure 9). With the fast synapses, C rises during the cue itself and falls with it.

![Step 9b: A, B and C after a 30 ms cue, fast synapses against a slow current](img/seq-slow-timing.png)

*Figure 9. Test runs with no pulses, on weights trained by `step9-replay.boo` (fast synapses, top) and
`step9-slow.boo` (slow current, bottom), seed 1. Each assembly's rate in 10 ms bins from the cue's start (grey: the
cue), averaged over 5 cues.*

So a slow current gives the right timing on a realistic scale: tens of milliseconds per element, as in compressed
theta sequences. But each step is weak, for the same reason as in item 1. With pulses, B answers the first pulse
after a cue to A only 1.27× more, and C answers every pulse at about 0.9 spikes per cell whatever the cue. The end
of the chain wins again, because the slow current integrates the sequence layer's input from every element. Fast
replay with no pulses, as a synfire chain would need, doesn't propagate at all: no element is strong enough to
ignite the next on its own.

### 4. Competition through inhibition

**Inhibitory pools** (`../engram-sequences/step9-pools.boo`). These are hand-wired:
- Inh cells 0–19, 20–39 and 40–59 form one pool per assembly.
- Each pool is driven by its assembly (probability 0.3, 1.5 mV) and inhibits the other two (0.3, 4 mV).

The answers come out in order, and the end of the chain no longer wins:
- A cue to A gets B on pulse 1 (2.70×), with C held at 0.16, then C on pulse 2.
- A cue to B gets C on pulse 1 (1.64×).
- With no cue, B and C answer alike.

But the pools inhibit all the time, so every assembly sits below the rest of the network: 0.14–0.27 spikes per pulse,
against 0.41. With a half cue nothing is left (1.11×). Halving the pool's inhibition (2 mV) gives back most of the
level but none of the order (1.92×, 1.32×).

**Anti-Hebbian inhibition** (`../engram-sequences/step9-anti.boo`). This is step 8's anti layer added to the clock network: a
second set of I→E synapses (1.5 mV, probability 0.1) that grows onto cells that have just fired and fades over 3 s.
It is not gated. It came up by accident. The combined network for item 5 (`step9-wm.boo`) has it, and in training,
with its fast layer frozen at 0, it replayed better than anything so far.

The control is the same layer with learning off (`../engram-sequences/step9-inh.boo`): extra inhibition, nothing learned.

| Network (seed 1, training) | B on pulse 1 | C on pulse 2 | C on pulse 1 after a cue to B | Rest (no cue) |
| --- | --- | --- | --- | --- |
| `step9-clock.boo` | 2.16× | 1.28× | 1.42× | 0.36 |
| `step9-inh.boo` (more inhibition) | 2.37× | 1.33× | 2.62× | 0.29 |
| `step9-anti.boo` (anti-Hebbian) | 2.68× | 1.56× | 2.10× | 0.30 |
| `step9-wm.boo` (anti + fast layer) | 2.61× | 1.60× | 2.17× | 0.31 |

Over seeds 1–3, the extra inhibition helps on every seed, and the learning adds little:

| Network (training, seeds 1–3) | B on pulse 1 | C on pulse 2 | C on pulse 1 after a cue to B |
| --- | --- | --- | --- |
| `step9-clock.boo` | 1.75–2.16× | 1.04–1.28× | 1.42–1.63× |
| `step9-inh.boo` | 2.26–2.60× | 1.28–1.56× | 2.46–2.78× |
| `step9-anti.boo` | 2.53–2.68× | 1.34–1.56× | 2.10–2.81× |

The anti layer is what improves `step9-wm.boo`; the fast layer adds nothing. Most of the effect is the extra
inhibition. It quiets the background: the rest of the network answers a pulse with no cue at 0.29–0.31 spikes per
cell instead of 0.36. The assemblies' answers with no cue drop too (B 0.37–0.39 instead of 0.45), while a primed
assembly's answer barely does (B 0.88–1.02 instead of 0.96), so the primed one stands out more. The learned version
gives B a slightly higher ratio on two of three seeds, and the ranges overlap.

The anti layer does not visibly hold down the element that has just fired. After its burst on pulse 1, B answers
pulse 2 at its no-cue level in every network (0.38 against 0.37 with the anti layer, 0.59 against 0.57 without).
Its effect is on contrast, not on order. The pools do order the answers, but they cost too much level.

Figure 10 compares the networks.

![Step 9b: the handover after a cue to A, by network](img/seq-variants.png)

*Figure 10. Training runs of the clocked protocol, seed 1: B's answer to the first pulse after a cue to A (orange)
and C's to the second (green), against the same pulses with no cue (dashed outlines). "dense" is
`step9-dense.boo` (cap 0.3 mV); "pools", `step9-pools.boo`; "more inhibition", `step9-inh.boo`; "anti-Hebbian",
`step9-anti.boo`; "anti + fast layer", `step9-wm.boo`.*

### 5. Interruption, a middle start, and backward replay

**Interruption** (`../engram-sequences/command-line/step9-wm.boo`). The clock network plus step 8's fast layer (open from each cue to the end
of its pulses, wiped before the next test) and anti layer. Trained with the fast layer frozen, it is tested on its
saved weights with the second pulse 300 ms late (`SEQ_PAUSE_AFTER=1 SEQ_PAUSE_MS=300`).

The chain doesn't resume (figure 11):
- B answers pulse 1 as before (0.99).
- After the pause, B doesn't come back (0.38 vs 0.33 with no cue), and C doesn't follow (0.42 vs 0.40).
- Without the pause, C answers pulse 2 1.49× more.

The anti layer and the clock network alone do no better:
- In `step9-anti.boo`, C gets 1.36×.
- In `step9-clock.boo`, C gets 1.25×. Its second step is faint even without a pause (1.00× in a test run).

![Step 9b: answers to each pulse after a cue to A, with a 300 ms pause after the first](img/seq-pause.png)

*Figure 11. Test runs with the second pulse 300 ms late (grey: no pulses), on each network's own weights, seed 1.
Solid lines: after a cue to A; dotted: no cue.*

The handover is a 100 ms delay line, so B's spikes on pulse 1 reach C at 200 ms, when no pulse comes. The fast layer
doesn't hold B as "where the sequence stopped". It is open from the cue, so it binds A and B together, and a pulse
after the pause doesn't reignite B. To resume, the network would need a trace of the last active element that a
later pulse can reignite, without the anti layer suppressing it. That is step 8's holding, applied to the last
element rather than the first.

**A middle start** works wherever the first step does. A cue to B gets C on the next pulse in every network:

| Network | C after a cue to B |
| --- | --- |
| `step9-clock.boo` | 1.42–1.63× (seeds 1–3) |
| `step9-inh.boo`, `step9-anti.boo`, `step9-wm.boo` | 2.1–2.6× |

**Backward replay** doesn't happen. A cue to C gets B at 0.72–1.30× its no-cue answer, about 1 in every network.
That is expected: `stdp_seq` is asymmetric, so the sequence layer holds only the forward links. Backward replay, as
seen in hippocampal awake replay, would need either symmetric links (a slow, symmetric window, as in BTSP) or a
second layer trained on the reverse.

### What it adds up to

- **Completion is the bottleneck.** The handover is proportional to the cue, and an assembly hardly completes itself.
  Of the amplifiers, denser assemblies kept below the latching point amplify selectively. A replay gain amplifies
  everything.
- **The slow current gives realistic timing** (20–40 ms per element), without a 100 ms delay. It still needs
  amplification, and with pulses it shares the end-of-chain bias.
- **Inhibition improves replay more than excitation does**, by quieting the background more than the primed
  assembly. Anti-Hebbian inhibition does best (B 2.5–2.7×, C 1.3–1.6×, seeds 1–3), but fixed extra
  inhibition does nearly as well (B 2.3–2.6×): it is the inhibition, not its learning.
- **Not solved:** a second step as strong as the first, resuming after an interruption, and backward replay.

The next combination to try is denser assemblies (0.3 mV) with the anti layer and the slow current, all three of
which are realistic. Then an NMDA-like gate on the within-assembly connections, so that completion is a threshold
effect rather than a linear one.

### How the step 9b figures were made

Training runs use `spikes run NET --inputs INPUTS --for 245s --seed S --shards 1 --no-weights --save-weights W`. Test
runs use `spikes run NET --inputs TESTS --for 62s --seed 1 --shards 1 --no-weights --load-weights W`, with TESTS from
`code/make_seq_tests.py`. The clocked inputs are `seq-replay` regenerated with `SEQ_GAP_MS=100 SEQ_CUE_MS=30
SEQ_PULSE_OFFSET_MS=100 SEQ_PULSE_HZ=120`, with `SEQ_CUE_FRACTION` for figure 8. The test files are made with the same
settings, plus:
- `SEQ_PULSES=0 SEQ_CUE_MS=30` for figure 9;
- `SEQ_PAUSE_AFTER=1 SEQ_PAUSE_MS=300` for figure 11, with `SEQ_WM=1` for `step9-wm.boo`.

`step9-wm.boo` trains on the clocked inputs plus a `freezer` source firing throughout. Then:

```
python3 code/step9b_figures.py partial=FRACTION:JSON:RUN,... variants=NAME:JSON:RUN,... \
    timing=NAME:JSON:RUN,... pause=NAME:JSON:RUN,...
```

## Step 9c: putting the pieces together

Step 9b found three changes that each help a little, all of them biologically realistic:
- denser assemblies, capped low enough not to latch;
- more inhibition;
- a slow current that times the elements without a 100 ms delay.

Step 9c puts them together and tries two more:
- an NMDA-like voltage gate on the assemblies' connections, so that completion is a threshold effect;
- short-term facilitation, to carry an interrupted sequence over a pause.

Measures and protocols are as in step 9b.

### The engine: a voltage gate that acts throughout

The voltage gate on slow currents (`current=(..., half_activation, slope)`) used to scale a signal's charge once,
when it arrived. Now the charge is kept ungated, and the gate scales how fast it flows into the membrane, at the
present potential. A current that depolarizes its cell therefore lets more of itself in, which is a threshold
effect, as with NMDA receptors.

The gate is held between updates and taken again:
- at every event at the neuron;
- on wake-ups at most 2 ms apart, while a gated current could still carry the neuron over threshold.

A unit test checks this against Euler integration with the gate applied continuously. They agree within 1%, and
both rise far above a gate frozen at the starting potential: 17.6 mV against 5.3 mV after 60 ms. Ungated currents
are unchanged, and runs are no slower.

### Denser assemblies and more inhibition add up

`../engram-sequences/step9-clock-combo.boo` is the clocked chain with both changes:
- **denser assemblies:** within-assembly connections at probability 0.2, capped at 0.3 mV, as in `step9-dense.boo`;
- **more inhibition:** the extra fixed I→E synapses of `step9-inh.boo`.

It is the best network so far, on all three seeds (figure 12):

| Network (training, seeds 1–3) | B on pulse 1 | C on pulse 2 | C on pulse 1 after a cue to B | Rest (no cue) |
| --- | --- | --- | --- | --- |
| `step9-clock.boo` | 1.75–2.16× | 1.04–1.28× | 1.42–1.63× | 0.36–0.39 |
| `step9-inh.boo` | 2.26–2.60× | 1.28–1.56× | 2.46–2.78× | 0.28–0.30 |
| `step9-clock-combo.boo` | 3.39–3.99× | 1.70–1.97× | 2.74–3.63× | 0.27–0.29 |

In absolute terms, B answers the first pulse after a cue with 1.5–1.7 spikes per cell, against 0.44–0.45 with no cue.
The second step is now clearly there: C answers the second pulse 1.7–2.0× more.

The two changes do different jobs, so they add:
- **the extra inhibition** quiets everything that isn't primed;
- **the denser connections** amplify what is.

With partial cues (test runs on the seed 1 weights), the clocked combination keeps more of the handover:

| Cue | `step9-clock.boo` | `step9-dense.boo` | `step9-clock-combo.boo` |
| --- | --- | --- | --- |
| Half of A: completion | 0.07 | 0.20 | 0.16 |
| Half of A: B on pulse 1 | 1.11× | 1.72× | 2.44× |
| Half of A: C on pulse 2 | 1.00× | 0.99× | 1.64× |
| A quarter of A: completion | 0.03 | | 0.04 |
| A quarter of A: B on pulse 1 | 1.09× | | 1.43× |

But completion itself stays small: an uncued cell hardly joins in. The handover gains because what is cued hands
over better, not because the assembly completes.

![Step 9c: the handover by network, one dot per seed](img/seq-combo.png)

*Figure 12. Training runs of the clocked protocol: B's answer to the first pulse after a cue to A, and C's to the
second, over the same pulses with no cue. Each dot is a seed, bars are the means. "NMDA dense + inh." is
`step9-nmda.boo`, seed 1.*

### With the slow current instead of the delay: no better

`../engram-sequences-compressed/step9-combo.boo` is `step9-slow.boo` with the same two changes, trained on `seq-replay` (elements back to
back). With pulses, it is no better than `step9-slow.boo`:
- B on pulse 1: 0.95–1.31×;
- C on pulse 2: 0.90–1.25× (seeds 1–3);
- C answers every pulse strongly whatever the cue (0.83–0.93 spikes per cell, against 0.35 for the rest).

Within a cue, the B→C step is strong and comes in order. During a 100 ms cue to B, C rises from 20 to 40–50 Hz, its
centre about 15 ms behind B's (seed 1). With a 30 ms cue and no pulses, C goes from 23 to 36 Hz during the cue and
stays at 24, 17 and 12 Hz in the 30 ms after it.

A→B stays weak in every slow-current network: B goes from about 5 Hz to 9 Hz during a cue to A. A first guess was
the training: when the elements are shown back to back, A is the first element of each sequence, so it starts from rest
and fires less at the A–B boundary than B does at the B–C one. The
learned weights show what actually happens.

**The learned weights.** `code/seq_weights.py` reads a saved weights file and splits each cell's E→E synapses into
their connections. Each connection's synapses onto a cell are one run, ascending in the sender's index, and the
connections come in the order the description lists them. Mean weights (mV) between the assemblies, seed 1:

| Network | Sequence layer A→B | B→C | A→C | Assembly layer (`ee`) A→B | B→C | A→C |
| --- | --- | --- | --- | --- | --- | --- |
| `step9-clock-combo.boo` | 1.18 | 0.78 | 0.04 | 0.26 | 0.21 | 0.33 |
| `step9-slow.boo` | 0.43 | 0.94 | 0.26 | 0.49 | 0.90 | 0.45 |
| `step9-combo.boo` | 0.76 | 1.32 | 0.52 | 0.54 | 1.16 | 0.46 |
| `step9-combo-split.boo` | 0.66–0.71 | 1.40–1.41 | 0.44–0.46 | 0.21–0.22 | 0.21–0.22 | 0.20 |

The clocked chain learns a clean chain: A→B strongest, and no skip link. Trained with the elements back to back, the
slow-current networks learn three problems:
- **a weaker A→B than B→C;**
- **a skip link from A straight to C;**
- **links between neighbouring assemblies in the assembly layer itself:** B→C reaches 0.9–1.2, so C gets input from
  every direction. This is why C answers every pulse.

`../engram-sequences-compressed/command-line/step9-combo-split.boo` gates the two layers apart, as `step9-split.boo` did in step 9. The assembly layer
learns only in encoding and the sequence layer only in training (`seq-replay` with `SEQ_SPLIT=1`). That removes the
assembly layer's links (0.2, the starting weight), and C stops answering every pulse (0.52–0.59 spikes per cell with
no cue, against 0.83–0.93). The sequence layer's imbalance and skip link stay, though, and so the handover stays weak:

| Seed | B on pulse 1 | C on pulse 2 | C on pulse 1 after a cue to B |
| --- | --- | --- | --- |
| 1 | 1.28× | 1.17× | 1.45× |
| 2 | 1.42× | 0.94× | 1.38× |
| 3 | 1.01× | 0.90× | 1.20× |

So learning with back-to-back elements makes a poor chain, whatever the synapse does with the signal. The delay line
learns a clean one because it sees each pair, A then B, as one clear "before".

### NMDA-like assemblies: too weak as tried

`../engram-sequences/step9-nmda.boo` is `step9-clock-combo.boo` with the extra within-assembly connections carried as a gated
slow current:
- time constant 100 ms;
- half open at 6 mV, with a 2 mV slope;
- capped at 1 mV of charge.

The handover falls back to that of extra inhibition alone (B 2.44×, C 1.35×, seed 1). A half cue completes nothing
(0.05). Test runs on the same weights separate the two causes:

| Gate | Completion (half cue) | B on pulse 1 |
| --- | --- | --- |
| Half open at 6 mV | 0.05 | 1.50× |
| Half open at 2 mV | 0.04 | 1.79× |
| None | 0.11 | 1.57× |

Even with no gate it completes less than the plain combination (0.16), so the gate isn't the main problem. The
connections are too weak. A slow current spreads the same charge over about 100 ms: its peak effect per spike is
about 0.13 of a jump of the same charge, and the cue lasts 30 ms. The gate is what should make a larger charge safe,
since it barely flows at rest. With a larger charge the gate doesn't make completion either. A version capped at 3 mV and half open
at 4 mV (seed 1) hands over a little better than at 1 mV: B 2.93×, C 1.44×. But a half cue still completes only
0.06, with B on pulse 1 at 1.57×. The uncued cells don't depolarize enough to open their gates, so the gate keeps the
current out of exactly the cells that completion needs.

### Interruption: facilitation doesn't carry it

A 300 ms pause after the first pulse still breaks the chain in `step9-clock-combo.boo` (test run, seed 1):
- B answers pulse 1 with 1.66 spikes per cell;
- after the pause, B answers 0.43 (the same as with no cue) and C 0.50 (0.51).

Short-term facilitation was then added to the trained weights, as in the synaptic theory of working memory (Mongillo
et al. 2008). It changes only the synapses' parameters, so the saved weights load:

| Facilitation on | Setting (use, facilitation, recovery) | B after the pause, cue vs no cue |
| --- | --- | --- |
| The extra within-assembly connections | 0.5, 1 s, 100 ms | 0.44 vs 0.47 |
| The extra within-assembly connections | 0.3, 1 s, 200 ms | 0.43 vs 0.44 |
| All E→E | 0.5, 1.5 s, 100 ms | 0.60 vs 0.54 |

None of them makes B come back. As step 8 found, background firing (4–5 Hz) keeps every synapse well facilitated.
A burst adds little that lasts, so B's synapses end up barely different from anyone else's.

Nor does a slower sequence layer. Giving the trained sequence layer a 150 ms or 300 ms current, so that B's delayed
message to C would outlast the pause, takes the handover away even without a pause: B answers 0.53 against 0.38. The
weights were learned as jumps, and spread over 150 ms they are far too weak. That would need training with the
current in place.

### What it adds up to

- **The best chain** comes from denser assemblies plus more inhibition, on the clocked delay line. After a 30 ms cue
  to A, B answers 3.4–4.0× more, then C 1.7–2.0× more, on every seed. It still relies on the 100 ms delay.
- **The slow current times the steps realistically**, but it doesn't combine with the other two. Its A→B step stays
  weak, and C wins the pulses.
- **Completion stays the weak point.** Neither denser connections nor NMDA-like ones (1 or 3 mV) make an assembly
  complete from part of itself. A voltage gate keeps the current out of the cells that are still near rest, which
  are exactly the ones that completion needs.
- **Back-to-back training makes a poor chain.** A→B ends up weaker than B→C, with a skip link from A to C. Gating
  the layers apart removes the assembly layer's links, but not these.
- **An interrupted sequence still doesn't resume.** Neither the step 8 fast layer nor short-term facilitation keeps
  the last element primed over a 300 ms pause.

Next:
- train the slow current with a gap between the elements and a learning window to match (a slow STDP window of
  about 100 ms, as in behavioural-timescale plasticity), so that each pair is one clear "before", as on the delay
  line;
- for completion, inhibition that briefly lets go of an assembly once part of it fires (disinhibition), rather than
  more excitation (tried in [Step 9d](#step-9d-completion-through-disinhibition));
- for interruption, a trace that background firing doesn't erase. For example, short-term facilitation only on the
  sequence layer, which is silent at rest, or a fast layer opened only by each pulse.

### How the step 9c figures were made

As in step 9b: training runs of `step9-clock.boo`, `step9-inh.boo`, `step9-clock-combo.boo` (seeds 1–3) and
`step9-nmda.boo` (seed 1) on the clocked inputs. Then:

```
python3 code/step9b_figures.py seeds=clock:JSON:RUN1,clock:JSON:RUN2,...,"dense + inhibition":JSON:RUN1,...
```

## Step 9d: completion through disinhibition

*Measured again in [Phase 1](#phase-1-honest-measures): this step's ratios are restated there as cue − no-cue
differences, over six seeds. Where they disagree, phase 1 holds.*

Step 9c's best network, `step9-clock-combo.boo`, completes poorly: a cue to half of A brings in little of the other
half. Step 9c's next step was inhibition that briefly lets go of an assembly once part of it fires. In cortex that is
the job of VIP interneurons, which inhibit the SST and PV cells that hold pyramidal cells down (disinhibition).
Step 9d tries it.

### First, wiring by name

Adding cells to a network used to rewire all of it. The engine seeded each receiving cell's random connections from
its position in the network, so new populations shifted every later seed, and saved weights no longer fit. The
engine now has `wiring=by_name`, which seeds the connections from the populations' names, and the weights file
matches synapses by name. A network wired by name can grow and keep the weights it learned: `spikes run
--load-weights` sets the synapses it finds and leaves the new ones at their initial weights.

`../engram-sequences/step9-byname.boo` is `step9-clock-combo.boo` wired by name, retrained on seeds 1–3. It behaves like the
original:

| Seeds 1–3 | Completion, half cue | Completion, quarter cue | B on pulse 1, full cue | C on pulse 2, full cue |
| --- | --- | --- | --- | --- |
| `step9-clock-combo.boo` (step 9c) | 0.16 (seed 1) | 0.04 (seed 1) | 3.4–4.0× (training runs) | 1.7–2.0× (training runs) |
| `step9-byname.boo` | 0.14–0.20 | 0.03–0.09 | 3.9–4.5× | 1.5–2.6× |

Completion is (uncued − rest) / (cued − rest), the rates during the cue: 0 when the uncued half does no better than
the rest of the network, 1 when it fires as much as the cued half.

### Prototypes: global disinhibition isn't selective

The prototypes were built on step 9c's seed 1 weights, with the new cells added after the old ones so the weights
still fit. Each assembly drove its own group of disinhibitory cells (`dis`), which inhibited the network's shared
inhibitory cells.

- **Global disinhibition completes A, and B and C with it.** With the dis→inh weight at 2 mV, completion rose from
  0.16 to 0.46. But during the cue B rose from 4 to 32 Hz and C from 4.5 to 52 Hz, about as much as the uncued half
  of A (10 to 41 Hz). At 1 mV completion was 0.26, and B and C still rose about threefold. Shared inhibition, once
  released, frees everything it holds down. It acts like step 9b's replay gain.
- **Disinhibition must switch itself off.** The first dis cells, driven by all of an assembly, fired at 150–250 Hz
  from the background alone, and a spontaneous burst latched: dis silenced the inhibition, which let the assembly
  fire, which drove dis. Depressing synapses onto the dis cells (Tsodyks–Markram, use 0.5, recovery 400 ms) and
  adaptation in the dis cells (3 mV, 100 ms) fixed it. Dis then answers only the onset of a burst, for 20–40 ms.
- **Selective release needs inhibition that belongs to one assembly.** Each assembly got its own inhibitory cells
  (`inhA`, `inhB`, `inhC`: 20 each, driven by the whole network, inhibiting only their assembly), and its dis cells
  inhibited only those. With feedback-only `inhX` (driven only by X, silent at rest), there was nothing to release:
  completion 0.04. With tonic `inhX`, the release was selective (B and C at about 1 Hz during a cue to A). But on
  untrained weights the extra inhibition held the assemblies down, and releasing it brought the uncued half only
  back to where it was without it.

So the per-assembly inhibition had to be there during training, for `istdp` to rebalance the shared inhibition
around it, before it could be tested.

### The inhibitory engram, trained

`../engram-sequences/step9-disinh.boo` is `step9-byname.boo` plus, for each assembly X:
- `inhX`: 20 inhibitory cells driven by the exc cells (as `inh`), inhibiting only X (probability 0.3, 4 mV, fixed:
  `istdp` acts only on the shared inhibition);
- `disX`: 15 dis cells driven by X through depressing synapses, with adaptation, inhibiting `inhX` (probability 0.5,
  12 mV).

It was trained from scratch on the clocked protocol (seeds 1–3), with background on the new inhibitory cells. The
control, `engram`, loads the same trained weights into the network without the dis cells (possible now that weights
match by name). Both were tested with the same cues as `step9-byname.boo`.

![Step 9d: rates during a half cue, completion and the handover, by network](img/seq-disinh.png)

*Figure 13. Test runs with a 30 ms cue to half of A, seeds 1–3. Left: each group's rate during the cue. Middle:
completion. Right: B's answer to the first pulse after the cue (orange) and with no cue (grey), in spikes per cell.
"by name" is `step9-byname.boo`; "engram" is `step9-disinh.boo`'s weights without the dis cells; "engram + dis" is
`step9-disinh.boo`. Dots are seeds, bars and lines the means.*

- **The mechanism works as designed.** During a half cue to A, `disA` fires at about 130 Hz for 20 ms, `inhA` falls
  from about 20 Hz to nothing for 30 ms, and `inhB` and `inhC` don't change (seed 1, 10 ms bins). Dis then adapts
  and A's inhibition returns.
- **Completion doesn't improve.** It is 0.00 (−0.03 to 0.02) against 0.16 for `step9-byname.boo`, and −0.03 against
  0.06 for quarter cues. The trained engram holds the assemblies down: they idle at about 1 Hz (4 Hz without it), and
  without dis the cued half reaches only 28 Hz (48 Hz without the engram) and the uncued half 1.2 Hz (11 Hz). Dis
  lifts them back, to 41 and 3.6 Hz, but not past the network without the engram. Releasing the inhibition that
  training added only undoes it.
- **The background gets quieter, so the chain gets cleaner.** B and C fire at 1–2 Hz during a half cue to A (3–7 Hz in
  `step9-byname.boo`). After a full cue to A, B answers the first pulse with 1.2–1.6 spikes per cell, almost as many
  as in `step9-byname.boo` (1.5–1.8), but with no cue only 0.15–0.25 (0.36–0.45). So the handover ratio doubles,
  5.0–9.2× against 3.9–4.5×, and C's rises to 1.2–4.9× (1.5–2.6×). After a half cue it holds less consistently (1.7–8.7×
  against 1.8–2.3×). Without dis, the engram kills the handover (0.3–0.5 spikes per cell after a full cue).

### What it adds up to

- **Disinhibition is a gate, not an amplifier.** It removes inhibition; it doesn't add excitation. Released
  globally, it frees everything. Released per assembly, it frees only inhibition that the assembly owns, and
  training leaves the assembly balanced with that inhibition in place, so releasing it lifts the assembly back
  toward that balance, not past it. Either way the uncued half can't go
  past what its excitation from the cued half gives it, and in these networks that is small. Completion needs
  stronger connections within each assembly, not less inhibition.
- **A per-assembly inhibitory engram makes a cleaner chain.** Inhibition matched to each assembly, released by that
  assembly's own onset, keeps the other assemblies quiet and lets the cued one through: the handover's ratio over
  background roughly doubles.
- **Wiring by name** lets a trained network grow: the control here is the trained network with cells taken out.

Next:
- for completion, stronger assemblies that don't latch: allocation by excitability (step 6), which recruits cells
  that are already connected, or larger assemblies with the same cap;
- keep the inhibitory engram and its dis cells: they could carry the interrupted sequence too, if the next
  element's inhibition were released by the previous one.

Both were tried in [Step 9e](#step-9e-stronger-assemblies-a-relay-a-slow-window).

### How the step 9d figures were made

Training runs of `step9-byname.boo` and `step9-disinh.boo` (seeds 1–3) on the clocked inputs, saving the weights
(`--save-weights`), then test runs (`--load-weights`) on the inputs from `make_seq_tests.py` for full, half and
quarter cues. `step9-disinh.boo` needs background on `inhA`, `inhB` and `inhC` too: in the test and training input
files, give the inhibitory background the prefix `inh` rather than `inh-`. The control is `step9-disinh.boo` without
the `dis` population, its connections and synapse types, loading `step9-disinh.boo`'s weights. Then:

```
python3 code/step9d_figures.py table="by name:JSON:RUN1,by name:JSON:RUN2,...,engram:JSON:RUN1,..."
python3 code/step9d_figures.py disinh="by name:JSON:RUN1,...,engram:JSON:RUN1,...,engram + dis:JSON:RUN1,..."
```

## Step 9e: stronger assemblies, a relay, a slow window

*Measured again in [Phase 1](#phase-1-honest-measures): this step's ratios are restated there as cue − no-cue
differences, over six seeds. Where they disagree, phase 1 holds.*

Step 9d left three directions:
1. completion through more excitation within each assembly;
2. an interrupted sequence carried by the inhibitory engram, the previous element releasing the next one's inhibition;
3. order learned over realistic intervals, with a plasticity window as long as the gap between elements.

Step 9e tries one change for each.

### 1. Larger and denser assemblies complete

Step 9d's conclusion was that completion is limited by excitation, not inhibition. The numbers, from
`seq_weights.py` on `step9-byname.boo`'s seed 1 weights:
- each cell of A has about 8 partners in A on `ee` (mean 1.16 mV) and 16 on `ee_dense` (mean 0.25 mV, capped at 0.3);
- so one volley from the cued half gives an uncued cell about 6 mV, and the whole 30 ms cue (about 1.5 spikes per
  cued cell) about 9 mV;
- that is a few times short of what brings a cell from rest to threshold within the cue.

The cap on each synapse stops the weights from making up the difference: raising it made assemblies latch (step 9b).
More partners can, at the same cap. Two variants of `step9-byname.boo`, each retrained from scratch:
- `../engram-sequences-large/step9-big.boo`: assemblies of 120 cells instead of 80 (A = exc 0–119, B = 120–239, C = 240–359), trained
  and tested on inputs made with `SEQ_SIZE=120`;
- `../engram-sequences/step9-denser.boo`: `ee_dense` with probability 0.4 instead of 0.2, so about 32 partners in A.

Both add about half again as much input per volley (estimated 10 and 8.6 mV). Neither latched.

| Seeds 1–3 | Completion, half cue | Completion, quarter cue | B on pulse 1, full cue | C on pulse 2, full cue | B, C during a half cue to A (Hz) |
| --- | --- | --- | --- | --- | --- |
| `step9-byname.boo` (80 cells, p = 0.2) | 0.14–0.20 (0.16) | 0.03–0.09 (0.06) | 3.9–4.5× | 1.5–2.6× | 3.4, 6.8 |
| `step9-big.boo` (120 cells) | 0.41–0.57 (0.48) | 0.16–0.31 (0.26) | 5.2–6.6× | 2.2–3.2× | 3.7, 5.9 |
| `step9-denser.boo` (p = 0.4) | 0.41–0.46 (0.43) | 0.16–0.18 (0.17) | 4.9–5.5× | 2.0–2.9× | 3.8, 7.1 |

(Means in brackets. B on pulse 1 and C on pulse 2 are their answers after a cue to A over their answers with no cue.)

- **Completion roughly triples.** On every seed, half-cue completion is 0.41–0.57 against 0.14–0.20,
  and quarter-cue 0.16–0.31 against 0.03–0.09. The uncued half of A fires at 29–36 Hz during the cue, against 11 Hz.
  It stays selective: B and C fire no more than in `step9-byname.boo`. In `step9-big.boo` a half cue is 60 cells
  rather than 40, so part of its gain is a bigger cue. But a quarter cue to it, 30 cells, still completes better than
  a half cue of 40 to `step9-byname.boo` (0.26 against 0.16). `step9-denser.boo` cues the same 40 cells and gains as
  much.
- **The handover holds or improves.** A stronger A also drives B harder: after a full cue, B's answer to pulse 1
  over no cue is 5.2–6.6× (120 cells) and 4.9–5.5× (denser), against 3.9–4.5×. After a half cue it is 4.2–5.1× and
  2.7–3.9×, against 1.8–2.3×: a completed A hands over almost as well as a fully cued one.
- **The cost is size.** The larger assemblies use 360 of the 1000 exc cells for three elements; the denser ones twice
  as many synapses within each assembly. Neither changes the rule that learns them.

### 2. A relay carries the sequence over a pause

In step 9b's pause test the sequence is cued to A, B answers the first pulse, then the pulses stop for 300 ms. The
question is whether C answers the first pulse after the pause more after a cue to A than with no cue. In every network
so far it didn't: the trace of B is gone by then.

`../engram-sequences/command-line/step9-relay.boo` is `step9-disinh.boo` plus a relay: each element's dis cells inhibit the *next*
element's inhibitory engram (`disA` → `inhB`, `disB` → `inhC`) through a slow inhibitory synapse (300 ms, like
GABA-B), probability 0.5, 12 mV. So when A starts, B's inhibition is lowered for a few hundred ms, and when B starts,
C's. The order is wired by hand, not learned, and the network is test-only: it loads `step9-disinh.boo`'s trained
weights (seeds 1–3), the relay synapses being new.

| C on the first pulse after the pause (spikes per cell) | Seed 1 | Seed 2 | Seed 3 |
| --- | --- | --- | --- |
| `step9-disinh.boo`, cue to A / no cue | 0.22 / 0.23 | 0.13 / 0.16 | 0.24 / 0.31 |
| `step9-relay.boo`, cue to A / no cue | 0.68 / 0.35 | 0.65 / 0.37 | 0.88 / 0.58 |

- **C remembers the cue across the pause:** 1.5–1.9× its answer with no cue, against 0.8–1.0× without the relay
  (and 1.0× for `step9-byname.boo`, seed 1).
- **It does it by staying open, not by timing.** After a cue to A, C answers every pulse more, from the first (0.62
  against 0.44, seed 1) to the last, about a second later. The relay lowers C's inhibition for as long as the slow
  synapse lasts, and B's onset renews it. It carries "C is next" over the gap, but not "C comes after B".
- **The relay raises the background.** With no cue C answers more (0.35–0.58 against 0.16–0.31), because spontaneous
  bursts of B release C too. Stronger relays (30 and 60 mV, seed 1) raise it further and don't help the ratio
  (1.7–1.8×).
- **The full-cue chain gets cleaner on two seeds of three.** B's answer to pulse 1 over no cue: 13.8× and 12.6× with
  the relay against 9.2× and 7.7× without (seeds 1, 2), but 3.6× against 5.0× on seed 3.

### 3. A slow plasticity window learns skips, not order

The sequence layer so far learns with a 20 ms STDP window: the elements of a sequence had to be presented 20–30 ms
apart (or the 100 ms delay or slow current had to bring them together). Real sequences unfold over hundreds of ms,
and plasticity on that timescale exists (behavioural-timescale plasticity in CA1, eligibility traces). 
`../engram-sequences-compressed/command-line/step9-slowgap.boo` is `step9-combo.boo` (slow sequence current) with a 100 ms window for both potentiation
and depression, trained (seed 1) with the elements 100 ms apart, onset to onset (30 ms cue, 70 ms gap).

It learns the wrong thing. The sequence layer's mean weights (seed 1):

| | A→B | B→C | A→C |
| --- | --- | --- | --- |
| `step9-clock-combo.boo` (20 ms window) | 1.18 | 0.78 | 0.04 |
| `step9-slowgap.boo` (100 ms window) | 1.34 | 0.14 | 1.30 |

- **A window as long as the spacing can't tell the next element from the one after it.** A→C (200 ms apart) is
  learned as strongly as A→B. A cue to A then drives B and C together: 40–50 ms after the cue onset both fire at
  14 Hz in the same 10 ms bin, and B's answer to pulse 1 is 0.98× its answer with no cue.
- **B→C is hardly learned.** Likely a consequence: once A→C is strong, C fires with B during training, and C-before-B
  pairs depress B→C.

A slow window needs something else to keep order: a window much shorter on the depression side, or a trace that
decays within one element, so that the most recent element wins.

![Step 9e: completion by assembly, C after a pause with and without the relay, and the sequence layer's weights](img/seq-9e.png)

*Figure 14. Left: completion during a 30 ms cue to half (dark) or a quarter (light) of A, for `step9-byname.boo`,
the 120-cell assemblies and the denser ones, seeds 1–3. Middle: C's answer to the first pulse after a 300 ms pause,
after a cue to A (green) and with no cue (grey), for `step9-disinh.boo` and `step9-relay.boo`, seeds 1–3. Right: the
sequence layer's mean weights after training with a 20 ms window (`step9-clock-combo.boo`) and a 100 ms window
(`step9-slowgap.boo`), seed 1. Dots are seeds, lines the means.*

### What it adds up to

- **Completion needed more partners, not more inhibition or larger weights.** The per-synapse cap that keeps assemblies from latching also caps
  what each partner can give, so completion grows with the number of partners. Half again as many partners, either
  way, nearly triples completion, with no latching and no loss of selectivity. Engrams in cortex and hippocampus involve
  thousands of cells, and pyramidal cells that share inputs connect more often than the 0.1–0.2 of neighbours at
  large, so more partners per cell is the realistic direction.
- **The inhibitory engram can carry a sequence over a pause**, if each element releases the next one's inhibition for
  a few hundred ms. That is a working-memory-like trace in the inhibition rather than in the exc cells. It is wired by
  hand here; learning it would need plasticity on the dis→inh synapses with the same order rule as the sequence layer.
- **Order at realistic spacing needs an asymmetric or short-lived trace.** A long symmetric window learns everything
  that happened within it.

Next:
- combine the larger assemblies with the inhibitory engram and relay, and check that completion and the pause survive
  together;
- learn the relay: `stdp_seq`-like plasticity on dis→inh(next);
- a slow window with a short depression side, or an eligibility trace reset by each new element.

The first two were tried in [Step 9f](#step-9f-larger-assemblies-with-the-inhibitory-engram-and-a-learned-relay).

### How the step 9e figures were made

Training runs (245 s, seeds as given) of `step9-big.boo` on clocked inputs made with `SEQ_SIZE=120`,
`step9-denser.boo` on the usual clocked inputs, and `step9-slowgap.boo` on clocked inputs with `SEQ_GAP_MS=70`,
saving the weights; then test runs on `make_seq_tests.py` inputs (with `SEQ_SIZE=120` for the large assemblies). The
relay runs load `step9-disinh.boo`'s weights into `step9-relay.boo`, on the pause test (`SEQ_PAUSE_AFTER=1
SEQ_PAUSE_MS=300`) with the inhibitory background prefix `inh`. Then:

```
python3 code/step9e_figures.py table="120 cells:JSON:RUN1,...,p = 0.4:JSON:RUN1,..."
python3 code/step9e_figures.py completion="by name/half:JSON:RUN,...,120 cells/quarter:JSON:RUN,..." \
    relay="disinhibition:PAUSE_JSON:RUN,...,+ relay:PAUSE_JSON:RUN,..." \
    weights="20 ms window:WEIGHTS:RECORD_DIR,100 ms window:WEIGHTS"
python3 code/seq_weights.py WEIGHTS
```

## Step 9f: larger assemblies with the inhibitory engram, and a learned relay

*Measured again in [Phase 1](#phase-1-honest-measures): this step's ratios are restated there as cue − no-cue
differences, over six seeds. Where they disagree, phase 1 holds.*

Step 9e's next steps:
1. combine the larger assemblies with the inhibitory engram and the relay, and check that completion and the pause
   survive together;
2. learn the relay's order instead of wiring it by hand.

### 1. Larger assemblies with the inhibitory engram and relay

`../engram-sequences-large/step9-big-disinh.boo` is `step9-disinh.boo` with 120-cell assemblies (as `step9-big.boo`), trained from
scratch (seeds 1–3) on the clocked inputs made with `SEQ_SIZE=120`, inhibitory background prefix `inh`.
`../engram-sequences-large/command-line/step9-big-relay.boo` adds step 9e's hand-wired relay (disA → inhB, disB → inhC, slow, 12 mV), test-only on
the same weights.

| Seeds 1–3 | Completion, half cue | Completion, quarter cue | B on pulse 1, half cue | C on pulse 2, half cue | B, C on pulse 1/2, full cue |
| --- | --- | --- | --- | --- | --- |
| `step9-byname.boo` (step 9d) | 0.14–0.20 (0.16) | 0.03–0.09 (0.06) | 1.8–2.3× | 0.9–1.5× | 3.9–4.5×, 1.5–2.6× |
| `step9-big.boo` (step 9e) | 0.41–0.57 (0.48) | 0.16–0.31 (0.26) | 4.2–5.1× | 2.0–2.3× | 5.2–6.6×, 2.2–3.2× |
| `step9-big-disinh.boo` | 0.25–0.42 (0.33) | 0.10–0.14 (0.12) | 3.7–13.5× | 5.1–7.1× | 3.8–7.5×, 2.4–10.1× |
| `step9-big-relay.boo` | | | | | 9.4–23.5×, 3.4–4.2× |

- **Completion survives, reduced.** With the engram, half-cue completion is 0.33 (0.25–0.42), about two-thirds of
  `step9-big.boo`'s and twice `step9-byname.boo`'s. As in step 9d, the engram holds the assemblies down and its
  release only partly lifts them; the larger assembly's extra partners still show. Quarter cues lose more (0.12).
- **The chain is much cleaner.** With the rest held down, B and C answer the pulses after a half cue far above their
  no-cue answers: C on pulse 2 at 5.1–7.1×, against 2.0–2.3× without the engram. A completed A now carries the
  sequence two elements on.
- **The relay still works at this size, less reliably.** C's answer to the first pulse after the 300 ms pause, after
  a cue to A over no cue: 1.6×, 2.7× and 0.8× with the relay (seeds 1–3), against 0.1×, 0.6× and 0.8× without. After a
  cue to A, C answers 0.9–1.0 spikes per cell with the relay and 0.1–0.3 without, on every seed; the ratio falls on
  seed 3 because C answers the no-cue pulse strongly too (1.2). With five trials per condition, C's no-cue answers
  vary from 0.3 to 1.2 between seeds, so these ratios are rough.
- **The relay sharpens the full-cue handover** (B on pulse 1: 9.4–23.5× against 3.8–7.5×), as in step 9e.

### 2. A learned relay

`../engram-sequences/step9-relay-learned.boo` is `step9-disinh.boo` (80-cell assemblies) with the relay's order learned:
- every exc cell reaches every assembly's switch cells through `dis_seq`: weight 0 to start, the sequence layer's
  100 ms delay, learning with its rule (`stdp_seq`, 20 ms windows), gated like the exc cells. A's delayed spikes reach
  disB just before B fires during training, so A → disB should grow, and B → disC;
- each switch also releases its own assembly's inhibition slowly (disX → inhX, 300 ms, 12 mV), so that a switch fired
  by the previous element holds its assembly open through a pause.

Trained from scratch (seeds 1–3) and tested on the same inputs as `step9-disinh.boo`; the control ("learned off")
loads the trained weights without `dis_seq`.

- **The order is learned, but weakly.** The mean learned weight is 0.24–0.35 mV for A → disB, 0.06–0.07 for
  B → disC and 0.035 for every other pair (cap 1.5). So only A → disB grows, to about a sixth of the cap, and B → disC
  hardly at all. The switches fire only at the onset of a burst, for 20–40 ms, through depressing synapses and with
  adaptation, so each training episode gives few pairings. B → disC learns least, as B → C does in the sequence
  layer.
- **It doesn't carry the sequence.** C's answer after the pause, over no cue: 1.8×, 0.8× and 0.8× (seeds 1–3); the
  control without `dis_seq` gives 2.3×, 2.2× and 1.0×. The full-cue handover gets worse: B on pulse 1 at 3.8–5.4×
  against 5.0–9.2× for `step9-disinh.boo`, and half-cue completion falls to 0.07–0.16. The slow self-release, trained
  in, raises the background (B fires 1.5 Hz during a cue to A, 1.0 Hz in `step9-disinh.boo`).

- **Learning faster doesn't fix it.** With `dis_seq` learning four times faster (a copy of `stdp_seq` with
  potentiation 0.2 and depression 0.3, seed 1), B → disC grows to 0.20 mV, but every other pair grows with it, to
  0.155 (A → disB 0.27): the faster rule learns the background's chance pairings as well as the order. B and C fire
  more during a cue to A (3.5 and 7.5 Hz), C's answer after the pause is 1.0× its no-cue answer, and B's handover
  4.8×.

![Step 9f: completion with the engram, the relay at 120 cells, and the learned weights onto the switches](img/seq-9f.png)

*Figure 15. Left: completion during a 30 ms cue to half (dark) or a quarter (light) of A for `step9-byname.boo`,
`step9-big.boo` and `step9-big-disinh.boo`, seeds 1–3. Middle: C's answer to the first pulse after a 300 ms pause,
after a cue to A (green) and with no cue (grey), for `step9-big-disinh.boo` and `step9-big-relay.boo`, seeds 1–3.
Right: the learned exc → switch weights of `step9-relay-learned.boo` (seeds 1–3), and with four times faster
learning (seed 1): A → disB, B → disC and the mean of all other pairs. Dots are seeds, lines the means.*

### What it adds up to

- **Larger assemblies and the inhibitory engram combine.** Completion stays about twice step 9d's, and the chain is
  the cleanest so far: C answers pulse 2 after a half cue at 5–7× its background. That is the best network for the
  sequence tasks: `step9-big-disinh.boo`.
- **A hand-wired relay can carry the sequence over a pause at that size too,** but the effect is noisy with five
  trials.
- **Learning the relay needs more than the sequence layer's rule.** Cells that fire only at an onset give STDP too
  little to learn from. At the slow rate the relay learns the first link
  and not the second; at a faster rate it learns everything. The sequence layer gets around this because exc cells
  fire through the whole element.

Next:
- more trials per pause condition, so the relay's effect can be told from noise;
- a relay learned onto cells that fire for the whole element (for example a small group of exc cells per assembly
  that drives its switch), rather than onto the switches themselves;
- the next element's identity carried by the sequence layer itself, as now, with only the timing (hold through a
  pause) supplied by slow inhibition.

### How the step 9f figures were made

Training runs (245 s, seeds 1–3) of `step9-big-disinh.boo` on clocked inputs made with `SEQ_SIZE=120`, and of
`step9-relay-learned.boo` on the usual clocked inputs, both with the inhibitory background prefix `inh`, saving the
weights; then test runs on `make_seq_tests.py` inputs (full, half, quarter and pause, the last with
`SEQ_PAUSE_AFTER=1 SEQ_PAUSE_MS=300`), `step9-big-relay.boo` on `step9-big-disinh.boo`'s weights, and the control on
`step9-relay-learned.boo`'s weights without the `dis_seq` connections and synapse type. Then:

```
python3 code/step9e_figures.py table="big + engram:JSON:RUN1,..."
python3 code/step9e_figures.py completion="by name/half:JSON:RUN,...,big + engram/quarter:JSON:RUN,..." \
    relay="engram:PAUSE_JSON:RUN,...,+ relay:PAUSE_JSON:RUN,..." \
    switch="seed 1:WEIGHTS,seed 2:WEIGHTS,seed 3:WEIGHTS,4× faster:WEIGHTS" name=seq-9f
```

## Phase 1: honest measures

The review ([model-review.md](../../../../docs/reports/model-review.md), P26 and P27) found three problems with how
steps 9d–9f were measured:
- ratios of cue over no cue, whose denominators the manipulations themselves lowered;
- five trials per condition;
- parameters chosen on seeds 1–3, with no other seeds tested.

This section measures them again:
- **Differences, not ratios.** Each measure is the mean over cue-to-A trials minus the mean over no-cue trials, in the
  same run:
  - for completion, the uncued half of A's rate during the cue (Hz);
  - for the handover, B's answer to the first pulse and C's to the second (spikes per cell);
  - in the pause test, C's answer to the first pulse after the pause.
- **Seeds as the unit.** Each seed gives one value, averaged over its trials. The interval is a 95% confidence
  interval over seeds (Student's t). Two networks are compared seed by seed, on the same seeds.
- **20 trials per condition** for the half cue and the pause, 10 for the quarter and full cues. Each test file uses
  only cue-to-A and no-cue trials (`SEQ_KINDS=A,- SEQ_TESTS=20`).
- **Held-out seeds.** `step9-big.boo` (step 9e's best) and `step9-big-disinh.boo` (step 9f's) were retrained on
  seeds 1–6. No parameter was changed. Seeds 4–6 were never used to choose a parameter.
- **The fixed engine.** Phases 0 and 2 changed the engine under these networks:
  - the input that makes a cell fire is now depressed by STDP too;
  - the gate's `rules` mask keeps `istdp` running, as `ignores_modulation` did before.

  So all of these runs are new, made after those changes.

`code/honest_stats.py` computes the measures, and `code/phase1_figure.py` draws the figure.

![Phase 1: step 9's measures as cue − no-cue differences, six seeds](img/seq-phase1.png)

*Figure 16. Cue − no-cue differences, one dot per seed. Filled dots are seeds 1–3, on which the parameters were
chosen; hollow dots are the held-out seeds 4–6. The bars are means with 95% confidence intervals over the six seeds.
"big (9e)" is `step9-big.boo`, "big + engram" is `step9-big-disinh.boo`, and "+ relay" is `step9-big-relay.boo` on
`step9-big-disinh.boo`'s weights. All on the fixed engine.*

### The new runs (six seeds, fixed engine)

| Cue − no cue, mean [95% CI] over seeds 1–6 | `step9-big.boo` | `step9-big-disinh.boo` | Paired difference | Held out (4–6) |
| --- | --- | --- | --- | --- |
| Completion, half cue (Hz) | 27.7 [23.1, 32.3] | 18.3 [15.0, 21.5] | −9.4 [−12.8, −6.0] | −7.1 [−11.5, −2.7] |
| Completion, quarter cue (Hz) | 9.4 [6.2, 12.7] | 4.2 [1.6, 6.8] | −5.2 [−7.2, −3.3] | −4.6 [−9.0, −0.2] |
| B on pulse 1, half cue | 1.49 [1.38, 1.60] | 1.66 [1.34, 1.99] | +0.17 [−0.16, 0.51] | +0.19 [−0.39, 0.76] |
| C on pulse 2, half cue | 0.63 [0.56, 0.70] | 1.40 [0.96, 1.83] | +0.77 [0.38, 1.15] | +0.60 [−0.32, 1.52] |
| B on pulse 1, full cue | 2.19 [2.05, 2.32] | 2.47 [2.18, 2.76] | +0.28 [−0.07, 0.64] | +0.41 [0.09, 0.74] |
| C on pulse 2, full cue | 0.98 [0.88, 1.08] | 2.00 [1.56, 2.45] | +1.02 [0.53, 1.51] | +1.06 [0.79, 1.34] |
| Old ratio: completion, half cue | 0.45 [0.40, 0.49] | 0.32 [0.27, 0.36] | | |

| C after the 300 ms pause, cue − no cue | Seeds 1–6 | Held out (4–6) |
| --- | --- | --- |
| `step9-big-disinh.boo` | −0.17 [−0.25, −0.09] | −0.21 [−0.37, −0.05] |
| `step9-big-relay.boo` | +0.07 [−0.08, 0.22] | +0.01 [−0.45, 0.47] |
| Relay minus no relay, paired | +0.24 [0.15, 0.33] | +0.22 [−0.08, 0.52] |

- **Larger assemblies complete, and the result holds on new seeds.** `step9-big.boo` completes at 0.45 (0.39–0.51
  over six seeds), and at 0.42 on the held-out seeds, against step 9e's 0.48 on seeds 1–3. The uncued half fires
  28 Hz more after a half cue than with none.
- **The inhibitory engram costs completion and adds nothing to B's handover. What it adds is C's answer.** Compared
  seed by seed with `step9-big.boo`:
  - the engram lowers completion by 9 Hz for half cues and 5 Hz for quarter cues. Quarter-cue completion all but
    disappears with it: the old ratio is 0.05, and 0.01 on the held-out seeds;
  - B's extra answer to pulse 1 doesn't change measurably (+0.17 [−0.16, 0.51]);
  - C's extra answer to pulse 2 doubles: +0.77 spikes per cell for half cues and +1.02 for full cues. The full-cue
    gain holds on the held-out seeds (+1.06 [0.79, 1.34]).

  So the engram does make a two-step chain carry further. But "the chain is much cleaner, C at 5.1–7.1×" (step 9f)
  overstated it: on six seeds the ratio is 3.6 (1.8–5.3), against 2.2 for `step9-big.boo`. Here the rise is in the
  cued answer (1.66–2.37 against 1.07–1.26 spikes per cell); the no-cue answers are about the same.
- **The relay does not carry the cue over the pause.** Without the relay, a cue to A *lowers* C's answer after the
  pause, by 0.17 spikes per cell. The relay removes that loss, by +0.24 [0.15, 0.33] spikes per cell, seed by seed.
  But with it, C's answer after a cue to A is no larger than after no cue (+0.07 [−0.08, 0.22]; +0.01 on the held-out
  seeds). The relay raises C's answer whether or not A was cued (0.7–1.0 spikes per cell with no cue, against
  0.3–0.6 without it). The step 9f statement "C after a cue to A at 0.9–1.0 spikes per cell, against 0.1–0.3 without"
  is true, but the no-cue answers rose with it. The pause result does not hold at this size.

### The old runs, measured again (seeds 1–3, old engine, five trials)

The same measures on step 9d–9f's own recordings (`d/`, `e/`, `g/` in the step's scratch folders) show which earlier
statements depended on the ratio:
- **Step 9d.** "The handover ratio doubles" came only from the no-cue answer falling. B's extra answer to pulse 1
  after a full cue, `step9-disinh.boo` minus `step9-byname.boo`, is −0.05 [−0.35, 0.25]. Half-cue completion falls
  by 5.6 Hz [0.7, 10.6]. So the inhibitory engram on 80-cell assemblies makes the chain no stronger: it only makes the
  network quieter.
- **Step 9e.** The gain from larger assemblies is real in absolute terms. Against `step9-byname.boo`, seed by seed,
  the uncued half gains 24.8 Hz [8.0, 41.6] and B on pulse 1 gains 0.99 spikes per cell [0.83, 1.14]. The six-seed
  runs above confirm it.
- **The 80-cell relay (step 9e)** gave C a small, consistent extra answer after the pause: +0.31 spikes per cell
  [0.24, 0.37] over no cue, and +0.35 [0.28, 0.42] over the network without the relay. That was five trials on the
  old engine, and the 120-cell version above doesn't show it.
- **Step 9f.** At three seeds and five trials, nothing in step 9f's comparisons with step 9e was settled except the
  loss of completion (−11.7 Hz [−17.5, −6.0]). The six-seed runs settle C's answer (a gain) and the relay (no
  cue-specific gain).

### What it adds up to

- **Two results hold:**
  - larger assemblies complete;
  - a per-assembly inhibitory engram roughly doubles C's extra answer two elements on, at a cost to completion.
- **Two don't:**
  - the step 9d engram's "doubled handover" came only from the ratio;
  - the hand-wired relay doesn't carry a cued sequence over a pause at 120 cells. It raises the next assembly's
    excitability whatever the cue.
- **Ratios mislead here.** Every manipulation that adds inhibition lowers the no-cue answers. So a ratio rises even
  when the cued answer stays the same or falls. From here on the notes report differences, with seeds as the unit.

### How the phase 1 figures were made

Tests from `code/make_seq_tests.py` with `SEQ_SIZE=120 SEQ_GAP_MS=100 SEQ_CUE_MS=30 SEQ_PULSE_OFFSET_MS=100
SEQ_PULSE_HZ=120 SEQ_KINDS=A,-`:
- `SEQ_TESTS=20 SEQ_CUE_FRACTION=0.5` (half cue);
- `SEQ_TESTS=10 SEQ_CUE_FRACTION=0.25` (quarter cue);
- `SEQ_TESTS=10` (full cue);
- `SEQ_TESTS=20 SEQ_PAUSE_AFTER=1 SEQ_PAUSE_MS=300` (pause).

All four use the inhibitory background prefix `inh`. The networks were trained for 245 s on seeds 1–6 on the clocked
`SEQ_SIZE=120` inputs (`--save-weights`), then tested with `--load-weights` on the same seed. Then:

```
python3 code/honest_stats.py "big:JSON:RUN_S1,...,big:JSON:RUN_S6,big-disinh:JSON:RUN_S1,..." \
    "compare=big-disinh vs big" csv=half.csv
python3 code/phase1_figure.py "half.csv:dA-:Completion (half cue):Hz" "half.csv:dB1:B on pulse 1 (half cue)" \
    "full.csv:dC2:C on pulse 2 (full cue)" "pause.csv:dC2:C after a 300 ms pause"
```

## Clock robustness (P8, P9)

The review flagged the clocked chain (steps 9b–9f) as built on a coincidence that the experimenter sets up: the
sequence layer's delay (100 ms), the spacing between trained elements, and the period of the readout pulses all match.
It asked for two controls:
- train with jittered spacing (P8);
- test with pulses off the 100 ms period (P9).

If the handover survives, the clock is a mechanism. If it vanishes, the chain is a demonstration of one matched
timing.

The network is `step9-big`, trained for 245 s as in phase 1. "Spacing" is the gap between one 30 ms element's end
and the next one's start (`SEQ_GAP_MS`), so the trained elements start 130 ms apart. The test is phase 1's full cue,
10 cue and 10 no-cue trials. The conditions:
- **Off-period tests** (P9): the phase 1 weights (seeds 1–6) are tested with pulses every 70 ms or every 130 ms,
  with the first pulse 70 or 130 ms after the cue's start, instead of 100.
- **Training variants** (P8, seeds 1–3), each tested at the usual 100 ms:
  - spacing drawn uniformly from 50–150 ms for every gap of every presentation (`SEQ_GAP_JITTER_MS=50`; the same draws
    on every seed);
  - a fixed spacing of 60 ms;
  - a fixed spacing of 140 ms.

![Clock robustness](img/clock-robustness.png)

*B's extra answer to the first pulse (left) and C's to the second (right), cue − no cue, one dot per seed, with
the mean and its 95% interval over seeds. Each label is the training spacing, then the test's pulse period, in
ms. The first column is phase 1's `big`.*

| Training spacing · test period (ms) | Seeds | dB1 | dC2 | dB1 − baseline (paired) | dC2 − baseline (paired) |
| --- | --- | --- | --- | --- | --- |
| 100 · 100 (baseline) | 1–6 | 2.19 [2.05, 2.32] | 0.98 [0.88, 1.08] | | |
| 100 · 70 | 1–6 | 0.94 [0.86, 1.03] | −0.01 [−0.11, 0.09] | −1.24 [−1.33, −1.16] | −1.00 [−1.08, −0.91] |
| 100 · 130 | 1–6 | 0.56 [0.42, 0.71] | 0.04 [−0.09, 0.17] | −1.62 [−1.86, −1.39] | −0.94 [−1.08, −0.81] |
| 50–150 · 100 | 1–3 | 0.51 [−0.15, 1.17] | 0.08 [−0.07, 0.24] | −1.73 [−2.71, −0.74] | −0.89 [−1.08, −0.69] |
| 60 · 100 | 1–3 | −0.08 [−0.25, 0.09] | −0.00 [−0.10, 0.09] | −2.31 [−2.50, −2.13] | −0.97 [−1.28, −0.66] |
| 140 · 100 | 1–3 | 1.59 [1.02, 2.15] | 0.68 [0.18, 1.18] | −0.65 [−1.53, 0.23] | −0.29 [−0.68, 0.10] |

The training variants are paired with the baseline's seeds 1–3, where dB1 is 2.23 and dC2 is 0.97. The cue itself
works the same in every condition: A's cued cells fire 73–75 Hz above no cue.

### What it shows

- **Off the period, the handover is gone.** With pulses every 70 or 130 ms, B still answers the first pulse a little
  (0.9 and 0.6 extra spikes per cell, against 2.2), but C no longer answers the second at all. The chain doesn't
  move two steps at any period but the one it was built for.
- **Jittered training doesn't learn a chain.** With the spacing drawn from 50–150 ms, B's answer is a quarter of the
  baseline's on average, and varies from seed to seed (0.22–0.75). C's is indistinguishable from zero.
- **The timing has to be causal, through the delay.** A's spikes in its 30 ms element reach B 100–130 ms after A
  starts.
  - With a 100 ms spacing, B starts at 130 ms, just after they arrive.
  - With 140 ms, B starts at 170 ms, 40–70 ms after: weaker, but still before B fires, so the link is learned. On the
    paired comparison it is not clearly below the baseline (dB1 −0.65 [−1.53, 0.23]), but on three seeds only.
  - With 60 ms, B starts at 90 ms and is over by 120, so A's spikes arrive during or after B's. The sequence rule
    sees B before A and learns nothing in that direction (dB1 −0.08).
  - Jitter mixes the two cases, so the links partly cancel.

So the clocked chain is a demonstration of one matched timing, as the review suspected, not a timing mechanism. The
order it stores is real: it is learned by a causal rule through a fixed delay. But replay works only when the
readout's period equals that delay, and learning only when the training spacing is at least the delay minus the
element.

A real mechanism would carry its own timing:
- a slow current that holds the next element's input up for as long as the gap (step 9c's NMDA-like layer was a
  start);
- or delays spread over a range, from which learning picks those that match the spacing (polychronization).

Either is engine work beyond the review's cheap controls. The review lists it as a follow-on.

### How the clock figures were made

The training inputs are from `code/make_inputs.py` with `SEQ_SIZE=120` and one of:
- `SEQ_GAP_MS=100 SEQ_GAP_JITTER_MS=50`;
- `SEQ_GAP_MS=60`;
- `SEQ_GAP_MS=140`.

Each was trained for 245 s with `--save-weights`, then tested on phase 1's full-cue file. The off-period tests are
from `code/make_seq_tests.py` with phase 1's full-cue settings and both `SEQ_PULSE_OFFSET_MS` (the first pulse)
and `SEQ_PULSE_EVERY_MS` (the period) set to 70 or 130. They were run on the phase 1 `big` weights. Then:

```
python3 code/honest_stats.py "big:JSON:RUN_S1,...,p70:JSON70:RUN_S1,...,big3:JSON:RUN_S1,...,jit:JSON:RUN_S1,..." \
    "compare=p70 vs big,p130 vs big,jit vs big3,gap60 vs big3,gap140 vs big3" csv=clock.csv
python3 code/phase1_figure.py name=clock-robustness "clock.csv:dB1:B on pulse 1 (full cue)" "clock.csv:dC2:C on pulse 2 (full cue)"
```

## Phase 4: the core rebuilt on the principled models

The review ([model-review.md](../../../../docs/reports/model-review.md)) asked for the core to be rebuilt on the
engine's new models, with learning always on, no gate, and caps only as safety bounds, on seeds 1–5. That network is
`../engram-core/core.boo`:
- the step 1 network (1000 exc, 250 inh, p = 0.1);
- `defaults=cortical`;
- real potentials, with excitatory and inhibitory reversal potentials;
- E→E: the triplet rule (Pfister & Gerstner 2006), always on, with multiplicative normalization of each cell's
  incoming E→E weights. The limit is 10 mV;
- I→E: `istdp` toward 5 Hz.

It has no gate neuron, no assembly-specific wiring, and no homeostasis standing in for adaptation. Its input files
are `engram-core`'s `core-*.inputs.toml` files. They are the step 2, 5 and 7 protocols without the gate's source, so learning
runs through encoding, background and recall alike.

Getting there took one change from `test-data/examples/cortical-ei.boo`. The triplet rule's sliding depression
(`homeostatic_rate`, the $(\bar\nu/\rho_0)^2$ factor) was dropped. With a 2 s averaging window it rose as soon as an
assembly was driven and blocked its learning; a 30 s window learned nothing either. Normalization holds each cell's
total input instead. With it, the weight limit (3 mV in the example) became the operating point, so it was raised to
10 mV. A handful of synapses reach it: 3 of 100,246 after the three-assembly protocol, 11 after 10 minutes. The
assembly means stay at 2–4 mV, set by normalization.

### Step 2: one assembly

`core-encode-and-recall` (50 s): A encoded for 20 s, then cues to 10–80% of A. Seeds 1–5.

| Seed | Within A | Into A / out of A | Rest | Uncued A, 0–25 ms, after a 10% / 40% / 80% cue | Idle A / rest (Hz) | χ (exc) |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 3.25 | 0.033 / 0.11 | 0.32 | 0.45 / 2.12 / 2.62 | 6.2 / 5.7 | 0.057 |
| 2 | 3.27 | 0.045 / 0.09 | 0.32 | 0.85 / 2.09 / 2.62 | 7.3 / 5.7 | 0.059 |
| 3 | 3.25 | 0.034 / 0.10 | 0.32 | 0.68 / 1.83 / 2.66 | 5.4 / 5.8 | 0.056 |
| 4 | 3.13 | 0.039 / 0.13 | 0.31 | 0.41 / 1.80 / 2.51 | 4.4 / 5.8 | 0.054 |
| 5 | 3.46 | 0.042 / 0.11 | 0.32 | 0.45 / 1.91 / 2.53 | 7.0 / 5.6 | 0.059 |

(Weights in mV, from 0.30. Extra spikes per uncued cell after the cue, minus baseline. Idle: 20–25 s.)

- **Recall is stronger than in the gated network, on every seed.** An 80% cue adds 2.5–2.7 spikes per uncued cell,
  against 1.1–1.5 in step 4. A 10% cue adds 0.4–0.9, against 0.2. Bursts still end by themselves: the 50–150 ms
  response is small, and A doesn't latch on.
- **Normalization, not a cap, sets the assembly's strength.** A's internal synapses rise tenfold, and the inputs into A
  from the rest fall from 0.30 to about 0.04 mV. Every cell keeps its total. The rest of the network doesn't change.
- **The network stays asynchronous** (χ 0.054–0.059), and A idles at 4–7 Hz with no gate to stop it learning.

### Step 5: three assemblies

`core-three-assemblies` (95 s): A, B, C encoded in turn (B and C share 20 cells, exc-140 to exc-159), then cues to
half of each. Here B and C are their own cells only (B 80–139, C 160–219). Cross-talk is in extra spikes per uncued
cell, 0–25 ms after a cue to half of the assembly.

| Seed | Within A / B / C | B→C / C→B | A↔B, A↔C | Cue A: A / B, C | Cue B: B / C | Cue C: B / C | Idle A / B / C / rest (Hz) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 3.42 / 2.33 / 2.76 | 1.21 / 1.51 | ≤ 0.01 | 2.34 / −0.04 | 0.54 / 0.51 | 1.03 / 1.27 | 13.2 / 2.8 / 3.2 / 5.7 |
| 2 | 3.46 / 2.38 / 2.62 | 1.17 / 1.28 | ≤ 0.01 | 2.43 / −0.07 | 0.56 / 0.36 | 0.71 / 1.03 | 12.0 / 3.2 / 3.3 / 5.8 |
| 3 | 3.45 / 2.41 / 2.79 | 1.21 / 1.39 | ≤ 0.01 | 2.17 / −0.05 | 0.32 / 0.24 | 0.96 / 1.37 | 12.2 / 2.9 / 3.4 / 5.9 |
| 4 | 3.32 / 2.04 / 2.66 | 1.34 / 1.65 | ≤ 0.01 | 2.27 / −0.04 | 0.44 / 0.43 | 0.86 / 1.16 | 7.3 / 3.2 / 3.7 / 6.1 |
| 5 | 3.63 / 2.32 / 2.67 | 1.15 / 1.44 | ≤ 0.01 | 2.03 / −0.05 | 0.52 / 0.42 | 1.00 / 1.37 | 12.2 / 3.3 / 3.3 / 5.7 |

- **A is fully separate.** The weights between A and B or C are 0.00–0.01 mV, against 0.26–0.43 in the gated network
  of step 5. A cue to A slightly *suppresses* B and C. A's own recall (2.0–2.4) is four to eight times the gated
  network's (0.28–0.59).
- **B and C merge.** B's and C's own cells grow 1.1–1.7 mV synapses onto each other. A cue to half of C recalls B at
  69–81% of C, and a cue to B recalls C at 64–98% of B. In the gated network the cross-talk between them was
  0.10–0.24. The shared cells are the bridge: they end up 3 mV onto B. While C is encoded, they drive B along with C,
  and with learning always on, B and C bind.
- **A idles high** (7–13 Hz, against 3 Hz for B and C). It was encoded first and reactivates by itself (see the charts
  below).

### Step 7: continual learning

`core-continual-310` and `core-continual-610`: the step 5 encoding, then background only until the cues at the end
(at 280 s and at 580 s). Learning stays on throughout. Means over seeds 1–5, with the range:

| t (s) | Within A / B / C | B→C / C→B | Rest → A, B, C | Rest → rest | Cue A: A | Cue B: B / C | Cue C: B / C | Idle A / B / C / rest (Hz) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 95 | 3.46 / 2.30 / 2.70 | 1.22 / 1.45 | 0.02–0.03 | 0.35 | 2.25 (2.03–2.43) | 0.48 / 0.39 | 0.91 / 1.24 | 11.4 / 3.1 / 3.4 / 5.9 (60–65 s) |
| 310 | 3.64 / 2.47 / 2.93 | 1.19 / 1.44 | 0.00–0.01 | 0.36 | 2.42 (2.34–2.53) | 0.83 / 0.70 | 1.34 / 1.66 | 7.0 / 4.9 / 5.3 / 6.0 (270–280 s) |
| 610 | 3.66 / 2.44 / 3.14 | 0.92 / 1.37 | 0.00–0.01 | 0.37 | 2.39 (2.32–2.54) | 0.55 / 0.32 | 1.49 / 1.86 | 6.1 / 5.8 / 6.1 / 6.0 (570–580 s) |

- **Stable for 10 minutes on every seed.** The assemblies' own weights creep up (A 3.5 → 3.7 mV, C 2.7 → 3.1). A stays
  fully separate. Recall at 580 s is as strong as at 65 s. Idle rates converge to 5–7 Hz, and χ stays at 0.07–0.08.
  Nothing runs away, as it did in step 7 without normalization.
- **The B–C link doesn't grow.** B→C eases from 1.2 to 0.9 mV over 10 minutes, and a cue to B recalls less of C (0.32
  at 580 s). C→B holds at about 1.4, so a cue to C still recalls B. The merge becomes one-way rather than undone.
- **Normalization takes everything from the rest.** The inputs from the rest of the network onto the assemblies fall
  to 0.00–0.01 mV: an assembly cell's whole E→E budget goes to its own assembly. That is what keeps the assemblies
  apart. But the assemblies are now deaf to the rest of the network, which may matter for linking (step 6), where new
  memories must attach to old ones.

### The large-scale charts on the core

The run page's new charts (activity, synchrony per assembly, and the learning matrix,
`views/assemblies.view.toml`), on `../engram-core/core.boo` with `core-three-assemblies`, seed 1. Snapshots at 19 s
(end of A's encoding) and 64 s (after C's).

![Learning matrix at 19 s: A→A strengthens while every input into A weakens](img/phase4-learning-19s.png)

![Synchrony at 19 s: A's χ climbs from 0.45 to 0.8 over its encoding](img/phase4-synchrony-19s.png)

![Learning matrix at 64 s: B→C and C→B strengthen while C is encoded](img/phase4-learning-64s.png)

![Synchrony at 64 s: B's χ rises with C's on every C pulse; A reactivates by itself after encoding](img/phase4-synchrony-64s.png)

![Activity at 46–65 s: C's encoding, then A's spontaneous reactivations, and brief network-wide events](img/phase4-activity-64s.png)

They show what the end-of-run numbers can't:
- **Normalization at work, live.** At 19 s A→A is strongly red while B→A, C→A and exc→A turn blue. The inputs into A
  give up what A's own synapses gain, from the first encoding pulse.
- **Binding, as χ.** A's χ climbs from about 0.45 to 0.8 over its ten encoding pulses, tracking its weights.
- **When and how B and C merge.** B→C and C→B turn red during C's encoding (40–60 s), and on each C pulse B's χ rises
  with C's. Stimulating C co-activates B through the shared cells. That is the merge as it happens.
- **A replays by itself.** After encoding, A's χ jumps to about 0.6 at 61 s and 64 s, and A's rows light up in the
  activity map: spontaneous reactivations, which also explain A's high idle rate.
- **Brief network-wide events.** Every few seconds a thin bright column crosses every row of the activity map. These
  are short population bursts, and a mean χ of 0.07 hides them.

### What it means

The principled core does what steps 2–7 did, without the gate, the cap or homeostasis as adaptation, and on five
seeds:
- recall is two to eight times stronger, depending on the test;
- an assembly with no shared cells is completely separate;
- continual learning is stable for 10 minutes.

What it doesn't do is keep two assemblies that share a quarter of their cells apart. The gated network could, because
learning stopped between encodings. Here it never stops. Options:
- assembly-specific inhibition that is learned (plastic E→I with `istdp`, the follow-on in the review);
- a slower or weaker triplet term, so co-activation through 20 cells isn't enough to bind;
- encoding B and C further apart in time.

Normalization's side effect, assemblies cut off from the rest of the network, is the next thing to watch in step 6
and beyond.

## Open issues

- **The clocked chain only works at its trained timing** ([Clock robustness](#clock-robustness-p8-p9)). Off the
  100 ms period, C doesn't answer. With jittered or too-short training spacing, no chain is learned. Sequences need
  timing the network carries itself: spread delays with selection, or slow currents.
- **Overlapping assemblies merge on the core** (phase 4). With learning always on, B and C, which share 20 cells,
  bind while C is encoded, and stay bound (C → B) for 10 minutes. Learned assembly-specific inhibition, a weaker
  triplet term, or more time between encodings are the candidates.
- **On the core, normalization cuts the assemblies off from the rest** (inputs from the rest fall to about 0.01 mV).
  That keeps them apart, but may stop new memories from linking to old ones (step 6).
- **Recall is weak.** In the current network an 80% cue adds about 0.7 spikes per uncued cell, and a cue to half of
  one of three assemblies 0.3–0.6. Stronger recall needs stronger assemblies, which brings back the binding. Options:
  denser connections within an assembly, a faster `istdp` only between encodings, or learned excitation onto the
  inhibitory cells (E→I is fixed now). Excitability (step 6) strengthens recall but brings back merging.
- **Normalization costs recall strength.** With `normalize=true`, continual learning is stable (step 7), but
  encoding takes the assembly cells' other inputs away, so the assemblies end weaker (1.2–1.6 mV instead of 1.6–1.7)
  and recall is weaker too. A larger cap or more synapses per assembly might get it back.
- **A slow rise in rate.** Over 10 minutes all exc cells drift from 4–5 Hz toward 5.7 Hz, with or without
  normalization: the network settling toward `istdp`'s 5 Hz target, or something slower. Not followed up.
- **Linking and separation pull against each other.** Excitability links memories encoded close in time, but also
  binds every assembly to the next one encoded. A network that does both needs something that tells "close in time"
  from "next": for example excitability that decays faster than the time between unrelated memories, or `istdp`
  strong enough to hold primed cells down only once they are well above the target.
- **Encoded assemblies still idle a little high** (6–9 Hz against the 5 Hz target and the 4.5 Hz background); the
  step 4 network's A idled at 14–18 Hz with about one spontaneous ignition per second.
- **Completion is graded.** A sharper, more attractor-like completion would need denser connections within an
  assembly. In cortex that comes from cells that are connected already being recruited together. Here it could come
  from allocation by excitability (step 6), or from larger assemblies.
- **Weight recordings are large** (about 1 GB per 50 s, and about 9 GB for a 125 s run with the fast layer);
  `code/run.sh` deletes them after the analysis unless `KEEP_WEIGHTS=1`, and `spikes run --no-weights` doesn't
  record them at all. A single-shard run also used to buffer every event of the run in memory (one window for the
  whole run); the runtime now caps a window at 10 ms (`RuntimeConfig::max_window`). Runs were also slow (0.2–0.6× real time) until the `spikes-app` session found that the engine
  kept every modulator release for 60 s while the gate released `consolidate` at up to 100 Hz. With its fix (commit
  02fed28) runs take 2–6× real time: about 30 s for the 95 s three-assembly protocol.
- **The workspace test `the_sample_projects_resolve_as_recorded`** (`crates/spikes-session/tests/input_file.rs`) wants
  a golden file for every sample project's input files (`UPDATE_GOLDEN=1` writes them). `engram-ei`'s are all there;
  the test fails anyway, on last-digit float differences in the `ring-even-spaced` golden files, which predate this
  project.

## Files

| File | What |
| --- | --- |
| `network.boo` | The current network: learning on E→E (cap 1.8 mV), the `consolidate` gate, `istdp` on I→E |
| `variants/step1-baseline.boo` | The step 1 network: no learning, no gate. Not listed in the project; run it on a baseline made with `NO_GATE=1 ONLY=baseline OUT=DIR code/make_inputs.py` |
| `../engram-core/core.boo`, `../engram-core/core-*.inputs.toml` | Phase 4's core: the step 1 network on the principled models (cortical defaults, reversal potentials, triplet E→E with normalization, `istdp`), always learning, no gate; with the step 2, 5 and 7 protocols without the gate |
| `variants/step4-one-assembly.boo` | The step 2–4 network: cap 2.5 mV, no `istdp` |
| `variants/step6-excitability.boo` | `network.boo` plus LTP-IE excitability (0.02 mV, 10 s), for the link protocols |
| `variants/step7-normalize.boo` | `network.boo` with synaptic normalization on E→E, for continual learning (step 7) |
| `variants/step7-decay.boo` | `network.boo` with E→E weights decaying toward 0.2 mV (300 s), for the continual protocols |
| `../engram-working-memory/step8-*.boo` (`fast` and `compete` in its `command-line/`) | Step 8's working-memory networks: `silent`, `persistent`, `hold`, `fast`, `compete`, `gated`, and the best, `forget` (a fast E→E layer gated to the cues, an anti-Hebbian I→E layer, both wiped between trials) |
| `../engram-sequences-compressed/step9-seq.boo`, `../engram-sequences-compressed/command-line/step9-split.boo`, `../engram-sequences-compressed/step9-replay.boo`, `../engram-sequences/step9-clock.boo` | `network.boo` plus a sequence layer (`ee_seq`, `stdp_seq`) for step 9; `split` gates the slow and sequence layers apart; `replay` adds adaptation to the exc cells; `clock` delays the sequence layer by the pulse period |
| `../engram-sequences/command-line/step9-clock-gain.boo`, `../engram-sequences/step9-dense.boo`, `../engram-sequences-compressed/step9-slow.boo`, `../engram-sequences/step9-pools.boo`, `../engram-sequences/step9-anti.boo`, `../engram-sequences/step9-inh.boo`, `../engram-sequences/command-line/step9-wm.boo` | Step 9b: the clocked chain with a replay gain (test runs only), denser assemblies, a slow current on the sequence layer (from `step9-replay.boo`), inhibitory pools per assembly, step 8's anti-Hebbian layer, the same layer fixed (control), and step 8's fast and anti layers together |
| `../engram-sequences/step9-clock-combo.boo`, `../engram-sequences-compressed/step9-combo.boo`, `../engram-sequences-compressed/command-line/step9-combo-split.boo`, `../engram-sequences/step9-nmda.boo` | Step 9c: denser assemblies and more inhibition on the clocked chain (the best so far), the same with the slow current instead of the delay (and with the layers gated apart), and with NMDA-like (gated, slow) connections within each assembly |
| `../engram-sequences/step9-byname.boo`, `../engram-sequences/step9-disinh.boo` | Step 9d: `step9-clock-combo.boo` wired by name, and the same with an inhibitory engram (`inhA`–`inhC`) and VIP-like disinhibitory cells (`disA`–`disC`) per assembly |
| `../engram-sequences-large/step9-big.boo`, `../engram-sequences/step9-denser.boo`, `../engram-sequences/command-line/step9-relay.boo`, `../engram-sequences-compressed/command-line/step9-slowgap.boo` | Step 9e: `step9-byname.boo` with 120-cell assemblies (inputs with `SEQ_SIZE=120`) and with twice the `ee_dense` probability; `step9-disinh.boo` plus a hand-wired slow relay from each element's dis cells to the next one's inhibition (test runs only); `step9-combo.boo` with a 100 ms STDP window on the sequence layer (inputs with `SEQ_GAP_MS=70`) |
| `../engram-sequences-large/step9-big-disinh.boo`, `../engram-sequences-large/command-line/step9-big-relay.boo`, `../engram-sequences/step9-relay-learned.boo` | Step 9f: `step9-disinh.boo` with 120-cell assemblies, the same with the hand-wired relay (test runs only), and `step9-disinh.boo` with a relay learned onto the switch cells (`dis_seq`) and a slow self-release |
| `baseline.inputs.toml` | Background only, learning off (step 1's statistics with the current network) |
| `encode-and-recall.inputs.toml` | Encode A for 20 s, then cue 10–80% of it (steps 2–4) |
| `control.inputs.toml` | The same, learning off throughout |
| `three-assemblies.inputs.toml` | Encode A, B and C (B and C share 20 cells), then cue each (step 5) |
| `link-short.inputs.toml`, `link-long.inputs.toml` | Encode A and B (random pools of 200) 2 s or 60 s apart, then cue each (step 6) |
| `continual-310.inputs.toml`, `continual-610.inputs.toml`, `continual-rehearse.inputs.toml` | The three assemblies with learning always on, 310 s or 610 s, the last with rehearsal (step 7) |
| `../engram-working-memory/wm-*.inputs.toml` | Working memory: cue, delay and readout; with a distractor; three items (step 8). Trials in `../engram-working-memory/code/wm*.json` |
| `../engram-sequences-compressed/seq-learn.inputs.toml` | Encode A, B and C, train the order A, B, C (compressed: 30 ms each), and cue each before and after (step 9). Tests in `../engram-sequences-compressed/code/seq.json` |
| `../engram-sequences-compressed/seq-replay.inputs.toml`; with the clocked settings, `../engram-sequences/seq-replay.inputs.toml` and (120 cells) `../engram-sequences-large/seq-replay.inputs.toml` | As `seq-learn`, but each test is a cue and then 6 weak pulses to every exc cell, 100 ms apart, with pulse-only tests as the control (step 9). Tests in each project's `code/seq-replay.json` |
| `code/pools.json` | The step 6 pools, cues and timing (written by `make_inputs.py`) |
| `code/make_all_inputs.sh` | Writes the input files of this project and the ones split from it, each with its settings |
| `code/make_inputs.py` | Writes the input files; edit it rather than the files (`WM_*` and `SEQ_*` environment variables give the variants) |
| `code/run.sh` | Runs a protocol from the command line and prints its statistics |
| `code/baseline_stats.py`, `code/assembly_stats.py`, `code/recall_stats.py`, `code/crosstalk_stats.py`, `code/link_stats.py`, `code/wm_stats.py`, `code/seq_stats.py` | The analyses |
| `code/step89_figures.py` | Draws the step 8 and 9 figures in `docs/img/` (`wm-forget`, `seq-*`) from recordings; see [How the figures were made](#how-the-figures-were-made) |
| `code/make_seq_tests.py` | Writes test-only input files for networks with loaded weights (`--load-weights`), step 9b |
| `code/seq_weights.py` | Mean learned E→E weights between the assemblies, per connection, from a saved weights file (step 9c) |
| `code/step9b_figures.py` | Draws the step 9b figures (`seq-partial`, `seq-variants`, `seq-slow-timing`, `seq-pause`) |
| `code/step9d_figures.py` | Prints the step 9d table and draws `seq-disinh` |
| `code/step9e_figures.py` | Prints the step 9e and 9f tables and draws `seq-9e` and `seq-9f` |
| `code/honest_stats.py` | Step 9 measures as cue − no-cue differences, with confidence intervals over seeds and paired comparisons (phase 1) |
| `code/phase1_figure.py` | Draws `seq-phase1` from `honest_stats.py`'s CSV files |
| `code/diagrams.py` | Draws the figures in `docs/img/` from a recording of `encode-and-recall` (with weights) and one of `control` (and, for `istdp.md`, two of `three-assemblies`) |
| `docs/background.md` | The ideas behind the design |
| `docs/realism.md` | How biologically realistic each change is, steps 1–9f |
| `docs/istdp.md` | The inhibitory plasticity rule, `istdp`: how it works and how it helps this network |

## How it was measured

`code/run.sh INPUTS RECORD_DIR [SEED]` runs the network with the CLI (`spikes run --record`, 4 shards) and analyses the
recording with pyarrow. The baseline runs 30 s; the other protocols 50 s.

`code/baseline_stats.py` reports, per population:

- the mean firing rate and its spread across cells, and the share of silent cells
- the mean CV of each cell's inter-spike intervals (cells with at least 5 spikes)
- synchrony: Golomb's χ, with each spike train smoothed by a 5 ms exponential kernel on a 1 ms grid. 0 is
  asynchronous, 1 fully synchronous, and independent cells give about $1/\sqrt{N}$. An earlier version used the variance of
  the population spike count in 5 ms bins divided by its mean; [background.md](background.md#measuring-synchrony)
  explains the change

The first second is left out.

`code/assembly_stats.py` reconstructs every E→E weight at chosen times from `synapses.arrow` (the starting weights)
and `weights.arrows` (every change), and averages them by class: within each assembly, into it, out of it, and among
the other cells. It also reports each group's firing rate and the exc χ in chosen windows.

The figures in [The network at a glance](#the-network-at-a-glance) and the next two sections are drawn by
`code/diagrams.py` from seed 1 recordings: `KEEP_WEIGHTS=1 code/run.sh encode-and-recall.inputs.toml REC 1`,
`code/run.sh control.inputs.toml CTL 1`, then `python3 code/diagrams.py REC CTL`.

`code/recall_stats.py` lines up the spikes around every cue kick. For the cued cells, the uncued cells of the
assembly and the other exc cells, it counts spikes per cell in 0–25, 25–50 and 50–150 ms after the kick and subtracts
what the cells' own rate in the 100 ms before the kick would give.
