# Engrams: working memory

**Can a network hold what it was just cued with, for a few seconds?** Five answers on `engram-ei`'s network, from
holding by firing to a silent trace in fast synapses.

This project was split from [`engram-ei`](../../engram-ei/docs/notes.md), where the design, the measurements and the
figures are: see [Step 8](../../engram-ei/docs/notes.md#step-8-working-memory).

## What was found

Holding by firing fails: assemblies strong enough to latch also bind together. Facilitation fails too: background firing
keeps every synapse facilitated. What works is a fast E->E layer that learns only just after a cue, inhibition that
makes the assemblies compete, and a signal that wipes both between trials (`step8-forget`).

## Networks

| Network | What it is |
| --- | --- |
| `step8-forget` | **Gated, with forgetting (the best).** `step8-gated` plus a forgetter neuron that wipes the fast and anti-Hebbian layers between trials, so the trace can last longer (16 s). The cued assembly answers the readout 1.5-2 times as much as the other, 4 s after the cue. |
| `step8-gated` | **Gated trace.** A fast E->E layer that learns only for 1 s from each cue (the freezer neuron is quiet then) and fades over 4 s, plus anti-Hebbian inhibition, so the assemblies compete. |
| `step8-silent` | **Facilitation.** Short-term facilitation on E->E: an assembly that has just fired should transmit better for about a second. Background firing keeps every synapse partly facilitated, so the cued one hardly stands out. |
| `step8-persistent` | **Persistent firing.** A higher cap on E->E and faster STDP, so an assembly could latch on and keep firing. A is still active while B is encoded, and the two bind. |
| `step8-hold` | **Persistent firing, by a gain.** A holder neuron turns up recurrent excitation through the trials, so that learned assemblies act like stronger ones. It lifts all of them together: not a memory of the cue. |

## Input files

- **wm-hold:** cue A or B, then a weak readout pulse to every exc cell 0.5-4 s later.
- **wm-distractor:** the other assembly is shown between the cue and the readout.
- **wm-capacity:** three cues, then the readout.

They are written by `../engram-ei/code/make_all_inputs.sh`; change `make_inputs.py` there rather than the files.

## One set of inputs for all five

In `engram-ei`, each network had its own version of the input files, driving only the control neurons it has. Here the
files drive them all (the holder, the freezer and the forgetter, plus a pulse to every inh cell between trials), and
each network has all three neurons. The ones it doesn't use release and reach nothing, but adding them and the extra
sources changes the random draws, so the networks were run again: `wm-hold`, 125 s, seeds 1-3, each network with its
own inputs and with the shared ones, on the same engine (2026-12-24).

| Network | Inputs | Cued | Other | Cued answers more | After no cue |
| --- | --- | --- | --- | --- | --- |
| `step8-forget` | own | 1.90 | 1.10 | 24 of 24 | 0.95 |
| | shared | 1.80 | 1.09 | 24 of 24 | 1.06 |
| `step8-gated` | own | 1.68 | 1.13 | 23 of 24 | 1.02 |
| | shared | 1.73 | 1.14 | 22 of 24 | 1.04 |
| `step8-silent` | own | 0.86 | 0.78 | 15 of 24 | 0.77 |
| | shared | 0.91 | 0.78 | 19 of 24 | 0.77 |
| `step8-persistent` | own | 4.87 | 4.86 | 11 of 24 | 4.33 |
| | shared | 5.33 | 5.31 | 12 of 24 | 5.61 |
| `step8-hold` | own | 2.81 | 2.85 | 10 of 24 | 2.54 |
| | shared | 2.80 | 2.81 | 11 of 24 | 2.89 |

(Answers: spikes per cell from the readout's start to 50 ms after its end, over all delays.) Each network does what it
did before. `wm-distractor` and `wm-capacity` weren't run again. For `wm-capacity`, step 8 opened `step8-gated`'s
learning window for 500 ms from each cue; the shared file opens it for 1 s, so its cues can bind more.

## Run from the command line

The networks in `command-line/` aren't listed in the project, because they need trained weights or inputs of their own.
Make the inputs with `../engram-ei/code/make_inputs.py` and the settings below (`OUT=DIR` writes them into another
folder).

| Network | Needs |
| --- | --- |
| `step8-fast` | `WM_LEARN_TRIALS=1`: learning stays on through the trials |
| `step8-compete` | `WM_LEARN_TRIALS=1`, as `step8-fast` |
