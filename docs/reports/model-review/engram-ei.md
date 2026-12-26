# engram-ei: adversarial review of the project's modeling choices

Scope: project-level choices (fixes, parameters, structures, input protocols, engine features added for an experiment).
Neuron code and synapse/plasticity code are reviewed separately. Paths are relative to
`test-data/topics/engrams/engram-ei/` unless they start with `crates/` or `docs/network-language/`. "N:" means docs/notes.md.

## Summary

- **Steps 1 to 7 have a defensible core.** That core is a sparse LIF E-I network driven by fluctuations, Vogels iSTDP and
  subtractive normalization, with learning always on. It is `variants/step7-normalize.boo` run without the gate, and it
  is the most principled network the project produced. The project dropped it because gated recall was weaker
  (N:756-760). Steps 8 and 9 were built instead on `network.boo`, which needs a hard cap tuned to the latching point
  and a learning switch timed by the experimenter.
- **Stability rests on three things, two of them hand-set.** First, a per-synapse hard cap (1.8 mV) set just below the
  latching point of an 80-cell, p=0.1 assembly, on seed 1. Second, a plasticity gate the input file switches on exactly
  while the teacher drive is on. Third, iSTDP, which is never at its 5 Hz equilibrium in any measured state: assemblies
  idle at 6–9 Hz, background at 4.5 Hz, the step 9d engram at about 1 Hz. So its effect depends on how long each
  protocol phase lasts.
- **From step 8 on, most of the "function" is supplied from outside or wired in by hand.** Write windows (freezer),
  wipes (forget, decay_gain=50), clear pulses, a global clock, a delay equal to the clock period and to the training
  spacing, and connectivity that knows the assemblies (ee_dense, inhX→X, X→disX, disA→inhB). The replay and pause
  results are largely properties of this scaffolding.
- **Three or four separate synapse "layers" join the same cells, each with its own rule, cap and delay.** They are
  independent random graphs (`crates/spikes-network/src/build.rs:592`, with the duplicate-count key in
  `crates/spikes-dna/src/description.rs:237`), not components of one synapse. Each roughly doubles E→E anatomy.
- **The headline ratios are inflated.** Many step 9d–9f gains are smaller denominators (quieter no-cue answers), not
  larger answers. Most parameters were tuned on seed 1, and pause/relay results rest on 5 trials.

## Findings

Severity: **H** = harmful (masks a failure or encodes the answer); **A** = unprincipled / ad hoc; **D** = defensible
simplification; **P** = principled.

| ID | Sev | What + where | Why introduced | Principled alternative | Validation experiment | Dependants |
|---|---|---|---|---|---|---|
| P1 | H | **Plasticity gate driven by the input file.** `gate` neuron + `consolidate` with `plasticity_gain=-1` (network.boo:16-30). `make_inputs.py:55-66` writes formulas such as `1 - encoding*pulse(2000,1000)` (l.654, 676) and `... - training` (l.611). E→E learns exactly while the teacher drive is on, and not in the 1 s gaps. | Step 2: learning always on ignited the network (N:315-370). Step 5: binding between encodings (N:429-432). | An unsupervised, always-on stabilized rule: normalization + iSTDP (Litwin-Kumar & Doiron 2014), or triplet STDP with a fast homeostatic/heterosynaptic term (Zenke et al. 2013, 2015). Or a third factor *computed by the network* (novelty from prediction error or input-driven activity; Frémaux & Gerstner 2016), not an oracle. | Re-run steps 5, 6 and 9 (clocked) on step7-normalize with the gate never firing, seeds 1–5. The project already has the step 5 and step 7 version (N:731-741: cross-talk ≤0.06, recall 0.19–0.41). | Every result in steps 2–6 and 8–9. Step 7 (normalize) is the only gate-free result. |
| P2 | A | **The E→E hard cap is the main guard against latching and binding.** ee max 1.8 mV (network.boo:43); ee_dense max 0.3 (step9-big-disinh.boo:112); ee_seq max 1.5 (l.106); ee_fast max 1.0 (step8-forget:69). | 2.5→1.8 mV picked from a seed-1 two-assembly table (N:438-446). Latching sets in at about 3 mV (N:403-405, 841). ee_dense at 1.8 latched, so it was capped at 0.3 (N:1563-1578). | Latching depends on the *total* recurrent input k·w, not on w. Constrain the total: normalization (already in the engine) plus soft or weight-dependent bounds (van Rossum et al. 2000; Gütig et al. 2003, μ≈0.5), so that the bound is not the operating point. | With normalization on, raise every cap to 5 mV and check whether latching and binding come back (steps 4, 5, 9e). Measure the distribution of weights at the cap: if most within-assembly weights sit at the cap, the cap *is* the memory. | 5–9f. Every "below the latching point" choice. |
| P3 | D→A | **A depression window 2× the potentiation window as a rate threshold** (stdp_ee 0.02×20 ms / 0.012×40 ms, network.boo:55; N:349-358). | Step 2: limit A→rest growth. Synapses grow onto cells firing above about 12 Hz. | The threshold exists only because of the engine's nearest-spike pairing (`docs/network-language/synapses.md`: "only the receiver's most recent spike counts"). With all-to-all pairing A+τ+ = 0.40 < A−τ− = 0.48, so uncorrelated pairs depress at every rate. This is the Izhikevich & Desai (2003) BCM equivalence, but with a *fixed* threshold. BCM is stable only with a sliding threshold (Bienenstock et al. 1982). Zenke et al. (2013) show a fixed-threshold rule needs fast homeostasis, which this network lacks, hence P1/P2. Replace with a triplet rule (Pfister & Gerstner 2006) or a voltage-based rule (Clopath et al. 2010) with a sliding threshold. | (a) Measure dw/dt against r_post for background synapses in an ungated run, to confirm the 12 Hz crossing. (b) Triplet rule with a sliding threshold, ungated, steps 2/5/7. | All E→E learning. Step 8a runaway analysis (N:821-823). The persistent-vs-burst conclusions. |
| P4 | A | **Soft bounds rejected after a confounded test.** stdp_soft was tried once: ungated, no iSTDP, equal windows (N:315-340). Hard bounds, the gate and the 2× window were then adopted together. | Step 2. | Re-test soft or μ-bounded STDP (Gütig 2003) with iSTDP and normalization, with and without the gate. | The step 2 table with stdp_soft, ungated, plus iSTDP + normalization, seeds 1–3. | The justification of the caps (P2). |
| P5 | A | **iSTDP "stabilizer" with a 5 Hz target that is never reached.** network.boo:54 (η 0.02, 5 Hz, ie 0–30 mV). It ignores neuromodulation by hard-coding (synapses.md, end). | Step 5 merging (N:478-537). η chosen on seed 1 (N:503-513). | The rule is principled (Vogels et al. 2011). But the observed rates (6–9 Hz assemblies, 4.5 Hz background drifting to 5.7 Hz, N:752-755; about 1 Hz engram, N:2014) show it acts as a slow transient integrator. Its role is encoding-time inhibitory potentiation (cf. Barron et al. 2017), not rate homeostasis. Either make it fast enough to equilibrate (Zenke 2013 timescale argument) or report its state. Make "ignores modulation" a per-rule option, not engine behavior. | Run each protocol with 2× and 4× longer idle phases before testing. If results change, they depend on iSTDP's transient state. Log the mean ie weight and the rate per group at each test. | 5–9f. Interacts with P13 (ie_more) and P19 (inhX). |
| P6 | D | **Homeostasis used as spike-frequency adaptation.** `homeostasis=(5 Hz, strength 0.5, window 20 ms, min −5, max_shift 0)` + `intrinsic_plasticity=(decay_time=150 ms)` (step9-clock.boo:42-43, and in every step 9 descendant). | Step 9: the engine had no adaptation current (N:1149-1156). | In effect a spike-triggered threshold adaptation (−0.5 mV per spike, τ≈150 ms, floor −5 mV). That is a standard model (adaptive threshold; Benda & Herz 2003). But it is built from two unrelated mechanisms, and it carries a rate term toward 5 Hz (+κ·r* drift). The engine now has `adaptation=(amount,time)`, used for `dis` cells but not exc. | Swap in `adaptation` (matched per-spike size and τ), retrain step9-big-disinh, seeds 1–3. Also run with adaptation off, to measure what it contributes (only one seed-1 row exists, N:1191). | 9 replay through 9f. |
| P7 | H | **Parallel synapse layers between the same cells.** ee + ee_seq (+ee_dense, +ee_fast); ie + ie_more (+ie_anti). Each is a separate `connections` entry drawn independently (build.rs:592; description.rs:237, where a duplicate counter changes the key). | Each was added when one rule couldn't do two jobs: order vs co-activity (N:1102-1119), fast vs slow memory (N:865-887), competition (N:888-912), amplification (N:1559-1578). | One synapse with multi-timescale state (fast + slow components: Benna & Fusi 2016; Ziegler et al. 2015 tag-trigger-consolidation), or dendritic compartments with distinct rules (Urbanczik & Senn 2014), on the *same* anatomical pairs. Doubling anatomy per function is not a model of anything. | Rebuild step 8 with w = w_slow + w_fast on the ee synapses, and step 9 with the sequence trace as a component of ee. Compare with the same total synapse count. Control: double ee's p, with no extra layer, to separate "more synapses" from "new rule". | 8, 9–9f. |
| P8 | H | **A 100 ms delay on ee_seq, matched to a 100 ms clock and a 130 ms training spacing.** step9-clock.boo:59. `SEQ_GAP_MS=100` gives onset spacing 30+100 ms. `SEQ_PULSE_OFFSET_MS=100`, pulses every 100 ms (make_inputs.py:520-540, 580-595). | The first replay design was won by the end of the chain (N:1167-1176). The delay stops it from running ahead within one pulse (N:1177-1184). | Sequence timing from slow synaptic or cellular dynamics: delayed/slow synapses in attractor networks (Sompolinsky & Kanter 1986; Kleinfeld 1986), latching dynamics with adaptation (Recanatesi et al. 2015), asymmetric Hebbian sequences (Gillett et al. 2020), heterogeneous delays with selection (Izhikevich 2006), learned timing from eligibility traces (Cone & Shouval 2021). Clocks that are themselves learned: Maes et al. 2020. | Jitter: give ee_seq delays drawn uniformly from 2–20 ms, or 50–150 ms. Test pulse periods of 80/120/150 ms against a 100 ms delay. If the handover falls to chance off-resonance, the result is the design, not learning. | All of 9–9f ("best chain" 9c–9f). |
| P9 | A | **Clock pulses to every exc cell** (120 Hz × 2.5 mV × 20 ms, every 100 ms). In step 9 they *drive* the chain, not just probe it. | The rhythm is a theta stand-in (N:1147-1156). 120 Hz was chosen on seed 1 so the primed assembly "answers most" (N:1203-1205). | A theta drive that modulates the network but whose period isn't tuned to a circuit latency (the project says so itself, N:1402-1404). For step 8 the readout ping is principled (Wolff et al. 2017 impulse "ping"). | Remove the pulses and test free-running replay (it failed, N:1612-1614). That failure is the real baseline. | 9 replay measures. |
| P10 | H | **Step 8: experimenter-timed write gate, wipe and clear.** freezer (open 1 s from each cue), forgetter with `decay_gain=50` on stdp_fast/anti (step8-forget.boo:46-49), 200 ms clear pulse at 400 Hz × 2.5 mV to all inh (make_inputs.py:286, 455-470). | Without the wipe, capacity and 16 s-decay runs ran away from trial 2 or 3 on every seed (N:1032-1034, 1038-1040). Without the freezer, items bound during the delay (N:906-912). | Write control by the network's own dynamics: always-on fast Hebbian plasticity with decay (Fiebig & Lansner 2017), or Tsodyks–Markram facilitation (Mongillo et al. 2008, U≈0.2, τF≈1.5 s), now in the engine but never re-run for step 8. Forgetting by interference or decay, not by a broadcast wipe. | Re-run wm-hold/distractor/capacity on the P1 core + TM facilitation on stronger assemblies, with no freezer, forgetter or clear. Report the runaway rate as an outcome. | All step 8 claims. step9-wm (9b). |
| P11 | A | **`decay_gain` engine feature** (receptor effect: a named synapse class decays 51× faster). | Built for P10 (N:1017-1022). | No known biological counterpart that selectively accelerates decay of one synapse class. Keep it as a tool, and label every use as experimenter control. | — | P10. |
| P12 | A | **Anti-Hebbian I→E layer** `ie_anti` (step8-forget.boo:74, 91). Rule: coincidence only depresses (A+=−0.15, A−=+0.15), with recovery by decay toward 1.5 mV. It runs alongside Hebbian iSTDP on `ie`. | Competition for WM (N:888-906). Carried into 9b. | Competition via learned E→I and I→E assemblies (Mackwood et al. 2021), or iSTDP alone. Two opposite rules on parallel I→E sets is ad hoc. | Already done in part: the fixed copy (`step9-inh`) does about as well (N:1645-1657). Do the same on step 8. | 8, step9-anti/wm. |
| P13 | A | **`ie_more`**, a fixed extra I→E set, 1.5 mV, p=0.1 (step9-big-disinh.boo:114, 138). | "More inhibition helps replay" (N:1636-1657). Kept in 9c+. | Equivalent to a larger initial ie, but iSTDP can't remove it. If iSTDP equilibrated, it would cancel extra inhibition by lowering ie. So the benefit can exist only while iSTDP is out of equilibrium (P5). | Long pre-run (e.g. 20 min of background before training) with and without ie_more. Expect the gap to shrink. | 9c–9f. |
| P14 | H | **`ee_dense`: extra connections within each pre-defined assembly** (sets A/B/C, p=0.2 or 0.4, cap 0.3; step9-big-disinh.boo:129-133). | Completion was too weak (N:1502-1533, 1559-1578). | Assembly-specific structure should be *learned*: structural plasticity (Fauth, Wörgötter & Tetzlaff 2015; Knoblauch & Sommer 2016), or come from allocation (step 6 pools). Larger assemblies alone did as well (9e, N:2083-2096). Note that step9-big still contains ee_dense. | step9-big without ee_dense; and with global ee p raised to 0.15 (balanced by iSTDP). Measure completion at matched cue size in cells, not in fraction. | 9b-dense, 9c–9f (every "best" network). |
| P15 | H | **Inhibitory engram hand-wired by assembly identity.** inhX→X fixed 4 mV p=0.3 (l.95, 142). Switch cells disX driven only by X through depressing synapses (U=0.5, 400 ms) plus adaptation 3 mV/100 ms (l.76-77, 98). | Global disinhibition wasn't selective (N:1972-1975). The dis cells latched, so depression and adaptation were added (N:1976-1979), tuned on seed-1 prototype weights. | Learn E-I assemblies with plastic E→I and I→E (Mackwood et al. 2021; Vogels 2011 memory section). VIP drive from top-down or cholinergic input (Pi et al. 2013), not local pyramids. | Replace inhX/disX with plastic E→I + iSTDP, then test whether assembly-specific inhibition emerges and whether 9d's "cleaner chain" survives. | 9d–9f. |
| P16 | H | **Relay wired by hand:** disA→inhB, disB→inhC, slow 300 ms, 12 mV (step9-big-relay.boo:110 and connections). Test-only: added untrained to trained weights. | Carry the sequence over a 300 ms pause (N:2103-2129). | Learned order. The learned version failed (N:2234-2260). The honest status: not achieved. | More trials (≥20 per condition) and seeds 1–5. Shuffle control: wire disA→inhC instead. If C still "remembers", the effect is an unspecific release. | 9e/9f pause claims. |
| P17 | D | **Resting −10 mV as a floor, leak toward 0** (network.boo:19-21; `docs/network-language/neurons.md`:36-56). | Let inhibition pull below 0 (step 1). | A crude E_GABA about 10 mV below the leak equilibrium. Defensible, but it clips: an ie of 6–30 mV saturates after one or two spikes. iSTDP's symmetric window also strengthens inhibition arriving just after a receiver spike, when the cell sits at the reset floor and that inhibition has no effect. Prefer conductance-based synapses with reversal potentials (as in Vogels 2011; Litwin-Kumar & Doiron 2014). | A conductance-based or soft-floor version of step 1 and step 5, comparing the iSTDP weight distributions. | Everything (inhibition efficacy, iSTDP). |
| P18 | D | **Weak recurrence regime.** Mean input budget per E cell: external about 10 mV, recurrent E about 1.8 mV (100×4.5 Hz×0.2 mV×20 ms), I about −15 mV before clipping. Synapses are delta pulses. | Step 1: bursts at 0.4–0.5 mV (N:287-306). | The network is input-driven and inhibition-dominated, not a strongly recurrent balanced network (van Vreeswijk & Sompolinsky 1996). This underlies "completion is weak" (an open issue at N:2306-2309). Synaptic kinetics (τ about 2–5 ms) would let larger E→E weights stay asynchronous (Brunel 2000 delta vs current-based). | Step 1 with exponential synaptic currents, scanning E→E 0.2–1 mV, to see whether stronger baseline recurrence is tolerated. | Everything downstream of step 1. |
| P19 | A | **Background placement by name prefix ("inh" vs "inh-").** make_inputs.py:37-52, prefix `inh-`. For 9d+ networks it must be `inh`, so that inhA/B/C get background (N:2047-2050). | Engram cells need tonic firing. | Declare background per population in the network or protocol, not through a string prefix. Feedback-only inhX gave completion 0.04 (N:1983), so this hidden setting flips the result. | Assert in the runner that every population receives the intended background. | 9d–9f. |
| P20 | D | **Test-only protocol with loaded weights** (make_seq_tests.py). "Learning off" means E→E only: iSTDP keeps learning (it ignores the gate), and adaptation state starts at zero. New synapses (relay, gain) are added untrained. | Fast tests, adding cells (N:1466-1491). | Fine as an *acute perturbation*. Don't present acute add-ons (relay, gain, NMDA gate sweeps, facilitation) as trained mechanisms. Freeze iSTDP explicitly in tests. | Repeat the key test-only comparisons with iSTDP frozen, and with the relay present during training. | 9b–9f. |
| P21 | D | **Encoding as teacher forcing** (400 Hz × 2.5 mV, about +20 mV mean, on fixed cell sets). | Assemblies chosen in advance for measurement. | Standard (pattern imposition, Hopfield-like). But claims should say "stores imposed patterns". Allocation was tested only in step 6. | — | All. |
| P22 | D | **Compressed timescales:** LTP-IE decay 10 s for hours (N:582-585); 30 ms elements (N:1121-1146). | Run length. | Defensible as time scaling. But the clocked chain trains at 130 ms spacing, not compressed (realism.md calls it compressed). | — | 6, 9. |
| P23 | A | **Step 6 parameters picked post hoc:** drive 250 Hz between "nothing" and "binds anyway" (seed 1, N:593-599). Amplitude 0.02 chosen after 0.05 proved gap-independent (N:610-621). | Get a timing effect. | Pre-register the amplitude and drive. Scan amplitude over seeds. | Amplitude 0.01–0.05 × gap 2/10/30/60 s × seeds 1–5; report the slope of linking vs gap. | 6. |
| P24 | A | **stdp_seq depression-heavy (0.05/0.075, both 20 ms), weight 0 at start.** | 1.5× depression came from a scan; balanced or potentiation-heavy rules bound both ways (N:1102-1113). | An asymmetric rule whose order selectivity doesn't depend on a fine A+/A− balance (triplet, or eligibility-trace three-factor; Gerstner et al. 2018). | Scan A−/A+ 1.0–2.0 on the clocked protocol, seeds 1–3. | 9–9f. |
| P25 | A | **"Slow window learns skips" from one run.** step9-slowgap.boo:106, seed 1, τ±=100 ms, hard bounds. A→B 1.34 and A→C 1.30 sit near the 1.5 cap (N:2139-2152). The window is antisymmetric with equal τ; realism.md calls it "symmetric". | Step 9e item 3. | A→C pairs (≈200 ms) get e⁻² against e⁻¹ for A→B. Equal weights point to hard-bound saturation, not an inherent property of slow windows. | Lower the learning rate 4×, or use soft bounds. Seeds 1–3. Read the A→B/A→C ratio before saturation. | The 9e conclusion and the "next step" choice. |
| P26 | A | **Single-seed tuning throughout.** Seed 1 only: cap 1.8 (N:438-446), iSTDP η (N:503-513), step 8 scans (fast cap, decay, anti, window, decay_gain), pulse rate 120 Hz, ee_dense cap, NMDA parameters, dis depression/adaptation, relay weight, 4× learned relay, slowgap, 610 s continual run. | Run time. | Tune on seeds 1–2, report on held-out seeds 3–5. | Re-run each "best" configuration on seeds 4–6 without retuning. | All "best" networks. |
| P27 | H | **Measures that favor the result.** (a) cue/no-cue ratios whose denominators the manipulation suppresses (9d: numerator fell from 1.5–1.8 to 1.2–1.6 while the ratio "doubled", N:2017-2021; 9f: up to 23.5×). (b) "24 of 24 trials" counts trials within 3 networks. (c) Completion at "half cue" compares 60 against 40 cells across sizes (acknowledged, N:2093-2096). | — | Report absolute extra spikes (cue − no cue) with CIs across seeds. Treat seeds as the unit. Match cues in cells. | Recompute the 9b–9f tables as differences with bootstrap CIs over seeds × trials. | 8–9f claims. |
| P28 | P | **Synaptic normalization** (`normalize=true`, step7-normalize.boo; N:708-763). | Step 7 merging. | Principled (Litwin-Kumar & Doiron 2014, subtractive; Zenke 2015 heterosynaptic). It is instantaneous and exact here, which is defensible. | Multiplicative vs subtractive comparison; normalization applied every 20 ms instead of per spike. | Should be in the core. |
| P29 | P/D | **Engine features that are principled but under-used:** Tsodyks–Markram STP, adaptation current, slow/NMDA voltage-gated currents, save/load weights, by_name wiring. | 9b–9d. | Use them in the core (TM for P10, adaptation for P6) instead of the older hacks they were meant to replace. | — | — |
| P30 | A | **Vesicle depletion rejected because of engine semantics.** An unreleased spike has no effect on learning (N:407-413). | Step 4. | Postsynaptic STDP should see the postsynaptic spike whatever the release. The conclusion "depletion isn't needed" rests on an implementation artifact. | Re-test depression with TM `short_term` (which doesn't block learning) on step 4. | Step 4 burst-termination claim. |

## The principled core

Rebuild later steps on this, and nothing else:

1. **Step 1 network.** LIF, 1000 E / 250 I, p=0.1, Poisson background, asynchronous irregular state at about 4.5 Hz,
   verified on 3 seeds. Caveats: P17 and P18. Add synaptic kinetics if the engine allows.
2. **E→E STDP, always on**, with **subtractive normalization** (step7-normalize). No gate. A hard cap kept only as a
   loose safety bound (≥3× the typical learned weight), not as the operating point.
3. **iSTDP (Vogels)** on I→E, with its state reported. The target and η should be chosen so that it equilibrates
   within the protocol, or the protocol lengthened.
4. **Adaptation through `adaptation=`**, not homeostasis; **TM short-term plasticity** where short-term dynamics are
   needed.
5. **Assemblies from imposed patterns** (teacher drive), with size as the free structural parameter (120 cells), and no
   assembly-specific wiring.

Evidence the core works: step 7 normalized and ungated, seeds 1–3, kept three assemblies separate for 5–10 min with
cross-talk ≤0.06 and recall 0.19–0.41 (N:731-741). The cost is weaker recall. That cost is a result, not a reason to
switch to the gated network.

Not in the core: the gate, the 1.8/0.3/1.5 caps as operating points, ee_seq/ee_dense/ee_fast/ie_more/ie_anti as
separate graphs, the delay/clock, the freezer/forget/clear signals, inhX/disX/relay, and the "inh" prefix.

## Prioritized removal / replacement plan

Ordered by damage to claims ÷ cost:

1. **Fix the measures first (cheap, H).** Absolute differences with CIs, seeds as the unit, ≥20 trials for pause
   tests, held-out seeds 4–6 for every "best" network (P26, P27). Re-state the 9d–9f conclusions.
2. **Swap homeostasis-adaptation for `adaptation=` (cheap)** and **freeze iSTDP in test-only runs** (P6, P20). Retrain
   step9-big-disinh once to check nothing moves.
3. **Test iSTDP equilibrium dependence (cheap):** a long pre-run, with and without `ie_more` (P5, P13). Drop ie_more
   if its benefit vanishes.
4. **Drop ee_dense (cheap):** step9-big without ee_dense, and with a modest global p increase (P14).
5. **Remove the gate (moderate, highest damage):** move to step7-normalize ungated and re-run steps 5, 6 and 9 (P1).
   Then raise the caps and see whether normalization alone prevents latching (P2). Re-test soft bounds (P4).
6. **Delay/clock robustness (cheap test, then costly fix):** run the jitter and off-resonance controls (P8, P9). If the
   handover vanishes, call the clocked chain a demonstration and move to slow dynamics (NMDA current with order rule +
   adaptation-driven latching; P25 re-test at a non-saturating rate).
7. **Step 8 without supervision (moderate):** P1 core + TM facilitation, or a fast component, with no freezer, forget
   or clear (P10–P12). Report runaway frequency.
8. **Merge layers (engine work):** fast+slow (and sequence) components on the same synapse (P7).
9. **Replace inhX/disX/relay with learned E-I assemblies (costly):** plastic E→I + iSTDP (Mackwood 2021). Drop the
   hand relay, or keep it only as an acknowledged acute manipulation (P15, P16).
10. **Housekeeping:** per-population background (P19), the background.md update (it still says stdp_soft and
    `release` depletion), and realism.md re-rated as below.

## Overstated claims

- **realism.md "cellular and synaptic mechanisms are mostly realistic".** The neuron has delta synapses, is
  current-based with a hard floor, and leaks to 0, not to rest. STDP is nearest-spike and hard-bounded with a fixed
  threshold. Stability comes from a tuned cap and an oracle gate, not from the mechanisms listed. Specific ratings that
  don't hold: the gate as "plausible" (an exact, stimulus-locked on/off switch); "denser assemblies: realistic" (the
  wiring is pre-specified per assembly); "compressed training: realistic" (the best chain trains at 130 ms); "symmetric
  100 ms window" (it is antisymmetric with equal τ); iSTDP "holding each cell near 5 Hz" (no group sits at 5 Hz).
- **"Inhibitory plasticity fixes it" (step 5).** Only together with a cap chosen on seed 1. Without the cap, seed 2
  merged (N:524).
- **"Burst or persistent is set by the weight cap" (step 4).** One comparison, which also doubled potentiation
  (N:366).
- **"Vesicle depletion stopped learning".** An engine semantics artifact (P30).
- **Step 6 "the linking of Cai et al."** Small effects (B→A +0.16–0.18 mV). The amplitude was picked after the larger
  one gave gap-independent linking. Cross-recall is "higher in 5 of 6" on one cue protocol.
- **Step 7 normalization "makes continual learning stable".** True over 10 min, but 610 s is seed 1 only. It is also
  under-claimed: it shows the gate is unnecessary, yet the gate was kept.
- **Step 8 "holds working memory… 24 of 24 trials; three items".** The trials come from 3 networks. Writing, wiping
  and clearing are timed by the experimenter, and without the wipe capacity runs away from trial 2 on every seed.
  "Short-term facilitation failed" was tested only with the old `release` model.
- **Step 9 "the order is learned, every time".** It is an association. A drives C more than B in every run, which is
  unexplained (N:1140-1141).
- **Step 9 clock "learned, timed and one-way".** The timing is built in: delay = pulse period = training onset spacing
  − element length.
- **Step 9b "inhibition improves replay more than excitation".** Possibly a non-equilibrium iSTDP effect (P13).
- **Step 9d "the handover ratio doubles / cleaner chain".** The cued answer fell (1.2–1.6 against 1.5–1.8 spikes per
  cell). The ratio rose because no-cue answers were suppressed.
- **Step 9e "completion roughly triples… the realistic direction".** The assemblies still have hand-wired ee_dense (or
  p=0.4 hand-wired), and the half cue is 60 cells against 40.
- **Step 9e "a slow window learns skips, not order".** Seed 1, one rate, saturated hard bounds (P25).
- **Step 9f "cleanest chain so far", "the relay still works at this size".** Ranges of 3.7–13.5× with 5 trials. The
  relay ratio is 1.6/2.7/0.8 across seeds, so one of three fails. The relay is hand-wired and acute.
- **Summary "Steps 9b/9c best replay"** (B 3.4–4.0×, C 1.7–2.0×). These are training-run numbers. Test-only numbers
  for the same weights are systematically lower (1.89 against 2.16×, N:1489-1491), and the two kinds are mixed in
  comparisons (N:2085-2088 against N:1960).
