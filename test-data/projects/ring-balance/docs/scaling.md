# Keeping quiet rings alive: synaptic scaling

Learning inhibition [stops runaway firing](notes.md#irregular-rings-and-strong-coupling), but it can't help a ring whose
coupling is too weak: it can only take inhibition away. Real neurons have a rule for that too. A cell that stays quiet for
long strengthens all its excitatory synapses (synaptic scaling; Turrigiano et al. 1998). The engine now has it, as `scaling`.

## Summary

- **With noise, scaling keeps every ring alive.** All 150 rings tested settle at two waves, from any starting strength and
  irregularity. With nothing adapting, 50 of them are silent and 49 run away.
- **The target rate sets the number of waves directly:** target divided by 4 Hz, the rate of one wave. This is simpler than
  the target of learning inhibition, which the cells don't reach.
- **Scaling sets the rate, inhibition sets how it is reached:** by strong excitation against strong inhibition, or by little of
  both.
- **When excitation also learns by spike timing, both rules are needed.** Scaling alone lets irregular rings run away, and
  inhibition alone leaves weak ones silent. With both, all 36 rings have 1.5 to 4 waves.
- **The reason is speed.** Scaling alone can restrain spike-timing learning only if it acts within about 10 s. In the brain it
  takes hours. Inhibition can be fast.
- **Balanced irregular rings carry real waves,** even at ±20° and mm. Runaway rings don't.
- **Without any input nothing wakes a silent ring:** weights change only when something happens.

## The rule

With the cell's firing rate $r$, its target $r_0$ and a time constant $T$, every scaled weight follows

$$
\frac{d \ln w}{dt} = \frac{1}{T} \left( 1 - \frac{r}{r_0} \right)
$$

The engine doesn't estimate the rate. Over a time $\Delta$ the weights grow by a factor $e^{\Delta/T}$, also in silence, and at
each spike of the cell they shrink by $e^{-1/(r_0 T)}$. That is exact, and balances at $r_0$ on average. All weights onto a
cell change by the same factor, so their ratios are kept.

Unless stated: $r_0 = 8$ Hz (two waves), $T = 100$ s, weights up to 6 mV, inhibition with target 13 Hz as in the
[notes](notes.md), and noise of 50 events of 1 mV per second and cell. "Waves" is the firing rate divided by 4.05 Hz.

## Every ring finds two waves

![Which rings live](figures/rescue.png)

Six rings for each square, 500 s, no learning by spike timing.

| What adapts | Silent | Runaway | Range of waves |
| --- | --- | --- | --- |
| Nothing (inhibition 0.5 mV) | 50 of 150 | 49 | 0-9.8 |
| Inhibition | 43 | 2 | 0-6.0 |
| Scaling | 0 | 0 | 1.6-2.4 |
| Both | 0 | 0 | 1.8-2.1 |

The excitatory weights end at about 2.4 mV with scaling and 2.8 mV with both, whether they started at 1 or 4 mV. The ring
forgets where it started.

**Are these waves?** In balanced rings the spikes of one column predict those of the next 30-70 ms later: a correlation of
0.96 in even rings, 0.7 at ±10 and 0.5 at ±20. In the other direction it is about 0. So the ring carries waves that run one
way, though more blurred the more irregular it is. In irregular runaway rings the correlation is mostly 0.1-0.3, and
nearly as high in the other direction (`docs/data/waves.txt`).

## Two rules, one cell

![Targets, a step in noise, and learning by spike timing](figures/scaling.png)

**Top left:** the number of waves follows the target of scaling on a line, with any inhibition. Scaling wins because it acts on
the rate itself. Learning inhibition balances timing, not rate.

**Top right:** inhibition then goes wherever its own rule sends it. The wake model says where: with $K$ waves it grows if its
target is below the balance point of $K$ waves (9, 12, 15 and 24 Hz for 1 to 4; see
[the notes](notes.md#where-inhibition-stops-changing)), and shrinks if it is above.

- **Target 18 Hz:** above the balance points of 1-3 waves, so inhibition vanishes there. With four waves it goes to its limit.
- **Target 10 Hz:** below those of 2-4 waves, so inhibition grows to its limit, or close to it.
- **Target 13 Hz:** the only one with a moderate level at two waves, 1.2-2.1 mV.

If the targets don't fit together, excitation grows to make up for the growing inhibition, and one of them ends at its limit. The rate
is still right. But the ring has lost one of its two controls, and the strong synapses are wasted effort.

**A step in noise** (bottom left): with both rules the ring overshoots less than with scaling alone (four waves instead of six), and
recovers fastest from the silence afterwards: two waves after about 100 s, against 130 s (scaling) and 170 s (inhibition).
The silence itself is deeper with scaling, because both kinds of synapses then have to adapt back.

**Speed of scaling:** from $T = 3$ to 300 s the mean stays at 1.9-2.1 waves. Slow scaling lets it swing more: a standard
deviation over time of 0.04 waves at 3 s, and 0.5 at 300 s. With learning inhibition the swings at 300 s are half as large
(`docs/data/scaled-speed.txt`).

## When excitation learns by spike timing

This is the realistic case: `stdp_soft` strengthens synapses whose spikes come before the cell's own, so a wave strengthens its
own path. Bottom right in the figure: 9 kinds of ring (starting at 1, 2.5 or 4 mV; jitter 0, ±10 or ±20), 4 rings each, 500 s.

| What else adapts | Silent | Runaway | 1.5-4 waves |
| --- | --- | --- | --- |
| Nothing | 12 of 36 | 4 | 8 |
| Inhibition | 12 | 0 | 12 |
| Scaling | 0 | 24 | 12 |
| Both | 0 | 0 | 36 |

Scaling fails here because learning by spike timing is faster. Every pair of spikes strengthens the synapses, and the more
the cells fire, the more pairs there are. With faster scaling and fixed inhibition (`docs/data/fast.txt`):

| $T$ | 1 s | 3 s | 10 s | 30 s | 100 s |
| --- | --- | --- | --- | --- | --- |
| Waves, 16 irregular rings | 1.9-2.0 | 1.9-2.2 | 1.7-3.6 | 6.1-8.4 | 8.7-9.2 |

Zenke et al. (2013) found the same in larger networks: such learning needs a homeostatic rule that acts within seconds to
minutes, much faster than the scaling seen in experiments. Here learning inhibition does that job, and slow scaling only has
to keep cells from falling silent.

**Two rules that got in the way.** The excitatory synapses of ring-realistic also have weight decay (100 s) and normalization
(10 s). Both pull weights toward their *starting* values, so they undo scaling. With them, rings starting at 1 mV stay silent
(24 of 24 with scaling on, `docs/data/learned.txt`). The table above is without them. Homeostatic rules can't simply be piled up: one that holds
the weights works against one that holds the rate.

## Limits

- **Speed:** 100 s stands for hours. The ratios matter here: spike-timing learning in seconds, inhibition in a minute,
  scaling slower. With all three slowed down the results may differ, because waves don't slow down with them.
- **Two waves, not two for sure:** scaling holds the mean rate. A target between whole numbers gives a mix over time.
- **The balance at 13 Hz was picked by hand,** from the scan in the notes. Nothing in the ring makes the two targets agree.
- **With both rules and spike-timing learning,** even rings still end with inhibition at its limit and three or four waves instead of two.
- **It needs noise,** or some other input. Real cortex always has some.
- **Shared fate:** scaling gives every cell the same rate. A network that stores something in which cells fire would need
  room for differences.

## Reproducing

```
python3 code/balance.py PART > docs/data/PART.txt    # rescue, agree, scaled_steps, scaled_speed, waves, learned, freed, fast
python3 code/plots.py rescue scaling
```

Files of parts with an underscore have a hyphen instead (`scaled-steps.txt`). `rescue` and `learned` take about six minutes, `agree`
four, the others one or two.

## References

- Turrigiano, Leslie, Desai, Rutherford & Nelson (1998), *Activity-dependent scaling of quantal amplitude in neocortical
  neurons*, Nature 391:892-896.
- Zenke, Hennequin & Gerstner (2013), *Synaptic plasticity in neural networks needs homeostasis with a fast rate detector*,
  PLoS Computational Biology 9:e1003330.
