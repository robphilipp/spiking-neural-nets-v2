# nemotode: the C. elegans nervous system as a spiking network

`test-data/examples/nemotode.boo` (in the app: Network page › Open an example › **nemotode**) is the nervous system of
a *Caenorhabditis elegans* hermaphrodite, the worm's "female" form (the male has 385 neurons): all **302 neurons**, at
their real positions, wired as in the published connectome, and the 95 muscles of its body. This note says where it
comes from, how it was built and tuned, how to drive it, and what it can't do.

The network is worked on in a repository of its own, `robphilipp/snn-worm`; the copies here (the example, and the tests'
sample in `test-data/samples/worm`) are brought up to date from it, last in December 2026. The notes in its
`nemotode/docs`, which the comments in the network refer to, explain it with diagrams, and also have what was tried
without success.

| | |
|---|---|
| Neurons | 302 (all of the hermaphrodite's, including its sensory neurons) |
| Muscles | 95, of the body wall: 48 along the back, 47 along the belly |
| Synapses | 6,982: 3,641 chemical connections and 1,090 gap junction pairs (both directions) between neurons, 892 from neurons onto muscles, 96 gap junction pairs between muscles, and 76 assumed (below) |
| Sets | 19, by sense and role (below) |
| File | 7,624 lines, generated, then edited by hand for signs and tuning (each neuron's and connection's line carries its source data as a comment) |

## Sources

All public, through the OpenWorm project:

- **Connectome**: Cook, S. J. et al. (2019), "Whole-animal connectomes of both *Caenorhabditis elegans* sexes",
  *Nature* 571:63–71, as the hermaphrodite edge list in OpenWorm's c302:
  [`c302/data/herm_full_edgelist.csv`](https://github.com/openworm/c302/blob/master/c302/data/herm_full_edgelist.csv)
  (source, target, count, `chemical` or `electrical`).
- **PLM's connections**: the paper's own tables (SI 5, corrected July 2020), from OpenWorm's ConnectomeToolbox. The edge
  list has none of the chemical connections of PLM, the touch neurons of the tail, and lacks some of its gap junctions.
- **Neuron types and transmitters**: owmeta's export in c302,
  [`c302/data/owmeta_cache.json`](https://github.com/openworm/c302/blob/master/c302/data/owmeta_cache.json)
  (`neuron_info`: sensory / interneuron / motor, and neurotransmitters).
- **Positions**: the soma of each neuron's morphology in OpenWorm's CElegansNeuroML,
  [`CElegans/generatedNeuroML2/<name>.cell.nml`](https://github.com/openworm/CElegansNeuroML/tree/master/CElegans/generatedNeuroML2)
  (segment 0, in µm). The repository's `CellsOnly.net.nml` places every cell at the origin, so the positions come from
  the 302 morphology files.

## How the data became a network

- **Names**: the edge list zero-pads motor neuron numbers (`AS01`, `VB03`); the neuron table doesn't (`AS1`,
  `VB3`). Names were normalized to the neuron table's.
- **Muscles**: the 95 of the body wall are cells of the types `dorsal_muscle` (MDL, MDR) and `ventral_muscle` (MVL,
  MVR), numbered from the head. The neurons' connections onto them weigh 1 mV per synapse counted, up to 12 mV: a
  choice, as at the neurons' 0.2 mV the muscles behind the head hardly fire. The connectome has 924 of them; 32 are left
  out, from the head neurons SMD onto muscles behind the head, as they made the whole body swing along with the head.
  Neighboring muscles are joined by its 96 pairs of gap junctions, weighed like the neurons'. The muscles' positions are
  estimates. The 5 gap junctions between muscles and neurons, and connections onto the muscles of the pharynx, the vulva
  and the gut and other end organs, are left out.
- **The body**: a tube around it all (`shape`), which bends as the muscles pull (`body`), slowly, for a smooth
  crawl at a real worm's pace. The head neurons SMD feel the bend of the head (`stretch`), which makes the rhythm. The
  motor neurons for crawling forward, DB and VB, feel the bend just ahead of them, so it passes on toward the tail. The
  strengths and the body's speed are tuned.
- **AVA quiets DB and VB**, through 36 connections that the connectome doesn't have (`type=assumed_connection`, 12 mV).
  In the worm these neurons fall silent when it goes backward, even with the body held bent (Wen et al. 2012, *Neuron*
  76:750–761), but how isn't known. Without it, the bend would send the worm forward when it shouldn't.
- **Chemical synapses** (3,641 neuron-to-neuron connections): one connection each, `type=chemical` (1 ms synaptic
  delay), weight **0.2 mV per synapse** counted in the electron micrographs, up to 12 mV. Counts average 5.7 and
  reach 71.
- **Gap junctions**: the language has no electrical synapses, so each becomes a fast excitatory synapse,
  `type=gap` (0.1 ms delay, `sign=excitatory`), weight **0.3 mV per junction**, up to 6 mV. The edge list gives
  them in both directions; the 5 listed one way only were mirrored. With PLM's from the paper's tables that makes 2,181
  directed connections, 1,090 pairs. The 7 chemical connections from RIM onto AVA, AVE and AIB are left out: the first 4
  in favor of assumed ones that inhibit later (see Assumed connections), the 3 onto AIB as RIM would start reversals by
  way of AIB too, which it doesn't in the worm. So are the 4 from AVB onto AVA: silencing AVB doesn't change AVA in the
  worm (Meng et al. 2024, *Science Advances* 10:eadk0002; read in full).
- **Signs**: the GABAergic neurons (DD1–6, VD1–13, RMED/L/R/V, RIS, AVL, DVB, RIBL/R) use the `gabaergic` neuron type
  (`inhibitory=true`), so their chemical synapses inhibit. All others excite, except for 61 connections whose synapse
  type inhibits, and 64 of the assumed ones (see Assumed connections). (Gap junctions excite whatever the sender.)
- **Autapses**: 47 neurons connect to themselves in the data; those connections have `self=true`.
- **Unconnected**: CANL and CANR have no connections in this dataset; they're included all the same.
- **Positions**: the morphologies' long axis is y. To lay the worm across the 3D view, the file uses **x = along
  the body** (head at negative x, about −310 µm, to the tail at about +410 µm), **y = ventral to dorsal**, and
  **z = left to right**. (A rotation of the data: distances, and so conduction delays, are unchanged.)
- **Activity without input**: the worm crawls. The command neurons AVB get a random input of their own all the time
  (`background`: 2 mV, 1,000 times a second), and fire at about 70 Hz. AVA and AVE get 0.25 mV, 480 times a second: a
  push of 6 mV on average, below their threshold of 10. With what the crawling adds, the worm goes backward by itself
  for about a second, 3 to 4 times a minute (real worms: about 2). SMD gets a push of 6 mV, too.

## Sets

Use them in connections, or as a guide to which neurons to stimulate:

| Set | Neurons | What they sense or do |
|---|---|---|
| `sensory`, `interneurons`, `motor` | 111, 119, 147 | owmeta's classification (a neuron can be in more than one) |
| `chemosensory` | ASE, AWA, AWB, AWC, ASH, ADL, ASK, ASI, ASJ, ADF, ASG, PHA, PHB | smell, taste, pheromones |
| `olfactory` | AWA, AWB, AWC | volatile odours |
| `salt` | ASE | water-soluble attractants |
| `thermosensory` | AFD | temperature |
| `touch_anterior` | ALML, ALMR, AVM | gentle touch to the front |
| `touch_posterior` | PLML, PLMR | gentle touch to the back (PVM is left out: it can't cause a response by itself) |
| `nociceptive` | ASH, ADL, FLP, PVD | harsh touch and noxious stimuli |
| `nose_touch` | OLQ, IL1, CEP | touch to the nose |
| `oxygen_co2` | URX, AQR, PQR, BAG | oxygen (URX, AQR, PQR) and CO₂ (BAG) |
| `command_interneurons` | AVA, AVB, AVD, AVE, PVC | locomotion commands: AVA, AVD, AVE backward; AVB, PVC forward |
| `forward_motor` | VB1–11, DB1–7 | excitatory motor neurons for crawling forward |
| `backward_motor` | VA1–12, DA1–9 | excitatory motor neurons for crawling backward |
| `inhibitory_motor` | DD1–6, VD1–13 | GABAergic motor neurons that relax the opposite muscles |
| `pharynx` | I1–I6, M1–M5, MC, MI, NSM | the feeding system, nearly separate from the rest |
| `dorsal_muscles` | MDL1–24, MDR1–24 | body muscles along the back |
| `ventral_muscles` | MVL1–23, MVR1–24 | body muscles along the belly |

(A class name stands for its left/right, dorsal/ventral or numbered members: `ASH` is ASHL and ASHR.)

## Tuning the weights

The per-synapse weights decide whether activity stays near where it starts or takes over the whole worm. They were
chosen by driving one sense at a time and measuring every group's firing rate (Poisson input into every neuron of a
set at 20 Hz per neuron, 12 mV per event; 5 s of simulated time):

| Weights (mV per synapse / per junction) | What happened |
|---|---|
| 1.0 / 0.5 | Runaway: whatever was driven, every group fired at about 70 Hz (all but the pharynx). |
| 0.5 / 0.25 | Still widespread: noxious input drove every group to 20–80 Hz. |
| 0.3 / 0.15 | Contained, and noxious input favored backward movement (backward motor 28 Hz, forward 9 Hz), but touch reached nothing. |
| 0.2 / 0.1 | Specific (noxious: command interneurons 27 Hz, backward motor 6.5 Hz, forward 0.5 Hz), but odours and touch barely got through. |
| √count scaling (several scales) | Didn't help touch. |
| 0.2 / 0.6 to 1.0 | Touch got through, but strong gap junctions made the whole worm fire together: forward and backward alike. |
| **0.2 / 0.3** | **Chosen**: specific, senses reach the command interneurons, never self-sustaining (below). |

These runs came before the signs and tuning of the next section.

Touch is the hard case: the touch receptor neurons excite their command interneurons mostly through a few gap
junctions (PLMR→PVCR 8 junctions, PLML→PVCL 4), which matter in the worm but carry little weight here. Part of the
reason was found later: PLM's chemical connections were missing (see Sources).

## Signs that depend on the receiver

A transmitter excites or inhibits depending on the receiving neuron's receptors, which the connectome doesn't give.
With all but the GABA synapses excitatory, the command interneurons excited each other so strongly that they fired as
one group, and any touch drove backward and forward movement alike. These connections now inhibit; their weights are
the same as before:

| Connections | Synapse type | Evidence |
|---|---|---|
| ALM, AVM onto PVC, AVB (7) | `glutamate_inhibitory` | Presumed from behavior: touching the head stops forward movement. Not measured. |
| PLM onto AVA, AVD, VA9 (8) | `assumed_inhibitory` | **An assumption**, proposed for AVA and AVD, but not measured. It matters: if they excite, touching the tail makes the worm go backward. |
| PHB onto AVA (4) | `glutamate_inhibitory` | Good: stimulating the tail inhibits AVA through the chloride channel AVR-14 (Gat et al. 2023, *Cell Reports* 42:113075; read in full). |
| PVP onto AVA (4) | `acetylcholine_inhibitory` | Good: recorded in AVA; the chloride channels ACC-1 and ACC-4 (Zhang et al. 2025, *Nature Communications* 16:4405; read in full). |
| ASEL onto AIB (2) | `glutamate_inhibitory` | Fair: activating ASEL is reported to inhibit AIB. |
| ASER onto AIY (2) | `glutamate_inhibitory` | Weak: partly from a model, and said to depend on the salt that the worm is used to. If they excite, falling salt drives the worm forward. |
| AIB onto RIM (4) | `glutamate_inhibitory` | Good: recorded in RIM; AVR-14 too (Piggott et al. 2011, *Cell* 147:922–933; read in full). |
| AIY onto AIZ (2) | `acetylcholine_inhibitory` | Good: AIZ's response needs the chloride channel ACC-2 (Li et al. 2014, *Cell*). |
| RIM onto AVB (4) | `tyramine_inhibitory` | Good: tyramine opens the chloride channel LGC-55 in AVB (Pirri et al. 2009, *Neuron* 62:526–538). |
| SAA onto RIM (8) | `acetylcholine_inhibitory` | Good: RIM has a chloride channel that acetylcholine opens, of LGC-47 and ACC-1, and SAA is the likely sender (Kumar et al. 2024, *iScience* 27:110776; Huo et al. 2024, *PNAS*, 10.1073/pnas.2410789121). |
| AVA onto PVC (4); PVC onto AVA, AVD, AVE (12) | `assumed_inhibitory` | **An assumption**, so that the two groups compete. Gene expression predicts inhibition only for PVC onto AVE (Fenyves et al. 2020, *PLoS Computational Biology* 16:e1007974). |

RIBL and RIBR became `gabaergic` neurons, which makes their 37 chemical connections inhibit: RIB makes GABA (Gendrel et
al. 2016, *eLife* 5:e17686), though owmeta gives no transmitter for it. That it inhibits AVE and AVA is inferred from
this, not measured.

Apart from those marked as read in full, the evidence was read in abstracts and search extracts.

Five groups of gap junctions were tuned as well, marked `tuned` on their lines. None of these changes comes from
the connectome:

- **Anterior touch neurons and AVD: doubled.** Without the wrong excitation of PVC and AVB, head touch hardly reached
  the command interneurons.
- **PVC and AVA, and PVC and the backward motor neurons (VA, DA): a quarter.** As excitation both ways, they make the
  forward side drive the backward one.
- **RIM onto AVA and AVE: doubled**, so that RIM starts a reversal, as in the worm.
- **AWB with AUA and RMG: 8 mV**, so that a repellent smell turns the worm around, by the way that Filipowicz et al.
  2022 found (*BMC Biology* 20:229; read in full).

Some chemical connections are stronger than their synapses say, marked `tuned` too:

- **PVC onto AVA, AVD and AVE: doubled**, or a strong chemical at the tail goes backward too often.
- **AIB onto AVA and AVE: 12 mV** (4 connections), so that falling salt gives a reversal.
- **PLM onto AVA and AVD: 8 times**, up to 12 mV (7 connections), or touch at the tail goes backward.
- **ASER onto AIB: 1.5 times** (2 connections), so that a small fall of salt gets through.
- **AUA and RMG onto AVA, AVD and AVE: 3 and 6 times** (10 connections), for the same reason.
- **RIA onto SMD and RMD: half** (20 connections), or a strong attractive smell bends the head so much that the worm goes
  backward.
- **AWA onto AIY: 12 mV** (3 and 8 synapses). AIY quiets AIZ, which would pass an attractive smell on to AIB, and the
  worm would go backward.

## Assumed connections

The connectome doesn't have these 76. They stand for what the worm does in ways that are not known, or that this network
can't do:

| Connections | Synapse type | What they are for |
|---|---|---|
| AVA onto DB and VB (36) | `assumed_connection` | Quiets the forward motor neurons when the worm goes backward. 12 mV, so that a crawling worm can turn around |
| AVA onto SMDV, SMDD, RIV (12) | `assumed_connection` | Holds back the neurons that bend the head during a reversal |
| AVA onto SMDV, RIV (8) | `assumed_slow` | Excites them 0.8 s later, so that a reversal ends in a turn to the belly |
| PVC onto SMDV, RIV (8) | `assumed_slow_inhibitory` | Keeps touch and chemicals at the tail from ending in a turn |
| RIM onto AVA and AVE (8) | `assumed_slow_inhibitory` | RIM starts a reversal through its gap junctions, and holds reversals back 0.8 s later, through these. Both are measured, the second as glutamate through the channel AVR-14 in AVA and AVE (Li et al. 2023, *Frontiers in Molecular Neuroscience* 16:1228980; read in full); the 0.8 s are a choice. They replace 4 chemical connections, which would excite |
| AIB onto AVA and AVE (4) | `assumed_excitatory` | With the 4 of the connectome, AIB excites both AVA and both AVE, so that falling salt gives a reversal. Little evidence |

**What this doesn't fix:**

- **Temperature and the smells of AWC** (AFD, AWC) reach the interneuron AIY, but hardly anything gets to the motor
  neurons. On the way AIY inhibits AIZ, and inhibition carries no signal onto a neuron that is silent at
  rest, as most are here.
- **Without RIM** the worm goes backward by itself 5 times as often, much as measured in the worm, but also for a little
  longer. In the worm it is for less long.
- **Rising salt and attractive smells work by a detour** (ASEL, AWA): they bend the head, which DB and VB feel, so they
  drive the worm forward.
- **AVA, with a chemical at the tail.** In the worm, the tail's chemical sensor PHB quiets AVA, also when there is a
  chemical at the head. Here it inhibits AVA, but PHB and PHA also excite it through other paths, and it gets more
  active. The behavior comes out right all the same: the tail weakens the escape that ASH drives without cancelling it
  (see the table below).

## What the chosen network does

The worm crawls, and the input comes on top of that: after 3 s, for 2 s, to a whole set, 20 Hz per neuron unless it says
otherwise, 12 mV. Mean firing rate per group over the last 1.8 s, averaged over 20 seeds, with the signs and tuning above:

| Input | All neurons (without the muscles) | Command interneurons | Backward motor | Forward motor | Muscles |
|---|---|---|---|---|---|
| none | 5.2 Hz | 24.2 Hz | 7.8 Hz | 12.2 Hz | 18.1 Hz |
| `nociceptive` (ASH, ADL, FLP, PVD) | 9.9 Hz | 44.4 Hz | 23.5 Hz | 2.5 Hz | 23.6 Hz |
| `olfactory` (AWA, AWB, AWC) | 7.9 Hz | 30.6 Hz | 12.7 Hz | 7.1 Hz | 23.3 Hz |
| an attractive smell (AWA) | 6.0 Hz | 24.4 Hz | 7.9 Hz | 11.9 Hz | 20.6 Hz |
| a repellent smell (AWB) | 6.4 Hz | 28.3 Hz | 10.9 Hz | 9.3 Hz | 20.1 Hz |
| `thermosensory` (AFD) | 5.6 Hz | 24.5 Hz | 8.0 Hz | 11.8 Hz | 18.9 Hz |
| salt rises (ASEL) at 50 Hz | 5.7 Hz | 24.0 Hz | 7.6 Hz | 12.1 Hz | 19.7 Hz |
| salt falls (ASER) at 50 Hz | 6.3 Hz | 31.4 Hz | 13.7 Hz | 6.8 Hz | 19.6 Hz |
| a chemical at the head (ASH) at 50 Hz | 7.7 Hz | 35.6 Hz | 16.5 Hz | 4.9 Hz | 21.4 Hz |
| a chemical at the tail (PHA, PHB) | 6.5 Hz | 27.9 Hz | 8.4 Hz | 13.3 Hz | 18.2 Hz |
| a chemical at the head and the tail (ASH, PHA, PHB) at 50 Hz | 10.6 Hz | 41.2 Hz | 17.4 Hz | 7.2 Hz | 23.0 Hz |
| `touch_anterior` at 50 Hz | 6.6 Hz | 27.6 Hz | 10.5 Hz | 10.3 Hz | 19.0 Hz |
| `touch_anterior` at 100 Hz | 7.2 Hz | 29.6 Hz | 12.2 Hz | 8.8 Hz | 19.6 Hz |
| `touch_posterior` at 50 Hz | 6.5 Hz | 26.8 Hz | 7.8 Hz | 13.7 Hz | 18.3 Hz |
| `touch_posterior` at 100 Hz | 7.2 Hz | 28.5 Hz | 8.8 Hz | 13.7 Hz | 18.4 Hz |

So the side that fires more is the way the worm goes. Without input it crawls forward. Noxious input, touch and a chemical
at the head, falling salt and a repellent smell turn it around, in 18 to 20 of 20 runs. Touch at 50 Hz does so in only 11.
Touch and a chemical at the tail, rising salt and an attractive smell keep it going forward, in all 20. Temperature
changes little. The three smells together go backward. When an input that gives a reversal ends, the head leans to the
belly for about 2 s, though the crawling itself swings it far more.

## Driving it in the app

1. **Network page**: Open an example › **nemotode**, then **Apply**.
2. **Run page**, before **Build** (background input is added when the network is built; change it afterwards and
   Build lights up to say it needs a rebuild):

   | Setting | Value |
   |---|---|
   | Background input | on |
   | Neurons starting with | a sensory class, e.g. `ASH` |
   | Hz per neuron | `20` (`ASH` alone: `50`; touch: `50`–`100`) |
   | mV | `12` (above the 10 mV threshold: every input event fires its neuron, refractory period permitting) |
   | Shards, Seed | 2, 1 (the defaults) |

3. **Build**, then **Start** (speed ×1, or *As fast as possible*).

The run checked in the app used exactly this with `ASH` at 20 Hz, before the muscles were added: 302 neurons, 5,811
synapses, bursts spreading through the network, nothing dropped.

Background input and stimulation pick neurons by **name prefix**, not by set, so only some rows of the table above
can be repeated exactly:

| Row | Driven in the measurement | "Neurons starting with" | Same? |
|---|---|---|---|
| odours | AWA, AWB, AWC | `AW` | yes |
| temperature | AFD | `AFD` | yes |
| anterior touch | ALM, AVM | `ALM` | ALM only |
| posterior touch | PLM | `PLM` | yes |
| noxious | ASH, ADL, FLP, PVD | `ASH` | ASH only: a weaker response than the table |

To single out a neuron, use **Stimulate neurons starting with** (e.g. `ASHL`, 10–15 mV) during a run.

### Touching the tail (or the head)

The tail's gentle-touch neurons are PLML and PLMR (the `touch_posterior` set); the head's are ALML, ALMR and
AVM (`touch_anterior`).

**With the mouse.** On the Run page's 3D view, turn on **Touch** and press on the body during a run. The touch neurons
that feel that spot get 100 Hz of input for as long as you press, and the body bends as the muscles answer. PLM feels
the back half of the body and the tail, ALM and AVM the front.

**How it was tested.** Not in the app, but with the `spikes run` command and an input file for each set: it built the
network, gave steady Poisson input to every neuron of the set (12 mV per event, at 20, 50 and 100 Hz per
neuron), ran it as above with each of 20 seeds, and recorded the spikes of each group. Without input
they are 24.2, 7.8 and 12.2 Hz, as the worm crawls:

| Input to the touch neurons | Command interneurons | Backward motor | Forward motor |
|---|---|---|---|
| tail (`touch_posterior`), 20 Hz | 25.3 Hz | 7.7 Hz | 13.0 Hz |
| tail, 50 Hz | 26.8 Hz | 7.8 Hz | 13.7 Hz |
| tail, 100 Hz | 28.5 Hz | 8.8 Hz | 13.7 Hz |
| head (`touch_anterior`), 50 Hz | 27.6 Hz | 10.5 Hz | 10.3 Hz |
| head, 100 Hz | 29.6 Hz | 12.2 Hz | 8.8 Hz |

**Repeating it in the app.** Background input, set before **Build**:

| Setting | Tail | Head |
|---|---|---|
| Background input | on | on |
| Neurons starting with | `PLM` | `ALM` |
| Hz per neuron | `50`–`100` | `50`–`100` |
| mV | `12` | `12` |

Then **Build** and **Start**, and follow `PVC`, `AVA`, `AVD` and the motor neurons (`VA`, `VB`, …) in the raster's
**Show neurons starting with**. At the head the prefix leaves out AVM, which the test drove too, so expect a much
weaker response than the table there.

**A single tap isn't enough.** One **Stimulate** (`PLM`, 12 mV) fires PLML and PLMR once each, but that doesn't reach
the next neuron: their gap junctions onto PVC carry 1.2 mV (PLML, 4 junctions) and 2.4 mV (PLMR, 8), and their
strongest connection, onto PVR, 4.5 mV, against a 10 mV threshold. It takes sustained input for those to add up.

**The direction is right, on average.** A real worm crawls forward when its tail is touched, and backward when its head
is. So it does here at 100 Hz, in 19 of 20 runs for the head and in all 20 for the tail: touching the head turns the
crawling worm around, and touching the tail keeps it going, a little faster. Both groups of motor neurons fire either way.

### Watching the response

The Run page shows spikes and the population rate, not per-group rates. Type a prefix in the raster's **Show
neurons starting with** to follow one group:

- `AVA` (backward command), `AVB` (forward command), `PVC`;
- `VA` or `DA` (backward motor), `VB` or `DB` (forward motor);
- `MD` (muscles along the back), `MV` (along the belly);
- the driven sensory neurons themselves (`ASH`, …).

In the 3D view the worm is long and thin (its neurons span about 720 µm along the body and 125 µm across):
scroll to zoom into the head, where most neurons are; hover a neuron for its state, click it to inspect it.

## Sensory neurons, input neurons and tonic firing

**The worm's own sensory neurons are in the network.** ASH, AWC, AFD, ALM, PLM and the other sensory neurons are
part of the 302 (111 of them are in the `sensory` set), with their real connections. A stimulus goes straight into
them, by name prefix (`ASH`, `PLM`, …).

**No extra input neurons were added.** When the network was made, one option was to add input neurons that aren't
part of the worm, such as "chemical gradient", "touch front", "touch back" or "temperature", each wired onto the
worm's sensory neurons for that sense. They would give the app's sensors, or the Run page's stimulation, one named
place to feed a stimulus in. The choice was to leave them out and keep the network to the worm's own 302 neurons.

**Only AVB is driven from inside.** Every neuron uses the default dynamics, `monostable_integrator`: it fires only when its
input pushes it over the 10 mV threshold, then resets. AVB gets a random input of its own that does so all the time
(`background`), which makes the worm crawl. That of AVA and AVE is too weak to fire them alone. All other activity comes
from these, or from what is fed in (background input, stimulation or sensors).

For steady or tonic activity:

- **Steady input of its own**: `background` in the network file, as AVB has it.
- **Steady input from outside**: background input on a sensory class makes those neurons fire continuously at about the rate
  set, as if the stimulus were always there. That's how the tests above drove the network.
- **Tonic dynamics**: giving sensory neurons `dynamics=bistable_integrator` makes them switch into steady firing at
  `tonic_rate` once excited, until their potential decays below `tonic_off_threshold`: a memory of a strong
  stimulus, not a model of any particular worm neuron.

Some real C. elegans sensory neurons do signal tonically; the oxygen-sensing URX neurons are the usual example,
while oxygen stays high. But most of the worm's neurons use graded potentials rather than spikes, so tonic firing
here would be a modeling choice, not something the connectome provides.

## Spikes and graded potentials

Most C. elegans neurons don't signal with all-or-nothing electrical pulses the way the neurons in this model do.

- **Spiking neurons** (most vertebrate neurons, and every neuron here) add up their inputs until the membrane
  potential crosses a threshold, then fire a brief spike of fixed size (an action potential) and reset. Below
  threshold they send nothing; a stronger input means more spikes, not bigger ones. In biology, voltage-gated
  sodium channels make the spikes.
- **Graded-potential neurons** have no threshold or pulse: their membrane potential rises and falls smoothly with
  their input, and they release transmitter continuously, more the more depolarized they are. The signal is the
  voltage level itself, an analogue signal rather than a train of pulses. C. elegans has no classic voltage-gated
  sodium channels, and recordings from most of its neurons show this graded behavior.
- **Exceptions**: some C. elegans neurons have been recorded firing all-or-none spikes. The best known is the
  odour-sensing AWA, which fires calcium-based action potentials (Liu et al., *Cell*, 2018); the body-wall muscles
  fire action potentials too. Hence "most", not "all".

**And vertebrates?** They use graded potentials too, in two ways:

- **Every neuron is graded on its input side.** Transmitter arriving at a synapse makes a small, graded change in
  the receiving neuron's potential (a synaptic potential), whose size depends on how much arrived and which fades
  with time and distance. A spiking neuron adds these up across its dendrites and cell body, and only where the sum
  crosses threshold (usually at the start of the axon) does it fire. A typical vertebrate neuron is graded inside
  and spikes at its output, and so are this model's neurons: the potential rises and decays smoothly, and only the
  output is a spike.
- **Some vertebrate neurons never spike.** In the retina, rods and cones, bipolar cells, horizontal cells and many
  amacrine cells signal only with graded potentials, releasing transmitter continuously through "ribbon" synapses
  built for steady release; the first spikes in the visual pathway are the retinal ganglion cells' (the optic
  nerve). In the inner ear, the hair cells (sound and balance) are graded too; the auditory nerve fibres they drive
  spike.

Graded signaling is common in invertebrates generally (insects, crustaceans), not just worms; vertebrates use it
mostly where signals are local and short-range. Spikes take over where a signal must travel far along an axon,
because a spike doesn't fade with distance.

**What it means for this network**: the wiring is the worm's, the signaling isn't, which explains some of what the
tests showed:

- **Weak inputs don't spread.** In the worm, a small depolarization of PLM passes on to PVC through gap junctions
  and graded release. Here nothing passes unless PLM spikes, and then each spike adds only 1.2–2.4 mV to PVC's
  10 mV threshold: a single tap on the tail doesn't get through, and touch needs 50–100 Hz of input.
- **Gap junctions** in the worm pass current continuously, both ways; here they only carry spikes.
- **Strength is coded differently.** A stronger stimulus means a higher sustained voltage in the worm, a higher
  spike rate here. Rates are the closest analogue, so the useful readout is how fast the command interneurons and
  motor neurons fire, not exact spike timing.

The language has no graded (non-spiking) neurons. For more graded-like behavior in a spiking model, signaling can
be made more rate-like (lower thresholds, more membrane noise, weaker but more numerous inputs); a non-spiking
neuron type would be a change to the language and engine.

## What adding graded neurons would involve

Not implemented: a list of what it would take. The engine is event-driven (neurons exchange discrete spike
messages; between events each neuron's state is computed exactly, in closed form, with no clock ticks), and a graded
neuron's output is continuous. Most of the work follows from turning a continuous signal into events.

**1. Decisions to make first**

- **Continuous output as events.** Most likely "send on change": a graded neuron sends its new level only when it
  has moved by more than a step (say 0.1 mV), and at most so often. Sampling at a fixed rate would bring back the
  clock ticks the engine avoids. The step trades accuracy for message volume.
- **The transfer function**: how much a graded neuron releases at a given voltage (e.g. a sigmoid: slope,
  half-activation voltage, maximum).
- **The gap junction model**: true electrical coupling, current ∝ the voltage difference, both ways.
- **Mixing kinds**: a graded neuron receiving a spike gets a graded bump; a spiking neuron receiving graded input
  gets a sustained current.

**2. Neuron model (`spikes-model`)**

- A new kind of dynamics, `Graded`: continuous voltage, no threshold, refractory period or rise delay; output from
  the transfer function.
- New closed-form solutions for neurons driven by steady currents (today input is a series of instantaneous kicks;
  with graded input it's a current, constant between updates: a leaky integrator then relaxes toward input × τ, and
  resonators change too).
- New threshold-crossing prediction for spiking neurons under steady current (`crossing.rs`), so they still fire at
  the exact moment between events.
- Self-scheduled updates for graded neurons, to emit "my level changed" while they relax without input (when will
  the voltage next have moved one step?).
- Graded synapses: a sustained current, weight × the sender's release level, maybe with its own time constant.
  Stochastic release (per spike) wouldn't apply, or would need a rate-based version.
- Gap junctions: current = conductance × (V_other − V_self) on both sides, so each side must know the other's
  voltage.

**3. Network and messaging (`spikes-network`, `tempo-runtime`)**

- A new message kind carrying a level, alongside spikes, through the same routes and delays.
- On each receiving neuron, a table of the latest level from each graded input (more memory per synapse).
- Gap junctions need short delays to stay stable (coupling through delayed messages can oscillate when it's
  strong), and short delays shrink the shards' lookahead, slowing multi-shard and cluster runs.
- Message volume: a graded neuron near its active range could send far more messages than a spiking one: to be
  benchmarked (like the weight-change flood in learning networks).

**4. Learning and modulation**

- STDP is defined on spike timing: graded synapses need another rule, or no learning at first.
- Modulator release is per spike today: graded neurons would release in proportion to their activity over time.
- Receptor gains would apply to graded currents as well as spikes.

**5. Description language (`spikes-dna`)**

- New keys: `dynamics=graded` and its settings (time constant, transfer function, update step), a way to mark a
  synapse graded, and a real electrical synapse (gap junction conductance).
- Schema entries and long help for each (a test requires it); validation. The editor's completions and hovers
  follow from the schema.

**6. Engine services (`spikes-session`, API, client)**

- Neuron state and inspection: a level rather than a spike count.
- Protocol types and the generated TypeScript types.
- Snapshots and saved runs: the new state.
- Recordings, replay and Parquet export: level changes as well as spikes.
- Cluster: the new message kind through the inter-node codec; lockstep runs must stay exact.

**7. Live views and UI**

- Frames need a way to carry levels (today: spikes, and membrane traces for selected neurons).
- Graded neurons never spike, so they'd be blank in the raster and rate chart: they need another display (e.g. a
  heat map of levels).
- The 3D view flashes neurons on spikes: graded ones would need coloring by voltage.
- Small adjustments to the network preview, Deployment page and Inspector (its membrane chart already works).

**8. Tests and documentation**

- Model tests comparing the closed-form solutions with a fine-step numerical simulation.
- Identical results across shard counts and on a cluster; save and restore giving the same run.
- Benchmarks of message volume and live-view load.
- End-to-end tests; docs; an updated nemotode (graded by default, AWA spiking, true gap junctions).

**9. A phased order**

1. Graded neurons and graded chemical synapses (send on change), with 3D coloring by voltage and inspection.
2. True gap junctions (the delay and stability questions).
3. Recordings, replay and cluster support.
4. Learning and modulation for graded synapses.

Phase 1 holds most of the hard modeling (the closed-form solutions, threshold crossings under steady current,
self-scheduled updates); gap junctions are the riskiest for speed, because they need short delays.

## Gap junctions as tonic spikes?

Could a gap junction current be modeled with tonic spikes arriving at a receiving neuron that has no refractory
period? Partly: it's a known way to approximate a continuous signal with spikes (rate coding), and it would reuse
most of the engine. But it has costs, and on its own it covers only half of the current.

**The current has two parts.** Into neuron B, I = g × (V_A − V_B), with g the junction's conductance:

- **g × V_A** depends on the other neuron: tonic spikes could carry it. If A fires at a rate proportional to its
  voltage, r = k × V_A, and each spike adds w mV to B, B's leaky membrane averages them into a drive of
  w × r × τ ∝ V_A.
- **−g × V_B** depends only on B: no spikes needed. It's extra leak on B: each junction shortens B's decay time
  constant (1/τ_eff = 1/τ + g/C), a fixed setting worked out when the network is built.

So tonic spikes in, plus extra leak, reproduce the coupling on average, each side doing the same for the other.

**No refractory period on the receiver.** In this model, input arriving during the absolute refractory period is
thrown away (an integrator is held at rest), while a real gap junction current keeps flowing. Either the receiver
needs a refractory period of 0, or, better, the model keeps integrating input during the refractory period and only
stops the neuron from firing.

**The problems:**

- **No neuron fires at a rate set by its voltage.** The bistable integrator's tonic rate is fixed. Sending these
  spikes needs a new kind of output, with a firing interval of 1/(k × V): a small change to the model, but a change.
- **Noise.** The receiver gets discrete kicks, not a smooth current. Smoothing needs small, frequent kicks:
  representing 10 mV in 0.1 mV kicks with a 50 ms time constant takes about 2,000 spikes a second per junction. For
  nemotode's 1,090 pairs, both ways, that's over 4 million messages a second, sent all the time, even when nothing
  changes (send on change sends nothing while voltages hold).
- **Lag.** A change in A's voltage only shows as a change of spike interval, so the coupling responds at least one
  interval late; real gap junctions are nearly instantaneous.
- **Negative voltages** can't be negative rates: below rest, A would need a baseline rate with an offset subtracted,
  or a second, inhibitory spike train.
- **These "spikes" aren't spikes.** They would flood the raster and rate chart, set off STDP, fire modulator
  releases and fill recordings, so they'd need to be a separate kind, left out of all of those.

**A better variant, using what exists.** The engine's spike message already carries an amplitude (the sender's
spike potential, which the receiver multiplies by the weight). So rather than many identical spikes at a varying
rate, a neuron could send a few "spikes" whose amplitude carries the value, whenever its voltage has moved by a step:
send on change (above), reusing the existing message. It's far cheaper than tonic trains and exact up to the step.
Neuromorphic chips such as Intel's Loihi 2 do this with "graded spikes" that carry a value.

**In short**: tonic spikes, plus extra leak, plus input during the refractory period, would give a workable but
noisy and slow approximation of gap junctions without new message types. Amplitude-carrying spikes sent on change
give the same, more accurately and at a fraction of the traffic, for about the same model changes.

## Limits

- **Spikes, not graded potentials.** Most C. elegans neurons signal with graded potentials; few spike (see Spikes
  and graded potentials). This is a spiking abstraction of the real wiring, not a model of the worm's physiology.
- **Signs.** Apart from the GABAergic neurons, only 61 of the connectome's connections inhibit, 24 of them by assumption
  (see Signs that depend on the receiver). In the worm, many more glutamatergic (and some cholinergic) synapses do.
  Noxious input drives forward motor neurons too, if less.
- **Senses that don't get through.** Temperature and the smells of AWC mostly stop at the interneurons, and a chemical at
  the tail doesn't quiet AVA (see Signs that depend on the receiver).
- **Gap junctions** are approximated as fast excitatory synapses both ways: no electrical coupling, no
  rectification.
- **No neuromodulation** (dopamine, serotonin, neuropeptides).
- **What makes it crawl is simply given**: a steady drive for AVB. The rhythm is the network's own: SMD feels
  the bend of the head, that feeling fades, and the other side takes over. In the worm AVA has a part in the drive.
  Nothing feels the bend for crawling backward, so no wave forms then.
- **The wave is too long**: half of one fits into the body, in the worm one and a half.
- **It crawls in place**: there is no ground, so the body doesn't travel.
- **Weights** are one number per synapse count, tuned for the behavior above; nothing in the connectome gives
  real synaptic strengths.

## Regenerating

The file was written by a script (not in the repository) that reads the three sources above. To rebuild or retune
it:

1. Download `herm_full_edgelist.csv` and `owmeta_cache.json` from c302's `c302/data/`, and the 302
   `<name>.cell.nml` files (names from `CellsOnly.net.nml`'s populations) from CElegansNeuroML's
   `CElegans/generatedNeuroML2/`.
2. For each neuron: its type and transmitters from `neuron_info`; its soma from segment 0's `proximal` point;
   position `[y, z, x]` of the morphology's `(x, y, z)`.
3. For each edge between two neurons (names normalized): a `chemical` connection weighing 0.2 mV × count (≤ 12), or
   a `gap` connection weighing 0.3 mV × count (≤ 6); mirror gap junctions listed one way only; `self=true` for
   autapses.
4. Neurons with GABA among their transmitters, and RIB, get the `gabaergic` type.
5. Replace all of PLM's connections by those in the paper's own tables (SI 5), with the same weights per synapse and
   junction, and add the 95 muscles, the body and the touch settings.
6. Apply the inhibitory synapse types and the tuned gap junctions by hand (see Signs that depend on the receiver).

Changing the two weights (0.2, 0.3) is the main knob: higher spreads activity further, until it runs away (see the
tuning table).
