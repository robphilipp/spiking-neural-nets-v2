# Memory engrams: notes

What this project is, how the network is built, what each input file does, and what was measured, including the
finding that **recall decays over a long run**, sooner with noise.

Contents: [Summary](#summary) · [The task](#the-task) · [Architecture](#architecture) · [How it learns](#how-it-learns) ·
[Input files](#input-files) · [How things were measured](#how-things-were-measured) · [Findings](#findings) ·
[What was tried to fix the decay](#what-was-tried-to-fix-the-decay) · [Open questions](#open-questions-and-ideas)

## Summary

- The network learns to associate six symbols (L, T, X, 2, 4, 7, drawn on a 5 × 7 pixel retina) with six memories
  (engrams of 8 neurons each). It learns by STDP while a teacher input makes the right engram fire.
- **Right after training it works very well**: in the first 14 s after the teacher stops, the right engram wins every
  presentation, with a third of the pixels missing as well.
- **It does not stay that way.** Learning stays on after training. Over a long run the weights from pixels that are
  *not* part of an engram's symbol creep up from 0.2 mV toward the 1.2 mV cap. The engrams lose their selectivity, and
  eventually **one engram (engram-2) wins for most symbols**.
- **Noise makes it start sooner and go faster.** Recall first drops below 95% at about 122 s with no noise, 108 s with
  0.5 Hz of noise per pixel, 94 s at 1 Hz, 79 s at 2–2.5 Hz, 65 s at 3.5 Hz and 50 s at 5 Hz.
- **There is no noise level that avoids the decay** in a 200 s run; even without noise it begins at about 120 s.
  An earlier conclusion in this project ("the most noise that doesn't cause decay is about 2.5–3 Hz") was wrong. It
  was based on runs that stopped at 50 s, before the decay shows. See [Findings](#findings).
- Simple fixes tried so far (raising STDP depression, adding weight decay) delay the decay but do not remove it. See
  [What was tried to fix the decay](#what-was-tried-to-fix-the-decay).

![Recall accuracy and margin over time, by noise level](img/decay-over-time.png)

## The task

Associate inputs (letters and digits) with outputs (memories) in a spiking network, so that showing a symbol makes
its memory fire, including when the symbol is incomplete or has extra noise. This is a small model of an *engram*, a
group of neurons that together hold a memory.

The six symbols were picked from a set of twelve glyphs to minimise overlap between them (at most 55% of the smaller
glyph's pixels are shared with another):

![The six symbols on the 5 by 7 retina](img/glyphs.png)

## Architecture

The network is in [`../network.boo`](../network.boo): 95 neurons.

![The network: the retina, the six engrams and the inhibitory pool](img/network-overview.png)

How to read it:

* **Retina to engrams.** Each of the 35 pixel neurons connects to all 48 engram neurons through a plastic
  `association` synapse (1,680 in all). The picture shows "L" being shown: its 11 pixels (orange) fire, and their
  synapses onto engram-L are the strong ones (heavy lines). Their synapses onto the other engrams are weak (thin
  grey lines).
* **The teacher** (training only) drives engram-L's neurons directly at the same time as "L" is shown. It is what
  makes the engram fire before its synapses are strong enough to do it themselves.
* **Engrams to the inhibitory pool and back.** Every engram neuron excites every one of the 12 inhibitory neurons
  (+1.0 mV, green arrows), and every inhibitory neuron inhibits every engram neuron (−4.0 mV, dashed red lines).
  The engram driven hardest excites the pool hardest, so it is the one that keeps firing, and the pool silences the
  rest. That is the winner-take-all.

### Inside one engram

![One engram, its inputs, its binding and the inhibitory loop](img/engram-detail.png)

* ① The lit pixels fire at 100 Hz. Each engram neuron receives all 35 pixels, and the ones from this engram's symbol
  have grown to the 1.2 mV cap, so together they push the neuron past its 10 mV threshold.
* ② The 8 neurons are wired to each other (`binding`, +1.5 mV, all to all, fixed). A neuron that fires helps the
  others over threshold, so an incomplete symbol that excites only some of them still brings in the rest. That is
  the pattern completion in the recall results.
* ③ Every neuron that fires excites the whole inhibitory pool (+1.0 mV).
* ④ The pool inhibits every neuron of every engram (−4.0 mV). Weakly driven engrams fall below threshold; the one
  being driven hardest stays above it.
* During training the teacher (purple arrow) also makes these neurons fire, which is what lets STDP strengthen the
  pixel synapses ①.

### Neurons

| Population | Count | Type | Threshold | Decay | Refractory | Noise | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `pixel` | 35 | `pixel` | 5 mV | default | 5 ms | none | 5 × 7 × 1 grid, spacing 20, x fastest then y, so `pixel-c` is column `c % 5`, row `c ÷ 5` (row 0 at the bottom) |
| `engram-L`, `-T`, `-X`, `-2`, `-4`, `-7` | 6 × 8 | `engram` | 10 mV | 20 ms | 4 ms | 0.3 mV | each a 4 × 2 grid at x = 300, stacked along y |
| `inhibitory` | 12 | `interneuron` (inhibitory) | 4 mV | 10 ms | 2 ms | none | a line at x = 450 |

### Synapses

| Connection | Type | Weight | Plastic? |
| --- | --- | --- | --- |
| every pixel → every engram neuron (35 × 48 = 1680) | `association` | random 0.1–0.3 mV at the start, limited to 0–1.2 | **yes**, STDP (`stdp`) |
| within each engram (all to all) | `binding` | 1.5 | no |
| every engram neuron → every inhibitory neuron | `to_inhibition` | 1.0 | no |
| every inhibitory neuron → every engram neuron | `inhibition` | 4.0 (inhibitory) | no |

The binding synapses let part of an engram bring back the rest of it (pattern completion). The inhibitory pool makes
the engrams compete, so one wins at a time.

### The learning rule

![The STDP learning window](img/stdp-window.png)

`stdp` is `stdp_hard`: a pixel spike shortly **before** an engram neuron's spike strengthens that synapse by 0.02
(window 20 ms). A pixel spike shortly **after** it weakens it by 0.012 (window 20 ms). The weight is clamped to
0–1.2. Potentiation is larger than depression, which is what lets learning happen, and, as the findings show, what
makes it drift.

## How it learns

1. A symbol's pixels fire at about 100 Hz for 400 ms (200 ms gap), one symbol after another.
2. At the same time a **teacher** input drives that symbol's engram at 100 Hz with 12 mV (above its 10 mV threshold).
   At first it is the only thing that makes the engram fire.
3. The symbol's pixels fire just before the engram's neurons, so STDP strengthens exactly those synapses. After about
   20 s the symbol's pixels reach the cap (1.2 mV) while the others stay near 0.2 mV.
4. The teacher stops at 36 s. A symbol alone now makes its own engram fire (about 175–230 spikes per 400 ms
   presentation against 0–20 for the others), and the inhibitory pool silences the rest.

Learning is **not** switched off after training, and the engine has no way to switch it off during a run. This turns
out to matter.

## Input files

All are in the project folder. `learn-and-recall` is selected. The run settings in `project.toml` are seed 1,
2 shards, speed ×1, 200 s. (They were 50.4 s at ×2 when the project was made; the app saved the project with these.)

| File | What it adds | Sources |
| --- | --- | --- |
| `learn-and-recall.inputs.toml` | the base experiment | `symbols`, `teacher` |
| `learn-and-recall-noisy.inputs.toml` | + white noise at **5 Hz** per pixel from 36 s | `symbols`, `teacher`, `noise` |
| `learn-and-recall-some-noise.inputs.toml` | + white noise at **2.5 Hz** per pixel from 36 s | `symbols`, `teacher`, `noise` |
| `untrained.inputs.toml` | the symbols with no teacher, for comparison | `symbols` |

### Timeline of `learn-and-recall`

| Time | Phase | What happens |
| --- | --- | --- |
| 0–36 s | **Training** | 10 cycles of the six symbols (600 ms each: 400 on, 200 off), with the teacher |
| 36–43.2 s | **Recall** | the symbols alone (2 cycles) |
| 43.2–50.4 s | **Pattern completion** | every third pixel of each symbol left out (2 cycles) |
| 50.4 s on | (more of the same) | the pattern-completion presentations keep going until the run ends (200 s) |

The last row matters: the input does not stop at 50.4 s. The source's `duration` is 200 s, and its formula carries on
cycling through the partial symbols.

### The sources

* **`symbols`** (signal on `pixel-`, 35 channels). The formula picks the symbol with `floor(t / 600) % 6`, switches the
  pixels on for the first 400 ms of each 600 (`pulse(t, 600, 400)`), and shows pixel `c` when bit `c` of the symbol's
  35-bit number is set. After 43.2 s it uses the "partial" numbers (two of every three pixels). Encoding: `rate`,
  100 Hz at value 1, 10 mV per spike. Channel `c` drives `pixel-c`, the `c`-th matching neuron in network order.
* **`teacher`** (signal on `engram-`, 48 channels, 0–36 s). Channel `c` drives engram neuron `c`, so
  `floor(c / 8)` is its engram. The formula is on for the engram of the symbol being shown. 100 Hz, 12 mV.
* **`noise`** (Poisson source on `pixel-`, from 36 s). Spikes at random times on **every** pixel at the stated rate
  (10 mV per spike), including the symbol's own pixels. This is the "white noise" overlay. It has no pattern, so
  nothing in it can be learned as part of a symbol. (Earlier versions used constant "spurious" pixels, below.)

## How things were measured

* A throwaway script (not kept) built the network, set the input file's sources, and stepped the session
  600 ms at a time (one presentation), reading each engram neuron's cumulative spike count after every step.
* **Right** means the engram of the symbol shown fired strictly more than every other engram, and fired at all.
  **Lead** (or **margin**) is its spike count minus the best other engram's, per 400 ms presentation.
* Short runs (0–50 s) used seeds 1–4 (some 1–6). The long runs (to 200 s) used seeds 1–4 for the input files as
  they are and for the low-noise files, and seeds 1–3 for the changed networks. Seeds change the random initial
  weights and the engram membrane noise.
* The weights were read from the engram neurons' incoming synapses (`queryNeuron`): "own" pixels are those in the
  engram's symbol, "other" the rest.
* A bin of 14.4 s is 24 presentations (4 per symbol) per seed.

## Findings

### 1. In the first 50 s it works, with some tolerance to noise

Plain file, seeds 1–4: **12 of 12** right in plain recall (36–43.2 s) and **12 of 12** with pixels missing
(43.2–50.4 s), every seed. Typical counts for seed 1, symbol L: 176 spikes from engram-L, 0–12 from the others. The
`untrained` file leaves every engram silent (0 spikes).

Experiments with different kinds of added noise, all measured only to 50.4 s (right out of 12 presentations per
phase):

| Noise | Plain recall | Pixels missing too |
| --- | --- | --- |
| 4 constant extra pixels per symbol (at 100 Hz) | 11–12 | 6–10 |
| 3 constant extra pixels | 12 | 10–12 |
| 2 constant extra pixels | 12 | 12 |
| 2 extra pixels, different each presentation (4 cycles, then repeating) | 12 | 12 |
| random-in-time noise on the non-symbol pixels only, 5 Hz | 12 | 12 |
| the same, 10 Hz | 12 | 5–10 |
| the same, 20 Hz | 8–11 | 2 |
| Poisson on **every** pixel, 5 Hz | 12 | 12 |
| Poisson, 10 Hz | 12 | 5–8 |
| Poisson, 20 Hz | 6–8 | 0–2 |

And by cycle for Poisson noise on every pixel (mean lead over the runner-up, spikes per presentation; cycles of
3.6 s: recall, recall, pattern completion, pattern completion; seeds 1–6):

| Noise per pixel | Lead by cycle | Right engram wins |
| --- | --- | --- |
| none | 190, 187, 133, 132 | 144 of 144 |
| 1 Hz | 187, 185, 136, 133 | 144 of 144 |
| 2 Hz | 190, 182, 134, 131 | 144 of 144 |
| 2.5 Hz | 185, 185, 134, 130 | 144 of 144 |
| 3 Hz | 187, 184, 133, 127 | 144 of 144 |
| 4 Hz | 185, 181, 128, 123 | 144 of 144 |
| 5 Hz | 183, 177, 125, 117 | 144 of 144 |
| 6 Hz | 180, 171, 119, 101 | 143 of 144 |
| 7.5 Hz | 180, 163, 98, 60 | 137 of 144 |

**This is where the earlier conclusion went wrong.** Over 14 s the lead was flat up to about 3 Hz, so it looked as
if 2.5–3 Hz was the most noise the network could take without decay. The windows were too short to show a slow drift.

The constant extra pixels were also a poor model of noise. A pixel that is on at 100 Hz during every presentation
of a symbol looks like part of the symbol, so STDP strengthened it onto that symbol's engram (its average weight
rose from about 0.2 to 1.0 mV in 14 s). That is why the noise was changed to random spikes.

### 2. Over a long run, recall decays, and noise brings it forward

Recall accuracy by 14.4 s bin (right engram wins; 96 presentations per cell for 4 seeds; run to 200 s):

| Noise per pixel | 36–50 s | 50–65 s | 65–79 s | 79–94 s | 94–108 s | 108–122 s | 122–137 s | 137–151 s | 151–166 s | 166–180 s | 180–194 s | 194–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| none | 100% | 100% | 100% | 100% | 100% | 96% | 94% | 86% | 81% | 73% | 70% | 75% |
| 0.5 Hz | 100% | 100% | 100% | 100% | 98% | 91% | 79% | 69% | 62% | 63% | 62% | 52% |
| 1 Hz | 100% | 100% | 100% | 98% | 87% | 75% | 65% | 55% | 31% | 42% | 30% | 36% |
| 2 Hz | 100% | 100% | 97% | 82% | 55% | 35% | 26% | 18% | 12% | 21% | 17% | 16% |
| 2.5 Hz | 100% | 100% | 95% | 71% | 41% | 19% | 17% | 14% | 18% | 16% | 13% | 22% |
| 3.5 Hz | 100% | 100% | 71% | 27% | 18% | 17% | 17% | 15% | 16% | 10% | 15% | 16% |
| 5 Hz | 100% | 85% | 25% | 15% | 14% | 19% | 12% | 17% | 17% | 15% | 18% | 11% |

Lead over the runner-up (spikes per presentation):

| Noise per pixel | 36–50 s | 50–65 s | 65–79 s | 79–94 s | 94–108 s | 108–122 s | 122–137 s | 137–151 s | 151–166 s | 166–180 s | 180–194 s | 194–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| none | 161 | 133 | 129 | 129 | 125 | 114 | 104 | 96 | 83 | 73 | 61 | 56 |
| 0.5 Hz | 161 | 134 | 128 | 125 | 113 | 97 | 80 | 63 | 50 | 36 | 27 | 21 |
| 1 Hz | 160 | 134 | 127 | 114 | 91 | 67 | 39 | 17 | 4 | -2 | -6 | -9 |
| 2 Hz | 160 | 129 | 110 | 77 | 40 | 10 | -11 | -14 | -15 | -12 | -15 | -15 |
| 2.5 Hz | 159 | 129 | 108 | 53 | 4 | -13 | -15 | -17 | -18 | -14 | -14 | -14 |
| 3.5 Hz | 159 | 114 | 48 | -12 | -21 | -23 | -19 | -21 | -18 | -18 | -13 | -11 |
| 5 Hz | 150 | 63 | -17 | -26 | -25 | -23 | -21 | -14 | -13 | -11 | -13 | -11 |

![Recall accuracy and margin over time, by noise level](img/decay-over-time.png)

* With **no noise** the lead falls from about 160 to about 55 and accuracy first dips below 95% in the 122–137 s
  bin; it ends near 70–75%.
* Each step up in noise brings the start forward: 0.5 Hz at 108 s, 1 Hz at 94 s, 2 Hz at 79 s, 2.5 Hz at 79 s,
  3.5 Hz at 65 s, 5 Hz at 50 s. (First 14.4 s bin below 95%, by its start; for 2.5 Hz the 65–79 s bin is 95% and the next is 71%.)
* Once it collapses it stays at about 15–20%, near the 1-in-6 of guessing, with a negative lead.
* **The symbols do not decay equally.** Without noise only L, T and 7 go; X, 2 and 4 stay at 100% (or nearly) to the
  end of the run:

No noise, per symbol:

| Time | L | T | X | 2 | 4 | 7 |
| --- | --- | --- | --- | --- | --- | --- |
| 36–65 s | 100% | 100% | 100% | 100% | 100% | 100% |
| 65–94 s | 100% | 100% | 100% | 100% | 100% | 100% |
| 94–122 s | 93% | 96% | 100% | 100% | 100% | 100% |
| 122–151 s | 87% | 87% | 100% | 100% | 100% | 68% |
| 151–180 s | 59% | 62% | 100% | 100% | 100% | 43% |
| 180–200 s | 33% | 70% | 100% | 90% | 100% | 40% |

2.5 Hz:

| Time | L | T | X | 2 | 4 | 7 |
| --- | --- | --- | --- | --- | --- | --- |
| 36–65 s | 100% | 100% | 100% | 100% | 100% | 100% |
| 65–94 s | 43% | 96% | 96% | 100% | 100% | 65% |
| 94–122 s | 6% | 28% | 28% | 78% | 31% | 12% |
| 122–151 s | 6% | 3% | 21% | 46% | 3% | 15% |
| 151–180 s | 0% | 3% | 31% | 46% | 9% | 15% |
| 180–200 s | 8% | 4% | 41% | 20% | 10% | 10% |

5 Hz:

| Time | L | T | X | 2 | 4 | 7 |
| --- | --- | --- | --- | --- | --- | --- |
| 36–65 s | 84% | 93% | 100% | 100% | 96% | 81% |
| 65–94 s | 0% | 9% | 21% | 62% | 9% | 18% |
| 94–122 s | 0% | 0% | 46% | 31% | 0% | 25% |
| 122–151 s | 15% | 6% | 15% | 28% | 3% | 21% |
| 151–180 s | 12% | 15% | 21% | 21% | 9% | 18% |
| 180–200 s | 12% | 25% | 12% | 30% | 10% | 10% |

![Accuracy by symbol over time](img/accuracy-by-symbol.png)

### 3. When it fails, engram-2 takes over

Which engram wins, as a share of all presentations (a fair network would give 16–17% each; "silent" never
happened):

| Noise | Time | L | T | X | 2 | 4 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | 36–72 s | 16% | 16% | 16% | 16% | 16% | 16% |
| none | 72–108 s | 16% | 16% | 16% | 16% | 16% | 16% |
| none | 108–144 s | 15% | 17% | 16% | 17% | 16% | 15% |
| none | 144–200 s | 11% | 21% | 17% | 22% | 16% | 11% |
| 2.5 Hz | 36–72 s | 16% | 16% | 16% | 17% | 16% | 16% |
| 2.5 Hz | 72–108 s | 4% | 13% | 12% | 47% | 13% | 7% |
| 2.5 Hz | 108–144 s | 2% | 1% | 20% | 62% | 1% | 12% |
| 2.5 Hz | 144–200 s | 2% | 1% | 33% | 39% | 1% | 21% |
| 5 Hz | 36–72 s | 11% | 14% | 15% | 32% | 14% | 12% |
| 5 Hz | 72–108 s | 0% | 0% | 26% | 51% | 0% | 22% |
| 5 Hz | 108–144 s | 6% | 1% | 30% | 32% | 1% | 27% |
| 5 Hz | 144–200 s | 15% | 17% | 21% | 20% | 8% | 16% |

With 2.5 Hz of noise engram-2 wins 47% of all presentations between 72 and 108 s and 62% between 108 and 144 s.
With 5 Hz it already wins 32% in the first 36 s after training and 51% in the next window. That matches what you see
in the raster: engram-2 keeps firing, regardless of the symbol, while the others fall silent.

### 4. Why: the weights of non-member pixels creep up

Mean weight (mV) from the pixels that are **not** in an engram's symbol onto that engram. At the end of training
these are about 0.20 for every engram, and the symbol's own pixels are at the 1.2 cap throughout.

| Noise | Time | L | T | X | 2 | 4 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | 22 s | 0.20 | 0.20 | 0.20 | 0.20 | 0.20 | 0.20 |
| none | 43 s | 0.20 | 0.21 | 0.21 | 0.21 | 0.20 | 0.21 |
| none | 72 s | 0.21 | 0.22 | 0.21 | 0.23 | 0.20 | 0.22 |
| none | 101 s | 0.22 | 0.24 | 0.21 | 0.26 | 0.20 | 0.24 |
| none | 130 s | 0.23 | 0.29 | 0.22 | 0.31 | 0.20 | 0.27 |
| none | 158 s | 0.26 | 0.32 | 0.22 | 0.35 | 0.20 | 0.31 |
| none | 187 s | 0.32 | 0.33 | 0.23 | 0.40 | 0.20 | 0.33 |
| 2.5 Hz | 22 s | 0.20 | 0.20 | 0.20 | 0.20 | 0.20 | 0.20 |
| 2.5 Hz | 43 s | 0.22 | 0.23 | 0.23 | 0.24 | 0.22 | 0.24 |
| 2.5 Hz | 72 s | 0.28 | 0.31 | 0.32 | 0.42 | 0.27 | 0.34 |
| 2.5 Hz | 101 s | 0.38 | 0.43 | 0.54 | 0.91 | 0.32 | 0.50 |
| 2.5 Hz | 130 s | 0.52 | 0.50 | 0.84 | 1.04 | 0.37 | 0.79 |
| 2.5 Hz | 158 s | 0.63 | 0.56 | 1.01 | 1.12 | 0.42 | 1.00 |
| 2.5 Hz | 187 s | 0.88 | 0.74 | 1.11 | 1.18 | 0.53 | 1.09 |
| 5 Hz | 22 s | 0.20 | 0.20 | 0.20 | 0.20 | 0.20 | 0.20 |
| 5 Hz | 43 s | 0.24 | 0.25 | 0.27 | 0.29 | 0.23 | 0.29 |
| 5 Hz | 72 s | 0.40 | 0.40 | 0.75 | 0.97 | 0.33 | 0.77 |
| 5 Hz | 101 s | 0.64 | 0.56 | 1.11 | 1.17 | 0.43 | 1.10 |
| 5 Hz | 130 s | 0.92 | 0.94 | 1.19 | 1.20 | 0.67 | 1.19 |
| 5 Hz | 158 s | 1.15 | 1.15 | 1.19 | 1.20 | 1.05 | 1.20 |
| 5 Hz | 187 s | 1.19 | 1.19 | 1.20 | 1.20 | 1.18 | 1.20 |

![Weights of non-member pixels over time](img/weights-drift.png)

* The own-pixel weights stay at the cap (about 1.19–1.20) in every run, so the engrams do not forget their symbol.
* What changes is that **other** pixels get stronger, until an engram can be driven by almost any symbol. Engram-2,
  X and 7 get there first, then L and T, and engram-4 last. At 5 Hz they are at the cap for most engrams by 130 s.
* The creep happens without noise too (0.20 to 0.40 in 190 s for engram-2); noise multiplies its speed, roughly in
  proportion to the noise rate.
* **Why engram-2 first:** it has the most pixels in common with the other symbols. The shared-pixel counts between
  glyphs, summed over the five others, are: 2 → 25, 7 → 23, X → 22, T → 18, 4 → 18, L → 16. The order in which the
  engrams' other-pixel weights rise (2, then X and 7, then L and T, then 4) follows this order closely. A pixel that
  belongs to another symbol too is on during that other symbol's presentation, so it keeps being near this engram's
  spikes when the engram is already partly driven. This is a hypothesis; the data show the ordering, not the cause.

**Probable mechanism** (consistent with the numbers, not separately proven): `stdp_hard` has potentiation 0.02 and
depression 0.012, so for pixel and engram spikes that are unrelated, pairs where the pixel spikes first are rewarded
more than pairs where it spikes second are punished, and the weight drifts up. The engram fires at about 200 Hz while
its symbol is shown, so there are plenty of chance pairs. Nothing pulls the weights back: the synapse has no decay,
learning is on for the whole run, and the cap is the only limit. Random noise supplies exactly the uncorrelated pre
spikes that drive the drift, which is why more noise means faster decay.

## What was tried to fix the decay

Each run is the whole 200 s; accuracy by 28.8 s bin; the network was edited in a copy (the project's
`network.boo` is unchanged).

### Raising the STDP depression (0.012 as built)

| Noise | Depression | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | 0.012 (as built) | 100% | 100% | 98% | 90% | 77% | 71% |
| none | 0.014 | 100% | 100% | 100% | 95% | 86% | 76% |
| none | 0.016 | 100% | 100% | 100% | 100% | 100% | 92% |
| 2.5 Hz | 0.012 (as built) | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | 0.014 | 100% | 98% | 59% | 27% | 18% | 14% |
| 2.5 Hz | 0.016 | 100% | 100% | 97% | 62% | 25% | 14% |
| 5 Hz | 0.012 (as built) | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | 0.014 | 98% | 48% | 18% | 17% | 22% | 17% |
| 5 Hz | 0.016 | 100% | 78% | 29% | 15% | 14% | 14% |

![Accuracy over time with different depression](img/depression.png)

* 0.014 and 0.016 delay the decay (with no noise 0.016 holds 100% until 151–180 s) but do not stop it, and
  at 5 Hz change little.
* At **0.02 and 0.03 nothing is learned at all**: the engrams fire with the teacher, but without it every engram is
  silent (0 of 180 presentations right). So there is a cliff between 0.016 and 0.02, and the working band is narrow.
  (Seeds 1–3 for the variants, 1–4 for the baseline.)

### Weight decay on the association synapses (`decay=(time=...)`)

The engine can pull a synapse back toward its initial weight with a time constant. Accuracy by bin (seeds 1–3 for the
variants):

| Noise | Weight decay time constant | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | none (as built) | 100% | 100% | 98% | 90% | 77% | 71% |
| none | 10 s | 37% | 0% | 0% | 0% | 0% | 0% |
| none | 60 s | 100% | 100% | 100% | 100% | 99% | 94% |
| 2.5 Hz | none (as built) | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | 10 s | 46% | 0% | 0% | 0% | 0% | 0% |
| 2.5 Hz | 60 s | 100% | 100% | 68% | 28% | 18% | 18% |
| 5 Hz | none (as built) | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | 10 s | 61% | 17% | 16% | 16% | 16% | 15% |
| 5 Hz | 60 s | 91% | 20% | 16% | 15% | 15% | 15% |

* **10 s** is too fast: the trained weights fade as soon as the teacher stops (37–61% right even in 36–65 s, then 0%).
* **60 s** keeps the no-noise run at 94–100% to the end (against 71% as built) and delays the 2.5 Hz decay somewhat, but
  does nothing for 5 Hz.

## Open questions and ideas

None of these has been tried unless noted.

1. **Stop learning after training.** The cleanest fix for this experiment, since the teacher is the only reason to
   learn. As far as I could find, the engine has no way to switch plasticity off during a run. It would need new code (a scheduled or
   toggled "learning off", or a learning-rate input).
2. **Combine a small depression increase and weight decay.** Each helped a little alone; the effect together is
   unknown. Try depression 0.016 with decay of about 60 s.
3. **Try `stdp_soft` or `stdp_alpha`** instead of `stdp_hard`. `stdp_soft` slows down near the bounds, which may
   stop the creep; the other keeps hard bounds. The learning-rule parameters would need retuning.
4. **Homeostasis on the engrams** (the neuron type's `homeostasis` setting: a firing-rate target). Engram-2 takes
   over by firing too much, which is exactly what it limits. It changes excitability, not the weights, so it treats the
   symptom.
5. **Lower the weight cap or the maximum for non-member synapses.** The cap is the same for all 1680 synapses, so a
   creeping pixel can reach the same 1.2 mV as a learned one.
6. **Shorter or sparser noise.** The noise here is on for the whole of recall; real noise may come in bursts.
7. **Why do L, T and 7 decay without noise and X, 2 and 4 do not?** Their summed pixel overlap with the other symbols
   (16, 18, 23) doesn't separate them from X, 2 and 4 (22, 25, 18), so overlap alone is not the explanation. Not checked further.
8. **More seeds** for the long runs (4 here, 3 for the changed networks) and a repeat at a different run speed.

## Reproducing

Open the project, pick an input file, Run. At speed ×1 the 200 s run takes 200 s; the Run page's speed slider speeds
it up. Show neurons starting with `engram-` in the raster. The per-presentation counts above came from stepping the
session, which the app can't do; in the raster the decay shows as engram-2 firing in the wrong presentations and the
others fading, from about 60 s with `learn-and-recall-noisy` and about 80 s with `learn-and-recall-some-noise`.
