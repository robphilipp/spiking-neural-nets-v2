# A small patch of cortex

The ring projects had few cells, strong synapses and a loop built in. This is a flat sheet of cells wired at random to cells
nearby, with input that has no pattern. Does it fire like cortex, and what arises by itself?

New here? [The sheet explained, step by step](explained.md) tells the story of the groups with drawings and without details.

## Summary

- **With weak excitation it fires like awake cortex**: 3 Hz, irregular, and cells hardly fire together.
- **With somewhat stronger excitation, waves arise by themselves.** They start in changing places and cross part of the sheet at
  about 0.2 m/s. Nearby cells then fire together, distant ones don't.
- **With still stronger excitation the whole sheet fires in bursts**, 16 a second. That isn't how healthy cortex fires.
- **The border is sharp.** Between irregular firing and bursts lie only 0.2-0.3 mV of synaptic strength.
- **Learning finds the way back.** Sheets that start with excitation too strong settle just at the waves, in 10-20 s, when
  inhibition learns and excitation is scaled. The target rate decides this: at 3 Hz or less they become irregular instead.
- **Cells that differ don't disturb the waves.** With thresholds that vary by 3 mV most cells fire little and a few a lot, as in
  cortex. Scaling toward one rate for all [erases these differences](#learning-levels-the-rates); a target of its own for each group
  of cells [keeps them](#targets-of-their-own).
- **A brief kick silences more than it excites.** The cells around it fire more for 4 ms, then are quiet for about 25 ms. In the
  wave state the kicked cells answer nearly all or not at all, depending on the firing just before.
- **Learning by spike timing remembers a direction, but doesn't play a pattern back.** A pattern that ran right removes the synapses
  that run left. Those that run right aren't strengthened, so a kick hardly travels on. The sheet's own waves leave no trace.
- **It learns groups, and a part brings back the rest, weakly.** Cells that fire together at 70 Hz for 100 ms, 59 times, end up with
  synapses ten times as strong as those from outside. When half of such a group is activated, the other half fires at 9-11 Hz
  instead of 2. It stops when the cue stops.
- **Groups come alive without a cue if their links are strong and their cells adapt**. With fast links they only fire
  [volleys of about 8 ms](#groups-that-come-alive-by-themselves). Learning can make links that strong.
- **With links that are mostly slow, groups hold and hand over to each other**, for one to several seconds at 10-30 Hz.
  The slow part must be [larger than is likely in cortex](#groups-that-hold).
- **Groups that were learned do this too**: activated in turn for 36 s, they then [take turns without a cue](#learned-groups-that-hold),
  about 0.7 s each. That needs inhibition that learns slowly. If it learns fast, it cancels what was learned.
- **One group can learn to call another.** After training A then B, activating A brings up B; after A then C, it brings up C, in the
  [same sheet](#one-group-calls-another). It works forwards only, and only when A is activated: left alone, the sheet doesn't play the sequence.
- **Three groups can go around in a loop by themselves**, in the direction they were trained, [about 0.8 times a second](#a-loop-that-runs-by-itself). But
  not with the weights as learned: the groups had to be made stronger and the links between them weaker by hand. Better lessons
  [teach the links their direction](#learning-the-loop-without-help), but not yet the loop.

## Goals, and where we are

*As of 2026-12-26.*

**Goals**

- **Main goal:** find behaviors that emerge from a biologically realistic network as a complex system: states, transitions between
  them, and patterns that hold together or are recalled.
- **Longer aim:** activity like thought: groups of cells that form by learning, complete themselves from a part, hold for a while
  and hand over to one another.
- **Alongside:** an engine and an app good enough to trust the results.

**Going in the right direction**

- **Realistic activity:** firing is irregular at about 4 Hz, and cells differ widely in rate, as in cortex.
- **Stable learning:** rates stay steady over runs of 60 s with several learning rules at once. Longer runs are untested.
- **Repeatable recall:** it held in all three wirings tried.

**Not going well**

- **Recall is weak and brief:** about 10 Hz, against 50-70 Hz in training, and it ends with the cue.
- **Memory needs a heavy hand:** groups grow only at about 70 Hz, with learning about three times as fast as measured. The sheet's
  own waves leave no trace.
- **Learning mostly weakens:** trained groups lose nearly all input from other excitatory cells. That may isolate them too much to
  link up.
- **Nothing emerges unprompted yet:** the groups are chosen and activated from outside. None has formed, come back or followed
  another by itself. This is the biggest gap to the goal ([see below](#the-biggest-gap)).
- **Small and short:** some 220 inputs per cell instead of thousands, and only two groups tested.

### The biggest gap

That nothing emerges unprompted can't be fixed by itself. It is three problems, each held up by another gap:

| Step | What is in the way |
| --- | --- |
| 1. A learned group wakes by itself | Recall is too weak and brief |
| 2. One group wakes another | Learning removes the links between groups |
| 3. Groups form without being chosen | Learning needs about 70 Hz, and the sheet fires at 4 Hz |

In this order: the first is a condition for the second, and may help the third, as groups that come back fire hard enough to
strengthen themselves. How many groups fit, and longer runs, can wait. The size of the network may matter for the first step: with 21
inputs from its own group a cell is perhaps too poorly connected.

### The plan

Each stage has a test, set before the work. The next begins when it is passed, or when it is clear why it can't be.

**0. Make runs with slow synapses fast enough.** Test: at most twice the time of runs without them, with the same results as before.

**1. Groups that light up by themselves.** With the trained weights, no cue, nothing learns:

- 1a. NMDA receptors between excitatory cells, in several strengths. First: does the sheet still fire irregularly?
- 1b. If that isn't enough: more synapses within a group (larger groups, or cells with more inputs).
- 1c. If a group lights up and stays on: something that ends it. Cortical cells have adaptation, a current that grows with firing.

*Test:* a group "lights up" when it reaches 20 Hz in 50 ms and the other groups stay below 10 Hz. It should do so several times a minute and go
out within a second, while the rest of the sheet stays irregular at 2-6 Hz. Groups that weren't trained shouldn't. In three wirings.

*Added after the first results:* and it holds, at 20 Hz or more in five steps of 10 ms in a row. The first test is passed by volleys of
a few ms as well.

**2. One group wakes another.**

- 2a. Less weakening in the learning rule, so that some links between groups survive.
- 2b. Train A, then B right after it, many times.

*Test:* after A lights up, B follows within 300 ms more often than A follows B, and more often than C follows either. In three wirings.

*Added after the first results:* and it goes on by itself. Three groups learn a loop, A to B to C and back to A. Left alone, at least two of three
turns go on to the group that is next in training (half would be chance), and the other way when the loop is trained the other way. In three wirings.

**2b. A sturdier network.** (Added 2026-12-26.) A recipe that only works with exact settings wouldn't survive in nature. So a result only counts from now on
if it holds with its settings 20% off. The call from one group to the next passes this, the loop set by hand mostly, learning the loop doesn't
([results](#sturdy-or-delicate)). The guess: with some 220 strong inputs per cell, chance matters too much.

- More inputs per cell, each weaker, so that the total stays the same. First twice as many, then more, as far as computing time allows.
- Then again: irregular firing, groups that hold, the call. And a smaller slow part: is less needed?

*Test:* the loop is learned with one lesson in three wirings, both ways, and still with training time, weakening and activation each 20% more or less.
Two thirds of the turns go the trained way. If twice as many inputs don't widen the range of settings that work, the guess is wrong.

**3. Groups that form by themselves.** Varied input that activates overlapping patches of cells, none of them chosen as a group.

*Test:* after learning there are sets of cells that light up together without input, and that didn't before. Found by a method that
doesn't know the input.

**Where it stands** ([results](#groups-that-come-alive-by-themselves)):

- Stage 0: passed.
- Stage 1: passed, but for how realistic the slow part of the synapses is. [Learned groups](#learned-groups-that-hold) hold and take
  turns without a cue, in three wirings, and groups that weren't trained don't. They mostly fail the strict test of 10 ms steps, as an active
  group pulses about 45 times a second.
- Stage 2: passed [when A is activated](#one-group-calls-another), in three wirings. Not passed when the sheet is left alone: A then never
  lights up, as it [rises together with the one it calls](#why-the-first-group-stays-quiet).
- The loop, added to stage 2: not passed. As learned, the three groups rise together. With weights changed by hand the sheet
  [goes around](#a-loop-that-runs-by-itself) in the trained direction in all six runs, but only three of them reach two thirds of the turns.
  With [learning alone](#learning-the-loop-without-help) it does so faintly in one wiring and not in the others. After a [rest](#a-rest-after-the-lesson) it
  does so in all, but still faintly.
- Stage 2b: more, weaker inputs make learning run away sooner. Set aside, as is the loop of three groups.
- Since 2026-12-26: [patterns as orbits](#patterns-as-orbits). The sheet is chaotic, and there is a way to find patterns that come back.
- Stage 3: not begun.

**If a stage fails**, that is a result too, and goes into these notes. The first suspect is then the size of the network: some 220 inputs
per cell instead of thousands.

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

## Targets of their own

Each of the eight groups now has its own target for both rules, 0.6 to 12 Hz with a mean of 4 Hz. The groups with low thresholds get the
high targets, close to what they fire anyway. After 40 s the SD of ln(rate) is 0.92 (0.98 in the first 10 s), against 0.22 with one
target for all. The waves stay (correlation within 0.2 mm 0.08).

That a cell has a target of its own fits cortex, where disturbed cells return to their own rate. How it comes to have it is left
open: here it is written into the network.

## Learning by spike timing

The synapses between excitatory cells now also learn with the triplet rule (Pfister & Gerstner 2006), with the amplitudes fitted to
visual cortex, for 0.9 mV and sped up about three times. Inhibition learns and excitation is scaled as above. 60 s:

- **It is stable.** Rates stay near 3.4 Hz and different (0.90), and the mean weight is 1.0 mV.
- **The waves get weaker**: 47 of 251 peaks move in one direction in the last 10 s, and the correlation within 0.2 mm falls from 0.05 in
  the first 10 s (0.08 without this rule) to 0.03.

### Do waves leave traces?

![Targets, traces and recall](figures/memory.png)

To find out, learning is switched off after the 60 s and the sheet runs for 16 s with changed weights:

| Weights | Rate | Peaks in one direction |
| --- | --- | --- |
| Before learning | 4.1 Hz | 152 of 386 |
| Learned | 3.4 Hz | 59 of 385 |
| Learned, then shuffled within each cell | 6.7 Hz | 229 of 362 |
| Learned, then shuffled among senders of the same group | 3.4 Hz | 54 of 398 |

Shuffling changes a lot, so the weights aren't random. But shuffling only among senders that fire at similar rates changes nothing.
What was learned is thus who fires a lot: synapses from the busiest group fall to 0.66 mV, those from the quietest grow to 1.20 mV.
This holds down the busiest cells' influence, and that weakens the waves. Of the waves themselves (distance, direction, pairs connected
both ways) no trace was found.

### Can it learn a pattern?

Five spots of 30-47 cells lie in a row, 0.3 mm apart. Every 500 ms they are kicked one after the other, to the right or to the
left, for 60 s: once each and 3 ms apart, or in bursts of three kicks within 10 ms, 15 ms apart. Then nothing learns, and only the
middle spot is kicked, 40 times. Spikes per cell in the spots beside it, 2-12 ms after the kick:

| Trained | Synapses to the right / left (mV) | Answer right / left | Right - left |
| --- | --- | --- | --- |
| Not yet | 0.90 / 0.90 | 0.044 / 0.050 | -0.006 ± 0.014 |
| Without a pattern | 1.00 / 1.04 | 0.084 / 0.051 | 0.033 ± 0.018 |
| Right | 0.65 / 0.09 | 0.032 / 0.014 | 0.018 ± 0.006 |
| Left | 0.09 / 0.73 | 0.004 / 0.051 | -0.047 ± 0.008 |
| Right, bursts | 0.88 / 0.00 | 0.043 / 0.003 | 0.041 ± 0.007 |
| Left, bursts | 0.00 / 1.01 | 0.006 / 0.114 | -0.109 ± 0.010 |

(± standard error over the 40 kicks.)

- **The direction is remembered**, in all four cases the right way round.
- **By weakening, not strengthening.** Synapses against the direction vanish. Those along it end at or below the mean of the sheet
  (0.96-0.98 mV). With bursts they do better, because the rule strengthens only when the receiver fires several times in quick
  succession.
- **The pattern doesn't come back.** Even in the best case one cell in nine of the next spot answers. Before training it was one in
  twenty.
- **The spots fall apart**: synapses within a spot drop to 0.02-0.06 mV, because its cells fire at the same instant and each spike
  arrives after the receiver has fired. A group that holds together needs the opposite.
- The sheet's own waves don't turn in the trained direction.

Scaling probably works against memory here: cells that are kicked fire more than their target, so all their synapses shrink. For
groups this is [tested below](#groups-that-hold-together).

## Groups that hold together

Two groups of 150 cells, A and B, and a third, C, as a control, don't overlap and are mixed in the same place, within 0.5 mm of the
middle. A and B are activated in turn every 500 ms, 59 times each: for 100 ms each of their cells gets 1600 extra events of 2 mV a
second at random times. They then fire at 50-70 Hz, and the cells around fall silent. The learning rules are those of the last section.

![Groups and recall](figures/completion.png)

**The groups form.** Mean weights after 60 s, between excitatory cells (mV):

| Onto | from A | from B | from C | from all others |
| --- | --- | --- | --- | --- |
| A | 1.09 | 0.07 | 0.10 | 0.11 |
| B | 0.10 | 0.93 | 0.13 | 0.11 |
| C | 0.89 | 0.91 | 1.01 | 1.03 |

Again most of the change is weakening: within a group the synapses stay near where they began (0.90), the others onto it all but
vanish. Trained groups thus hear mostly themselves. The rest of the sheet still hears them.

**A part brings back the rest.** Then nothing learns, and half of A, or half of B, gets the input, 20 times each. Rates in those
100 ms (Hz, all ± 0.3 or less, except for the activated cells):

| Weights | Activated half | Rest of the group | Other group | C |
| --- | --- | --- | --- | --- |
| Before learning | 97 | 2.0 | 1.9 | 1.8 |
| 60 s of learning without groups | 97 | 2.4 | 2.2 | 2.0 |
| Learned the groups | 70 | **9.4** | 0.3 | 2.3 |
| The same without scaling | 70 | **13.0** | 1.9 | 1.9 |

- With a fifth of the group activated the rest fires at 4.9 Hz, against 2.6 before.
- Two other wirings give 9.6 and 11.4 Hz, against 1.8 and 2.0 before.
- **Trained groups are quieter at rest**, about 2 Hz against 4-5 Hz in C, because they lost their input from outside. The other
  trained group falls silent during the cue. That isn't necessarily competition between the two: the inhibition that every cell
  gets then also halves the rate of C, and the trained groups start lower.
- **It is weak.** While all of the group was activated, the same cells fired at 50-70 Hz.
- **It doesn't last.** In the 100 ms after the cue the rest is at 2.1 Hz, its rate at rest.
- **Scaling costs strength**, as suspected: without it synapses within a group reach 1.8 mV and recall is stronger. But then nothing
  holds the rates of the other cells: their synapses sink to 0.76 mV in 60 s.
- **Learning needs strong firing.** In short trials groups grew stronger only from about 70 Hz on. At 50-60 Hz their synapses
  weakened. That follows from the rule, and it is a lot for cortex, though not unheard of for 100 ms.

### Without a cue

The trained sheet for 12 s without a cue, one run, nothing learns (`code/studies.py unprompted`):

| | A | B | C (untrained) |
| --- | --- | --- | --- |
| Correlation of the counts of two halves of the group (50 ms) | 0.47 | 0.47 | 0.19 |
| Highest rate in 50 ms (Hz) | 5.5 | 4.7 | 7.2 |
| Excitatory input per cell from the sheet, all weights added (mV) | 39 | 37 | 176 |

The groups are units, each with weak ups and downs of its own: A and B don't move together (0.03). But neither lights up. A cell
hears only 21 cells of its own group, and little else is left of its input. Before learning all groups move together (A and B: 0.78),
with the sheet's waves.

## Groups that come alive by themselves

Stage 1 of [the plan](#the-plan). No cue, and nothing learns while the groups are watched (`code/studies.py emerge` and `strengthen`).

**Slow synapses alone do nothing.** Groups were trained as above with NMDA receptors of three strengths (5, 10 and 20 times the charge
of the fast part, gated by voltage), and all excitation as strong as before at the start. The sheet stays irregular at 4 Hz, loses its
waves, and no group exceeds 5 Hz.

**The groups' push on themselves is too weak.** A cell gets 21 inputs from its group. At 2 Hz they raise it by about 0.5 mV.

**So groups were planted**: all links within a group of 300 cells get the same strength, by hand, and the rest of the sheet stays as it
was. The cells also adapt: each spike starts a current that lowers the potential by at most 1.1 mV and fades over 300 ms.

![Planted groups](figures/emergence.png)

- With ordinary links (0.9 mV) nothing happens. From about 3 mV on the groups come alive, more often the stronger the links.
- At 4 mV each lights up 2-4 times a second, in all three wirings. The third group never does, and the cells in no group stay at 3 Hz.
- **Adaptation lets them take turns.** Without it A and B rise and fall together (correlation 0.85), with it nearly independently
  (0.22 to -0.05).
- Groups of 150 cells need links of 4.5 mV, the most allowed. The number of inputs from the group matters.
- NMDA receptors smooth this too: the groups then reach 16 Hz at most.

**But they don't hold.** What looks like 90 ms of activity is a volley of about 8 ms, or two. They come about every 70 ms and
involve the cells around, which fire along weakly. 96% of a group's spikes fall in a fifth of the time. Strong and fast
links set off an avalanche, and inhibition ends it. Of 19 settings none makes a group hold more than once in the 9 s watched.

**Can learning make such links?** Two groups of 300 cells, with adaptation, trained for 60 s in different ways:

| Extra events per second | Weakening (mV) | Scaling over | Links within (mV) | Between A and B | No cue: highest rate | A and B together |
| --- | --- | --- | --- | --- | --- | --- |
| 1600 | 0.02 | 20 s | 0.5 | 0.3 | 4 Hz | 0.14 |
| 2400 | 0.02 | 20 s | 0.8 | 0.1 | 5 Hz | -0.08 |
| 2400 | 0.01 | 20 s | 1.4 | 0.2 | 10 Hz | 0.43 |
| 2400 | 0.014 | 60 s | 2.1 | 0.5 | 14 Hz | 0.52 |
| 2400 | 0.014 | 200 s | **3.1** | 1.0 | **37 Hz** | 0.83 |
| 2400 | 0.01 | 200 s | 3.6 | 1.8 | 25 Hz | 0.97 |
| 2400 | 0.01 | never | 4.3 | 2.9 | 33 Hz | 0.99 |

- Yes, with less weakening, stronger activation (66-90 Hz) and slower scaling. In cortex scaling takes hours, so slower is also more
  realistic. The first setting, for comparison, is that of the last section.
- **But groups that are strong enough also link to each other**, and then come alive together. Once they do, learning by spike timing takes
  them for one group. That is a danger for stage 2, where some links are wanted.
- One wiring each, so the numbers are a guide only.

## Groups that hold

Planted groups as before, with stronger links (6 mV, fast and slow part together near rest), more adaptation (at most 2.2 mV per spike) and
no limit of 4.5 mV per synapse. What varies is the slow part of the excitatory synapses, as a multiple of the charge of the fast part. The total
stays the same. `code/studies.py hold`.

![Groups that hold](figures/holding.png)

- **The slow part decides.** Up to 20 the groups fire volleys, 9-23 a second, all cells at once. From 40 on they hold, and hand over to
  each other: A, B, A. When one is on the other is nearly silent (correlation about -0.9).
- **While a group is on it fires at 10-30 Hz**, pulsing 30-50 times a second, like the gamma rhythm of active cortex.
- **The turns have no fixed length.** 1.3 s on average in one wiring, over 4 s in the two others, where there were only 2 turns in the 9 s watched.
  At 200 one group stays on nearly all the time.
- The cells in no group stay at 2.5-3 Hz.
- **Why:** a fast link makes its receiver fire at once, so strong ones make the whole group fire together, and inhibition then silences
  it. Slow links add up over 100 ms, so the cells fire at different times.

**Is that realistic?** Only partly. A slow part of 5-25 is plausible, 40 is above that. The links are also some 7 times as strong as
others. In cortex a cell has thousands of inputs that are each weak. That should have the same effect as a large slow part, since no single
volley can then make a cell fire. This is a guess and needs a test.

### Inhibitory cells that resonate

Fast-spiking inhibitory cells in cortex are closer to resonators than to integrators: they answer best to input at 30-80 Hz. Here they
all were made resonators of 40 Hz, damped in 15 ms, with a threshold 12 mV above rest. The sheet without groups then fires as before (3.4 Hz
and 7 Hz).

- **They don't replace the slow part.** Below 40 there are volleys all the same. At 10, A and B even take turns from one volley to the next.
- **With a slow part of 40 or 60 the groups hold as well**, fire at a somewhat lower rate and more evenly, and pulse 29 times a second instead of 50.
- In the engine a resonator has no reversal potentials and takes slow inhibition as jumps. So part of the difference may come from that.
- Bistable resonators weren't tried. Once started they fire until a pulse stops them, so they could keep the sheet silent.

## Learned groups that hold

Two groups of 300 cells are activated in turn every 500 ms, as before, in a sheet with the settings of the last section (slow part 40,
adaptation, inhibitory cells that integrate). Then no cue, and nothing learns. `code/studies.py taught` and `proof`; [data](data/taught.txt).

![Learned groups](figures/lessons.png)

**What it took**, one step after the other. Weights are the fast and slow part together; "inhibition" is the mean weight onto A and B:

| Extra events per second | Weakening | Training | Inhibition learns | Links within | Between A and B | Inhibition | Without a cue |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2400 | 0.7 | 60 s | fast | 2.1 mV | 0.5 | 13 mV | quiet |
| 4000 | 0.7 | 60 s | fast | 6.7 | 2.0 | 23 | both alike, 8 Hz |
| 4000 | 0.7 | 24 s | fast | 4.6 | 0.8 | 12 | quiet |
| 4000 | 0.7 | 20 s | slowly | 5.1 | 0.6 | 5.6 | **17 turns of 0.7 s** |
| 4000 | 0.7 | 28 s | slowly | 6.1 | 1.4 | 6.0 | both alike, 10 Hz |
| 4000 | 1 | 36 s | slowly | 4.9 | 0.4 | 6.1 | **16 turns of 0.7 s** |

(Weakening: as a multiple of that in [Learning by spike timing](#learning-by-spike-timing). Inhibition learns with 0.1 or 0.01 mV. Turns in
14 s.)

- **Strong links need strong activation**: about 100 Hz for 100 ms. At 55 Hz they reach 1-3 mV, too little.
- **Too much training merges the groups.** Once they come alive between the cues, they fire together and link to each other. With the full
  weakening this takes longer to happen.
- **Inhibition that learns fast cancels the groups.** It grew to 2.5-6 times its normal strength on the trained cells, and holds them at their
  target rate. When only this was undone by hand, the groups trained for 24 s took turns ([data](data/inhibition.txt)).

**The last recipe was checked further:**

- Two other wirings: 18 and 17 turns of 0.6-0.7 s.
- The same sheet untrained: none, and no group exceeds 5 Hz.
- With learning left on for 40 s, without cues: the turns go on, 12-13 in 9 s. But they get weaker: the highest rates fall from about 25
  to 18 Hz, the links within from 4.9 to 4.2 mV. So they may not last for minutes.

**What this is:** two learned states between which the sheet moves by itself. **What it isn't yet:** one group doesn't call the other. With only
two groups that inhibit each other, B follows A because A tires, not because of a link from A to B. Also, the cells were chosen by hand, and the
activation is stronger than is usual in cortex.

## One group calls another

Three groups (A, B, C) of 300 cells within 550 µm of the middle, with the last recipe above. Each is activated once a second for 100 ms, 35 times:
two of them right after each other (the second starts 80 ms after the first, so they overlap by 20 ms), the third alone, halfway through the rest.
The same sheet learns either A then B, or A then C. If what follows A changes with the training, it was learned and isn't an accident of the wiring.
Then nothing learns, and A alone is activated every 2 s. `code/studies.py calls` and `succession`; data: [calls](data/calls.txt),
[succession](data/succession.txt).

![One group calls another](figures/calls.png)

(Above: one line per wiring. Gray: the cue, in which the activated group fires at about 100 Hz, off the scale.)

Rates from 100 to 300 ms after the start of the cue:

| Trained | Wiring | Activated | A | B | C | Next group within 300 ms |
| --- | --- | --- | --- | --- | --- | --- |
| A then B | 1, 2, 3 | A | 11-13 Hz | **22, 23, 27** | 3-4 | B after 60 of 60 |
| A then C | 1, 2, 3 | A | 12-13 | 3-4 | **22, 24, 29** | C after 60 of 60 |
| Apart | 1 | A | 24 | 8 | 4 | none of 20 |
| A then B | 1, 2, 3 | B | 10-12 | 22-23 | 6 | A after 0 of 36, C after 1 |

(A group is "next" when its rate over 200 ms is at least 10 Hz and twice that of any other.)

- **The test of stage 2 is passed**: B follows A within 300 ms after every cue, A never follows B, and C follows either once in 96 cues.
- **The link has a direction.** Synapses from A onto B reach 3.3 mV, those from B onto A 1.0-1.1, all other links between groups 0.4-0.8, those within
  the groups 4.7-5.7. A does fire somewhat more than C when B is activated (by 4-6 Hz; forwards the difference is 17-26 Hz).
- **A hands over sooner than it would.** Trained apart, A holds until about 300 ms after the start of the cue. With a partner it has faded by 200 ms,
  probably because the partner's activity brings inhibition. That wasn't tested.
- **The partner answers for about 0.3 s, then the sheet goes its own way.** Some 0.7 s after the cue the third group comes up, trained or not. That
  is the taking of turns of the last section.

**Left alone, the sequence doesn't run.** In 30 s without a cue (wiring 1), B and C took turns 33 times, and A not once. The same with A then C. The next
section finds out why.

**What this is:** a learned step from one state to the next, set off from outside. **What it isn't yet:** a sequence that runs by itself, or one
of more than two steps. The groups were again chosen by hand, and the slow part of the synapses is larger than is likely in cortex.

### Why the first group stays quiet

The same trained sheets left alone for 20 s, with some of the learned weights changed, with other cells in the first role, and in all three wirings.
`code/studies.py quiet`; [data](data/quiet.txt).

![The first group rises with the one it calls](figures/quiet.png)

**The first group isn't silent. It rises and falls together with the one it calls, at a lower rate.** The two act as one state, which takes turns with
the third group:

| Trained | Wiring | First group | The one it calls | Rise and fall together | Delay |
| --- | --- | --- | --- | --- | --- |
| A then B | 1, 2, 3 | A 3.8, 5.5, 4.5 Hz | B 9.5, 11.3, 10.8 | 0.96, 0.91, 0.96 | 0 ms |
| A then C | 1, 2, 3 | A 3.9, 5.9, 4.4 | C 9.6, 11.7, 11.0 | 0.97, 0.95, 0.96 | 0 |
| B then A | 1 | B 6.5 | A 8.7 | 0.97 | 0 |
| C then A | 1 | C 6.2 | A 9.2 | 0.95 | 0 |
| Apart | 1 | A 4.1 | B 9.6 | -0.36 | |

(Mean rates. "Together": the correlation of the rates over 200 ms.)

- **It is the role, not the cells.** Whichever group goes first in training is the lower one of the pair. The cells of A are at a small disadvantage as
  well: fewer of them have low thresholds, and their links stay weaker (4.8-5.3 mV, against 5.7-5.9 in B and C when these are the third or trained
  apart). So A is quiet in the sheet trained apart too, and the gap is smaller when A is the one called.
- **The group that is called gets more.** In wiring 1, a cell of B gets 130 mV in all from A, and one of A only 39 mV from B; within the groups it is
  200 and 186. Where groups compete through inhibition, the one with the most excitation wins.
- **The link works too early.** Without a cue a group rises slowly. Already at a few Hz, A drives B along, so B is ahead before A has come up. When A is
  activated from outside, it is at 100 Hz first, and B has to wait. That is why the call works then.
- **While it calls B, stronger links within A don't help** (up by 18%), nor does 5% less inhibition onto it.
- **Cutting the link from A to B ends B's lead, but doesn't free A by itself.** In wiring 1, A then comes up now and then, just above 10 Hz. In the other two
  neither does, and C has the sheet for itself: the pair was strong only together.
- **Both together free A.** With the link cut and its own links 18% stronger, A takes turns with C, 12 times each in 19 s. In the sheet trained apart, the
  18% alone are enough: A takes turns with B. So there are two reasons, the link and A's weaker cells. (Wiring 1.)

That "the link works too early" is the reading that fits all of this. It wasn't tested by itself.

## A loop that runs by itself

The three groups learn A to B, B to C and C to A, or the same the other way around. Every 500 ms two groups are activated right after each other, one
of the three pairs at random, for 36 s. (Going around the whole loop once a second, starting with another group each time, gives the same result.) Then the
sheet is left alone for 30 s. `code/studies.py loop`; [data](data/loop.txt).

![A loop](figures/loop.png)

(Above: the letters mark the turns.)

**As learned, it doesn't go around.** The links have the right direction (2.2-2.6 mV forwards, 0.8-1.0 backwards), but the three groups rise and fall
together, at 6-10 Hz, and none ever gets a turn. This is what happened to the pairs, for all three.

**What it took**, by changing the learned weights (wiring 1):

| Links within groups | Forwards | Backwards | |
| --- | --- | --- | --- |
| 5.1-5.7 mV | 2.3 mV | 0.8-1.0 | all together |
| 5.1-5.7 | 0.7-1.7 | 0.8-1.0 | no clear turns |
| 6-7 | 1.2-2.3 | 0.8-1.0 | no clear turns |
| 6-8 | 0.3-0.7 | 0.3-0.4 | B and C take turns, A is quiet, hardly any direction |
| 7-8 | 1.0-1.4 | 0.3-0.4 | goes around at 0.4 laps/s, but A is too weak for turns |
| 8-9 | 1.0-1.1 | 0.3-0.4 | **goes around, 0.8-0.9 laps/s** |

(The last one: 1.4 times as strong within groups, 1.7 times for A, whose cells are less excitable; 0.45 times forwards, 0.4 times backwards.)

The groups must compete, so the links between them must be weak. Then a small difference between forwards and backwards decides who is next.

**The same changes, in all wirings:**

| Wiring | Trained | Turns that go on in the trained direction | Laps per second |
| --- | --- | --- | --- |
| 1 | A B C | 31 of 43 (72%) | 0.83 |
| 1 | A C B | 38 of 53 (72%) | 0.86 |
| 2 | A B C | 31 of 48 (65%) | 0.87 |
| 2 | A C B | 36 of 47 (77%) | 0.87 |
| 3 | A B C | 30 of 48 (63%) | 0.71 |
| 3 | A C B | 25 of 43 (58%) | 0.85 |

(Laps are counted in the trained direction: how far the balance of the three rates has turned. This doesn't depend on what counts as a turn.)

- **The test isn't passed**: it asked for two thirds in three wirings. All six are above half, 191 of 282 turns together (68%), but the settings were
  found in wiring 1. In the two others alone it is 122 of 186 (66%).
- **The direction was learned.** The same sheet goes around the other way after the opposite training, in each wiring.
- **It is a loose sequence.** Noise often skips a group or turns back. That may be closer to how thoughts wander than a strict loop, but it wasn't aimed for.
- With A stronger still (2 times), wiring 1 reaches 45 of 53 and 37 of 51. This was seen after the settings were fixed, and not tried in the others.

**What this isn't yet:** learned from start to end. The learning rule gives the links their direction, but not the balance between groups and links.

## Learning the loop without help

Can training end with the balance that was set by hand above: 8-9 mV within groups, 1 mV forwards, 0.35 mV backwards? The groups now have the same number
of cells of each threshold, so none is at a disadvantage. No weight is changed by hand. About 60 lessons and parts of lessons were tried in wiring 1, and the best one then in all
wirings. `code/studies.py made`; [data](data/made.txt), in the order they were tried.

![Learning a loop](figures/made.png)

**What the lessons showed:**

- **Order can't be learned before the groups are strong.** With both from the start, all groups come to fire between the cues, and link to each other as
  strongly as within (up to 7.5 mV).
- **First the groups, each alone. That works well.** After 42 s they hold 6.5-6.7 mV and only 0.5-0.7 mV between them. Left alone, they take large, clear
  turns in wiring 1 and 3, in no order.
- **Then the order, in a few fast laps.** Practiced slowly or in pairs, groups still fire when the wrong one comes, and links grow both ways. In laps of
  300 ms, with weakening 6-8 times as strong as normal, only the forward links grow. Three to five laps are enough.
- **What looks like a strong group can be half a group.** With a high limit for a synapse, half of those within a group end at zero and a quarter at the
  limit, because the less excitable cells fire too little. Stronger activation prevents this, but then one group always wins.

**The best lesson** (42 s of the groups, then three laps) in all wirings, and without the laps:

| Wiring | Trained | Within | Forwards | Backwards | Laps per second, the trained way | Clear turns |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | A B C | 6.4 mV | 1.4 | 0.3 | 1.04 | none |
| 1 | A C B | 6.6 | 1.2 | 0.2 | 0.56 | none, B on top |
| 2 | A B C | 6.2 | 1.5 | 0.3 | 0.00 | none, C on top |
| 2 | A C B | 6.2 | 1.3 | 0.3 | 0.04 | none, C on top |
| 3 | A B C | 6.4 | 1.4 | 0.3 | 0.03 | none, C on top |
| 3 | A C B | 6.4 | 1.3 | 0.3 | 0.34 | 2 |
| 1, 2, 3 | groups only | 6.5-6.7 | 0.6-0.7 | 0.5-0.6 | -0.06, -0.04, 0.37 | 56, 0, 24, in no order |

- **The links learn their direction**, in all six: 4-6 times as strong forwards as backwards.
- **The sheet doesn't go around, except faintly in wiring 1.** There the waves are only a few Hz high, too small for turns. The test isn't passed. The 0.34 in
  wiring 3 says nothing, as a sheet that learned no order has 0.37.
- **Teaching the order costs the turns.** The groups that took large turns before the laps no longer do. The links between them add up to 1.6-1.8 mV,
  instead of 1.2 before and 1.4 in the sheet set by hand, and one group ends up ahead.
- In four of the six sheets it is the group that came last in the laps that stays on top. This may be chance.

### A rest after the lesson

After the best lesson the sheet is left alone for 20 s. Learning by spike timing is off, and only the balance is learned: either the scaling of excitation is
ten times faster than before (20 s), or inhibitory learning (0.1 mV). Two attempts were allowed for this.

| Rest | Laps | Trained | Laps per second, the trained way, wiring 1, 2, 3 | Within groups | Clear turns |
| --- | --- | --- | --- | --- | --- |
| none | 3 | A B C | 1.04, 0.00, 0.03 | 6.2-6.4 mV | none |
| none | 3 | A C B | 0.56, 0.04, 0.34 | 6.2-6.6 | none |
| Excitation scaled | 3 | A B C | 0.61, 0.32, 0.44 | 3.6-3.7 | none |
| Inhibition learns | 3 | A B C | 0.83, 0.17, 0.37 | 5.5-5.8 | none |
| Inhibition learns | 3 | A C B | 0.63, 0.38, 0.50 | 5.6-5.9 | none |
| Inhibition learns | 1 | A B C | 0.34, 0.12, 0.45 | 5.4-5.6 | none |

- **With a rest, all twelve sheets go the trained way.** Some of the numbers are no larger than the 0.37 of a sheet that learned no order, but twelve of
  twelve with the right sign, both ways, isn't chance.
- **The test still isn't passed**: the waves are a few Hz high, and there are no turns. The rest makes the groups equal by calming them.

**Not realistic here:** the laps activate groups at about 200 Hz over a loop of 300 ms, and the learning rule is switched to much stronger weakening
for them. Fast replay and learning that depends on the state of the brain do exist in cortex, but these numbers were chosen because they work.

## Sturdy or delicate?

All weights between excitatory cells, or all from inhibitory to excitatory ones, are made 20% stronger or weaker after learning. Wiring 1. `code/studies.py
sturdy`; [data](data/sturdy.txt).

| Change | A activated: the trained group is next | the other one | Loop set by hand: steps the trained way | Laps per second |
| --- | --- | --- | --- | --- |
| none | 20 of 20 | 0 | 31 of 43 (72%) | 0.83 |
| Excitation -20% | 20 of 20 | 0 | 35 of 49 (71%) | 0.62 |
| Excitation +20% | 18 of 20 | 0 | 24 of 36 (67%) | 0.19 |
| Inhibition -20% | 20 of 20 | 0 | 51 of 61 (84%) | 0.78 |
| Inhibition +20% | 20 of 20 | 0 | 9 of 21 (43%) | 0.59 |

(The call: 10 cues each in the sheets trained A then B and A then C.)

**Once the connections are there, the behaviors are fairly sturdy. Learning them is what is delicate**: of about 60 lessons for the loop, nearly all
merged the groups, wore them down or left one ahead, often by a change of 20-30% in weakening or training time.

## More inputs per cell: a first look

The untrained sheet with two and three times as many inputs per cell, each weaker by the same factor (`more` in `code/sheet.py`), with the settings for
learning with a slow part. 6 s, wiring 1:

| | Inputs from excitatory cells | From inhibitory | Within a group of 300 | Rate, excitatory | Variation of the intervals (LV) | Computing time |
| --- | --- | --- | --- | --- | --- | --- |
| as before | 177 | 45 | 37 | 3.2 Hz | 0.94 | 1 |
| twice | 352 | 82 | 75 | 3.1 | 0.83 | 1.3 |
| three times | 514 | 103 | 112 | 3.3 | 0.78 | 1.8 |

- **It still fires irregularly**, at the same rate, somewhat more regularly than before. Neighbors remain uncorrelated (0.01 or less).
- **Twice is about the limit for this sheet.** Cells near the edge run out of neighbors, inhibitory ones first (82 instead of 90, and 103 instead of 135).
  More inputs than that need more cells in the same space.

**Learning runs away sooner, not later.** Each group is activated alone, and the weights are read every 6.5 s (`code/studies.py window`; [data](data/window.txt)):

| Inputs | Weakening | Within / between groups after 13 s | 19.5 s | 26 s | 52 s |
| --- | --- | --- | --- | --- | --- |
| as before | 1 | 3.1 / 0.7 mV | 4.7 / 0.6 | 6.2 / 0.6 | 9.4 / 1.4 |
| as before | 1.25 | 2.3 / 0.7 | 3.4 / 0.6 | 4.5 / 0.5 | 7.3 / 0.7 |
| twice | 1 | 3.6 / 0.7 | **6.6 / 4.6** | | |
| twice | 1.25 | 2.7 / 0.7 | 4.7 / 1.1 | **5.7 / 3.5** | |

(Bold: merged.) So the guess that more, weaker inputs make learning less delicate is wrong, at least in this form: the range of settings that work gets narrower.
Trained cells get 6% less inhibition in the denser sheet. With that made up for, links between the groups still start to grow after 19.5 s.

Learning by "what fires together, links together" feeds on itself. A brake was tried: weakening that grows with how much a cell fired lately (`brake` in
`code/sheet.py`). Looking back over 10 s it comes too late, and the groups run away all the same. Over 2 s it stops the runaway in both
sheets, but also most of the learning: 1.2-1.5 mV within the groups after 20-32 s, where about 5 are needed to hold.

### Are groups the right way to look at it?

*Question raised on 2026-12-26:* does a state have to be the same group of cells? Could it be a firing pattern that is only approximately stable, and that
triggers other patterns? The separate, fixed groups are a choice made here because they are easy to train and measure, not a finding.

In the loop set by hand, about 70% of a group's cells fire in 300 ms of a turn, and nearly the same ones each time (of those that fire in either of two turns, 84-90%
fire in both). About a fifth hardly ever do. Cells outside the groups show no pattern that depends on which group is on. So these states are rigid blocks,
which is probably not how it is in cortex.

## Patterns as orbits

*The view proposed on 2026-12-26:* the sheet is a non-linear, chaotic system, and patterns that recur are orbits in its space of states. The timing of spikes
belongs to the pattern. `code/orbits.py`; [data](data/orbits.txt).

![Two runs that differ by one spike, and states that come back](figures/orbits.png)

### Is the sheet chaotic?

It is run twice with the same outside input, spike for spike. In the second run one cell gets one extra spike. Which signals fail is normally up to chance, and an
extra spike would change that, too. So here every signal gets through, at half the strength.

- **Yes, for single spikes.** Before the extra spike the runs are the same. 0.1-0.2 s after it, 80-90% of all spikes differ as much as in unrelated
  stretches. This holds before learning and with two learned groups. (The rest is what the shared outside input keeps alike.)
- **The groups keep taking turns, but whose turn it is also becomes unpredictable, more slowly.** With one of the three cells kicked, the turns stay in step
  for the 6 s measured. With another they drift apart after about 3 s, and with the third A soon is on where B was.

So the shape of the large pattern survives, and where in it the sheet is does not. That is how a chaotic system with an attractor behaves.

Measured with three cells in one wiring. No Lyapunov exponent has been worked out.

### Do patterns come back?

Every two stretches of 10 steps, at least 1 s apart, are compared: which cells fire in which step. The steps are 5, 20 or 50 ms, so the finest includes the order of the
spikes. By chance means: the spikes dealt anew among the cells, with the activity of the whole sheet kept. "Finer" means dealt anew only within 5 steps,
which keeps slower patterns: what is left is precise timing.

Alike pairs, as a multiple of chance (1: chance), by wiring:

| Sheet | 5 ms | 20 ms | 50 ms | Finer than 100 ms (20 ms steps) |
| --- | --- | --- | --- | --- |
| before learning | 1 | 1 | 3 | 1 |
| before learning, 200 cells made to repeat a pattern of 50 ms | 4 | 21 | 90 | 18 |
| waves, no learning | 664, 727, 598 | 2197, 2607, 2098 | 619, 596, 528 | 1159, 2077, 1608 |
| two groups | 5, 3, 7 | 1432, 980, 1709 | 3185, 2954, 3361 | 0, 1, 0 |
| loop set by hand | 20, 5, 6 | 661, 186, 242 | 2424, 1263, 1297 | 4, 5, 1 |

- **The method works**: it finds a pattern that was put in, down to 100 of the 4000 cells, and nothing in the sheet before learning.
- **Learned groups come back as "who is active"**, not in the exact timing of each cell. (But see the looser comparison below.)
- **Waves come back with their timing**, without any learning. Much of this is that neighbors fire together. It isn't tested whether whole paths repeat.

### Looser: where and when, not which cell

The comparison above asks for the same cell at the same moment. That is stricter than what is meant by a pattern here: *approximately the same shape of
activity in time*, whichever cells fire. So the sheet is divided into 100 patches of 0.2 mm (40 cells each), and only how active each patch is in each step
counts (`code/orbits.py loosely`). Steps of 20 ms, stretches of 200 ms; alike pairs as a multiple of chance, by wiring:

| Sheet | All patterns | Finer than 100 ms | The same, pulses of whole groups kept |
| --- | --- | --- | --- |
| before learning | 3 | 3 | |
| waves, no learning | 226, 274, 222 | 60, 136, 113 | |
| two groups | 11, 10, 15 | 1, 2, 1 | 1, 2, 1 |
| three groups | 14 | 9 | 4 |
| loop set by hand | 65, 53, 45 | **42, 33, 32** | 3, 2, 1 |

- **Seen this way, the loop does come back with its timing**, in three wirings. The strict comparison hardly shows it.
- **That timing is a rhythm**: an active group pulses as a whole, 20-50 times per second. Within the group no order in space comes back.
- Two groups, which weren't changed by hand, have this rhythm less clearly.

Patterns with an exact moment for every cell were also tried, with links set by hand (`code/timed.py`; [data](data/timed.txt)): a pattern of 100 ms hardly goes on after its first
20 ms, with up to three times as many inputs per cell. This wasn't taken further, as it isn't the kind of timing that is meant.

### Do they follow a path?

After a return, the loop goes on much as it did the time before for about a second, while moving away from the state it came back to (figure, bottom right).
So it retraces a path, loosely, and doesn't just stay. The likeness is small (0.02-0.04, against 0.12-0.16 at the return), but the same in three wirings.

### What this means

- **The view fits**, with two amendments. The sheet never returns exactly, and noise and outside input push it all the time. So these are not closed orbits but
  neighborhoods it comes back to.
- **Precise timing and chaos work against each other.** One spike is enough to scramble timing in 0.1-0.2 s. So a precisely timed pattern must be shorter than
  that, or its links must pull the timing back into place. Longer ones can be only approximate, or be chains of short ones.

## Teaching shapes that move

A pattern is a shape of activity that moves through the sheet, whichever cells carry it. The same shape elsewhere is another pattern (decided on 2026-12-26). Two are
taught: P runs from left to right and Q from bottom to top, over five places 0.28 mm apart, crossing in the middle. Each repetition uses one of four random choices
of 60% of the cells. Settings of the groups that hold (slow part included). `code/shapes.py`; [data](data/shapes.txt). Wiring 1 so far.

| Lesson | Place to place / time at each | Taught | Links forwards / back, P | Q |
| --- | --- | --- | --- | --- |
| slow | 60 / 100 ms | 24 s | 6.29 / 6.43 mV | 5.84 / 5.87 |
| fast | 30 / 60 | 24 s | 2.03 / 1.64 | 2.09 / 1.77 |
| quick | 15 / 25 | 24 s | 0.80 / **0.62** | 0.79 / **0.60** |
| quickest | 10 / 20 | 24 s | 0.85 / 0.67 | 0.83 / 0.65 |
| quick, places in scrambled order | 15 / 25 | 24 s | 0.70 / 0.70 | 0.66 / 0.71 |

- **The direction is learned if the shape moves quickly**: links forwards are 1.3 times as strong as back, for both shapes. With scrambled places they are not.
- **But then all of them get weaker** (0.85 before), so nothing can come back by itself. Slow lessons strengthen the links, and lose the direction.
- After the fast lesson (36 s) activating the first place spreads activity to the places after it, getting weaker. Activating the last place spreads it backwards even better. So
  this is spreading, not a shape that comes back.

Strength and direction pull against each other, and depend on many settings at once.

## A search for a sheet that works

*Proposed on 2026-12-26:* let a genetic algorithm look for settings, wiring rules included, that meet the goals, within what is known of biology. The first 60 candidates, spread evenly over the limits, have been run ([results](#the-first-60-candidates)); nothing has been evolved yet.

**Rules**

1. **The limits are hard.** A candidate outside them isn't tried.
2. **Wirings (seeds) are exams, not genes.** A setting that needs a lucky wiring is a delicate recipe. The rules of the wiring may evolve; the wiring they give may not.
3. **Sturdiness is part of the score.** The best are run again in other wirings and with settings 20% off, and count as much as their worst result, not their best.
4. **Three wirings are kept back** and used once, at the end.
5. **The measures are those of [the orbits](#patterns-as-orbits)**, each with its control (scrambled lessons, backwards cues, chance), so that a trick such as everything firing at once doesn't pay.

**The exam**, from cheap to costly; most candidates should fail early:

| Step | Asked | Simulated |
| --- | --- | --- |
| 1 | Without learning, once inhibition has settled: irregular, 0.5-10 Hz, no runaway, no silence | 9 s |
| 2 | Taught P and Q: stays stable, links forwards stronger than back | 24 s |
| 3 | The first place activated: the rest follows, in order; not from the last place | 8 s |
| 4 | Left alone: do P and Q come back, more than their mirror images? Does one lead to another? | 15 s |
| 5 | Steps 2-4 in other wirings and with settings 20% off | the best only |

**Genes and limits** (`GENES` in `code/search.py`). Measured: found in a publication, mostly from its summary. Assumed: a usual value or a guess, not checked.

| Gene | Before | Limits | From |
| --- | --- | --- | --- |
| Excitatory link, mean, per signal that gets through | 0.2 mV + slow part | 0.3-1.5 mV | measured: median 0.5 mV [1] |
| Strongest a link may become | 1.9-3.8 mV + slow part | 2-7 mV | measured: 0.5-7.2 mV in layer 5 [2] |
| Excitatory cells within 0.25 mm that connect to a cell | **45%** | 5-25% | measured: mouse layer 2/3 about 8% (20 of 255), human layer 3 22% (42 of 187) [3] |
| Between 0.25 and 0.5 mm, as a share of that | a third | 20-80% | assumed |
| Excitatory cells within 0.5 mm that connect to an inhibitory cell | 22% | 25-60% | measured: 44% (17 of 39) onto PV cells, in vivo, whatever the distance [7] |
| Inhibitory cells within 0.25 mm that connect | about 60% | 30-70% | measured: up to 70% within 0.2 mm [4]; rare beyond 0.25 mm [4], so far ones 5-30% of that |
| Charge of the slow (NMDA) part against the fast | **40 times** | 3-25 | worked out: peaks 0.27-0.28 of the fast part's, decaying in 67-69 ms [5], fast part 2-5 ms (assumed) |
| Decay of the slow part | 100 ms | 50-100 ms | measured: 67-69 ms [5] |
| Signals that fail | 50% | 30-70% | measured: release probability 0.47 ± 0.20 in layer 2/3 [2] |
| Learning windows | 17 / 34 ms | 10-25 / 20-50 ms | measured: 13 / 35 ms [6] |
| Learning, weakening | 1 | 0.5-1.5 times the fit to visual cortex | assumed |
| Weakening that grows with recent activity | off | off, or from 6-20 Hz over 1-10 s | assumed |
| Tiredness | 40 mV, 300 ms | 5-60 mV, 50-500 ms | assumed; decay at least tens of ms |
| Links onto and among inhibitory cells, inhibition | 2, 2.5, 5 mV | 0.5-3, 1-5, 2-10 mV | assumed |
| Outside input, mean; single events | 20 mV; 1 mV | 14-24 mV; 0.3-1 mV | assumed |
| The same onto inhibitory cells, mean | 10 mV | 8-18 mV | assumed |
| Spread of thresholds | 3 mV | 1-4 mV | assumed |

[1] Review in [Frontiers in Synaptic Neuroscience 2023](https://www.frontiersin.org/articles/10.3389/fnsyn.2023.1274383/full).
[2] Loebel et al. 2009 and a study of 2010 on layers 2/3 and 5, as summarized in a search; the second to be looked up.
[3] [Seeman et al. 2018](https://elifesciences.org/articles/37349); shares worked out here from its counts, over all distances probed.
[4] Fino & Yuste 2011 and Packer & Yuste 2011, as cited in [a review](https://pmc.ncbi.nlm.nih.gov/articles/PMC3968298) and related papers.
[5] [Rat layer 2/3, prefrontal and visual cortex](https://www.scilit.net/publications/9afdbc71806873e4751d9c6ace33d366); young animals.
[6] Froemke & Dan 2002, as given in [a later model](https://arxiv.org/pdf/1410.0557).

[7] [Mouse somatosensory cortex, layer 2/3](https://pmc.ncbi.nlm.nih.gov/articles/PMC5906477).

A first try without limits of their own for the input of inhibitory cells was stopped: these cells fired about once a second, less than the excitatory ones, and the sheets were too active or fired like clocks.

**Two of the earlier settings are outside**: the slow part was too strong, and far too many near cells were connected. The results above depend on them.

**Not realistic, and kept:** the sheet has far fewer cells than cortex, so with realistic shares a cell gets only 10-120 excitatory inputs instead of thousands. Learning, scaling
and the balance of inhibition are much faster than in cortex.

**Cost.** A sheet that learns takes about 16 s of one core per simulated second. A candidate that passes step 1 takes 10-15 minutes, so 4 cores manage some 15-25 of
them per hour. A few hundred candidates take a night, not a minute. So: start with some 60 candidates spread evenly over the limits. That already shows how large the
region that works is, which is the measure of sturdiness, and whether the exam tells good from bad. Evolve from the best only then.

### The first 60 candidates

`search.py spread`, one wiring; data: [search.jsonl](data/search.jsonl), and `search.py show`.

| Test | Result |
| --- | --- |
| Stable and irregular, alone and during 24 s of lessons | 41 of 60. The others: 11 too silent, 7 too regular, 1 too active |
| Links forwards over 10% stronger than back, for both shapes | 36 of the 41 |
| ... and over 20% stronger than the mean link of the sheet | 20 of the 41 |
| Replays a shape in order | none |

- **Stability isn't delicate**: two thirds of the space within the limits works, in this wiring.
- **Direction is common.** With the settings used before, lessons gave either strong links or direction. Here many sheets have both.
- **What was learned is hardly used.** In a typical sheet the second place answers as much to a cue at the first place as the fourth does to one at the last
  (median difference 0). Places overlap, so a cue activates some cells of the next place itself.
- **Which genes matter** (rank correlations over 41 sheets, 26 genes, so only the largest mean something): links along a shape grow with the starting strength (0.6); the ratio
  of forwards to back goes weakly with a longer window for weakening and slower scaling (0.4 each).
- **The score was a bad one.** Replay is about 0 nearly everywhere, so it can't tell better from worse; and with 4 cues its noise is as large as its best values.

**The two best looking ones again** (`search.py again`; [again.jsonl](data/again.jsonl)): 12 cues instead of 4, only cells the cue doesn't activate itself, and the same sheet before
its lessons. Extra spikes per cell of the next place in 300 ms, mean of P and Q:

| Sheet | Wiring | Forwards, taught | Back, taught | Forwards, untaught | Back, untaught |
| --- | --- | --- | --- | --- | --- |
| t10 | 1 | 4.1 | -1.5 | 3.0 | 3.1 |
| t10 | 2 | 3.0 | -1.7 | 2.8 | 3.0 |
| t10 | 3 | 1.9 | -1.3 | 3.2 | 3.0 |
| t29 | 1 | 1.5 | 1.2 | -0.1 | 0.1 |

- **t29 was a false alarm**: its links got stronger both ways, and activity spreads both ways.
- **t10 uses the direction it learned, in all three wirings.** Before the lessons a cue activates the next place equally in both directions. After them only forwards; backwards the
  next place fires less than before the cue. So the lessons closed the way back; on average they didn't open the way forwards any further (3.0 before and after).
- **It is one step, not a replay.** The third place gets 0.6 on average (from -1.0 to 1.7), no more than before the lessons (0.9), and the fourth and fifth nothing.
- t10 is among the most active sheets (9.7 Hz, bursts of up to 37 Hz), its settings haven't been varied by 20%, and the three wirings share the positions of the cells and the lessons.

**Next score**: how much more the lessons made activity travel forwards than back, over all places, in cells the cue doesn't touch, against the same sheet untaught. It gives credit for
one step, so a search has something to climb.

## Limits

- The sheet has far fewer cells than cortex and one layer, one kind of excitatory and one kind of inhibitory cell.
- The outside input is completely independent from cell to cell. In a brain it isn't, and correlations here are lower for that.
- Its strength was chosen by scanning until rates were low and firing irregular. So "fires like cortex" shows that such a setting
  exists, not that it was predicted.
- Up to "Learning sets the balance" all excitatory cells are alike. Thresholds are only one reason why cells differ in cortex; there
  the numbers of synapses and their strengths differ widely as well.
- The kick is artificial: many cells at the same instant, in one place, of one size.
- Scaling takes 20 s here, hours in cortex. Learning by spike timing is about three times too fast.
- One run (one wiring) of each learning start and target, and of the kicks, thresholds and trained patterns; three of the groups. The excitatory cells' positions are the same in all runs.

## Next steps

**Next: [a search](#a-search-for-a-sheet-that-works)** for settings within biological limits, where shapes that were taught come back by themselves, in any wiring.

Then the last stage of [the plan](#the-plan): groups that form by themselves. After that:

1. **How many groups fit**, and do they survive if the sheet goes on learning without them?
2. **Sizes of the bursts of activity** near the border: is there a typical size, or all sizes?

## Networks and code

All take `outside.inputs.toml`, `kick.inputs.toml` (the same, with kicks in the middle), `pattern.inputs.toml` (60 s of a pattern
that runs right in bursts, then kicks of the middle spot), `groups.inputs.toml` (60 s of two
groups, then half of one) and `turns.inputs.toml` (36 s of two larger groups, then nothing).

| Network | |
| --- | --- |
| `network-irregular.boo` | Irregular firing |
| `network-waves.boo` | Waves |
| `network-differing.boo` | Waves, with thresholds that differ by 3 mV |
| `network-timing.boo` | Waves, with learning by spike timing and a target for each group |
| `network-turns.boo` | Groups that take turns, once taught with `turns`. The layout shows A in blue, B in orange and C, the control, in green |
| `network-bursts.boo` | Bursts of the whole sheet |
| `network-learning.boo` | Starts with excitation too strong and inhibition too weak; both adapt |

- `code/sheet.py`: the network, a run, the measures. `code/networks.py` writes the networks and all inputs but `outside`.
- `code/studies.py`: the studies, with their numbers in [data](data). `code/plots.py`: the figures. `code/diagrams.py`: the drawings of
  [the explanation](explained.md). `code/orbits.py`: chaos, and patterns that come back.
- One second takes 5-7 s of computing on one worker for irregular firing and waves, and about 20 s for bursts and at the start of
  learning.
