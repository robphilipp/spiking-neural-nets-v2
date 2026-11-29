# Memory engrams, learning switched off after training: notes

What this project is, how the network works, how the neuromodulator **gate** switches learning off when training
ends, how it differs from the `engrams` and `engram-soft-stdp` projects, and what was measured.

Contents: [Summary](#summary) · [The task](#the-task) · [Architecture](#architecture) ·
[An engram](#an-engram) · [How it learns](#how-it-learns) · [The gate](#the-gate-switching-learning-off) ·
[Timeline](#timeline) · [Compared with the other two projects](#compared-with-engrams-and-engram-soft-stdp) ·
[Results](#results) · [Noteworthy points](#noteworthy-points) · [How it was measured](#how-it-was-measured) ·
[Reproducing](#reproducing)

## Summary

- The network learns to associate six symbols (L, T, X, 2, 4, 7 on a 5 × 7 pixel retina) with six **engrams**, groups
  of 8 neurons each. It learns by STDP while a teacher input makes the right engram fire (0–36 s).
- In the `engrams` project learning stays on after training. Over a long run the weights from pixels **outside** each
  engram's symbol creep up, and recall decays: to 71% by 200 s without noise, and to chance (about 1 in 6) within
  60–80 s with noise.
- **This project switches learning off at 36 s with a neuromodulator.** A `gate` neuron starts firing when the teacher
  stops. Each spike releases the modulator `consolidate`, and the engram neurons have a receptor for it that scales
  their STDP by max(0, 1 − c). With c above 1, learning stops.
- **Result: no decay at all.** The right engram wins 100% of presentations to 200 s, with no noise and with 2.5, 5
  and 10 Hz of random noise per pixel, and 99–100% at 20 Hz. The lead over the runner-up stays flat at about 135
  spikes per presentation, about 107 at 20 Hz. The weights don't change after 36 s.
- **The trained network was always noise-tolerant.** The noise limit found earlier in `engrams` (failing at 10–20 Hz
  within seconds) was caused by learning during the noise, not by recall itself.

## The task

Associate inputs (letters and digits) with outputs (memories), so that showing a symbol makes its memory fire, also
when the symbol is incomplete or noisy. The six symbols were picked from twelve to keep their overlap low:

![The six symbols on the 5 by 7 retina](img/glyphs.png)

## Architecture

The network is in [`../network.boo`](../network.boo): 96 neurons, the 95 of `engrams` plus the gate.

```mermaid
flowchart LR
    subgraph inputs["Input sources"]
        SYM["symbols<br/>(pixel- channels)"]
        TEA["teacher<br/>0–36 s"]
        GS["gate source<br/>from 36 s, every 50 ms"]
        NZ["noise<br/>(noisy files only)"]
    end
    subgraph retina["Retina: 35 pixel neurons (5 × 7)"]
        P["pixel-0 … pixel-34"]
    end
    subgraph engrams["6 engrams × 8 neurons"]
        E["engram-L, -T, -X, -2, -4, -7"]
    end
    I["12 inhibitory<br/>neurons"]
    G(("gate"))
    M[["modulator<br/>consolidate"]]
    SYM --> P
    NZ -.-> P
    TEA --> E
    GS --> G
    P == "association<br/>plastic (STDP)" ==> E
    E -- "binding<br/>(within each engram)" --> E
    E -- "to_inhibition" --> I
    I -- "inhibition" --> E
    G -. "releases on each spike" .-> M
    M -. "receptor: STDP × max(0, 1 − c)" .-> E
```

Solid arrows are synapses or input; dotted arrows are the modulator path, which changes how the engrams *learn*,
not how they fire.

### Neurons

| Population | Count | Type | Threshold | Decay | Refractory | Noise | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `pixel` | 35 | `pixel` | 5 mV | default | 5 ms | none | 5 × 7 grid; `pixel-c` is column `c % 5`, row `c ÷ 5` |
| `engram-L`, `-T`, `-X`, `-2`, `-4`, `-7` | 6 × 8 | `engram` | 10 mV | 20 ms | 4 ms | 0.3 mV | receptor for `consolidate`, `plasticity_gain=-1` |
| `inhibitory` | 12 | `interneuron` (inhibitory) | 4 mV | 10 ms | 2 ms | none | |
| `gate` | 1 | `gate` | 5 mV | default | 5 ms | none | releases `consolidate` (amount 1) on each spike |

### Synapses

| Connection | Type | Weight | Plastic? |
| --- | --- | --- | --- |
| every pixel → every engram neuron (35 × 48) | `association` | random 0.1–0.3 mV, limited to 0–1.2 | **yes**, `stdp_hard`, until 36 s |
| within each engram (all to all) | `binding` | 1.5 | no |
| every engram neuron → every inhibitory neuron | `to_inhibition` | 1.0 | no |
| every inhibitory neuron → every engram neuron | `inhibition` | 4.0 (inhibitory) | no |

The gate has no synapses at all. It acts only through the modulator.

### The modulator

| Setting | Value | Why |
| --- | --- | --- |
| `clearance_time` | 500 ms | long compared with the gate's 50 ms period, so c builds up and never falls back near 1 |
| `latency` | 1 ms | release reaches the neurons 1 ms after the gate spike |
| `reach`, `falloff` | not set | the modulator reaches every neuron equally, so all 48 engram neurons stop learning |

## An engram

Each engram is 8 neurons connected all to all by `binding` synapses (1.5 mV). Once a few of them fire, they bring
the others along (pattern completion). All engrams feed a shared pool of inhibitory neurons that inhibits every engram
back. So engrams compete, and the one that gets the most input from the retina wins and silences the rest.

```mermaid
flowchart TB
    subgraph EL["engram-L (8 neurons, all to all, 1.5 mV)"]
        direction LR
        n0((0)) --- n1((1)) --- n2((2)) --- n3((3))
        n4((4)) --- n5((5)) --- n6((6)) --- n7((7))
        n0 --- n4
        n3 --- n7
    end
    subgraph OTHERS["engram-T, -X, -2, -4, -7"]
        O["5 more engrams<br/>of the same shape"]
    end
    INH["inhibitory pool (12)"]
    PIX["35 pixels"] == "learned weights<br/>(own pixels 1.2, others 0.2)" ==> EL
    PIX ==> OTHERS
    EL -- "1.0" --> INH
    OTHERS -- "1.0" --> INH
    INH -- "−4.0" --> EL
    INH -- "−4.0" --> OTHERS
```

(The lines inside the engram stand for "every neuron to every other": 56 binding synapses per engram.)

After training each engram neuron gets 1.2 mV per spike from each pixel in its symbol and 0.2 mV from every other
pixel. When a symbol is shown, its own engram gets about six times more input than an engram whose symbol shares few
pixels with it. That engram fires first, recruits the rest of its 8 neurons through the binding, and drives the
inhibitory pool, which holds the others down.

## How it learns

Exactly as in `engrams`:

1. **0–36 s, training.** Each symbol is shown in turn (400 ms on, 200 ms off; 10 cycles of six symbols). Its pixels
   fire at about 100 Hz. At the same time the `teacher` drives that symbol's engram at 100 Hz with 12 mV, above its
   10 mV threshold.
2. The lit pixels fire close in time to the engram's neurons, and `stdp_hard` (potentiation 0.02 within 20 ms,
   depression 0.012 within 20 ms) adds more weight than it takes away. Their synapses grow to the 1.2 mV cap. Pixels
   that aren't lit don't fire, so their synapses stay at about 0.2.
3. **36 s, the teacher stops** and the gate starts. From here on the weights are fixed.

With learning on (as in `engrams`), step 2 never stops. Chance pairings of an engram's spikes with pixels outside its
symbol (from other symbols that share pixels, or from noise) keep adding a little weight, which is the decay this
project removes.

## The gate: switching learning off

```mermaid
flowchart LR
    A["gate source<br/>(periodic, 50 ms, from 36 s)"] -- "10 mV pulse" --> B(("gate neuron<br/>threshold 5 mV"))
    B -- "spike: release amount 1" --> C[["consolidate<br/>c += 1, then c decays<br/>with τ = 500 ms"]]
    C -- "c at every engram neuron" --> D["engram receptor<br/>plasticity_gain = −1"]
    D --> F{"STDP change ×<br/>max(0, 1 − c)"}
    F -- "c = 0 (before 36 s)" --> G["× 1: learning as normal"]
    F -- "c ≥ 1 (from 36 s)" --> H["× 0: no weight change"]
```

In `network.boo`:

```
modulators=[(name=consolidate, clearance_time=500 ms, latency=1 ms)],
neuron_types=[
    ...
    (name=engram, ..., receptors=[(modulator=consolidate, plasticity_gain=-1)]),
    (name=gate, threshold=5 mV, membrane_noise=0 mV, refractory_period=5 ms, conduction_speed=1 m/s,
        releases=(modulator=consolidate, amount=1)),
],
neurons=[(name=gate, type=gate, position=[450, 400, 0])],
```

And in every input file (the `untrained` one too, for consistency):

```toml
[[source]]
name = "gate"
kind = "periodic"
neurons = { prefix = "gate" }
start = "36 s"
duration = "164 s"
period = "50 ms"
mv = 10
```

How the numbers work out, computed from the model (the concentration is a sum of decaying pulses, one per gate spike):

![The gate's spikes, the modulator concentration and the resulting STDP scale around 36 s](img/gate.png)

- The first gate spike (36.000 s, arriving at 36.001 s) raises c from 0 to 1, so the STDP scale drops from 1 to 0 at
  once.
- c decays to about 0.90 just before the second spike, so for that first 50 ms learning runs at up to 10%. From the
  second spike on c stays above 1 (it rises toward about 10.5 and never dips more than about 1 between spikes), and
  learning is fully off.
- That 50 ms window matters little: the weight measurements show no change at all after 36 s. To close it, use
  `amount=2`, or have the gate start a few milliseconds before the teacher stops.
- A receptor's gain multiplies only plasticity here. `excitatory_gain`, `threshold_gain` and the rest are 0, so the
  gate doesn't change how the engrams fire.

## Timeline

`learn-and-recall` (the other input files are the same, plus noise from 36 s where stated):

| Time | Phase | Teacher | Gate | Learning |
| --- | --- | --- | --- | --- |
| 0–36 s | **Training:** the six symbols in turn, 400 ms on, 200 ms off, 10 cycles | on | silent | **on** |
| 36–43.2 s | **Recall:** the symbols alone, 2 cycles | off | every 50 ms | **off** |
| 43.2–50.4 s | **Pattern completion:** every third pixel of each symbol left out, 2 cycles | off | every 50 ms | off |
| 50.4–200 s | more pattern completion (the source keeps cycling the partial symbols) | off | every 50 ms | off |

## Compared with `engrams` and `engram-soft-stdp`

All three have the same neurons, connections, symbols and training. They differ only in what happens to learning
after training.

| | `engrams` | `engram-soft-stdp` | this project |
| --- | --- | --- | --- |
| Learning after 36 s | on | on | **off** |
| Learning rule | `stdp_hard` | `stdp_soft` | `stdp_hard` |
| Depression window | 20 ms | 40 ms | 20 ms |
| Engram homeostasis | none | damping only: 3 Hz target, shift −1.5 to 0 mV | none |
| Modulator, gate | none | none | `consolidate`, 1 gate neuron |
| Own-pixel weight after training | 1.20 | about 0.68 | 1.20 |
| Lead after training (no noise) | about 140 → 60 by 200 s | about 40–45 | about 135, flat |
| Accuracy at 180–200 s: none / 2.5 / 5 Hz | 71% / 15% / 16% | 100% / 85% / 17% | **100% / 100% / 100%** |
| Can still learn after training | yes | yes | no |

- **`engrams`** shows the problem: the rule adds weight to every pairing, correlated or not, so the weights drift.
- **`engram-soft-stdp`** keeps learning on but makes it drift less: soft limits stop drift from rare pairings, a
  longer depression window lowers where noise-driven weights settle, and homeostasis damps an engram that starts
  winning too often. It removes the decay without noise and delays it a lot with noise, but at 5 Hz it still
  collapses. Its learned weights and lead are smaller.
- **This project** keeps the `engrams` training as it is and stops learning when training ends. The learned weights
  stay at the cap and the lead stays large, but nothing new can be learned.

## Results

200 s runs, seeds 1–4, three networks, the project's input files.

### Recall over time

![Recall accuracy and lead over time, by noise level and network](img/recall-over-time.png)

Accuracy (right engram wins), 28.8 s bins from the end of training:

| Noise per pixel | Network | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | `engrams` | 100% | 100% | 98% | 90% | 77% | 71% |
| none | `engram-soft-stdp` | 91% | 97% | 100% | 100% | 100% | 100% |
| none | **this project** | 100% | 100% | 100% | 100% | 100% | 100% |
| 2.5 Hz | `engrams` | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | `engram-soft-stdp` | 96% | 100% | 100% | 100% | 97% | 85% |
| 2.5 Hz | **this project** | 100% | 100% | 100% | 100% | 100% | 100% |
| 5 Hz | `engrams` | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | `engram-soft-stdp` | 99% | 98% | 90% | 56% | 26% | 17% |
| 5 Hz | **this project** | 100% | 100% | 100% | 100% | 100% | 100% |

Lead over the runner-up (spikes per presentation):

| Noise per pixel | Network | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | `engrams` | 147 | 129 | 119 | 100 | 78 | 60 |
| none | `engram-soft-stdp` | 36 | 31 | 44 | 45 | 43 | 42 |
| none | **this project** | 148 | 135 | 134 | 134 | 136 | 133 |
| 2.5 Hz | `engrams` | 144 | 80 | -4 | -16 | -16 | -14 |
| 2.5 Hz | `engram-soft-stdp` | 43 | 38 | 51 | 52 | 42 | 28 |
| 2.5 Hz | **this project** | 150 | 137 | 138 | 137 | 137 | 136 |
| 5 Hz | `engrams` | 106 | -22 | -24 | -17 | -12 | -12 |
| 5 Hz | `engram-soft-stdp` | 51 | 45 | 37 | 8 | -7 | -11 |
| 5 Hz | **this project** | 148 | 136 | 138 | 138 | 137 | 134 |

### The weights

![Mean weights from own and other pixels over time](img/weights.png)

Solid lines are the mean weight from pixels **not** in an engram's symbol; dashed lines are from its **own** pixels
(averaged over the six engrams and four seeds). This project's own-pixel line lies under `engrams`' (both at the 1.2
cap), and its other-pixel line stays at 0.20 throughout.

| Noise | Network | other / own at ~72 s | ~130 s | ~187 s |
| --- | --- | --- | --- | --- |
| none | `engrams` | 0.21 / 1.19 | 0.25 / 1.19 | 0.30 / 1.19 |
| none | `engram-soft-stdp` | 0.20 / 0.68 | 0.20 / 0.68 | 0.20 / 0.68 |
| none | **this project** | 0.20 / 1.20 | 0.20 / 1.20 | 0.20 / 1.20 |
| 2.5 Hz | `engrams` | 0.32 / 1.19 | 0.68 / 1.19 | 0.92 / 1.19 |
| 2.5 Hz | `engram-soft-stdp` | 0.24 / 0.68 | 0.31 / 0.68 | 0.42 / 0.67 |
| 2.5 Hz | **this project** | 0.20 / 1.20 | 0.20 / 1.20 | 0.20 / 1.20 |
| 5 Hz | `engrams` | 0.60 / 1.19 | 1.02 / 1.19 | 1.19 / 1.20 |
| 5 Hz | `engram-soft-stdp` | 0.29 / 0.68 | 0.50 / 0.67 | 0.61 / 0.64 |
| 5 Hz | **this project** | 0.20 / 1.20 | 0.20 / 1.20 | 0.20 / 1.20 |

In this project the mean weights don't change at all (to 4 decimal places) between 43 s and 200 s, at any noise level.

### How much noise it takes

With learning off, the trained network keeps its margin up to 10 Hz of noise per pixel and loses about a fifth of it
at 20 Hz, but never the right answer:

![Lead over the runner-up with learning off, at 0 to 20 Hz of noise](img/noise-tolerance.png)

And the same heavy noise with learning on, for comparison:

![Accuracy and lead at 10 and 20 Hz of noise, learning on vs off](img/high-noise.png)

| Noise per pixel | Network | 36–43 s (whole symbols) | 43–50 s (pixels missing) | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 10 Hz | `engrams` | 48 of 48 | 24 of 48 | 45% | 15% | 16% | 14% | 14% | 18% |
| 10 Hz | **this project** | 48 of 48 | 48 of 48 | 100% | 100% | 100% | 100% | 100% | 100% |
| 20 Hz | `engrams` | 26 of 48 | 5 of 48 | 22% | 16% | 8% | 14% | 16% | 14% |
| 20 Hz | **this project** | 48 of 48 | 48 of 48 | 100% | 100% | 99% | 99% | 100% | 100% |

With learning on, 10 Hz of noise takes `engrams` to chance within about 20 s of the teacher stopping, and 20 Hz
spoils it from the first seconds. With learning off, the same noise only trims the lead.

(The 10 and 20 Hz runs used copies of `learn-and-recall-noisy` with the noise rate changed. They aren't input files
of the project.)

## Noteworthy points

- **The decay in `engrams` was entirely caused by learning after training.** With the weights frozen, nothing else in
  the network drifts: no noise level up to 20 Hz brings recall down over 200 s.
- **The noise limit measured earlier in `engrams` was drift too.** Its notes found 20 Hz of noise giving only 6–8 of
  12 right in plain recall and 0–2 of 12 with pixels missing, within 14 s of training. With learning off, the same
  windows give 48 of 48 and 48 of 48. Learning during heavy noise spoils the weights within seconds; the trained
  network itself was never that fragile.
- **The lead drops after the first bin and then stays flat.** The first bin includes 36–43.2 s, when the symbols are
  shown whole. From 43.2 s a third of each symbol's pixels are left out, which gives a smaller but still large lead
  (about 135 instead of about 160).
- **This is a switch, not a dial.** With `plasticity_gain=-1` learning is fully off once c ≥ 1; values of c between 0
  and 1 would slow learning instead of stopping it. A source that fires the gate more slowly, or a shorter
  `clearance_time`, would let learning resume partly between spikes.
- **The extra neuron changes the run's random numbers.** For the same seed the spikes are not identical to `engrams`,
  even during training, but training works as well (100% right in the first recall window, own weights at the cap).
- **Runs with a modulator are slower.** In the measuring harness the 12 runs of 200 s took about 6.3 minutes,
  against about 1.1 minutes for the same runs of `engrams` and `engram-soft-stdp`. Every engram neuron now reads the
  modulator's concentration when it learns, and the gate adds 20 releases per second.
- **What it gives up:** nothing is learned after 36 s, so a new symbol or a change to an old one can't be learned
  without rebuilding. For learning that comes back on only when there is something to learn, use the three-factor
  form of the receptor (`eligibility_time` + `learning_rate`) with the teacher driving the gate: weights then change
  only while the modulator is present, which is to say while the teacher is on. `test-data/projects/reward` is a
  working example of that form.

## How it was measured

- A Playwright spec that uses the repo's TypeScript client (`WebSocketClient`) and the app's own input-file parser
  (`parseInputFile`, `engineSources`), the same harness as the `engrams` notes. For each input file and seed it
  creates a session from `network.boo`, builds it (2 shards, the seed), sets the file's sources, then steps 600 ms
  (one presentation) 333 times (200 s).
- After each step it reads every engram neuron's cumulative spike count (`queryNeuron`). Every 12 steps (7.2 s) it
  averages each engram's incoming weights from its own symbol's pixels and from the others.
- **Right** means the shown symbol's engram fired strictly more than every other engram, and fired at all. **Lead**
  is its spike count minus the best other engram's.
- Seeds 1–4 for every network and noise level. The charts use 14.4 s bins (24 presentations per seed, 96 per point),
  the tables 28.8 s bins.
- The gate chart is computed from the model's formula (a sum of exponentially decaying pulses), not recorded from a
  run.
- The scripts and the measured data are in [`../code`](../code/README.md): `run-measure.sh` (the measurement),
  `tables.py` (the tables above) and `figs.py` (the charts).

## Reproducing

Open the project, pick an input file, and Run. At speed ×1 the 200 s run takes 200 s; the Run page's speed slider
speeds it up. Show neurons starting with `engram-` in the raster, plus `gate` to see when learning goes off. With
`learn-and-recall-noisy` the engrams keep answering correctly to the end. Compare with the same file in `engrams`,
where engram-2 takes over from about 60 s.
