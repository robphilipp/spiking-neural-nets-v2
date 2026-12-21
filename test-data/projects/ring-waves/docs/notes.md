# Ring waves: attractors that move

The [ring attractor](../../ring-attractor/docs/notes.md) holds still: each of its stable states is one pool of
cells firing steadily. This project asks for attractors in the *dynamics*: stable spiking **patterns** in time, the
same cells taking part in each, in a different order, with inputs that move the network from one pattern to another.
Like the [evenly spaced ring](../../ring-even-spaced/network.boo), it is a ring of groups that passes a volley from
one group to the next. Unlike it, each group excites both of its neighbours, so a volley could go either way, and
which way it goes is up to the pattern.

Contents: [Summary](#summary) · [The network](#the-network) · [Why a wave keeps its direction](#why-a-wave-keeps-its-direction) ·
[The patterns](#the-patterns) · [Moving between them](#moving-between-them) · [Are they attractors?](#are-they-attractors) ·
[Tuning](#tuning) · [Limits](#limits) · [Files](#files) · [How it was measured](#how-it-was-measured)

## Summary

![Runs](figures/runs.png)

*Top: the pattern in each 250 ms of the three input files (seed 1, decoded by `code/waves.py`). Below: 300 ms of
every excitatory cell's spikes, group 0 at the bottom. Middle row: the four moving patterns, from the switch run.
Bottom row: transitions, with the input marked.*

- **Five stable states:**
  - one wave going clockwise (**cw**: each cell fires once every 102 ms);
  - one wave going counter-clockwise (**ccw**: the same cells in the opposite order);
  - two waves half a ring apart, either way (**cw2**, **ccw2**: every 51 ms);
  - the quiet ring.

  Each of the four moving patterns runs on its own, with no input but the background: one wave and two waves both
  ran for 60 s unchanged (seeds 1 and 2).
- **Inputs move the ring between them.**
  - A **launch** (a kick to one group while the group behind it is held down) starts a single wave in one
    direction.
  - A **stop** (a kick to the inhibitory pool) ends every wave.
  - A **switch** to any pattern is a stop followed by the pattern's launches. It takes about 300 ms.
- **Waves behave like particles.** Two going opposite ways can't pass: where they meet, both die. So a launch in the
  other direction turns one wave into none, and two into one.
- **The patterns are attractors.**
  - A kick to the quiet ring starts two waves, which die where they meet: the ring goes quiet again.
  - A kick ahead of a running wave moves it on half a turn, but its direction stays the same.
  - A noise burst that raises the mean drive 2.6-fold leaves the wave going (with stronger noise it can die or split).
- **Reliable.** All of this holds on seeds 1–5 and on two shards.

## The network

Written by `code/make_network.py` (every parameter is a constant at its top, with environment overrides).
- **12 groups** (`g0`–`g11`) of 20 excitatory cells, around a ring.
- **Neighbours:** every cell of a group excites every cell of both neighbouring groups (1.5 mV at rest), with an
  8 ms synaptic delay. One group's volley fires the next group, so the wave moves one group every 8.5 ms and goes
  round in 102 ms (about 10 Hz).
- **Within a group:** weak excitation (0.3 mV), which tightens a volley.
- **The tail:** each spike raises the cell's threshold by 60 mV, and the rise fades with a 25 ms time constant
  (`threshold_adaptation`). This is spike-frequency adaptation, as from an after-hyperpolarization current.
- **A shared inhibitory pool** (`inh`, 40 cells): every excitatory cell drives a random fifth of it, and it
  inhibits them all. A stop is a kick to it.
- **Local inhibitory cells** (`local0`–`local11`, 6 per group): only inputs drive them. Each inhibits its own group
  through a 20 ms current, which holds the group down during a launch.
- **The cell model:** cortical defaults, real potentials (rest −65 mV, threshold −50 mV) and reversal potentials,
  so excitation saturates as a cell depolarizes.
- **Background:** Poisson, 500 Hz × 0.5 mV onto every excitatory cell. That is about 5 mV of mean drive, a third
  of the way to threshold, so on its own it fires nothing.

## Why a wave keeps its direction

When group *k* fires, its volley reaches both neighbours 8 ms later.
- **The group ahead** last fired a whole turn ago (102 ms). Its threshold has recovered (60 · e^(−102/25) ≈ 1 mV),
  so it fires and the wave moves on.
- **The group behind** fired only two hops ago (17 ms). Its threshold is still about 30 mV up, more than the volley
  can make up, so it stays silent and the wave can't turn back.

So the direction is held by the pattern itself, in its own wake: no other population stores it. The same tail
explains the other behaviours.
- **Two waves going opposite ways** each arrive at the other's recently fired cells. Where they meet, both die.
- **Two waves going the same way, half a ring apart**, each reach cells that fired 51 ms before. Their thresholds
  are 9 mV up at most, so the waves pass and both survive.
- **A kick with both sides free** starts two waves, one each way. On the quiet ring they meet on the far side and
  die. Ahead of a running wave, the one going back meets the old wave and both die, while the other goes on.

## The patterns

On the switch run, away from the switches, every 250 ms bin decodes as the intended pattern on seeds 1–5. One wave gives 29–30 volleys per
bin, every step in one direction, with 1.0 waves. Two waves give 58–60 volleys and 2.0 waves. The turn takes
102.21–102.22 ms on seeds 1–3 (sd 0.01 ms within a run): the pattern is a stable limit cycle. In the close-ups, cw is
diagonal stripes rising through the groups, ccw falling ones, and cw2 and ccw2 twice as many.

## Moving between them

| Input file | Seeds 1–5 (and seed 1 on 2 shards) |
| --- | --- |
| switch: cw, then switch to ccw, cw2, ccw2, then stop | quiet → cw → ccw → cw2 → ccw2 → quiet, every time |
| collide: cw, ccw launched half a ring ahead; cw2, ccw launched between the waves | cw → quiet; cw2 → cw, every time |
| hold: kick on the quiet ring; cw; kick ahead; noise burst | quiet stays quiet; cw stays cw through both, every time |

Inputs into a ring that already has a wave only work if they land where the cells have recovered. A collide or a
kick that lands in a wave's wake does something else.
- A kick there can only send a new wave backwards, which meets the old one: both die.
- A launch's hold-down can also block the running wave's path.

So the collide and hold files time their inputs to the wave. The wave runs like clockwork, so the times are
computed from the launch (`when()` in `code/make_network.py`). Switching, on the other hand, starts with a stop, so
it works from any phase.

## Are they attractors?

Each pattern returns after a perturbation, as long as the perturbation is not too large:
- **The quiet ring:** a symmetric kick to one group starts a cw and a ccw wave, which annihilate on the far side
  about 50 ms later. The ring is quiet again.
- **A running wave, kicked half a ring ahead:** the wave jumps on half a turn and goes on clockwise, at the same speed.
  The perturbation changes the phase, which is free on a limit cycle, but not the pattern.
- **Noise:** a 1 s burst of 1000 Hz × 0.4 mV on every cell takes the mean drive to 2.6 times the background's.
  It adds stray volleys, but the wave goes on clockwise on seeds 1–5.

## Tuning

The tail has two jobs that pull against each other.
- **The group behind must not fire again** when the next group's volley comes back, two hops (about 17 ms) after
  its own spike. Otherwise a single launch echoes into two waves going the same way.
- **The tail must be nearly gone half a turn later** (51 ms). Otherwise two waves can't co-exist.

What was tried, on three seeds:

| Threshold rise | Fade | Result |
| --- | --- | --- |
| 40 mV | 40 ms | two waves died within half a turn |
| 40 mV | 20–25 ms | a single launch echoed into two waves (the launch group fired again 17 ms later) |
| 40 mV | 30 ms | single waves fine, two waves fail |
| 60 mV | 25 ms | everything works (chosen) |
| 80 mV | 20 ms | everything works |

## Limits

- **Stronger noise breaks it.** At 0.5–0.6 mV per event (an extra 10–12 mV of mean drive), a wave dies on some
  seeds and splits into two on others. At 1 mV the whole ring fires at once and then falls silent.
- **Inputs to a running wave depend on its phase** (see [Moving between them](#moving-between-them)). A network
  that could add or remove a wave from any phase would need a detector of where the wave is: for example, cells
  that fire only on a command *and* a nearby volley, like the ring attractor's shift cells.
- **Hand-wired, no learning.** The ring and its timing are built in. A next step could learn the neighbour
  connections from rehearsed sequences in either direction. The clock-robustness result for engram-ei shows why
  the delays would then have to be learned too, or spread over a range.
- **The tail is a big threshold rise.** 60 mV fading over 25 ms is strong. It acts like a relative refractory
  period, longer than most cortical cells have but within the range of an after-hyperpolarization. A slower wave
  (longer delays) would let it be smaller.

## Files

| File | What |
| --- | --- |
| `network.boo` | The ring (written by `code/make_network.py`) |
| `switch.inputs.toml` | quiet → cw → ccw → cw2 → ccw2 → quiet |
| `collide.inputs.toml` | cw → quiet by a counter-launch; cw2 → cw |
| `hold.inputs.toml` | a kick to the quiet ring, a kick ahead of a wave, a noise burst |
| `views/ring.view.toml` | Raster, rate per group, activity (10 ms bins), synchrony |
| `code/make_network.py` | Writes the network and the input files; every parameter at the top |
| `code/waves.py` | Decodes a recording: volleys, direction, number of waves, per bin |
| `code/plot_runs.py` | Draws `docs/figures/runs.png` |

## How it was measured

```
python3 code/make_network.py
spikes run network.boo --inputs switch.inputs.toml --for 9.5s --seed 1 --shards 1 --record runs/switch
python3 code/waves.py runs/switch            # per 250 ms bin; --volleys lists every volley
python3 code/plot_runs.py docs/figures/runs.png runs/switch runs/collide runs/hold
```

A **volley** is at least half of a group's cells firing within 6 ms. Its **direction** is +1 if the next volley in
a neighbouring group, 4–30 ms later, is in group k+1, and −1 if it is in group k−1. The **number of waves** is the
volleys per bin times the mean hop time, divided by the bin. A bin is a pattern (cw1, ccw2, …) when at least 80% of
its volleys step one way and none step the other way. It is `-` with no volleys, and `?` otherwise (transitions,
stray volleys).
