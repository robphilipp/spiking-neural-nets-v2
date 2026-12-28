# What can be pruned

Status: **findings, nothing changed yet**, 2026-12-28. Part of [the plan for a billion neurons](README.md), but it
helps today's networks first.

**In short:** most of the work of a calm sheet isn't the network at all. It is the random input from outside.

## 1. The outside input: 88% of all events

Each cell of the sheet gets 2,300 to 4,400 tiny random events per second, which stand for the rest of the brain. Each
is handled like a spike. For `h6-a` left alone, per simulated second:

| Events | |
| --- | --- |
| From outside | 13.5 million |
| Between the cells of the sheet | 1.9 million |

**So many small events are, in effect, a steady push plus noise.** Both can be computed directly, without any events.
Our cells already have exact noise of this kind (`membrane_noise`). What was missing is the push, and a check whether
the noise crossed the threshold between two events.

A prototype outside the repository did this for `h6-a`:

| | As now | Push and noise |
| --- | --- | --- |
| Computing for 6 s alone, mean of three wirings | 51.7 s | **10.3 s** |
| Excitatory cells | 1.52 Hz | 1.53 Hz |
| Inhibitory cells | 2.90 Hz | 2.75 Hz |
| Irregularity (LV) | 0.67 | 0.65 |
| How much cells fire together (Fano factor, 5 ms) | 1.86 | 2.15 |
| Computing for the lessons and cues, 48 s | 444 s | **187 s** |

It learns and replays its shapes about as well: see the table below.

- **The results are alike, not the same.** Single spikes differ, as with another random seed. Inhibitory cells fire 5%
  less, and cells fire together slightly more. Part of that is probably because a push has no steps, and can be
  corrected.
- **In a seizure it gains little.** There nearly all events come from the sheet itself.
- It would be a new kind of input that a network asks for. Existing input files stay as they are.

## 2. Mechanisms in `h6-a`: which ones does its replay need?

`h6-a` went through its lessons and cues (`lessons`) again with one mechanism removed at a time. Extra spikes per cell
in the 300 ms after a cue at the start of a shape, one to four places on. A cue at the end of a shape got hardly any
answer in all of these runs (at most 0.9).

| | Wiring | Shape P | Shape Q |
| --- | --- | --- | --- |
| As it is | 1 | 11.8, 3.9, 2.5, 3.0 | 8.2, 2.3, 1.2, 1.5 |
| | 12 | 14.8, 4.9, 2.7, 3.2 | 9.0, 2.6, 1.4, 1.3 |
| Outside input as push and noise | 1 | 12.7, 4.2, 2.4, 3.2 | 9.2, 2.8, 1.6, 1.5 |
| | 12 | 12.2, 4.0, 2.2, 2.9 | 9.8, 2.9, 1.5, 1.8 |
| Without `scaling` | 1 | 14.3, 4.9, 2.8, 3.1 | 9.9, 2.6, 1.3, 1.4 |
| | 12 | 15.3, 5.3, 2.9, 3.2 | 9.2, 2.7, 1.2, 1.2 |
| Without `homeostasis` | 1 | 10.9, 3.5, 2.1, 2.2 | 7.2, 1.6, 1.0, 1.3 |
| | 12 | 8.1, 2.3, 1.4, 1.2 | 7.3, 1.8, 0.9, 1.2 |
| Without the brake on learning (`homeostatic_rate`) | 1 and 12 | runs away to 55 Hz in the lessons | |

Three mechanisms push each cell toward the same rate: `scaling`, inhibitory learning (`istdp`) and `homeostasis`. The
time each takes, in a state like a seizure (all excitatory cells near 170 Hz; one run each, so give or take 3%):

| Removed | Computing time | Verdict |
| --- | --- | --- |
| `scaling` | -8% | **Can probably go.** With its 300 s it hardly acts within a run of a minute, and the replay is as good without. Not tested: the shapes coming back by themselves, and other settings |
| `homeostasis` | -1% | Keep. The replay is weaker without it in both wirings, and in the search sheets with changed settings fell silent without it |
| `istdp` | -3% | Keep. Not tested here |
| The brake | 0% | Keep: it prevents the runaway above |
| Spike-timing learning between excitatory cells | -4% | Keep: it is what learns |
| Slow currents (NMDA) | -11% | Keep. Groups didn't hold without them |
| All learning (`--freeze-plasticity`) | -18% | Worth using whenever a trained sheet is only tested |

**So nothing else is a big saving.** The other large part is overhead per event: sorting events by time and fetching
cells and connections from memory. That is phase 4 of [the plan](README.md#phases).

## 3. Features that no network uses

Of the 64 network files in both projects, none uses these:

| Feature | Why it was added | Suggestion |
| --- | --- | --- |
| `stdp_mu` learning rule | The model review of 2026-12-18 | Remove. The cortex networks use the triplet rule instead |
| A voltage gate of one's own (`half_activation`, `slope`) | Slow currents, before the magnesium block | Remove. All use `magnesium` |
| `bistable_resonator` | The four cell types of the first plan | Your choice. Never tried |
| `monostable_resonator` | The same | Keep. Tried once as inhibitory cells without a clear gain, but the notes of `cortex-sheet` want to try it again |

**Removing them saves code, not time:** a feature that is switched off costs almost nothing in a run.

**But some cost memory.** 16 of the 48 bytes that each connection stores are for features the cortex networks don't
use: decay toward an earlier weight, three-factor learning, and the older spike-timing rules. Stored only where
needed, a connection takes 56 bytes instead of 72 in all. The old example networks do use them, so they should move,
not go.

## 4. Tried, no gain

The engine works out the same exponentials several times per event. Computing each once gave exactly the same spikes,
but less than 3% in time, which is no more than the noise of the measurement. Not worth a change.

## Suggested order

1. The outside input as push and noise, as an option, with the small difference in inhibitory rates corrected.
2. `scaling` out of the next search, checked with the shapes that come back by themselves.
3. Remove `stdp_mu` and the custom gate.
4. Memory together with phase 3 of [the plan](README.md#phases).
