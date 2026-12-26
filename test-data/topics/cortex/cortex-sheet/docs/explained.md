# The sheet explained, step by step

What was done with [the small patch of cortex](notes.md) so far, without the details: how groups of cells form, take turns, and call one another. The
drawings show the ideas, not measurements. The measurements are in the [notes](notes.md).

The aim is activity a little like thought: groups of cells that form by learning, hold for a moment, and lead to one another.

## The sheet

4000 excitatory and 1000 inhibitory cells lie in a patch of 2 by 2 mm. Each is connected at random to cells nearby, and gets input from outside that has no
pattern. Left alone, the cells fire irregularly, about 4 times a second, as in awake cortex.

## Groups

![A group before and after training](figures/explained-group.png)

**A group is 300 excitatory cells picked at random from the middle of the sheet.** At first nothing sets them apart. They lie scattered among other cells,
and "group A" is only a list.

**Training makes the list a unit.** All 300 cells are activated together for a tenth of a second, a few dozen times. A connection gets stronger when the
cells at both ends fire fast and close together in time. No new connections form: each cell already has about 38 inputs from its own group, by chance.

| Connections | Before | After |
| --- | --- | --- |
| Within the group | about 0.9 mV | about 5 mV |
| From cells outside the groups | about 0.9 mV | about 0.5 mV |

**Holding.** With such connections the cells of a group keep each other going without help from outside, for about 0.7 s, at 10-30 spikes per second.
It is a brief memory: the group stays active after what started it is gone.

## Turns

![Competition and tiredness](figures/explained-turns.png)

Two things work against holding:

- **Competition.** An active group also excites the inhibitory cells, and these quiet all cells nearby. So usually only one group is on.
- **Tiredness.** Each spike makes a cell harder to fire for the next 0.3 s or so. The active group fades, the inhibition eases, and another takes over.

A **turn** is a stretch in which one group is clearly on top: at least 10 spikes per second, and twice the rate of any other group. After training, the sheet
moves between learned states by itself. An untrained sheet doesn't.

## Links: one group calls another

![A link](figures/explained-links.png)

**A link is the set of ordinary connections from the cells of one group to those of another.** The link from A to B and that from B to A are different
connections, so each can grow by itself.

**Its direction comes from timing.** When A is activated just before B, the connections from A to B grow, and those back much less.

**The test: activate A alone, and see who follows.**

| Trained | Activated | What follows |
| --- | --- | --- |
| A then B | A | B, 60 of 60 times |
| A then C | A | C, 60 of 60 times |
| A then B | B | not A, 0 of 36 times |

It is the same sheet each time, with the same connections at the start. So what follows A was learned, and isn't an accident of the wiring. This is the
clearest result so far.

![The call and the shadow](figures/explained-shadow.png)

**Left alone, the first group becomes a shadow of the second.** When A is woken from outside it jumps up, and B can only follow. By itself it rises slowly,
and pulls B along while it is still weak. B gets more help from A than A from B, so B wins, and A never has a turn.

So a link must be strong enough to decide who is next, but weak enough that the groups stay separate.

## Laps: a loop of three groups

![Laps](figures/explained-lap.png)

A calls B, B calls C, and C calls A. One trip around the loop is a **lap**. Nothing moves through space, as the groups lie intermixed in the same place. What
goes around is which group is the most active. The word is used for two things:

- **Laps in training**: A, B and C are activated one after the other, 0.1 s each. That teaches the order.
- **Laps per second, measured afterwards**, with no cues and no learning: how often activity goes around by itself. About 0 means no direction, a negative
  number the wrong one. It measures the direction only, not how strong the activity is.

![The balance](figures/explained-balance.png)

**A loop needs the right balance:**

1. **With the links as first learned**, all three groups rise together. There are no turns.
2. **With weights set by hand** (stronger groups, weaker links), the sheet goes around about 0.8 times a second. It does so in the trained direction in three
   wirings, both ways. It is a loose loop: 68% of the steps go the trained way, where half would be chance.
3. **With learning alone**, the links get their direction in all wirings. But the sheet goes around in only one of them, and faintly.

## How realistic is this?

| Reasonably realistic | Not realistic yet |
| --- | --- |
| Irregular firing, about 4 spikes per second | The groups are chosen by hand and don't form by themselves |
| Cells that differ in how easily they fire | Slow connections (NMDA receptors) stronger than is likely in cortex |
| Random local wiring; half of all signals fail | About 220 inputs per cell instead of thousands |
| Learning by spike timing, cells that tire | Activation at 100-200 spikes per second, and a learning rule switched to stronger weakening for the laps |

**A delicate recipe wouldn't survive in nature.** What a brain does must work although cells, connections and inputs differ and change all the time. So
from now on a result only counts if it also holds when its settings are changed moderately ([the plan](notes.md#the-plan)).

## Where this stands

| Step | |
| --- | --- |
| Groups form by training and hold briefly | works |
| Groups take turns by themselves | works in most sheets |
| One group calls the next, when it is woken | works |
| A loop that runs by itself, set by hand | nearly |
| A loop that runs by itself, learned | not yet |
| The call and the loop with weights 20% off | works; for the loop, mostly |
| Learning with changed settings | delicate |

## What was tried next: a rest

![The lesson with a rest](figures/explained-rest.png)

Before the order is taught, the groups take clear turns. Afterwards they no longer do, and one group gets ahead. So a rest was added, in which only two slow
rules work that bring every cell back toward its usual rate, a little as is thought to happen in sleep.

It did half of what was hoped. The groups became equal, and **all 12 sheets then went the way they were trained**, in three wirings and both directions. But
the waves were only a few spikes per second high, and no group had a turn. Evening the groups out also calmed them down.

## What is delicate, and what isn't

With all excitation, or all inhibition, made 20% stronger or weaker after learning:

- **A still calls the right group**, 98 of 100 times, and never the wrong one.
- **The loop set by hand still goes the trained way** in all four cases, though in one of them fewer than half of the single steps do.

So the behaviors are fairly sturdy once the connections are there. **What is delicate is learning them**: a little too much training merges the groups, a
little too much weakening destroys them. In a brain that wouldn't do.

## What comes next

The first guess was that each cell has too few inputs, each too strong, so that chance matters too much. That was tested and is wrong: with twice as many inputs, half
as strong, the groups merge sooner.

The larger question is whether separate groups are the right idea at all. In a complex system a state doesn't need its own cells. It can be a pattern the
whole sheet comes back to, more or less, with the timing of the spikes as a part of it. The loop of three groups is therefore set aside, and the work goes on
with [patterns as orbits](notes.md#patterns-as-orbits).
