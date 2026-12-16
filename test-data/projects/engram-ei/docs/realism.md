# How biologically realistic is the model?

Every change made in this project, steps 1–9d, with how realistic it is. Back to the [notes](notes.md).

Each change gets one of three ratings:
- **Realistic:** a well-established mechanism, used at about the right size and timescale.
- **Plausible:** it exists in the brain, but the way it's done here is simplified or not well established.
- **Shortcut:** a modelling device to get the behaviour, with no close counterpart in the brain.

In short, most of the cellular and synaptic mechanisms are realistic. The least realistic parts are the timing and
control signals added to make memories hold and sequences step: the 100 ms delay, the clock pulses and the global
wipes.

## The base network (steps 1–5)

| Change | Rating | Why |
| --- | --- | --- |
| 1,000 exc and 250 inh cells, randomly wired, firing irregularly at about 4.5 Hz | Realistic | The 4:1 ratio and irregular firing are cortex-like. The neuron model (leaky integrate-and-fire) is a standard simplification. |
| Synapses act instantly: each spike adds its weight to the voltage at once | Simplification | Real synaptic currents last a few milliseconds (AMPA, GABA-A). This matters for timing, less for the overall results. |
| Weak exc→exc synapses (0.2 mV), learned ones capped at 1.8 mV | Realistic | The size is within measured single-connection strengths. The hard cap is idealized; real limits are soft. |
| STDP with a depression window twice the potentiation window | Plausible | Asymmetric STDP windows have been measured, but they vary with cell type and dendritic location. Hard bounds are less realistic than soft ones, but soft bounds made every weight converge here (step 2). |
| `consolidate` gate: learning on only while a memory is encoded | Plausible | Neuromodulators such as acetylcholine, dopamine and noradrenaline do gate plasticity during salient events. A single gate neuron triggered by the stimulus stands in for a real novelty or attention signal. |
| `istdp` (inhibitory plasticity holding each exc cell near 5 Hz) | Realistic | Inhibitory synapses onto pyramidal cells are plastic and track excitation (Vogels et al. 2011; D'amour and Froemke 2015). The exact target rate is a model choice. |
| Assemblies are the cells a stimulus drives | Realistic | Encoding comes from input, not a teacher. The cell sets are fixed in advance, like a fixed sensory pattern. |

## Linking and continual learning (steps 6–7)

| Change | Rating | Why |
| --- | --- | --- |
| Excitability (LTP-IE): each spike makes a cell a little easier to fire | Realistic mechanism, wrong timescale | Engram cells do become more excitable, which links memories made close in time (Cai et al. 2016). Biology works over hours; here it fades over 10 s, compressed to fit the runs. |
| Synaptic normalization: each cell keeps its total exc input fixed | Plausible | Synaptic scaling and heterosynaptic plasticity do this, but slowly (hours) and roughly. Here it is instant and exact. |
| Weight decay toward 0.2 mV over 300 s | Plausible | Synapses do decay without reactivation. It erased the memories here and isn't used. |

## Working memory (step 8)

| Change | Rating | Why |
| --- | --- | --- |
| Activity-silent holding: the memory sits in synapses, read out by a weak pulse | Realistic idea | It matches the "activity-silent" account of working memory (Mongillo et al. 2008; Stokes 2015). |
| A separate fast exc→exc layer that learns only for 1 s after a cue | Shortcut, in part | Fast Hebbian short-term potentiation exists and lasts minutes. A second set of synapses between the same cells, with its own rule, is a modelling device. |
| Anti-Hebbian inh→exc layer for competition | Plausible | Inhibitory plasticity can produce competition. A dedicated extra layer for it is a device. |
| A `forget` signal that wipes both layers between trials | Shortcut | There are signs of active resetting, but no known broadcast signal that wipes one set of synapses. |
| Clear pulse: 400 Hz at 2.5 mV to every inh cell | Shortcut | It is an experimenter's control, not a biological signal. |

## Sequences (steps 9–9c)

| Change | Rating | Why |
| --- | --- | --- |
| Compressed training, 30 ms per element | Realistic | It matches compressed sequences in theta cycles and in replay during sharp-wave ripples. |
| A separate sequence layer (`ee_seq`) | Shortcut, in part | It could stand for a different pathway or dendritic compartment, but it is really a second set of synapses with its own rule. |
| **100 ms synaptic delay clocked by weak pulses** | **Not realistic** | Delays within a local circuit are a few milliseconds, and long-range axons add a few tens at most. A rhythm such as theta is real; weak pulses to every exc cell as a clock is a simplification. The best chain still relies on this. |
| Adaptation current on exc cells | Realistic | Real cells adapt through slow potassium currents. |
| Replay gain: excitation scaled up during replay | Plausible | Low acetylcholine during rest strengthens recurrent excitation in CA3 (Hasselmo 1999). A global multiplier on one modulator simplifies that. |
| Denser assemblies, capped below the point where they keep firing | Realistic | Cortex wires in clusters, and CA3's recurrent connections are the classic basis for completion. |
| Slow NMDA-like current, with a voltage gate | Realistic | It matches NMDA timing (about 100 ms) and the magnesium block that gates it by voltage. |
| Short-term depression and facilitation (Tsodyks–Markram) | Realistic | Both are well-established synaptic properties. |
| Inhibitory pools per assembly | Plausible | Inhibition can be selective, but how specific it is in cortex is debated. |

## Disinhibition (step 9d)

| Change | Rating | Why |
| --- | --- | --- |
| VIP-like switch cells that inhibit inhibitory cells | Realistic motif | The VIP → SST → pyramidal disinhibition circuit is well established. |
| Switch cells driven by the assembly itself | Plausible at best | In cortex, VIP cells are driven mostly by top-down inputs and acetylcholine, not mainly by local pyramidal cells. |
| Depressing input to the switch cells, plus adaptation | Plausible | Adaptation fits. The depressing input was chosen for stability; whether pyramidal → VIP synapses depress in cortex hasn't been checked. |
| Each assembly's own inhibitory cells ("inhibitory engram") | Plausible concept, hand-built | Inhibitory engrams matched to excitatory ones are proposed (Barron et al. 2017). Here they are wired by hand with fixed weights; in that theory they would form through inhibitory plasticity. |
| Global disinhibition onto all inh cells | Realistic | VIP effects are often broad, and that is exactly why it wasn't selective. |

## Engine and tooling, not biology

`wiring=by_name`, saved and partly loaded weights, test-only protocols and the voltage gate's implementation are
engineering only. They change no claim about biology.

## Overall

- **The cellular and synaptic mechanisms are mostly realistic:** the balanced network, STDP, inhibitory plasticity,
  excitability, adaptation, short-term plasticity, the NMDA-like current, clustered assemblies and the VIP motif.
- **The shortcuts are mainly control and timing devices:** the 100 ms delay and the clock pulses; the separate
  synapse layers, for working memory and for sequences; the global wipe and clear pulse; the single gate neuron;
  and the hand-wired assembly-specific inhibition.
- **The two biggest** are the 100 ms delay, which a slow current trained with gaps could replace, and the
  working-memory wipe, where a realistic version would let the fast trace fade on its own or be overwritten by the
  next cue.

Updates to this page should follow new steps in the notes.
