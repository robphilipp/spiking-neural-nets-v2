# Engram in a recurrent E-I network: background

The ideas behind this project: what an engram is here, why each part of the network is needed, the choice
between two kinds of recall, and how synchrony is measured. The results are in [notes.md](notes.md).

Contents: [The idea](#the-idea) · [The pieces and why each is needed](#the-pieces-and-why-each-is-needed) ·
[Two kinds of recall](#two-kinds-of-recall-burst-and-terminate-and-persistent) ·
[Measuring synchrony](#measuring-synchrony) · [References](#references)

## The idea

An engram is the physical trace of a memory. Here it is modelled as a **cell assembly**: a sparse group of excitatory
neurons whose connections to each other were strengthened when they fired together during an experience. Later,
activating part of the group is enough to reignite the rest. That is recall by **pattern completion**.

The difficulty is that a network of excitatory neurons whose connections strengthen with use is unstable. Strong
loops fire, firing strengthens them, they fire more, and soon everything is active. Most of the design is about the
counterweights that let the network learn groups without blowing up. Inhibition does three jobs:

- it keeps the network stable (a balanced, low-rate background)
- it makes assemblies compete, so one memory is recalled at a time
- it stops recall from spreading to the whole network

## The pieces and why each is needed

| Piece | Job | What goes wrong without it | In the v2 engine |
| --- | --- | --- | --- |
| **E→E STDP** (Hebbian learning) | Strengthens connections between cells that fire together. This is the memory. | Nothing is learned. | `stdp_soft` (pair-based). It must give net potentiation for cells that fire together, so $A_+ \tau_+ > A_- \tau_-$. |
| **Inhibitory population** | Shared brakes: keeps activity low and makes groups compete. | Activity explodes, and two memories can't stay separate. | Neurons with `inhibitory=true`, wired at random. |
| **Inhibitory plasticity** ([Vogels-style iSTDP](istdp.md)) | Inhibition onto each excitatory cell adjusts itself to hold the cell near a target rate. When an assembly gets stronger, its inhibition grows to match. | New assemblies run away or take over the network, and an encoded assembly binds to the next one. | `istdp`, added to the engine for step 5: see [istdp.md](istdp.md). It ignores the learning gate. |
| **Weight normalization** | Caps each neuron's total incoming excitatory weight, so when some synapses strengthen others weaken. | Over time every group links to every other and memories merge. | `normalize=true` on synapse settings, added to the engine for step 7 (see notes.md). Weight decay toward a low equilibrium doesn't do the same job: it erases the memories too. |
| **Intrinsic excitability** (allocation) | Cells that fired recently stay easier to fire for a while, so they win the competition to join a new memory. | Which cells join an assembly is random. | LTP-IE `intrinsic_plasticity` with a short `decay_time`. |
| **Short-term depression** | Synapses tire during a burst. | A recalled memory stays on. | Depletion in `release` (Maass-style stochastic release). |
| **A learning gate** | Switches plasticity off after encoding, so recall doesn't keep changing the weights. | Weights drift with every recall and with noise (see `notes/engrams/notes.md`). | The `consolidate` neuromodulator with `plasticity_gain=-1`. |

Allocation by excitability follows experiments in which cells with more CREB, and so higher excitability, at the
time of learning were more likely to become part of the engram (Han et al. 2007). Two memories encoded close in time
share cells, because the cells recruited by the first are still more excitable during the second. That is one
explanation of **memory linking** (Cai et al. 2016).

## Two kinds of recall: burst-and-terminate and persistent

In both, a partial cue reactivates the whole assembly. They differ in what happens next.

**Burst-and-terminate.** The assembly fires a short burst (tens to a few hundred milliseconds), then goes quiet by
itself. The memory still exists, but only in the strengthened synapses, not in ongoing activity. This is
sometimes called *activity-silent* storage.

- Biology: long-term memory engrams in hippocampus and cortex. Recall is a brief reactivation, as in place-cell
  replay, or the engram cells that light up when an animal re-enters a familiar context.
- In the raster: a vertical stripe of spikes across the assembly, then background again.

**Persistent recall (an attractor).** Once ignited, the assembly keeps itself firing through its own recurrent
excitation, and stays on until something switches it off: a different cue, a strong inhibitory pulse, or noise.

- Biology: working memory, such as prefrontal neurons that keep firing through a delay while an animal holds
  something in mind.
- In the raster: the assembly turns on and stays on at a high rate, while the rest of the network stays at background.

### Why the choice has to be made

Both come from the same ingredient: recurrent E→E weights strong enough for pattern completion. To complete from a
30% cue, the cued cells must excite the rest above threshold. But then every cell in the assembly is driving every
other one, and nothing in that loop says stop. Once recall works at all, the network tends to latch on. What happens
next depends on whether something wears the loop out.

| | Burst-and-terminate | Persistent |
| --- | --- | --- |
| What ends the activity | Something that tires during firing: synaptic depletion, adaptation, or growing inhibition | Nothing intrinsic. Only an outside event |
| v2 mechanism | `release` depletion on E→E synapses, plus inhibition | No depletion. Possibly `BistableIntegrator` neurons, which have tonic on and off states |
| Tuning the recurrent weights | Strong enough to complete, but the loop must run down within about 100 ms | Strong enough to sustain itself, but not so strong that background noise ignites it |
| Main failure | Recall too weak to complete, or the burst doesn't end | Spontaneous ignition, or the assembly can't be switched off |
| How memories interact | Any cue can recall a different memory at any time | One memory occupies the network until it's cleared, so assemblies compete for that one slot |

So the choice decides whether step 4 adds depletion, how strong the recurrent weights may become, and what is
measured (burst size and duration, or switching on and off and stability). There is also a practical reason. If
learning were left on, a persistent assembly would keep potentiating itself for as long as it stayed on, which feeds
the drift already found in the other engram projects.

**This project uses burst-and-terminate.** It matches "engram" in the long-term memory sense, which is what the other
engram projects model. Each recall is a discrete event, so experiments with many cues, several assemblies and
linking are easy to score. Persistence can be added later to the same network (remove depletion and raise the
recurrent weights, or use bistable neurons), as an experiment on how the same assembly behaves as working memory.

## Measuring synchrony

**Synchrony** here means how much the cells of a population tend to fire at the same moments, compared with cells
firing independently of each other. Two measures were considered.

### The variance ratio (used first, then replaced)

1. Take every spike of one population and leave out the first second.
2. Split time into 5 ms bins and count the population's spikes in each bin.
3. Synchrony = the variance of those counts ÷ their mean (the Fano factor of the population count).

If each cell fires at random, independently of the others, the count per bin behaves like a Poisson variable, whose
variance equals its mean. So about 1 means independent firing, more than 1 means cells tend to fire together, and
much more than 1 means population bursts. In step 1 the final baseline gave 2.0 (about 22 spikes per bin, varying by
about ±7), and the first, bursting version gave 185 (0, 0, 0, …, 600, 0, 0, …).

Its caveats:

- **It grows with population size for the same underlying correlation.** With N cells and an average pairwise
  spike-count correlation $\bar c$, the ratio is about $1 + (N - 1)\,\bar c$. A value of 2 across 1,000 cells means
  $\bar c \approx 0.001$.
  Values aren't comparable between populations of different sizes (1,000 E cells, 250 I cells, an assembly of 80).
- **It depends on the bin width.** 5 ms catches fast bursts; slower co-fluctuations show up more with wider bins.
- **It counts any shared fluctuation**, not just bursts, including a slow drift of the overall rate.

### Golomb's χ (used from now on)

Each cell's spike train is smoothed with a causal exponential kernel (time constant 5 ms, on a 1 ms grid), giving an
activity trace $x_i(t)$. Then

$$
\chi^2 = \frac{\operatorname{Var}_t \left( \frac{1}{N} \sum_i x_i(t) \right)}{\frac{1}{N} \sum_i \operatorname{Var}_t \big( x_i(t) \big)},
$$

the variance of the population's average activity divided by the average variance of a single cell.

- **0 to 1.** 1 means every cell fires together. For independent cells $\chi^2 \approx 1/N$, so $\chi \approx 1/\sqrt{N}$: 0.032 for 1,000
  cells, 0.063 for 250. Values near that floor mean asynchronous firing.
- With pairwise correlation $\bar c$, $\chi^2 \approx \bar c + (1 - \bar c)/N$, while the variance ratio is about
  $1 + (N - 1)\,\bar c$. Both rise with $\bar c$ and, for a given $N$, one determines the other, so **neither is more sensitive**. The variance ratio only shows small
  correlations as bigger numbers.

Why χ is the better choice here:

- **A fixed scale.** Values can be compared across E, I and assemblies of different sizes, and between networks.
- **It is the standard measure** for network synchrony (Golomb 2007), so results can be compared with the literature.
- **It is normalised per cell**, so cells with very different rates (as in assemblies after learning) don't distort it.

What it costs: a smoothing kernel instead of a bin, so the timescale choice moves from the bin width to the kernel's
time constant (5 ms here, to match the fast bursts). Like any measure of this kind, a small population sits a little
above or below the $1/\sqrt{N}$ floor by chance.

## References

- Brunel N (2000). Dynamics of sparsely connected networks of excitatory and inhibitory spiking neurons. *J Comput
  Neurosci* 8:183–208.
- Cai DJ et al. (2016). A shared neural ensemble links distinct contextual memories encoded close in time. *Nature*
  534:115–118.
- Golomb D (2007). Neuronal synchrony measures. *Scholarpedia* 2(1):1347.
- Han J-H et al. (2007). Neuronal competition and selection during memory formation. *Science* 316:457–460.
- Josselyn SA, Tonegawa S (2020). Memory engrams: recalling the past and imagining the future. *Science* 367:eaaw4325.
- Litwin-Kumar A, Doiron B (2014). Formation and maintenance of neuronal assemblies through synaptic plasticity.
  *Nat Commun* 5:5319.
- Vogels TP et al. (2011). Inhibitory plasticity balances excitation and inhibition in sensory pathways and memory
  networks. *Science* 334:1569–1573.
- Zenke F, Agnes EJ, Gerstner W (2015). Diverse synaptic plasticity mechanisms orchestrated to form and retrieve
  memories in spiking neural networks. *Nat Commun* 6:6922.
