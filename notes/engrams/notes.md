# Engrams: review, findings and recommendations

A review of `test-data/topics/engrams/engrams` (the memory-engram network: 35 pixel neurons, 6 engrams of 8 neurons, an
inhibitory pool), written to answer three questions:

1. Can the engrams be made more stable to noise?
2. The network has one engram per symbol. Can a collection of engrams learn more symbols than there are engrams?
3. Can recall stay accurate for longer?

It builds on the project's own notes (`test-data/topics/engrams/engrams/docs/notes.md`), which hold the architecture, the
baseline measurements and the earlier fixes (more depression, weight decay). Read those first for the tables called
"as built" below.

Contents: [Summary](#summary) · [Why recall decays](#why-recall-decays) · [What the engine can do](#what-the-engine-can-do) ·
[Experiment: learning left on](#experiment-learning-left-on-stdp_soft-longer-depression-window-homeostasis) ·
[Experiment: learning switched off](#experiment-learning-switched-off-with-a-neuromodulator) ·
[Q1: noise](#q1-stability-to-noise) · [Q2: more symbols than engrams](#q2-more-symbols-than-engrams) ·
[Q3: longer recall](#q3-recall-that-stays-accurate-for-longer) · [Recommendations](#recommendations) ·
[How it was measured](#how-it-was-measured)

## Summary

- **Recall decays because learning never stops, and the rule drifts.** It doesn't decay because the engrams are weak.
  `stdp_hard` with potentiation 0.02 × 20 ms and depression 0.012 × 20 ms gives a net increase to any two neurons that
  fire at the same time, correlated or not. Noise supplies extra chance pairings, so the weights from pixels outside
  an engram's symbol creep up toward the 1.2 cap.
- **The engine can stop learning during a run, and doing so removes the decay completely.** The project notes say it
  can't, which is out of date. A receptor's `plasticity_gain` scales STDP down to zero while a modulator is present.
  In `test-data/topics/engrams/engrams-learning-off-neuromodulator`, a gate neuron starts releasing the modulator at 36 s
  and the engrams stop learning. The result is 100% accuracy to 200 s at 0, 2.5, 5 and 10 Hz of noise, and 99–100%
  at 20 Hz, with the lead flat at about 135 spikes and the weights unchanged. This answers Q3, and most of Q1: even
  the short-term noise limit in the project notes turns out to be drift.
- **If learning has to stay on, `stdp_soft` fixes the no-noise decay completely.** It held 100% accuracy to 200 s
  over 4 seeds, against 71% as built, with a flat lead. Pixels outside a symbol stay at 0.20 instead of creeping to 0.30.
- **With noise, `stdp_soft` and a longer depression window delay the decay but don't remove it.** Under soft bounds,
  a synapse that keeps being paired settles at the same weight whether its pairings are signal or noise; noise only
  changes how fast it gets there.
- **Adding homeostasis that can only damp an engram gives the best result with learning left on.** That's
  `stdp_soft`, a 40 ms depression window, and `homeostasis=(target_rate=3 Hz, …, min_shift=-1.5 mV, max_shift=0 mV)`.
  At 2.5 Hz it holds 96–100% to 180 s and 85% at the end, against 15% as built. At 5 Hz it's 90% in 94–122 s,
  against 17%, but it still collapses by 180 s. Homeostasis that can also *raise* excitability (a 7 Hz target, ±3 mV)
  made everything worse, including without noise. The new project `test-data/topics/engrams/engram-soft-stdp` uses the
  damping-only version.
- **Cost:** the winner's lead is about 40–50 spikes per presentation instead of 140, and recall dips to about 91% in
  the first 30 s after training (homeostasis damps the engrams during training).
- **Q2 is an architecture change, not a parameter change.** A factorised code (several small winner-takes-all groups;
  a symbol is one winner per group) holds many more symbols than engrams with little new machinery. Overlapping sparse
  assemblies with learned recurrent synapses go further but need more work.

## Why recall decays

From the project notes, with the explanation now confirmed by the soft-bound runs below:

- The six engrams learn their symbols correctly. Their own pixels reach the 1.2 cap by the end of training (36 s), and
  the other pixels stay at 0.2.
- After training the teacher stops, but STDP is still on. Whenever an engram fires (when its symbol is shown, and a
  little during the other symbols), every pixel that fires nearby gets a net increase. Potentiation (0.02 × 20 ms = 0.4)
  outweighs depression (0.012 × 20 ms = 0.24).
- **In this set-up the learning signal is rate co-occurrence, not spike timing.** Pixels fire at about 100 Hz and
  engram neurons at about 200 Hz during a presentation, so each pixel spike falls both just before and just after
  engram spikes. The net-positive imbalance is what makes learning happen at all. It is also what makes it drift.
  This is why raising depression to 0.02 made learning stop altogether (the cliff in the project notes): it removed
  the imbalance.
- Noise adds pixel spikes that have nothing to do with the symbol. Each one that lands near an engram spike adds
  weight, so non-member weights rise faster, roughly in proportion to the noise rate. Engram-2 shares the most pixels
  with the other symbols, so it is the first engram to respond to everything.

## What the engine can do

Gathered from the engine source and confirmed by the `spikes-dev` session:

| Need | Available | How |
| --- | --- | --- |
| Turn learning off (or on) during a run | **yes** | `modulators=[(name, clearance_time, reach, falloff, latency, …)]`; neurons `releases=[(modulator, amount)]` (released when they spike); receptor `plasticity_gain` (STDP × `max(0, 1 + gain·c)`, so a negative gain stops it), or `eligibility_time` + `learning_rate` (three-factor: weights change only while the modulator is present). Also the live request `ReleaseModulator`. See `test-data/topics/basics/reward`. |
| Learning rules | `stdp_hard`, `stdp_soft`, `stdp_alpha` | pair-based only. No triplet, voltage-based, BCM or heterosynaptic rule, and no synaptic scaling or weight normalization |
| Soft bounds | yes | `stdp_soft`: potentiation × (max − w), depression × (w − min) |
| Homeostasis | yes | neuron `homeostasis=(target_rate, strength, window, min_shift, max_shift)`: an excitability shift `b`, `db/dt = strength·(target − rate)` |
| Weight decay | yes | synapse `decay=(time=…)`, toward `equilibrium` (default: the synapse's own initial weight; can be set); `stickiness` |
| Learning on inhibitory or recurrent synapses | allowed | the same pair-based STDP; not a target-rate inhibitory rule (Vogels-style); untested |
| Sparse or random wiring | yes | `pattern=all_to_all / one_to_one / fan_in(count) / random(probability)`, `within` (distance) |
| Short-term plasticity | yes | synapse `release=(facilitation…, depletion…)` |
| Save weights and load them into a new run | **no** | weights can be read (`queryNeuron`, recordings) but not loaded. Training and recall must be one run, so a gate is how to separate them |

## Experiment: learning left on (`stdp_soft`, longer depression window, homeostasis)

The question was whether learning could stay on and still be stable. Everything else in the network was kept the same
(same amplitudes 0.02 / 0.012, same cap 1.2, same inputs). Variants, each 200 s, seeds 1–4, at no noise, 2.5 Hz and
5 Hz of Poisson noise per pixel:

| Variant | Learning rule | Depression window | Engram homeostasis |
| --- | --- | --- | --- |
| hard (as built) | `stdp_hard` | 20 ms | – |
| soft | `stdp_soft` | 20 ms | – |
| soft-dep30 | `stdp_soft` | 30 ms | – |
| soft-dep40 | `stdp_soft` | 40 ms | – |
| soft-hom | `stdp_soft` | 20 ms | yes |
| full30 | `stdp_soft` | 30 ms | yes |
| full40 | `stdp_soft` | 40 ms | yes |
| hard-hom | `stdp_hard` | 20 ms | yes |

Homeostasis in these first variants was `homeostasis=(target_rate=7 Hz, strength=0.02, window=10 s, min_shift=-3 mV,
max_shift=3 mV)` on the `engram` neuron type. The 7 Hz was estimated from the hard-bound network's firing, and it
turned out to be wrong for the soft-bound ones (see [Results with homeostasis](#results-with-homeostasis)). Later
variants used `target_rate=3 Hz` and `max_shift=0 mV` (damping only), with floors of −1, −1.5 and −3 mV.

### Training still works

All variants learn: in the last training cycle each engram fires 300–370 spikes with its teacher, and recall in
36–50 s is 24 of 24 right (seed 1). With soft bounds the own-pixel weights settle at 0.68–0.80 instead of the 1.2 cap,
so a symbol drives its engram less strongly. The lead over the runner-up right after training is 60–97 spikes,
against about 140–160 as built. A longer depression window lowers the learned weight a little (0.80 at 20 ms, 0.73 at
30 ms, 0.69 at 40 ms). This contradicts my earlier worry: unlike raising the depression *amount*, a longer depression
*window* doesn't cross the cliff. The windows tried keep the net balance positive (potentiation 0.4 vs depression
0.24 / 0.36 / 0.48 in amplitude × window; even 0.48 learns, since the pairings in a presentation aren't symmetric).

### Results without homeostasis

Accuracy (right engram wins; 28.8 s bins of 48 presentations per seed, so 192 per cell over 4 seeds; the last bin is shorter):

| Noise | Variant | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | hard (as built) | 100% | 100% | 98% | 90% | 77% | 71% |
| none | soft | 100% | 100% | 100% | 100% | 100% | 100% |
| none | soft-dep30 | 100% | 100% | 100% | 100% | 100% | 100% |
| none | soft-dep40 | 100% | 100% | 100% | 100% | 98% | 100% |
| 2.5 Hz | hard (as built) | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | soft | 100% | 100% | 87% | 42% | 25% | 18% |
| 2.5 Hz | soft-dep30 | 100% | 99% | 93% | 56% | 23% | 21% |
| 2.5 Hz | soft-dep40 | 100% | 98% | 93% | 73% | 34% | 25% |
| 5 Hz | hard (as built) | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | soft | 97% | 40% | 18% | 17% | 11% | 15% |
| 5 Hz | soft-dep30 | 98% | 45% | 18% | 19% | 13% | 16% |
| 5 Hz | soft-dep40 | 98% | 64% | 19% | 16% | 18% | 19% |

Lead over the runner-up (spikes per presentation):

| Noise | Variant | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | hard (as built) | 147 | 129 | 119 | 100 | 78 | 60 |
| none | soft | 82 | 72 | 74 | 72 | 71 | 71 |
| none | soft-dep30 | 71 | 57 | 59 | 57 | 57 | 54 |
| none | soft-dep40 | 63 | 44 | 45 | 43 | 44 | 42 |
| 2.5 Hz | hard (as built) | 144 | 80 | -4 | -16 | -16 | -14 |
| 2.5 Hz | soft | 89 | 75 | 47 | 3 | -10 | -10 |
| 2.5 Hz | soft-dep30 | 79 | 64 | 54 | 15 | -9 | -14 |
| 2.5 Hz | soft-dep40 | 70 | 52 | 47 | 26 | -3 | -12 |
| 5 Hz | hard (as built) | 106 | -22 | -24 | -17 | -12 | -12 |
| 5 Hz | soft | 84 | 5 | -16 | -13 | -12 | -12 |
| 5 Hz | soft-dep30 | 80 | 6 | -20 | -20 | -17 | -14 |
| 5 Hz | soft-dep40 | 75 | 22 | -21 | -23 | -23 | -19 |

Mean weight of pixels **outside** each engram's symbol / of its **own** pixels (mV, averaged over engrams and seeds):

| Noise | Variant | ~72 s | ~130 s | ~187 s |
| --- | --- | --- | --- | --- |
| none | hard (as built) | 0.21 / 1.19 | 0.25 / 1.19 | 0.30 / 1.19 |
| none | soft | 0.20 / 0.80 | 0.20 / 0.80 | 0.20 / 0.80 |
| none | soft-dep30 | 0.20 / 0.73 | 0.20 / 0.73 | 0.20 / 0.73 |
| none | soft-dep40 | 0.20 / 0.69 | 0.20 / 0.68 | 0.20 / 0.68 |
| 2.5 Hz | hard (as built) | 0.32 / 1.19 | 0.68 / 1.19 | 0.92 / 1.19 |
| 2.5 Hz | soft | 0.29 / 0.79 | 0.47 / 0.80 | 0.64 / 0.80 |
| 2.5 Hz | soft-dep30 | 0.27 / 0.73 | 0.40 / 0.73 | 0.50 / 0.72 |
| 2.5 Hz | soft-dep40 | 0.26 / 0.69 | 0.36 / 0.68 | 0.44 / 0.67 |
| 5 Hz | hard (as built) | 0.60 / 1.19 | 1.02 / 1.19 | 1.19 / 1.20 |
| 5 Hz | soft | 0.43 / 0.80 | 0.69 / 0.79 | 0.78 / 0.79 |
| 5 Hz | soft-dep30 | 0.38 / 0.73 | 0.56 / 0.72 | 0.67 / 0.71 |
| 5 Hz | soft-dep40 | 0.35 / 0.68 | 0.50 / 0.66 | 0.56 / 0.66 |

What this shows:

- **Without noise, soft bounds remove the decay entirely.** The other-pixel weights don't move at all. With hard
  bounds the drift without noise came from occasional chance pairings, each adding a fixed step. With soft bounds
  those steps are balanced by depression in proportion to how far the weight is from each bound, so a weight that is
  rarely paired stays where it is.
- **With noise, the other-pixel weights still climb toward the own-pixel weight.** Under soft bounds, every synapse
  that keeps being paired moves toward the same equilibrium, about `max · P / (P + D)`, where P and D are the
  potentiation and depression it receives. That is about 0.8 here, and about 0.7 with longer windows. Member pixels get
  there in training; noise pixels get there more slowly, but they get there. Once both are at the same weight, the
  engram can't tell its symbol from the others.
- **A longer depression window lowers that equilibrium and slows the climb**, which is why soft-dep40 lasts longest
  under noise. It also lowers the own-pixel weights, so the margin starts smaller.
- In short: soft bounds fix the drift that comes from the learning rule itself, but not the drift that comes from
  noise, because pair-based STDP can't tell a pairing from noise from one from the signal. A rule that can tell them
  apart needs the rate of pairing to matter. Weight decay toward a low equilibrium (forgetting) or a gate (no learning
  after training) does that.

### Results with homeostasis

**First attempt: two-way homeostasis made things worse.** With `target_rate=7 Hz, min_shift=-3 mV, max_shift=3 mV`:

| Noise | Variant | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | soft | 100% | 100% | 100% | 100% | 100% | 100% |
| none | soft-hom | 100% | 100% | 89% | 66% | 51% | 42% |
| none | full30 | 100% | 98% | 93% | 75% | 54% | 47% |
| none | full40 | 99% | 99% | 93% | 74% | 58% | 56% |
| none | hard-hom | 100% | 100% | 99% | 92% | 68% | 70% |
| 2.5 Hz | soft-hom | 100% | 93% | 57% | 21% | 11% | 12% |
| 2.5 Hz | full40 | 100% | 91% | 53% | 19% | 19% | 14% |
| 2.5 Hz | hard-hom | 100% | 100% | 86% | 64% | 36% | 23% |
| 5 Hz | soft-hom | 100% | 79% | 25% | 13% | 14% | 10% |
| 5 Hz | full40 | 100% | 78% | 27% | 12% | 19% | 17% |
| 5 Hz | hard-hom | 100% | 92% | 57% | 20% | 10% | 9% |

The reason is the target. Mean firing rate per engram neuron (no noise, seeds 1–4):

| Variant | 0–36 s (training) | 36–65 s | 94–122 s | 180–200 s |
| --- | --- | --- | --- | --- |
| hard (as built) | 11.9 Hz | 5.6 Hz | 5.5 Hz | 7.1 Hz |
| soft | 11.3 Hz | 2.9 Hz | 2.6 Hz | 2.5 Hz |
| soft-hom (7 Hz target) | 11.4 Hz | 2.3 Hz | 6.5 Hz | 7.8 Hz |

After training the soft-limited engrams fire at about 2.5 Hz, below the 7 Hz target, so homeostasis kept making them
*more* excitable. They then fired during the other symbols as well, each of those firings paired them with pixels
outside their symbol, and the other-pixel weights rose even without noise (0.20 → 0.47 by 187 s for soft-hom). The
lesson: here homeostasis should only ever damp.

**Second attempt: damping only.** `target_rate=3 Hz, max_shift=0 mV` (it can lower excitability but never raise it
above normal), with different floors (`min_shift`):

| Noise | Variant | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | hard (as built) | 100% | 100% | 98% | 90% | 77% | 71% |
| none | soft, 20 ms, damping, floor −3 mV | 88% | 98% | 100% | 100% | 100% | 97% |
| none | soft, 40 ms, damping, floor −3 mV | 60% | 84% | 100% | 100% | 99% | 99% |
| none | soft, 40 ms, damping, floor −1.5 mV | 91% | 97% | 100% | 100% | 100% | 100% |
| none | soft, 40 ms, damping, floor −1 mV | 96% | 100% | 100% | 100% | 99% | 100% |
| 2.5 Hz | hard (as built) | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | soft, 20 ms, damping, floor −3 mV | 97% | 100% | 100% | 92% | 91% | 75% |
| 2.5 Hz | soft, 40 ms, damping, floor −3 mV | 74% | 89% | 100% | 100% | 99% | 97% |
| 2.5 Hz | soft, 40 ms, damping, floor −1.5 mV | 96% | 100% | 100% | 100% | 97% | 85% |
| 2.5 Hz | soft, 40 ms, damping, floor −1 mV | 100% | 100% | 100% | 98% | 94% | 87% |
| 5 Hz | hard (as built) | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | soft, 20 ms, damping, floor −3 mV | 99% | 100% | 96% | 71% | 48% | 22% |
| 5 Hz | soft, 40 ms, damping, floor −3 mV | 83% | 97% | 99% | 83% | 58% | 26% |
| 5 Hz | soft, 40 ms, damping, floor −1.5 mV | 99% | 98% | 90% | 56% | 26% | 17% |
| 5 Hz | soft, 40 ms, damping, floor −1 mV | 100% | 100% | 81% | 53% | 20% | 11% |

Lead for the variant kept in `engram-soft-stdp` (soft, 40 ms, damping, floor −1.5 mV): none 36, 31, 44, 45, 43, 42;
2.5 Hz 43, 38, 51, 52, 42, 28; 5 Hz 51, 45, 37, 8, −7, −11. Other-pixel weights at about 187 s: 0.20 (none), 0.42
(2.5 Hz), 0.61 (5 Hz), against 0.30, 0.92 and 1.19 as built.

- **Damping-only homeostasis is the change that helps most under noise.** An engram that starts responding to other
  symbols fires more, gets damped, fires less in the wrong presentations, and so gets fewer of the pairings that
  feed the drift.
- **The floor is a trade-off.** During training the teacher makes every engram fire at about 12 Hz, well above the
  3 Hz target, so homeostasis damps them all the way to the floor. They start recall under-excitable, and accuracy
  dips until the damping wears off (by about 90 s). A deep floor (−3 mV) gives the deepest dip (60% in 36–65 s) but
  the best protection later (97% at 180–200 s with 2.5 Hz). A shallow floor (−1 mV) gives almost no dip but less
  protection. −1.5 mV is the compromise kept in the project.
- The dip could be avoided by turning homeostasis on only after training, for example with a modulator whose
  `threshold_gain` takes over the damping. Or by a training rate closer to the recall rate. Not tried.
- The cost of the whole combination is a smaller lead: about 40–50 spikes per presentation, against 140 as built.

### The project

`test-data/topics/engrams/engram-soft-stdp` is the `engrams` project with the kept variant: `stdp_soft`, a 40 ms depression
window, and `homeostasis=(target_rate=3 Hz, strength=0.02, window=10 s, min_shift=-1.5 mV, max_shift=0 mV)` on the
`engram` type. Its input files are the same as in `engrams`, with their documentation updated to these results.

## Experiment: learning switched off with a neuromodulator

`test-data/topics/engrams/engrams-learning-off-neuromodulator` is the `engrams` project (same `stdp_hard` rule and
training) with:

- `modulators=[(name=consolidate, clearance_time=500 ms, latency=1 ms)]` (no `reach`/`falloff`: it reaches every
  neuron equally);
- on the `engram` type, `receptors=[(modulator=consolidate, plasticity_gain=-1)]`: STDP × max(0, 1 − c);
- a `gate` neuron with `releases=(modulator=consolidate, amount=1)`, fired every 50 ms from 36 s by a `periodic`
  source added to every input file. c settles near 10, so STDP is off from about 36.05 s.

Accuracy by 28.8 s bin (200 s, seeds 1–4; 10 and 20 Hz from copies of the noisy input file with the rate changed):

| Noise per pixel | Network | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | as built | 100% | 100% | 98% | 90% | 77% | 71% |
| none | learning off | 100% | 100% | 100% | 100% | 100% | 100% |
| 2.5 Hz | as built | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | learning off | 100% | 100% | 100% | 100% | 100% | 100% |
| 5 Hz | as built | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | learning off | 100% | 100% | 100% | 100% | 100% | 100% |
| 10 Hz | learning off | 100% | 100% | 100% | 100% | 100% | 100% |
| 20 Hz | learning off | 100% | 100% | 99% | 99% | 100% | 100% |

Lead with learning off: about 135 spikes per presentation throughout at 0–5 Hz, about 130 at 10 Hz and about 107 at
20 Hz (as built: 60 by the end with no noise, negative from about 94 s at 2.5 Hz).

- **The weights don't change at all after 36 s**: own pixels 1.20, other pixels 0.20, identical to 4 decimal places
  from 43 s to 200 s at every noise level.
- **The short-term noise limit was also drift.** The project notes found 20 Hz of noise failing within 14 s of
  training (6–8 of 12 right in plain recall, 0–2 of 12 with pixels missing). With learning off, the same noise gives
  48 of 48 in both windows. Learning under heavy noise spoils the weights within seconds; the trained network itself
  tolerates it.
- The extra neuron changes the run's random numbers, so spikes differ from `engrams` for the same seed, but training
  works just as well.
- Cost: nothing is learned after 36 s. For train-then-test experiments that's the point. For learning that comes back
  on when needed, use the three-factor form (`eligibility_time` + `learning_rate`, with the teacher driving the gate),
  or the `engram-soft-stdp` approach.

## Q1: stability to noise

**The noise problem is mostly a learning problem.** Right after training, as built, the network gets every presentation
right with up to about 5–6 Hz of noise on every pixel (project notes, finding 1). It fails over time because noise
feeds the drift. So:

1. **Freeze learning after training** (see Q3; done in `engrams-learning-off-neuromodulator`). With learning off the
   network holds 99–100% to 200 s at up to 20 Hz of noise per pixel, far beyond the short-term limit in the project
   notes. That limit was measured with learning on.
2. **If learning stays on:** `stdp_soft` with a 40 ms depression window and damping-only homeostasis gives the
   longest tolerance tried (2.5 Hz: at least 96% to 180 s; 5 Hz: at least 90% to 122 s). See `engram-soft-stdp`. Add weight decay toward a low equilibrium
   (`decay=(time=…)`, `equilibrium=0.1`) so that only pixels that are paired *often* can stay strong. Not yet tried in
   combination with soft bounds. The project's own trial of decay alone (60 s, toward the initial weight) helped without
   noise but not at 5 Hz. With soft bounds the decay can be shorter (10–20 s), since the learned weights recover at each
   presentation.
3. **Make noise less able to fire an engram right away:**
   - Have pixels outside a symbol count against it, not just add less: a plastic pixel → interneuron → engram
     pathway that learns to inhibit an engram from pixels that aren't in its symbol.
   - Require coincidence: lower the pixel weights relative to the engram threshold and lean on the recurrent binding,
     so a few scattered noise spikes can't start an engram but a whole symbol can.
   - Code redundantly: with a factorised code (Q2) and more groups than needed, one wrong group doesn't make the
     symbol wrong.

## Q2: more symbols than engrams

With one engram per symbol and winner-takes-all, the number of symbols is at most the number of engrams. Two ways
past that:

### Factorised code (recommended first)

Split the engram neurons into several small winner-takes-all groups, each with its own inhibitory pool. A symbol is
coded by one winner in each group.

- 3 groups of 4 engrams (12 engrams of 4 neurons, or keep 8 each) give 4³ = 64 codes.
- Training is the same: the teacher fires one engram in each group.
- Each engram now has to respond to *every* symbol whose code includes it. So assign codes so that symbols sharing an
  engram also share pixels (an engram becomes a feature detector: "has a vertical bar on the left"). A random
  assignment may ask an engram to respond to symbols with nothing in common, which a single layer of pixel → engram
  weights can't do.
- Adding a group beyond what's needed gives error correction (helps Q1).
- Needs nothing new from the engine: more populations, more inhibitory pools, a teacher formula per group.

### Overlapping sparse assemblies

Replace the labeled engrams with one pool of, say, 60–100 neurons, global inhibition tuned so about k of them fire,
and assign each symbol a random set of k neurons.

- The same neuron belongs to several assemblies, so the fixed all-to-all `binding` inside an engram doesn't work. The
  engram → engram synapses must learn (STDP; allowed by the engine).
- Capacity for sparse binary assemblies is of the order of N²/k² patterns (Willshaw-style), far more than N/k.
- Needs a readout: decode which set fired, or add a small output layer that learns from it.
- More tuning: the inhibition must keep about k neurons active, and recurrent learning can merge assemblies.

### Limit: the retina

The six symbols were chosen from twelve to keep their overlap low (at most 55% of the smaller glyph's pixels). More
symbols on a 5 × 7 grid means more overlap, and overlap is what made engram-2 fragile. A larger retina, or input
features in place of raw pixels, would help either scheme.

## Q3: recall that stays accurate for longer

1. **Gate learning (recommended).** Two ways, both supported now:
   - **Plasticity gain (smallest change; training unchanged).** Add `modulators=[(name=consolidate, clearance_time=…,
     reach=…)]`, a few `gate` neurons with `releases=[(modulator=consolidate, amount=1)]` driven by an input source
     from 36 s on, and on the engram type `receptors=[(modulator=consolidate, plasticity_gain=-1)]`. STDP is multiplied
     by `max(0, 1 − c)`, so once the concentration is at 1 or more it stops. Make sure the gate fires often enough for
     its `clearance_time`, and that `reach`/`falloff` cover all 48 engram neurons, or some will keep learning.
   - **Three-factor (learning only while taught).** On the engram type
     `receptors=[(modulator=learn, eligibility_time=…, learning_rate=…)]`, and have the teacher source also drive a gate
     neuron that releases `learn`. STDP only marks synapses; weights change only while the teacher is on. Needs
     `learning_rate` tuned. `test-data/topics/basics/reward` is a working example.
   - Either way the weights stop changing at 36 s. **Tried with the plasticity gain**
     (`engrams-learning-off-neuromodulator`): 100% to 200 s at every noise level up to 10 Hz, 99–100% at 20 Hz.
2. **If learning stays on:** `stdp_soft`, a 40 ms depression window, and homeostasis that only damps
   (`engram-soft-stdp`). Without noise `stdp_soft` alone holds to 200 s. With noise the combination holds much longer
   but still decays at 5 Hz. Next would be weight decay toward a low equilibrium, and switching homeostasis on only
   after training to remove the dip.
3. **Rehearsal.** Turn the teacher back on briefly now and then (a "replay" every 30–60 s). This only helps if it
   lowers the other-pixel weights. With the current rule a teacher only raises the own-pixel weights, which are already
   at their equilibrium, so it's unlikely to help unless depression for silent pixels is added. Low priority.

## Recommendations

In order:

1. **Gate learning with `plasticity_gain`.** Done in `engrams-learning-off-neuromodulator`: it holds 100% throughout
   at 0 / 2.5 / 5 / 10 Hz and 99–100% at 20 Hz, so the decay problem is solved for this train-then-test experiment.
   This is the version to build on (for example for the factorised code in Q2).
2. **For continual learning,** start from `engram-soft-stdp` (`stdp_soft`, a 40 ms depression window, damping-only
   homeostasis). Never let homeostasis raise excitability above normal in this network. Next, try weight decay toward a
   low equilibrium (10–20 s) to handle 5 Hz noise, and turning homeostasis on only after training to remove the dip.
3. **For more symbols,** build the factorised code next (3 groups × 4 engrams), with code assignments chosen by shared
   pixels.
4. Correct the project notes: the engine can switch learning off (neuromodulation), and the "Open questions" list
   should be updated with the soft-bound results above.

## How it was measured

- The same harness as the project notes (from the `spikes-dev` session): a Playwright spec that uses the repo's
  TypeScript client (`WebSocketClient`) and the app's own input-file parser (`parseInputFile`, `engineSources`). For
  each input file and seed it creates a session from the `.boo`, builds it (2 shards, seed n), sets the file's
  sources, then steps 600 ms (one presentation) 333 times (200 s). After each step it reads each engram neuron's
  cumulative spike count from `queryNeuron`; every 12 steps it averages the incoming weights from own and other pixels.
- **Right:** the shown symbol's engram fired strictly more than every other, and fired at all. **Lead:** its spikes
  minus the best other engram's, per presentation.
- Seeds 1–4 for every variant, the same seeds as the "as built" numbers (from the project notes' `long.json`).
- Variants were made from the engrams `network.boo` by changing only the learning rule (`rule=`), `depression_time`,
  and adding `homeostasis` to the `engram` type.
- Noise: the project's `learn-and-recall-some-noise` (2.5 Hz) and `learn-and-recall-noisy` (5 Hz) input files,
  Poisson spikes on every pixel from 36 s.
