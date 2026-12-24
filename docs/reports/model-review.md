# Is the model built on solid principles? An adversarial review

Review of the engine's neuron, synapse and learning models and of the engram-ei project built on them (2026-12-18),
looking for fixes that were added to make training work rather than because they are right. Three independent
reviews, each told to be adversarial and to cite code:

- [model-review/neurons.md](model-review/neurons.md): the membrane model, adaptation, intrinsic plasticity,
  modulator receptors, slow currents, numerics (findings N1–N19);
- [model-review/synapses.md](model-review/synapses.md): STDP, bounds, normalization, iSTDP, short-term plasticity,
  neuromodulated learning, wiring, saved weights (S1–S19);
- [model-review/engram-ei.md](model-review/engram-ei.md): the project's fixes, structures, protocols and claims
  (P1–P30), with the principled core and a removal plan.

Small checks they ran are in [model-review/checks/](model-review/checks/). I re-read the code for the findings the
plan below rests on (N1, N2, N5, S1, S4, S6, S7, S9, P1); all held.

## Verdict

**The machinery is sound; the model on top of it is held up by tuned knobs.**

What is solid: the event engine is exact between events and deterministic (bit-identical spikes on 1 and 3 shards);
delays are right; the slow-current kernels, Tsodyks–Markram short-term plasticity, Vogels iSTDP (with the corrected
balance point for its pairing scheme), subtractive normalization, three-factor catch-up and random wiring are all
implemented correctly. The project's step 1 network and step 7's always-learning, normalized network are principled.

What isn't: the network's stability and most of its later functions come from five things that were tuned or timed by
hand to make an experiment work.

1. **A hard cap on each E→E weight is the real stabilizer** (P2, S3). Additive STDP with hard bounds piles weights up
   at the cap, so the cap *is* the memory's strength, and it was set (2.5 → 1.8 mV, on seed 1) just below where
   assemblies latch. The same for `ee_dense` (0.3), `ee_seq` (1.5) and `ee_fast` (1.0).
2. **The learning gate is the experimenter's switch** (P1, S5, N9). The input files make the gate neuron fire except
   while the teacher drive is on, so E→E learning happens exactly during encoding. It is routed through a 100 Hz
   Poisson neuron, which leaks about 1% learning when "off". Step 7 already showed the network can learn always on.
3. **The rate threshold of the STDP rule is fixed** (P3, S4). Synapses grow onto cells firing above about 12 Hz only
   because the engine pairs each input with the nearest receiver spike (Izhikevich & Desai 2003); with all-to-all
   pairing the same parameters depress at every rate. A fixed threshold can't stabilize anything on its own (Zenke et
   al. 2013), hence 1 and 2.
4. **Functions are added as parallel synapse sets and hand-wired structure** (P7, P14–P16). `ee_seq`, `ee_dense`,
   `ee_fast`, `ie_more` and `ie_anti` are separate random graphs over the same cells, each with its own rule and cap;
   `ee_dense`, the inhibitory engram (`inhX`, `disX`) and the relay are wired from the assembly labels.
5. **Timing and control come from outside** (P8–P11). The sequence layer's 100 ms delay equals the readout pulses'
   period and the training spacing minus the element; step 8's write window, wipe (`decay_gain=50`) and clear pulse
   are timed by the input file, and without the wipe working memory runs away from trial 2 on every seed.

And under everything, the **membrane model has one parameter doing four jobs** (N1): the leak goes to a hard-coded
0 mV, and `resting_potential` is really the floor, the reset and the refractory clamp. At −10 mV the floor binds in 8%
of updates at baseline: it is a hard-clipping inhibitory reversal tied to the reset, which is why I→E weights of
6–30 mV are tolerable. Synapses are instantaneous jumps (no kinetics), which keeps recurrent E→E weights small (P18).

The evidence is also weaker than the notes say (P26, P27): most parameters were tuned on seed 1, the step 9d–9f ratios
grew largely because no-cue answers fell (the cued answers fell too), and the pause and relay results rest on five
trials per condition.

## Findings, by what to do about them

### Engine bugs: fix now (no effect on engram-ei)

| ID | Bug |
| --- | --- |
| S1 | `pattern=random, probability=0` wires every pair (`ln(1−p) = 0` in the geometric skips, `build.rs:318`). |
| S2 | Dale's law isn't enforced: a learning synapse with no lower limit crosses 0 and changes sign (0.5 → −5.9 mV in a check); `min<0` and negative initial weights are accepted. |
| S6 | Hard bounds gate by the rule's direction, not the change's: a negative "potentiation" amplitude is stopped at `max` (`stdp.rs:170`). The `anti` rule works only because its cap was set above its start. |
| N3, S15 | Membrane noise and weight noise aren't Ornstein–Uhlenbeck: their variance depends on how often events arrive (10.0 vs 0.33 at 0.5 and 50 ms gaps; exact: 10). Stickiness depends on how often a synapse is touched. |
| N7 | Homeostasis and intrinsic decay are split-integrated, not exact as documented (−1.26 vs −0.92 mV over 100 ms). |
| N10 | The post-spike wake-up counts a direct-potential modulator twice (`neuron.rs:835`): late or missed spikes with a negative one. |
| N4 | The floor is applied only at events, so with slow currents the same input gives different trajectories depending on unrelated events (−10.0 vs −8.9 mV). |
| S17 | Receptor limits are silent: rule index ≥ 64 never matches; a fifth targeted receptor is dropped in release builds. |

### Engine special cases added for one experiment: remove or make explicit

| ID | Special case | Change |
| --- | --- | --- |
| S9 | `istdp` is hard-coded to ignore neuromodulation (added for step 5). | Treat all rules alike; a model that wants iSTDP ungated leaves it out of the receptor's `rules`. |
| S7 | The input that makes a neuron fire skips its own depression: a small bias toward strong synapses. | Apply it. |
| N5, S13 | A "rise-time" spike delay (v1, default 2 ms) that grows with distance to threshold, so recorded spike time, arrival time and the time STDP uses disagree by up to about 4 ms. | Default 0; give synapses kinetics instead if latency matters. |
| N2, N8 | Exc-cell adaptation is the homeostasis machinery with a 20 ms window and a 0 mV cap, sharing its state with LTP-IE; LTP-IE saturates through `exp(b)` with b in mV. The engine now also has a real `adaptation` current. | One mechanism: a spike-triggered `threshold_adaptation=(amount, time)` (exact) or the `adaptation` current; separate state for homeostasis and LTP-IE. |
| N6, N13, N16 | v1 legacies: a singular `−η₀/s` refractoriness whose documented "area" is infinite; a bistable cap at threshold; defaults of τm 250 ms, refractory 20 ms, floor 0 mV (inhibition can't hyperpolarize). | Exponential kernel or none; cortical defaults. |
| S12 | `--load-weights` restores weights only (not equilibria, intrinsic state, STP, modulators), and `istdp` keeps learning in "learning-off" tests. | Restore per-synapse equilibria and intrinsic state, warn on clamped weights, add a run-level "freeze plasticity" switch. |

### Modelling shortcuts in the engine: replace with standard models

| ID | Shortcut | Principled model |
| --- | --- | --- |
| N1, P17 | Current-based LIF with delta synapses; leak to 0; `resting_potential` = floor = reset = refractory clamp. | Separate leak reversal, reset and inhibitory reversal; conductance-based synapses (excitatory and inhibitory reversals), as in Vogels et al. 2011 and Litwin-Kumar & Doiron 2014. A cheaper step: an explicit inhibitory reversal that scales IPSPs instead of a floor. |
| P18, S14 | Synapses are instantaneous jumps; only `current=(time=…)` has a time course. | Exponential AMPA / GABA-A currents (or conductances) of a few ms; the exact kernels already exist in `currents.rs`. |
| S3, S16 | Additive STDP with hard bounds: the bound is the operating point. `stdp_soft` scales by room in mV, so its strength depends on the bound's units. | Gütig et al. 2003 μ-family (additive to multiplicative); the cap becomes a safety bound far above the operating range. |
| S4, P3 | Pairing scheme implicit (nearest spike), threshold fixed. | `pairing=nearest|all` stated; a triplet rule with a sliding or homeostatic LTD term (Pfister & Gerstner 2006; Zenke et al. 2013, 2015) or the Clopath et al. 2010 voltage rule. |
| S8 | Normalization: subtractive, instant, only at spikes, target tied to the initial weights. | Keep (Litwin-Kumar & Doiron 2014); add a multiplicative option, a time constant and an explicit target. |
| N9, S5 | The learning gate is a spiking neuron. | A protocol-level plasticity schedule when the experimenter controls learning, or a third factor the network computes, through the existing `ThreeFactor` rule with eligibility traces. |
| N12 | The NMDA-like voltage gate (slope 2 mV) is about 8× steeper than the Mg²⁺ block, with no driving force. | Jahr–Stevens block with a real voltage scale (needs N1). |

### Project-level fixes (engram-ei): remove, or label as experimenter control

| ID | Fix | Status after review |
| --- | --- | --- |
| P1 | Gate timed to the teacher drive | Harmful: an oracle. Replace with always-on learning (step 7) |
| P2, P4 | Caps tuned to just below latching; soft bounds rejected after one confounded test | Ad hoc. Retest with normalization and soft bounds |
| P5, P13 | iSTDP never at its 5 Hz target (assemblies 6–9 Hz, engram 1 Hz); `ie_more` helps only while iSTDP is out of equilibrium | Results depend on phase lengths. Report iSTDP's state; test long pre-runs |
| P6 | Homeostasis as adaptation | Defensible in effect; swap for one adaptation mechanism |
| P7 | Parallel synapse layers (`ee_seq`, `ee_dense`, `ee_fast`, `ie_more`, `ie_anti`) | Harmful: each doubles anatomy. One synapse with fast and slow components (Benna & Fusi 2016) |
| P8, P9 | Delay = pulse period = spacing − element; pulse rate tuned on seed 1 | Harmful: the timing is built in. Jitter and off-resonance controls |
| P10–P12 | Step 8's write window, wipe, clear pulse, anti-Hebbian layer | Harmful: working memory is orchestrated. Rebuild with always-on fast plasticity or facilitation |
| P14–P16 | `ee_dense`, inhibitory engram and relay wired from assembly labels | Harmful: the wiring knows the answer. Learn E–I assemblies (plastic E→I + iSTDP, Mackwood et al. 2021) |
| P19 | Whether the new inh cells get background depends on writing `inh` rather than `inh-` | Ad hoc, and it flips a result. Declare background per population |
| P20 | Test-only runs add untrained parts to trained weights | Fine as acute perturbations, if labelled so |
| P21, P22 | Imposed patterns; compressed timescales | Defensible simplifications |
| P26, P27 | Seed-1 tuning; ratio measures with falling denominators; seeds × trials counted as trials | Fix the measures before any new claim |

## The principled core

What later work should be rebuilt on, and nothing else:
1. the step 1 network (LIF, 1000 E / 250 I, p = 0.1, Poisson background, asynchronous irregular at about 4.5 Hz),
   once the membrane model is fixed (separate rest, reset and inhibitory reversal; synaptic kinetics);
2. E→E STDP always on, stabilized by normalization (and, after the engine work, a sliding-threshold rule and soft
   bounds), with a cap only as a distant safety bound;
3. iSTDP on I→E, with its state reported and its timescale fast enough to settle within a protocol;
4. one adaptation mechanism; Tsodyks–Markram short-term plasticity where short-term dynamics are needed;
5. imposed assemblies of a free size, with no assembly-specific wiring.

Step 7 (`variants/step7-normalize.boo`, ungated) already meets most of this: three assemblies stayed separate for
5–10 min on seeds 1–3, with weaker recall. That cost is a result, not a reason to go back to the gate.

## Proposed plan

| Phase | Work | Cost | Effect on engram-ei |
| --- | --- | --- | --- |
| 0. Engine bugs | S1, S2, S6, N3, S15, N7, N10, S17 (+ tests) | Small | None |
| 1. Honest measures | Differences (cue − no cue) with confidence intervals over seeds; seeds as the unit; ≥ 20 pause trials; held-out seeds 4–6 for every "best" network; restate 9d–9f | Small (re-analysis plus a few runs) | Some claims shrink |
| 2. Engine special cases | Drop the `istdp` exemption and the skipped depression; rise delay 0 by default; one adaptation mechanism; freeze switch and fuller weight loading; cortical defaults | Small–medium | Small retunes; re-check step 1 |
| 3. Engine models | Membrane: separate rest / reset / inhibitory reversal, then conductances; synaptic kinetics; μ soft bounds; explicit pairing; triplet rule with sliding LTD; normalization options; plasticity schedule in the protocol | Medium–large | Every step must be retuned from step 1 |
| 4. Rebuild the core | Steps 1, 2, 5, 7 on the new models, always learning, no gate, caps as safety bounds, seeds 1–5 | Large (many 4-min to 1-h runs) | Replaces steps 2–7 |
| 5. Re-derive the functions | Recall and linking; working memory without write window or wipe; sequences without the delay-equals-clock design (with jitter controls), from learned rather than wired structure | Large, open-ended | Replaces steps 8–9f; some functions may not come back |

**Follow-on engine work (after phase 4, not yet scheduled):**
- **One synapse with fast and slow components** (Benna & Fusi 2016) to replace the parallel synapse sets (`ee_seq`,
  `ee_dense`, `ee_fast`, `ie_more`, `ie_anti`), each of which doubles the anatomy (P7). This needs per-synapse state
  for several components, each with its own rule, bounds and decay, plus saving and loading them.
- **Learned E–I assemblies** (plastic E→I with iSTDP, Mackwood et al. 2021) to replace the hand-wired inhibitory
  engram (`inhX`, `disX`) and relay (P14–P16). This needs E→I plasticity with a rule that pairs it with iSTDP, and a
  test that assembly-specific inhibition forms without being wired by label.
- **Timing carried by the network** rather than by a delay matched to the clock (P8, P9). The clock-robustness
  controls show that the clocked chain replays only at the trained period, and learns only when the training spacing
  suits the delay. Candidates: delays spread over a range, with learning that selects those matching the spacing
  (polychronization, Izhikevich 2006; delay plasticity), or slow synaptic currents that bridge a gap of any length.
  This needs per-synapse delays drawn from a distribution (or learned), and a test with jittered training.
- **Background declared per population** rather than chosen by a name prefix (P19). The engine already allows this;
  the project's input files need changing.

Phases 0–2 can be done without retuning the project. Phase 3 is the decision point: it makes the existing results
non-reproducible on the new engine (keep the current engine behaviour available, e.g. as the default with the new
models opt-in, so the notebook still runs).

## Status

**Phase 0 (engine bugs): done.**
- S1: `probability=0` wires no one (`build.rs`, test).
- S2: a weight is a magnitude. Learning, decay and noise never take it below 0; a drawn weight below 0 is 0; `min` below 0 is an error.
- S6: hard and soft bounds gate by the direction of the change. A negative amplitude heads for `min` and stops there; `stdp_soft` scales it by `w − min`.
- N3, S15: membrane noise (integrators) and weight noise are exact Ornstein–Uhlenbeck. The variance no longer depends on how often events come: it is `σ²·Δ` for short gaps and saturates at `σ²τ/2`. Resonators keep the random-walk form. Stickiness keeps its v1 meaning.
- N7: homeostasis and the fade of `b` are integrated exactly together (one kernel for any `τ_b`, `τ_r`, equal or infinite). The bounds are applied at events.
- N10: the post-spike wake-up no longer counts a direct-potential modulator twice.
- N4: documented (the floor acts at events). The opt-in membrane of phase 3 removes the need for a floor.
- S17: already validated (a rule index of 64 or more, and too many targeted receptors, are errors).

None of this changes engram-ei: every neuron type there sets `membrane_noise=0 mV`, no synapse has weight noise,
no `min` is negative, and no rule has a negative amplitude below its start. Sample networks with the default
noise of 0.1 mV/√ms do change: after a quiet spell longer than about a membrane time constant, the noise a neuron
gets is now bounded by `0.1·√(τ/2)` instead of growing with the gap.

**Phase 2 (engine special cases): done.**
- S9: no rule ignores neuromodulation. A receptor without `rules` acts on every rule, `istdp` included, and
  three-factor learning respects `rules` too. The engram-ei networks now name their E→E rules in the gating
  receptor (`rules=stdp_ee` or `rules=[stdp_seq, stdp_ee]`), which keeps `istdp` ungated as before: same behaviour,
  now stated in the network.
- S7: the input that makes a neuron fire is depressed for the previous spike like any other input, then potentiated
  at the new spike. This changes learning slightly wherever a neuron fires soon after a previous spike.
- N5, S13, N6, N16: `defaults=cortical` (top-level key) gives a 20 ms membrane, a 2 ms refractory period, and no
  refractoriness kernel, rise delay or noise unless asked for. `defaults=v1`, the default, keeps the original values
  so older networks reproduce. An exponential relative-refractoriness kernel is `threshold_adaptation` with a short
  time.
- N2, N8: `threshold_adaptation=(amount, time)` is a spike-triggered threshold rise, solved exactly and included in
  the crossing prediction. Homeostasis keeps its own shift `h`, apart from LTP-IE's `b`. LTP-IE takes an optional
  `ceiling`, a soft bound in mV. engram-ei still uses homeostasis as adaptation; switching it is a retune (phase 4).
- S12: `--freeze-plasticity` builds a test run with no learning of any kind (decay and noise stay). Weights files
  carry equilibria and intrinsic and homeostatic shifts, and loading warns about weights outside the limits.
- N13 (the bistable cap at threshold) is left as v1 behaviour, as documented.

**Phase 3 (engine models): done, all opt-in.** Every new model is off unless a description asks for it, so
existing networks, the engram-ei notebook included, run as before.
- N1, P17: `leak_reversal`, `reset_potential` (with `resting_potential` as a floor only), and
  `excitatory_reversal` / `inhibitory_reversal`: each synaptic jump is scaled by its driving force,
  `w·(E − V)/(E − E_L)`, the exact effect of a brief conductance pulse, never past `E`. A slow (`current`) synapse
  takes the driving force at arrival.
- P18, S14: synaptic kinetics are `current=(time=…)` (exact exponential currents, already in the engine); a few ms
  gives AMPA or GABA-A time courses.
- N12: `current=(…, magnesium=1)` is the Jahr–Stevens Mg²⁺ block (slope about 16 mV), for real potentials.
- S3, S16: `rule=stdp_mu` (Gütig et al. 2003), with changes scaled by the fraction of the range left, to the
  power μ, so units no longer matter.
- S4, P3: the other rules are documented as nearest-neighbour. `rule=stdp_triplet` is the all-to-all triplet rule
  (Pfister & Gerstner 2006), with optional sliding depression toward a target rate (`homeostatic_rate`). With
  `triplet_potentiation=0` it is all-to-all pair STDP.
- S8: `normalization=(mode=multiplicative, target=…, time=…)`; synapses with the same settings form a group.
- N9, S5: a plasticity schedule set by the protocol (`Session::set_plasticity_schedule`, CLI
  `--plasticity 0s:1,60s:0`), a pure function of time, instead of a gate neuron; `--freeze-plasticity` for whole
  test runs.

`test-data/examples/cortical-ei.boo` puts these together: the step-1 network with cortical defaults, real potentials,
conductance-like synapses, triplet E→E learning with sliding depression and multiplicative normalization, and
iSTDP. Over 60 s of Poisson background (seed 1) it stays asynchronous and irregular with learning on: exc 5.5 Hz in
every 10 s window (CV 0.88, χ 0.055), inh 2.7 Hz. E→E weights spread unimodally around their start (0.30 → 0.30 ±
0.08, 0.6 % at 0, maximum 1.2 against a safety limit of 3), and I→E weights settle near 2.9. No cap is an operating
point.

**Phase 4 (the core rebuilt): done for steps 2, 5 and 7.** `engram-core/core.boo` (split from engram-ei) is the step 1 network
on the principled models: cortical defaults, reversal potentials, the triplet rule with multiplicative
normalization on E→E (no sliding depression, which blocked learning), and `istdp`. Learning is always on, with no
gate, no cap as an operating point (the 10 mV limit is reached by 3–11 of 100,246 synapses), and no homeostasis as
adaptation. Seeds 1–5 (engram-ei notes, "Phase 4"):
- step 2: recall about twice as strong as the gated network's (an 80% cue adds 2.5–2.7 spikes per uncued cell), and
  the network stays asynchronous (χ ≈ 0.06);
- step 5: an assembly with no shared cells is fully separate (0.00–0.01 mV to the others), but B and C, which share
  20 cells, merge;
- step 7: stable for 10 minutes. Recall holds, idle rates converge to 5–7 Hz, and nothing runs away.

The run page's activity, synchrony and learning-matrix charts show the merge happening during C's encoding, and A's
spontaneous reactivations. Next: learned E→I inhibition (the follow-on below) to keep overlapping assemblies apart,
then phase 5.

**Clock robustness (P8, P9): done; the clock is a demonstration, not a mechanism.** `step9-big` (engram-ei notes,
"Clock robustness") was tested with readout pulses off the 100 ms period (seeds 1–6), and trained with other spacings
(seeds 1–3, tested at 100 ms). The measures are cue − no-cue spikes per cell. The baseline is B 2.19 on the first
pulse and C 0.98 on the second.
- Pulses every 70 or 130 ms: B 0.94 or 0.56, and C 0.
- Spacing jittered over 50–150 ms: B 0.51 (0.22–0.75 by seed), C 0.08 [−0.07, 0.24].
- A 60 ms spacing, where A's delayed spikes reach B after B: nothing (B −0.08).
- A 140 ms spacing, still causal through the delay: mostly kept (B 1.59, C 0.68).

The order is learned, but replay needs the readout period to equal the delay. The fix is engine work, added to the
follow-on list: timing the network carries itself.

**Phase 1 (honest measures): done.** The project notes now have a "Phase 1: honest measures" section. Steps 9d–9f
are measured as cue − no-cue differences, with seeds as the unit (95% t intervals), paired comparisons by seed, and
20 trials per condition for the half cue and pause. `step9-big` and `step9-big-disinh` were retrained on the fixed
engine for seeds 1–6, with seeds 4–6 held out; the tools are `code/honest_stats.py` and `code/phase1_figure.py`.

What holds:
- larger assemblies complete (+28 Hz in the uncued half; the old ratio is 0.45, and 0.42 on held-out seeds);
- the inhibitory engram doubles C's extra answer two elements on (+1.0 spikes per cell, full cue, held out too).
  It costs 9 Hz of completion and adds nothing measurable to B's.

What doesn't:
- step 9d's "doubled handover" came only from the denominator (B's extra answer changed by −0.05 [−0.35, 0.25]);
- the 120-cell hand-wired relay doesn't carry a cue over the pause. C's answer after a cue to A is no larger than
  after no cue (+0.07 [−0.08, 0.22]); the relay raises C's answer whatever the cue.

Two other findings came out of the runs:
- the weights loader counted weights at a bound of 0.3 as out of limits, because they are saved as f32. It now
  compares as saved;
- `seq_weights.py` now reads SPKWTS03.
