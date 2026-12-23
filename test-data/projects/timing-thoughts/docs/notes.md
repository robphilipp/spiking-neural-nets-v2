# Timing thoughts

In [thought-attractors](../../thought-attractors/docs/notes.md), a thought is *which cluster fires*: a rate code. Its
spike timing carries nothing about the thought: every cluster has the same fast E-I rhythm (see "Is there timing in a
thought?" there). This project builds the opposite. The same cells take part in every thought, at the same rate, and
the thoughts differ only in the **order and timing** of the volleys.

## Design

![The network: 12 groups, three thoughts (orders)](figures/network.png)

- **Groups.** 12 groups of 20 excitatory cells (g0-g11), and a pool of 20 inhibitory cells.
- **Thoughts.** 3 thoughts. Each is a cycle through all 12 groups in its own order:

  | Thought | Order |
  | --- | --- |
  | t0 | 0 1 2 3 4 5 6 7 8 9 10 11 |
  | t1 | 8 7 3 2 11 1 0 6 5 10 9 4 |
  | t2 | 2 8 3 7 0 11 6 10 5 9 1 4 |

- **Second-order chain.** In each thought, group c gets the group before it (b) with an 8 ms delay (a *hop*), and
  the group two before it (a) with a 17.2 ms delay (a *skip*: two hops plus the time to fire). Either input alone is
  too weak to fire c (0.9 mV per cell, 20 cells); together they fire it. So **the last two volleys decide what fires
  next.** This is a polychronous chain ([Izhikevich 2006](https://www.doi.org/10.1162/089976606775093882)): spikes
  from different times arrive together because the delays differ. A plain synfire chain
  ([Diesmann et al. 1999](https://www.doi.org/10.1038/990101)) would not work here. Its next group depends only on
  the last volley, so all three thoughts would branch from every group.
- **Choosing the orders.** Two conditions:
  - no two thoughts share a consecutive pair, or a pair two apart;
  - for every consecutive pair (a, b) of every thought, exactly one group in the network gets both b's hop and a's
    skip: the true successor.

  A seeded hill climb finds such orders (`orders()` in `code/make_network.py`). 12 groups fit 3 thoughts. 4
  thoughts needed 20 groups (16 failed).
- **One thought at a time: the veto.** Every volley fires the inhibitory pool about 1 ms later. Its inhibition
  stops any other volley for the next few ms but has faded by the next hop.
- **Pulling cells below −75 mV.** The excitatory cells' inhibitory reversal is −90 mV. At −75 mV, inhibition
  could pull a cell only 10 mV below rest, and a coincidence (about 25 mV) fires the cell anyway, so no inhibitory
  weight made any difference (tried 0.5-30 mV).
- **Inputs as currents.** The hop and skip inputs are 2 ms currents, not instant jumps. With instant jumps every
  cell crosses threshold at the moment an input arrives. A *fork* (a group that follows the running volley in
  another thought, driven by one input plus noise) then fires at exactly the same time as the true successor. The
  veto can't separate a tie: both chains run on, the doubled activity breaks the next step, and the thought dies.
  With currents, a cell driven harder crosses sooner. The true successor (two inputs) normally fires first and
  vetoes the fork.
- **No firing twice.** A threshold rise after each spike (30 mV, 20 ms) stops a group from firing twice in a row.
- **Hop time.** 8 ms delay plus about 1.2 ms to fire, so a cycle is about 110 ms. Every cell fires once a cycle,
  about 9 Hz, whatever the thought.

## Results

### A thought runs until stopped, and only its timing names it

The `launch` input starts each thought in turn: two of its groups are kicked one hop apart, and a kick to the
inhibitory pool stops it after 1.5 s. Separately, t1 launched alone ran a full 30 s on seeds 1 and 2, cycle after cycle, unchanged.

Two decoders were run on each 50 ms bin of a thought (`code/rate_vs_timing.py`):

- **Timing decoder:** find volleys (half a group within 6 ms). Two volleys one hop apart name the thought that has
  them consecutive. It needs no training.
- **Rate decoder:** spikes per group in the bin, then nearest centroid (trained on half the bins of each thought,
  tested on the other half).

| Seed | Launches that ran | Timing decoder | Rate decoder (chance 0.33) |
| --- | --- | --- | --- |
| 1 | 3/3 | 1.00 | 0.33 |
| 2 | 3/3 | 1.00 | 0.28 |
| 3 | 3/3 | 1.00 | 0.33 |

The rate decoder is at chance with 50 ms or 220 ms bins. With 100 ms bins it scored *below* chance (0.06). That is
aliasing, not information: a 100 ms bin is a little shorter than a cycle, so its counts depend on where in the cycle
it starts. Over 1 s, every group fires 9-10 times per cell under every thought.

![One cycle of each thought: same cells, same rates, different order](figures/orders.png)

### Switching by noise: works, but unevenly

In `wander`, t0 is launched and the background is raised from 0.3 to 0.5 mV. At each hop the running volley also
reaches two forks (its successors in the other thoughts), one input each. Now and then noise lets a fork cross
first. It vetoes the true successor, and together with the last volley it forms a pair of the other thought, which
runs on. The thought has switched, with no input.

Five seeds, 60 s each:

| Seed | Transitions | Time in t0 / t1 / t2 (s) | Time in a named thought |
| --- | --- | --- | --- |
| 1 | 4 | 0.2 / 52.3 / 6.7 | 100% |
| 2 | 7 | 0.3 / 0.0 / 58.7 | 99% |
| 3 | 10 | 5.2 / 48.5 / 4.0 | 97% |
| 4 | 1 | 0.8 / 50.5 / 0.0 | 86% |
| 5 | 6 | 3.9 / 48.5 / 6.6 | 99% |

![wander, seed 3](figures/wander.png)

What this shows:

- **Activity never died** in 300 s, which instant jumps could not manage.
- **A switch is not clean.** Seed 3 holds t0 for 5 s, then spends about 1.5 s in fragments (a few tens of ms of t0,
  t1 or t2), then holds t2 for 3.9 s, then t1 for the remaining 48 s. The median *segment* is 18 ms because of
  these fragments: the long holds are rare and the fragments many.
- **One thought becomes a sink.** t1 on four seeds, t2 on one. How easily a thought is left depends on which forks
  its pairs give and whether they collide with its own next groups, so the specific orders matter.
- **Relabelling doesn't fix the sink.** An attempt to remove the sink by structure (`SYMMETRIC=1`: t1 and t2 are
  t0 with every group shifted by 4 and 8, so the wiring treats every thought alike) brought deaths back (some seeds
  went silent after 0.7-18 s). The ties came back in another form.
- **The noise window is narrow.** At 0.3-0.4 mV nothing switches. At 0.6-0.7 mV runs start to die or shatter into
  fragments. At 0.8 mV no thought holds.

### What didn't work, in order

1. **Long threshold rise (60 mV, 25 ms), no competition.** Thoughts run, and noise never starts another. A cue (a
   kick to a group one hop after a chosen volley, so it forms a pair of another thought) killed both thoughts or
   was ignored: in none of 240 trials (offsets -10 to 40 ms) did it switch. The new thought needs a group the old one just fired, and the
   reverse, so both chains block each other.
2. **Short threshold rise (30 mV, 5 ms).** Noise starts new thoughts by itself, but they add up until every thought
   runs at once.
3. **Global inhibition, fast or slow (30 ms).** It is bistable: either everything runs away or everything dies,
   with no weight that keeps one chain. A chain is all-or-none, so inhibition can't select among chains by graded
   strength.
4. **Fast veto with instant synapses.** One chain at a time, but forks tie with the true successor, and ties
   kill. Cued switching at offsets 4-25 ms after the chosen volley succeeded in only 0-6 of 24 trials per offset,
   with many deaths.

The current design (veto plus 2 ms currents) is the first where thoughts survive noise and still switch.

## Running it

```
python3 code/make_network.py .                 # network.boo, launch and wander inputs (env overrides: W_HOP=0.8 ...)
spikes run network.boo --inputs launch.inputs.toml --for 7s --seed 1 --record runs/launch
python3 code/thoughts.py runs/launch           # thought per 250 ms bin; --volleys, --segments
python3 code/rate_vs_timing.py runs/launch     # rate decoder vs timing decoder
python3 code/plot_runs.py runs/launch runs/wander docs/figures
python3 code/plot_network.py                   # docs/figures/network.png
```

## Next steps

1. **Even switching.** Find why one thought becomes a sink. Count, for each thought, the forks whose next group is
   still recovering from the running thought. Then choose orders by that measure, alongside the clash count.
2. **Clean switches.** The 1-2 s of fragments is a contest between chains decided by collisions. A slightly longer
   veto, or a slow inhibition that grows while several fragments run, may settle it faster.
3. **Cues that depend on timing.** Kick a fork group about 2 ms before the true successor is due. In principle only
   that moment switches the thought, and the same kick at another moment does nothing. With 2 ms currents this
   should now work; the earlier trials used instant jumps.
4. **More thoughts.** 20 groups fit 4 thoughts. Find how the count of thoughts grows with groups under the clash
   rule.
5. **Learning the orders.** Learn the delays or weights with STDP from replayed sequences, instead of writing them.

## References

- Izhikevich, E. M. (2006). Polychronization: computation with spikes. *Neural Computation* 18(2), 245-282.
  [doi:10.1162/089976606775093882](https://www.doi.org/10.1162/089976606775093882)
- Diesmann, M., Gewaltig, M.-O. & Aertsen, A. (1999). Stable propagation of synchronous spiking in cortical neural
  networks. *Nature* 402, 529-533. [doi:10.1038/990101](https://www.doi.org/10.1038/990101)
- Hayon, G., Abeles, M. & Lehmann, D. (2005). A model for representing the dynamics of a system of synfire chains.
  *Journal of Computational Neuroscience* 18(1), 41-53.
  [doi:10.1007/s10827-005-5479-1](https://doi.org/10.1007/s10827-005-5479-1). Interacting chains whose waves lock
  and compete: a reduced model of the contest between chains seen here.

Bibliographic details were checked against publisher and index pages; the papers' full texts were not reread for
this note.
