# A small patch of cortex

The ring projects had few cells, strong synapses and a loop built in. This is a flat sheet of cells wired at random to cells
nearby, with input that has no pattern. Does it fire like cortex, and what arises by itself?

## Summary

- **With weak excitation it fires like awake cortex**: 3 Hz, irregular, and cells hardly fire together.
- **With somewhat stronger excitation, waves arise by themselves.** They start in changing places and cross part of the sheet at
  about 0.2 m/s. Nearby cells then fire together, distant ones don't.
- **With still stronger excitation the whole sheet fires in bursts**, 16 a second. That isn't how healthy cortex fires.
- **The border is sharp.** Between irregular firing and bursts lie only 0.2-0.3 mV of synaptic strength.
- **Learning finds the way back.** Sheets that start with excitation too strong settle just at the waves, in 10-20 s, when
  inhibition learns and excitation is scaled. The target rate decides this: at 3 Hz or less they become irregular instead.
- **Cells that differ don't disturb the waves.** With thresholds that vary by 3 mV most cells fire little and a few a lot, as in
  cortex. But scaling toward one rate for all [erases these differences](#learning-levels-the-rates).
- **A brief kick silences more than it excites.** The cells around it fire more for 4 ms, then are quiet for about 25 ms. In the
  wave state the kicked cells answer nearly all or not at all, depending on the firing just before.

## The network

| | Here | Cortex |
| --- | --- | --- |
| Cells | 4000 excitatory, 1000 inhibitory | the same proportion |
| Sheet | 2 × 2 × 0.1 mm | many times more cells in that area |
| Inputs per cell from the sheet | 177 excitatory, 45 inhibitory, within 0.5 mm, more of them within 0.25 mm | thousands |
| Transmission | fails half the time; less reliable right after a release | often fails |
| Excitatory synapse | 0.3-1.2 mV per release at rest (weights vary), so 0.15-0.6 mV per spike | mostly under 1 mV |
| Conduction | 0.3 m/s, plus 0.8 ms | 0.1-0.5 m/s in fibers without myelin |
| Membrane | 20 ms (excitatory), 10 ms (inhibitory); rest -70, threshold -50, reset -60 mV | similar |
| Outside input | 1000 events of 1 mV a second and cell, independent | stands for the rest of the brain |

- Synapses onto inhibitory cells are 2 mV, and inhibition lasts 6 ms. Inhibition between inhibitory cells is 2.5 mV.
- Every cell gets the same number of inputs. With a fixed probability instead, cells at the edge get fewer, and they fired twice
  as much as those in the middle (7 against 3 Hz).
- Reversal potentials are real: excitation weakens toward 0 mV, inhibition toward -80 mV.

Without outside input the sheet is silent. Without inhibition (and without excitation between excitatory cells) the
excitatory cells fire at 24 Hz; with everything in place at 3 Hz.

## Three ways of firing

![Three states](figures/states.png)

16 s of each, the first second left out. Inhibition is 5 mV.

| | Irregular | Waves | Bursts |
| --- | --- | --- | --- |
| Excitation between excitatory cells | 0.6 mV | 0.9 mV | 1.2 mV |
| Rate, excitatory / inhibitory | 3.0 / 4.5 Hz | 4.2 / 13 Hz | 19 / 46 Hz |
| Irregularity (LV; random timing is 1, a clock 0) | 0.97 | 0.76 | 1.00 * |
| Correlation within 0.2 mm | 0.01 | 0.15 | 0.56 |
| Correlation beyond 1 mm | 0.00 | 0.01 | 0.43 |
| Peaks of activity that move in one direction | 10 of 395 | 193 of 391 | 176 of 239 |
| Their speed (middle half) | - | 0.14-0.27 m/s | 0.36-0.62 m/s |

\* In bursts LV is high because cells fire several times in quick succession and then pause, not because their timing is random.

**How a wave is recognized.** For every peak of the sheet's firing, the time it reaches each square of 0.2 mm is fitted by a wave
moving in one direction. It counts if that explains more than half of the variation in time. With the squares shuffled none count,
in any state. Rings spreading from a point, and waves that meet, are missed, so the share is a lower limit.

Waves in cortex travel at about 0.1-0.8 m/s, so the speed fits. It isn't an independent success: it is close to the
conduction speed, which was put in. Whether it follows that speed wasn't tested.

**Other wirings.** Three more seeds, 4 s each, give the same three states. For the waves: 49 of 107, 43 of 94 and 40 of 80 peaks
move in one direction. The last of these sheets is closer to bursts (6.2 Hz, correlation 0.05 beyond 1 mm), as expected so near the
border.

## The border

![Border and learning](figures/border.png)

Stronger inhibition moves the border to stronger excitation and makes it less steep. A sheet with fixed synapses would have to be
set to within about 0.1 mV to make waves.

## Learning sets the balance

Inhibition learns with `istdp` and excitation is scaled (`scaling`, 20 s), both toward 4 Hz, for 50 s. Four badly set starts:

| Starts with (excitation, inhibition) | Rate, last 10 s | Correlation within 0.2 mm | One direction | Ends with |
| --- | --- | --- | --- | --- |
| Weak inhibition (0.6, 1.5 mV) | 4.4 Hz | 0.01 | 2 of 286 | 0.41, 1.9 mV |
| Strong excitation (1.2, 5 mV) | 3.9 Hz | 0.13 | 102 of 227 | 1.07, 9.7 mV |
| Both (1.2, 1.5 mV) | 3.8 Hz | 0.12 | 103 of 227 | 0.96, 7.3 mV |
| Strong inhibition (0.3, 15 mV) | 2.5 Hz | 0.01 | 26 of 231, rising | 0.76, 14.4 mV |

The second and third start in or beyond the bursts and stop at the waves. The first reaches its target without them. The last still
hadn't reached the target: its excitation was growing.

**Is this just the target?** Largely. The third start again with other targets, last 10 of 30 s:

| Target | Rate | One direction | Correlation within 0.2 mm |
| --- | --- | --- | --- |
| 2.5 Hz | 3.2 Hz | 10 of 266 | 0.01 |
| 3 Hz | 3.2 Hz | 29 of 265 | 0.02 |
| 4 Hz (50 s) | 3.8 Hz | 103 of 227 | 0.12 |
| 6 Hz | 5.0 Hz | 96 of 213 | 0.20 |
| 8 Hz | 6.7 Hz | 131 of 221 | 0.29 |

The outside input alone gives about 3 Hz. To fire more, cells must excite each other, and that is when waves arise. No target
between 4 and 8 Hz ended in bursts of the whole sheet.

## Cells that differ

In cortex a few cells fire a lot and most fire little: the logarithm of the rate has an SD of about 1. Here the thresholds of the
excitatory cells differ, normally distributed around -50 mV (in eight groups of 500). 8 s each:

| SD of the thresholds | SD of ln(rate) | Spikes from the busiest fifth | Cells below 1 Hz | Mean rate |
| --- | --- | --- | --- | --- |
| Irregular, 0 mV | 0.23 * | 26% | 0% | 3.0 Hz |
| Irregular, 2 mV | 0.77 | 42% | 12% | 3.1 Hz |
| Irregular, 3 mV | 1.10 | 53% | 24% | 3.3 Hz |
| Irregular, 4 mV | 1.35 | 63% | 36% | 3.6 Hz |
| Waves, 0 mV | 0.24 * | 27% | 0% | 4.0 Hz |
| Waves, 3 mV | 1.09 | 50% | 19% | 4.0 Hz |
| Waves, 4 mV | 1.33 | 58% | 27% | 4.5 Hz |

\* Mostly from counting few spikes per cell. That adds a little to the other rows too.

At 3 mV the spread is that of cortex, and the kind of firing stays: irregular firing stays irregular, and in the wave sheet nearby
cells still fire together and distant ones don't. 3 mV was picked for this.

## Learning levels the rates

The wave sheet with thresholds that differ by 3 mV, then learning for 40 s toward 4 Hz:

| What learns | SD of ln(rate), first 10 s | Last 10 s |
| --- | --- | --- |
| Inhibition | 1.02 | 0.73, still falling |
| Excitation is scaled | 0.76 | 0.16 |
| Both | 0.70 | 0.22 |

Each rule steers every cell toward the same rate, so with enough time all cells become alike. That can't be how cortex does it:
there the rates stay different for a long time, and cells that are disturbed return to their own rate. Here each cell would need
its own target, or the rule would have to hold the mean of a neighborhood instead of each cell.

## A kick in the middle

All 75 excitatory cells within 0.15 mm of the middle get one event of 20 mV at the same moment, 40 times, 307 ms apart. Thresholds
differ by 3 mV.

![Rates, kicks and leveling](figures/kick.png)

- **First excitation, then silence.** Cells at 0.15-0.3 mm fire at 28 Hz (irregular), 41 Hz (waves) and 57 Hz (bursts) from 2 to
  4 ms after the kick. Then they are almost silent until about 25-30 ms, and fire somewhat more than usual at 40-60 ms.
- **In all, the kick takes spikes away around it.** In the 50 ms after it, irregular cells at 0.15-0.5 mm lose 0.06-0.07 spikes each,
  of about 0.17. In the wave state the loss is smaller, and clear only at 0.3-0.5 mm.
- **It doesn't start a wave** on average: the extra firing reaches about 0.5 mm. In the bursting sheet it goes farther, and the peak
  at 0.5-0.7 mm comes 2 ms later than nearby.
- **The answer depends on the state.** Spikes per kicked cell within 4 ms:

| | Mean | SD between kicks | Correlation with the firing in the 30 ms before |
| --- | --- | --- | --- |
| Irregular | 0.78 | 0.26 | -0.14 |
| Waves | 0.56 | 0.44 | -0.82 |
| Bursts | 0.35 | 0.46 | -0.68 |

In the wave state almost every kicked cell fires, or almost none. If the cells around fired above 5 Hz in the 30 ms before, inhibition
is still strong and the same kick does nothing.

In cortex, too, a brief stimulus is followed by a pause, and the same stimulus gives different answers depending on the ongoing
activity. The pause there usually lasts longer, 100 ms or more. Slow inhibition (GABA-B) is missing here.

## Limits

- The sheet has far fewer cells than cortex and one layer, one kind of excitatory and one kind of inhibitory cell.
- The outside input is completely independent from cell to cell. In a brain it isn't, and correlations here are lower for that.
- Its strength was chosen by scanning until rates were low and firing irregular. So "fires like cortex" shows that such a setting
  exists, not that it was predicted.
- Up to "Learning sets the balance" all excitatory cells are alike. Thresholds are only one reason why cells differ in cortex; there
  the numbers of synapses and their strengths differ widely as well.
- The kick is artificial: many cells at the same instant, in one place, of one size.
- Scaling takes 20 s here, hours in cortex. Excitation doesn't learn by spike timing yet.
- One run (one wiring) of each learning start and target, and of the kicks and thresholds. The excitatory cells' positions are the same in all runs.

## Next steps

1. **Let excitation learn by spike timing.** Do waves leave traces in the wiring, and do these bring patterns back?
2. **Keep the cells different while they learn**: a target of its own for each cell, or for the mean of a neighborhood.
3. **A natural stimulus**: weaker, longer and spread out, and two places at once.
4. **Sizes of the bursts of activity** near the border: is there a typical size, or all sizes?

## Networks and code

All take `outside.inputs.toml` and `kick.inputs.toml` (the same, with kicks in the middle).

| Network | |
| --- | --- |
| `network-irregular.boo` | Irregular firing |
| `network-waves.boo` | Waves |
| `network-differing.boo` | Waves, with thresholds that differ by 3 mV |
| `network-bursts.boo` | Bursts of the whole sheet |
| `network-learning.boo` | Starts with excitation too strong and inhibition too weak; both adapt |

- `code/sheet.py`: the network, a run, the measures. `code/networks.py` writes the networks and the kick input.
- `code/studies.py`: the studies, with their numbers in [data](data). `code/plots.py`: the figures.
- One second takes 5-7 s of computing on one worker for irregular firing and waves, and about 20 s for bursts and at the start of
  learning.
