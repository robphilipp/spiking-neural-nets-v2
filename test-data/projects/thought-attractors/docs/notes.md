# Thought attractors

A chaotic spiking network that wanders from attractor to attractor on its own: a model of spontaneous thought. Each
attractor is one of eight excitatory clusters firing hard while the rest are held down. A cluster holds for about a
second, tires and lets go, and the irregular activity of the whole network decides which cluster takes over next.
Readout cells turn the sequence into an output signal. A short cue to one cluster redirects the sequence, and the
network then wanders on.

![Spontaneous wandering](figures/wander.png)

*Seed 1, the first 30 s of `wander`. Top: 10 cells from each cluster. Middle: the readout cells' rate, one line per
cluster. Bottom: the decoded thought.*

## Contents

1. [Design](#design)
2. [Running it](#running-it)
3. [Results](#results)
4. [What a realistic dwell distribution looks like](#what-a-realistic-dwell-distribution-looks-like)
5. [What worked, and why](#what-worked-and-why)
6. [What did not work, and why](#what-did-not-work-and-why)
   - [Tuning depression toward the target](#tuning-depression-toward-the-target)
   - [Facilitating synapses](#facilitating-synapses-thoughts-with-a-long-tail)
   - [Is there timing in a thought?](#is-there-timing-in-a-thought)
7. [How realistic is it](#how-realistic-is-it)
8. [Next steps](#next-steps)
9. [Reproducing](#reproducing)

## Design

The network is the clustered balanced network of Litwin-Kumar & Doiron (2012) and Mazzucato et al. (2015), cut
down to a size that runs fast. Shared inhibition and spike-frequency adaptation turn the clusters into a "winnerless"
sequence of states in the style of Rabinovich et al. (2008). Every cell uses the cortical defaults: a 20 ms membrane,
real reversal potentials (E_exc = 0 mV, E_inh = -75 mV), a threshold of -50 mV and a reset to -65 mV.

| Part | What | Value (`code/make_network.py`) |
| --- | --- | --- |
| clusters c0-c7 | excitatory, 50 cells each | `K=8`, `CLUSTER=50` |
| rest | excitatory, in no cluster | `REST=200` |
| inh | inhibitory, shared by all | `INH=150`, 10 ms decay, 1 ms refractory |
| within a cluster | dense, slow: an NMDA-like current | p = 0.5, 2 mV, 50 ms (`P_IN`, `W_IN`, `NMDA_MS`) |
| every other E → E | sparse, fast | p = 0.1, 0.3 mV (`P_EE`, `W_EE`) |
| E → I, I → E, I → I | dense, fast | p = 0.3 / 0.4 / 0.3; 0.6 / 1.5 / 1.5 mV |
| adaptation | each spike raises an excitatory cell's threshold | 0.2 mV, fading over 800 ms (`ADAPT_MV`, `ADAPT_MS`) |
| readouts out0-out7 | 5 cells per cluster, no background | every cell of cluster k → out k, 0.5 mV, 10 ms decay |
| background | Poisson input to every E and I cell | 1000 Hz × 0.8 mV (`BG_HZ`, `BG_MV`, `BG_INH_MV`) |
| links (`network-linked.boo` only) | cluster k → cluster k+3 (mod 8) | p = 0.5, 0.02 mV, 50 ms (`P_LINK`, `W_LINK`) |

Weights are the jump at rest. The reversal potentials scale each one by its driving force.

**How it works.**

- *Holding.* Fifty cells that excite each other densely through a slow current can keep each other firing at
  120-140 Hz. The slow current carries the activity across the gaps between spikes, so a cluster that has taken over
  holds itself up.
- *One at a time.* A holding cluster drives the shared inhibitory pool, which holds every other cluster near silence
  (under 3 Hz).
- *Tiring.* Each spike raises the cell's threshold by 0.2 mV, and the rise fades over 800 ms. A cluster firing at
  130 Hz therefore climbs about 20 mV over a second. Its rate falls to about 50 Hz, recurrence can no longer hold
  it, and it lets go: dwells are about 1.2 s long.
- *Choosing the next thought.* When the holder lets go, the clusters that rested longest have the lowest thresholds.
  Among them, chance decides: whichever cluster happens to get a little more input from the irregular background
  and the sparse cross-connections in those few milliseconds. That moment of choice is where the network's chaos
  turns into a different sequence.
- *Readout.* Each readout cell gets a 0.5 mV input from every cell in its cluster and has no background. Only a
  cluster firing together at a high rate can drive it, so the readout is silent (exactly 0 Hz in every run) except
  while its cluster holds.

**The train of thought.** `network-linked.boo` adds weak slow links from each cluster to the cluster three places
on: 0 → 3 → 6 → 1 → 4 → 7 → 2 → 5 → 0. They bias the choice at each handover without forcing it.

### The decoder

`code/states.py` decodes the thought in 50 ms bins.

1. In each bin it takes each cluster's rate in Hz per cell, from the cluster cells (`--from cluster`, used for every
   number below) or from the readout cells (`--from readout`, the default).
2. The bin's state is the top cluster if it is above 15 Hz (20 Hz for readouts) and at least twice the runner-up.
   Otherwise the state is quiet (`-`) or unclear (`?`).
3. Runs shorter than 100 ms are dropped, and neighbours that are then the same cluster are merged into one dwell.
4. Transitions count one cluster's dwell followed by another's, skipping quiet or unclear stretches in between.

The two sources agree closely. Over seeds 1-5 the readout gives the same thought in 90% of the bins where the
cluster decoder sees one, and the same sequence apart from 2-4 brief extra thoughts per 120 s (sequence match
0.96-0.98).

## Running it

| Input file | What it shows |
| --- | --- |
| `wander.inputs.toml` | background only: spontaneous wandering |
| `cued.inputs.toml` | a 50 ms cue (1000 Hz × 1 mV per cell) to cluster 5, 2, 7, 0, 3, 6, 1, 4 at 2, 4.5, 7, ... 19.5 s |
| `perturb.inputs.toml` | wander, plus one 20 mV input spike to cell c3-7 at 1.25 s: one extra spike |

In the app, open the project and play any input with the **Thoughts** view. It shows the readout raster (a band of
colour per thought), every cluster, the rate per cluster and an activity heatmap.

On the command line:

```
spikes run network.boo --inputs wander.inputs.toml --for 30s --seed 1 --record run -q --no-weights
python3 code/states.py run --from cluster
spikes run network-linked.boo --inputs wander.inputs.toml --for 30s --seed 1 --record linked -q --no-weights
spikes run network-facilitating.boo --inputs wander.inputs.toml --for 30s --seed 1 --record fac -q --no-weights
```

`network-linked.boo` and `network-facilitating.boo` are extra networks, so the app's project, which opens
`network.boo`, does not offer them. Run them from the command line. (`network-facilitating.boo` is described in
[Facilitating synapses](#facilitating-synapses-thoughts-with-a-long-tail).)

## Results

All numbers come from `code/measure.py`, run with one shard on the runs listed under [Reproducing](#reproducing).

### 1. Spontaneous wandering

With background input alone, the network moves from thought to thought for the whole run, in every seed.

| Seed | Thoughts in 120 s | Mean dwell | CV | Time in a thought | Visits to c0 … c7 |
| --- | --- | --- | --- | --- | --- |
| 1 | 77 | 1333 ms | 0.71 | 85% | 8 17 5 14 8 8 6 11 |
| 2 | 58 | 1827 ms | 1.03 | 88% | 13 9 7 7 7 5 3 7 |
| 3 | 84 | 1287 ms | 0.59 | 89% | 15 8 17 1 3 14 14 12 |
| 4 | 85 | 1269 ms | 0.52 | 90% | 16 7 11 13 6 15 8 9 |
| 5 | 66 | 1594 ms | 1.15 | 87% | 9 10 5 7 10 4 9 12 |

![Dwell times](figures/dwells.png)

The dwell-time distribution has two parts.

- **A sharp peak at 1.1-1.3 s, set by adaptation.** The thought ends when its threshold has climbed far enough,
  which takes about the same time on every visit. This is the clock-like part, and it is too regular: in
  perceptual bistability, the best-measured case of spontaneous switching, how long a percept lasts varies with a
  CV of about 0.4-0.6 (Shpiro et al. 2009), where here most dwells sit within ±15% of the median. See
  [What a realistic dwell distribution looks like](#what-a-realistic-dwell-distribution-looks-like).
- **A long tail of "stuck" thoughts.** In 120 s of each seed, 2-8 thoughts last over 2.5 s, and the longest
  lasts 14.6 s. These are not the same state held longer. A stuck cluster fires at about 70 Hz from start to end,
  where a normal thought starts at 120-140 Hz and fades to 50 Hz. At that rate adaptation and recurrence balance,
  so nothing tires it. The network has a second, lower-rate attractor per cluster, entered now and then: a kind of
  rumination. These dwells set the CV (0.52-1.15).

Every cluster is visited in every seed, but not equally. In seed 3, c3 and c4 are visited 1 and 3 times against
c2's 17. Each seed wires every cluster differently, and some draws are stronger than others.

### 2. A train of thought: symmetric against linked

![Transition matrices](figures/transitions.png)

*Counts over seeds 1-5, 120 s each. The colour is the share of each row.*

| | Symmetric | Linked k → k+3 |
| --- | --- | --- |
| transitions | 365 | 396 |
| share going k → k+3 | 50/365 = 14% (chance 1/7 = 14%) | 170/396 = 43% (27-53% per seed) |
| median dwell | 1200 ms | 1200 ms |

In the symmetric network every handover is about equally likely: no row has a favourite beyond what the uneven
cluster strengths give. In the linked network, k → k+3 is the most common next thought in every row, at 3-5 times
the next most common. The sequence still wanders, though. Over half the handovers go elsewhere, so the "train of
thought" is a habit, not a rule.

The link strength has a very narrow working range, which is itself a finding about the handover:

| `W_LINK` | Next = k+3 (seed 1, 30 s) | Dwell |
| --- | --- | --- |
| 0.01 mV | 7/22 | 980 ms (CV 0.47) |
| **0.02 mV** | **15/20** (43% over 5 seeds × 120 s) | 1112 ms |
| 0.05 mV | 26/26: a fixed cycle | 1031 ms |
| 0.1 mV | 32/32 | 889 ms |
| 0.25 mV | 74/74, dwells cut to 280 ms | 276 ms |

The choice at the handover is decided by very small differences. Links of 0.05 mV, a fortieth of the
within-cluster weight, already turn the wandering into a fixed cycle. That is the same sensitivity that makes the
network chaotic.

### 3. Chaos: one extra spike changes the sequence

`perturb.inputs.toml` is `wander` plus one 20 mV input spike to a single cell, c3-7, at 1.25 s. The pulse makes that
cell fire once more than it would have: one extra spike among 600 excitatory cells. Each seed was run with `wander`
and with `perturb`.

![Divergence](figures/divergence.png)

| Seed | First spike that differs | Thought sequences part after the kick | Bins with the same thought, 0-30 s |
| --- | --- | --- | --- |
| 1 | 1251 ms (the extra spike) | 1.30 s | 20% |
| 2 | 1251 ms | 0.40 s | 11% |
| 3 | 1251 ms | 1.40 s | 19% |
| 4 | 1251 ms | 1.35 s | 11% |
| 5 | 1251 ms | 0.20 s | 23% |

"Part" means the two runs hold different thoughts for 250 ms in a row. In every seed the sequence parts within
0.2-1.4 s (median 1.3 s), usually at the next handover. After that the two runs are unrelated: they agree in 11-23%
of bins, about what two independent runs give (eight clusters, about 12% each).

Without the kick the engine is exactly repeatable. The same seed run twice gives identical spikes (seeds 1-3
checked), so the parting comes from the extra spike alone.

Smaller perturbations were tried as well, and they are less reliable:

- **A 2 mV pulse to c3-7 at 1 s**, an eighth of the way to threshold, changed no spike at all in 4 of 5 seeds. The
  cell's next reset wiped the difference out before it changed any spike time. In seed 4 it shifted spikes from
  1.46 s, but the thought sequence stayed the same for 30 s.
- **A 2 mV pulse at t = 0 (`--stimulate c3-7:2`)** parted the sequences in 3 of 5 seeds (after 0.15, 1.3 and 1.4 s).
  In seed 2 the spikes differed from 174 ms on, yet the sequence matched for the whole 30 s. In seed 4 no spike
  changed.

So a spike is the unit of perturbation that reliably matters. Sub-threshold nudges are often absorbed by the reset.
A different spike always spreads.

The first try at the perturb file put the 20 mV kick at 1 s. In seed 2, c3-7 was firing at that very moment (1000.5
ms), so there was no extra spike and the runs stayed identical. Moving the kick to 1.25 s gave an extra spike in all
five seeds.

### 4. Cues

`cued.inputs.toml` gives a 50 ms cue to one cluster every 2.5 s, eight cues per run. The cue strength was swept, with
seeds 1-3 at each strength (24 cues). A cue counts as a hit if the cued cluster holds for 200 ms within 400 ms of the
cue's start. With no cue, the same window holds the "cued" cluster 10% of the time (chance). Cues landing while the
cued cluster already held are left out of the "not already there" column.

![Cue success](figures/cues.png)

| Cue (mV per input spike) | Hit, not already there | Thought had held ≥ 350 ms | Thought had held < 350 ms | Wandered on after a hit |
| --- | --- | --- | --- | --- |
| 0.25 | 24% (5/21) | 36% (5/14) | 0% (0/7) | 71% |
| 0.5 | 35% (8/23) | 42% (5/12) | 27% (3/11) | 78% |
| 1 | 48% (10/21) | **100% (8/8)** | 15% (2/13) | 100% |
| 2 | 61% (11/18) | **100% (8/8)** | 30% (3/10) | 94% |
| 4 | 74% (14/19) | **100% (11/11)** | 38% (3/8) | 100% |

![A cued run](figures/cued.png)

- **A cue works when the current thought has run a while.** From 1 mV up, every cue that reached a thought already
  350 ms old took over at once, with a median latency of 0-50 ms.
- **A young thought is hard to interrupt, even with a 4 mV cue.** A freshly ignited cluster has not yet adapted, its
  inhibition is at full strength, and the cued cluster's threshold may still be raised from its own last visit.
  This works like a refractory period for thoughts (compare the attentional blink).
- **After a hit, the network wanders on.** The cued thought lasts about as long as a spontaneous one, ends the same
  way, and another cluster takes over before the next cue. That held after 94-100% of hits at 1 mV and above.

In the seed-1 run shown, the cues to c7 at 7 s and to c0 at 9.5 s fail: they come 100 ms and 300 ms into the current
thought. The cue to c1 at 17 s comes 100 ms into c0's thought. c1 takes over only 800 ms later, when c0 tires, which
is too late to count as a hit. The cues that reach a thought 650 ms or more old (c5, c3, c6, c4) take over at once.

### 5. Robustness over seeds 1-5

The qualitative behaviour holds in all five seeds: wandering, both kinds of dwell, every cluster visited, the linked
bias, parting within 1.4 s of one extra spike, and cues that succeed on an old thought. The quantities vary from
seed to seed:

- the mean dwell, from 1.27 to 1.83 s, depending mostly on how many stuck thoughts the seed has;
- the visit counts, since some clusters are wired more strongly;
- the linked bias, from 27% to 53%.

## What a realistic dwell distribution looks like

The aim is not exponential dwells as such. Two families of models switch between attractors on their own, and
they make different predictions about timing:

- **Switching by fluctuations alone.** The clustered balanced networks (Litwin-Kumar & Doiron 2012; Mazzucato et
  al. 2015) have no adaptation: the network's own irregular activity knocks a cluster out. A pure escape process
  like this has no memory, so its dwells tend toward an exponential distribution (CV 1). The model of Moreno-Bote
  et al. (2007) for perceptual bistability is of this kind: without noise it never switches.
- **Switching by fatigue.** Adaptation or depression ends a state on a schedule; without noise these models switch
  almost periodically (CV near 0). This network, as built, is close to this end.

Shpiro et al. (2009) argue that real switching sits between the two: fatigue makes an escape more likely the longer
a state lasts, and noise decides when it happens. The dominance durations they model vary with a CV of about
0.4-0.6, in a single-peaked, skewed (gamma-like) distribution. (Whether the state durations in Mazzucato et al.'s
recordings are close to exponential was not checked against the paper's figures; an earlier version of these notes
said so without a source.)

So the target here is **a single-peaked, skewed distribution of dwells with a CV of about 0.5 and no stuck tail**,
with the network in a thought most of the time. The current network has the right scale (about 1 s) but the wrong
shape: a narrow peak plus a tail of stuck thoughts, which together give a CV of 0.8-1.1 that looks right and isn't.

## What worked, and why

- **Slow within-cluster synapses plus adaptation give clean metastable states.** The 50 ms current lets a cluster
  hold at a high rate with modest weights. Adaptation gives each thought a lifetime, so no hand-made switching
  signal is needed. Once `W_IN` was high enough to ignite (2 mV), wandering appeared at the first adaptation setting
  that let clusters tire (0.2 mV).
- **Shared inhibition makes the states exclusive.** While one cluster holds, the others stay under 3 Hz. Two
  clusters at once shows up only at handovers, as the decoder's `?` bins: 10-14% of the time, about 150 ms per
  handover, while one cluster gives way to the next. The network is in no state at all (`-`) under 1% of the time.
- **The chaos is in the handover, where it is useful.** During a dwell, the state is robust, and one extra spike
  leaves the current thought alone. At the handover the same spike decides what comes next. This is what makes
  the sequence unpredictable yet made of stable pieces, which is how the project frames a spontaneous thought.
- **The readout is a clean output signal.** With no background and many weak inputs, a readout cell is a
  coincidence detector for its whole cluster. It is silent between thoughts and fires at 100-180 Hz during its
  thought.

## What did not work, and why

- **The dwell times are too regular.** The bulk of the dwells sits within ±15% of 1.2 s, because adaptation is a
  deterministic clock. Escape driven by fluctuations, as in the original clustered networks, would make the dwells
  vary (see [the target](#what-a-realistic-dwell-distribution-looks-like)). I tried four ways to get there, and none gave both irregular dwells and a network that spends most of
  its time in a thought:
  - weaker adaptation (0.15-0.18 mV): the network stuck in one cluster for 30 s, or switched rarely and erratically;
  - slower adaptation (3 s): dwells of 2-3 s with CV 0.05-0.13;
  - noisier background (250 Hz × 3.2 mV): mostly quiet, with rare short thoughts;
  - small clusters (15 cells, p = 0.8): irregular dwells (CV about 0.5), but only 200-300 ms long and in a cluster
    only 11-20% of the time.

  What sets the regime is the size of the clusters: with 50 cells, a cluster's activity fluctuates too little to
  escape by chance before adaptation ends it.

  A second round (60 s, seeds 1 and 2; "near median" is the share of dwells within ±15% of the median, about 64%
  for the default network, about 14% for exponential dwells, and roughly 20-25% for a single-peaked spread with
  CV 0.5) tried three more mechanisms:

  | Mechanism | Setting | Dwells | Near median | In a thought |
  | --- | --- | --- | --- | --- |
  | default: adaptation | W_IN 2, 0.2 mV / 800 ms | median 1.2 s, CV 0.8-1.1 (the tail is stuck thoughts) | 63-64% | 85-88% |
  | short-term depression instead of adaptation | W_IN 3-4.5, use 0.1-0.2, recovery 0.8-1.5 s | 150-300 ms, CV 0.43-0.8 | 21-32% | 41-70% |
  | no fatigue at all | W_IN 0.8-1.2 | none: below 0.9 no cluster ever takes over, from 1.0 one holds for the whole minute | | 0% or 98-100% |
  | no fatigue, at the edge | W_IN 0.93-0.97 | irregular (CV 1.2-1.6) but only 0-4 per minute, up to 18 s | | 41-96% |
  | clusters near the edge, weak adaptation | W_IN 1.3, 0.1 mV | CV 0.87, but bimodal: flickers under 400 ms and thoughts of 1.4-1.7 s | 7-8% | 83-84% |

  Depression ends a thought as deterministically as adaptation does, only sooner. Without fatigue the escape rate
  is exponentially sensitive to the cluster strength, so between "never" and "always" there is a window less than
  0.1 mV wide, and inside it escapes take many seconds. The near-edge mix looks irregular by its CV, but only
  because it mixes failed starts with clock-timed thoughts. The conclusion stands: in a network of 800 cells the
  fluctuations are too small for escape by chance at a rate of about one per second. The depression option is
  kept in `code/make_network.py` (`STD_USE`, `STD_MS`; off by default).
- **Rates are high.** A holding cluster fires at 120-140 Hz, falling to 50 Hz before it lets go. Cortical
  "up" states in the clustered models are 20-40 Hz. Lower rates would need weaker, more balanced clusters, which in
  these sizes did not hold (see above).
- **The stuck, low-rate attractor was not designed.** It gives the dwell distribution its tail, and it may be a
  useful model of rumination, but it also makes the mean dwell depend on the seed.
- **Young thoughts resist cues.** As a model this is arguably right, but it caps a cue's success at about 50-75% when
  cues arrive at random times.
- **Sub-threshold perturbations are often absorbed**, because the reset forgets the membrane potential. The network
  is chaotic in spikes, not in sub-threshold voltage.

## Tuning depression toward the target

A third round tuned short-term depression alone (no adaptation) toward the target: a single skewed peak, CV about
0.5, about 20-25% of dwells near the median, in a thought over 70% of the time. The idea, from Shpiro et al.
(2009), was that depression levels off: a cluster's synapses run down toward a steady level, and if the cluster
is only just unstable there, the moment it lets go is set by noise rather than by a schedule. (The stuck thoughts
of the default network are the case where it is stable there.) 60 s, seeds 1 and 2; "short" is the share of
dwells under 250 ms, mostly false starts.

| Setting (use, recovery, W_IN) | Dwells (250 ms bins) | CV | Near median | Short | In a thought |
| --- | --- | --- | --- | --- | --- |
| 0.02, 3 s, 2.5 | peak at 500-750 ms | 0.49-0.56 | 52-56% | 9-30% | 77-78% |
| 0.04, 3 s, 2.5 | peak at 500-750 ms | 0.37-0.45 | 73-78% | 19-37% | 80-86% |
| 0.04, 3 s, 2.2 | 250-750 ms, nothing longer | 0.58-0.62 | 4-9% | 40-47% | 65-67% |
| 0.04, 3 s, 2.1 | 250-750 ms, one or two longer | 0.54-0.75 | 5-15% | 35-38% | 50-55% |
| 0.04, 3 s, 2.0 | broad, 0.5 s to over 3 s, skewed | 1.0-1.35 | 6-21% | 34-38% | 22-27% |
| 0.04, 1.5 s, 2.0 | peak at 500-750 ms | 0.56 | 41-46% | 37-39% | 77-80% |
| 0.04, 3 s, 2.0, excitatory background as fewer, bigger events | almost no thoughts | | | | 1-2% |

- **Lower use gives longer thoughts but a sharper peak.** Depression then integrates more spikes before it ends
  the thought, so its timing averages out: the clock comes back.
- **Near the marginal point the lengths spread out as hoped** (W_IN 2.0: a skewed distribution of 0.5 to over
  3 s), **but the network spends most of its time between thoughts.** A cluster just strong enough to be unstable
  only at its depressed level is also barely able to take over from the quiet state, so the gaps grow. W_IN 2.1-2.2
  trades back to more time in a thought and loses the long thoughts within 0.1 mV.
- **More fluctuation in the excitatory background does not help:** bigger input events drive the inhibitory
  pool harder, and the clusters stop taking over at all.

So, with depression too, the spread of lengths and the time spent in a thought pull against each other, and the
window between them is narrower than 0.1 mV of W_IN. A way out is to separate the two: something that helps a
cluster take over (for example a facilitating synapse, or disinhibition from a second inhibitory population)
without making a held cluster more stable. `BG_EXC_HZ` (the excitatory background rate, default the same as
`BG_HZ`) was added to `code/make_network.py` for the last row; the defaults and the network are unchanged.

## Facilitating synapses: thoughts with a long tail

Depression alone could not give both variable thoughts and a network that is in a thought most of the time,
because one setting, the cluster strength, decided both how easily a cluster takes over and how hard it is to
dislodge. **Facilitation** separates them. Within a cluster, each synapse's use starts low (0.05) and rises with
every spike, relaxing back over 500 ms; its resources deplete with use and recover over 900 ms (Tsodyks-Markram,
`short_term=(use=0.05, facilitation_time=500 ms, recovery_time=900 ms)`, W_IN 1.5, no adaptation). In the quiet
state a synapse transmits its plain weight. A fluctuation that makes a cluster fire a little more raises the use
over a few hundred milliseconds, and the boost can carry it into a thought. Once it holds, every spike uses most of
the resources, so the held cluster runs on what recovers, and it is only just unstable there.

The recovery time sets the balance, and the window is narrow (60 s, seeds 1 and 2):

| Recovery | Result |
| --- | --- |
| 400-600 ms | two clusters lock on together for the whole run (inhibition no longer picks one) |
| 800 ms | median 200 ms, CV 0.61-0.71, in a thought 63-64% |
| **900 ms** | **median 200 ms, CV 0.48-0.49, 19-21% near the median, in a thought 69-70%** |
| 1000 ms | median 150-200 ms, CV 0.37-0.52, in a thought 47-74% (depending on use and W_IN) |
| 1.8-2.7 s, with facilitation 1-1.5 s | shorter, not longer: median 150 ms, in a thought 27-64% |

A first version (recovery 900 ms, no adaptation) got the summary numbers over seeds 1-5 (CV 0.44-0.51, 17-25% near
the median, in a thought 69-73%) but not the shape. The distribution has a peak at 200-280 ms and a **sharp cut-off at about
300 ms**, with a shoulder of short false starts (40-120 ms) below. So the spread comes from thoughts ending
*early*, not from a long tail: depletion still ends every thought by about 300 ms, like a clock, and noise only
ends some of them sooner. The realistic shape (Shpiro et al. 2009) is skewed the other way, with a long tail of
long thoughts. And at 200 ms the thoughts are short: at the low end of the states seen in gustatory cortex, five
times shorter than the default network's.

The summary numbers alone would have called this a success. The 50 ms decoder made it look better still: at that
resolution the thoughts fall into three bins, and the figure first drawn from it hid the cut-off. Look at the
histogram, at a resolution fine for the thoughts' length, before trusting a CV.

**The fix: a stable hold and a slow drift.** For noise to decide when a thought ends, the held cluster has to be
*stable* once its synapses have run down, and something slow has to bring it toward the edge. Then the cluster
spends its last stretch near the edge, where a fluctuation can finish it at any moment, and some thoughts last
much longer than others. Three changes, each tested on 60 s, seeds 1 and 2:

| Step | Setting | Median | CV, skew | Near median | In a thought |
| --- | --- | --- | --- | --- | --- |
| first version | recovery 900 ms | 200 ms | 0.5, 1.3 | 26% | 68% |
| faster recovery (a stable hold) + weak adaptation | 650-700 ms; 0.03-0.05 mV over 2 s | 270-320 ms | 0.5-0.6 | 40-51% (a sharper peak) | 74-76% |
| + stronger inhibition, so one cluster wins | 550-600 ms; W_IE 2.0 | 380-580 ms | 0.3-0.5 | 40-47% (adaptation now the clock) | 83-89% |
| + weaker, slower adaptation | **0.02 mV over 5 s** | 580 ms | 0.42-0.44, 1.1-1.2 | 25-28% | 92% |
| even weaker | 0.01 mV over 8 s | 480 ms | 0.5-0.7, 1.7-2.2 | 26-31% | 88-93% |
| no adaptation | | | | | 9-10% (clusters lock on in pairs) |

Faster recovery alone lets two clusters lock on together (at 400-600 ms with the old inhibition); stronger
inhibition (I → E 2.0 mV instead of 1.5) restores one winner. Adaptation must then be weak and slow: at 0.03-0.05 mV
it ends each thought on a schedule again, and with none, nothing breaks up a held pair. Over seeds 1-5 (120 s each)
the 0.01 mV setting grew a stuck tail on some seeds (CV up to 1.2, thoughts up to 7 s), so 0.02 mV over 5 s is the
one written as `network-facilitating.boo`:

`short_term=(use=0.05, facilitation_time=500 ms, recovery_time=550 ms)`, W_IN 1.5, I → E 2.0 mV,
`threshold_adaptation=(amount=0.02 mV, time=5000 ms)`.

![Thought lengths, three networks](figures/dwell-variants.png)

*Lengths of every thought but the first and last of each run, seeds 1-5, decoded in 10 ms bins (the last bar
holds those over 3 s). Left: the default network, a clock at 1.1-1.2 s plus stuck thoughts. Middle: the first
facilitating version, cut off at 300 ms. Right: `network-facilitating.boo`, a broad peak and a long right tail.*

| Seeds 1-5, 120 s each | Default | Facilitating |
| --- | --- | --- |
| Thoughts per 120 s | 77-107 | 168-185 |
| Median length | 1.12 s | 500-630 ms (560 pooled) |
| CV | 0.98 (from the stuck tail) | 0.38-0.66 (0.52 pooled) |
| Skew | 6.7 (the stuck tail) | 0.9-3.6 (2.5 pooled) |
| 90th percentile | 1.3 s | 0.96-1.07 s, 1.7-1.9 times the median |
| Within ±15% of the median | 70% | 21-36% (24% pooled) |
| Over twice the median | 5% (stuck) | 2-9% (6% pooled) |
| Longest | 14.6 s | 1.6-3.4 s |
| In a thought | 85-88% | 85-92% |
| Active cluster's rate (median, 90th percentile) | 78 Hz, 156 Hz | 49 Hz, 113 Hz |
| Next thought k+3 (chance 14%) | 15% | 14% |

Two checks on the facilitating network with the project's other inputs, seeds 1-3, done with a simpler test than
`code/measure.py`:

- **Chaos is kept.** With one extra spike (`perturb`), the decoded sequence is identical up to the kick and differs
  from 1.3-1.5 s on (0.06-0.26 s after it).
- **Cues work more often.** A 1 mV cue (`cued`) was followed by its cluster holding 150-350 ms later in 19 of 22
  cues (86%; 2 more found it already holding). In the default network 1 mV cues hit 48% of the time, mainly
  because young thoughts resisted them; here thoughts are shorter and a held cluster is closer to the edge.

**What is still not right.** The thoughts are about half a second, shorter than the default's second. The shape
depends on one fine balance (adaptation 0.01 against 0.02 mV changes the tail); a held cluster still fires at
about 50 Hz, above the 20-40 Hz of the clustered models; and `code/measure.py` and the main figures still describe
the default network, which is kept as the project's main network so its results stay reproducible.


## Is there timing in a thought?

Everything above is measured from rates: the decoder counts each cluster's spikes in 10 or 50 ms bins and names
the most active cluster. The mechanisms that hold and end a thought (a 50 ms NMDA-like current, facilitation and
depletion over hundreds of milliseconds, adaptation over seconds) average spikes too. `code/timing.py` asks what
the spikes do within a thought, comparing them with the same spikes jittered by ±5 ms (which keeps rates on that
scale and removes timing finer than it). Every thought over 300 ms, seeds 1-5, 120 s each:

| Measure | Default | Facilitating | Jittered ±5 ms |
| --- | --- | --- | --- |
| Synchrony χ² of the active cluster (2 ms bins; 0.02 if independent) | 0.21 | 0.19 | 0.06 |
| Pairs firing within 2 ms, of those within 20 ms (0.10 if flat) | 0.14 | 0.16 | 0.10-0.11 |
| Population rhythm while a thought holds | 152 Hz, 50× the floor | 102-105 Hz, 23-27× the floor | |
| Onset order: same cluster, one visit against another (Spearman) | 0.13 | 0.19 | |
| Onset order against each cell's rate in that visit (Spearman) | 0.37 | 0.42 | |

- **There is fast synchrony:** the active cluster and the inhibitory pool fire together in a rhythm of 100-150 Hz,
  about twice the cluster's median rate in both networks, which is what an excitatory-inhibitory loop with fast
  inhibition produces. Pairs of cells fire within 2 ms of each other half as often again as chance.
- **But it carries nothing about the thought.** Every cluster has the same rhythm, so which thought is held is
  told only by which cells fire. The order in which a cluster's cells start firing barely repeats from one visit
  to the next (0.13-0.19), and what order there is follows their rates: cells driven harder fire first.

So these are rate attractors built from spiking cells, as are the clustered models they follow. A model in which
the timing carries the thought (patterns of the same cells, told apart only by order and delay) is the subject
of next step 2.

## How realistic is it

| Feature | Realism |
| --- | --- |
| Clustered E-I network with shared inhibition | Good. Clusters of strongly connected cells are found in cortex (e.g. Song et al. 2005), and the model class is standard. |
| Reversal potentials, 20 ms membrane, cortical thresholds | Good. |
| Slow (NMDA-like) current inside clusters only | Partial. Real NMDA currents are on all excitatory synapses and depend on voltage. Here the slow current marks the cluster's synapses only. |
| Threshold adaptation of 0.2 mV per spike over 800 ms | Plausible. It is in the range of slow AHP currents and threshold accommodation. |
| States at 120-140 Hz | High. Cortical states seen in recordings are 20-40 Hz. |
| Dwells of about 1 s, with a tail | Plausible in scale (metastable states in gustatory cortex last 0.2-2 s), but too regular in shape. `network-facilitating.boo` has the realistic shape (a single peak, a long right tail, CV about 0.5) at about 0.5 s. |
| Readout as a whole-cluster coincidence detector | Simplified. It is a clean way to get an output signal, not a claim about a brain area. |
| Chaos from one spike | Good. One extra spike changes cortical activity this way in vivo (London et al. 2010). |
| Weak links giving a preferred order | Plausible. Learned sequence associations would look like this. Here they are set by hand. |

## Next steps

1. **Make the facilitating network the main one.** `network-facilitating.boo` has the realistic shape of thought
   lengths (a broad peak at about 0.5 s, a long right tail, CV about 0.5; see
   [Facilitating synapses](#facilitating-synapses-thoughts-with-a-long-tail)). Rerun `code/measure.py` on it
   (cues against strength, divergence, the linked train of thought) and redraw the main figures, then decide which
   network the project opens. Longer thoughts would need slower facilitation and recovery together, retuned.
2. **Thoughts carried by timing.** Make attractors that use the same cells and differ only in the
   order and delays of their spikes (like ring-waves' clockwise and counter-clockwise waves, or chains whose next
   group fires only on a coincidence of the two before it), switched by noise and cues, with a decoder that reads
   spike order instead of counts. See [Is there timing in a thought?](#is-there-timing-in-a-thought).
3. **Lower rates.** Add a slower inhibitory population (e.g. SOM-like, with facilitating synapses) so that a holding
   cluster sits at 30-40 Hz.
4. **Learned trains of thought.** Replace the hand-set k → k+3 links with plasticity: play a sequence of cues a few
   times and let STDP on the slow synapses build the links. Then test whether wandering replays the learned order.
5. **Cues that respect the refractory window.** Measure success against the age of the current thought finely, in
   100 ms steps, and test whether a cue to the inhibitory pool first, then to the target, breaks a young thought.
6. **A spike-level Lyapunov estimate.** Measure how the spike-train distance between the kicked and unkicked runs
   grows over the first 200 ms, to get a growth rate instead of just a parting time.
7. **Shards.** The numbers above are from one shard. The project runs with two by default, which gives a different
   but equivalent random realisation.

## Reproducing

The networks and input files are written by `code/make_network.py` (`python3 code/make_network.py [DIR]`).
Override any constant with an environment variable, e.g. `CUE_MV=2 python3 code/make_network.py /tmp/cue2`. The
runs measured above, from a directory holding the generated files:

```
# wandering, symmetric and linked: 120 s, seeds 1-5
for s in 1 2 3 4 5; do
  spikes run network.boo        --inputs wander.inputs.toml --for 120s --seed $s --shards 1 --record w-s$s -q --no-weights
  spikes run network-linked.boo --inputs wander.inputs.toml --for 120s --seed $s --shards 1 --record l-s$s -q --no-weights
done
# chaos: 30 s, seeds 1-5 ("again" checks repeatability, seeds 1-3; "kick" is the 2 mV t = 0 variant)
for s in 1 2 3 4 5; do
  spikes run network.boo --inputs wander.inputs.toml  --for 30s --seed $s --shards 1 --record base-s$s -q --no-weights
  spikes run network.boo --inputs perturb.inputs.toml --for 30s --seed $s --shards 1 --record pert-s$s -q --no-weights
  spikes run network.boo --inputs wander.inputs.toml  --for 30s --seed $s --shards 1 --record kick-s$s -q --no-weights --stimulate c3-7:2
done
# cues: cued.inputs.toml written with CUE_MV = 0.25, 0.5, 1, 2, 4 into cue<mv>/, 22 s, seeds 1-3
for mv in 0.25 0.5 1.0 2.0 4.0; do
  mkdir -p cue$mv && CUE_MV=$mv python3 code/make_network.py cue$mv
  for s in 1 2 3; do (cd cue$mv && spikes run network.boo --inputs cued.inputs.toml --for 22s --seed $s --shards 1 --record cue-s$s -q --no-weights); done
done
python3 code/measure.py .        # prints the numbers, writes measures.json
python3 code/plot_runs.py . docs/figures
```

## References

- Litwin-Kumar, A. & Doiron, B. (2012). Slow dynamics and high variability in balanced cortical networks with
  clustered connections. *Nature Neuroscience* 15, 1498-1505.
- Mazzucato, L., Fontanini, A. & La Camera, G. (2015). Dynamics of multistable states during ongoing and evoked
  cortical activity. *Journal of Neuroscience* 35, 8214-8231.
- Moreno-Bote, R., Rinzel, J. & Rubin, N. (2007). Noise-induced alternations in an attractor network model of
  perceptual bistability. *Journal of Neurophysiology* 98, 1125-1139.
- Shpiro, A., Moreno-Bote, R., Rubin, N. & Rinzel, J. (2009). Balance between noise and adaptation in competition
  models of perceptual bistability. *Journal of Computational Neuroscience* 27, 37-54.
- La Camera, G., Fontanini, A. & Mazzucato, L. (2019). Cortical computations via metastable activity. *Current
  Opinion in Neurobiology* 58, 37-45 (arXiv:1906.07777).
- Miller, P. & Katz, D. B. (2010). Stochastic transitions between neural states in taste processing and
  decision-making. *Journal of Neuroscience* 30, 2559-2570.
- Recanatesi, S., Pereira-Obilinovic, U., Murakami, M., Mainen, Z. & Mazzucato, L. (2022). Metastable attractors
  explain the variable timing of stable behavioral action sequences. *Neuron* 110, 139-153.
- Rabinovich, M., Huerta, R. & Laurent, G. (2008). Transient dynamics for neural processing. *Science* 321, 48-50.
- London, M., Roth, A., Beeren, L., Häusser, M. & Latham, P. E. (2010). Sensitivity to perturbations in vivo
  implies high noise and suggests rate coding in cortex. *Nature* 466, 123-127.
- Song, S., Sjöström, P. J., Reigl, M., Nelson, S. & Chklovskii, D. B. (2005). Highly nonrandom features of synaptic
  connectivity in local cortical circuits. *PLoS Biology* 3, e68.

Titles and journals of Litwin-Kumar & Doiron, Mazzucato et al., Moreno-Bote et al. and La Camera et al. were checked
against the publishers' or PubMed Central pages; the page numbers of Shpiro et al., Miller & Katz and Recanatesi et
al. are from memory and worth checking before citing.
