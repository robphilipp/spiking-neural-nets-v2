# The wake model: waves that ride each other's inhibition

A wave going round the ring leaves inhibition behind it, like the wake of a boat. This document describes two models built
on that idea. Both take the wake from a run with **one** wave, and predict what **several** waves do.

| | Question | Cells | Fitted | Code |
| --- | --- | --- | --- | --- |
| [Model A](#model-a-spacing) | How far apart do two waves settle? | reduced to a push on the gap | one factor, which doesn't affect the answer | `code/third.py` |
| [Model B](#model-b-capacity) | How many waves fit? | simulated one by one | nothing | `code/how_many.py` |

The experiments are in the [notes](notes.md). Contents: [Setting](#the-setting) · [The wake](#the-wake-of-one-wave) ·
[Model A](#model-a-spacing) · [Model B](#model-b-capacity) · [Results](#how-well-they-do) · [Limits](#limits) ·
[Symbols](#symbols)

## The setting

The ring has $n$ columns (five unless stated) of five excitatory cells, at heights $z = 0, 10, \dots, 40$ mm. Each column
excites the next. Neighboring columns are $D_1 = 47$ mm apart, and columns $m$ steps apart

$$
D_m = 2R \sin\frac{\pi m}{n}, \qquad R = \frac{D_1}{2 \sin(\pi/n)}
$$

Signals travel at $v = 1$ m/s, so 1 mm costs 1 ms. A wave needs $H \approx 50$ ms from one column to the next: 47 ms of
travel, and about 3 ms for the synapse and for the cells to reach threshold. A lap takes $L = nH \approx 250$ ms.

One interneuron sits in each column at height 20 mm. With lateral wiring every excitatory cell drives every interneuron.
Each interneuron inhibits the five cells of its own column.

## The wake of one wave

Let a wave pass a column at time 0. The volley of the column $m$ steps further on comes at $mH$, and its signals return to
our column after another $D_m/v$. So our column's interneuron is driven at the lags

$$
s_m = mH + \frac{D_m}{v} \pmod L, \qquad m = 0, \dots, n-1
$$

With five columns these are about 0, 97, 176, 226 and 247 ms. The last one is just before the wave comes round again: a
wave travels nearly as fast as its own signals, so those from the column before arrive together with it. The interneuron
answers with one or two spikes each time, about 6.3 per lap in all. Together with the time to reach the cells, this gives
three groups of inhibition per lap: around the wave itself, and about 100 and 180 ms after it.

The models don't use this estimate. They take the spike times of the interneurons, relative to the wave's passage, from a
run with one wave. Call them $s_1, s_2, \dots$

## Model A: spacing

### From spikes to hold-down

Each interneuron spike adds a current that fades with $\tau_s = 8$ ms, and the membrane forgets with $\tau_m = 20$ ms. The
hold-down $h(s)$ says how many mV below rest a cell is held, a time $s$ after the wave:

$$
\frac{dj}{ds} = -\frac{j}{\tau_s} + \frac{g}{\tau_s} \sum_l \delta(s - s_l - r - x), \qquad
\frac{dh}{ds} = -\frac{h}{\tau_m} + j(s), \qquad h(s) = 0 \ \text{for}\ 0 \le s < 20\ \text{ms}
$$

- $g$: strength of inhibition, in mV per spike
- $r$: the time from the interneuron to the cell, 1-21 ms depending on height; $h$ is averaged over the five heights
- $x$: extra delay of the inhibition, in the experiments that vary it
- The last condition is the refractory period, during which the cell is held at rest.

$h$ is computed as periodic with period $L$. It is the blue curve in the figure below.

### The push on the gap

A cell that is held down reaches threshold later, so the volley is late. Take the delay as proportional to the hold-down:
a wave that meets $h$ loses $a\,h$ ms per lap. Let wave 2 follow wave 1 by a gap $d$. Wave 2 meets the wake of wave 1 at
lag $d$. The ring is closed, so wave 1 also follows wave 2, at lag $L - d$. Per lap the gap therefore changes by

$$
\Delta d = a \left[ h(d) - h(L - d) \right]
$$

Each wave also meets its own wake. That slows both equally and cancels. Gaps with $\Delta d = 0$ are equilibria. They are
stable where $\Delta d$ falls through zero: a gap that is too small grows, and one that is too large shrinks. Neither $a$
nor $g$ changes where that happens; they set only how fast the waves get there.

### Why the lock doesn't slide

Write the wake as a sum of cycles per lap:

$$
h(s) = A_0 + \sum_{k \ge 1} A_k \cos\left( \frac{2\pi k}{L} (s - \varphi_k) \right)
$$

Delaying inhibition by $x$ replaces $\varphi_k$ by $\varphi_k + x$. Putting this into the push gives

$$
\Delta d = 2a \sum_{k \ge 1} A_k \, \sin\frac{2\pi k (\varphi_k + x)}{L} \; \sin\frac{2\pi k d}{L}
$$

The gap $d$ and the delay $x$ appear in separate factors. For any single $k$, the equilibria are at multiples of $L/2k$,
**whatever the delay**. The delay only sets the sign: which of them are stable.

With five columns $k = 3$ dominates ($A_3 = 0.28$ mV; all others are below 0.1 mV), because the wake has three groups. Its
equilibria are at $L/6$, $L/3$ and $L/2$. At $L/3$ it is stable when

$$
\sin\frac{6\pi (\varphi_3 + x)}{L} < 0
$$

With $\varphi_3 = 48.6$ ms this holds up to $x = 35$ ms. Then the lock at a third becomes unstable, and those at a sixth and a
half become stable. In the runs the jump to a half comes between 30 and 40 ms. The third harmonic alone would bring the
lock at a third back at 77 ms. The whole sum says about 90 ms, because the slower cycles count too, and the runs say
90-100 ms.

This is where interference comes in. The amplitudes $A_k$ come from adding up inhibition from all columns: they are large
where the lags $s_m$ reinforce each other at $k$ cycles per lap, and small where they cancel. The waves themselves don't
add up; see the [notes](notes.md#why-a-third-of-a-lap).

![Model A](figures/third.png)

## Model B: capacity

Model A can't say when a wave dies. A first attempt added a limit: a wave dies when its total hold-down

$$
h(L) + \sum_{j \ne i} h(T_i - T_j \bmod L)
$$

passes a limit measured with one wave ($T_i$: when wave $i$ passes a column). It failed. The effect of inhibition depends
on whether it comes together with the volley, not only on the sum. So model B keeps the wake, but computes the cells.

### What is assumed

**The wakes of several waves are put together, spike by spike.** When wave $i$ passes column $c$ at time $T$, that column's
interneuron will fire at

$$
T + s_1,\; T + s_2,\; \dots
$$

where the list is drawn at random from the passages recorded in the run with one wave. Interneurons aren't simulated, so
they can't react to several waves in any other way. Everything else follows from the network file.

### What a cell does

Between inputs, a cell with potential $u$ and inhibitory current $j$ follows

$$
u(t + \Delta) = u\,e^{-\Delta/\tau_m} + j\,\frac{e^{-\Delta/\tau_s} - e^{-\Delta/\tau_m}}{1/\tau_m - 1/\tau_s} + \xi,
\qquad j(t + \Delta) = j\,e^{-\Delta/\tau_s}
$$

$\xi$ is the membrane noise, with variance $\sigma^2 \frac{\tau_m}{2} (1 - e^{-2\Delta/\tau_m})$ and
$\sigma = 0.1$ mV per √ms. $u$ can't go below $E_i = -3.3$ mV.

- **An inhibitory spike** changes the current by an amount that shrinks as $u$ nears the reversal potential $E_i$:

  $$
  j \leftarrow j + \frac{E_i - u}{\tau_s} \min\left( \frac{g}{|E_i|}, 1 \right)
  $$

- **An excitatory spike** from cell $z'$ of the column before arrives $0.5 + \sqrt{D_1^2 + (z - z')^2}$ ms after it was fired,
  and adds $w = 2.5$ mV.
- **The cell fires** if, $\rho$ ms after the end of its refractory period, $u - 0.08/\rho \ge 5$ mV. The spike leaves after a
  rise time of $2\,(\min(u, 5) - u_\text{before})/5$ ms. Then $u = 0$, and input is lost for 20 ms.

### What a wave does

A wave is a volley of up to five spikes. The five cells of the next column receive them, and their spikes form the next
volley. A cell that gets too few inputs, too spread out or against too much inhibition, doesn't fire, and the next volley
is weaker. **A wave is dead when no cell fires.** No limit is put in. That it dies suddenly, at a certain strength,
comes out of the threshold.

The waves start evenly spaced. Volleys are processed in order of time for 100 s, and the living waves are counted.

![Model B](figures/how_many.png)

## How well they do

| Model | Test | Result |
| --- | --- | --- |
| A | gap in rings of 3-6, 8 and 9 columns | 141 of 142 runs end within 8 ms of a stable gap |
| A | gap with 7 columns | 15 of 30 |
| A | delay at which the lock leaves a third | model 26-30 ms, runs 30-40 ms |
| A | speed of the drift | right direction, wrong size: up to twice too slow below 50 ms, too fast near 60 ms |
| B | strength at which one wave dies, at four delays | right, or slightly too low |
| B | capacity, 13 cases already run | 8 exact, the others within 2 waves |
| B | capacity, 9 cases predicted first | 9 exact |
| B | waves left after starting with more waves than columns | 1.1-1.3 too few on average |

A chance hit is possible in the first test: with nine columns the four stable gaps, with 8 ms on either side, cover about a
third of all gaps. With three to five columns there is only one.

The wake also predicts when inhibition that *learns* stops changing: see
[ring-balance](../../ring-balance/docs/notes.md#where-inhibition-stops-changing).

## Limits

**Where the models apply**

- **Even rings with equal weights, learning off.** In an irregular ring every column has a wake of its own, and the waves
  change shape. Neither model has been tried there.
- **Strengths at which one wave survives.** The wake is recorded at $g = 1$ mV and reused for other strengths, since the
  interneurons' timing hardly depends on $g$.
- **Waves that run the same way.** Waves in opposite directions collide and wipe each other out, which isn't modeled.
- **Lateral wiring.** Both could be used with local wiring, whose wake has only one bump, but only lateral wiring was tested.

**What model A leaves out**

- **It is linear.** The delay is taken as proportional to hold-down. In the network a cell fires on its third or fourth input,
  so delay comes in steps. That is probably why the drift has the wrong size.
- **The reversal potential,** which makes strong inhibition weaker than the sum.
- **The order of delay and refractory period.** The derivation shifts the whole wake by $x$. In fact the 20 ms at the start,
  where hold-down is zero, don't move. The code does this correctly, so its stable gaps shift by a few ms with $x$.
- **Volleys keep their shape,** and waves can't die.

**What model B leaves out**

- **Interneurons don't quite add up.** Spikes per wave fall from 6.3 with one wave to 5.4 with eight, because inputs that
  overlap are partly wasted. The model has too much inhibition in crowded rings.
- **Weak and dying waves.** Each passage causes the whole wake, even if only one cell fired or the wave dies on the next
  step. The option `fading` corrects this roughly and halves the error in crowded rings. It was added after seeing the
  runs, so it doesn't count as a prediction.
- **The number of cells is small.** Five inputs per cell make the outcome sensitive to details. With hundreds of weaker
  inputs a continuous description such as model A might do better.

**What neither shows:** that a real cortex works like this. They explain this network. The ingredients (delays set by
distance, long-range drive to local interneurons, refractoriness) exist in cortex; the ring of five columns doesn't.

## Symbols

| Symbol | Meaning | Value |
| --- | --- | --- |
| $n$ | columns | 5 (3-9 tested) |
| $D_m$ | distance between columns $m$ steps apart | $D_1 = 47$ mm |
| $H$, $L$ | time per column, per lap | 50 ms, $nH$ |
| $s_l$ | interneuron spikes after a wave's passage | recorded, about 6.3 per lap |
| $g$ | charge per interneuron spike, at rest | 1 mV (0.125-3.3 tested) |
| $x$ | extra delay of inhibition | 0 (up to 120 ms tested) |
| $\tau_m$, $\tau_s$ | leak of excitatory cells, fading of the inhibitory current | 20 ms, 8 ms |
| $E_i$ | inhibitory reversal potential | 3.3 mV below rest |
| $w$, threshold | excitatory weight, firing threshold | 2.5 mV, 5 mV |
| $h(s)$ | hold-down a time $s$ after a wave | up to 0.9 mV |
| $A_k$, $\varphi_k$ | size and position of the part of $h$ with $k$ cycles per lap | $A_3 = 0.28$ mV, $\varphi_3 = 48.6$ ms |
| $d$ | gap between two waves | |
| $a$ | delay per lap and mV of hold-down | 2.2 ms, fitted |

## Reproducing

```
python3 code/third.py PART > docs/data/third-PART.txt         # drift, delays, sizes; limit, predict (the failed attempt), count
python3 code/how_many.py PART > docs/data/how-many-PART.txt   # single, model, fresh, runs, spikes, fading (needs numba)
python3 code/plots.py third how_many                          # the figures
```
