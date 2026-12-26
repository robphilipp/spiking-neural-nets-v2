# Memory engrams, soft-bounded STDP: notes

This project repeats the `engrams` experiment (`../engrams`) with learning left on after training but made to drift
less. The full write-up, with every variant tried, is in the repository at `notes/engrams/notes.md`. This is the short
version.

## What changed from `engrams`

| Setting | `engrams` | this project |
| --- | --- | --- |
| learning rule | `stdp_hard` | `stdp_soft` |
| depression window | 20 ms | 40 ms |
| engram homeostasis | none | `target_rate=3 Hz, strength=0.02, window=10 s, min_shift=-1.5 mV, max_shift=0 mV` |

Everything else (neurons, connections, weights, limits 0–1.2, amplitudes 0.02 / 0.012, the input files) is the same.

## Results

Accuracy (right engram wins), 28.8 s bins from the end of training, seeds 1–4, 200 s runs:

| Noise per pixel | Network | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | `engrams` | 100% | 100% | 98% | 90% | 77% | 71% |
| none | this project | 91% | 97% | 100% | 100% | 100% | 100% |
| 2.5 Hz | `engrams` | 100% | 83% | 30% | 16% | 17% | 15% |
| 2.5 Hz | this project | 96% | 100% | 100% | 100% | 97% | 85% |
| 5 Hz | `engrams` | 92% | 20% | 17% | 15% | 16% | 16% |
| 5 Hz | this project | 99% | 98% | 90% | 56% | 26% | 17% |

Lead over the runner-up (spikes per presentation):

| Noise per pixel | Network | 36–65 s | 65–94 s | 94–122 s | 122–151 s | 151–180 s | 180–200 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| none | `engrams` | 147 | 129 | 119 | 100 | 78 | 60 |
| none | this project | 36 | 31 | 44 | 45 | 43 | 42 |
| 2.5 Hz | `engrams` | 144 | 80 | -4 | -16 | -16 | -14 |
| 2.5 Hz | this project | 43 | 38 | 51 | 52 | 42 | 28 |
| 5 Hz | `engrams` | 106 | -22 | -24 | -17 | -12 | -12 |
| 5 Hz | this project | 51 | 45 | 37 | 8 | -7 | -11 |

## What each change does

- **`stdp_soft` alone** removes the decay without noise (100% to 200 s): the weights from pixels outside a symbol
  stay at 0.20. With noise it only delays the decay, because under soft limits every synapse that keeps being paired
  settles at the same weight, whether its pairings come from the symbol or from noise.
- **The longer depression window** lowers that weight (own-pixel weights 0.68 instead of 0.80) and slows the climb.
- **Homeostasis** helps only if it can't *raise* excitability. With a 7 Hz target and ±3 mV it made things worse even
  without noise: after training the soft-limited engrams fire at about 2.5 Hz, so homeostasis made them more
  excitable until they fired for other symbols too. With a 3 Hz target and `max_shift=0` it only damps engrams that
  fire too much, which cuts the spurious firing that feeds the drift.
- **Cost:** a smaller lead (about 40–50 spikes instead of 140), and a dip right after training, because the engrams
  fire about 12 Hz during training and homeostasis damps them. A floor of −3 mV made the dip deep (60% in 36–65 s); −1
  mV made it small but gave less protection under noise. −1.5 mV is the compromise used here.

## Still open

- At 5 Hz recall still collapses (about 60 s later than in `engrams`). Pair-based STDP can't tell signal pairings from
  noise pairings; what's left is forgetting (weight decay toward a low equilibrium) or stopping learning after
  training (a neuromodulator gate), which the full notes recommend trying next.
