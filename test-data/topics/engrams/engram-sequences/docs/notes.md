# Engrams: sequences, clocked

**After learning the order A, B, C, does a cue to A replay the rest, one element per pulse?** Eleven networks trained
with the elements 130 ms apart, matching the sequence layer's 100 ms delay.

This project was split from [`engram-ei`](../../engram-ei/docs/notes.md), where the design, the measurements and the
figures are: see [Steps
9b-9f](../../engram-ei/docs/notes.md#step-9b-completion-amplification-timing-competition-interruption).

## What was found

B answers the first pulse after a cue to A, on every seed. The second step, to C, is weak: each element passes on only
part of its drive. Denser assemblies and more inhibition add up (`step9-clock-combo`). The chain replays only at the
timing it was trained with.

## Networks

| Network | What it is |
| --- | --- |
| `step9-clock` | **Clocked chain.** The sequence layer has a 100 ms delay, the same as the period of the readout pulses, so each element hands over to the next one pulse later. After a cue to A, B answers the next pulse; the step to C is faint. |
| `step9-clock-combo` | **Denser assemblies and more inhibition.** `step9-dense` and `step9-inh` together: the best replay of the 80-cell networks wired in the usual way. |
| `step9-inh` | **More inhibition.** The clocked chain plus a second, fixed set of I->E synapses. The control for `step9-anti`. |
| `step9-anti` | **Anti-Hebbian inhibition.** The clocked chain plus I->E synapses that strengthen onto cells that have just fired and fade back over 3 s, which hold a recently active cell down. |
| `step9-dense` | **Denser assemblies.** The clocked chain with extra connections within each assembly (probability 0.2, capped at 0.3 mV), so each cell has about 24 partners instead of 8. |
| `step9-denser` | **Still denser assemblies.** `step9-byname` with the extra connections at probability 0.4 instead of 0.2. More partners complete a partial cue better. |
| `step9-pools` | **Competing pools.** The clocked chain plus 20 inh cells per assembly, driven by it and inhibiting the other two: a winner-take-all between elements, wired by hand. |
| `step9-nmda` | **NMDA-like assemblies.** `step9-clock-combo` whose extra connections within each assembly carry a slow, voltage-gated current, so that completion could act as a threshold. As tried, they are too weak. |
| `step9-byname` | **Wired by name.** `step9-clock-combo` with `wiring=by_name`: neurons can be added later and trained weights still load. The reference for the networks that add cells. |
| `step9-disinh` | **Inhibitory engram.** `step9-byname` plus, for each assembly, its own inhibitory cells (inhA to inhC) and a switch that silences them when the assembly starts to fire (disA to disC). The network is quieter, but the chain no stronger. |
| `step9-relay-learned` | **Learned relay.** `step9-disinh` plus connections from every exc cell to the switches, learned with the sequence layer's rule. The first link is learned weakly and the second not at all. |

## Input files

- **seq-replay:** encode A, B and C; test; show the sequence 100 times; test again. Each test is a 30 ms cue to one
  assembly, or none, then 6 weak pulses to every exc cell, 100 ms apart.

They are written by `../engram-ei/code/make_all_inputs.sh`; change `make_inputs.py` there rather than the files.

## Run from the command line

The networks in `command-line/` aren't listed in the project, because they need trained weights or inputs of their own.
Make the inputs with `../engram-ei/code/make_inputs.py` and the settings below (`OUT=DIR` writes them into another
folder).

| Network | Needs |
| --- | --- |
| `step9-clock-gain` | test runs only, on `step9-clock`'s trained weights (`--load-weights`) |
| `step9-relay` | test runs only, on `step9-disinh`'s trained weights |
| `step9-wm` | clocked inputs plus a `freezer` source firing throughout; tests made with `SEQ_WM=1` |
