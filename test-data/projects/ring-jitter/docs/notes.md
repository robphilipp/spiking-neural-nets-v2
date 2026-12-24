# Ring jitter: how regular does the ring have to be?

## Summary

The [evenly spaced ring](../../ring-even-spaced) has 25 neurons in five columns of five. They sit on a cylinder of
radius 40 mm, 72° apart, at heights 0-40 mm. Each column connects to every neuron of the next, with delays set by
distance (1 mm/ms), and the synapses learn by STDP. Five pulses into hidden-103 start one wave that goes around for
good: each column fires as one volley, about once every 250 ms.

This project moves every neuron's angle by up to ±A° and its radius by up to ±A mm, at random, and asks what
happens to that wave. In short:

- **Up to about ±2: nothing changes.** The single wave runs on; spike times move by a few ms.
- **At ±5: still one wave, but looser.**
  - The volleys are wider: 6-8 ms instead of 1-1.5 ms after a minute.
  - The lap is a few ms longer and noisier.
  - Each random ring settles at its own lap time.
  - Angle changes alone (no radius change) make almost no difference.
- **From about ±3: some rings break into many waves.** A neuron fires twice per lap, the extra spike becomes a
  second wave, and the waves multiply until each neuron fires about 35-40 Hz (its maximum is 50 Hz). Whether a ring
  breaks depends on its random layout and on how long it runs:

  | Run length | Half the rings broken at | All broken by |
  | --- | --- | --- |
  | 60 s | about ±9 | ±13 |
  | 300 s | about ±6 | ±9 |
  | 1200 s | about ±5.5 | not measured above ±6 |

  The halfway point moves down less and less with time; it may level off near ±5. No ring at ±1 or ±2 broke in
  1200 s.
- **Breaking is permanent in a jittered ring. In the even ring, extra waves die out.**
  - Of the 107 jittered rings that broke in 1200 s, none were back to one wave at the end. One went back for about
    100 s and broke again.
  - The even ring (20 simulation seeds) had 3 clear episodes of extra waves, lasting 5-99 s, plus 2 one-second
    blips. Every one merged back into one wave.
- **The cause is the learning rule: tested by turning it off.**
  - Without learning, half the rings end with many waves only at about ±13 (300 s), against about ±6 with it.
  - Below ±11, those are only rings where the starting pulses launched two waves. They stay at two.
  - Started with exactly one wave, none of 160 jittered rings (±2 to ±10) breaks on its initial weights. On the weights learned
    in 60 s, held fixed, 88 of the same 160 do.
  - Very uneven rings (from about ±11) can break without learning, but reach only about 15 Hz, not 38.
- **How learning does it.** In the even ring, STDP turns each neuron's five inputs into one strong input
  (at the 5 mV maximum, enough to fire it alone) and prunes the others. The ring becomes five one-to-one chains,
  still one spike per lap. In a ring that breaks, some neurons end up with two strong inputs that arrive at
  different times, so either one fires the neuron and it fires twice a lap.
- **What a broken ring settles into is always the same, and it has no fixed pattern.** Every neuron fires about
  every 26 ms (the 20 ms refractory period plus about 6 ms), whatever the ring. Nothing repeats exactly, and
  neurons slip against each other. Each spike is set off by one of 2-3 inputs rather than one fixed predecessor,
  and a few "hub" neurons drive 3-4 neurons each.
- **Also seen:** in 5 of 20 even-ring runs the wave never started. Transmitter release is random (`release=()`), so
  the five starting pulses sometimes don't get a wave going.

## The networks

`code/make_networks.py` writes the networks from `../ring-even-spaced/network.boo`:

- Each neuron's height z stays the same.
- Its angle moves by a uniform random amount in [-A°, +A°].
- Its radius moves by a uniform random amount in [-A mm, +A mm] (left out for the angle-only ring).
- Everything else (types, weights, learning, connections) is unchanged.

With one seed, a bigger A scales the same random offsets: seed s at ±10 is seed s at ±5, doubled. So each seed is one
"direction" of disorder, and the sweep finds the size at which that direction breaks.

| File | Change | First 60 s | Longer runs |
| --- | --- | --- | --- |
| `network-angle5-s1.boo` | angles ±5° | like the even ring | one wave to 1200 s |
| `network-5-s1.boo`, `-s3` | angles ±5°, radii ±5 mm | one wave, looser volleys | one wave to 1200 s |
| `network-5-s2.boo` | angles ±5°, radii ±5 mm | one wave, looser volleys | breaks from about 84 s |
| `network-10-s1.boo` | angles ±10°, radii ±10 mm | breaks from about 22 s | many waves |
| `network-10-s2.boo` | angles ±10°, radii ±10 mm | one wave | breaks from about 75 s |
| `network-10-s3.boo` | angles ±10°, radii ±10 mm | one wave | breaks from about 106 s |

Every run uses `periodic-hidden-103.inputs.toml`: five 5 mV pulses into hidden-103, 100 ms apart. It is the same
input as ring-even-spaced. Unless stated, the simulation seed is 1.

The size of the change, for scale:
- Neighbouring columns are about 47 mm apart, a 47 ms delay.
- ±5° on each end changes a link by up to about ±6 mm (±6 ms).
- ±5 mm of radius on each end adds up to about ±10 mm.
- A neuron needs about 4 of its 5 inputs (1.5 mV each, against a 5 mV threshold) at the start. It integrates
  slowly (2.5 s time constant), so it fires at roughly its 4th input, not its average one.

## Results

### Angles ±5°: the same wave, spike times moved

![Angles ±5°, 5 s](figures/angle-5s.png)

Three random rings, 5 s each:
- The same 446 spikes as the even ring; no neuron gains or loses one.
- Each spike moves by up to 6-8 ms, and the order of cells within a volley is reshuffled.
- The lap time (about 263 ms falling to 250 ms) is within a few ms of the even ring.

### Angles ±5° and radii ±5 mm: slower, looser

![Angles and radii ±5, 5 s](figures/angle-radius-5s.png)

- **Slower:** laps of about 260-275 ms instead of 250-263 ms. Wider spread in the delays makes each neuron's 4th
  input arrive later.
- **Irregular:** the lap swings by 10-15 ms from lap to lap. The three random rings swing almost together, so the
  swings come from the network's own dynamics (input and learning), not from each ring's geometry.
- **Fewer spikes, same behaviour:** 436 spikes instead of 446. The wave is slower, so its last lap doesn't reach
  columns 4 and 5 before 5 s.

### 60 seconds at ±5

![60 s](figures/60s.png)

| Ring | Lap, 5-10 s | Lap, 55-60 s | Lap-to-lap variation, 55-60 s |
| --- | --- | --- | --- |
| even | 249.9 ms | 243.6 ms | 0.8 ms |
| angles ±5° only | 249.9 ms | 243.5 ms | 0.4 ms |
| ±5 / ±5, seed 1 | 256.2 ms | 241.0 ms | 2.2 ms |
| ±5 / ±5, seed 2 | 257.9 ms | 250.3 ms | 2.8 ms |
| ±5 / ±5, seed 3 | 255.9 ms | 246.4 ms | 1.8 ms |

All laps shorten while the synapses learn, then level off. The difference is in synchrony, measured as the spread
of a column's volley (first to last of its 5 cells):

| Ring | Volley spread after 60 s |
| --- | --- |
| even | about 1-1.5 ms |
| angles only | about 4.5 ms |
| angles and radii | about 6-8 ms, hardly narrowing after the first seconds |

Learning can only partly make up for mismatched delays: it can change weights, not distances. No neuron drops out
(233-246 spikes each).

### ±10: one ring in three breaks within 60 s

![±10, 60 s](figures/size10-60s.png)

- **Seeds 2 and 3** keep one wave for these 60 s: laps of about 245-253 ms, varying by 4-6 ms. In longer runs they
  break too, from about 75 s and 106 s.
- **Seed 1** behaves the same for 20 s. Then its rate climbs in steps: about 8 Hz at 22 s, 17 Hz at 30 s, 30 Hz at
  47 s and 36 Hz at 60 s. That's roughly 2, then 4, then 8 or more waves. By 60 s there are no volleys left, just
  near-continuous firing.

Weights recorded over the run (they start at 1.5 mV; the limit is 5 mV, enough to fire a neuron alone):

| Ring at 60 s | Inputs at the 5 mV limit, per neuron | Inputs of 2.5 mV or more, per neuron |
| --- | --- | --- |
| even | exactly 1 for all 25 | 1-2 |
| ±10, seed 2 (one wave) | 0-1 | 1-3 |
| ±10, seed 1 (broken) | 2 for 3 neurons, 1 for 19 | 2-5 |

A neuron with two strong inputs that arrive at different times fires on each, so twice a lap. The extra spike
starts a second wave. More waves mean more spikes and more learning, which strengthens more synapses: this feedback
is why the rate climbs in steps.

### Where the transition is

![Threshold](figures/threshold.png)

`code/sweep.py` builds 20 rings per size A and runs each with simulation seed 1. A ring "ends with many waves" if
its rate over the last 10 s is above 6 Hz per neuron (one wave is about 4 Hz). Rings ending with many waves, out of
20:

| A | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13+ |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 60 s | 0 | 0 | 0 | 1 | 0 | 0 | 2 | 3 | 8 | 12 | 14 | 16 | 19 | 20 |
| 300 s | 0 | 0 | 0 | 1 | 4 | 7 | 10 | 15 | 19 | 20 | 20 | 20 | 20 | 20 |
| 1200 s | 0 | 0 | 0 | 2 | 5 | 9 | 14 | | | | | | | |

The 60 s sweep goes to A = 20; the 300 s and 1200 s sweeps stop at 14 and 6, where every ring had broken or the
runs got long.

- **Each ring has its own breaking size.** Above it, the ring breaks at almost every larger size. After 300 s that
  size runs from 3 to 8 across the 20 rings.
- **Two routes:**
  - **Gradually (most rings):** learning builds a second strong input. The more uneven the ring, the sooner:
    hundreds of seconds near ±4, about 10 s near ±16.
  - **At once (from about ±6):** in about a quarter of the rings, the five input pulses launch two waves straight
    away (breaking "at 1 s" in the plot).
- **No sharp threshold.** The fraction broken rises over about ±3 to ±9, and the whole curve slides down as runs
  get longer.

The raw results are in `docs/data/sweep-60s.txt`, `sweep-300s.txt` and `sweep-1200s.txt`.

### Without learning

![Without learning](figures/no-learning.png)

The same rings, input and simulation seed, for 300 s with STDP off (`code/sweep.py --no-learning`). Every weight stays
at 1.5 mV, so a neuron always needs about 4 of its 5 inputs. Rings ending with many waves, out of 20:

| A | 0-5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 16 | 18 | 20-30 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| with learning | 0-7 | 10 | 15 | 19 | 20 | 20 | 20 | 20 | 20 | 20 | | | |
| without | 0 | 1 | 1 | 5 | 5 | 4 | 7 | 9 | 10 | 13 | 17 | 19 | 20 |

- **The halfway point moves from about ±6 to about ±13.**
- **Up to ±10, only the start goes wrong.** Every ring that ends with many waves had two within the first second,
  launched by the five input pulses. It stays at exactly two (7-8 Hz) for the whole 300 s. With learning, two waves
  multiply.
- **From about ±11, geometry alone can do it.** Some rings break later in the run, more and sooner as A grows. With
  the delays this uneven, 4 of 5 inputs can apparently line up more than once per lap (not checked directly).
- **They don't go as far.** Their rates end between 7 and 18 Hz (about 15 Hz from ±20), against about 38 Hz for
  most rings with learning.
- **Other simulation seeds:** the launch depends on the random release, the rest hardly does.

  | A, without learning | 0-6 | 8 | 10 | 12 | 14 | 16 |
  | --- | --- | --- | --- | --- | --- | --- |
  | simulation seed 1 | 0-1 | 5 | 4 | 9 | 13 | 17 |
  | simulation seed 2 | 0 | 0 | 0 | 5 | 11 | 16 |
  | simulation seed 3 | 0 | 0 | 1 | 3 | 11 | 13 |

  With seed 3, the wave never started, or died, in 41 of the 200 runs.

**Are the learned weights enough?** `code/trained.py` trains each ring for 60 s, then restarts it from rest with its
weights fixed. The start is one pulse to all of column 1, which launches exactly one wave. (The usual five pulses
launch two waves in a trained ring, even the even one: its synapses are now strong.) Rings with many waves after
300 s, out of 20:

| A | 0 | 2 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 12 | 14 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| initial weights, fixed | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 4 | 11 |
| weights after 60 s of learning, fixed | 0 | 0 | 4 | 4 | 9 | 15 | 17 | 20 | 19 | 20 | 20 |
| at the end of those 60 s | 0 | 0 | 0 | 0 | 2 | 3 | 8 | 12 | 14 | 19 | 20 |
| learning for 300 s | 0 | 0 | 4 | 7 | 10 | 15 | 19 | 20 | 20 | 20 | 20 |

- **Yes.** The weights alone turn one wave into many. All 78 rings that had broken by 60 s break again from a single
  wave, to about the same rate (33 Hz, against 30 Hz at 60 s).
- **The weights are ready before the ring breaks.** 57 rings still had one wave at 60 s but broke by 300 s with
  learning. With their 60 s weights fixed, 43 of them break anyway. So for most, learning has already set up the
  second strong input, and the extra wave just needs a chance event to start it.
- **Continued learning takes it further.** Those 43 average 14 Hz on fixed weights, against 35-39 Hz for most rings
  that keep learning.
- **The even ring stays at one wave** on its trained weights.

Raw results: `docs/data/sweep-300s-no-learning.txt` (`-sim2`, `-sim3` for the other seeds) and `trained.txt`.

### Do extra waves last? Even ring against jittered rings

In the first 1200 s sweep, the even ring (A = 0) had an episode of extra firing at 957 s, then went back to one
wave. All 20 even-ring runs in that sweep were the same network with the same simulation seed, so it was really one
run. To see whether this is common, `code/episodes.py` reran the even ring with 20 simulation seeds, and every
jittered ring of sizes 1-12, for 1200 s each. It kept the rate for every second.

An episode is a stretch above 6 Hz per neuron. Full results are in `docs/data/episodes.txt`.

**Even ring, 20 simulation seeds:**

| Outcome | Runs |
| --- | --- |
| No episode, one wave throughout | 10 |
| Two waves from the start for 99 s (8.2 Hz), then one wave (seed 10) | 1 |
| Extra firing for 17 s from 957 s (peak 7.6 Hz; two full waves would be 8.2), then one wave (seed 1) | 1 |
| Extra firing for 5 s from 528 s (peak 6.6 Hz), then one wave (seed 17) | 1 |
| A one-second blip above 6 Hz (seeds 8 and 12) | 2 |
| The wave never started (seeds 4, 9, 11, 13, 20) | 5 |

So in the even ring, extra waves happen now and then (3 clear episodes in 15 runs that started), and **every one
merged back into one wave**. All 15 ended at 4.1 Hz.

**Jittered rings, sizes 1-12 (200 rings):**
- 107 had an episode.
- All 107 still had many waves at 1200 s.
- One ring at ±6 went back to one wave for about 100 s, then broke again.
- None died.

The difference is plausible from the weights. In the even ring, each neuron keeps exactly one strong input, so an
extra wave has nothing to keep it going and dies out. In a jittered ring that has broken, neurons hold two strong
inputs, so the extra waves are wired in. This is an interpretation: the weights were recorded for three 60 s runs,
not during these episodes.

### What a broken ring settles into

![Patterns in broken rings](figures/patterns.png)

`code/patterns.py` ran 12 rings that break (sizes ±8, ±10 and ±12, seeds 1-4) for 300 s and analysed the last
20 s. For comparison it also analysed the last 10 s of the 60 s runs of the even ring and the three ±5 rings (one
wave). Full output is in `docs/data/patterns.txt`.

**Every broken ring ends in the same state.**
- **Same rate everywhere:** 36-39 Hz per neuron in all 12 rings.
- **Same interval for every neuron:** a median of 25.6-27.1 ms per ring; within a ring, neurons' medians differ by
  under 1.5 ms.
- **Fairly regular:** the interval varies by about 10% (CV 0.10-0.13).
- **As fast as allowed:** 26 ms is the 20 ms refractory period plus about 6 ms, so a neuron fires again soon after
  it can. Neither the layout nor the size of the jitter changes this.
- **Refractory period:** the shortest interval was 18.3 ms. A few intervals fall just under 20 ms, so this engine's
  refractory period is not a strict 20 ms dead time. Not looked into.

**There is no fixed travelling pattern.**
- **No exact repeat:** the best repeat is one firing interval later, and only 24-35% of spikes recur at the same
  neuron within ±1 ms. Nothing repeats at the 250 ms lap.
- **Weak locking:** each neuron's phase in hidden-103's cycle is weakly locked (vector strength 0.19-0.37) and
  drifts by 0.05-0.19 cycles between two 10 s halves. The neurons' intervals differ slightly, so they slip against
  each other.
- **Not a set number of waves:** about 250 ms / 26 ms gives roughly 9-10 waves, but the firing is a dense, jittery
  stream rather than a fixed count of separate waves.

**Who triggers whom.** A spike counts as triggered by an input (a neuron of the previous column) if it comes
within 3 ms after that input's spike arrives (spike time plus conduction delay). Chance is the same count after
shifting every spike train by a random offset.

| Ring | By the main input | By the main two inputs | Main input, chance |
| --- | --- | --- | --- |
| even, one wave | 99% | 100% | 8% |
| ±5, one wave | 87% | 96% | 7% |
| broken (12) | 51% | 74% | 19% |

How many neurons in the next column each neuron is the main input of:

| Ring | none | 1 | 2 | 3 | 4 |
| --- | --- | --- | --- | --- | --- |
| even | 8% | 84% | 8% | 0% | 0% |
| ±5, one wave | 33% | 37% | 27% | 1% | 1% |
| broken | 46% | 22% | 18% | 11% | 2% |

- **Even ring:** strict one-to-one chains. Each neuron is triggered by the same predecessor every time, and almost
  every neuron drives exactly one neuron.
- **±5 rings:** still mostly one main input per neuron, but a third of neurons drive two.
- **Broken rings:** each neuron is triggered by a mix of 2-3 inputs, whichever arrives first once its refractory
  period is over. A few hubs drive 3-4 neurons; nearly half drive none.

This fits the weights recorded at ±10: neurons left with two or more strong inputs that arrive at different times.

## Reproducing

```
python3 code/make_networks.py .                     # the networks in this folder
python3 code/make_networks.py --one OUT.boo 7 8 8   # any other: seed 7, angles ±8°, radii ±8 mm
python3 code/sweep.py 0,1,2,3,4,5,6 20 300 out.txt  # breakdown sweep (about half a second per 60 s run)
python3 code/sweep.py 6,8,10 20 300 out.txt --no-learning   # the same with STDP off (--sim-seed N: another seed)
python3 code/trained.py [WORK_DIR]                  # one wave on trained or initial weights, fixed (2 min)
python3 code/episodes.py [WORK_DIR]                 # the episode runs (about 20 min on 4 cores)
python3 code/plots.py [WORK_DIR]                    # reruns the 5 s and 60 s runs and redraws docs/figures
python3 code/patterns.py [WORK_DIR]                 # broken-ring patterns: docs/data/patterns.txt, figures/patterns.png
```

All need the engine (`target/release/spikes`) and Python with pyarrow, numpy and matplotlib.

## Next steps

1. **Record weights through an episode** in the even ring (simulation seed 10, the first 100 s) and in a breaking
   jittered ring. This would show what makes the extra wave die out in one and stick in the other.
2. **A learning rule that doesn't break the ring:** learning wires in second strong inputs. Test whether synaptic
   normalization (a fixed total input per neuron) or a lower weight limit (below the 5 mV that fires a neuron alone)
   keeps one wave.
3. **The wave that never starts:** 5 of 20 even-ring runs never got going. Measure how the start depends on the
   input strength and the release probability.
4. **Separate angle and radius:** sweep each alone to see which one drives the breakdown.
