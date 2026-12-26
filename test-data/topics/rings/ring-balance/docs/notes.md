# Rings that balance themselves

The rings of [ring-inhibition](../../ring-inhibition/docs/notes.md), but their inhibitory synapses learn. There, the
strength of inhibition decided how many waves a ring keeps, and someone had to choose it. Can a ring find it by itself?

## Summary

- **Yes, if there is background noise.** The ring then settles at the same number of waves whether it starts with one or with
  seven. The rule's target rate sets the number: about 1.3 waves at 10 Hz, two at 12-14 Hz, three at 18-22 Hz.
- **Without noise it can't recover.** Learning can remove waves, but nothing starts new ones.
- **It resists noise.** With three times the noise, a ring with fixed inhibition fills up from two waves to seven. With
  learning it stops at three.
- **It adapts, and pays for it afterwards.** When the noise drops again, inhibition is still strong and the ring is nearly
  silent. It recovers in about three minutes. The ring with fixed inhibition has the opposite problem: it stays full.
- **Learning ends runaway firing.** Of 72 irregular rings with strong coupling, 45 fire without pause with inhibition fixed at
  0.5 mV, 31 at 1 mV, and none when it learns.
- **It doesn't save weakly coupled rings.** They fall silent as before, because less inhibition than none isn't possible.
- **Scaling saves them.** With a rule that strengthens excitation in quiet cells every ring lives, and together the two rules
  also hold when excitation learns by spike timing. See [scaling.md](scaling.md).
- **One wave predicts the balance.** The wake model gives the target rate at which inhibition stops changing, for one to four
  waves, within 0.5 Hz.

## The rule

The inhibitory synapses use `istdp` (Vogels et al. 2011). It strengthens a synapse when its spike arrives close to a spike of
the receiving cell, before or after. Every inhibitory spike also costs a little:

$$
\Delta w = \eta \left( e^{-\Delta_-/\tau} + e^{-\Delta_+/\tau} - \alpha \right), \qquad
\alpha = \frac{2 r_0 \tau}{1 + r_0 \tau}
$$

- $\Delta_-$, $\Delta_+$: time since the cell's last spike, and to its next one
- $r_0$: target rate; $\tau = 20$ ms; learning rate $\eta = 0.01$ mV unless stated
- The weight starts at 0.5 mV and stays between 0 and 3.3 mV, where inhibition is as strong as the reversal potential allows.

Inhibition is lateral: each interneuron listens to the whole ring and inhibits its own column. The synapses between columns
are fixed at 2.5 mV, except [where stated](#when-excitation-learns-too).

"Waves" below is the firing rate divided by that of one wave, 4.05 Hz.

## Where inhibition stops changing

For cells that fire at random, $r_0$ is the rate at which the rule balances. Here firing is anything but random: spikes come
in volleys, and inhibition arrives at fixed times after them. The balance then depends on that timing. Take the wake of one
wave (the interneuron spike times of [the wake model](../../ring-inhibition/docs/model.md)), add up the wakes of $K$ waves,
and average over all inhibitory spikes:

$$
c_K = \left\langle e^{-\Delta_-/\tau} + e^{-\Delta_+/\tau} \right\rangle, \qquad
r_0^{(K)} = \frac{c_K}{(2 - c_K)\,\tau}
$$

With $K$ waves inhibition grows if the target is below $r_0^{(K)}$, and shrinks if it is above.

![The target sets the number of waves](figures/dial.png)

| Waves | Firing rate | Balance point, lateral: model / runs | Local: model / runs |
| --- | --- | --- | --- |
| 1 | 4 Hz | 9.2 / 9.2 Hz | 8.1 / 7.7 Hz |
| 2 | 8 Hz | 11.9 / 11.9 Hz | 8.4 / 8.0 Hz |
| 3 | 12 Hz | 14.8 / 15.2 Hz | 10.5 / 10.2 Hz |
| 4 | 16 Hz | 24.5 / 24.0 Hz | 15.5 / 15.3 Hz |

The model was run before the network, with nothing fitted. The balance points explain two things:

- **The target rate isn't the rate the cells reach.** At a target of 13 Hz the cells fire at about 8 Hz.
- **Why the number of waves regulates itself.** More waves have a higher balance point. So too many waves make inhibition grow
  until one dies, and too few make it shrink until noise can start one.

## The target as a dial

With 50 noise events per second and cell (1 mV each), 600 s, 6 seeds (middle and right panel):

| Target | Waves | What happens |
| --- | --- | --- |
| 4-8 Hz | 0.1-0.7 | below the balance point of one wave: inhibition grows to its limit, and waves are rare |
| 10 Hz | 1.0-1.4 | |
| 12-14 Hz | 1.6-2.6 | two waves in most rings |
| 16-22 Hz | 2.2-3.3 | |
| 27-50 Hz | 3-7 | above that of four waves: inhibition vanishes, and the starting number matters again |

Between the balance points of $K$ and $K + 1$ waves no whole number of waves is in balance, so the ring should move between
the two. It does move, but it spends most of its time near the lower number: at 13 Hz, between the points of two and three
waves, about 90% of the time with two.

**Without noise** (a first scan of 200 s, 2 seeds, not saved) a ring started with one wave keeps it, unless the target is below its balance
point: then inhibition grows until the wave dies, and the ring stays silent for good. Started with seven, it falls to 1-3.

## More noise

![Fixed and learning inhibition in noise](figures/noise.png)

| Noise events per second and cell | 40 | 50 | 75 | 100 | 150 |
| --- | --- | --- | --- | --- | --- |
| Fixed, 0.5 mV | 1.8 | 2.6 | 4.6 | 5.7 | 7.0 |
| Fixed, 1 mV | 1.0 | 1.9 | 3.1 | 5.2 | 6.2 |
| Learning, target 13 Hz | 1.4 | 2.0 | 2.7 | 2.9 | 3.0 |
| Learning, target 18 Hz | 1.8 | 2.8 | 3.3 | 3.3 | 3.5 |

These are real waves, not scattered spikes: even in the strongest noise 91% of the spikes belong to volleys (at least 4 cells
of a column within 12 ms), and 96% of the volleys are followed by one in the next column (`docs/data/real.txt`).

**A step in noise** (right) shows the dynamics. When the noise triples, the learning ring jumps to four waves, and is back at
three within 20 s. Its inhibition goes on growing to the limit. When the noise drops, that inhibition is too strong: for a
minute the ring is nearly silent, then the first waves come back. The recovery is slow because inhibition weakens only when
interneurons fire, and in a silent ring they hardly do.

The ring with fixed inhibition of 0.5 mV remembers the strong noise: it keeps seven waves to the end. So the learning ring
gives up a memory in exchange for stability. A number of waves can't store information for minutes if inhibition learns
that fast.

**How fast it learns** matters little for the average. From $\eta = 0.003$ to 0.1 the ring has 2.0 waves (target 13 Hz, last
800 of 1200 s, 4 seeds). At 0.001 it isn't settled after 20 minutes (`docs/data/speed.txt`).

## Irregular rings and strong coupling

![Coupling against jitter](figures/phase.png)

Each square shows six rings, started with one wave, without noise, after 200 s.

- **Strong coupling (3-4 mV) and jitter of ±7 or more:** without inhibition 51 of 72 rings fire without pause, at about 35 Hz.
  With learning inhibition none do. Most of them fire as much as one to three waves. It isn't perfect: 9 of the 72 end silent,
  against 4 with inhibition fixed at 1 mV.
- **Weak coupling (2-2.5 mV):** learning is better than fixed inhibition, but not better than none: 64 of
  126 rings end silent, against 74 (0.5 mV), 96 (1 mV) and 49 (none). The rule can take inhibition away, but it
  can't add excitation. Real cells have ways to do that; [scaling.md](scaling.md) adds one.

Fixed inhibition needs a different strength for each ring. The learning ring finds it: about 0 where coupling is weak, 0.7 mV
at 3 mV, 1.6 mV at 3.5 mV and 2.7 mV at 4 mV (medians at ±7 or more).

## When excitation learns too

Now the synapses between columns also learn (`stdp_soft`, with the limits of ring-realistic). Ten rings each, 600 s, started
with one wave or four; waves in the last 50 s, lowest to highest (`docs/data/both.txt`):

| Jitter | Noise | Fixed, 0.5 mV | Fixed, 1 mV | Learning, target 13 Hz |
| --- | --- | --- | --- | --- |
| 0 | no | 1-3 | 1-3 | 1-3 |
| ±10 | no | 0-2 | 0-1.2 | 0-1.1 |
| ±15 | no | 0-1.3 | 0 | 0-1.1 |
| 0 | yes | 3-5 | 3-4 | 2.3-3 |
| ±10 | yes | 1.7-3.4 | 0.9-2.3 | 1.5-2.3 |
| ±15 | yes | 1.2-5.7 | 0.4-1.4 | 0.6-2.0 |

With noise the learning rings are more alike: at ±15, 18 of 20 lie between 1.5 and 2.0, whatever their shape. Without noise
most rings at ±15 still fall silent. At ±10 learning helps: 18 of 20 survive, against 16 and 8 with fixed inhibition.

In the even ring, inhibition reaches its limit (3.3 mV) while three waves keep going, because the excitatory synapses grow
too. So two learning rules that pull in opposite directions can both end at their limits. The balance needs room to work.

## How realistic is it?

- **The rule** is supported by experiments: pairing of inhibitory and excitatory spikes strengthens inhibition whatever their
  order, in slices of auditory cortex (D'amour & Froemke 2015). There it also needed excitatory synapses active at the same
  time, which the rule here leaves out. Excitation and inhibition onto cortical cells are balanced.
- **The speed isn't.** Here inhibition changes within a minute, which keeps runs short. In the brain this probably takes many
  minutes to hours. Slower learning gives the same average, but the silence after a change would last longer too.
- **The size:** five interneurons and 25 excitatory cells. One wave more or less is a big step here; in a larger network the
  balance might be smoother.

## Limits

- The noise-free scan has only 2 seeds, and its output isn't saved. The other studies have 4 to 10, or six rings for each square.
- In irregular rings "waves" is a firing rate. That balanced irregular rings carry real waves was checked later
  ([scaling.md](scaling.md#every-ring-finds-two-waves)); runaway ones don't.
- A target of 13 Hz was used for most tests. It was chosen from the first scan, and not tuned for irregular rings.
- Only lateral inhibition was tested over long runs.

## The networks

| File | What it is |
| --- | --- |
| `network-even-learning.boo` | Even ring, learning inhibition |
| `network-even-fixed.boo` | The same, fixed at 0.5 mV |
| `network-irregular-learning.boo` | ±15° and mm (ring 1), excitatory weight 3.5 mV, learning inhibition |
| `network-irregular-fixed.boo` | The same, fixed at 0.5 mV: fires without pause |
| `network-weak-balanced.boo` | The same ring at 1 mV, learning inhibition and [scaling](scaling.md) |
| `network-weak-learning.boo` | The same, learning inhibition only: stays silent |

Inputs: `noise-steps` (for 600 s), `noise`, `one-wave`, `seven-waves`. All work with every network.

## Reproducing

```
python3 code/balance.py --networks                   # the .boo files
python3 code/balance.py PART > docs/data/PART.txt    # drift, dial, noise, real, steps, phase, speed, both
python3 code/plots.py                                # docs/figures
```

This needs numpy, pyarrow, matplotlib and `target/release/spikes`. `both` takes about four minutes, the others less.

## Next steps

1. **Keep weakly coupled rings alive:** done, see [scaling.md](scaling.md).
2. **Do balanced rings still store a number of waves,** if inhibition learns much more slowly than the waves change?
3. **Size:** more cells with weaker synapses, to see whether the balance gets smoother.

## References

- Vogels, Sprekeler, Zenke, Clopath & Gerstner (2011), *Inhibitory plasticity balances excitation and inhibition in sensory
  pathways and memory networks*, Science 334:1569-1573.
- D'amour & Froemke (2015), *Inhibitory and excitatory spike-timing-dependent plasticity in the auditory cortex*, Neuron
  86:514-528.
