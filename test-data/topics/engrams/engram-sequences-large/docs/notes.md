# Engrams: sequences, larger assemblies

**Do larger assemblies complete a partial cue, and carry a sequence further?** The networks of `engram-sequences` with
120 cells per assembly instead of 80.

This project was split from [`engram-ei`](../../engram-ei/docs/notes.md), where the design, the measurements and the
figures are: see [Phase 1](../../engram-ei/docs/notes.md#phase-1-honest-measures).

## What was found

Measured on six seeds: larger assemblies complete, and giving each one its own inhibition about doubles C's extra answer
to the second pulse, at some cost to completion.

## Networks

| Network | What it is |
| --- | --- |
| `step9-big` | **120-cell assemblies.** `step9-byname` with 120 cells per assembly instead of 80. A partial cue reaches each uncued cell through more partners, so it completes the assembly: the uncued half fires 28 Hz more after a half cue. |
| `step9-big-disinh` | **120 cells with an inhibitory engram.** `step9-big` with each assembly's own inhibitory cells and their switch. C's extra answer to the second pulse about doubles; completion is lower. |

## Input files

- **seq-replay:** as in `engram-sequences`, with A = exc-0 to exc-119, B = exc-120 to exc-239 and C = exc-240 to
  exc-359.

They are written by `../engram-ei/code/make_all_inputs.sh`; change `make_inputs.py` there rather than the files.

## Run from the command line

The networks in `command-line/` aren't listed in the project, because they need trained weights or inputs of their own.
Make the inputs with `../engram-ei/code/make_inputs.py` and the settings below (`OUT=DIR` writes them into another
folder).

| Network | Needs |
| --- | --- |
| `step9-big-relay` | test runs only, on `step9-big-disinh`'s trained weights |
