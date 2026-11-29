# Memory engrams as overlapping assemblies: notes

The `engrams` projects give every symbol its own group of 8 neurons, so 48 neurons hold 6 symbols. This project
stores **16 symbols in 64 neurons** by letting memories share neurons, and puts a **feature layer** between a larger
retina and the memory. What it is, how it works, what was measured, and what still doesn't work well.

Contents: [Summary](#summary) · [Why overlapping assemblies](#why-overlapping-assemblies) ·
[The network](#the-network) · [The feature layer](#the-feature-layer) · [The assemblies](#the-assemblies) ·
[Training and recall](#training-and-recall) · [Results](#results) ·
[What the output looks like](#what-the-output-looks-like-for-each-symbol) · [What goes wrong](#what-goes-wrong) ·
[Tuning history](#tuning-history) · [Training on damaged examples](#experiment-training-on-damaged-and-noisy-examples) ·
[Compared with the other engram projects](#compared-with-the-other-engram-projects) ·
[Next steps](#next-steps) · [How it was measured](#how-it-was-measured)

## Summary

- **Capacity:** 16 symbols (A E K M T U V X Z 0 1 2 3 4 5 7) are each stored as an assembly of 8 neurons, chosen at
  random from a pool of 64. Any two assemblies share at most 2 neurons, and most neurons belong to 2 or 3 assemblies.
  As separate groups of 8, the same 64 neurons would hold 8 symbols.
- **Features:** a 10 × 14 retina feeds 76 line detectors (horizontal, vertical, and the two diagonals). The memory
  learns from strokes, not pixels.
- **Whole symbols** (seeds 1–4): the readout names the right symbol 89% of the time, and the pool's most active
  assembly is the right one 95% of the time. Untrained, nothing fires.
- **Partial symbols** (every third glyph cell missing): 54% at the readout and 70% from the pool. That's much weaker
  than the 6-engram network managed (100%), because a missing cell breaks every line through it. Random noise on the
  pixels *helps* here: 76% and 89% at 10 Hz.
- **No decay:** learning is switched off at the end of training by the neuromodulator gate from
  `engrams-learning-off-neuromodulator`, and accuracy is flat to 240 s.
- **Three changes were essential** in tuning: memory neurons resting at −10 mV, so inhibition can push them below
  rest (the engine floors the potential at the resting potential); faster learning; and competition between the
  readout neurons. See [Tuning history](#tuning-history).

## Why overlapping assemblies

In the earlier networks each memory owns a group of neurons, the way a "grandmother cell" would. Brains don't seem to
work like that. In the hippocampus (CA3) and in cortex a memory is a sparse set of neurons scattered through a large
population, and each neuron takes part in many memories. The set is held together by strengthened synapses among
its members, so activating part of it brings back the rest.

The advantage is capacity. With N neurons in groups of k there are only N/k memories. With sparse overlapping sets
the theoretical capacity grows roughly with (N/k)², because what has to stay distinct is the *combination*, not each
neuron. The cost is interference: memories that share neurons can pull each other in. That's managed by keeping
assemblies sparse and the overlaps small, and by inhibition that lets only one assembly be active at a time.

## The network

![The network: retina, line features, the memory pool with the assembly for A, inhibition, readout and gate](img/network-overview.png)

| Layer | Neurons | Notes |
| --- | --- | --- |
| `pixel` | 140 | 10 × 14 grid; each glyph cell is a 2 × 2 block of pixels |
| `feat-h`, `feat-v`, `feat-r`, `feat-f` | 21 + 25 + 15 + 15 = 76 | line detectors, threshold 10 mV, decay 20 ms |
| `mem` | 64 | 8 × 8 grid; threshold 10 mV, decay 20 ms, **resting potential −10 mV**, noise 0.3 mV, receptor for `consolidate` |
| `inhibitory` | 12 | as in the engram projects |
| `out-A` … `out-7` | 16 | readout, threshold 8 mV |
| `gate` | 1 | releases `consolidate` from the end of training |

| Synapses | Weight | Learns? |
| --- | --- | --- |
| pixel → feature (each detector's 12 pixels) | 0.8 mV | no |
| every feature → every memory neuron | 0.05–0.15 mV at first, up to 2 mV | **yes**: +0.1 / −0.06 within 20 ms |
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

![The line features each of the 16 symbols switches on](img/features.png)

- Symbols switch on 6–13 features. Symbols with fewer than 6 (J and Y) were left out, because they couldn't drive an
  assembly reliably.
- The 16 symbols were chosen from 24 glyphs, greedily, to keep the feature overlap between any two low. The worst
  pair still shares most of the smaller symbol's features (89%), and similar pairs (U and V, U and A) are where
  recall fails most.
- A feature belongs to many symbols (the left vertical bar is in A, E, K, M, U, V...). So learning gives each feature
  connections onto several assemblies, and only the *combination* of features picks one.

## The assemblies

![Four of the assemblies in the pool, and how many assemblies each neuron belongs to](img/assemblies.png)

- Each symbol's assembly is 8 neurons chosen at random (seed 7 in `make_project.py`), redrawn until every pair of
  assemblies shares at most 2 neurons. Two assemblies share 0.8 neurons on average.
- 128 memberships in 64 neurons: 4 neurons are in no assembly, 15 in one, 25 in two, 17 in three and 3 in four.
- The links that hold an assembly together are learned. During training the teacher fires an assembly's 8 neurons
  together, and STDP strengthens the synapses among them (to about 0.5 mV, against 0.14 mV between neurons that aren't
  in the same assembly).

## Training and recall

| Time | Phase |
| --- | --- |
| 0–76.8 s | **Training:** the 16 symbols in turn (400 ms on, 200 ms off), 8 cycles. A teacher drives the shown symbol's assembly at 100 Hz, 12 mV. |
| 76.8–96 s | **Recall:** the symbols alone, 2 cycles. The gate fires from 76.8 s, so learning is off. |
| 96–240 s | **Pattern completion:** every third lit glyph cell (in reading order) left out. |

The input files read their patterns from tables in `data/`: `glyphs.csv` and `partial.csv` (140 pixels per symbol)
and `codes.csv` (64 pool neurons per symbol, 1 for the assembly's members). The formula looks them up with
`data("glyphs", symbol, c)`, where the symbol number is the table's "time" column.

After training, a symbol's features drive its assembly most (own features onto an assembly: 1.97 mV on average, all
other features 0.66 mV). The assembly's neurons excite each other, inhibition holds the others down, and the
assembly's readout neuron outcompetes the other readouts.

## Results

240 s runs, seeds 1–4, the project's four input files.

![Readout and pool accuracy over time, at three noise levels](img/recall-over-time.png)

| Input | Whole: readout | Whole: pool | Partial: readout | Partial: pool | Lead (whole / partial) |
| --- | --- | --- | --- | --- | --- |
| no noise | 89% | 95% | 54% | 70% | 4.4 / 1.3 spikes |
| 5 Hz noise per pixel | 91% | 97% | 67% | 81% | 5.1 / 1.9 |
| 10 Hz noise per pixel | 86% | 95% | 76% | 89% | 5.2 / 2.5 |
| untrained | 0% | 0% | 0% | 0% | – |

- **Readout right:** the shown symbol's readout fired strictly more than every other readout (a tie counts as wrong).
  **Pool right:** of the 16 assemblies, the one with the most spikes in total is the shown symbol's. Chance is 1 in
  16 (6%).
- **Accuracy doesn't decay.** It's flat from 96 s to 240 s at every noise level, because learning is off.
- **The memory is sparse but not clean.** During whole-symbol recall the 8 most active neurons are 78% inside the
  right assembly, but only 31% of all pool spikes are, out of about 285 per presentation. Neurons outside the
  assembly fire weakly, driven by features they share with other symbols.
- **The readout is the weaker link.** The pool holds the right answer more often than the readout reports it,
  especially for partial symbols. With leads of 1–5 spikes per presentation, the readout's competition only just
  settles it.

By symbol (no noise):

![Recall by symbol, whole and partial](img/recall-by-symbol.png)

| Symbol | A | E | K | M | T | U | V | X | Z | 0 | 1 | 2 | 3 | 4 | 5 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Whole (of 8) | 7 | 8 | 8 | 8 | 8 | **1** | 7 | 8 | 7 | **4** | 8 | 8 | 8 | 8 | 8 | 8 |
| Partial (of 60) | 39 | 28 | 58 | 58 | 37 | 12 | **7** | 46 | **8** | 36 | 24 | 35 | **9** | 60 | 56 | **7** |

## What the output looks like for each symbol

Each symbol has its own readout neuron, `out-<symbol>`, fed by the 8 memory neurons of its assembly. When a symbol is
shown, its readout should fire most. In the raster (neurons starting with `out-`), that looks like this:

- **During training (0–76.8 s)** the teacher drives the right assembly, so only the right readout fires: about 17
  spikes per 400 ms presentation, with every other readout silent.
- **During recall (from 76.8 s)** the features drive the memory, and the picture is less clean. The right readout fires
  most (6–15 spikes per presentation, whole symbols), but symbols that share many features with others also switch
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
| A | `out-A` | mem-3, mem-4, mem-9, mem-25, mem-41, mem-52, mem-60, mem-63 | 15 | `out-M` 12, `out-E` 12, `out-0` 6, `out-U` 6 | 5 | `out-M` 4, `out-E` 3, `out-U` 2, `out-0` 2 | 0% |
| E | `out-E` | mem-2, mem-3, mem-12, mem-13, mem-23, mem-32, mem-37, mem-58 | 14 | `out-A` 11, `out-M` 8, `out-5` 6, `out-U` 6 | 4 | `out-A` 3, `out-M` 2, `out-5` 2, `out-U` 2 | 0% |
| K | `out-K` | mem-4, mem-5, mem-11, mem-15, mem-26, mem-27, mem-35, mem-62 | 12 | none | 3 | none | 0% |
| M | `out-M` | mem-7, mem-14, mem-36, mem-37, mem-40, mem-52, mem-58, mem-63 | 15 | `out-A` 12, `out-E` 6, `out-U` 6, `out-5` 5 | 6 | `out-A` 3 | 0% |
| T | `out-T` | mem-7, mem-9, mem-17, mem-18, mem-19, mem-26, mem-34, mem-36 | 9 | none | 1 | none | 32% |
| U | `out-U` | mem-3, mem-8, mem-13, mem-31, mem-34, mem-36, mem-39, mem-43 | 11 | `out-M` 11, `out-A` 11, `out-E` 10, `out-0` 10 | 2 | `out-E` 2, `out-A` 2, `out-0` 2, `out-M` 2 | 2% |
| V | `out-V` | mem-19, mem-20, mem-23, mem-29, mem-37, mem-49, mem-54, mem-60 | 9 | `out-U` 7, `out-T` 5, `out-M` 5, `out-A` 4 | 1 | none | 28% |
| X | `out-X` | mem-18, mem-21, mem-28, mem-31, mem-33, mem-38, mem-46, mem-56 | 6 | none | 2 | none | 18% |
| Z | `out-Z` | mem-4, mem-5, mem-17, mem-30, mem-42, mem-44, mem-53, mem-58 | 11 | `out-5` 8, `out-0` 8, `out-E` 8, `out-7` 7 | 2 | `out-5` 2, `out-0` 2, `out-7` 2, `out-E` 2 | 3% |
| 0 | `out-0` | mem-1, mem-18, mem-22, mem-24, mem-42, mem-45, mem-56, mem-57 | 15 | `out-A` 14, `out-E` 13, `out-M` 12, `out-5` 12 | 8 | `out-A` 7, `out-5` 6, `out-M` 6, `out-E` 5 | 0% |
| 1 | `out-1` | mem-8, mem-10, mem-17, mem-25, mem-28, mem-35, mem-56, mem-63 | 7 | none | 1 | none | 38% |
| 2 | `out-2` | mem-0, mem-11, mem-16, mem-18, mem-29, mem-31, mem-37, mem-53 | 9 | none | 1 | none | 32% |
| 3 | `out-3` | mem-16, mem-32, mem-39, mem-41, mem-43, mem-44, mem-47, mem-54 | 8 | `out-5` 6, `out-A` 5, `out-E` 5, `out-M` 5 | 1 | none | 43% |
| 4 | `out-4` | mem-6, mem-25, mem-30, mem-40, mem-50, mem-60, mem-61, mem-62 | 13 | none | 7 | none | 0% |
| 5 | `out-5` | mem-7, mem-22, mem-23, mem-30, mem-32, mem-38, mem-57, mem-61 | 12 | `out-M` 4 | 2 | none | 5% |
| 7 | `out-7` | mem-1, mem-9, mem-13, mem-20, mem-23, mem-33, mem-44, mem-62 | 7 | `out-Z` 5 | 1 | none | 45% |

How to read it:

- **Clean symbols:** K, T, X, 1, 2, 4 and 5 light up essentially only their own readout. They have strokes few other
  symbols share (K's diagonals, X's crossing, 4's crossed bars, T's lone top bar and stem).
- **The "A family":** A, E, M, U and 0 all have long vertical bars down both sides or the left side, so they switch on
  each other's readouts strongly: showing 0 gives `out-0` 15 spikes but `out-A` 14 and `out-E` 13. The right one
  usually still wins, but by a few spikes. U is the worst case: four other readouts fire about as much as `out-U`
  (11), so U is read wrongly most of the time (see [What goes wrong](#what-goes-wrong)).
- **Partial symbols** give much weaker output (1–8 spikes), and thin ones (T, V, X, 1, 2, 3, 7) leave every readout
  silent in a fifth to nearly half of their presentations, because the broken lines no longer switch on features.

## What goes wrong

- **Similar symbols pull towards A.** The most frequent errors are U read as A (35 presentations), E read as A (27)
  and V read as A (27). A has two long vertical bars and two horizontals, so it shares many features with U, E and
  V, and its assembly ends up with strong input from all of them.
- **Partial symbols often fire nothing at all.** The most common partial failure is no readout firing (7, 3, 1 and
  2). Removing every third cell breaks most 3-cell lines in a thin symbol. 7, for example, keeps almost no complete
  line, so its features go quiet and nothing drives its assembly. The 6-engram network read raw pixels, and two
  thirds of a symbol's pixels were still two thirds of its input.
- **Noise helps partial symbols.** Random spikes push detectors whose line is two-thirds complete over threshold.
  That suggests the detectors are slightly too strict for occluded input. Making them more sensitive across the board
  (pixel weight 0.9 or more) spoiled training instead; see below.
- **Ties.** A few whole-symbol presentations fail on a tie between two readouts.

## Tuning history

The first version (in the table's first row) learned nothing useful. Each row changed one or two things from the row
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

## Compared with the other engram projects

| | `engrams` | `engrams-learning-off-neuromodulator` | this project |
| --- | --- | --- | --- |
| Symbols / memory neurons | 6 / 48 | 6 / 48 | **16 / 64** |
| Memory | one group of 8 per symbol, fixed binding | the same | overlapping assemblies of 8, learned binding |
| Input to memory | 35 pixels (5 × 7) | the same | 76 line features from 140 pixels (10 × 14) |
| Learning after training | on (decays) | off (gate) | off (gate) |
| Whole symbols | 100% at first, then decays | 100% throughout | 89% readout, 95% pool |
| Partial symbols | 100% at first, then decays | 100% throughout | 54% readout, 70% pool |
| Noise | decays sooner | fine to 20 Hz | helps partial symbols up to 10 Hz |

This project holds almost three times as many symbols, with fewer memory neurons per symbol (4 against 8), in a way
that is closer to biology. In exchange, accuracy is lower, especially for incomplete symbols.

## Next steps

1. **Fix partial symbols in the feature layer.** Add short (2-cell) line detectors alongside the 3-cell ones, or
   let a 3-cell detector fire on 2 of its 3 cells, so a broken stroke still says something. Noise already shows that a
   little extra drive helps, and training on damaged examples showed that the fix can't come from training alone
   (see [the experiment](#experiment-training-on-damaged-and-noisy-examples)).
2. **Separate similar symbols.** U, V and E lose to A. Corner and end-of-line detectors would distinguish U from A
   (A has a top bar; U has an open top), and so would a symbol set chosen on feature overlap with a stricter limit.
3. **Grow the pool.** 64 neurons with 16 assemblies of 8 is dense (most neurons are in 2–3 assemblies). With 128
   neurons and the same 8 per assembly, overlaps would fall and interference with them.
4. **Let assemblies form without a teacher.** Here the teacher picks each assembly. In the brain, competition decides
   which neurons respond to a new input. Without the teacher, the pool would have to pick its own winners through
   inhibition and learning, which is a harder but more biological experiment.

## How it was measured

- `code/measure.spec.ts` (run by `code/run-measure.sh`), adapted from the engram projects' harness. It sends the input
  file's data tables with the sources, steps 600 ms at a time, and records each readout and memory neuron's spikes per
  presentation, and every 16 presentations the mean learned weights onto each assembly.
- Seeds 1–4 for the results, seed 1 (and 2, for the last tuning row) for the tuning.
- Charts and diagrams: `code/diagrams.py`. The data: `code/results/full.json`. Everything in the network and input
  files is generated by `code/make_project.py`.
