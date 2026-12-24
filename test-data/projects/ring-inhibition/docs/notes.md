# A ring with inhibition: how do waves share a ring?

## Summary

In [ring-realistic](../../ring-realistic), a ring could hold any number of waves up to eight, and uneven rings could fill
up with about seven. That project had no inhibition, its largest missing piece. Here each column gets one inhibitory
interneuron. Two wirings are compared: **local** interneurons listen to their own column, **lateral** ones to the whole
ring. Both inhibit only their own column.

- **Inhibition makes waves interact.** Without it, two waves keep roughly the distance they start with. Local inhibition
  pushes them apart, towards opposite sides of the ring. Lateral inhibition locks them a third of a lap apart (about
  84 ms), wherever they start.
- **It limits how many waves fit.** The even ring holds eight waves without inhibition, four with local and three with
  lateral inhibition. Started with more, it drops the extra ones.
- **It mostly prevents saturation, at a price.** At the usual coupling (2.5 mV), no ring that starts with one
  wave saturates any more under the realistic rule. But inhibition also weakens the wave itself, so more irregular rings fall silent. The balance matters:
  stronger inhibition needs stronger excitation.
- **It steadies uneven rings.** At ±15, 2 of 8 rings without inhibition were still wandering after 20 minutes. With
  local inhibition 1 of 8 was, and with lateral inhibition none.
- **It doesn't replace a good learning rule.** With the original STDP, lateral inhibition helps a lot at ±10 but doesn't
  match the realistic rule.

## The interneurons

| | Here | Cortex (typical) |
| --- | --- | --- |
| Number | 5 for 25 excitatory cells | about 1 for 4 |
| Membrane leak | 10 ms (excitatory cells: 20 ms) | shorter than in excitatory cells |
| Refractory period | 2 ms | 1-2 ms |
| Inhibitory current | fades in 8 ms (GABA-A) | 5-10 ms |
| Reversal potential | 3.3 mV below rest, with threshold 5 mV above | about 5-10 mV below, with threshold about 15 above |
| Reach of their axons | their own column | local |
| Input, "lateral" | from all columns, over the same slow axons as the waves | long-range axons do reach local interneurons |

Strength is given per interneuron spike, as the charge delivered at rest: 1 mV unless stated, against 2.5 mV for an
excitatory synapse. Every signal travels at 1 m/s, so distance sets the delays: 1-21 ms within a column, about 50 to 80
ms between columns. Learning is as in ring-realistic; the synapses to and from interneurons are fixed.

## Waves interact

![Spacing](figures/spacing.png)

Two waves on the even ring, started 25-125 ms apart, 8 runs each, 60 s (`docs/data/spacing.txt`). A lap takes about 247
ms, so 125 ms is the largest possible gap.

| Gap at the end (realistic rule), started at | 35 ms | 65 ms | 95 ms | 125 ms |
| --- | --- | --- | --- | --- |
| No inhibition | 27-45 | 48-67 | 84-96 | 112-121 |
| Local, 1 mV | 101-110 | 100-110 | 104-118 | 118-122 |
| Lateral, 0.5 mV | 46-86 | 81-86 | 82-87 | 82-90 |
| Lateral, 1 mV | 81-84 | 81-85 | 82-87 | 81-87 |

- **Learning isn't the cause.** The waves space themselves with learning off too; with local inhibition even faster.
- **Started very close (25 ms)**, one of the two waves sometimes dies.
- **The lock explains a number.** With gaps of a third of a lap, exactly three waves fit, and three is where the lateral
  ring ends up.
- **It is robust.** The lock stays at 80-90 ms with inhibitory currents of 4 or 16 ms, and with stronger drive to the
  interneurons. With weaker drive (1.75 mV) and weak inhibition it is slower or slightly closer
  (`docs/data/robust.txt`).

**Why a third? An open question.** The obvious guess was that the second wave travels in the time window that the first
one's inhibition leaves free. Then later inhibition should shift the gap by the same amount. It doesn't
(`docs/data/delay.txt`): with up to 20 ms of extra delay the gap stays at 81-88 ms. At 30 ms it is either about 85 or
about 121 ms, depending on the start, and at 40 ms always about 120 ms. So the ring chooses between fixed fractions of
a lap, a third or a half, and the delay decides which.

## How many waves fit

![States](figures/states.png)

Started with 1-8 waves, 200 s, 10 runs or rings each (`docs/data/count.txt`):

| Most waves kept | Even ring | ±5 | ±10 |
| --- | --- | --- | --- |
| No inhibition | 8 | up to 8, often fewer | mostly 1-4, up to 7 |
| Local, 1 mV | 4 | 4 (once 5) | 3 (once 4) |
| Lateral, 0.5 mV | 3 (twice 4) | 3 | mostly 1-2, up to 3 |
| Lateral, 1 mV | 3 | mostly 1-2, up to 3 | half fall silent, the rest mostly 1 |

- **Up to its limit the even ring still counts:** it keeps one, two or three waves exactly as given.
- **Lateral inhibition is a dial for competition** (left panel): the stronger it is, the fewer waves survive, down to one,
  then none. Local inhibition levels off at two to three waves, because it only acts on waves that pass the same column
  shortly after each other.

## Coupling, disorder and balance

![Phase diagram](figures/phase.png)

One wave started, 120 s, 6 rings per cell, 252 runs per panel (`docs/data/phase.txt`):

| | Silent | One wave | 2-4 waves | 5 or more |
| --- | --- | --- | --- | --- |
| No inhibition | 69 | 148 | 3 | 32 |
| Local, 1 mV | 74 | 151 | 7 | 20 |
| Lateral, 0.5 mV | 98 | 131 | 17 | 6 |
| Lateral, 1 mV | 126 | 112 | 14 | 0 |

- **The saturated region shrinks, and with lateral inhibition of 1 mV it is gone.** Strongly coupled, irregular rings then
  hold a few waves instead.
- **The silent region grows.** The one-wave region moves towards stronger coupling. With 1 mV of lateral inhibition,
  even rings need 2.25 mV per synapse; without inhibition 2 mV is enough.
- **So neither is simply better.** What a ring does depends on the balance of excitation and inhibition.

## Does inhibition rescue the original STDP?

One wave started, 200 s; how many of 20 rings still have exactly one (`docs/data/rules.txt`):

| Rule | Jitter | No inhibition | Local, 1 mV | Lateral, 0.5 mV | Lateral, 1 mV |
| --- | --- | --- | --- | --- | --- |
| Original STDP | ±5 | 16 | 17 | 20 | 19 |
| | ±10 | 5 | 5 | 7 | 11 |
| | ±15 | 1 | 1 | 4 | 3 |
| Realistic | ±5 | 20 | 20 | 20 | 19 |
| | ±10 | 19 | 19 | 18 | 8 |
| | ±15 | 13 | 12 | 6 | 1 |

Partly. Lateral inhibition stops the original rule from filling the ring at ±5, and halfway at ±10. The original rule
drives synapses to 5 mV, which can stand strong inhibition. The realistic rule keeps them weaker, so strong inhibition
silences those rings.

## Noise

Independent 1 mV events to the excitatory cells, starting from silence, 120 s, 5 rings (`docs/data/noise.txt`):

- **Below about 40 events per second and neuron nothing starts**, with or without inhibition. In this ring, inhibition
  can't prevent a start, because the interneurons are silent until the ring fires.
- **It limits what follows.** At 50 per second, ±10 rings reach 7-8 waves without inhibition, and 1-2 with 1 mV of
  lateral inhibition. The number of waves then follows the noise: 2-3 at 75, about 3 at 100.
- **Enough noise wins.** At 150 per second, ±10 rings are nearly full in every case.

## Twenty minutes

Started with four waves, 8 rings each (`docs/data/long.txt`):

- **±5:** with 0.5 mV of lateral inhibition, all rings settle at two or three waves. With 1 mV, 3 of 8 fall silent.
- **±10:** the one ring that grew to seven without inhibition keeps three with local, and two with lateral inhibition.
  One of 8 rings falls silent in either case; without inhibition none does.
- **±15:** without inhibition, two rings wander for the whole time and one stays near six waves. With local inhibition only
  one still wanders, between two and three waves. More rings fall silent: 1 of 8 without inhibition, 3 with local and
  7 with lateral inhibition.

Inhibition replaces wandering with settling, and for very irregular rings that often means settling into silence.

## The networks

8 simulation seeds each, 300 s:

| Network | One wave | Two close waves | Seven waves | Noise (50 per s) |
| --- | --- | --- | --- | --- |
| `network-even-none` | 1 | 2, still close | 7 | 4-5 |
| `network-even-local` | 1 | 2, pushed apart | 3-4 | 3-4 |
| `network-even-lateral` | 1 | 2, a third of a lap apart | 3 | 3 |
| `network-10-s3-lateral` (0.5 mV) | 1 | 2 (1 of 8: 1) | 1-2 | 2-3 |
| `network-15-s8-local` | wanders, 3 of 8 fall silent | wanders, 2 fall silent | wanders, 3 fall silent | about 7 |

## Limits

- **Small and strongly wired:** 25 excitatory cells and one interneuron per column. A column's inhibition is all or
  nothing.
- **One kind of inhibition.** Cortex also has slow inhibition (GABA-B, over 100 ms), interneurons that inhibit each other,
  and inhibitory synapses that learn.
- **The ring is large.** At 1 m/s, a lap of 250 ms needs 250 mm of axon. The delays matter more here than the distances.
- **Lateral drive is the same from every column.** In cortex it weakens with distance.

## Reproducing

```
python3 code/inhibition.py --networks                         # the networks in this folder
python3 code/inhibition.py --network OUT.boo 3 12 lateral 0.5 # any other: seed 3, ±12, wiring, strength in mV
python3 code/inhibition.py PART > docs/data/PART.txt          # strength, count, spacing, rules, phase, noise, long, ...
python3 code/plots.py                                         # docs/figures
```

Each part takes 1-4 minutes on 4 cores. All need the engine (`target/release/spikes`), the ring-jitter and ring-realistic
projects beside this one, and Python with pyarrow, numpy and matplotlib. In `strength`, `count`, `rules`, `phase`, `noise`
and `long`, ring n runs with simulation seed n.

## Next steps

1. **Why a third of a lap?** Measure how one wave speeds up or slows down the other at each gap, and find where the two
   effects balance. Then change the number of columns: is it still a third?
2. **Inhibitory plasticity:** let inhibitory synapses learn to balance excitation, as in engram-ei. Could a ring find its
   own balance, and avoid both silence and saturation?
3. **Size:** more cells with weaker synapses. Do the borders get sharper, and does silence at ±15 go away?
4. **Writing the number:** add or remove one wave with a brief input.
