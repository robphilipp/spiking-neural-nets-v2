# Engrams: the rebuilt core

**The learning-and-recall network of `engram-ei`, rebuilt on the engine's newer models: learning is always on, with no
gate.** The assemblies' strength comes from synaptic normalization, not a weight cap.

This project was split from [`engram-ei`](../../engram-ei/docs/notes.md), where the design, the measurements and the
figures are: see [Phase 4](../../engram-ei/docs/notes.md#phase-4-the-core-rebuilt-on-the-principled-models).

## What was found

Recall is two to eight times stronger than in the gated network, depending on the test, and an assembly that shares no
cells stays separate for 10 minutes. Two assemblies that share a quarter of their cells don't stay apart, because
learning never stops.

## Networks

| Network | What it is |
| --- | --- |
| `core` | **Rebuilt core.** The step 1 network on the principled models: cortical defaults, reversal potentials, the triplet rule with normalization, and `istdp`. Learning is always on and there is no gate. |

## Input files

- **core-encode-and-recall:** encode assembly A (exc-0 to exc-79), then cue 10-80% of it.
- **core-three-assemblies:** encode A, B and C, then cue each. B and C share 20 cells.
- **core-continual-310, core-continual-610:** the three assemblies, then background, then the cues, over 310 s or 610 s.
