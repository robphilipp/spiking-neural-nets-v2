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

## Limits

- The sheet has far fewer cells than cortex and one layer, one kind of excitatory and one kind of inhibitory cell.
- The outside input is completely independent from cell to cell. In a brain it isn't, and correlations here are lower for that.
- Its strength was chosen by scanning until rates were low and firing irregular. So "fires like cortex" shows that such a setting
  exists, not that it was predicted.
- All excitatory cells fire at similar rates (median equal to the mean). In cortex most fire little and a few a lot.
- Scaling takes 20 s here, hours in cortex. Excitation doesn't learn by spike timing yet.
- One run of each learning start and target. The excitatory cells' positions are the same in all runs.

## Next steps

1. **Rates that differ between cells**, as in cortex: different numbers of inputs, thresholds and weights with a long tail.
2. **Does the sheet respond?** A brief input in one place: does it spread, and does the answer depend on the state?
3. **Let excitation learn by spike timing.** Do waves leave traces in the wiring, and do these bring patterns back?
4. **Sizes of the bursts of activity** near the border: is there a typical size, or all sizes?

## Networks and code

All take `outside.inputs.toml`.

| Network | |
| --- | --- |
| `network-irregular.boo` | Irregular firing |
| `network-waves.boo` | Waves |
| `network-bursts.boo` | Bursts of the whole sheet |
| `network-learning.boo` | Starts with excitation too strong and inhibition too weak; both adapt |

- `code/sheet.py`: the network, a run, the measures. `code/networks.py` writes the four networks.
- `code/studies.py`: the studies, with their numbers in [data](data). `code/plots.py`: the figures.
- One second takes 5-7 s of computing on one worker for irregular firing and waves, and about 20 s for bursts and at the start of
  learning.
