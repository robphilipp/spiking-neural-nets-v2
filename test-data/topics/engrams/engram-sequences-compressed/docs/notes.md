# Engrams: sequences, compressed

**Can the order of three assemblies be learned when they are shown back to back, 30 ms each, as in replay?**

This project was split from [`engram-ei`](../../engram-ei/docs/notes.md), where the design, the measurements and the
figures are: see [Step 9](../../engram-ei/docs/notes.md#step-9-sequences).

## What was found

The order is learned, on every seed: a cue drives the later assemblies and holds the earlier ones down. But it is an
association, not a replay in time, and with pulses C answers most whatever the cue. `engram-sequences` separates the
steps.

## Networks

| Network | What it is |
| --- | --- |
| `step9-seq` | **Sequence layer.** A second E->E layer whose rule (`stdp_seq`) strengthens only ordered firing. After training, a cue drives the later assemblies and holds the earlier ones down. |
| `step9-replay` | **With adaptation.** `step9-seq` plus adaptation: a burst lowers a cell's excitability for about 150 ms, so that pulses after a cue might ignite the next element. C answers every pulse most, whatever the cue. |
| `step9-slow` | **Slow current.** `step9-replay` with the sequence layer carried by a 100 ms current, like NMDA receptors, instead of a jump. Only short conduction delays. |
| `step9-combo` | **Slow current, denser assemblies, more inhibition.** `step9-slow` plus the two changes that help the clocked chain. Here they don't: it learns a weak A->B and a skip from A to C. |

## Input files

- **seq-learn:** encode A, B and C; cue each; show the sequence 100 times; cue each again.
- **seq-replay:** the same, but each test is a cue, or none, followed by 6 weak pulses to every exc cell, 100 ms apart.

They are written by `../engram-ei/code/make_all_inputs.sh`; change `make_inputs.py` there rather than the files.

## Run from the command line

The networks in `command-line/` aren't listed in the project, because they need trained weights or inputs of their own.
Make the inputs with `../engram-ei/code/make_inputs.py` and the settings below (`OUT=DIR` writes them into another
folder).

| Network | Needs |
| --- | --- |
| `step9-split` | `seq-learn` made with `SEQ_SPLIT=1`, which drives its `seqgate` neuron |
| `step9-combo-split` | `seq-replay` made with `SEQ_SPLIT=1` |
| `step9-slowgap` | `seq-replay` made with `SEQ_GAP_MS=70 SEQ_CUE_MS=30 SEQ_PULSE_OFFSET_MS=100 SEQ_PULSE_HZ=120` |
