# Memory engrams as overlapping assemblies: notes

The `engrams` projects give every symbol its own group of 8 neurons, so 48 neurons hold 6 symbols. This project
stores **16 symbols in 64 neurons** by letting memories share neurons, and puts a **feature layer** between a larger
retina and the memory. What it is, how it works, what was measured, and what still doesn't work well.

Contents: [Summary](#summary) · [Why overlapping assemblies](#why-overlapping-assemblies) ·
[The network](#the-network) · [The feature layer](#the-feature-layer) · [The assemblies](#the-assemblies) ·
[Training and recall](#training-and-recall) · [Results](#results) ·
[What the output looks like](#what-the-output-looks-like-for-each-symbol) · [What goes wrong](#what-goes-wrong) ·
[Tuning history](#tuning-history) · [Training on damaged examples](#experiment-training-on-damaged-and-noisy-examples) ·
[Short line detectors](#experiment-short-line-detectors) · [Homeostasis](#experiment-damping-homeostasis-on-the-memory-neurons) ·
[Pool size and balanced codes](#experiment-pool-size-and-balanced-codes) · [Learned readout](#experiment-a-learned-readout) ·
[More symbols](#experiment-more-symbols-in-bigger-pools) · [Endpoint detectors](#experiment-endpoint-detectors) ·
[Compared with the other engram projects](#compared-with-the-other-engram-projects) ·
[Next steps](#next-steps) · [How it was measured](#how-it-was-measured)

## Summary

- **Capacity:** 16 symbols (A E K M T U V X Z 0 1 2 3 4 5 7) are each stored as an assembly of 8 neurons from a pool
  of 64. Every neuron belongs to exactly 2 assemblies, and any two assemblies share at most 2 neurons (0.53 on
  average). As separate groups of 8, the same 64 neurons would hold 8 symbols.
- **Features:** a 10 × 14 retina feeds 394 feature detectors: line detectors in four orientations (horizontal,
  vertical, and the two diagonals), 76 long ones spanning 3 glyph cells and 106 short ones spanning 2, and 212
  endpoint detectors that fire where a stroke stops. The memory learns from strokes, not pixels.
- **Whole symbols** (seeds 1–4): the readout names the right symbol 98% of the time, and the pool's most active
  assembly is the right one 100% of the time. Untrained, nothing fires.
- **Partial symbols** (every third glyph cell missing): 91% at the readout and 96% from the pool, and 94% and 98% with
  5 Hz of random noise on the pixels. The first version managed 54% and 70%. Four steps raised it: short line
  detectors (a broken stroke still has 2-cell pieces), damping homeostasis on the memory neurons, assemblies drawn so
  that no neuron is shared by more than 2 of them, and, the largest, endpoint detectors (the ends of the surviving
  strokes pin down the symbol).
- **No decay:** learning is switched off at the end of training by the neuromodulator gate from
  `engrams-learning-off-neuromodulator`, and accuracy is flat to 240 s. The `engram-ei` project has since shown a
  way to leave learning on (inhibitory STDP plus synaptic normalization, both now in the engine); it hasn't been
  tried here. See [Next steps](#next-steps).
- **Three changes were essential** in tuning: memory neurons resting at −10 mV, so inhibition can push them below
  rest (the engine floors the potential at the resting potential); faster learning; and competition between the
  readout neurons. See [Tuning history](#tuning-history).

## Why overlapping assemblies

In the earlier networks each memory owns a group of neurons, the way a "grandmother cell" would. Brains don't seem to
work like that. In the hippocampus (CA3) and in cortex a memory is a sparse set of neurons scattered through a large
population, and each neuron takes part in many memories. The set is held together by strengthened synapses among
its members, so activating part of it brings back the rest.

The advantage is capacity. With $N$ neurons in groups of $k$ there are only $N/k$ memories. With sparse overlapping
sets the theoretical capacity grows roughly with $(N/k)^2$, because what has to stay distinct is the *combination*, not each
neuron. The cost is interference: memories that share neurons can pull each other in. That's managed by keeping
assemblies sparse and the overlaps small, and by inhibition that lets only one assembly be active at a time.

## The network

![The network: retina, line features, the memory pool with the assembly for A, inhibition, readout and gate](img/network-overview.png)

| Layer | Neurons | Notes |
| --- | --- | --- |
| `pixel` | 140 | 10 × 14 grid; each glyph cell is a 2 × 2 block of pixels |
| `feat-h`, `feat-v`, `feat-r`, `feat-f` | 21 + 25 + 15 + 15 = 76 | long (3-cell) line detectors, threshold 10 mV, decay 20 ms |
| `feat-h2`, `feat-v2`, `feat-r2`, `feat-f2` | 28 + 30 + 24 + 24 = 106 | short (2-cell) line detectors, the same settings |
| `endp` | 212 | endpoint detectors (a 2-cell stroke ending at a cell, in 8 directions), the same settings |
| `mem` | 64 | 8 × 8 grid; threshold 10 mV, decay 20 ms, **resting potential −10 mV**, noise 0.3 mV, receptor for `consolidate`, damping-only homeostasis (target 4 Hz, strength 0.05, window 10 s, shift 0 to −1.5 mV) |
| `inhibitory` | 12 | as in the engram projects |
| `out-A` … `out-7` | 16 | readout, threshold 8 mV |
| `gate` | 1 | releases `consolidate` from the end of training |

| Synapses | Weight | Learns? |
| --- | --- | --- |
| pixel → long feature (each detector's 12 pixels) | 0.8 mV | no |
| pixel → short feature (each detector's 8 pixels) | 1.2 mV | no |
| pixel → endpoint detector: its stroke's 8 pixels | 1.2 mV | no |
| pixel → endpoint detector: the stop cell's other neighbours (up to 28 pixels) | −2 mV | no |
| every feature → every memory neuron | 0.05–0.15 mV at first, up to 1 mV | **yes**: +0.04 / −0.024 within 20 ms |
| every memory neuron → every other | 0–0.1 mV at first, up to 0.6 mV | **yes**: +0.05 / −0.0375 within 20 ms |
| memory → inhibitory | 1.0 mV | no |
| inhibitory → memory | −15 mV | no |
| each assembly's 8 neurons → its readout | 1.5 mV | no |
| readout → every other readout | −6 mV | no |

Learning on both plastic connections stops at the end of training, through the gate and receptor described in
`engrams-learning-off-neuromodulator`.

## The feature layer

A feature neuron is a **line detector**. It reads the 12 pixels of three glyph cells in a row (horizontal, vertical,
rising or falling), each at 0.8 mV, and has a 10 mV threshold with a 20 ms decay. Pixels fire at about 67 Hz when lit
(Poisson input at 100 Hz, minus refractoriness). So a fully lit line gives about 13 mV on average and fires steadily;
two thirds of a line gives about 8 mV and rarely fires; one stray pixel does nothing. That makes a detector
something like a simple cell in visual cortex: it reports a stroke, and it ignores scattered dots.

A short detector does the same for two cells in a row (8 pixels, 1.2 mV each, so a fully lit pair gives about 13 mV
too, and a single lit cell about 6.4 mV). Long detectors say "a long straight stroke here"; short ones say "a piece of
a stroke here", and survive a stroke being broken. They also pick up corners and the steps of curved shapes (the
diagonal pieces at A's top corners, for example).

![The line features each of the 16 symbols switches on](img/features.png)

- Symbols switch on 19–37 features (6–13 long lines, 0–4 endpoints). Symbols with fewer than 6 long features (J and Y) were left out,
  because they couldn't drive an assembly reliably with long features alone.
- The 16 symbols were chosen from 24 glyphs, greedily, to keep the overlap of their long features low. The worst
  pair still shares most of the smaller symbol's features (89%), and similar pairs (U and V, U and A) are where
  recall fails most.
- A feature belongs to many symbols (the left vertical bar is in A, E, K, M, U, V...). So learning gives each feature
  connections onto several assemblies, and only the *combination* of features picks one.

## The assemblies

![Four of the assemblies in the pool, and how many assemblies each neuron belongs to](img/assemblies.png)

- Each symbol's assembly is 8 neurons drawn at random (seed 7 in `make_project.py`) with two constraints: any two
  assemblies share at most 2 neurons, and every neuron takes part in the same number of assemblies. 16 assemblies of 8
  are 128 memberships in 64 neurons, so every neuron is in exactly 2. Two assemblies share 0.53 neurons on average.
- An unconstrained random draw (used until the [pool-size experiment](#experiment-pool-size-and-balanced-codes)) leaves
  some neurons in no assembly and makes others "hubs" in 3 or 4, and those hubs carry most of the cross-talk.
- The links that hold an assembly together are learned. During training the teacher fires an assembly's 8 neurons
  together, and STDP strengthens the synapses among them (to about 0.54 mV, against 0.11 mV between neurons that aren't
  in the same assembly).

## Training and recall

| Time | Phase |
| --- | --- |
| 0–76.8 s | **Training:** the 16 symbols in turn (400 ms on, 200 ms off), 8 cycles. A teacher drives the shown symbol's assembly at 100 Hz, 12 mV. |
| 76.8–96 s | **Recall:** the symbols alone, 2 cycles. The gate fires from 76.8 s, so learning is off. |
| 96–240 s | **Pattern completion:** every third lit glyph cell (in reading order) left out. |

The input files read their patterns from tables in `data/`: `train.csv` (one row per training presentation),
`glyphs.csv` and `partial.csv` (140 pixels per symbol) and `codes.csv` (64 pool neurons per symbol, 1 for the
assembly's members). The formula looks them up with
`data("glyphs", symbol, c)`, where the symbol number is the table's "time" column.

After training, a symbol's features drive its assembly most (own features onto an assembly: 0.96 mV on average, all
other features 0.19 mV). The assembly's neurons excite each other, inhibition holds the others down, and the
assembly's readout neuron outcompetes the other readouts.

## Results

240 s runs, seeds 1–4, the project's four input files.

![Readout and pool accuracy over time, at three noise levels](img/recall-over-time.png)

| Input | Whole: readout | Whole: pool | Partial: readout | Partial: pool | Lead (whole / partial) |
| --- | --- | --- | --- | --- | --- |
| no noise | 98% | 100% | 91% | 96% | 9.7 / 3.5 spikes |
| 5 Hz noise per pixel | 95% | 98% | 94% | 98% | 9.9 / 4.4 |
| 10 Hz noise per pixel | 93% | 94% | 94% | 97% | 9.2 / 4.9 |
| untrained | 0% | 0% | 0% | 0% | – |

- **Readout right:** the shown symbol's readout fired strictly more than every other readout (a tie counts as wrong).
  **Pool right:** of the 16 assemblies, the one with the most spikes in total is the shown symbol's. Chance is 1 in
  16 (6%).
- **Accuracy doesn't decay.** It's flat from 96 s to 240 s. Learning is off.
- **The memory is sparse but not clean.** During whole-symbol recall the 8 most active neurons are 97% inside the
  right assembly, but only 44% of all pool spikes are, out of about 240 per presentation. Neurons outside the
  assembly fire weakly, driven by features they share with other symbols.
- **The readout is the weaker link.** The pool holds the right answer a little more often than the readout reports
  it (96% against 91% for partial symbols).

By symbol (no noise):

![Recall by symbol, whole and partial](img/recall-by-symbol.png)

| Symbol | A | E | K | M | T | U | V | X | Z | 0 | 1 | 2 | 3 | 4 | 5 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Whole (of 8) | 8 | 8 | 8 | 8 | 8 | **5** | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 | 8 |
| Partial (of 60) | 60 | 52 | 60 | 60 | 59 | **39** | **39** | 59 | 44 | 60 | 54 | 60 | 52 | 60 | 60 | 53 |

## What the output looks like for each symbol

Each symbol has its own readout neuron, `out-<symbol>`, fed by the 8 memory neurons of its assembly. When a symbol is
shown, its readout should fire most. In the raster (neurons starting with `out-`), that looks like this:

- **During training (0–76.8 s)** the teacher drives the right assembly, so only the right readout fires, with every
  other readout silent.
- **During recall (from 76.8 s)** the features drive the memory, and the picture is less clean. The right readout fires
  most (9–18 spikes per presentation, whole symbols), but symbols that share many features with others also switch
  on those readouts. Each readout is driven by its whole assembly, and an assembly gets some input from every feature
  it learned, so a shown symbol partly activates the assemblies of similar symbols. The readouts compete
  (−6 mV), which usually lets the right one win, but the losers still fire some spikes.
- **Untrained**, no readout fires.

![Mean spikes of each readout neuron for each symbol shown, whole and partial](img/readout-map.png)

Per symbol: the readout that should fire, the memory neurons of its assembly, the right readout's mean spikes per
presentation, and the other readouts that fire too (whole symbols: those averaging 4 or more spikes; partial: 1.5 or
more). "Silent" is the share of partial presentations in which no readout fired at all. Seeds 1–4, no noise.

| Shown | Should fire | Its assembly | Whole: right | Whole: also firing | Partial: right | Partial: also firing | Partial: silent |
| --- | --- | --- | --- | --- | --- | --- | --- |
| A | `out-A` | mem-10, mem-12, mem-19, mem-20, mem-31, mem-50, mem-55, mem-56 | 17 | `out-M` 8, `out-E` 4 | 7 | `out-M` 2, `out-0` 2, `out-3` 2, `out-E` 2 | 0% |
| E | `out-E` | mem-3, mem-6, mem-8, mem-14, mem-24, mem-35, mem-52, mem-53 | 17 | `out-A` 8, `out-Z` 5 | 7 | `out-A` 4, `out-Z` 3, `out-M` 2, `out-3` 2 | 0% |
| K | `out-K` | mem-1, mem-4, mem-17, mem-21, mem-22, mem-29, mem-33, mem-40 | 14 | none | 6 | none | 0% |
| M | `out-M` | mem-23, mem-27, mem-34, mem-45, mem-47, mem-54, mem-59, mem-60 | 17 | none | 8 | none | 0% |
| T | `out-T` | mem-5, mem-9, mem-18, mem-25, mem-28, mem-42, mem-43, mem-48 | 12 | none | 3 | none | 2% |
| U | `out-U` | mem-2, mem-7, mem-15, mem-26, mem-30, mem-32, mem-36, mem-41 | 11 | `out-0` 10, `out-M` 8, `out-3` 6, `out-V` 4 | 4 | `out-V` 2, `out-0` 2, `out-3` 2, `out-M` 2 | 0% |
| V | `out-V` | mem-13, mem-16, mem-37, mem-39, mem-57, mem-61, mem-62, mem-63 | 10 | `out-U` 4 | 2 | none | 2% |
| X | `out-X` | mem-0, mem-11, mem-38, mem-44, mem-46, mem-49, mem-51, mem-58 | 11 | none | 4 | none | 0% |
| Z | `out-Z` | mem-8, mem-25, mem-29, mem-46, mem-50, mem-54, mem-59, mem-63 | 12 | `out-E` 5 | 4 | `out-E` 3, `out-5` 2, `out-A` 2 | 0% |
| 0 | `out-0` | mem-27, mem-28, mem-30, mem-35, mem-39, mem-41, mem-44, mem-53 | 18 | `out-M` 8, `out-A` 7, `out-Z` 4, `out-E` 4 | 11 | `out-A` 3, `out-M` 3 | 0% |
| 1 | `out-1` | mem-1, mem-5, mem-15, mem-32, mem-37, mem-38, mem-40, mem-49 | 10 | none | 2 | none | 7% |
| 2 | `out-2` | mem-7, mem-14, mem-16, mem-23, mem-43, mem-57, mem-58, mem-60 | 12 | none | 4 | none | 0% |
| 3 | `out-3` | mem-2, mem-3, mem-9, mem-20, mem-31, mem-45, mem-47, mem-61 | 12 | none | 3 | none | 0% |
| 4 | `out-4` | mem-4, mem-11, mem-22, mem-26, mem-36, mem-42, mem-52, mem-56 | 16 | none | 10 | none | 0% |
| 5 | `out-5` | mem-0, mem-12, mem-13, mem-21, mem-24, mem-48, mem-51, mem-55 | 14 | none | 5 | `out-E` 2 | 0% |
| 7 | `out-7` | mem-6, mem-10, mem-17, mem-18, mem-19, mem-33, mem-34, mem-62 | 9 | none | 3 | none | 0% |

How to read it:

- **Most symbols are clean.** K, M, T, X, 1, 2, 3, 4 and 7 light up only their own readout, whole or partial.
- **Some cross-talk is left** for symbols with long vertical bars and closed shapes: showing A also gives `out-M` 8
  spikes, against `out-A` 17; showing 0 gives `out-M` 8 and `out-A` 7, against `out-0` 18. The right readout wins
  clearly.
- **U is the exception.** `out-0` (10) and `out-M` (8) fire almost as much as `out-U` (11), so whole U is right 5
  times in 8; partial U and V, 39 times in 60.
- **Partial symbols** give weaker output (2–11 spikes), but almost never none: at most 7% of presentations (for 1)
  leave every readout silent, against up to 42% before the endpoint detectors.

## What goes wrong

- **U and V.** The most frequent errors are U tying with another readout (14 presentations), V read as U (11), and U
  read as M (4). U shares its two long verticals with M, 0 and V, and its endpoints (the tops of the verticals) with V.
- **Z and E.** Z is read as E 11 times: both have full-width top and bottom bars.
- **Partial symbols** are still harder than whole ones (91% against 98%): removing every third cell breaks most long
  lines in a thin symbol. The short line detectors and the endpoints of the surviving strokes now carry most of that
  load. The 6-engram network read raw pixels, and two thirds of a symbol's pixels were still two thirds of its input.
- **Ties.** A few presentations fail on a tie between two readouts.

## Tuning history

How the network got to its form before the short detectors were added (those have [their own
section](#experiment-short-line-detectors)). The first version (in the table's first row) learned nothing useful. Each
row changed one or two things from the row
before; seed 1, the first 108 s (first five rows) or 144–168 s. "In code" is the share of pool spikes inside the shown
assembly in the last training cycle (100% = clean training; "–" = not measured).

| Change | In code | Readout, whole | Pool, whole | Pool, partial | What it showed |
| --- | --- | --- | --- | --- | --- |
| first version (pixel weight 0.5) | 100% | 0% | 0% | 0% | features hardly fired: pixels fire at about 67 Hz, not 100 Hz, so 12 pixels × 0.5 mV stayed under threshold |
| pixel weight 0.75 | 100% | 9% | 25% | 0% | features right (133 of 133), but feature → memory weights too weak (0.67) |
| cap 3 mV, faster learning, pixel weight 0.9 | – | 0% | 13% | 15% | runaway: during recall the whole pool fired (13% of its spikes in the right assembly); everything had strengthened everything |
| pixel weight 0.8, recurrent cap 0.6 with its own slower rule, inhibition −6 | – | 22% | 50% | 20% | no runaway, but weights still growing when training ended |
| faster learning again | 43% | 66% | 91% | 70% | assemblies right in the pool, but activity spread during the last training cycle |
| feature cap 1.5–2, inhibition −10 or −15 | 62–84% | 62–78% | 88–97% | 31–51% | inhibition −10 and −15 gave *identical* results: something capped inhibition |
| memory neurons resting at −10 mV | 100% | 56–62% | 75–84% | 26–32% | clean training: the engine floors the potential at the resting potential (0 by default), so inhibition could only reset a neuron to 0, never hold it below. Resting at −10 gives it room |
| + learning ×2 (+0.1/−0.06, +0.05/−0.0375), cap 2, recurrent cap 0.6 | 90% | 78% | 97% | 79% | good memory, but readout leads of 1–4 spikes |
| readout threshold 12, 16, 20 | 90% | 62%, 38%, 3% | 97% | 79% | a higher threshold just silences the readout |
| **readout competition −6 mV** (kept) | 87% | 91% | 94% | 68% | the readout now follows the pool |
| pixel weight 0.9, 1.0, 1.1 (two seeds) | 58%, 42%, 29% | 67%, 48%, 20% | 88%, 61%, 33% | 72%, 48%, 24% | more sensitive features spoil training: extra features recruit the wrong neurons |

Lessons:

- **Inhibition can't go below the resting potential.** A neuron's `resting_potential` is both its reset value and the
  lowest its potential can go (`crates/spikes-model/src/neuron.rs`). Winner-takes-all against strong excitation needs
  a negative resting potential, so inhibition has room to work. In the engram projects one strongly driven group won
  anyway; with 64 neurons sharing inputs, it didn't.
- **Learn fast, then stop.** Strong learning makes good assemblies, but the late part of training is where activity
  starts to spread. Freezing the weights at the end of training (the gate) keeps what was learned.
- **The feature threshold is a trade-off** between noise rejection and tolerance of missing parts.

## Experiment: training on damaged and noisy examples

(Measured before the short detectors were added, with the 76 long ones only.)

The idea: if the teacher also showed damaged symbols, each assembly might learn to answer to the strokes that survive
damage, and partial recall would improve. `make_project.py` has the options:

- `TRAIN_MODE=alternate`: odd training cycles show a damaged version of each symbol, with a third of its lit cells left
  out at random. The choice is different every time and is never the fixed test pattern, so the test stays unseen.
  The training patterns are in `data/train.csv`, one row per training presentation.
- `TRAIN_NOISE_HZ`: random spikes on every pixel during training.
- `TRAIN_CYCLES`: the number of training cycles (the run is lengthened with `DURATION_S` to keep the testing time).

Seeds 1–4, tested without noise (the 5 and 10 Hz tests rank the same way). "Clean training" is the share of pool
spikes inside the right assembly in the last training cycle. The weights are means after training: from a symbol's
own and from other features onto its assembly, and inside and between assemblies.

| Training | Whole: readout / pool | Partial: readout / pool | Clean training | Own / other features | Inside / between |
| --- | --- | --- | --- | --- | --- |
| whole, 8 cycles (kept) | **89% / 95%** | **54% / 70%** | 88% | 1.97 / 0.66 | 0.50 / 0.14 |
| alternate, 8 cycles | 79% / 88% | 44% / 58% | 99% | 1.72 / 0.49 | 0.56 / 0.14 |
| alternate, 8 cycles, 5 Hz noise | 80% / 88% | 51% / 65% | 98% | 1.82 / 0.57 | 0.55 / 0.14 |
| whole, 8 cycles, 5 Hz noise | 83% / 96% | 50% / 68% | 75% | 1.97 / 0.83 | 0.34 / 0.11 |
| whole, 16 cycles | 65% / 76% | 34% / 57% | 73% | 1.98 / 1.10 | 0.19 / 0.07 |
| alternate, 16 cycles | 88% / 96% | 53% / 71% | 97% | 1.98 / 0.78 | 0.48 / 0.13 |

- **Damaged examples don't improve recall, even with as much whole-symbol training** (alternate-16 against
  whole-8). The reason is in the features: a damaged symbol switches on a *subset* of the whole symbol's features,
  and the assembly has already learned those from the whole symbol. The features a test pattern loses are lost
  whatever training shows. There is nothing new to learn, so the fix has to be in the feature layer: detectors that
  still fire on a broken stroke (next steps).
- **More training on whole symbols hurts badly.** With 16 cycles, weights from other symbols' features grow (0.66 →
  1.10), the links inside each assembly fall apart (0.50 → 0.19), and recall drops to 65%. Once the feature weights are
  strong, neurons outside the assembly join in during training, and from then on learning strengthens the wrong
  synapses. 8 cycles is close to the best length; the gate matters as much for *when* it stops learning as for
  holding the weights afterwards.
- **Damaged examples protect against that over-training.** Alternating keeps training clean (97–99% inside the
  assembly), so 16 alternating cycles do as well as 8 whole ones. Training noise does the opposite: it adds chance
  pairings and makes training less clean (75%).
- The project keeps whole-symbol training for 8 cycles. In that mode the training table holds the whole glyphs, and
  the results are identical to the original runs (checked on seed 1).

## Experiment: short line detectors

The training experiment showed that partial recall has to be fixed in the features: a broken stroke switches off
every 3-cell detector through the gap. So the second step added 106 short detectors (2-cell lines, 8 pixels at
1.2 mV each) alongside the 76 long ones (`SHORT=1` in `make_project.py`, now the default; `SHORT=0` gives the
earlier network). The symbols and assemblies stay the same.

With three times as many features per symbol (17–35 instead of 6–13), the old feature → memory settings ran away:
training spread (23% of pool spikes in the right assembly) and recall fell to 19%. The cap and the learning rate had
to come down in proportion. Seed 1, the first 168 s:

| Feature → memory cap, learning | Clean training | Whole: readout / pool | Partial: readout / pool |
| --- | --- | --- | --- |
| long detectors only (2, +0.1/−0.06) | 87% | 91% / 94% | 50% / 68% |
| with short ones, unchanged settings | 23% | 19% / 34% | 13% / 24% |
| 0.7, +0.04 | 97% | 97% / 100% | 44% / 61% |
| 0.7, +0.07 | 89% | 88% / 97% | 35% / 55% |
| 0.85, +0.04 | 88% | 100% / 100% | 54% / 72% |
| **1.0, +0.04** (kept) | 76% | 91% / 100% | 63% / 88% |
| 1.0, +0.03 | 88% | 81% / 91% | 42% / 69% |
| 1.0, +0.07 | 59% | 69% / 81% | 30% / 55% |
| 1.2, +0.03 | 82% | 75% / 88% | 38% / 63% |
| 1.2, +0.02 | 95% | 53% / 69% | 33% / 51% |

(Depression is 0.6 × potentiation throughout.) Seeds 1–4, all files:

| Test | Long only: readout / pool | Cap 0.85: readout / pool | **Cap 1.0** (kept): readout / pool |
| --- | --- | --- | --- |
| whole, no noise | 89% / 95% | 93% / 97% | **95% / 100%** |
| partial, no noise | 54% / 70% | 50% / 68% | **59% / 82%** |
| partial, 5 Hz noise | 67% / 81% | 68% / 83% | **72% / 88%** |
| partial, 10 Hz noise | 76% / 89% | 69% / 83% | 72% / 86% |

- **The memory gains most.** The right assembly is the most active one for 82% of partial symbols, against 70%, and
  for every whole symbol.
- **The readout gains less** (54% → 59% for partial symbols): it is now the main gap between what the memory holds
  and what the network reports.
- **Fewer silent failures.** Thin partial symbols fire no readout at all in 2–20% of presentations, against 18–45%.
- The cap matters: 0.85 was better on seed 1 for whole symbols but worse on partial ones over four seeds.
- The earlier results are kept in `code/results/full-long-features-only.json`.

## Experiment: damping homeostasis on the memory neurons

After the short detectors, the pool held the right answer for 82% of partial symbols but the readout reported only
59%. The cross-talk comes from neurons shared by several assemblies: they are driven by several symbols' features and
fire far more than the rest. Firing rates by how many assemblies a neuron belongs to (seeds 1–4, before this step):

| Neuron is in | Training | Whole-symbol recall | Partial-symbol recall |
| --- | --- | --- | --- |
| 1 assembly (15 neurons) | 2.4 Hz | 3.9 Hz | 1.1 Hz |
| 2 assemblies (25) | 5.1 Hz | 10.6 Hz | 3.2 Hz |
| 3 assemblies (17) | 9.0 Hz | 14.5 Hz | 4.5 Hz |
| 4 assemblies (3) | 12.4 Hz | 16.6 Hz | 4.9 Hz |

All 8 most active neurons in recall belong to the A family's assemblies. So the memory neurons were given damping-only
homeostasis (as in `engram-soft-stdp`): a neuron whose rate, averaged over 10 s, is above the target becomes less
excitable, never more (`max_shift=0`), by at most `HOMEO_MIN`. It changes excitability, not weights, so it keeps
working after the gate stops learning.

Seeds 1–2, the first 240 s, no noise:

| Target, floor, strength | Clean training | Whole: readout / pool | Partial: readout / pool |
| --- | --- | --- | --- |
| none | 76% | 91% / 100% | 62% / 84% |
| 2 Hz, −1.5 mV, 0.02 | 91% | 95% / 95% | 63% / 79% |
| 3 Hz, −1.5 mV, 0.02 | 90% | 97% / 98% | 69% / 83% |
| 4 Hz, −1.5 mV, 0.02 | 91% | 100% / 100% | 68% / 83% |
| 4 Hz, −3 mV, 0.02 | 93% | 97% / 100% | 68% / 82% |
| 4 Hz, −1 mV, 0.05 | 87% | 97% / 100% | 67% / 84% |
| **4 Hz, −1.5 mV, 0.05** (kept) | 93% | 97% / 100% | 71% / 85% |
| 8 Hz, −1.5 mV, 0.02 | 80% | 98% / 100% | 63% / 83% |
| 8 Hz, −3 mV, 0.02 | 81% | 97% / 100% | 64% / 83% |

Seeds 1–4, all files:

| Test | Without: readout / pool | 4 Hz, strength 0.02 | **4 Hz, strength 0.05** (kept) |
| --- | --- | --- | --- |
| whole, no noise | 95% / 100% | 98% / 98% | 95% / 99% |
| partial, no noise | 59% / 82% | 67% / 83% | **69% / 84%** |
| partial, 5 Hz noise | 72% / 88% | 82% / 91% | **84% / 94%** |
| partial, 10 Hz noise | 72% / 86% | 83% / 91% | **85% / 92%** |

- **The readout gains most**: 10–13 points on partial symbols, against 1–6 in the pool. That's the cross-talk going
  down: the neurons shared by many assemblies are damped, so a shown symbol switches on its neighbours' readouts less.
- **Training is cleaner** (89% of pool spikes inside the right assembly in the last training cycle, against 78%;
  seeds 1–4), because the most shared neurons are damped during training too, and the links inside each assembly end
  stronger (0.51 against 0.42 mV).
- **The cost:** thin partial symbols (T, V, 1, 7) fire no readout at all a little more often (17–32%, against 7–20%),
  because the damping also weakens their faint drive.
- The stronger setting (0.05) was kept for partial symbols, at the cost of 3 points on whole ones.
- The results without homeostasis are kept in `code/results/full-no-homeostasis.json`.

## Experiment: pool size and balanced codes

Cross-talk comes from neurons shared by several assemblies. Two ways to have fewer of them:

- **A bigger pool**, so random assemblies overlap less (`POOL=96` or `128` in `make_project.py`). With 128 neurons,
  though, separate groups of 8 could hold all 16 symbols too, so the project would no longer show more memories than
  separate groups allow. 96 still does (separate groups: 12).
- **Balanced codes** in the same 64 neurons (`BALANCED=1`): assemblies drawn so that every neuron takes part in the
  same number of them (2), so there are no hubs.

| Codes | Mean overlap of two assemblies | Neurons in 0 / 1 / 2 / 3 / 4+ assemblies |
| --- | --- | --- |
| 64 neurons, random | 0.78 | 4 / 15 / 25 / 17 / 3 |
| 96 neurons, random | 0.68 | 22 / 39 / 23 / 7 / 5 |
| 128 neurons, random | 0.50 | 42 / 57 / 20 / 6 / 3 |
| **64 neurons, balanced** | **0.53** | 0 / 0 / 64 / 0 / 0 |

Seeds 1–4, all files (with homeostasis):

| Pool and codes | Whole: readout / pool | Partial: readout / pool | Partial, 5 Hz | Partial, 10 Hz | Partial readout by seed |
| --- | --- | --- | --- | --- | --- |
| 64, random | 95% / 99% | 69% / 84% | 84% / 94% | 85% / 92% | 64–72% |
| 96, random | 99% / 100% | 69% / 79% | 83% / 88% | 83% / 87% | – |
| 128, random | 100% / 100% | 77% / 85% | 89% / 95% | 94% / 97% | 73–78% |
| **64, balanced** (kept) | 96% / 98% | 70% / 83% | **87% / 94%** | **91% / 95%** | 69–72% |

- **96 random neurons barely help:** random codes still leave hubs (5 neurons in 4 or more assemblies), and the
  overlap only drops from 0.78 to 0.68.
- **128 neurons is best**, and measures what overlap costs at 64: about 8 points on partial symbols. But it no longer
  needs the overlap. A bigger pool is worth it only with more symbols than separate groups could hold, which needs
  more distinct glyphs than the 5 × 7 font offers.
- **Balanced codes get most of the way there at 64 neurons:** the overlap of 128 random neurons (0.53 against 0.50),
  noise tolerance close to it (91% at 10 Hz against 94%), and more consistent results across seeds. Without noise,
  partial recall is about the same as random codes (70% against 69%).
- **One loss:** with the new codes, U's assembly ends up competing with M's and 0's, and partial U drops to 3 of 60.
  Which symbols suffer depends on how the assemblies happen to overlap, so another seed for the codes would move the
  problem elsewhere.
- Results for the random codes, 96 and 128 are kept in `code/results/` (`full-random-codes.json`, `full-pool96.json`,
  `full-pool128.json`).

## Experiment: a learned readout

The readout trails the pool (70% against 83% for partial symbols), so the next idea was to let the readout *learn*
which memory activity means which symbol, from the memory's real recall activity, cross-talk included. With
`READOUT_LEARN=1`, `make_project.py`:

- replaces the fixed assembly → readout synapses with learning synapses from every memory neuron to every readout
  neuron (0–0.1 mV at first);
- adds a readout-training phase after memory training (76.8–96 s): whole symbols, the memory frozen and recalling,
  and a readout teacher driving the right readout neuron (100 Hz, 12 mV);
- freezes the readout at 96 s with a second gate (`rgate`, modulator `consolidate_readout`, a receptor on the readout
  neurons only), and tests from there (whole symbols to 115.2 s, partial to 259.2 s).

Seed 1 (and 2 for the first row):

| Readout learning (cap, potentiation / depression) | Readout right: whole / partial | Learned weights: own assembly / others |
| --- | --- | --- |
| fixed readout (kept) | 96% / 70% (seeds 1–4) | 1.5 / 0 mV (fixed) |
| cap 2, +0.05 / −0.03 | 0% / 0% | 0.23–0.90 / 0.05–0.65 |
| cap 1, +0.01 / −0.006 | 0% / 0% | 0.12 / 0.06 |
| cap 0.5, +0.01 / −0.006 | 0% / 0% | 0.12 / 0.06 |
| cap 1, +0.02 / −0.02 | 0% / 0% | 0.06 / 0.05 |

- **With fast learning, one readout takes over.** `out-A` ended with 0.59 mV from neurons outside its assembly (against
  0.90 from its own), and won for nearly every symbol. As soon as a readout fires for another symbol, STDP strengthens
  its synapses from that symbol's neurons too, so it fires for it more: rich get richer.
- **With slow learning, the weights stay far too weak** (about 0.1 mV against the fixed 1.5) and no readout fires.
- The memory itself was unaffected (the right assembly is still the most active one for 94% of whole symbols).
- **Why it can't work here:** this STDP only strengthens synapses between neurons that fire together. A readout that
  discounts shared neurons needs something that *weakens* synapses from neurons active for other symbols, such as
  weight normalisation, anti-Hebbian depression, or a learning signal that also punishes mistakes. The engine has none
  of these, except a negative `learning_rate` in three-factor learning, which could be tried with a "wrong answer"
  modulator.
- The fixed readout stays. The option remains in the generator so the experiment can be repeated.

## Experiment: more symbols in bigger pools

The point of overlapping assemblies is capacity, so the last test stores twice as many symbols as separate groups of 8
could hold, at two larger sizes (`N_SYMBOLS` and `POOL` in `make_project.py`). Every neuron is still in exactly 2
assemblies. The 5 × 7 font was extended with B D G I O Q R S W 6 8 9; only glyphs with at least 6 long line features
are used, and there are 31 of those, so 30 is the most symbols possible. The run lengthens with the number of symbols
(8 training cycles, 2 recall cycles, then 144 s of partial symbols).

| Symbols / pool | Symbols | Separate groups of 8 would hold |
| --- | --- | --- |
| 16 / 64 (the project) | A E K M T U V X Z 0 1 2 3 4 5 7 | 8 |
| 24 / 96 | A B D F G K L M Q T U V W X Z 0 1 2 3 4 5 6 7 9 | 12 |
| 30 / 120 | the 24, plus E H I N O R | 15 |

Seeds 1–4 (chance is 1 in 16, 24 and 30):

| Test | 16 / 64: readout / pool | 24 / 96: readout / pool | 30 / 120: readout / pool |
| --- | --- | --- | --- |
| whole, no noise | 96% / 98% | 92% / 98% | 75% / 87% |
| partial, no noise | 70% / 83% | 59% / 74% | 42% / 64% |
| partial, 5 Hz noise | 87% / 94% | 75% / 85% | 54% / 77% |
| partial, 10 Hz noise | 91% / 95% | 77% / 85% | 54% / 71% |

- **24 symbols in 96 neurons work almost as well as 16 in 64** for whole symbols (the memory picks the right assembly
  98% of the time). Partial symbols drop by about 10 points.
- **30 symbols in 120 neurons break down,** and mostly not in the memory: the glyphs themselves become too alike for
  line features. In the 30-symbol set, B's long lines are *all* contained in E's (11 of 11), and F's in B's (9 of 10,
  also in the 24-symbol set). A, B and O are never recalled correctly as whole symbols; A, B, E, F, G, H, L, O, T, U,
  V and 6 almost never as partial ones (at most 4 of 32). Symbols with distinctive strokes still work at 30: D, I, K,
  M, R, V, W, X, Z and every digit are 8 of 8 whole.
- **The bottleneck has moved from the memory to the input.** Overlapping assemblies hold 30 memories in 120 neurons
  without trouble for symbols the features can tell apart. To store more *similar* symbols, the feature layer needs
  more kinds of features (line ends, corners, curves), or a finer retina; more memory neurons won't help.
- The results are in `code/results/full-24symbols.json` and `full-30symbols.json`, with the designs (symbols, codes,
  features) beside them.

## Experiment: endpoint detectors

The scaling experiment showed that the input, not the memory, limits recall, and that the hardest pairs are
*subsets*: F is E without its bottom bar, L is E without two bars, O is 0 without the diagonal. Features that respond
to something being present can't separate a subset from its superset; that needs features that respond to *absence*.
In visual cortex, **end-stopped cells** do this: they respond to a line that stops, and are inhibited when it
continues.

An endpoint detector here (`ENDS=1` in `make_project.py`, now the default) has:

- **excitation** from the last two cells of a stroke (the stop cell and its neighbour in one of 8 directions; 8
  pixels at 1.2 mV, like a short line detector);
- **inhibition** from every other neighbour of the stop cell (up to 7 cells, 28 pixels at −2 mV), so a continuation,
  branch or corner there silences it.

There are 212 (8 directions at every cell where the stroke fits). Symbols switch on 0–4 of them: E has three (the
right ends of its bars), F the top and middle ones plus the free bottom end of its vertical, B, O and 0 none. On seed 1
the expected detectors fired 11–12 times per presentation and the others almost never (0.3 per presentation).

Seeds 1–4, with no other change:

| Test | 16 symbols: lines only | 16 symbols: + endpoints | 30 symbols / 120 neurons: lines only | 30 symbols: + endpoints |
| --- | --- | --- | --- | --- |
| whole | 96% / 98% | **98% / 100%** | 75% / 87% | **83% / 90%** |
| partial, no noise | 70% / 83% | **91% / 96%** | 42% / 64% | **62% / 81%** |
| partial, 5 Hz noise | 87% / 94% | **94% / 98%** | 54% / 77% | **67% / 82%** |
| partial, 10 Hz noise | 91% / 95% | **94% / 97%** | 54% / 71% | **63% / 76%** |

(Readout / pool.)

- **The largest single gain in the project.** Partial symbols go from 70% to 91% at the readout (90–92% on every
  seed), and the weakest symbols recover most: partial T from 34 to 59 of 60, 7 from 9 to 53, U from 3 to 39, V from
  19 to 39.
- **Why it works for damaged symbols:** removing cells breaks long lines, but the ends of the surviving strokes often
  stay, and each says exactly where a stroke stops. Before, damaged thin symbols often switched on too little to
  ignite their assembly; now almost none leave every readout silent (at most 7%, against up to 42%).
- **Noise no longer helps much** (91% → 94%), because the network no longer depends on noise to push broken lines over
  threshold.
- **With 30 symbols** it helps too (partial 42% → 62%). E and L now work as whole symbols (8 and 7 of 8, against 4 and
  5), but F is still read as E (one distinguishing endpoint among about 40 features), and B and O, which have no free
  ends, still fail. Separating those would need features for curves, closed loops or empty interiors, or a memory that
  counts missing evidence against an assembly.
- The earlier results are kept in `code/results/full-no-endpoints.json`, and the 30-symbol run in
  `full-30symbols-endpoints.json` (with its design).

## Compared with the other engram projects

| | `engrams` | `engrams-learning-off-neuromodulator` | this project |
| --- | --- | --- | --- |
| Symbols / memory neurons | 6 / 48 | 6 / 48 | **16 / 64** |
| Memory | one group of 8 per symbol, fixed binding | the same | overlapping assemblies of 8, learned binding |
| Input to memory | 35 pixels (5 × 7) | the same | 394 line and endpoint features from 140 pixels (10 × 14) |
| Learning after training | on (decays) | off (gate) | off (gate) |
| Whole symbols | 100% at first, then decays | 100% throughout | 98% readout, 100% pool |
| Partial symbols | 100% at first, then decays | 100% throughout | 91% readout, 96% pool |
| Noise | decays sooner | fine to 20 Hz | fine to 10 Hz (94% partial) |

This project holds almost three times as many symbols, with fewer memory neurons per symbol (4 against 8), in a way
that is closer to biology. In exchange, accuracy is a little lower, mostly for incomplete symbols.

**`engram-ei`** asks a different question, so it isn't in the table: it stores no symbols and has no readout. It
models engrams as cell assemblies in a large random network (1,000 excitatory and 250 inhibitory neurons in a
balanced, asynchronous irregular state), and studies how assemblies form, stay apart and are recalled
([its notes](../../engram-ei/docs/notes.md)). What it adds to this project's picture:

- **No teacher picks the assembly's internal wiring.** A stimulus drives a group of cells, and STDP alone binds them
  into an assembly through the random recurrent connections; a 20 ms kick to part of it recalls the rest, in
  proportion to the cue, and the burst ends by itself ([steps 2–4](../../engram-ei/docs/notes.md#step-2-learning-one-assembly)). In its step 6
  the stimulus drives a larger pool and the network decides which cells join
  ([allocation and linking](../../engram-ei/docs/notes.md#step-6-allocation-and-linking)).
- **Inhibitory plasticity keeps assemblies apart.** Assemblies encoded one after another bind to each other and merge
  unless the inhibition onto each excitatory cell adapts to hold it near a target rate (`istdp`, added to the engine
  for it) ([step 5](../../engram-ei/docs/notes.md#step-5-several-assemblies)). This project avoids the problem differently, with fixed strong
  inhibition and a teacher.
- **Learning can stay on.** With the gate removed, its assemblies slowly capture their inputs and each other, and
  weight decay stops that only by erasing them. Synaptic normalization (`normalize=true`, also new in the engine:
  each neuron holds the total weight of its normalized inputs fixed) makes it stable for at least 10 minutes
  ([step 7](../../engram-ei/docs/notes.md#step-7-continual-learning)).

## Next steps

1. **Done: short line detectors** ([the experiment](#experiment-short-line-detectors)), after training on damaged
   examples showed that the fix can't come from training alone
   ([that experiment](#experiment-training-on-damaged-and-noisy-examples)).
2. **Done: damping homeostasis on the memory neurons** ([the experiment](#experiment-damping-homeostasis-on-the-memory-neurons)).
3. **Done: pool size and balanced codes** ([the experiment](#experiment-pool-size-and-balanced-codes)). Balanced
   assemblies in 64 neurons are kept; a bigger pool only makes sense with more symbols.
4. **Tried: a learned readout** ([the experiment](#experiment-a-learned-readout)). With STDP alone it fails: one
   readout takes over, or the weights stay too weak. A readout that learns from its mistakes would need a punishing
   signal, for example three-factor learning with a negative learning rate and a "wrong answer" modulator.
5. **Done: endpoint detectors** ([the experiment](#experiment-endpoint-detectors)): the largest gain (partial 70% →
   91%). U and V remain the weakest pair.
6. **Done: more symbols in bigger pools** ([the experiment](#experiment-more-symbols-in-bigger-pools)). 24 symbols in
   96 neurons work nearly as well as 16 in 64; at 30 the glyphs become too alike for line features. Endpoints help
   there too (partial 42% → 62%), but the subset pairs (F in E, O in 0) and symbols with no free ends (B, O) need
   more: curve or closed-loop features, or a memory that counts missing evidence against an assembly.
7. **Let assemblies form without a teacher.** Here the teacher picks each assembly. In the brain, competition decides
   which neurons respond to a new input. Without the teacher, the pool would have to pick its own winners through
   inhibition and learning, which is a harder but more biological experiment. `engram-ei` has the pieces for it in a
   random network ([steps 2–6](../../engram-ei/docs/notes.md#step-2-learning-one-assembly)): Hebbian E→E learning with a weight cap, and `istdp`
   on inhibition onto the memory neurons so that a new assembly can't take over the pool. Here the pool would also
   need the features to drive a sparse, symbol-specific set of memory neurons before any learning, which a pool of 64
   with all-to-all feature input may not give.
8. **Leave learning on after training.** The gate is what keeps accuracy flat now. `engram-ei`'s step 7 suggests
   what it would take to drop it: `normalize=true` on the plastic connections (feature → memory and memory → memory),
   so a memory neuron's total input can't grow, and probably `istdp` so that frequently recalled assemblies don't
   start firing more. Worth trying with the noisy input files, where learning that stayed on would see every noisy
   presentation. In `engram-ei`, normalization also made the assemblies weaker (it takes from the other inputs as the
   assembly's own synapses grow), so recall thresholds here might need retuning.

## How it was measured

- `code/measure.spec.ts` (run by `code/run-measure.sh`), adapted from the engram projects' harness. It sends the input
  file's data tables with the sources, steps 600 ms at a time, and records each readout and memory neuron's spikes per
  presentation, and every 16 presentations the mean learned weights onto each assembly.
- Seeds 1–4 for the results, seed 1 (and 2, for the last tuning row) for the tuning.
- Charts and diagrams: `code/diagrams.py`. The data: `code/results/full.json` (and, for earlier versions of the
  network, `full-no-endpoints.json`, `full-random-codes.json`, `full-no-homeostasis.json` and `full-long-features-only.json`; for other pool
  sizes, `full-pool96.json` and `full-pool128.json`). Everything in the network and input
  files is generated by `code/make_project.py`.
