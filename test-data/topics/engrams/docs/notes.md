# Engrams: memories in groups of neurons

An engram is the trace a memory leaves: a group of neurons whose connections were strengthened together, so that part of
the group brings back the rest. These projects build engrams in two ways.

## With a teacher

Inputs are letters and digits on a small retina, and a teacher picks which neurons hold each symbol.

- [engrams](../engrams/docs/notes.md): six symbols, each with its own group of 8 neurons.
- [engrams-learning-off-neuromodulator](../engrams-learning-off-neuromodulator/docs/notes.md): the same, but a
  neuromodulator stops learning when training ends.
- [engram-soft-stdp](../engram-soft-stdp/docs/notes.md): the same, with a learning rule that can stay on and drifts much less.
- [engram-assemblies](../engram-assemblies/docs/notes.md): 16 symbols in 64 neurons, because assemblies share neurons.

## Without a teacher

A large, randomly wired, balanced network of excitatory and inhibitory neurons, in which assemblies form by themselves.
The notes, figures and scripts for all of these are in `engram-ei`.

- [engram-ei](../engram-ei/docs/notes.md): forming assemblies, recalling them, linking them, and continual learning.
- [engram-core](../engram-core/docs/notes.md): the same network rebuilt on the engine's newer models, always learning.
- [engram-working-memory](../engram-working-memory/docs/notes.md): holding what was just cued for a few seconds.
- [engram-sequences-compressed](../engram-sequences-compressed/docs/notes.md): learning an order shown 30 ms per element.
- [engram-sequences](../engram-sequences/docs/notes.md): replaying a learned order, one element per pulse.
- [engram-sequences-large](../engram-sequences-large/docs/notes.md): the same with larger assemblies.

## Where to start

`engrams` is the smallest and easiest to follow. For the network without a teacher, start with `engram-ei`, and read its
notes together with [realism.md](../engram-ei/docs/realism.md), which says how realistic each step is.
