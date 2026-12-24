# A more realistic ring: which collective states can it hold?

## Summary

In [ring-jitter](../../ring-jitter), learning broke uneven rings: one wave became many. This project gives the same
rings more realistic neurons and learning. It asks more than "does the ring break?": which collective states does it
have, how do they depend on coupling and disorder, and does it move between them? The number of waves going round is
the state. One wave is about 4 Hz per neuron, and each further wave adds about 4 Hz.

- **Realistic learning no longer breaks the ring.** With one wave started, all 20 rings at ±10° and ±10 mm still have
  one after 200 s. With the original STDP, 4 of 20 do. No single change to the rule is enough at ±10; the three
  together are.
- **It mostly does no harm, rather than adding much.** Rings that don't learn at all hold one wave almost as well (18
  of 20 at ±10). Learning helps where coupling is weak, or disorder strong.
- **One wave lives in a band between silence and saturation.** Too little coupling, and the wave dies. Too much
  coupling and disorder, and it multiplies to about seven. Few rings end in between.
- **The ring can count.** The even ring keeps any number of waves from one to eight, each a stable state, with rates in
  steps of 4 Hz. It works as a memory for a number that nothing in the design mentions.
- **The state depends on history.** With the same weak background input, a silent ring stays silent (60 of 60 runs), and
  a ring with a wave keeps going.
- **Disorder turns fixed states into drifting ones.** Over 20 minutes, rings at ±5 only lose waves, one at a time. At
  ±10 they fall to one or two, or grow to about seven. At ±15 some never settle, and some fall silent for good.

**A correction:** the first version of these results had a mistake. Column 4 has a neuron type of its own, and kept its
2.4 s leak. Its near-perfect counting started waves out of noise and pushed uneven rings to saturation. Everything here
was run again with 20 ms in all neurons. (ring-jitter isn't affected: both types had slow leaks there.)

## What was made more realistic

![The network](figures/network.png)

| | ring-jitter | Here | Cortex (typical) |
| --- | --- | --- | --- |
| Membrane leak | 2.5 s: adds up inputs over seconds | 20 ms: needs them nearly together | 10-30 ms |
| Strongest synapse | 5 mV: one input fires a neuron | 4 mV: at least two needed | a fraction of the way to threshold |
| STDP windows | 3 ms before and after | 17 ms before, 34 ms after | about 15-35 ms |
| STDP step | the same at any weight | smaller near the bounds | depends on the weight |
| A neuron's inputs | each on its own | compete for a fixed total (over 10 s) | compete, and are scaled (over hours) |

The initial weight is 2.5 mV instead of 1.5 mV: with a 20 ms leak, waves at 1.5 mV die at once. Everything else is as in
ring-jitter, with the same random rings.

**Still not realistic:** there is no inhibition, and only 25 cells with 5 inputs each, so each input is far stronger than
in cortex. The 20 ms refractory period is long. Competition is much faster than in the brain.

The bottom row of the figure shows one ±10 ring (seed 1) after 120 s. The original STDP pushes most connections up (median
4.9 mV of 5), and the ring saturates. The realistic rule keeps a sparse backbone: 49 of 125 connections near the 4 mV
cap, and most of the rest below 1.6 mV.

## Coupling and disorder

![Phase diagram](figures/phase.png)

One wave started, 120 s, 6 rings per cell (the even ring: 1). `docs/data/phase.txt`.

- **Below about 2 mV per synapse** a volley can't fire the next column before the membrane forgets it.
- **Strong coupling and strong disorder** give saturation. Volleys smear out, some neurons fire twice per lap, and waves
  multiply.
- **Weak coupling and strong disorder** give silence: the inputs no longer arrive together.
- **The original STDP** widens the saturated region, down to ±3 at 3 mV and above.
- **The realistic rule** gives the widest one-wave band. At 2 mV it keeps every ring up to ±5; without learning, 4 of
  those 12 rings die.

## Which change matters?

![States](figures/states.png)

20 rings per point, 2.5 mV, 200 s, one wave started. Rings that still have one wave (left panel, `docs/data/rules.txt`):

| Jitter | No learning | Original STDP | + cap | + competition | + weight-dependent | All three |
| --- | --- | --- | --- | --- | --- | --- |
| ±5 | 20 | 13 | 19 | 20 | 20 | 20 |
| ±7 | 20 | 9 | 17 | 19 | 20 | 20 |
| ±10 | 18 | 4 | 7 | 13 | 17 | 20 |
| ±12 | 18 | 3 | 6 | 11 | 14 | 18 |
| ±15 | 13 | 1 | 4 | 6 | 6 | 14 |
| ±20 | 1 | 1 | 2 | 1 | 1 | 4 |

Weight-dependent STDP with realistic windows helps most by itself, then competition, then the cap. ("Weight-dependent"
changes the bounds and the windows at once; they weren't tested apart.) The gap between all three and no learning is
small, and at ±10 it could be chance.

## The ring can count

K volleys spread over one lap, 200 s (middle panel, `docs/data/count.txt`):

- **The even ring keeps every number from one to eight**, with or without learning.
- **At ±5, most rings keep up to seven:** all 10 keep one or two, 7 of 10 keep four to six, and 5 keep seven.
- **At ±10 only one wave is safe** (10 of 10). Two last in half the rings. Larger numbers mostly shrink.
- **With the original STDP** there is no counting. Most uneven rings go to 9-10 waves, whatever they start with, and
  the even ring usually falls silent.

Different numbers of waves can coexist as states because a volley only blocks the ring behind it for one refractory
period (20 ms), and a lap is about 250 ms.

## Noise and history

Independent 1 mV events to every neuron, 300 s, 10 runs per case (`docs/data/noise.txt`). Realistic rule:

| Events per s and neuron | Start | Even | ±5 | ±10 |
| --- | --- | --- | --- | --- |
| 10 or 20 | silent | silent (20 of 20) | silent (20 of 20) | silent (20 of 20) |
| 10 | one wave | one wave (10) | one wave (10) | one wave (10) |
| 20 | one wave | one wave (9), two (1) | one wave (10) | one wave (4), more (6) |

- **The same input, two outcomes.** What the ring does depends on what it was doing before.
- **Noise has a threshold of its own.** In a few trial runs at 50 events per second, waves started by themselves and
  piled up, even in the even ring.
- **The original STDP makes the even ring fragile.** One wave with weak noise died in all 20 runs. The rule had pruned
  each neuron to one input, and that input, at 5 mV or just below, probably can't always reach the 5 mV threshold.

## Twenty minutes

8 rings per case, 1200 s, realistic rule (right panel, `docs/data/long.txt`). Without noise:

| Ring | From one wave | From four waves |
| --- | --- | --- |
| even | keeps one | keeps four |
| ±5 | keeps one (8 of 8) | 4 keep four; 4 lose waves, never gaining any |
| ±10 | keeps one (8 of 8) | 7 end at one or two; 1 grows to about seven |
| ±15 | 2 stay at one; 3 fall silent; the others burst or wander | 2 fall silent; 2 wander |

- **Mostly, waves are lost one at a time:** a ladder downwards, with long stays on each step.
- **About seven waves is a second resting place**, disorderly and long-lived. Weak noise (10 events per second) sends
  more rings there: at ±10, 5 of 8 started with four waves, against 1 of 8 without noise.
- **At ±15 some rings wander** between one and seven waves for the whole 20 minutes. Others behave the same for minutes
  and then go silent. Silence is a trap: nothing inside the ring can restart it.

**Chance decides single runs.** Transmitter release is random, so an uneven ring can end differently with another
simulation seed. The networks in this project were chosen because they behave alike over 8-10 seeds.

| Network | From one wave (300 s) | From four waves (300 s) |
| --- | --- | --- |
| `network-even`, `network-5-s1` | keeps one | keeps four |
| `network-10-s4` | keeps one (8 of 8) | falls to one or two (5 of 8), or grows to seven (3) |
| `network-10-s6` | often bursts to 5-6, then back to one (8 of 8) | back to one (7 of 8) or two (1) |
| `network-15-s8` | wanders (6 of 8) or falls silent (2) | wanders (8 of 8) |

## Reproducing

```
python3 code/realistic.py --networks                  # the networks in this folder
python3 code/realistic.py --network OUT.boo 3 12      # any other: seed 3, ±12° and ±12 mm
python3 code/realistic.py PART > docs/data/PART.txt   # phase, rules, count, noise, long (1-3 min each on 4 cores)
python3 code/plots.py                                 # docs/figures
```

All need the engine (`target/release/spikes`), the ring-jitter project beside this one, and Python with pyarrow, numpy
and matplotlib.

`--poisson` on the command line takes the total rate over all neurons it matches; `hz` in an input file is per neuron.

## Next steps

1. **Inhibition:** done in [ring-inhibition](../../ring-inhibition). It limits the even ring to three or four waves and
   makes waves keep fixed distances. It mostly removes saturation, but irregular rings fall silent more often.
2. **Size:** more cells and more, weaker inputs per neuron. Do the borders between states get sharper, as they would at
   a phase transition? Is wandering a small-ring effect?
3. **Writing the number:** add or remove one wave with a brief input, to use the ring as a counter.
4. **Why ±10 rings lose waves:** record which volleys die, and what the weights do just before.
