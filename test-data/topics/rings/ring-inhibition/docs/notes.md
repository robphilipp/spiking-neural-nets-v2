# A ring with inhibition: how do waves share a ring?

## Summary

In [ring-realistic](../../ring-realistic), a ring could hold any number of waves up to eight, and uneven rings could fill
up with about seven. That project had no inhibition, its largest missing piece. Here each column gets one inhibitory
interneuron. Two wirings are compared: **local** interneurons listen to their own column, **lateral** ones to the whole
ring. Both inhibit only their own column.

- **Inhibition makes waves interact.** Without it, two waves keep roughly the distance they start with. Local inhibition
  pushes them apart, towards opposite sides of the ring. Lateral inhibition locks them a third of a lap apart (about
  84 ms), wherever they start.
- **The spacing can be predicted from one wave.** The inhibition that a single wave leaves behind forms three bumps around
  the lap, and a second wave settles at a fixed place in that pattern. The same model predicts most of the spacings in
  rings with other numbers of columns.
- **So can the number of waves that fit.** A model that knows only one wave's inhibition, and has nothing fitted, gives the
  right capacity in 17 of 22 cases, including all 9 that were predicted before they were run.
- **It limits how many waves fit.** The even ring holds eight waves without inhibition, four with local and three with
  lateral inhibition. Started with more, it drops the extra ones.
- **It mostly prevents saturation, at a price.** At the usual coupling (2.5 mV), no ring that starts with one
  wave saturates any more under the realistic rule. But inhibition also weakens the wave itself, so more irregular rings fall silent. The balance matters:
  stronger inhibition needs stronger excitation.
- **It steadies uneven rings.** At ±15, 2 of 8 rings without inhibition were still wandering after 20 minutes. With
  local inhibition 1 of 8 was, and with lateral inhibition none.
- **It doesn't replace a good learning rule.** With the original STDP, lateral inhibition helps a lot at ±10 but doesn't
  match the realistic rule.

The models that explain the spacing and the number of waves are described in full, with equations and limits, in
[model.md](model.md).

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

The next section explains why it is a third.

## Why a third of a lap?

![The model](figures/third.png)

**In short:** inhibition from the different columns adds up to a pattern with three bumps around the lap. The second wave
settles where that pattern slows both waves equally.

**The pattern.** When one wave goes round, every column drives every interneuron, after a delay set by distance. Seen
from the wave, this inhibition always arrives at the same places behind it (top left). Contributions that arrive
together reinforce each other, and elsewhere there are dips. With five columns three bumps form, and the component with
three cycles per lap is about three times stronger than any other.

**The push.** A wave that arrives where cells are held down is slowed. The second wave, a time d behind, is slowed by
trail(d). The first is itself lap - d behind the second, and is slowed by trail(lap - d). So per lap the gap changes by

    push(d) = a * (trail(d) - trail(lap - d))

It is stable where push falls through zero. The trail is computed from the spikes of a run with only one wave. The
factor a sets the speed and is the only thing fitted; the stable gaps don't depend on it.

**Why delay doesn't move the lock.** For a component with k cycles per lap, delayed by x, the difference is proportional
to sin(k d) sin(k x), with d and x as angles. Its zeros in d don't depend on x; x only sets the sign. So delay can't
slide the lock. It can only turn a stable gap into an unstable one, and then the waves settle elsewhere.

**Tests against runs with two waves** (learning off, 1 mV; the stable gaps for 0-120 ms of delay and for 3-9 columns
were computed before the runs, except that the lock at a third and its jump by 40 ms were already known):

| Columns | Lap (ms) | Model: stable gaps (ms) | Runs: gap after 90 s (ms) |
| --- | --- | --- | --- |
| 3 | 150 | 75 (half a lap) | 71-74 |
| 4 | 200 | 64 | 57-65 |
| 5 | 250 | 88 | 81-92 |
| 6 | 301 | 72, 150 | 65-70, 149-150 |
| 7 | 351 | 63, 96, 176 | 55-61, 109-152, 167-172 |
| 8 | 402 | 82, 157 | 70-83, 154-163 |
| 9 | 452 | 72, 142, 182, 226 | 66-71, 140-143, 175-187, 219-222 |

- **A third belongs to five columns.** Other rings lock at other gaps. Rings of 6 or more have several locks, and the
  starting gap decides which one is reached.
- **Delay** (bottom left): the lock stays at 84-88 ms, jumps to half a lap, and at 100-110 ms jumps back to about 77 ms.
  Waves that start close together at 60-80 ms of delay end about 35 ms apart, where the model says the gap shrinks
  until they can't get closer.

**Where the model falls short:**

- With 7 columns it predicts a lock at 96 ms, but the runs spread over 109-152 ms. Only 15 of 30 runs end within 8 ms of a
  predicted gap; for all other sizes 141 of 142 do.
- It puts the jump at 26-30 ms of delay; in the runs it comes between 30 and 40. At 120 ms it predicts no lock, but most
  runs end near 76 ms.
- It gets the direction of the push right, but not its size: the gap changes about twice as fast as predicted below 50 ms,
  and slower around 60 ms (top right). It treats inhibition as a small, linear push, and ignores the reversal
  potential and the spread of a volley.

**Is this interference? Standing waves?** In part.

- **Interference, yes,** but of the inhibition, not of the waves. Inhibition from different columns adds up, stronger where
  it coincides. That is why cycles per lap (Fourier components) are the right language.
- **Standing waves, no.** They need waves running in opposite directions that pass through each other and add up. Here all
  waves run the same way, and spikes are all-or-none: two volleys don't add, and the second is blocked if it follows too
  closely.
- **A closer analogy** is boats that settle in each other's wake, or cars that settle at fixed distances: the pattern stands
  still only for someone who travels along.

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

## Can one wave predict how many fit?

![How many waves fit](figures/how_many.png)

**Yes, for the ring's capacity:** the largest number of waves it keeps as given. All runs here have learning off, waves
start evenly spaced, and what is left after 100 s is counted (5 seeds).

**First attempt, which failed.** A wave should die when the trails of all waves together hold cells down by more than some
limit. One wave alone survives 0.95 mV of its own trail and dies at 1.09 mV (`docs/data/third-limit.txt`). With that
limit the model allowed far too few waves: mostly 1-2 for five columns where the runs keep 3, and 1 for six columns
where they keep 4 (`docs/data/third-predict.txt`). No single limit can work, because it matters *when* inhibition
arrives: together with a volley it does more harm than the same amount fading from earlier.

**The model that works** (`code/how_many.py`) has no limit. Every wave carries the interneuron spikes that a single wave
causes. With several waves those spikes are simply put together. Whether a volley gets through follows from the cells'
own settings: threshold, leak, refractory period and noise. Nothing is fitted.

| | Capacity right | Largest error |
| --- | --- | --- |
| 13 cases already run (strength 0.125-2 mV, 3-9 columns) | 8 | 2 waves |
| 9 new cases, predicted first (delays, other strengths, 6 and 8 columns) | 9 | - |

- **It also gets one wave right:** at which strength it dies, for each of four delays (`docs/data/how-many-single.txt`),
  though it is slightly too fragile.
- **It gets odd details right.** Delaying inhibition by 40-80 ms lowers the capacity from three waves to two, and at 100 ms
  it is three again. Eight columns keep five waves if started with exactly five, but not four.
- **It kills too many waves in crowded rings.** Started with more waves than columns, the runs fall back to about the
  capacity, but the model loses 1.1-1.3 waves more on average. Most of that comes from dying waves, which in the model
  go on inhibiting in full for a lap. Letting them fade (dashed; added after seeing the runs) roughly halves the error.
- **The remaining error** may come from the interneurons, which don't quite add up: spikes per wave fall from 6.3 with one
  wave to 5.4 with eight (`docs/data/how-many-spikes.txt`).

So the number of waves is a property of the group that can be computed from a single member and the rules of the cells.
The waves need nothing new when they are together; they only have to share the ring.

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
python3 code/third.py PART > docs/data/third-PART.txt         # why a third: drift, delays, sizes
python3 code/how_many.py PART > docs/data/how-many-PART.txt   # how many waves fit (needs numba)
python3 code/plots.py                                         # docs/figures
```

Each part takes 1-4 minutes on 4 cores. All need the engine (`target/release/spikes`), the ring-jitter and ring-realistic
projects beside this one, and Python with pyarrow, numpy and matplotlib. In `strength`, `count`, `rules`, `phase`, `noise`
and `long`, ring n runs with simulation seed n.

## Next steps

1. **Irregular rings:** does the model still work when columns aren't alike, and can it tell which rings fall silent?
2. **Inhibitory plasticity:** done in [ring-balance](../../ring-balance/docs/notes.md). With noise the ring finds its own number
   of waves, and irregular rings no longer fire without pause. Weakly coupled rings still fall silent.
3. **Size:** more cells with weaker synapses. Do the borders get sharper, and does silence at ±15 go away?
4. **Writing the number:** add or remove one wave with a brief input.
