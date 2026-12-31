// The nervous system of a C. elegans hermaphrodite (the worm's "female" form; the male has 385 neurons): all
// 302 neurons at their soma positions, wired as in the published connectome, and the 95 muscles of its body.
//
// Sources (via OpenWorm): connectome, Cook et al. 2019, "Whole-animal connectomes of both Caenorhabditis elegans
// sexes", Nature 571:63-71 (c302 herm_full_edgelist.csv); neuron positions, CElegansNeuroML morphologies (soma
// centers, µm; here x runs along the body, head at negative x, and y from ventral to dorsal); neuron types and
// transmitters, owmeta.
//
// How it maps onto this language:
// - 3,641 chemical connections between neurons, weighing 0.2 mV per synapse counted in the electron micrographs (each
//   line's comment gives the count), up to 12 mV. GABAergic neurons (DD, VD, RME, RIS, AVL, DVB, RIB) are inhibitory
//   and all others excitatory: real signs also depend on the receptors (glutamate can inhibit, through chloride
//   channels), which the connectome doesn't give. Where there is other evidence that glutamate inhibits, the connection
//   has the type `glutamate_inhibitory`: so far 19. The 7 from the anterior touch neurons (ALM, AVM) onto the forward
//   command interneurons (PVC, AVB) are presumed inhibitory from behavior (touching the head stops forward movement),
//   not measured. The 4 from PHB, a chemical sensor in the tail, onto AVA have good evidence: stimulating the tail
//   inhibits AVA through the glutamate-gated chloride channel AVR-14 (Gat et al. 2023, "Integration of spatially
//   opposing cues by a single interneuron guides decision-making in C. elegans", Cell Reports 42:113075; read in full).
//   So do the 4 from AIB onto RIM, through AVR-14 too (Piggott et al. 2011, "The neural circuits and synaptic
//   mechanisms underlying motor initiation in C. elegans", Cell 147:922-933; read in full).
//   The other 4 are of the salt neurons, whose two sides differ, seen in search extracts only. ASEL, which answers to a
//   rise, onto AIB (2): activating ASEL is reported to inhibit AIB. ASER, which answers to a fall, onto AIY (2): less
//   certain. It comes partly from a model, and is said to turn around with the salt that the worm is used to. The
//   network has the sign for a worm in salt that it is used to, or less.
// - Three more groups inhibit on published evidence, besides SAA onto RIM (below): RIM onto AVB (4, type
//   `tyramine_inhibitory`: tyramine opens the chloride channel LGC-55 in AVB; Pirri et al. 2009, Neuron 62:526-538).
//   The second is AIY onto AIZ (2, type `acetylcholine_inhibitory`), with good evidence: AIZ's response needs the
//   acetylcholine-gated chloride channel ACC-2 (Li et al. 2014, "Encoding of both analog- and digital-like behavioral
//   outputs by one C. elegans interneuron", Cell). AIY still excites RIB, as reported there. The third is PVP onto AVA
//   (4, also `acetylcholine_inhibitory`), with good evidence: recordings in AVA, and the acetylcholine-gated chloride
//   channels ACC-1 and ACC-4 (Zhang et al. 2025, "Hierarchical competing inhibition circuits govern motor stability in
//   C. elegans", Nature Communications 16:4405; read in full). PVP excites AVB, as reported there.
// - RIB is GABAergic here, though owmeta gives no transmitter for it: it makes GABA (Gendrel et al. 2016, "A cellular
//   and regulatory map of the GABAergic nervous system of C. elegans", eLife 5:e17686), and is active in forward
//   movement. That it inhibits AVE and AVA is inferred from this, not measured.
// - KNOWN LIMITATION: temperature and the smells of AWC (AFD, AWC) reach the interneuron AIY, but hardly the motor
//   neurons. Rising salt (ASEL) bends the head, which DB and VB feel, so the worm goes forward. On that way AIY
//   inhibits AIZ, and inhibition carries no signal onto a neuron that is silent at rest, as most are here. See
//   docs/senses.md.
// - TUNING: AWB, which answers to repellent smells, sends the worm backward by way of AUA and RMG, as in the worm
//   (Filipowicz et al. 2022, BMC Biology 20:229, read): it is joined to them by gap junctions, and they excite AVA, AVD
//   and AVE. The gap junctions are at 8 mV (4 pairs, marked `tuned`; they count for 0.3 to 1.2), and the 10 chemical
//   connections are 3 times (AUA) and 6 times (RMG) as strong as they count.
// - TUNING: AWA, which answers to attractive smells, excites AIY at 12 mV (2, marked `tuned`; the synapses, 3 and 8,
//   say 0.6 and 1.6). AIY quiets AIZ, which would pass the smell on to AIB and make the worm go backward. In the worm
//   AIA has a part in this, by gap junctions with AWA (Larsch et al. 2015, Cell Reports, seen in search extracts
//   only); here that isn't enough.
// - The same senses all excite AIY here. AFD is reported to inhibit it, through the glutamate-gated chloride channel
//   GLC-3 (Ohnishi et al. 2011, EMBO J 30:1376), which would carry no signal either, for the same reason; for AWC the
//   evidence conflicts, and for ASE it's weak.
// - ASSUMPTION: the backward and forward command interneurons inhibit each other through 16 chemical connections of the
//   type `assumed_inhibitory`: AVA onto PVC (4), and PVC onto AVA, AVD and AVE (12). They were chosen so that the two
//   groups compete; there's no direct evidence for their signs (gene expression predicts inhibition only for PVC onto
//   AVE). To undo the assumption, give them the type `chemical`.
// - PLM, the touch neurons of the tail: the edge list has none of their 14 chemical connections (132 synapses), and
//   lacks some of their gap junctions. All of PLM's connections are therefore from the paper's own tables (SI 5,
//   corrected July 2020; from OpenWorm's ConnectomeToolbox). ASSUMPTION: the 8 onto the backward side (AVA, AVD, VA9)
//   inhibit, type `assumed_inhibitory`, as ALM and AVM presumably do to the forward side. It's been proposed for AVA
//   and AVD, but not measured, and it matters: if they excite, touching the tail makes the worm go backward.
// - ASSUMPTION: AVA inhibits all of DB and VB, through 36 connections that the connectome doesn't have (type
//   `assumed_connection`, 12 mV each). In the worm DB and VB fall silent when it goes backward, even with the body held
//   bent (Wen et al. 2012, figure 7), but how isn't known. The connectome has only 3 small chemical connections and a
//   gap junction from AVA onto them, which excite here. Without the assumption, the bend that DB and VB feel drives
//   them whatever the worm is doing. To undo it, delete the first two lines of `assumed_connection` at the end.
// - ASSUMPTION: a reversal ends in a turn to the belly, through 28 more connections that the connectome doesn't have.
//   AVA inhibits SMDV, SMDD and RIV at once (12, type `assumed_connection`, 8 mV each), and excites SMDV and RIV 0.8 s
//   later (8, type `assumed_slow`, 5 mV each). PVC inhibits SMDV and RIV with the same delay (8, type
//   `assumed_slow_inhibitory`, 4 mV each), as touch at the tail would end in a turn too. In the worm these neurons fire
//   as the turn begins, after RIM and SAA (Kramer et al. 2026, Nature Neuroscience 29:1408-1424). AVA stands in for
//   RIM, which fires only a little here. A fast and a slow effect of opposite sign is what AVA has on AVB (Meng et al.
//   2024); on these neurons it's a guess. To undo it, delete the lines after "a turn after a reversal" at the end of
//   the connections.
// - RIM acts on AVA and AVE both ways, as measured in the worm (Li et al. 2023, "A C. elegans neuron both promotes and
//   suppresses motor behavior to fine tune motor output", Frontiers in Molecular Neuroscience 16:1228980; read in
//   full): it starts a reversal through its gap junctions, and holds reversals back through glutamate, which opens the
//   chloride channel AVR-14 in them. TUNING: from RIM onto AVA and AVE the gap junctions (7) are twice as strong as
//   they count, marked `tuned x2`. ASSUMPTION: the glutamate acts 0.8 s later, through 8 connections of 8 mV (type
//   `assumed_slow_inhibitory`, at the end of the connections), in place of the connectome's 4 chemical ones. The paper
//   says that it acts later, not how much.
// - ASSUMPTION: AIB excites AVA and AVE, 8 connections of 12 mV: the connectome's 4, marked `tuned`, and 4 more (type
//   `assumed_excitatory`). That is how falling salt (ASER) gets through. AIB does reach AVA when strongly stimulated
//   (Piggott et al. 2011, above, who mention it as unpublished data). AIB also quiets RIM, as they measured, but RIM is
//   quiet between reversals here, so that does little.
// - ASSUMPTION: the worm crawls by itself, as AVB gets a steady push (type `forward_command`). In the worm AVA helps to
//   keep AVB going (Meng et al. 2024), but AVA's connections onto AVB, even much stronger and slower ones, add little
//   here. AVA and AVE get a push too (type `backward_command`), below their threshold. Together with what the crawling
//   adds, the worm then reverses by itself 3 to 4 times a minute (about 2 in Li et al. 2023). That's tuned. That it
//   reverses much more often without RIM, or without RIM's glutamate, isn't, and it is as they found.
// - SAA onto RIM (8) inhibits, type `acetylcholine_inhibitory`: RIM has chloride channels that acetylcholine opens,
//   made of LGC-47 and ACC-1, which suppress reversals, and SAA is the likely sender (Kumar et al. 2024, iScience
//   27:110776; Huo et al. 2024, PNAS, 10.1073/pnas.2410789121; both seen in search extracts only).
// - Left out: the 4 chemical connections from AVB onto AVA (44 synapses). The usual view is that they inhibit, but
//   silencing AVB changed nothing in AVA (Meng et al. 2024, Science Advances 10:eadk0002), and here they only make it
//   harder to turn a crawling worm around.
// - Left out: the 3 chemical connections from RIM onto AIB (38 synapses). With them RIM starts a reversal by way of AIB
//   too, but in the worm it takes RIM's gap junctions. Their sign isn't known: AIB has receptors for glutamate that
//   excite (Sordillo & Bargmann 2021, eLife 10:e67723), but is more active without RIM's tyramine (Kramer et al. 2026).
// - TUNING: ASER onto AIB (2) is 1.5 times as strong as the synapses say, marked `tuned x1.5`, so that a small fall of
//   salt gets through.
// - TUNING: PLM onto AVA and AVD (7) is 8 times as strong as the synapses say, up to 12 mV, marked `tuned x8`. Touch
//   at the tail goes backward otherwise.
// - TUNING: PVC onto AVA, AVD and AVE (12) is twice as strong as the synapses say, also marked `tuned`. Otherwise a
//   strong chemical at the tail goes backward too often.
// - 1,090 gap junction pairs, as fast excitatory synapses both ways: 0.3 mV per junction, up to
//   6 mV, 0.1 ms delay. (The language has no electrical synapses.)
// - TUNING: three more groups of gap junctions depart from that rule, marked `tuned` on their lines. Those between the
//   anterior touch neurons and AVD are doubled, as head touch hardly reaches the command interneurons otherwise.
//   Those between PVC and AVA, and between PVC and the backward motor neurons (VA, DA), are a quarter: as excitation
//   both ways, they make the forward side drive the backward one. None of it comes from the connectome.
// - Inhibition can push a neuron below rest, as in real ones, so that it is harder to excite for a while. The limit,
//   10 mV, is a choice.
// - The 95 body muscles are cells of the types `dorsal_muscle` (MDL and MDR: along the back, left and right) and
//   `ventral_muscle` (MVL and MVR: along the belly), numbered from the head. Neurons drive them through 924 connections
//   of the same connectome, and DD and VD inhibit them. They fire real spikes in the worm too, and one is enough for a
//   contraction (Gao & Zhen 2011, "Action potentials drive body wall muscle contractions in C. elegans", PNAS
//   108:2557). The strength is a choice: 1 mV per synapse counted, up to 12 mV, as at the neurons' 0.2 mV the muscles
//   behind the head hardly fire. The positions are estimates: along the body from the muscles that the DD and VD
//   neurons reach, and across it about halfway to the wall both ways. No synapse goes from the muscles back to the
//   neurons.
// - The crawling wave starts at the head: SMD bends it and feels its bend, which makes a rhythm of about one swing
//   every 3 s. AVB's steady push drives DB and VB, which feel the bend ahead of them, so it travels toward the tail.
//   KNOWN LIMITATIONS: only about half a wave fits into the body, where a real worm has one and a half, and nothing
//   feels the bend for crawling backward. See docs/body.md.
// - The 96 pairs of gap junctions between neighboring body muscles follow the rule for the neurons' (0.3 mV per
//   junction, up to 6 mV). They spread each pull along the body.
// - TUNING: RIA onto SMD and RMD (20, marked `tuned x0.5`) is half as strong as the synapses say. Otherwise a strong
//   attractive smell bends the head so much that the worm goes backward.
// - Left out, AGAINST THE CONNECTOME: SMD's 32 connections onto the muscles behind the head (from the 9th on). With
//   them the whole body swings along with the head, and the wave gets longer still.
// - Left out: 5 gap junctions between body muscles and neurons, and everything onto the muscles of the pharynx, the
//   vulva and the gut, and other end organs.
// - C. elegans neurons mostly signal with graded potentials, not spikes: this is a spiking abstraction of the
//   real wiring, not a model of its physiology.
// - The mV per synapse and per junction were tuned so that activity spreads from the senses without taking
//   over. (With no input the worm crawls: see above.)
//
// To drive it, turn on background input (Run page) for neurons starting with a sensory class, e.g. "ASH" (nociceptive),
// "AWC" (odours), "AFD" (temperature), or stimulate one, and watch the command interneurons (AVA, AVB, AVD, AVE, PVC)
// and motor neurons (VA/DA backward, VB/DB forward). The sets below group the neurons by sense and role. Noxious input
// to ASH, ADL, FLP and PVD (20 Hz each) drives the command interneurons and, mostly, the backward motor neurons: the
// worm's escape reversal. The touch neurons (ALM, AVM, PLM) need stronger
// input (50-100 Hz), and so does ASH by itself (50 Hz). Touching the head drives the backward motor neurons, as in the
// worm. Touching the tail, or a chemical there (PHA, PHB), favors the forward ones.
// With a chemical at both ends (ASH, PHA and PHB, 50 Hz each) the backward ones still lead, but by less than with ASH
// alone, as in the worm.
// KNOWN LIMITATION: a strong chemical at the tail should quiet AVA, also when there is one at the head. Here AVA gets
// more active: PHB inhibits it, but PHA and PHB also excite it through other paths.
(
// The body: a tube that all neurons and muscles are in, and that connections stay inside of.
shape=(tube=(points=[[-300, 45, -2], [-240, 20, -2], [-170, -26, -2], [-100, -39, -1], [-40, -52, -1], [20, -24, -1], [80, -12, -1], [160, 10, -1], [230, -1, 11], [300, -24, -1], [350, -11, -2], [395, -3, -1]], radius=[26, 43, 42, 38, 36, 41, 36, 35, 30, 24, 22, 20])),
// It bends as its muscles pull, and follows them slowly, as if the ground held it back: TUNED for a slow, smooth crawl.
// `most_bend` keeps the worm from curling up into a ring. The neurons DB and VB feel the bend, and SMD in the head.
body=(pull_time=150 ms, follow_time=250 ms, most_bend=6 rad),
neuron_types=[
    // Inhibition can push a neuron up to 10 mV below its resting level, 0 mV, which it returns to by itself.
    (name=neuron, threshold=10 mV, decay_time=50 ms, refractory_period=10 ms, conduction_speed=0.5 m/s,
        resting_potential=-10 mV, leak_reversal=0 mV, reset_potential=0 mV),
    (name=gabaergic, extends=neuron, inhibitory=true),
    // ASSUMED to get a steady push all the time, through random input of their own (rate x input x 50 ms on average).
    // AVB fires at about 70 Hz from it, which makes the worm crawl. AVA and AVE get 6 mV, less than their threshold:
    // with what the crawling adds, the worm reverses by itself now and then.
    (name=forward_command, extends=neuron, background=[(rate=1000 Hz, input=2 mV)]),
    (name=backward_command, extends=neuron, background=[(rate=480 Hz, input=0.25 mV)]),
    // The gentle-touch neurons: each feels a stretch of the body, along its fiber, all the way around. Press the mouse
    // on the body in the app's 3D view (Touch) to touch it. The lengths are estimates from where the fibers end in
    // WormAtlas: ALM's near the nose, AVM's near the front bulb of the pharynx, PLM's next to ALM's cell body.
    (name=alm, extends=neuron, touch=(ahead=230 µm)),
    (name=avm, extends=neuron, touch=(ahead=200 µm)),
    (name=plm, extends=neuron, touch=(ahead=470 µm)),
    // PVM is a touch neuron too, but left out: in the worm it can't cause a response by itself, and here it muddles
    // PLM's.
    // The motor neurons for crawling forward feel the bend of the body ahead of them, toward the head: DB toward the
    // back, which it drives, and VB toward the belly. So a bend passes from each part to the next one behind it. In the
    // worm they do respond to the bend ahead of them, which reaches about 200 µm, and a neuron stayed active for about
    // 30 s while the body was held bent (Wen et al. 2012, Neuron 76:750-761; read in full). Hence the fading in 30 s.
    // ASSUMPTIONS: how strongly, and that they feel only what is 40 to 90 µm ahead, which gives a shorter wave than 200
    // µm. It takes two stretches: the second takes the nearest 40 µm out of the first. See docs/body.md.
    (name=db, extends=neuron, stretch=[
        (side=back, strength=1.44 mV/ms, ahead=90 µm, fade_time=30 s),
        (side=belly, strength=0.64 mV/ms, ahead=40 µm, fade_time=30 s),
    ]),
    (name=vb, extends=neuron, stretch=[
        (side=belly, strength=1.44 mV/ms, ahead=90 µm, fade_time=30 s),
        (side=back, strength=0.64 mV/ms, ahead=40 µm, fade_time=30 s),
    ]),
    // SMD bends the head and feels its bend, a sense that fades quickly. That makes the rhythm of the crawl, about one
    // swing every 3 s. SMD answers to the bend of the head in the worm (Yeon et al. 2018, PLOS Biology 16:e2004929;
    // seen in search extracts only). ASSUMPTIONS: how strongly, how fast it fades, and a steady push of 6 mV on
    // average.
    (name=smdd, extends=neuron, stretch=[(side=back, strength=5 mV/ms, ahead=30 µm, behind=80 µm, fade_time=250 ms)],
        background=[(rate=480 Hz, input=0.25 mV)]),
    (name=smdv, extends=neuron, stretch=[(side=belly, strength=5 mV/ms, ahead=30 µm, behind=80 µm, fade_time=250 ms)],
        background=[(rate=480 Hz, input=0.25 mV)]),
    // A body muscle: it fires all-or-none spikes, as in the worm. The settings are the neurons', not measured ones.
    (name=muscle, extends=neuron),
    // The side says which way the muscle bends the body, for the neurons that feel it (`db`, `vb`, `smdd`, `smdv`), the
    // body chart and the 3D view.
    (name=dorsal_muscle, extends=muscle, muscle=(side=back)),
    (name=ventral_muscle, extends=muscle, muscle=(side=belly)),
],
synapse_types=[
    (name=chemical, delay=1 ms),
    // Glutamate onto a glutamate-gated chloride channel: as `chemical`, but it inhibits.
    (name=glutamate_inhibitory, extends=chemical, sign=inhibitory),
    // Tyramine and acetylcholine onto chloride channels: as `chemical`, but they inhibit.
    (name=tyramine_inhibitory, extends=chemical, sign=inhibitory),
    (name=acetylcholine_inhibitory, extends=chemical, sign=inhibitory),
    // ASSUMED to inhibit, without direct evidence (see the top of the file): as `chemical`, but it inhibits.
    (name=assumed_inhibitory, extends=chemical, sign=inhibitory),
    // ASSUMED to excite, with some evidence (AIB onto AVA and AVE): as `chemical`.
    (name=assumed_excitatory, extends=chemical, sign=excitatory),
    // ASSUMED altogether: the connectome doesn't have these connections (see the top of the file).
    (name=assumed_connection, extends=chemical, sign=inhibitory),
    // As above, but it excites, and arrives much later: a stand-in for an effect that builds up slowly.
    (name=assumed_slow, extends=chemical, sign=excitatory, delay=800 ms),
    (name=assumed_slow_inhibitory, extends=chemical, sign=inhibitory, delay=800 ms),
    (name=gap, delay=0.1 ms, sign=excitatory),
    // A motor neuron onto a muscle. A GABAergic neuron's inhibits, as the neuron type says.
    (name=neuromuscular, delay=1 ms),
],
neurons=[
    (name=ADAL, type=neuron, position=[-239.25, 31.05, 8.65]),  // interneuron; Glutamate
    (name=ADAR, type=neuron, position=[-239.25, 31.05, -12.9]),  // interneuron; Glutamate
    (name=ADEL, type=neuron, position=[-242.375, 32.45, 11]),  // sensory; Dopamine
    (name=ADER, type=neuron, position=[-242.375, 32.45, -15.3]),  // sensory; Dopamine
    (name=ADFL, type=neuron, position=[-267.9, 41.6, 3.725]),  // sensory; Serotonin
    (name=ADFR, type=neuron, position=[-267.9, 41.6, -8]),  // sensory; Serotonin
    (name=ADLL, type=neuron, position=[-265.75, 47.55, 2.7]),  // sensory; unknown transmitter
    (name=ADLR, type=neuron, position=[-265.75, 47.55, -6.95]),  // sensory; unknown transmitter
    (name=AFDL, type=neuron, position=[-268.375, 43.5, 4.5]),  // sensory; Glutamate
    (name=AFDR, type=neuron, position=[-268.375, 43.5, -8.75]),  // sensory; Glutamate
    (name=AIAL, type=neuron, position=[-264.15, 35.55, 0.8]),  // interneuron; Acetylcholine
    (name=AIAR, type=neuron, position=[-264.15, 35.55, -5.1]),  // interneuron; Acetylcholine
    (name=AIBL, type=neuron, position=[-266.2, 37, 2.7]),  // interneuron; Glutamate
    (name=AIBR, type=neuron, position=[-266.2, 37, -6.9]),  // interneuron; unknown transmitter
    (name=AIML, type=neuron, position=[-253.45, 28.4, 9.25]),  // interneuron; Glutamate, Serotonin
    (name=AIMR, type=neuron, position=[-253.45, 28.4, -13.5]),  // interneuron; Glutamate, Serotonin
    (name=AINL, type=neuron, position=[-269.542, 39.358, -1.45]),  // interneuron; Acetylcholine
    (name=AINR, type=neuron, position=[-269.542, 39.358, -3.067]),  // interneuron; Acetylcholine
    (name=AIYL, type=neuron, position=[-252.5, 28.95, 7.45]),  // interneuron; Acetylcholine
    (name=AIYR, type=neuron, position=[-252.5, 28.95, -11.7]),  // interneuron; Acetylcholine
    (name=AIZL, type=neuron, position=[-258.75, 37.45, 5.6]),  // interneuron; Glutamate
    (name=AIZR, type=neuron, position=[-258.75, 37.45, -9.95]),  // interneuron; Glutamate
    (name=ALA, type=neuron, position=[-271, 50.85, -1.35]),  // interneuron; unknown transmitter
    (name=ALML, type=alm, position=[-60.75, -37.15, 22.675]),  // sensory; Glutamate
    (name=ALMR, type=alm, position=[-60.75, -37.15, -24.15]),  // sensory; Glutamate
    (name=ALNL, type=neuron, position=[406.7, 12.375, 0.325]),  // sensory; Acetylcholine
    (name=ALNR, type=neuron, position=[406.7, 12.375, -2.925]),  // sensory; Acetylcholine
    (name=AQR, type=neuron, position=[-243.05, 33.95, -14.8]),  // sensory; Glutamate
    (name=AS1, type=neuron, position=[-229.038, 4.738, -0.275]),  // motor; Acetylcholine
    (name=AS10, type=neuron, position=[278.25, -24, -1.9]),  // motor; Acetylcholine
    (name=AS11, type=neuron, position=[315.7, -26.125, -1.875]),  // motor; Acetylcholine
    (name=AS2, type=neuron, position=[-203.875, -12.725, -1.875]),  // motor; Acetylcholine
    (name=AS3, type=neuron, position=[-151.4, -45.65, -1.9]),  // motor; Acetylcholine
    (name=AS4, type=neuron, position=[-90.2, -65.375, -1.875]),  // motor; Acetylcholine
    (name=AS5, type=neuron, position=[-3.75, -52.525, -1.875]),  // motor; Acetylcholine
    (name=AS6, type=neuron, position=[28.25, -34.25, -1.9]),  // motor; Acetylcholine
    (name=AS7, type=neuron, position=[119.9, 3.95, -1.9]),  // motor; Acetylcholine
    (name=AS8, type=neuron, position=[181.85, -1.775, -1.9]),  // motor; Acetylcholine
    (name=AS9, type=neuron, position=[228.925, -14.5, -1.875]),  // motor; Acetylcholine
    (name=ASEL, type=neuron, position=[-263.675, 40.05, 4.125]),  // sensory; Glutamate
    (name=ASER, type=neuron, position=[-263.675, 40.05, -8.375]),  // sensory; Glutamate
    (name=ASGL, type=neuron, position=[-265.35, 45.425, 3.7]),  // sensory; Glutamate, Serotonin
    (name=ASGR, type=neuron, position=[-265.35, 45.425, -8]),  // sensory; Glutamate, Serotonin
    (name=ASHL, type=neuron, position=[-265.625, 41, 5.55]),  // sensory; Glutamate
    (name=ASHR, type=neuron, position=[-265.625, 41, -9.8]),  // sensory; Glutamate
    (name=ASIL, type=neuron, position=[-263.7, 46.875, 2.65]),  // sensory; unknown transmitter
    (name=ASIR, type=neuron, position=[-263.7, 46.875, -6.9]),  // sensory; unknown transmitter
    (name=ASJL, type=neuron, position=[-263, 37.475, 2.975]),  // sensory; unknown transmitter
    (name=ASJR, type=neuron, position=[-263, 37.475, -7.25]),  // sensory; unknown transmitter
    (name=ASKL, type=neuron, position=[-268.025, 46.4, 3.7]),  // sensory; Glutamate
    (name=ASKR, type=neuron, position=[-268.025, 46.4, -8]),  // sensory; Glutamate
    (name=AUAL, type=neuron, position=[-263.975, 37.475, 4.5]),  // interneuron; Glutamate
    (name=AUAR, type=neuron, position=[-263.975, 37.475, -8.8]),  // interneuron; Glutamate
    (name=AVAL, type=backward_command, position=[-271.5, 37.983, -0.55]),  // interneuron; unknown transmitter
    (name=AVAR, type=backward_command, position=[-271.5, 37.983, -3.5]),  // interneuron; unknown transmitter
    (name=AVBL, type=forward_command, position=[-269.794, 37.863, 0.225]),  // interneuron; unknown transmitter
    (name=AVBR, type=forward_command, position=[-269.794, 37.863, -4.581]),  // interneuron; unknown transmitter
    (name=AVDL, type=neuron, position=[-268.7, 37.3, -0.167]),  // interneuron; unknown transmitter
    (name=AVDR, type=neuron, position=[-268.683, 37.283, -4.033]),  // interneuron; unknown transmitter
    (name=AVEL, type=backward_command, position=[-269.35, 40.65, 2.75]),  // interneuron; unknown transmitter
    (name=AVER, type=backward_command, position=[-269.35, 40.65, -8.4]),  // interneuron; unknown transmitter
    (name=AVFL, type=neuron, position=[-246.4, 18.6, 2.1]),  // interneuron; unknown transmitter
    (name=AVFR, type=neuron, position=[-246.4, 18.6, -6.5]),  // interneuron; unknown transmitter
    (name=AVG, type=neuron, position=[-237.1, 12.85, -2]),  // interneuron; unknown transmitter
    (name=AVHL, type=neuron, position=[-264.4, 45, 4.15]),  // interneuron; unknown transmitter
    (name=AVHR, type=neuron, position=[-264.4, 45, -8.9]),  // interneuron; unknown transmitter
    (name=AVJL, type=neuron, position=[-264.9, 47.55, 0.2]),  // interneuron; unknown transmitter
    (name=AVJR, type=neuron, position=[-264.9, 47.55, -4.75]),  // interneuron; unknown transmitter
    (name=AVKL, type=neuron, position=[-255, 22.575, 1.65]),  // interneuron; unknown transmitter
    (name=AVKR, type=neuron, position=[-246.95, 19, -4.583]),  // interneuron; unknown transmitter
    (name=AVL, type=gabaergic, position=[-263.45, 36.35, -7.5]),  // interneuron/motor; GABA
    (name=AVM, type=avm, position=[-55.65, -44.6, -20.5]),  // sensory; Glutamate
    (name=AWAL, type=neuron, position=[-265.875, 42.75, 3.9]),  // sensory; unknown transmitter
    (name=AWAR, type=neuron, position=[-265.875, 42.75, -8.2]),  // sensory; unknown transmitter
    (name=AWBL, type=neuron, position=[-266.225, 43.1, 5.5]),  // sensory; unknown transmitter
    (name=AWBR, type=neuron, position=[-266.225, 43.1, -9.75]),  // sensory; unknown transmitter
    (name=AWCL, type=neuron, position=[-267.95, 38.95, 3.8]),  // sensory; Glutamate
    (name=AWCR, type=neuron, position=[-267.95, 38.95, -8.1]),  // sensory; Glutamate
    (name=BAGL, type=neuron, position=[-277.1, 44.975, 4.675]),  // sensory; Glutamate
    (name=BAGR, type=neuron, position=[-277.1, 44.975, -9]),  // sensory; Glutamate
    (name=BDUL, type=neuron, position=[-187.15, -0.2, 15.35]),  // interneuron; unknown transmitter
    (name=BDUR, type=neuron, position=[-187.15, -0.2, -19.65]),  // interneuron; unknown transmitter
    (name=CANL, type=neuron, position=[47.95, 1.65, 25.35]),  // unclassified; unknown transmitter
    (name=CANR, type=neuron, position=[47.95, 1.65, -27.25]),  // unclassified; unknown transmitter
    (name=CEPDL, type=neuron, position=[-275.025, 54.075, 1.35]),  // sensory; Dopamine
    (name=CEPDR, type=neuron, position=[-275.025, 54.075, -5.625]),  // sensory; Dopamine
    (name=CEPVL, type=neuron, position=[-277.125, 39.925, 0.7]),  // sensory; Dopamine
    (name=CEPVR, type=neuron, position=[-277.125, 39.925, -4.95]),  // sensory; Dopamine
    (name=DA1, type=neuron, position=[-227.075, 3.425, -0.75]),  // motor; Acetylcholine
    (name=DA2, type=neuron, position=[-190.75, -21.675, -1.9]),  // motor; Acetylcholine
    (name=DA3, type=neuron, position=[-123.65, -58.35, -1.65]),  // motor; Acetylcholine
    (name=DA4, type=neuron, position=[-32.4, -61.75, -1.7]),  // motor; Acetylcholine
    (name=DA5, type=neuron, position=[84.2, -3.15, -1.65]),  // motor; Acetylcholine
    (name=DA6, type=neuron, position=[198.675, -6.35, -1.65]),  // motor; Acetylcholine
    (name=DA7, type=neuron, position=[281.6, -24.95, -1.65]),  // motor; Acetylcholine
    (name=DA8, type=neuron, position=[376.8, -10.925, 1.275]),  // motor; Acetylcholine
    (name=DA9, type=neuron, position=[376.8, -10.925, -4.6]),  // motor; Acetylcholine
    (name=DB1, type=db, position=[-230.35, 6.85, -1.9]),  // motor; Acetylcholine
    (name=DB2, type=db, position=[-244.5, 15.787, -0.2]),  // motor; Acetylcholine
    (name=DB3, type=db, position=[-195.275, -18.525, -1.85]),  // motor; Acetylcholine
    (name=DB4, type=db, position=[-96.275, -64.65, -1.875]),  // motor; Acetylcholine
    (name=DB5, type=db, position=[35.25, -30.45, -4.05]),  // motor; Acetylcholine
    (name=DB6, type=db, position=[178.1, -0.2, -1.825]),  // motor; Acetylcholine
    (name=DB7, type=db, position=[267.75, -22.625, -1.85]),  // motor; Acetylcholine
    (name=DD1, type=gabaergic, position=[-231.95, 6.85, -0.9]),  // motor; GABA
    (name=DD2, type=gabaergic, position=[-156.475, -42.85, -1.85]),  // motor; GABA
    (name=DD3, type=gabaergic, position=[-28.6, -60.525, -1.9]),  // motor; GABA
    (name=DD4, type=gabaergic, position=[122.9, 4.55, -1.875]),  // motor; GABA
    (name=DD5, type=gabaergic, position=[234.05, -15.775, -1.875]),  // motor; GABA
    (name=DD6, type=gabaergic, position=[365.775, -16.475, -1.9]),  // motor; GABA
    (name=DVA, type=neuron, position=[394.6, 3.678, -2.345]),  // interneuron/sensory; Acetylcholine
    (name=DVB, type=gabaergic, position=[394.5, 4, -0.75]),  // interneuron/motor; GABA
    (name=DVC, type=neuron, position=[395.433, 5.992, -0.116]),  // interneuron; Glutamate
    (name=FLPL, type=neuron, position=[-246.3, 31.05, 10.875]),  // sensory; Glutamate
    (name=FLPR, type=neuron, position=[-246.3, 31.05, -15.05]),  // sensory; Glutamate
    (name=HSNL, type=neuron, position=[61.05, 6.95, 17.45]),  // motor; Serotonin
    (name=HSNR, type=neuron, position=[61.05, 6.95, -21.65]),  // motor; Serotonin
    (name=I1L, type=neuron, position=[-300.35, 53.15, 2.9]),  // interneuron/sensory; Acetylcholine
    (name=I1R, type=neuron, position=[-300.35, 53.15, -7.15]),  // interneuron/sensory; Acetylcholine
    (name=I2L, type=neuron, position=[-311.65, 54.45, 1.55]),  // interneuron/sensory; Glutamate
    (name=I2R, type=neuron, position=[-311.65, 54.45, -5.8]),  // interneuron/sensory; unknown transmitter
    (name=I3, type=neuron, position=[-296.55, 58.25, -2.05]),  // interneuron/sensory; unknown transmitter
    (name=I4, type=neuron, position=[-253.9, 43.1, -2.05]),  // interneuron; unknown transmitter
    (name=I5, type=neuron, position=[-247.85, 30.675, -2.1]),  // interneuron/sensory; Glutamate, Serotonin
    (name=I6, type=neuron, position=[-251.65, 43.05, 1.7]),  // interneuron/sensory; Acetylcholine
    (name=IL1DL, type=neuron, position=[-282.763, 52.763, 2.825]),  // interneuron/motor/sensory; Glutamate
    (name=IL1DR, type=neuron, position=[-282.763, 52.763, -7.062]),  // interneuron/motor/sensory; Glutamate
    (name=IL1L, type=neuron, position=[-282.675, 47.85, 3.8]),  // interneuron/motor/sensory; Glutamate
    (name=IL1R, type=neuron, position=[-282.675, 47.85, -8.075]),  // interneuron/motor/sensory; Glutamate
    (name=IL1VL, type=neuron, position=[-279.5, 41, 2.25]),  // interneuron/motor/sensory; Glutamate
    (name=IL1VR, type=neuron, position=[-279.5, 41, -6.55]),  // interneuron/motor/sensory; Glutamate
    (name=IL2DL, type=neuron, position=[-287.475, 57.125, 7.1]),  // sensory; Acetylcholine
    (name=IL2DR, type=neuron, position=[-287.475, 57.125, -11.35]),  // sensory; Acetylcholine
    (name=IL2L, type=neuron, position=[-285, 49.35, 6.75]),  // sensory; Acetylcholine
    (name=IL2R, type=neuron, position=[-285, 49.35, -11]),  // sensory; Acetylcholine
    (name=IL2VL, type=neuron, position=[-288.875, 42.95, 3.3]),  // sensory; Acetylcholine
    (name=IL2VR, type=neuron, position=[-288.875, 42.95, -7.6]),  // sensory; Acetylcholine
    (name=LUAL, type=neuron, position=[403.8, 4.1, 1.35]),  // interneuron; Glutamate
    (name=LUAR, type=neuron, position=[403.8, 4.1, -3.85]),  // interneuron; Glutamate
    (name=M1, type=neuron, position=[-252.135, 44.42, -0.867]),  // motor; Acetylcholine
    (name=M2L, type=neuron, position=[-254.35, 38.65, 3.7]),  // motor; Acetylcholine
    (name=M2R, type=neuron, position=[-254.35, 38.65, -8]),  // motor; Acetylcholine
    (name=M3L, type=neuron, position=[-295.4, 48.15, 3.75]),  // motor/sensory; Glutamate
    (name=M3R, type=neuron, position=[-295.4, 48.15, -8.05]),  // motor/sensory; Glutamate
    (name=M4, type=neuron, position=[-288.933, 57.583, -2.033]),  // motor; Acetylcholine
    (name=M5, type=neuron, position=[-241.45, 41.8, -2.2]),  // motor; Acetylcholine
    (name=MCL, type=neuron, position=[-296.15, 52.3, 3.2]),  // motor/sensory; Acetylcholine
    (name=MCR, type=neuron, position=[-296.15, 52.3, -7.25]),  // motor/sensory; Acetylcholine
    (name=MI, type=neuron, position=[-293.512, 56.707, -2.154]),  // interneuron/motor; Glutamate
    (name=NSML, type=neuron, position=[-292.25, 51.8, 2.6]),  // motor/sensory; Serotonin
    (name=NSMR, type=neuron, position=[-292.25, 51.8, -6.35]),  // motor/sensory; Serotonin
    (name=OLLL, type=neuron, position=[-283.9, 50.025, 4.4]),  // sensory; Glutamate
    (name=OLLR, type=neuron, position=[-283.9, 50.025, -8.65]),  // sensory; Glutamate
    (name=OLQDL, type=neuron, position=[-280, 53.425, 2.775]),  // interneuron/sensory; Glutamate
    (name=OLQDR, type=neuron, position=[-280, 53.425, -7.025]),  // interneuron/sensory; Glutamate
    (name=OLQVL, type=neuron, position=[-279.25, 43.925, 4.2]),  // interneuron/sensory; Glutamate
    (name=OLQVR, type=neuron, position=[-279.25, 43.925, -8.475]),  // interneuron/sensory; Glutamate
    (name=PDA, type=neuron, position=[387.25, -5.5, -2.95]),  // motor; Acetylcholine
    (name=PDB, type=neuron, position=[384.65, -7.75, -3.3]),  // interneuron/motor; unknown transmitter
    (name=PDEL, type=neuron, position=[143.8, 25.6, 25.75]),  // sensory; Dopamine
    (name=PDER, type=neuron, position=[143.8, 25.6, -27.35]),  // sensory; Dopamine
    (name=PHAL, type=neuron, position=[402.9, 4.1, 1.2]),  // sensory; Glutamate
    (name=PHAR, type=neuron, position=[402.9, 4.1, -3.8]),  // sensory; Glutamate
    (name=PHBL, type=neuron, position=[405.6, 5.475, 1.2]),  // sensory; Glutamate, Serotonin
    (name=PHBR, type=neuron, position=[405.6, 5.475, -3.725]),  // sensory; Glutamate, Serotonin
    (name=PHCL, type=neuron, position=[408.775, 7.275, 0.75]),  // sensory; Glutamate
    (name=PHCR, type=neuron, position=[408.775, 7.275, -3.425]),  // sensory; Glutamate
    (name=PLML, type=plm, position=[410.15, 8.175, 2.5]),  // sensory; Glutamate
    (name=PLMR, type=plm, position=[410.15, 8.175, -3.675]),  // sensory; Glutamate
    (name=PLNL, type=neuron, position=[402.3, 6.9, 4.225]),  // interneuron/sensory; Acetylcholine
    (name=PLNR, type=neuron, position=[402.3, 6.9, -6.225]),  // interneuron/sensory; Acetylcholine
    (name=PQR, type=neuron, position=[407.3, 7.65, -0.325]),  // sensory; Glutamate
    (name=PVCL, type=neuron, position=[404.15, 5.5, 0.85]),  // interneuron; Acetylcholine
    (name=PVCR, type=neuron, position=[404.15, 5.5, -3.45]),  // interneuron; Acetylcholine
    (name=PVDL, type=neuron, position=[175.151, 24.952, 24.749]),  // sensory; Glutamate
    (name=PVDR, type=neuron, position=[175.151, 24.952, -26.114]),  // sensory; Glutamate
    (name=PVM, type=neuron, position=[188.8, 20.55, 24.85]),  // sensory; unknown transmitter
    (name=PVNL, type=neuron, position=[410, 8.9, 0.55]),  // interneuron/motor; unknown transmitter
    (name=PVNR, type=neuron, position=[409.95, 8.9, -3.25]),  // interneuron/motor; unknown transmitter
    (name=PVPL, type=neuron, position=[366.65, -14.7, -0.1]),  // interneuron; Acetylcholine
    (name=PVPR, type=neuron, position=[356.55, -16.65, -0.15]),  // interneuron; Acetylcholine
    (name=PVQL, type=neuron, position=[402.4, 5.15, 0.85]),  // interneuron; Glutamate
    (name=PVQR, type=neuron, position=[402.4, 5.15, -3.3]),  // interneuron; Glutamate
    (name=PVR, type=neuron, position=[407.35, 7.7, -1.85]),  // interneuron; Glutamate
    (name=PVT, type=neuron, position=[358.75, -17.5, -0.1]),  // interneuron; unknown transmitter
    (name=PVWL, type=neuron, position=[405.4, 6.8, 0.8]),  // interneuron; Acetylcholine
    (name=PVWR, type=neuron, position=[405.4, 6.8, -3.4]),  // interneuron; Acetylcholine
    (name=RIAL, type=neuron, position=[-270.25, 45, 4]),  // interneuron; Glutamate
    (name=RIAR, type=neuron, position=[-270.25, 45, -8.2]),  // interneuron; Glutamate
    (name=RIBL, type=gabaergic, position=[-264.35, 38, 5.5]),  // interneuron; GABA (Gendrel et al. 2016)
    (name=RIBR, type=gabaergic, position=[-264.35, 38, -9.8]),  // interneuron; GABA (Gendrel et al. 2016)
    (name=RICL, type=neuron, position=[-267.063, 38.087, -0.737]),  // interneuron; Octopamine
    (name=RICR, type=neuron, position=[-267.063, 38.087, -3.563]),  // interneuron; Octopamine
    (name=RID, type=neuron, position=[-272.35, 54.938, -1.225]),  // interneuron/motor; unknown transmitter
    (name=RIFL, type=neuron, position=[-239.85, 18.35, 0]),  // interneuron; unknown transmitter
    (name=RIFR, type=neuron, position=[-245.5, 23.9, -5.15]),  // interneuron; unknown transmitter
    (name=RIGL, type=neuron, position=[-233.25, 16.35, 0]),  // interneuron; Glutamate
    (name=RIGR, type=neuron, position=[-241.95, 20.65, -4.7]),  // interneuron; Glutamate
    (name=RIH, type=neuron, position=[-267.35, 35.95, -2]),  // interneuron; Serotonin
    (name=RIML, type=neuron, position=[-260.9, 39, 3.5]),  // interneuron/motor; Acetylcholine, Glutamate, Tyramine
    (name=RIMR, type=neuron, position=[-260.9, 39, -7.75]),  // interneuron/motor; Acetylcholine, Glutamate, Tyramine
    (name=RIPL, type=neuron, position=[-278.575, 48.825, 3.375]),  // interneuron; unknown transmitter
    (name=RIPR, type=neuron, position=[-278.575, 48.825, -7.625]),  // interneuron; unknown transmitter
    (name=RIR, type=neuron, position=[-265.9, 36.65, -11.6]),  // interneuron; unknown transmitter
    (name=RIS, type=gabaergic, position=[-262.163, 33.638, -4.825]),  // interneuron; GABA
    (name=RIVL, type=neuron, position=[-265.3, 50.35, 4.5]),  // interneuron/motor; unknown transmitter
    (name=RIVR, type=neuron, position=[-265.3, 50.35, -8.75]),  // interneuron/motor; unknown transmitter
    (name=RMDDL, type=neuron, position=[-269.075, 37.65, 3.6]),  // motor; Acetylcholine
    (name=RMDDR, type=neuron, position=[-269.075, 37.65, -7.75]),  // motor; Acetylcholine
    (name=RMDL, type=neuron, position=[-271, 41.2, 3.1]),  // motor; Acetylcholine
    (name=RMDR, type=neuron, position=[-271, 41.2, -7.4]),  // motor; Acetylcholine
    (name=RMDVL, type=neuron, position=[-271.2, 44.4, 4.85]),  // motor; Acetylcholine
    (name=RMDVR, type=neuron, position=[-271.2, 44.4, -9.05]),  // motor; Acetylcholine
    (name=RMED, type=gabaergic, position=[-275.75, 58.5, -1.5]),  // motor; GABA
    (name=RMEL, type=gabaergic, position=[-274.4, 46.987, 4.65]),  // motor; GABA
    (name=RMER, type=gabaergic, position=[-274.4, 46.987, -8.9]),  // motor; GABA
    (name=RMEV, type=gabaergic, position=[-272.967, 35.667, -2.033]),  // motor; GABA
    (name=RMFL, type=neuron, position=[-265.05, 34.1, 1.1]),  // motor; unknown transmitter
    (name=RMFR, type=neuron, position=[-265.05, 34.1, -5.4]),  // motor; unknown transmitter
    (name=RMGL, type=neuron, position=[-238.3, 32.7, 8.25]),  // interneuron; unknown transmitter
    (name=RMGR, type=neuron, position=[-238.3, 32.7, -12.5]),  // interneuron; unknown transmitter
    (name=RMHL, type=neuron, position=[-265.9, 35.7, 1.1]),  // motor; unknown transmitter
    (name=RMHR, type=neuron, position=[-265.9, 35.7, -5.3]),  // motor; unknown transmitter
    (name=SAADL, type=neuron, position=[-270.169, 42.131, -4.688]),  // interneuron/motor; Acetylcholine
    (name=SAADR, type=neuron, position=[-270.169, 42.131, 0.531]),  // interneuron/motor; Acetylcholine
    (name=SAAVL, type=neuron, position=[-270.9, 45.425, 3.9]),  // interneuron/motor; Acetylcholine
    (name=SAAVR, type=neuron, position=[-270.9, 45.425, -8.175]),  // interneuron/motor; Acetylcholine
    (name=SABD, type=neuron, position=[-234.8, 14.925, -3.2]),  // interneuron/motor; Acetylcholine
    (name=SABVL, type=neuron, position=[-249.25, 24.35, 3.325]),  // interneuron/motor; Acetylcholine
    (name=SABVR, type=neuron, position=[-249.25, 24.35, -8.1]),  // interneuron/motor; Acetylcholine
    (name=SDQL, type=neuron, position=[222.8, 19.2, 21.4]),  // interneuron/sensory; Acetylcholine
    (name=SDQR, type=neuron, position=[-131.75, -10.55, -14.2]),  // interneuron/sensory; Acetylcholine
    (name=SIADL, type=neuron, position=[-267.658, 43.967, -3.958]),  // interneuron/motor; Acetylcholine
    (name=SIADR, type=neuron, position=[-269.2, 43.65, -0.383]),  // interneuron/motor; Acetylcholine
    (name=SIAVL, type=neuron, position=[-259.8, 32.25, 5.95]),  // interneuron/motor; Acetylcholine
    (name=SIAVR, type=neuron, position=[-259.8, 32.25, -10.2]),  // interneuron/motor; Acetylcholine
    (name=SIBDL, type=neuron, position=[-269.133, 45.8, -5.267]),  // interneuron/motor; Acetylcholine
    (name=SIBDR, type=neuron, position=[-269.133, 45.8, 0.967]),  // interneuron/motor; Acetylcholine
    (name=SIBVL, type=neuron, position=[-269.867, 35.408, -2.667]),  // interneuron/motor; Acetylcholine
    (name=SIBVR, type=neuron, position=[-269.867, 35.408, -2.767]),  // interneuron/motor; Acetylcholine
    (name=SMBDL, type=neuron, position=[-264.3, 33.1, 3.1]),  // motor; Acetylcholine
    (name=SMBDR, type=neuron, position=[-264.3, 33.1, -7]),  // motor; Acetylcholine
    (name=SMBVL, type=neuron, position=[-263.45, 33.05, 0.425]),  // motor; Acetylcholine
    (name=SMBVR, type=neuron, position=[-263.45, 33.05, -4.6]),  // motor; Acetylcholine
    (name=SMDDL, type=smdd, position=[-266.25, 34.1, 3.25]),  // motor; Acetylcholine
    (name=SMDDR, type=smdd, position=[-266.25, 34.1, -7.45]),  // motor; Acetylcholine
    (name=SMDVL, type=smdv, position=[-270.95, 46.65, 4.7]),  // motor; Acetylcholine
    (name=SMDVR, type=smdv, position=[-270.95, 46.65, -8.9]),  // motor; Acetylcholine
    (name=URADL, type=neuron, position=[-284.65, 52.2, 5]),  // motor/sensory; Acetylcholine
    (name=URADR, type=neuron, position=[-284.65, 52.2, -9.3]),  // motor/sensory; Acetylcholine
    (name=URAVL, type=neuron, position=[-279.6, 41.4, 0.325]),  // motor/sensory; Acetylcholine
    (name=URAVR, type=neuron, position=[-279.6, 41.4, -4.575]),  // motor/sensory; Acetylcholine
    (name=URBL, type=neuron, position=[-279.95, 47.55, 5.05]),  // interneuron; Acetylcholine
    (name=URBR, type=neuron, position=[-279.95, 47.55, -9.325]),  // interneuron; Acetylcholine
    (name=URXL, type=neuron, position=[-269.875, 48.275, 3.05]),  // interneuron/sensory; unknown transmitter
    (name=URXR, type=neuron, position=[-269.875, 48.275, -7.35]),  // interneuron/sensory; unknown transmitter
    (name=URYDL, type=neuron, position=[-281.425, 51.9, 4.125]),  // sensory; Glutamate
    (name=URYDR, type=neuron, position=[-281.425, 51.9, -8.4]),  // sensory; Glutamate
    (name=URYVL, type=neuron, position=[-280.925, 45.35, 3.4]),  // sensory; Glutamate
    (name=URYVR, type=neuron, position=[-280.925, 45.35, -7.7]),  // sensory; Glutamate
    (name=VA1, type=neuron, position=[-235.55, 11.75, -1.35]),  // motor; Acetylcholine
    (name=VA10, type=neuron, position=[254.625, -21.25, -1.85]),  // motor; Acetylcholine
    (name=VA11, type=neuron, position=[312.35, -26.25, -1.55]),  // motor; Acetylcholine
    (name=VA12, type=neuron, position=[362.45, -18.15, -0.1]),  // motor; Acetylcholine
    (name=VA2, type=neuron, position=[-217.1, -3.95, -1.85]),  // motor; Acetylcholine
    (name=VA3, type=neuron, position=[-184.1, -26.375, -1.475]),  // motor; Acetylcholine
    (name=VA4, type=neuron, position=[-119.5, -58.7, -1.85]),  // motor; Acetylcholine
    (name=VA5, type=neuron, position=[-54.3, -66.05, -1.85]),  // motor; Acetylcholine
    (name=VA6, type=neuron, position=[21.55, -41.15, -1.85]),  // motor; Acetylcholine
    (name=VA7, type=neuron, position=[98.05, 1.175, -1.85]),  // motor; Acetylcholine
    (name=VA8, type=neuron, position=[150.3, 3.4, -1.8]),  // motor; Acetylcholine
    (name=VA9, type=neuron, position=[208.825, -9.05, -1.8]),  // motor; Acetylcholine
    (name=VB1, type=vb, position=[-246.45, 16.4, -1.55]),  // motor/sensory; Acetylcholine
    (name=VB10, type=vb, position=[218.075, -11.4, -1.85]),  // motor/sensory; Acetylcholine
    (name=VB11, type=vb, position=[262.325, -21.95, -1.825]),  // motor/sensory; Acetylcholine
    (name=VB2, type=vb, position=[-253.3, 19.85, -2]),  // motor/sensory; Acetylcholine
    (name=VB3, type=vb, position=[-210.225, -8.725, -1.85]),  // motor/sensory; Acetylcholine
    (name=VB4, type=vb, position=[-173.25, -33.5, -2]),  // motor/sensory; Acetylcholine
    (name=VB5, type=vb, position=[-109.55, -62.15, -1.85]),  // motor/sensory; Acetylcholine
    (name=VB6, type=vb, position=[-36.575, -62.7, -1.85]),  // motor/sensory; Acetylcholine
    (name=VB7, type=vb, position=[41.45, -24.362, -9.675]),  // motor/sensory; Acetylcholine
    (name=VB8, type=vb, position=[108.8, 2.875, -1.825]),  // motor/sensory; Acetylcholine
    (name=VB9, type=vb, position=[159.55, 3.2, -1.85]),  // motor/sensory; Acetylcholine
    (name=VC1, type=neuron, position=[-170.025, -35.75, -0.725]),  // motor; Acetylcholine
    (name=VC2, type=neuron, position=[-105.325, -63.4, -0.625]),  // motor; Acetylcholine
    (name=VC3, type=neuron, position=[-6.45, -54, -1.45]),  // motor; Acetylcholine
    (name=VC4, type=neuron, position=[43.85, -24.2, -1.15]),  // motor; Acetylcholine, Serotonin
    (name=VC5, type=neuron, position=[66.55, -12.5, -1.15]),  // motor; Acetylcholine, Serotonin
    (name=VC6, type=neuron, position=[174.175, 1, -1.825]),  // motor; Acetylcholine
    (name=VD1, type=gabaergic, position=[-228.6, 4.05, -0.7]),  // motor; GABA
    (name=VD10, type=gabaergic, position=[236.1, -16.5, -0.75]),  // motor; GABA
    (name=VD11, type=gabaergic, position=[283.8, -24.8, -0.8]),  // motor; GABA
    (name=VD12, type=gabaergic, position=[345.5, -23.15, -0.75]),  // motor; GABA
    (name=VD13, type=gabaergic, position=[379.85, -10.75, -0.75]),  // motor; GABA
    (name=VD2, type=gabaergic, position=[-226.05, 2.35, -0.65]),  // motor; GABA
    (name=VD3, type=gabaergic, position=[-188.1, -23.45, -0.8]),  // motor; GABA
    (name=VD4, type=gabaergic, position=[-137.2, -52.7, -0.8]),  // motor; GABA
    (name=VD5, type=gabaergic, position=[-68.3, -66.75, -0.75]),  // motor; GABA
    (name=VD6, type=gabaergic, position=[-1.4, -52.15, -0.7]),  // motor; GABA
    (name=VD7, type=gabaergic, position=[57.95, -14.2, -12.35]),  // motor; GABA
    (name=VD8, type=gabaergic, position=[135.1, 3.95, -0.75]),  // motor; GABA
    (name=VD9, type=gabaergic, position=[191.5, -3.8, -0.8]),  // motor; GABA
    // The 95 body muscles, in 4 rows from head (1) to tail (24): MDL, MDR (dorsal left, right), MVL, MVR (ventral).
    (name=MDL1, type=dorsal_muscle, position=[-300.0, 59.3, 12.3]),  // muscle; dorsal left 1
    (name=MDL2, type=dorsal_muscle, position=[-291.3, 57.0, 13.7]),  // muscle; dorsal left 2
    (name=MDL3, type=dorsal_muscle, position=[-282.6, 54.8, 15.0]),  // muscle; dorsal left 3
    (name=MDL4, type=dorsal_muscle, position=[-273.9, 52.5, 16.4]),  // muscle; dorsal left 4
    (name=MDL5, type=dorsal_muscle, position=[-265.1, 50.2, 17.7]),  // muscle; dorsal left 5
    (name=MDL6, type=dorsal_muscle, position=[-256.4, 47.9, 19.1]),  // muscle; dorsal left 6
    (name=MDL7, type=dorsal_muscle, position=[-247.7, 45.7, 20.4]),  // muscle; dorsal left 7
    (name=MDL8, type=dorsal_muscle, position=[-239.0, 43.0, 21.6]),  // muscle; dorsal left 8
    (name=MDL9, type=dorsal_muscle, position=[-212.8, 25.5, 21.4]),  // muscle; dorsal left 9
    (name=MDL10, type=dorsal_muscle, position=[-186.5, 8.1, 21.2]),  // muscle; dorsal left 10
    (name=MDL11, type=dorsal_muscle, position=[-160.2, -5.0, 20.9]),  // muscle; dorsal left 11
    (name=MDL12, type=dorsal_muscle, position=[-134.0, -10.7, 20.5]),  // muscle; dorsal left 12
    (name=MDL13, type=dorsal_muscle, position=[-70.5, -25.0, 19.4]),  // muscle; dorsal left 13
    (name=MDL14, type=dorsal_muscle, position=[-7.0, -15.3, 20.3]),  // muscle; dorsal left 14
    (name=MDL15, type=dorsal_muscle, position=[56.5, 4.2, 19.9]),  // muscle; dorsal left 15
    (name=MDL16, type=dorsal_muscle, position=[120.0, 18.5, 18.5]),  // muscle; dorsal left 16
    (name=MDL17, type=dorsal_muscle, position=[152.0, 27.1, 18.3]),  // muscle; dorsal left 17
    (name=MDL18, type=dorsal_muscle, position=[184.0, 24.5, 21.4]),  // muscle; dorsal left 18
    (name=MDL19, type=dorsal_muscle, position=[216.0, 18.2, 25.7]),  // muscle; dorsal left 19
    (name=MDL20, type=dorsal_muscle, position=[248.0, 8.7, 23.6]),  // muscle; dorsal left 20
    (name=MDL21, type=dorsal_muscle, position=[283.5, -4.6, 15.8]),  // muscle; dorsal left 21
    (name=MDL22, type=dorsal_muscle, position=[319.0, -6.3, 11.4]),  // muscle; dorsal left 22
    (name=MDL23, type=dorsal_muscle, position=[354.5, 1.8, 10.1]),  // muscle; dorsal left 23
    (name=MDL24, type=dorsal_muscle, position=[390.0, 7.2, 10.0]),  // muscle; dorsal left 24
    (name=MDR1, type=dorsal_muscle, position=[-300.0, 59.3, -16.3]),  // muscle; dorsal right 1
    (name=MDR2, type=dorsal_muscle, position=[-291.3, 57.0, -17.7]),  // muscle; dorsal right 2
    (name=MDR3, type=dorsal_muscle, position=[-282.6, 54.8, -19.0]),  // muscle; dorsal right 3
    (name=MDR4, type=dorsal_muscle, position=[-273.9, 52.5, -20.4]),  // muscle; dorsal right 4
    (name=MDR5, type=dorsal_muscle, position=[-265.1, 50.2, -21.7]),  // muscle; dorsal right 5
    (name=MDR6, type=dorsal_muscle, position=[-256.4, 47.9, -23.1]),  // muscle; dorsal right 6
    (name=MDR7, type=dorsal_muscle, position=[-247.7, 45.7, -24.4]),  // muscle; dorsal right 7
    (name=MDR8, type=dorsal_muscle, position=[-239.0, 43.0, -25.6]),  // muscle; dorsal right 8
    (name=MDR9, type=dorsal_muscle, position=[-212.8, 25.5, -25.4]),  // muscle; dorsal right 9
    (name=MDR10, type=dorsal_muscle, position=[-186.5, 8.1, -25.2]),  // muscle; dorsal right 10
    (name=MDR11, type=dorsal_muscle, position=[-160.2, -5.0, -24.7]),  // muscle; dorsal right 11
    (name=MDR12, type=dorsal_muscle, position=[-134.0, -10.7, -23.5]),  // muscle; dorsal right 12
    (name=MDR13, type=dorsal_muscle, position=[-70.5, -25.0, -21.4]),  // muscle; dorsal right 13
    (name=MDR14, type=dorsal_muscle, position=[-7.0, -15.3, -22.3]),  // muscle; dorsal right 14
    (name=MDR15, type=dorsal_muscle, position=[56.5, 4.2, -21.9]),  // muscle; dorsal right 15
    (name=MDR16, type=dorsal_muscle, position=[120.0, 18.5, -20.5]),  // muscle; dorsal right 16
    (name=MDR17, type=dorsal_muscle, position=[152.0, 27.1, -20.3]),  // muscle; dorsal right 17
    (name=MDR18, type=dorsal_muscle, position=[184.0, 24.5, -15.2]),  // muscle; dorsal right 18
    (name=MDR19, type=dorsal_muscle, position=[216.0, 18.2, -8.4]),  // muscle; dorsal right 19
    (name=MDR20, type=dorsal_muscle, position=[248.0, 8.7, -7.7]),  // muscle; dorsal right 20
    (name=MDR21, type=dorsal_muscle, position=[283.5, -4.6, -12.1]),  // muscle; dorsal right 21
    (name=MDR22, type=dorsal_muscle, position=[319.0, -6.3, -14.2]),  // muscle; dorsal right 22
    (name=MDR23, type=dorsal_muscle, position=[354.5, 1.8, -13.9]),  // muscle; dorsal right 23
    (name=MDR24, type=dorsal_muscle, position=[390.0, 7.2, -12.2]),  // muscle; dorsal right 24
    (name=MVL1, type=ventral_muscle, position=[-300.0, 30.7, 12.3]),  // muscle; ventral left 1
    (name=MVL2, type=ventral_muscle, position=[-291.3, 25.7, 13.7]),  // muscle; ventral left 2
    (name=MVL3, type=ventral_muscle, position=[-282.6, 20.7, 15.0]),  // muscle; ventral left 3
    (name=MVL4, type=ventral_muscle, position=[-273.9, 15.7, 16.4]),  // muscle; ventral left 4
    (name=MVL5, type=ventral_muscle, position=[-265.1, 10.7, 17.7]),  // muscle; ventral left 5
    (name=MVL6, type=ventral_muscle, position=[-256.4, 5.8, 19.1]),  // muscle; ventral left 6
    (name=MVL7, type=ventral_muscle, position=[-247.7, 0.8, 20.4]),  // muscle; ventral left 7
    (name=MVL8, type=ventral_muscle, position=[-239.0, -4.3, 21.6]),  // muscle; ventral left 8
    (name=MVL9, type=ventral_muscle, position=[-212.8, -21.3, 21.4]),  // muscle; ventral left 9
    (name=MVL10, type=ventral_muscle, position=[-186.5, -38.4, 21.2]),  // muscle; ventral left 10
    (name=MVL11, type=ventral_muscle, position=[-160.2, -50.6, 20.9]),  // muscle; ventral left 11
    (name=MVL12, type=ventral_muscle, position=[-134.0, -54.7, 20.5]),  // muscle; ventral left 12
    (name=MVL13, type=ventral_muscle, position=[-70.5, -65.8, 19.4]),  // muscle; ventral left 13
    (name=MVL14, type=ventral_muscle, position=[-7.0, -57.9, 20.3]),  // muscle; ventral left 14
    (name=MVL15, type=ventral_muscle, position=[56.5, -37.6, 19.9]),  // muscle; ventral left 15
    (name=MVL16, type=ventral_muscle, position=[120.0, -20.5, 18.5]),  // muscle; ventral left 16
    (name=MVL17, type=ventral_muscle, position=[152.0, -11.5, 18.3]),  // muscle; ventral left 17
    (name=MVL18, type=ventral_muscle, position=[184.0, -12.1, 21.4]),  // muscle; ventral left 18
    (name=MVL19, type=ventral_muscle, position=[216.0, -15.9, 25.7]),  // muscle; ventral left 19
    (name=MVL20, type=ventral_muscle, position=[248.0, -22.6, 23.6]),  // muscle; ventral left 20
    (name=MVL21, type=ventral_muscle, position=[283.5, -32.6, 15.8]),  // muscle; ventral left 21
    (name=MVL22, type=ventral_muscle, position=[319.0, -31.8, 11.4]),  // muscle; ventral left 22
    (name=MVL23, type=ventral_muscle, position=[354.5, -22.2, 10.1]),  // muscle; ventral left 23
    (name=MVR1, type=ventral_muscle, position=[-300.0, 30.7, -16.3]),  // muscle; ventral right 1
    (name=MVR2, type=ventral_muscle, position=[-291.3, 25.7, -17.7]),  // muscle; ventral right 2
    (name=MVR3, type=ventral_muscle, position=[-282.6, 20.7, -19.0]),  // muscle; ventral right 3
    (name=MVR4, type=ventral_muscle, position=[-273.9, 15.7, -20.4]),  // muscle; ventral right 4
    (name=MVR5, type=ventral_muscle, position=[-265.1, 10.7, -21.7]),  // muscle; ventral right 5
    (name=MVR6, type=ventral_muscle, position=[-256.4, 5.8, -23.1]),  // muscle; ventral right 6
    (name=MVR7, type=ventral_muscle, position=[-247.7, 0.8, -24.4]),  // muscle; ventral right 7
    (name=MVR8, type=ventral_muscle, position=[-239.0, -4.3, -25.6]),  // muscle; ventral right 8
    (name=MVR9, type=ventral_muscle, position=[-212.8, -21.3, -25.4]),  // muscle; ventral right 9
    (name=MVR10, type=ventral_muscle, position=[-186.5, -38.4, -25.2]),  // muscle; ventral right 10
    (name=MVR11, type=ventral_muscle, position=[-160.2, -50.6, -24.7]),  // muscle; ventral right 11
    (name=MVR12, type=ventral_muscle, position=[-134.0, -54.7, -23.5]),  // muscle; ventral right 12
    (name=MVR13, type=ventral_muscle, position=[-70.5, -65.8, -21.4]),  // muscle; ventral right 13
    (name=MVR14, type=ventral_muscle, position=[-7.0, -57.9, -22.3]),  // muscle; ventral right 14
    (name=MVR15, type=ventral_muscle, position=[56.5, -37.6, -21.9]),  // muscle; ventral right 15
    (name=MVR16, type=ventral_muscle, position=[120.0, -20.5, -20.5]),  // muscle; ventral right 16
    (name=MVR17, type=ventral_muscle, position=[152.0, -11.5, -20.3]),  // muscle; ventral right 17
    (name=MVR18, type=ventral_muscle, position=[184.0, -12.1, -15.2]),  // muscle; ventral right 18
    (name=MVR19, type=ventral_muscle, position=[216.0, -15.9, -8.4]),  // muscle; ventral right 19
    (name=MVR20, type=ventral_muscle, position=[248.0, -22.6, -7.7]),  // muscle; ventral right 20
    (name=MVR21, type=ventral_muscle, position=[283.5, -32.6, -12.1]),  // muscle; ventral right 21
    (name=MVR22, type=ventral_muscle, position=[319.0, -31.8, -14.2]),  // muscle; ventral right 22
    (name=MVR23, type=ventral_muscle, position=[354.5, -22.2, -13.9]),  // muscle; ventral right 23
    (name=MVR24, type=ventral_muscle, position=[390.0, -15.0, -12.2]),  // muscle; ventral right 24
],
sets=[
    // Every sensory neuron (OpenWorm's classification).
    (name=sensory, members=[ADEL, ADER, ADFL, ADFR, ADLL, ADLR, AFDL, AFDR, ALML, ALMR, ALNL, ALNR, AQR, ASEL, ASER, ASGL, ASGR, ASHL, ASHR, ASIL, ASIR, ASJL, ASJR, ASKL, ASKR, AVM, AWAL, AWAR, AWBL, AWBR, AWCL, AWCR, BAGL, BAGR, CEPDL, CEPDR, CEPVL, CEPVR, DVA, FLPL, FLPR, I1L, I1R, I2L, I2R, I3, I5, I6, IL1DL, IL1DR, IL1L, IL1R, IL1VL, IL1VR, IL2DL, IL2DR, IL2L, IL2R, IL2VL, IL2VR, M3L, M3R, MCL, MCR, NSML, NSMR, OLLL, OLLR, OLQDL, OLQDR, OLQVL, OLQVR, PDEL, PDER, PHAL, PHAR, PHBL, PHBR, PHCL, PHCR, PLML, PLMR, PLNL, PLNR, PQR, PVDL, PVDR, PVM, SDQL, SDQR, URADL, URADR, URAVL, URAVR, URXL, URXR, URYDL, URYDR, URYVL, URYVR, VB1, VB10, VB11, VB2, VB3, VB4, VB5, VB6, VB7, VB8, VB9]),
    // Every interneuron.
    (name=interneurons, members=[ADAL, ADAR, AIAL, AIAR, AIBL, AIBR, AIML, AIMR, AINL, AINR, AIYL, AIYR, AIZL, AIZR, ALA, AUAL, AUAR, AVAL, AVAR, AVBL, AVBR, AVDL, AVDR, AVEL, AVER, AVFL, AVFR, AVG, AVHL, AVHR, AVJL, AVJR, AVKL, AVKR, AVL, BDUL, BDUR, DVA, DVB, DVC, I1L, I1R, I2L, I2R, I3, I4, I5, I6, IL1DL, IL1DR, IL1L, IL1R, IL1VL, IL1VR, LUAL, LUAR, MI, OLQDL, OLQDR, OLQVL, OLQVR, PDB, PLNL, PLNR, PVCL, PVCR, PVNL, PVNR, PVPL, PVPR, PVQL, PVQR, PVR, PVT, PVWL, PVWR, RIAL, RIAR, RIBL, RIBR, RICL, RICR, RID, RIFL, RIFR, RIGL, RIGR, RIH, RIML, RIMR, RIPL, RIPR, RIR, RIS, RIVL, RIVR, RMGL, RMGR, SAADL, SAADR, SAAVL, SAAVR, SABD, SABVL, SABVR, SDQL, SDQR, SIADL, SIADR, SIAVL, SIAVR, SIBDL, SIBDR, SIBVL, SIBVR, URBL, URBR, URXL, URXR]),
    // Every motor neuron.
    (name=motor, members=[AS1, AS10, AS11, AS2, AS3, AS4, AS5, AS6, AS7, AS8, AS9, AVL, DA1, DA2, DA3, DA4, DA5, DA6, DA7, DA8, DA9, DB1, DB2, DB3, DB4, DB5, DB6, DB7, DD1, DD2, DD3, DD4, DD5, DD6, DVB, HSNL, HSNR, IL1DL, IL1DR, IL1L, IL1R, IL1VL, IL1VR, M1, M2L, M2R, M3L, M3R, M4, M5, MCL, MCR, MI, NSML, NSMR, PDA, PDB, PVNL, PVNR, RID, RIML, RIMR, RIVL, RIVR, RMDDL, RMDDR, RMDL, RMDR, RMDVL, RMDVR, RMED, RMEL, RMER, RMEV, RMFL, RMFR, RMHL, RMHR, SAADL, SAADR, SAAVL, SAAVR, SABD, SABVL, SABVR, SIADL, SIADR, SIAVL, SIAVR, SIBDL, SIBDR, SIBVL, SIBVR, SMBDL, SMBDR, SMBVL, SMBVR, SMDDL, SMDDR, SMDVL, SMDVR, URADL, URADR, URAVL, URAVR, VA1, VA10, VA11, VA12, VA2, VA3, VA4, VA5, VA6, VA7, VA8, VA9, VB1, VB10, VB11, VB2, VB3, VB4, VB5, VB6, VB7, VB8, VB9, VC1, VC2, VC3, VC4, VC5, VC6, VD1, VD10, VD11, VD12, VD13, VD2, VD3, VD4, VD5, VD6, VD7, VD8, VD9]),
    // Amphid and phasmid chemosensory neurons: smell, taste, pheromones.
    (name=chemosensory, members=[ADFL, ADFR, ADLL, ADLR, ASEL, ASER, ASGL, ASGR, ASHL, ASHR, ASIL, ASIR, ASJL, ASJR, ASKL, ASKR, AWAL, AWAR, AWBL, AWBR, AWCL, AWCR, PHAL, PHAR, PHBL, PHBR]),
    // Volatile odours: AWA (attractive), AWB (repulsive), AWC (attractive).
    (name=olfactory, members=[AWAL, AWAR, AWBL, AWBR, AWCL, AWCR]),
    // Water-soluble attractants such as salt: ASE.
    (name=salt, members=[ASEL, ASER]),
    // Temperature: AFD.
    (name=thermosensory, members=[AFDL, AFDR]),
    // Gentle touch to the front of the body: ALM, AVM.
    (name=touch_anterior, members=[ALML, ALMR, AVM]),
    // Gentle touch to the back of the body: PLM. (PVM can't cause a response by itself.)
    (name=touch_posterior, members=[PLML, PLMR]),
    // Harsh touch and noxious stimuli: ASH, ADL, FLP, PVD.
    (name=nociceptive, members=[ADLL, ADLR, ASHL, ASHR, FLPL, FLPR, PVDL, PVDR]),
    // Touch to the nose: OLQ, IL1, CEP.
    (name=nose_touch, members=[CEPDL, CEPDR, CEPVL, CEPVR, IL1DL, IL1DR, IL1L, IL1R, IL1VL, IL1VR, OLQDL, OLQDR, OLQVL, OLQVR]),
    // Oxygen and carbon dioxide: URX, AQR, PQR (oxygen), BAG (CO2).
    (name=oxygen_co2, members=[AQR, BAGL, BAGR, PQR, URXL, URXR]),
    // Locomotion command interneurons: AVA, AVD, AVE (backward), AVB, PVC (forward).
    (name=command_interneurons, members=[AVAL, AVAR, AVBL, AVBR, AVDL, AVDR, AVEL, AVER, PVCL, PVCR]),
    // Excitatory motor neurons for forward crawling: VB, DB.
    (name=forward_motor, members=[DB1, DB2, DB3, DB4, DB5, DB6, DB7, VB1, VB10, VB11, VB2, VB3, VB4, VB5, VB6, VB7, VB8, VB9]),
    // Excitatory motor neurons for backward crawling: VA, DA.
    (name=backward_motor, members=[DA1, DA2, DA3, DA4, DA5, DA6, DA7, DA8, DA9, VA1, VA10, VA11, VA12, VA2, VA3, VA4, VA5, VA6, VA7, VA8, VA9]),
    // GABAergic motor neurons that relax the opposite muscles: DD, VD.
    (name=inhibitory_motor, members=[DD1, DD2, DD3, DD4, DD5, DD6, VD1, VD10, VD11, VD12, VD13, VD2, VD3, VD4, VD5, VD6, VD7, VD8, VD9]),
    // The pharyngeal nervous system (feeding), nearly separate from the rest.
    (name=pharynx, members=[I1L, I1R, I2L, I2R, I3, I4, I5, I6, M1, M2L, M2R, M3L, M3R, M4, M5, MCL, MCR, MI, NSML, NSMR]),
    // Body muscles along the back.
    (name=dorsal_muscles, members=[MDL1, MDL2, MDL3, MDL4, MDL5, MDL6, MDL7, MDL8, MDL9, MDL10, MDL11, MDL12, MDL13, MDL14, MDL15, MDL16, MDL17, MDL18, MDL19, MDL20, MDL21, MDL22, MDL23, MDL24, MDR1, MDR2, MDR3, MDR4, MDR5, MDR6, MDR7, MDR8, MDR9, MDR10, MDR11, MDR12, MDR13, MDR14, MDR15, MDR16, MDR17, MDR18, MDR19, MDR20, MDR21, MDR22, MDR23, MDR24]),
    // Body muscles along the belly.
    (name=ventral_muscles, members=[MVL1, MVL2, MVL3, MVL4, MVL5, MVL6, MVL7, MVL8, MVL9, MVL10, MVL11, MVL12, MVL13, MVL14, MVL15, MVL16, MVL17, MVL18, MVL19, MVL20, MVL21, MVL22, MVL23, MVR1, MVR2, MVR3, MVR4, MVR5, MVR6, MVR7, MVR8, MVR9, MVR10, MVR11, MVR12, MVR13, MVR14, MVR15, MVR16, MVR17, MVR18, MVR19, MVR20, MVR21, MVR22, MVR23, MVR24]),
],
connections=[
    // Chemical synapses: weight from the synapse count.
    (from=ADAL, to=ADAL, type=chemical, weight=1.2, self=true),  // 6
    (from=ADAL, to=ADLL, type=chemical, weight=0.4),  // 2
    (from=ADAL, to=AIAL, type=chemical, weight=0.4),  // 2
    (from=ADAL, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=ADAL, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=ADAL, to=AVAL, type=chemical, weight=0.6),  // 3
    (from=ADAL, to=AVAR, type=chemical, weight=1.4),  // 7
    (from=ADAL, to=AVBL, type=chemical, weight=1),  // 5
    (from=ADAL, to=AVBR, type=chemical, weight=4.2),  // 21
    (from=ADAL, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=ADAL, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=ADAL, to=AVEL, type=chemical, weight=0.6),  // 3
    (from=ADAL, to=AVJR, type=chemical, weight=2.2),  // 11
    (from=ADAL, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=ADAL, to=RICL, type=chemical, weight=0.6),  // 3
    (from=ADAL, to=RICR, type=chemical, weight=0.2),  // 1
    (from=ADAL, to=RID, type=chemical, weight=0.2),  // 1
    (from=ADAL, to=RIML, type=chemical, weight=1.8),  // 9
    (from=ADAL, to=RIPL, type=chemical, weight=0.8),  // 4
    (from=ADAL, to=SMDVR, type=chemical, weight=0.6),  // 3
    (from=ADAL, to=URAVL, type=chemical, weight=0.2),  // 1
    (from=ADAL, to=URXL, type=chemical, weight=0.4),  // 2
    (from=ADAR, to=AIBL, type=chemical, weight=0.2),  // 1
    (from=ADAR, to=AIBR, type=chemical, weight=0.6),  // 3
    (from=ADAR, to=ASHR, type=chemical, weight=0.4),  // 2
    (from=ADAR, to=AVAR, type=chemical, weight=1.6),  // 8
    (from=ADAR, to=AVBL, type=chemical, weight=1.6),  // 8
    (from=ADAR, to=AVBR, type=chemical, weight=3),  // 15
    (from=ADAR, to=AVDL, type=chemical, weight=0.4),  // 2
    (from=ADAR, to=AVDR, type=chemical, weight=0.6),  // 3
    (from=ADAR, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=ADAR, to=AVJL, type=chemical, weight=2.6),  // 13
    (from=ADAR, to=PVR, type=chemical, weight=1.2),  // 6
    (from=ADAR, to=RIFR, type=chemical, weight=0.2),  // 1
    (from=ADAR, to=RIMR, type=chemical, weight=3),  // 15
    (from=ADAR, to=RIPR, type=chemical, weight=1.8),  // 9
    (from=ADAR, to=RIVR, type=chemical, weight=1),  // 5
    (from=ADAR, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=ADAR, to=URXR, type=chemical, weight=0.4),  // 2
    (from=ADAR, to=URYDR, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=ADAL, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=ADER, type=chemical, weight=1),  // 5
    (from=ADEL, to=ALML, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=AVAL, type=chemical, weight=1.4),  // 7
    (from=ADEL, to=AVAR, type=chemical, weight=1.8),  // 9
    (from=ADEL, to=AVDL, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=AVEL, type=chemical, weight=0.6),  // 3
    (from=ADEL, to=AVHL, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=AVL, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=BDUL, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=FLPL, type=chemical, weight=0.8),  // 4
    (from=ADEL, to=IL1L, type=chemical, weight=0.6),  // 3
    (from=ADEL, to=IL2L, type=chemical, weight=1),  // 5
    (from=ADEL, to=OLLL, type=chemical, weight=1.2),  // 6
    (from=ADEL, to=RIAL, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=RIFL, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=RIGL, type=chemical, weight=3.6),  // 18
    (from=ADEL, to=RIGR, type=chemical, weight=3),  // 15
    (from=ADEL, to=RIH, type=chemical, weight=0.6),  // 3
    (from=ADEL, to=RIVL, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=RIVR, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=RMDL, type=chemical, weight=2.2),  // 11
    (from=ADEL, to=RMER, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=RMGL, type=chemical, weight=1.4),  // 7
    (from=ADEL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=RMHR, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=SAADR, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=SIADR, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=SIBVR, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=SMBDR, type=chemical, weight=0.2),  // 1
    (from=ADEL, to=SMBVL, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=URBL, type=chemical, weight=0.4),  // 2
    (from=ADEL, to=VB1, type=chemical, weight=0.4),  // 2
    (from=ADER, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=ADEL, type=chemical, weight=0.6),  // 3
    (from=ADER, to=ALNR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=ASIR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=AVAL, type=chemical, weight=1.8),  // 9
    (from=ADER, to=AVAR, type=chemical, weight=0.8),  // 4
    (from=ADER, to=AVDR, type=chemical, weight=1),  // 5
    (from=ADER, to=AVER, type=chemical, weight=0.8),  // 4
    (from=ADER, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=CEPDR, type=chemical, weight=1),  // 5
    (from=ADER, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=FLPL, type=chemical, weight=0.2),  // 1
    (from=ADER, to=FLPR, type=chemical, weight=0.8),  // 4
    (from=ADER, to=IL1R, type=chemical, weight=0.2),  // 1
    (from=ADER, to=IL2R, type=chemical, weight=0.2),  // 1
    (from=ADER, to=OLLR, type=chemical, weight=0.6),  // 3
    (from=ADER, to=RIAR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=RIGL, type=chemical, weight=2.4),  // 12
    (from=ADER, to=RIGR, type=chemical, weight=2.2),  // 11
    (from=ADER, to=RMDL, type=chemical, weight=0.2),  // 1
    (from=ADER, to=RMDR, type=chemical, weight=1.2),  // 6
    (from=ADER, to=RMGR, type=chemical, weight=1),  // 5
    (from=ADER, to=SMDVR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=URBR, type=chemical, weight=0.2),  // 1
    (from=ADER, to=URXR, type=chemical, weight=0.4),  // 2
    (from=ADFL, to=ADAL, type=chemical, weight=0.4),  // 2
    (from=ADFL, to=ADLL, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=AFDL, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=AIAL, type=chemical, weight=0.4),  // 2
    (from=ADFL, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=ADFL, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=AIZL, type=chemical, weight=7.8),  // 39
    (from=ADFL, to=AUAL, type=chemical, weight=2.4),  // 12
    (from=ADFL, to=AWBL, type=chemical, weight=0.4),  // 2
    (from=ADFL, to=AWCR, type=chemical, weight=0.4),  // 2
    (from=ADFL, to=RIAL, type=chemical, weight=9.2),  // 46
    (from=ADFL, to=RIBL, type=chemical, weight=0.8),  // 4
    (from=ADFL, to=RIGL, type=chemical, weight=0.8),  // 4
    (from=ADFL, to=RIGR, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=RIR, type=chemical, weight=0.8),  // 4
    (from=ADFL, to=RIVL, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=SMBDL, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=SMBVL, type=chemical, weight=1.8),  // 9
    (from=ADFL, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=ADFL, to=URXL, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=ADAR, type=chemical, weight=0.8),  // 4
    (from=ADFR, to=ADFR, type=chemical, weight=0.2, self=true),  // 1
    (from=ADFR, to=AFDR, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=AIYR, type=chemical, weight=0.4),  // 2
    (from=ADFR, to=AIZR, type=chemical, weight=7.4),  // 37
    (from=ADFR, to=ASHR, type=chemical, weight=1.2),  // 6
    (from=ADFR, to=AUAR, type=chemical, weight=1.8),  // 9
    (from=ADFR, to=AVHL, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=AWAR, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=AWBR, type=chemical, weight=0.8),  // 4
    (from=ADFR, to=AWCR, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=BAGL, type=chemical, weight=1.2),  // 6
    (from=ADFR, to=OLQVR, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=ADFR, to=RIAR, type=chemical, weight=12),  // 61
    (from=ADFR, to=RIGR, type=chemical, weight=4.8),  // 24
    (from=ADFR, to=RIH, type=chemical, weight=0.4),  // 2
    (from=ADFR, to=RIR, type=chemical, weight=1.4),  // 7
    (from=ADFR, to=SMBDR, type=chemical, weight=0.4),  // 2
    (from=ADFR, to=SMBVR, type=chemical, weight=3.8),  // 19
    (from=ADFR, to=URXR, type=chemical, weight=2),  // 10
    (from=ADFR, to=URYVR, type=chemical, weight=0.4),  // 2
    (from=ADLL, to=ADAL, type=chemical, weight=0.2),  // 1
    (from=ADLL, to=AIAL, type=chemical, weight=3.8),  // 19
    (from=ADLL, to=AIBL, type=chemical, weight=5.2),  // 26
    (from=ADLL, to=ALA, type=chemical, weight=1),  // 5
    (from=ADLL, to=ASEL, type=chemical, weight=0.2),  // 1
    (from=ADLL, to=ASER, type=chemical, weight=2.4),  // 12
    (from=ADLL, to=ASGL, type=chemical, weight=0.4),  // 2
    (from=ADLL, to=ASHL, type=chemical, weight=1.2),  // 6
    (from=ADLL, to=AVAL, type=chemical, weight=1.8),  // 9
    (from=ADLL, to=AVAR, type=chemical, weight=1),  // 5
    (from=ADLL, to=AVBL, type=chemical, weight=2.4),  // 12
    (from=ADLL, to=AVDL, type=chemical, weight=0.8),  // 4
    (from=ADLL, to=AVDR, type=chemical, weight=3),  // 15
    (from=ADLL, to=AVJL, type=chemical, weight=0.6),  // 3
    (from=ADLL, to=AVJR, type=chemical, weight=1.8),  // 9
    (from=ADLL, to=AWAL, type=chemical, weight=0.2),  // 1
    (from=ADLL, to=AWBL, type=chemical, weight=0.6),  // 3
    (from=ADLL, to=AWCL, type=chemical, weight=0.4),  // 2
    (from=ADLL, to=OLQVL, type=chemical, weight=0.4),  // 2
    (from=ADLL, to=RIAL, type=chemical, weight=0.2),  // 1
    (from=ADLL, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=ADLL, to=RIPL, type=chemical, weight=0.6),  // 3
    (from=ADLL, to=RIR, type=chemical, weight=0.2),  // 1
    (from=ADLL, to=SMBVL, type=chemical, weight=1),  // 5
    (from=ADLR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=ADLR, to=ADLR, type=chemical, weight=0.6, self=true),  // 3
    (from=ADLR, to=AIAR, type=chemical, weight=4.4),  // 22
    (from=ADLR, to=AIBR, type=chemical, weight=5.4),  // 27
    (from=ADLR, to=ASER, type=chemical, weight=0.4),  // 2
    (from=ADLR, to=ASHR, type=chemical, weight=0.8),  // 4
    (from=ADLR, to=AVAR, type=chemical, weight=1.6),  // 8
    (from=ADLR, to=AVBL, type=chemical, weight=0.6),  // 3
    (from=ADLR, to=AVBR, type=chemical, weight=1.4),  // 7
    (from=ADLR, to=AVDL, type=chemical, weight=5.2),  // 26
    (from=ADLR, to=AVDR, type=chemical, weight=0.6),  // 3
    (from=ADLR, to=AVJL, type=chemical, weight=0.4),  // 2
    (from=ADLR, to=AVJR, type=chemical, weight=0.6),  // 3
    (from=ADLR, to=AWCR, type=chemical, weight=1.4),  // 7
    (from=ADLR, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=ADLR, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=ADLR, to=OLQVR, type=chemical, weight=0.2),  // 1
    (from=ADLR, to=PVCL, type=chemical, weight=0.6),  // 3
    (from=ADLR, to=RICL, type=chemical, weight=0.2),  // 1
    (from=ADLR, to=RICR, type=chemical, weight=1),  // 5
    (from=ADLR, to=RIFR, type=chemical, weight=0.4),  // 2
    (from=ADLR, to=RIPR, type=chemical, weight=0.4),  // 2
    (from=ADLR, to=SIBVL, type=chemical, weight=0.4),  // 2
    (from=ADLR, to=SMBVR, type=chemical, weight=1),  // 5
    (from=ADLR, to=URBR, type=chemical, weight=1.2),  // 6
    (from=ADLR, to=URXR, type=chemical, weight=1.6),  // 8
    (from=AFDL, to=AFDL, type=chemical, weight=0.2, self=true),  // 1
    (from=AFDL, to=AIBL, type=chemical, weight=0.2),  // 1
    (from=AFDL, to=AINR, type=chemical, weight=0.6),  // 3
    (from=AFDL, to=AIYL, type=chemical, weight=5),  // 25
    (from=AFDL, to=ASEL, type=chemical, weight=0.2),  // 1
    (from=AFDL, to=ASER, type=chemical, weight=0.2),  // 1
    (from=AFDL, to=AWBL, type=chemical, weight=0.8),  // 4
    (from=AFDR, to=AFDL, type=chemical, weight=0.2),  // 1
    (from=AFDR, to=AIYR, type=chemical, weight=5.8),  // 29
    (from=AFDR, to=ASEL, type=chemical, weight=0.2),  // 1
    (from=AFDR, to=ASER, type=chemical, weight=0.8),  // 4
    (from=AIAL, to=ADAL, type=chemical, weight=0.2),  // 1
    (from=AIAL, to=ADFL, type=chemical, weight=0.4),  // 2
    (from=AIAL, to=ADLL, type=chemical, weight=0.2),  // 1
    (from=AIAL, to=AIBL, type=chemical, weight=7),  // 35
    (from=AIAL, to=AIML, type=chemical, weight=1.2),  // 6
    (from=AIAL, to=AIZL, type=chemical, weight=0.8),  // 4
    (from=AIAL, to=ASEL, type=chemical, weight=1),  // 5
    (from=AIAL, to=ASER, type=chemical, weight=2),  // 10
    (from=AIAL, to=ASGL, type=chemical, weight=0.2),  // 1
    (from=AIAL, to=ASHL, type=chemical, weight=0.2),  // 1
    (from=AIAL, to=ASJL, type=chemical, weight=0.8),  // 4
    (from=AIAL, to=ASKL, type=chemical, weight=1.8),  // 9
    (from=AIAL, to=AWCL, type=chemical, weight=0.2),  // 1
    (from=AIAL, to=AWCR, type=chemical, weight=1.2),  // 6
    (from=AIAL, to=PVQL, type=chemical, weight=0.2),  // 1
    (from=AIAL, to=RIFL, type=chemical, weight=2),  // 10
    (from=AIAL, to=RIR, type=chemical, weight=0.4),  // 2
    (from=AIAL, to=RMGL, type=chemical, weight=0.4),  // 2
    (from=AIAR, to=ADAR, type=chemical, weight=0.8),  // 4
    (from=AIAR, to=ADLR, type=chemical, weight=2),  // 10
    (from=AIAR, to=AIBR, type=chemical, weight=6.6),  // 33
    (from=AIAR, to=AIZR, type=chemical, weight=0.4),  // 2
    (from=AIAR, to=ASER, type=chemical, weight=1),  // 5
    (from=AIAR, to=ASGR, type=chemical, weight=1),  // 5
    (from=AIAR, to=ASIR, type=chemical, weight=0.4),  // 2
    (from=AIAR, to=AWAR, type=chemical, weight=0.8),  // 4
    (from=AIAR, to=AWCL, type=chemical, weight=1.2),  // 6
    (from=AIAR, to=AWCR, type=chemical, weight=1.2),  // 6
    (from=AIAR, to=RIFR, type=chemical, weight=2),  // 10
    (from=AIBL, to=AIBL, type=chemical, weight=0.4, self=true),  // 2
    (from=AIBL, to=AIZR, type=chemical, weight=1.4),  // 7
    (from=AIBL, to=ASHL, type=chemical, weight=0.2),  // 1
    (from=AIBL, to=ASHR, type=chemical, weight=0.6),  // 3
    (from=AIBL, to=AVAL, type=chemical, weight=12),  // 5; tuned
    (from=AIBL, to=AVBL, type=chemical, weight=4.2),  // 21
    (from=AIBL, to=AVEL, type=chemical, weight=12),  // 1; tuned
    (from=AIBL, to=FLPL, type=chemical, weight=0.2),  // 1
    (from=AIBL, to=IL2DR, type=chemical, weight=0.2),  // 1
    (from=AIBL, to=RIBR, type=chemical, weight=3.2),  // 16
    (from=AIBL, to=RIFL, type=chemical, weight=0.2),  // 1
    (from=AIBL, to=RIGR, type=chemical, weight=1),  // 5
    (from=AIBL, to=RIML, type=glutamate_inhibitory, weight=0.2),  // 1
    (from=AIBL, to=RIMR, type=glutamate_inhibitory, weight=11.2),  // 56
    (from=AIBL, to=RMFR, type=chemical, weight=1.2),  // 6
    (from=AIBL, to=SAADL, type=chemical, weight=1.2),  // 6
    (from=AIBL, to=SAADR, type=chemical, weight=2),  // 10
    (from=AIBL, to=SAAVL, type=chemical, weight=0.6),  // 3
    (from=AIBL, to=SIADR, type=chemical, weight=0.4),  // 2
    (from=AIBL, to=SIAVR, type=chemical, weight=0.4),  // 2
    (from=AIBL, to=SIBDR, type=chemical, weight=0.6),  // 3
    (from=AIBL, to=SMDDR, type=chemical, weight=3.2),  // 16
    (from=AIBL, to=SMDVR, type=chemical, weight=0.8),  // 4
    (from=AIBR, to=ADLR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=AIAR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=AIYR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=AQR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=AUAL, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=AVAR, type=chemical, weight=12),  // 2; tuned
    (from=AIBR, to=AVBR, type=chemical, weight=2.6),  // 13
    (from=AIBR, to=AVEL, type=chemical, weight=12),  // 4; tuned
    (from=AIBR, to=AWCR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=DVA, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=RIAL, type=chemical, weight=0.4),  // 2
    (from=AIBR, to=RIBL, type=chemical, weight=2.2),  // 11
    (from=AIBR, to=RICR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=RIML, type=glutamate_inhibitory, weight=9.4),  // 47
    (from=AIBR, to=RIMR, type=glutamate_inhibitory, weight=1),  // 5
    (from=AIBR, to=RMFL, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=SAADL, type=chemical, weight=0.4),  // 2
    (from=AIBR, to=SAADR, type=chemical, weight=0.4),  // 2
    (from=AIBR, to=SAAVR, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=SIADL, type=chemical, weight=0.2),  // 1
    (from=AIBR, to=SIBVR, type=chemical, weight=0.4),  // 2
    (from=AIBR, to=SMDDL, type=chemical, weight=3.4),  // 17
    (from=AIBR, to=SMDVL, type=chemical, weight=1.4),  // 7
    (from=AIBR, to=VB1, type=chemical, weight=0.6),  // 3
    (from=AIML, to=AIAL, type=chemical, weight=2.2),  // 11
    (from=AIML, to=ALML, type=chemical, weight=0.2),  // 1
    (from=AIML, to=ASGL, type=chemical, weight=1.6),  // 8
    (from=AIML, to=ASJL, type=chemical, weight=0.4),  // 2
    (from=AIML, to=ASKL, type=chemical, weight=1.4),  // 7
    (from=AIML, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=AIML, to=AVFL, type=chemical, weight=1),  // 5
    (from=AIML, to=AVFR, type=chemical, weight=0.8),  // 4
    (from=AIML, to=AVHL, type=chemical, weight=0.4),  // 2
    (from=AIML, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=AIML, to=AVJL, type=chemical, weight=0.2),  // 1
    (from=AIML, to=CEPDL, type=chemical, weight=0.6),  // 3
    (from=AIML, to=PVQL, type=chemical, weight=0.2),  // 1
    (from=AIML, to=RID, type=chemical, weight=0.4),  // 2
    (from=AIML, to=RIFL, type=chemical, weight=0.4),  // 2
    (from=AIML, to=RMGL, type=chemical, weight=0.6),  // 3
    (from=AIML, to=SMBVL, type=chemical, weight=0.8),  // 4
    (from=AIML, to=URXL, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=ADFR, type=chemical, weight=0.4),  // 2
    (from=AIMR, to=AIAR, type=chemical, weight=2),  // 10
    (from=AIMR, to=AIMR, type=chemical, weight=0.2, self=true),  // 1
    (from=AIMR, to=ALA, type=chemical, weight=0.4),  // 2
    (from=AIMR, to=ASGR, type=chemical, weight=1.2),  // 6
    (from=AIMR, to=ASJR, type=chemical, weight=0.8),  // 4
    (from=AIMR, to=ASKR, type=chemical, weight=0.8),  // 4
    (from=AIMR, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=AIMR, to=AVFL, type=chemical, weight=0.6),  // 3
    (from=AIMR, to=AVFR, type=chemical, weight=0.8),  // 4
    (from=AIMR, to=AVHR, type=chemical, weight=0.4),  // 2
    (from=AIMR, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=BDUR, type=chemical, weight=0.4),  // 2
    (from=AIMR, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=HSNL, type=chemical, weight=0.6),  // 3
    (from=AIMR, to=HSNR, type=chemical, weight=0.6),  // 3
    (from=AIMR, to=OLQDR, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=PVNR, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=RIFR, type=chemical, weight=0.6),  // 3
    (from=AIMR, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=AIMR, to=RMGR, type=chemical, weight=0.8),  // 4
    (from=AIMR, to=URXR, type=chemical, weight=1),  // 5
    (from=AINL, to=AFDR, type=chemical, weight=2),  // 10
    (from=AINL, to=AIAR, type=chemical, weight=0.2),  // 1
    (from=AINL, to=ASEL, type=chemical, weight=0.2),  // 1
    (from=AINL, to=ASGR, type=chemical, weight=0.2),  // 1
    (from=AINL, to=ASIL, type=chemical, weight=2.2),  // 11
    (from=AINL, to=AUAR, type=chemical, weight=0.4),  // 2
    (from=AINL, to=BAGL, type=chemical, weight=1),  // 5
    (from=AINL, to=CEPVR, type=chemical, weight=0.4),  // 2
    (from=AINL, to=RIBL, type=chemical, weight=0.4),  // 2
    (from=AINL, to=RIBR, type=chemical, weight=0.6),  // 3
    (from=AINL, to=RID, type=chemical, weight=0.4),  // 2
    (from=AINL, to=RMDVL, type=chemical, weight=0.6),  // 3
    (from=AINL, to=RMFL, type=chemical, weight=0.2),  // 1
    (from=AINL, to=SAAVL, type=chemical, weight=0.6),  // 3
    (from=AINR, to=AFDL, type=chemical, weight=1.8),  // 9
    (from=AINR, to=AFDR, type=chemical, weight=0.6),  // 3
    (from=AINR, to=AIAL, type=chemical, weight=0.4),  // 2
    (from=AINR, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=AINR, to=AINL, type=chemical, weight=0.2),  // 1
    (from=AINR, to=AINR, type=chemical, weight=0.2, self=true),  // 1
    (from=AINR, to=ASEL, type=chemical, weight=0.2),  // 1
    (from=AINR, to=ASER, type=chemical, weight=0.6),  // 3
    (from=AINR, to=ASGL, type=chemical, weight=0.2),  // 1
    (from=AINR, to=AUAL, type=chemical, weight=0.2),  // 1
    (from=AINR, to=AUAR, type=chemical, weight=0.4),  // 2
    (from=AINR, to=AWCL, type=chemical, weight=0.4),  // 2
    (from=AINR, to=BAGR, type=chemical, weight=1.8),  // 9
    (from=AINR, to=CEPDL, type=chemical, weight=0.4),  // 2
    (from=AINR, to=RIBL, type=chemical, weight=1.6),  // 8
    (from=AINR, to=RID, type=chemical, weight=0.4),  // 2
    (from=AINR, to=URXL, type=chemical, weight=0.4),  // 2
    (from=AINR, to=URXR, type=chemical, weight=0.4),  // 2
    (from=AIYL, to=AFDL, type=chemical, weight=0.4),  // 2
    (from=AIYL, to=AIBL, type=chemical, weight=0.6),  // 3
    (from=AIYL, to=AIZL, type=acetylcholine_inhibitory, weight=12),  // 67
    (from=AIYL, to=ASER, type=chemical, weight=0.2),  // 1
    (from=AIYL, to=AWAL, type=chemical, weight=2.8),  // 14
    (from=AIYL, to=AWCL, type=chemical, weight=1),  // 5
    (from=AIYL, to=AWCR, type=chemical, weight=0.6),  // 3
    (from=AIYL, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=AIYL, to=RIAL, type=chemical, weight=10.2),  // 51
    (from=AIYL, to=RIBL, type=chemical, weight=8.4),  // 42
    (from=AIYL, to=RIH, type=chemical, weight=0.2),  // 1
    (from=AIYL, to=RIR, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=ADFR, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=AFDR, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=AINL, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=AIYL, type=chemical, weight=1.4),  // 7
    (from=AIYR, to=AIZR, type=acetylcholine_inhibitory, weight=12),  // 70
    (from=AIYR, to=ASEL, type=chemical, weight=0.4),  // 2
    (from=AIYR, to=ASER, type=chemical, weight=0.8),  // 4
    (from=AIYR, to=ASGR, type=chemical, weight=0.4),  // 2
    (from=AIYR, to=AWAR, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=AWBR, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=BAGR, type=chemical, weight=0.2),  // 1
    (from=AIYR, to=RIAR, type=chemical, weight=10),  // 50
    (from=AIYR, to=RIBR, type=chemical, weight=12),  // 60
    (from=AIYR, to=RIVR, type=chemical, weight=0.2),  // 1
    (from=AIZL, to=ADFL, type=chemical, weight=0.2),  // 1
    (from=AIZL, to=AFDL, type=chemical, weight=0.2),  // 1
    (from=AIZL, to=AIAL, type=chemical, weight=2.4),  // 12
    (from=AIZL, to=AIBL, type=chemical, weight=2),  // 10
    (from=AIZL, to=AIBR, type=chemical, weight=10.6),  // 53
    (from=AIZL, to=ASEL, type=chemical, weight=0.8),  // 4
    (from=AIZL, to=AVEL, type=chemical, weight=0.6),  // 3
    (from=AIZL, to=AVER, type=chemical, weight=5.2),  // 26
    (from=AIZL, to=AVKR, type=chemical, weight=0.8),  // 4
    (from=AIZL, to=AWCR, type=chemical, weight=0.4),  // 2
    (from=AIZL, to=DVA, type=chemical, weight=0.2),  // 1
    (from=AIZL, to=RIAL, type=chemical, weight=5.8),  // 29
    (from=AIZL, to=RICR, type=chemical, weight=2.2),  // 11
    (from=AIZL, to=RIGL, type=chemical, weight=0.8),  // 4
    (from=AIZL, to=RIML, type=chemical, weight=7),  // 35
    (from=AIZL, to=SMBDL, type=chemical, weight=4.8),  // 24
    (from=AIZL, to=SMBVL, type=chemical, weight=4.2),  // 21
    (from=AIZL, to=SMDVL, type=chemical, weight=0.6),  // 3
    (from=AIZL, to=URYDL, type=chemical, weight=0.6),  // 3
    (from=AIZL, to=VB2, type=chemical, weight=0.2),  // 1
    (from=AIZR, to=ADFR, type=chemical, weight=0.2),  // 1
    (from=AIZR, to=AIAR, type=chemical, weight=1),  // 5
    (from=AIZR, to=AIBL, type=chemical, weight=10),  // 50
    (from=AIZR, to=AIBR, type=chemical, weight=0.6),  // 3
    (from=AIZR, to=ASER, type=chemical, weight=0.4),  // 2
    (from=AIZR, to=AVEL, type=chemical, weight=5.6),  // 28
    (from=AIZR, to=AVER, type=chemical, weight=0.2),  // 1
    (from=AIZR, to=AWAR, type=chemical, weight=0.2),  // 1
    (from=AIZR, to=AWCR, type=chemical, weight=0.4),  // 2
    (from=AIZR, to=DVA, type=chemical, weight=0.6),  // 3
    (from=AIZR, to=RIAR, type=chemical, weight=5),  // 25
    (from=AIZR, to=RIMR, type=chemical, weight=6.8),  // 34
    (from=AIZR, to=SIADR, type=chemical, weight=0.2),  // 1
    (from=AIZR, to=SMBDR, type=chemical, weight=3.4),  // 17
    (from=AIZR, to=SMBVR, type=chemical, weight=2),  // 10
    (from=AIZR, to=SMDDR, type=chemical, weight=0.8),  // 4
    (from=ALA, to=ASJR, type=chemical, weight=0.8),  // 4
    (from=ALA, to=AVAR, type=chemical, weight=0.6),  // 3
    (from=ALA, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=ALA, to=AVEL, type=chemical, weight=1.6),  // 8
    (from=ALA, to=AVER, type=chemical, weight=0.8),  // 4
    (from=ALA, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=ALA, to=RMDR, type=chemical, weight=0.6),  // 3
    (from=ALML, to=AIML, type=chemical, weight=0.2),  // 1
    (from=ALML, to=ALML, type=chemical, weight=0.2, self=true),  // 1
    (from=ALML, to=AVDR, type=chemical, weight=0.6),  // 3
    (from=ALML, to=AVEL, type=chemical, weight=0.6),  // 3
    (from=ALML, to=BDUL, type=chemical, weight=3),  // 15
    (from=ALML, to=CEPDL, type=chemical, weight=0.4),  // 2
    (from=ALML, to=CEPVL, type=chemical, weight=0.6),  // 3
    (from=ALML, to=PVCL, type=glutamate_inhibitory, weight=2.2),  // 11
    (from=ALML, to=PVCR, type=glutamate_inhibitory, weight=0.8),  // 4
    (from=ALML, to=RICL, type=chemical, weight=0.4),  // 2
    (from=ALML, to=RICR, type=chemical, weight=0.6),  // 3
    (from=ALML, to=RIFL, type=chemical, weight=0.4),  // 2
    (from=ALML, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=ALML, to=RMGL, type=chemical, weight=0.6),  // 3
    (from=ALML, to=SDQL, type=chemical, weight=0.4),  // 2
    (from=ALML, to=SMBDR, type=chemical, weight=0.4),  // 2
    (from=ALMR, to=BDUR, type=chemical, weight=2.8),  // 14
    (from=ALMR, to=CEPDR, type=chemical, weight=0.2),  // 1
    (from=ALMR, to=CEPVR, type=chemical, weight=0.6),  // 3
    (from=ALMR, to=PVCR, type=glutamate_inhibitory, weight=2),  // 10
    (from=ALMR, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=ALMR, to=SIADL, type=chemical, weight=0.2),  // 1
    (from=ALMR, to=SMDDL, type=chemical, weight=0.2),  // 1
    (from=ALMR, to=URBR, type=chemical, weight=0.2),  // 1
    (from=ALNL, to=RIAL, type=chemical, weight=0.2),  // 1
    (from=ALNL, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=ALNL, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=ALNL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=ALNL, to=SAAVL, type=chemical, weight=1.6),  // 8
    (from=ALNL, to=SIADR, type=chemical, weight=0.2),  // 1
    (from=ALNL, to=SMBDR, type=chemical, weight=1.4),  // 7
    (from=ALNL, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=ALNR, to=ADER, type=chemical, weight=0.2),  // 1
    (from=ALNR, to=AVAL, type=chemical, weight=1.2),  // 6
    (from=ALNR, to=IL2DR, type=chemical, weight=1.4),  // 7
    (from=ALNR, to=RIML, type=chemical, weight=1),  // 5
    (from=ALNR, to=SAAVR, type=chemical, weight=0.6),  // 3
    (from=ALNR, to=SMBDL, type=chemical, weight=0.8),  // 4
    (from=ALNR, to=SMDDR, type=chemical, weight=0.2),  // 1
    (from=ALNR, to=SMDVL, type=chemical, weight=0.4),  // 2
    (from=AQR, to=AVAL, type=chemical, weight=0.8),  // 4
    (from=AQR, to=AVAR, type=chemical, weight=1.2),  // 6
    (from=AQR, to=AVBL, type=chemical, weight=1.4),  // 7
    (from=AQR, to=AVBR, type=chemical, weight=2.4),  // 12
    (from=AQR, to=AVDL, type=chemical, weight=0.6),  // 3
    (from=AQR, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=AQR, to=AVJL, type=chemical, weight=0.6),  // 3
    (from=AQR, to=BAGL, type=chemical, weight=1.6),  // 8
    (from=AQR, to=BAGR, type=chemical, weight=1),  // 5
    (from=AQR, to=DVA, type=chemical, weight=1.2),  // 6
    (from=AQR, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=AQR, to=PVCR, type=chemical, weight=0.8),  // 4
    (from=AQR, to=PVPL, type=chemical, weight=0.6),  // 3
    (from=AQR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=AQR, to=RIAL, type=chemical, weight=1.6),  // 8
    (from=AQR, to=RIAR, type=chemical, weight=0.8),  // 4
    (from=AQR, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=AQR, to=RIR, type=chemical, weight=0.2),  // 1
    (from=AQR, to=URXL, type=chemical, weight=1),  // 5
    (from=AS1, to=AS1, type=chemical, weight=0.6, self=true),  // 3
    (from=AS1, to=DA1, type=chemical, weight=1.6),  // 8
    (from=AS1, to=DB1, type=chemical, weight=0.6),  // 3
    (from=AS1, to=DD1, type=chemical, weight=0.4),  // 2
    (from=AS1, to=VD1, type=chemical, weight=4),  // 20
    (from=AS10, to=VD10, type=chemical, weight=2),  // 10
    (from=AS10, to=VD11, type=chemical, weight=2),  // 10
    (from=AS11, to=DD6, type=chemical, weight=1.2),  // 6
    (from=AS11, to=VD12, type=chemical, weight=4),  // 20
    (from=AS11, to=VD13, type=chemical, weight=0.8),  // 4
    (from=AS2, to=DB1, type=chemical, weight=0.2),  // 1
    (from=AS2, to=DD1, type=chemical, weight=0.6),  // 3
    (from=AS2, to=RID, type=chemical, weight=0.4),  // 2
    (from=AS2, to=VD2, type=chemical, weight=4.2),  // 21
    (from=AS3, to=DA3, type=chemical, weight=0.2),  // 1
    (from=AS3, to=VD3, type=chemical, weight=4.6),  // 23
    (from=AS4, to=DA3, type=chemical, weight=0.4),  // 2
    (from=AS4, to=DB2, type=chemical, weight=0.4),  // 2
    (from=AS4, to=DD1, type=chemical, weight=0.4),  // 2
    (from=AS4, to=DD2, type=chemical, weight=0.8),  // 4
    (from=AS4, to=VD4, type=chemical, weight=4.2),  // 21
    (from=AS5, to=AS5, type=chemical, weight=0.6, self=true),  // 3
    (from=AS5, to=VD5, type=chemical, weight=2.4),  // 12
    (from=AS6, to=DA5, type=chemical, weight=0.2),  // 1
    (from=AS6, to=DB4, type=chemical, weight=0.2),  // 1
    (from=AS6, to=VD6, type=chemical, weight=4),  // 20
    (from=AS7, to=VD7, type=chemical, weight=4),  // 20
    (from=AS8, to=VD8, type=chemical, weight=4),  // 20
    (from=AS9, to=VD9, type=chemical, weight=4),  // 20
    (from=ASEL, to=ADFR, type=chemical, weight=0.2),  // 1
    (from=ASEL, to=AFDR, type=chemical, weight=0.6),  // 3
    (from=ASEL, to=AIAL, type=chemical, weight=1.2),  // 6
    (from=ASEL, to=AIBL, type=glutamate_inhibitory, weight=3.2),  // 16
    (from=ASEL, to=AIBR, type=glutamate_inhibitory, weight=2.6),  // 13
    (from=ASEL, to=AIYL, type=chemical, weight=6.4),  // 32
    (from=ASEL, to=AIYR, type=chemical, weight=4.2),  // 21
    (from=ASEL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=ASEL, to=ASER, type=chemical, weight=0.4),  // 2
    (from=ASEL, to=ASJL, type=chemical, weight=0.2),  // 1
    (from=ASEL, to=AWBL, type=chemical, weight=0.2),  // 1
    (from=ASEL, to=AWCL, type=chemical, weight=3.2),  // 16
    (from=ASEL, to=AWCR, type=chemical, weight=2.2),  // 11
    (from=ASEL, to=IL2R, type=chemical, weight=0.2),  // 1
    (from=ASEL, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=ASEL, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=ASEL, to=RIR, type=chemical, weight=0.2),  // 1
    (from=ASER, to=ADLL, type=chemical, weight=0.8),  // 4
    (from=ASER, to=ADLR, type=chemical, weight=0.2),  // 1
    (from=ASER, to=AFDL, type=chemical, weight=0.4),  // 2
    (from=ASER, to=AFDR, type=chemical, weight=0.6),  // 3
    (from=ASER, to=AIAL, type=chemical, weight=1.6),  // 8
    (from=ASER, to=AIAR, type=chemical, weight=0.8),  // 4
    (from=ASER, to=AIBL, type=chemical, weight=1.2),  // 4; tuned x1.5
    (from=ASER, to=AIBR, type=chemical, weight=9.6),  // 32; tuned x1.5
    (from=ASER, to=AIYL, type=glutamate_inhibitory, weight=1.8),  // 9
    (from=ASER, to=AIYR, type=glutamate_inhibitory, weight=7.6),  // 38
    (from=ASER, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=ASER, to=ASEL, type=chemical, weight=0.6),  // 3
    (from=ASER, to=ASHR, type=chemical, weight=0.4),  // 2
    (from=ASER, to=ASKL, type=chemical, weight=0.2),  // 1
    (from=ASER, to=AWAR, type=chemical, weight=0.2),  // 1
    (from=ASER, to=AWCL, type=chemical, weight=0.2),  // 1
    (from=ASER, to=AWCR, type=chemical, weight=0.2),  // 1
    (from=ASGL, to=AIAL, type=chemical, weight=9.2),  // 46
    (from=ASGL, to=AIBL, type=chemical, weight=3.4),  // 17
    (from=ASGL, to=AINR, type=chemical, weight=0.4),  // 2
    (from=ASGL, to=ASKL, type=chemical, weight=0.4),  // 2
    (from=ASGR, to=AIAR, type=chemical, weight=10.2),  // 51
    (from=ASGR, to=AIBR, type=chemical, weight=4),  // 20
    (from=ASGR, to=AIYR, type=chemical, weight=0.2),  // 1
    (from=ASGR, to=ASER, type=chemical, weight=0.6),  // 3
    (from=ASGR, to=RIFR, type=chemical, weight=2.8),  // 14
    (from=ASHL, to=ADAL, type=chemical, weight=0.4),  // 2
    (from=ASHL, to=ADFL, type=chemical, weight=1.2),  // 6
    (from=ASHL, to=ADLL, type=chemical, weight=1.2),  // 6
    (from=ASHL, to=AIAL, type=chemical, weight=4.8),  // 24
    (from=ASHL, to=AIBL, type=chemical, weight=2.6),  // 13
    (from=ASHL, to=AIZL, type=chemical, weight=0.6),  // 3
    (from=ASHL, to=ASKL, type=chemical, weight=0.2),  // 1
    (from=ASHL, to=AVAL, type=chemical, weight=3),  // 15
    (from=ASHL, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=ASHL, to=AVBL, type=chemical, weight=2.8),  // 14
    (from=ASHL, to=AVDL, type=chemical, weight=1.4),  // 7
    (from=ASHL, to=AVDR, type=chemical, weight=4),  // 20
    (from=ASHL, to=AVFL, type=chemical, weight=0.4),  // 2
    (from=ASHL, to=AVHR, type=chemical, weight=0.4),  // 2
    (from=ASHL, to=HSNL, type=chemical, weight=0.4),  // 2
    (from=ASHL, to=RIAL, type=chemical, weight=1.8),  // 9
    (from=ASHL, to=RIML, type=chemical, weight=0.8),  // 4
    (from=ASHL, to=RIPL, type=chemical, weight=0.8),  // 4
    (from=ASHL, to=RIR, type=chemical, weight=0.8),  // 4
    (from=ASHL, to=URXL, type=chemical, weight=0.4),  // 2
    (from=ASHR, to=ADAR, type=chemical, weight=1),  // 5
    (from=ASHR, to=ADFR, type=chemical, weight=0.6),  // 3
    (from=ASHR, to=ADLR, type=chemical, weight=2.6),  // 13
    (from=ASHR, to=AIAR, type=chemical, weight=5.6),  // 28
    (from=ASHR, to=AIBR, type=chemical, weight=1.4),  // 7
    (from=ASHR, to=ASHR, type=chemical, weight=0.4, self=true),  // 2
    (from=ASHR, to=AVAR, type=chemical, weight=2),  // 10
    (from=ASHR, to=AVBR, type=chemical, weight=1.2),  // 6
    (from=ASHR, to=AVDL, type=chemical, weight=5.4),  // 27
    (from=ASHR, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=ASHR, to=AVER, type=chemical, weight=1.4),  // 7
    (from=ASHR, to=AVHL, type=chemical, weight=0.2),  // 1
    (from=ASHR, to=AWAR, type=chemical, weight=0.2),  // 1
    (from=ASHR, to=AWBL, type=chemical, weight=0.2),  // 1
    (from=ASHR, to=HSNL, type=chemical, weight=0.8),  // 4
    (from=ASHR, to=HSNR, type=chemical, weight=1),  // 5
    (from=ASHR, to=PVCL, type=chemical, weight=0.6),  // 3
    (from=ASHR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=ASHR, to=RIAR, type=chemical, weight=0.6),  // 3
    (from=ASHR, to=RMGR, type=chemical, weight=1.2),  // 6
    (from=ASHR, to=SMBVR, type=chemical, weight=1.4),  // 7
    (from=ASIL, to=ADFL, type=chemical, weight=0.2),  // 1
    (from=ASIL, to=AIAL, type=chemical, weight=0.4),  // 2
    (from=ASIL, to=AIBL, type=chemical, weight=0.6),  // 3
    (from=ASIL, to=AIYL, type=chemical, weight=0.6),  // 3
    (from=ASIL, to=AIYR, type=chemical, weight=0.4),  // 2
    (from=ASIL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=ASIL, to=ASER, type=chemical, weight=1.6),  // 8
    (from=ASIL, to=ASGL, type=chemical, weight=0.6),  // 3
    (from=ASIL, to=ASKL, type=chemical, weight=0.6),  // 3
    (from=ASIL, to=AWAR, type=chemical, weight=0.4),  // 2
    (from=ASIL, to=AWCL, type=chemical, weight=0.6),  // 3
    (from=ASIL, to=AWCR, type=chemical, weight=0.8),  // 4
    (from=ASIL, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=ASIL, to=RIAL, type=chemical, weight=0.6),  // 3
    (from=ASIL, to=RIBL, type=chemical, weight=0.2),  // 1
    (from=ASIL, to=RMFL, type=chemical, weight=0.2),  // 1
    (from=ASIL, to=SAAVL, type=chemical, weight=0.4),  // 2
    (from=ASIR, to=ADLR, type=chemical, weight=0.2),  // 1
    (from=ASIR, to=AIAL, type=chemical, weight=0.2),  // 1
    (from=ASIR, to=AIAR, type=chemical, weight=0.8),  // 4
    (from=ASIR, to=AIBR, type=chemical, weight=0.6),  // 3
    (from=ASIR, to=ASEL, type=chemical, weight=0.4),  // 2
    (from=ASIR, to=ASER, type=chemical, weight=0.4),  // 2
    (from=ASIR, to=ASGR, type=chemical, weight=0.6),  // 3
    (from=ASIR, to=ASHR, type=chemical, weight=0.4),  // 2
    (from=ASIR, to=AWAR, type=chemical, weight=0.2),  // 1
    (from=ASIR, to=AWCL, type=chemical, weight=0.4),  // 2
    (from=ASIR, to=AWCR, type=chemical, weight=1),  // 5
    (from=ASIR, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=ASJL, to=ALA, type=chemical, weight=0.6),  // 3
    (from=ASJL, to=ASJR, type=chemical, weight=0.2),  // 1
    (from=ASJL, to=ASKL, type=chemical, weight=2.4),  // 12
    (from=ASJL, to=ASKR, type=chemical, weight=0.2),  // 1
    (from=ASJL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=ASJL, to=HSNL, type=chemical, weight=0.2),  // 1
    (from=ASJL, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=ASJL, to=PVQL, type=chemical, weight=6.8),  // 34
    (from=ASJR, to=ASKR, type=chemical, weight=2.4),  // 12
    (from=ASJR, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=ASJR, to=PVQR, type=chemical, weight=3.8),  // 19
    (from=ASKL, to=AIAL, type=chemical, weight=5.8),  // 29
    (from=ASKL, to=AIBL, type=chemical, weight=1.8),  // 9
    (from=ASKL, to=AIML, type=chemical, weight=1),  // 5
    (from=ASKL, to=ASER, type=chemical, weight=0.8),  // 4
    (from=ASKL, to=ASJL, type=chemical, weight=0.2),  // 1
    (from=ASKR, to=ADLR, type=chemical, weight=0.6),  // 3
    (from=ASKR, to=AIAL, type=chemical, weight=0.2),  // 1
    (from=ASKR, to=AIAR, type=chemical, weight=7),  // 35
    (from=ASKR, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=ASKR, to=AIMR, type=chemical, weight=1),  // 5
    (from=ASKR, to=ALA, type=chemical, weight=0.2),  // 1
    (from=ASKR, to=ASER, type=chemical, weight=0.2),  // 1
    (from=ASKR, to=ASGR, type=chemical, weight=0.2),  // 1
    (from=ASKR, to=AWAR, type=chemical, weight=0.4),  // 2
    (from=ASKR, to=CEPVR, type=chemical, weight=0.4),  // 2
    (from=ASKR, to=HSNL, type=chemical, weight=0.2),  // 1
    (from=ASKR, to=RIFR, type=chemical, weight=0.2),  // 1
    (from=AUAL, to=ADFL, type=chemical, weight=0.2),  // 1
    (from=AUAL, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=AUAL, to=AIYL, type=chemical, weight=0.2),  // 1
    (from=AUAL, to=AIZL, type=chemical, weight=0.4),  // 2
    (from=AUAL, to=AVAL, type=chemical, weight=6.6),  // 11; tuned x3
    (from=AUAL, to=AVDR, type=chemical, weight=1.2),  // 2; tuned x3
    (from=AUAL, to=AVEL, type=chemical, weight=5.4),  // 9; tuned x3
    (from=AUAL, to=BAGR, type=chemical, weight=0.6),  // 3
    (from=AUAL, to=DVA, type=chemical, weight=0.4),  // 2
    (from=AUAL, to=RIAL, type=chemical, weight=4.2),  // 21
    (from=AUAL, to=RIBL, type=chemical, weight=7),  // 35
    (from=AUAL, to=URXL, type=chemical, weight=0.2),  // 1
    (from=AUAR, to=AINL, type=chemical, weight=0.2),  // 1
    (from=AUAR, to=AINR, type=chemical, weight=0.2),  // 1
    (from=AUAR, to=AIYR, type=chemical, weight=0.2),  // 1
    (from=AUAR, to=AIZR, type=chemical, weight=0.4),  // 2
    (from=AUAR, to=AVAR, type=chemical, weight=1.8),  // 3; tuned x3
    (from=AUAR, to=AVER, type=chemical, weight=7.8),  // 13; tuned x3
    (from=AUAR, to=BAGL, type=chemical, weight=0.2),  // 1
    (from=AUAR, to=RIAR, type=chemical, weight=4.4),  // 22
    (from=AUAR, to=RIBR, type=chemical, weight=6.2),  // 31
    (from=AUAR, to=URXR, type=chemical, weight=1),  // 5
    (from=AVAL, to=AS10, type=chemical, weight=1),  // 5
    (from=AVAL, to=AS11, type=chemical, weight=1.6),  // 8
    (from=AVAL, to=AS2, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=AS4, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=AS5, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=AS7, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=AS8, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=AS9, type=chemical, weight=2.2),  // 11
    (from=AVAL, to=AVAR, type=chemical, weight=2.4),  // 12
    (from=AVAL, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=AVDL, type=chemical, weight=0.6),  // 3
    (from=AVAL, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=AVAL, to=AVER, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=DA1, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=DA2, type=chemical, weight=2),  // 10
    (from=AVAL, to=DA3, type=chemical, weight=2.4),  // 12
    (from=AVAL, to=DA4, type=chemical, weight=2.4),  // 12
    (from=AVAL, to=DA5, type=chemical, weight=2.8),  // 14
    (from=AVAL, to=DA7, type=chemical, weight=0.8),  // 4
    (from=AVAL, to=DA8, type=chemical, weight=1),  // 5
    (from=AVAL, to=DA9, type=chemical, weight=0.6),  // 3
    (from=AVAL, to=DB7, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=LUAL, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=LUAR, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=PVCL, type=assumed_inhibitory, weight=4.2),  // 21
    (from=AVAL, to=PVCR, type=assumed_inhibitory, weight=3.2),  // 16
    (from=AVAL, to=PVNL, type=chemical, weight=0.2),  // 1
    (from=AVAL, to=RIAL, type=chemical, weight=0.6),  // 3
    (from=AVAL, to=SABVL, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=VA1, type=chemical, weight=0.4),  // 2
    (from=AVAL, to=VA10, type=chemical, weight=1.8),  // 9
    (from=AVAL, to=VA11, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=VA12, type=chemical, weight=1),  // 5
    (from=AVAL, to=VA2, type=chemical, weight=1.6),  // 8
    (from=AVAL, to=VA3, type=chemical, weight=1.2),  // 6
    (from=AVAL, to=VA4, type=chemical, weight=1.4),  // 7
    (from=AVAL, to=VA5, type=chemical, weight=1.4),  // 7
    (from=AVAL, to=VA6, type=chemical, weight=1.6),  // 8
    (from=AVAL, to=VA7, type=chemical, weight=1.4),  // 7
    (from=AVAL, to=VA8, type=chemical, weight=1.4),  // 7
    (from=AVAL, to=VA9, type=chemical, weight=1.4),  // 7
    (from=AVAR, to=AS1, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=AS11, type=chemical, weight=2),  // 10
    (from=AVAR, to=AS2, type=chemical, weight=0.6),  // 3
    (from=AVAR, to=AS4, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=AS5, type=chemical, weight=0.2),  // 1
    (from=AVAR, to=AS6, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=AS7, type=chemical, weight=1.2),  // 6
    (from=AVAR, to=AS8, type=chemical, weight=2),  // 10
    (from=AVAR, to=AS9, type=chemical, weight=2),  // 10
    (from=AVAR, to=AVAL, type=chemical, weight=1.4),  // 7
    (from=AVAR, to=AVBL, type=chemical, weight=0.6),  // 3
    (from=AVAR, to=AVBR, type=chemical, weight=0.8),  // 4
    (from=AVAR, to=AVDL, type=chemical, weight=0.6),  // 3
    (from=AVAR, to=AVDR, type=chemical, weight=1.2),  // 6
    (from=AVAR, to=AVER, type=chemical, weight=0.6),  // 3
    (from=AVAR, to=DA1, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=DA2, type=chemical, weight=1.8),  // 9
    (from=AVAR, to=DA3, type=chemical, weight=1.6),  // 8
    (from=AVAR, to=DA4, type=chemical, weight=1.8),  // 9
    (from=AVAR, to=DA5, type=chemical, weight=1.8),  // 9
    (from=AVAR, to=DA6, type=chemical, weight=0.8),  // 4
    (from=AVAR, to=DA7, type=chemical, weight=1.2),  // 6
    (from=AVAR, to=DA8, type=chemical, weight=4),  // 20
    (from=AVAR, to=DA9, type=chemical, weight=0.6),  // 3
    (from=AVAR, to=DB2, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=DB3, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=LUAL, type=chemical, weight=0.8),  // 4
    (from=AVAR, to=LUAR, type=chemical, weight=3.2),  // 16
    (from=AVAR, to=PVCL, type=assumed_inhibitory, weight=4),  // 20
    (from=AVAR, to=PVCR, type=assumed_inhibitory, weight=4),  // 20
    (from=AVAR, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=AVAR, to=SAAVR, type=chemical, weight=1.2),  // 6
    (from=AVAR, to=SABVR, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=SMDVR, type=chemical, weight=0.2),  // 1
    (from=AVAR, to=VA10, type=chemical, weight=0.8),  // 4
    (from=AVAR, to=VA11, type=chemical, weight=2.6),  // 13
    (from=AVAR, to=VA2, type=chemical, weight=1),  // 5
    (from=AVAR, to=VA3, type=chemical, weight=1.2),  // 6
    (from=AVAR, to=VA4, type=chemical, weight=1.2),  // 6
    (from=AVAR, to=VA5, type=chemical, weight=0.4),  // 2
    (from=AVAR, to=VA6, type=chemical, weight=1.8),  // 9
    (from=AVAR, to=VA7, type=chemical, weight=1.4),  // 7
    (from=AVAR, to=VA8, type=chemical, weight=1.4),  // 7
    (from=AVAR, to=VA9, type=chemical, weight=1.4),  // 7
    (from=AVBL, to=AS10, type=chemical, weight=0.4),  // 2
    (from=AVBL, to=AS4, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=AS5, type=chemical, weight=0.4),  // 2
    (from=AVBL, to=AVBR, type=chemical, weight=1.2),  // 6
    (from=AVBL, to=AVDR, type=chemical, weight=0.6),  // 3
    (from=AVBL, to=AVER, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=AVL, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=DA5, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=DA7, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=DVA, type=chemical, weight=0.4),  // 2
    (from=AVBL, to=PVCR, type=chemical, weight=0.4),  // 2
    (from=AVBL, to=PVNR, type=chemical, weight=0.6),  // 3
    (from=AVBL, to=PVPR, type=chemical, weight=0.6),  // 3
    (from=AVBL, to=SDQL, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=VA10, type=chemical, weight=0.2),  // 1
    (from=AVBL, to=VA2, type=chemical, weight=0.6),  // 3
    (from=AVBL, to=VB2, type=chemical, weight=0.6),  // 3
    (from=AVBL, to=VC3, type=chemical, weight=0.6),  // 3
    (from=AVBR, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=AS1, type=chemical, weight=0.4),  // 2
    (from=AVBR, to=AS10, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=AS3, type=chemical, weight=0.6),  // 3
    (from=AVBR, to=AS4, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=AVBR, to=AVDL, type=chemical, weight=0.8),  // 4
    (from=AVBR, to=AVER, type=chemical, weight=0.4),  // 2
    (from=AVBR, to=AVJL, type=chemical, weight=0.4),  // 2
    (from=AVBR, to=DA3, type=chemical, weight=0.6),  // 3
    (from=AVBR, to=DA4, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=DA7, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=DB4, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=AVBR, to=VA3, type=chemical, weight=0.6),  // 3
    (from=AVBR, to=VA4, type=chemical, weight=0.4),  // 2
    (from=AVBR, to=VD3, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=AS10, type=chemical, weight=0.2),  // 1
    (from=AVDL, to=AS11, type=chemical, weight=0.8),  // 4
    (from=AVDL, to=AS4, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=AVAL, type=chemical, weight=7.4),  // 37
    (from=AVDL, to=AVAR, type=chemical, weight=7.4),  // 37
    (from=AVDL, to=AVDR, type=chemical, weight=1),  // 5
    (from=AVDL, to=AVEL, type=chemical, weight=1),  // 5
    (from=AVDL, to=AVJL, type=chemical, weight=0.2),  // 1
    (from=AVDL, to=DA1, type=chemical, weight=0.8),  // 4
    (from=AVDL, to=DA2, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=DA3, type=chemical, weight=1.8),  // 9
    (from=AVDL, to=DA4, type=chemical, weight=0.6),  // 3
    (from=AVDL, to=DA5, type=chemical, weight=0.2),  // 1
    (from=AVDL, to=DA8, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=DVC, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=LUAL, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=AVDL, to=SABD, type=chemical, weight=1),  // 5
    (from=AVDL, to=SABVL, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=SABVR, type=chemical, weight=1),  // 5
    (from=AVDL, to=VA10, type=chemical, weight=0.4),  // 2
    (from=AVDL, to=VA12, type=chemical, weight=0.2),  // 1
    (from=AVDL, to=VA3, type=chemical, weight=0.6),  // 3
    (from=AVDL, to=VA5, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=ALA, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=AS10, type=chemical, weight=0.4),  // 2
    (from=AVDR, to=AS11, type=chemical, weight=0.6),  // 3
    (from=AVDR, to=AVAL, type=chemical, weight=8.2),  // 41
    (from=AVDR, to=AVAR, type=chemical, weight=10.4),  // 52
    (from=AVDR, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=AVDL, type=chemical, weight=0.6),  // 3
    (from=AVDR, to=AVER, type=chemical, weight=0.4),  // 2
    (from=AVDR, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=DA1, type=chemical, weight=1),  // 5
    (from=AVDR, to=DA2, type=chemical, weight=1),  // 5
    (from=AVDR, to=DA3, type=chemical, weight=0.6),  // 3
    (from=AVDR, to=DA4, type=chemical, weight=0.4),  // 2
    (from=AVDR, to=DA5, type=chemical, weight=0.6),  // 3
    (from=AVDR, to=DA8, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=DB1, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=DB4, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=DVC, type=chemical, weight=0.8),  // 4
    (from=AVDR, to=LUAL, type=chemical, weight=0.6),  // 3
    (from=AVDR, to=PQR, type=chemical, weight=0.6),  // 3
    (from=AVDR, to=PVCR, type=chemical, weight=0.4),  // 2
    (from=AVDR, to=SABD, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=SABVL, type=chemical, weight=1),  // 5
    (from=AVDR, to=SABVR, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=VA11, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=VA2, type=chemical, weight=0.2),  // 1
    (from=AVDR, to=VA3, type=chemical, weight=0.4),  // 2
    (from=AVDR, to=VA5, type=chemical, weight=0.6),  // 3
    (from=AVEL, to=ALML, type=chemical, weight=0.2),  // 1
    (from=AVEL, to=AS1, type=chemical, weight=0.6),  // 3
    (from=AVEL, to=AVAL, type=chemical, weight=3.4),  // 17
    (from=AVEL, to=AVAR, type=chemical, weight=0.6),  // 3
    (from=AVEL, to=AVDL, type=chemical, weight=1),  // 5
    (from=AVEL, to=DA1, type=chemical, weight=2.2),  // 11
    (from=AVEL, to=DA2, type=chemical, weight=1),  // 5
    (from=AVEL, to=DA3, type=chemical, weight=1.2),  // 6
    (from=AVEL, to=DB3, type=chemical, weight=0.2),  // 1
    (from=AVEL, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=AVEL, to=PVCR, type=chemical, weight=0.4),  // 2
    (from=AVEL, to=PVT, type=chemical, weight=0.2),  // 1
    (from=AVEL, to=RMGL, type=chemical, weight=0.4),  // 2
    (from=AVEL, to=SABD, type=chemical, weight=3.6),  // 18
    (from=AVEL, to=SABVL, type=chemical, weight=3.2),  // 16
    (from=AVEL, to=SABVR, type=chemical, weight=2.4),  // 12
    (from=AVEL, to=VA1, type=chemical, weight=2.4),  // 12
    (from=AVEL, to=VA3, type=chemical, weight=0.2),  // 1
    (from=AVEL, to=VD2, type=chemical, weight=0.2),  // 1
    (from=AVEL, to=VD3, type=chemical, weight=0.2),  // 1
    (from=AVER, to=AIZR, type=chemical, weight=0.2),  // 1
    (from=AVER, to=AS1, type=chemical, weight=1.2),  // 6
    (from=AVER, to=AS2, type=chemical, weight=0.8),  // 4
    (from=AVER, to=AS3, type=chemical, weight=0.2),  // 1
    (from=AVER, to=AVAL, type=chemical, weight=2.8),  // 14
    (from=AVER, to=AVAR, type=chemical, weight=6.6),  // 33
    (from=AVER, to=AVDL, type=chemical, weight=0.8),  // 4
    (from=AVER, to=AVDR, type=chemical, weight=0.8),  // 4
    (from=AVER, to=AVEL, type=chemical, weight=0.6),  // 3
    (from=AVER, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=AVER, to=DA1, type=chemical, weight=2.2),  // 11
    (from=AVER, to=DA2, type=chemical, weight=1.4),  // 7
    (from=AVER, to=DA3, type=chemical, weight=0.6),  // 3
    (from=AVER, to=DB3, type=chemical, weight=0.2),  // 1
    (from=AVER, to=OLLL, type=chemical, weight=0.2),  // 1
    (from=AVER, to=RIMR, type=chemical, weight=0.2),  // 1
    (from=AVER, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=AVER, to=SABD, type=chemical, weight=0.2),  // 1
    (from=AVER, to=SABVL, type=chemical, weight=2.4),  // 12
    (from=AVER, to=SABVR, type=chemical, weight=2.2),  // 11
    (from=AVER, to=URXR, type=chemical, weight=0.2),  // 1
    (from=AVER, to=VA1, type=chemical, weight=1),  // 5
    (from=AVER, to=VA2, type=chemical, weight=0.8),  // 4
    (from=AVER, to=VA3, type=chemical, weight=0.2),  // 1
    (from=AVER, to=VA4, type=chemical, weight=0.4),  // 2
    (from=AVFL, to=AIML, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=AS10, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=AVBL, type=chemical, weight=0.8),  // 4
    (from=AVFL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=AVFR, type=chemical, weight=2.4),  // 12
    (from=AVFL, to=AVG, type=chemical, weight=1),  // 5
    (from=AVFL, to=AVHL, type=chemical, weight=0.8),  // 4
    (from=AVFL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=AVJL, type=chemical, weight=0.4),  // 2
    (from=AVFL, to=AVL, type=chemical, weight=1),  // 5
    (from=AVFL, to=DVB, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=HSNL, type=chemical, weight=0.4),  // 2
    (from=AVFL, to=HSNR, type=chemical, weight=0.6),  // 3
    (from=AVFL, to=PVNL, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=PVQL, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=RIFL, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=RIFR, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=SMBVL, type=chemical, weight=0.2),  // 1
    (from=AVFL, to=VB1, type=chemical, weight=0.4),  // 2
    (from=AVFL, to=VB2, type=chemical, weight=0.4),  // 2
    (from=AVFL, to=VC1, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=AIAL, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=AIML, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=AVBL, type=chemical, weight=1.2),  // 6
    (from=AVFR, to=AVBR, type=chemical, weight=1.2),  // 6
    (from=AVFR, to=AVFL, type=chemical, weight=1.4),  // 7
    (from=AVFR, to=AVG, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=AVHL, type=chemical, weight=0.6),  // 3
    (from=AVFR, to=AVHR, type=chemical, weight=0.6),  // 3
    (from=AVFR, to=AVJL, type=chemical, weight=1),  // 5
    (from=AVFR, to=HSNL, type=chemical, weight=0.8),  // 4
    (from=AVFR, to=HSNR, type=chemical, weight=0.6),  // 3
    (from=AVFR, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=PVDL, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=PVQL, type=chemical, weight=0.4),  // 2
    (from=AVFR, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=AVFR, to=VA2, type=chemical, weight=0.2),  // 1
    (from=AVG, to=AVAL, type=chemical, weight=0.6),  // 3
    (from=AVG, to=AVAR, type=chemical, weight=0.6),  // 3
    (from=AVG, to=AVBL, type=chemical, weight=1),  // 5
    (from=AVG, to=AVBR, type=chemical, weight=0.6),  // 3
    (from=AVG, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=AVG, to=AVDR, type=chemical, weight=0.6),  // 3
    (from=AVG, to=AVER, type=chemical, weight=0.2),  // 1
    (from=AVG, to=AVFL, type=chemical, weight=0.6),  // 3
    (from=AVG, to=AVG, type=chemical, weight=0.4, self=true),  // 2
    (from=AVG, to=AVJL, type=chemical, weight=1.4),  // 7
    (from=AVG, to=AVJR, type=chemical, weight=0.6),  // 3
    (from=AVG, to=DA8, type=chemical, weight=0.2),  // 1
    (from=AVG, to=DVC, type=chemical, weight=0.4),  // 2
    (from=AVG, to=PHAL, type=chemical, weight=0.6),  // 3
    (from=AVG, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=AVG, to=PVCR, type=chemical, weight=0.4),  // 2
    (from=AVG, to=PVNL, type=chemical, weight=0.4),  // 2
    (from=AVG, to=PVNR, type=chemical, weight=0.8),  // 4
    (from=AVG, to=PVQR, type=chemical, weight=0.4),  // 2
    (from=AVG, to=PVT, type=chemical, weight=0.4),  // 2
    (from=AVG, to=VA11, type=chemical, weight=0.2),  // 1
    (from=AVG, to=VA6, type=chemical, weight=0.2),  // 1
    (from=AVG, to=VC1, type=chemical, weight=0.4),  // 2
    (from=AVHL, to=ADFR, type=chemical, weight=1),  // 5
    (from=AVHL, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=AVHL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AVFL, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AVFR, type=chemical, weight=1),  // 5
    (from=AVHL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AVJL, type=chemical, weight=0.8),  // 4
    (from=AVHL, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=AWBR, type=chemical, weight=0.6),  // 3
    (from=AVHL, to=BDUR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=DD1, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=PVPR, type=chemical, weight=0.4),  // 2
    (from=AVHL, to=PVQR, type=chemical, weight=0.6),  // 3
    (from=AVHL, to=RIFR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=RIMR, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=RIR, type=chemical, weight=0.4),  // 2
    (from=AVHL, to=SABD, type=chemical, weight=0.2),  // 1
    (from=AVHL, to=SMBDR, type=chemical, weight=0.8),  // 4
    (from=AVHL, to=SMBVR, type=chemical, weight=0.8),  // 4
    (from=AVHL, to=VD1, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=ADLR, type=chemical, weight=0.6),  // 3
    (from=AVHR, to=AQR, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=ASKR, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=AVBL, type=chemical, weight=0.6),  // 3
    (from=AVHR, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=AVFL, type=chemical, weight=0.4),  // 2
    (from=AVHR, to=AVFR, type=chemical, weight=0.4),  // 2
    (from=AVHR, to=AVHL, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=AVJR, type=chemical, weight=1),  // 5
    (from=AVHR, to=AWBL, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=DVA, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=PVPL, type=chemical, weight=1.8),  // 9
    (from=AVHR, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=AVHR, to=RIR, type=chemical, weight=1.6),  // 8
    (from=AVHR, to=SMBDL, type=chemical, weight=0.6),  // 3
    (from=AVHR, to=SMBVL, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=AINL, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=AVBL, type=chemical, weight=1),  // 5
    (from=AVJL, to=AVBR, type=chemical, weight=1.2),  // 6
    (from=AVJL, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=AVHL, type=chemical, weight=0.6),  // 3
    (from=AVJL, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=PVCL, type=chemical, weight=1),  // 5
    (from=AVJL, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=PVNR, type=chemical, weight=0.8),  // 4
    (from=AVJL, to=RIFR, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=RIS, type=chemical, weight=0.2),  // 1
    (from=AVJL, to=SABD, type=chemical, weight=0.2),  // 1
    (from=AVJR, to=ALML, type=chemical, weight=0.6),  // 3
    (from=AVJR, to=AVAL, type=chemical, weight=0.8),  // 4
    (from=AVJR, to=AVAR, type=chemical, weight=1),  // 5
    (from=AVJR, to=AVBL, type=chemical, weight=2),  // 10
    (from=AVJR, to=AVBR, type=chemical, weight=0.4),  // 2
    (from=AVJR, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=AVJR, to=AVDR, type=chemical, weight=1.4),  // 7
    (from=AVJR, to=AVER, type=chemical, weight=0.6),  // 3
    (from=AVJR, to=AVJL, type=chemical, weight=0.2),  // 1
    (from=AVJR, to=AVM, type=chemical, weight=0.2),  // 1
    (from=AVJR, to=FLPR, type=chemical, weight=0.4),  // 2
    (from=AVJR, to=PVCL, type=chemical, weight=1),  // 5
    (from=AVJR, to=PVCR, type=chemical, weight=1.4),  // 7
    (from=AVJR, to=RID, type=chemical, weight=0.4),  // 2
    (from=AVJR, to=SABVL, type=chemical, weight=0.6),  // 3
    (from=AVKL, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=AVKL, to=AVEL, type=chemical, weight=0.8),  // 4
    (from=AVKL, to=AVER, type=chemical, weight=0.4),  // 2
    (from=AVKL, to=AVM, type=chemical, weight=0.4),  // 2
    (from=AVKL, to=DVA, type=chemical, weight=0.2),  // 1
    (from=AVKL, to=RIML, type=chemical, weight=0.6),  // 3
    (from=AVKL, to=RIMR, type=chemical, weight=0.4),  // 2
    (from=AVKL, to=RIVL, type=chemical, weight=1),  // 5
    (from=AVKL, to=RMDL, type=chemical, weight=0.2),  // 1
    (from=AVKL, to=RMFL, type=chemical, weight=0.4),  // 2
    (from=AVKL, to=SAADL, type=chemical, weight=0.2),  // 1
    (from=AVKL, to=SAADR, type=chemical, weight=0.6),  // 3
    (from=AVKL, to=SAAVL, type=chemical, weight=0.6),  // 3
    (from=AVKL, to=SIAVR, type=chemical, weight=0.4),  // 2
    (from=AVKL, to=SIBVR, type=chemical, weight=0.4),  // 2
    (from=AVKR, to=AVKL, type=chemical, weight=0.6),  // 3
    (from=AVKR, to=BDUL, type=chemical, weight=0.6),  // 3
    (from=AVKR, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=AVKR, to=PVQL, type=chemical, weight=0.2),  // 1
    (from=AVKR, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=AVKR, to=RIML, type=chemical, weight=1),  // 5
    (from=AVKR, to=RIMR, type=chemical, weight=0.6),  // 3
    (from=AVKR, to=RMDL, type=chemical, weight=0.2),  // 1
    (from=AVKR, to=RMDR, type=chemical, weight=0.4),  // 2
    (from=AVKR, to=RMFL, type=chemical, weight=0.4),  // 2
    (from=AVKR, to=RMGL, type=chemical, weight=0.4),  // 2
    (from=AVKR, to=RMHR, type=chemical, weight=0.2),  // 1
    (from=AVKR, to=SAADL, type=chemical, weight=0.4),  // 2
    (from=AVKR, to=SIADL, type=chemical, weight=0.6),  // 3
    (from=AVKR, to=SMBDL, type=chemical, weight=0.6),  // 3
    (from=AVKR, to=SMDDR, type=chemical, weight=0.6),  // 3
    (from=AVKR, to=SMDVR, type=chemical, weight=0.2),  // 1
    (from=AVL, to=AVEL, type=chemical, weight=0.6),  // 3
    (from=AVL, to=AVKR, type=chemical, weight=0.4),  // 2
    (from=AVL, to=DD1, type=chemical, weight=0.8),  // 4
    (from=AVL, to=DD6, type=chemical, weight=0.2),  // 1
    (from=AVL, to=DVB, type=chemical, weight=0.2),  // 1
    (from=AVL, to=DVC, type=chemical, weight=0.4),  // 2
    (from=AVL, to=HSNR, type=chemical, weight=0.4),  // 2
    (from=AVL, to=PVPR, type=chemical, weight=0.4),  // 2
    (from=AVL, to=PVWL, type=chemical, weight=0.2),  // 1
    (from=AVL, to=RIMR, type=chemical, weight=0.4),  // 2
    (from=AVL, to=RIS, type=chemical, weight=0.2),  // 1
    (from=AVL, to=SABD, type=chemical, weight=1.8),  // 9
    (from=AVL, to=SABVL, type=chemical, weight=1.8),  // 9
    (from=AVL, to=SABVR, type=chemical, weight=1.2),  // 6
    (from=AVL, to=VC1, type=chemical, weight=0.4),  // 2
    (from=AVL, to=VC2, type=chemical, weight=0.4),  // 2
    (from=AVL, to=VC6, type=chemical, weight=0.2),  // 1
    (from=AVL, to=VD12, type=chemical, weight=0.6),  // 3
    (from=AVM, to=ADER, type=chemical, weight=0.8),  // 4
    (from=AVM, to=AVBL, type=glutamate_inhibitory, weight=2.6),  // 13
    (from=AVM, to=AVBR, type=glutamate_inhibitory, weight=1.8),  // 9
    (from=AVM, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=AVM, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=AVM, to=AVHL, type=chemical, weight=0.6),  // 3
    (from=AVM, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=AVM, to=AVKL, type=chemical, weight=0.2),  // 1
    (from=AVM, to=BDUL, type=chemical, weight=0.6),  // 3
    (from=AVM, to=BDUR, type=chemical, weight=1),  // 5
    (from=AVM, to=DA1, type=chemical, weight=0.4),  // 2
    (from=AVM, to=PVCL, type=glutamate_inhibitory, weight=2),  // 10
    (from=AVM, to=PVCR, type=glutamate_inhibitory, weight=3.4),  // 17
    (from=AVM, to=PVNL, type=chemical, weight=0.8),  // 4
    (from=AVM, to=PVNR, type=chemical, weight=0.6),  // 3
    (from=AVM, to=PVR, type=chemical, weight=1.2),  // 6
    (from=AVM, to=RID, type=chemical, weight=0.4),  // 2
    (from=AVM, to=SIBVL, type=chemical, weight=0.8),  // 4
    (from=AVM, to=VA2, type=chemical, weight=0.2),  // 1
    (from=AVM, to=VB3, type=chemical, weight=0.2),  // 1
    (from=AWAL, to=ADAL, type=chemical, weight=0.4),  // 2
    (from=AWAL, to=AFDL, type=chemical, weight=1.4),  // 7
    (from=AWAL, to=AIYL, type=chemical, weight=12),  // 3; tuned
    (from=AWAL, to=AIZL, type=chemical, weight=4.6),  // 23
    (from=AWAL, to=ASEL, type=chemical, weight=1.4),  // 7
    (from=AWAL, to=ASGL, type=chemical, weight=0.2),  // 1
    (from=AWAL, to=ASHL, type=chemical, weight=0.4),  // 2
    (from=AWAL, to=AWBL, type=chemical, weight=1.8),  // 9
    (from=AWAR, to=ADFR, type=chemical, weight=1.8),  // 9
    (from=AWAR, to=AFDR, type=chemical, weight=4.6),  // 23
    (from=AWAR, to=AIAR, type=chemical, weight=0.6),  // 3
    (from=AWAR, to=AIYR, type=chemical, weight=12),  // 8; tuned
    (from=AWAR, to=AIZR, type=chemical, weight=5),  // 25
    (from=AWAR, to=ASER, type=chemical, weight=1),  // 5
    (from=AWAR, to=ASGR, type=chemical, weight=0.2),  // 1
    (from=AWAR, to=ASIL, type=chemical, weight=0.4),  // 2
    (from=AWAR, to=AUAR, type=chemical, weight=0.2),  // 1
    (from=AWAR, to=AWBR, type=chemical, weight=0.6),  // 3
    (from=AWAR, to=RIFR, type=chemical, weight=1),  // 5
    (from=AWAR, to=RIGR, type=chemical, weight=1.2),  // 6
    (from=AWAR, to=RIR, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=ADFL, type=chemical, weight=5),  // 25
    (from=AWBL, to=AIAL, type=chemical, weight=0.8),  // 4
    (from=AWBL, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=AWBL, to=AIYL, type=chemical, weight=0.2),  // 1
    (from=AWBL, to=AIZL, type=chemical, weight=3),  // 15
    (from=AWBL, to=ASEL, type=chemical, weight=0.2),  // 1
    (from=AWBL, to=ASHL, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=AVHR, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=AWAL, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=AWCL, type=chemical, weight=0.2),  // 1
    (from=AWBL, to=HSNL, type=chemical, weight=0.2),  // 1
    (from=AWBL, to=RIAL, type=chemical, weight=2),  // 10
    (from=AWBL, to=RIGL, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=SMBDL, type=chemical, weight=0.4),  // 2
    (from=AWBL, to=SMBVL, type=chemical, weight=0.6),  // 3
    (from=AWBR, to=ADFR, type=chemical, weight=1.4),  // 7
    (from=AWBR, to=AIMR, type=chemical, weight=0.2),  // 1
    (from=AWBR, to=AIYR, type=chemical, weight=0.2),  // 1
    (from=AWBR, to=AIZR, type=chemical, weight=1.6),  // 8
    (from=AWBR, to=ASER, type=chemical, weight=0.2),  // 1
    (from=AWBR, to=ASGR, type=chemical, weight=0.2),  // 1
    (from=AWBR, to=ASHR, type=chemical, weight=0.4),  // 2
    (from=AWBR, to=AVBR, type=chemical, weight=0.4),  // 2
    (from=AWBR, to=HSNL, type=chemical, weight=0.4),  // 2
    (from=AWBR, to=HSNR, type=chemical, weight=0.4),  // 2
    (from=AWBR, to=OLQVR, type=chemical, weight=0.2),  // 1
    (from=AWBR, to=RIAR, type=chemical, weight=0.6),  // 3
    (from=AWBR, to=RIFR, type=chemical, weight=0.2),  // 1
    (from=AWBR, to=RIR, type=chemical, weight=1.4),  // 7
    (from=AWBR, to=URYVR, type=chemical, weight=0.2),  // 1
    (from=AWCL, to=AFDL, type=chemical, weight=0.4),  // 2
    (from=AWCL, to=AIAL, type=chemical, weight=0.4),  // 2
    (from=AWCL, to=AIAR, type=chemical, weight=0.8),  // 4
    (from=AWCL, to=AIBL, type=chemical, weight=2.4),  // 12
    (from=AWCL, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=AWCL, to=AIYL, type=chemical, weight=4.4),  // 22
    (from=AWCL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=AWCL, to=ASER, type=chemical, weight=0.2),  // 1
    (from=AWCL, to=ASGR, type=chemical, weight=0.2),  // 1
    (from=AWCL, to=ASIL, type=chemical, weight=0.2),  // 1
    (from=AWCL, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=AWCL, to=AWCR, type=chemical, weight=2.2),  // 11
    (from=AWCL, to=RIAL, type=chemical, weight=1.2),  // 6
    (from=AWCL, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=AWCR, to=ADFR, type=chemical, weight=0.2),  // 1
    (from=AWCR, to=AIAL, type=chemical, weight=0.2),  // 1
    (from=AWCR, to=AIAR, type=chemical, weight=1.6),  // 8
    (from=AWCR, to=AIBL, type=chemical, weight=0.6),  // 3
    (from=AWCR, to=AIBR, type=chemical, weight=3.6),  // 18
    (from=AWCR, to=AIYL, type=chemical, weight=2.4),  // 12
    (from=AWCR, to=AIYR, type=chemical, weight=4.4),  // 22
    (from=AWCR, to=ASEL, type=chemical, weight=1.6),  // 8
    (from=AWCR, to=ASER, type=chemical, weight=1),  // 5
    (from=AWCR, to=ASGR, type=chemical, weight=0.6),  // 3
    (from=AWCR, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=AWCR, to=ASIL, type=chemical, weight=0.4),  // 2
    (from=AWCR, to=ASIR, type=chemical, weight=0.4),  // 2
    (from=AWCR, to=AWCL, type=chemical, weight=3.4),  // 17
    (from=AWCR, to=IL2L, type=chemical, weight=0.4),  // 2
    (from=AWCR, to=RIAL, type=chemical, weight=0.6),  // 3
    (from=AWCR, to=RIVL, type=chemical, weight=0.6),  // 3
    (from=BAGL, to=ADFR, type=chemical, weight=0.2),  // 1
    (from=BAGL, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=BAGL, to=AINL, type=chemical, weight=0.2),  // 1
    (from=BAGL, to=AIZR, type=chemical, weight=0.4),  // 2
    (from=BAGL, to=AUAR, type=chemical, weight=0.4),  // 2
    (from=BAGL, to=AVAR, type=chemical, weight=0.6),  // 3
    (from=BAGL, to=AVEL, type=chemical, weight=0.4),  // 2
    (from=BAGL, to=AVER, type=chemical, weight=1.4),  // 7
    (from=BAGL, to=BAGR, type=chemical, weight=0.2),  // 1
    (from=BAGL, to=CEPVR, type=chemical, weight=0.4),  // 2
    (from=BAGL, to=RIAR, type=chemical, weight=3.6),  // 18
    (from=BAGL, to=RIBR, type=chemical, weight=3.8),  // 19
    (from=BAGL, to=RID, type=chemical, weight=0.6),  // 3
    (from=BAGL, to=RIGL, type=chemical, weight=0.6),  // 3
    (from=BAGL, to=RIGR, type=chemical, weight=1.4),  // 7
    (from=BAGL, to=RIPR, type=chemical, weight=0.2),  // 1
    (from=BAGL, to=RIVR, type=chemical, weight=0.4),  // 2
    (from=BAGL, to=URAVR, type=chemical, weight=0.2),  // 1
    (from=BAGL, to=URXR, type=chemical, weight=0.2),  // 1
    (from=BAGR, to=AIYL, type=chemical, weight=0.6),  // 3
    (from=BAGR, to=AQR, type=chemical, weight=0.6),  // 3
    (from=BAGR, to=AVAL, type=chemical, weight=0.8),  // 4
    (from=BAGR, to=AVEL, type=chemical, weight=1.6),  // 8
    (from=BAGR, to=BAGL, type=chemical, weight=0.6),  // 3
    (from=BAGR, to=OLQVL, type=chemical, weight=0.4),  // 2
    (from=BAGR, to=RIAL, type=chemical, weight=3.6),  // 18
    (from=BAGR, to=RIBL, type=chemical, weight=4.4),  // 22
    (from=BAGR, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=BAGR, to=RIGL, type=chemical, weight=2),  // 10
    (from=BAGR, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=BDUL, to=ADAL, type=chemical, weight=0.4),  // 2
    (from=BDUL, to=ADEL, type=chemical, weight=1.2),  // 6
    (from=BDUL, to=ALML, type=chemical, weight=0.2),  // 1
    (from=BDUL, to=AVHL, type=chemical, weight=0.4),  // 2
    (from=BDUL, to=AVJR, type=chemical, weight=0.4),  // 2
    (from=BDUL, to=HSNL, type=chemical, weight=0.6),  // 3
    (from=BDUL, to=PVNL, type=chemical, weight=0.4),  // 2
    (from=BDUL, to=PVNR, type=chemical, weight=0.8),  // 4
    (from=BDUL, to=RIFL, type=chemical, weight=0.4),  // 2
    (from=BDUL, to=RMGL, type=chemical, weight=0.6),  // 3
    (from=BDUL, to=SAADL, type=chemical, weight=0.6),  // 3
    (from=BDUL, to=URADL, type=chemical, weight=0.6),  // 3
    (from=BDUR, to=ADER, type=chemical, weight=0.8),  // 4
    (from=BDUR, to=ALMR, type=chemical, weight=0.8),  // 4
    (from=BDUR, to=AVAL, type=chemical, weight=1.4),  // 7
    (from=BDUR, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=BDUR, to=AVHL, type=chemical, weight=0.4),  // 2
    (from=BDUR, to=AVJL, type=chemical, weight=1),  // 5
    (from=BDUR, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=BDUR, to=HSNR, type=chemical, weight=1.6),  // 8
    (from=BDUR, to=PVCL, type=chemical, weight=0.6),  // 3
    (from=BDUR, to=PVNL, type=chemical, weight=2.2),  // 11
    (from=BDUR, to=PVNR, type=chemical, weight=1),  // 5
    (from=BDUR, to=SDQL, type=chemical, weight=0.4),  // 2
    (from=BDUR, to=URADR, type=chemical, weight=0.6),  // 3
    (from=CEPDL, to=AFDL, type=chemical, weight=0.4),  // 2
    (from=CEPDL, to=AINL, type=chemical, weight=0.4),  // 2
    (from=CEPDL, to=ALML, type=chemical, weight=0.4),  // 2
    (from=CEPDL, to=AVER, type=chemical, weight=2.6),  // 13
    (from=CEPDL, to=CEPDR, type=chemical, weight=0.2),  // 1
    (from=CEPDL, to=IL1DL, type=chemical, weight=3.6),  // 18
    (from=CEPDL, to=IL2DL, type=chemical, weight=0.2),  // 1
    (from=CEPDL, to=OLLL, type=chemical, weight=1.6),  // 8
    (from=CEPDL, to=OLQDL, type=chemical, weight=5.4),  // 27
    (from=CEPDL, to=RIBL, type=chemical, weight=0.6),  // 3
    (from=CEPDL, to=RICL, type=chemical, weight=2.2),  // 11
    (from=CEPDL, to=RICR, type=chemical, weight=1.6),  // 8
    (from=CEPDL, to=RIH, type=chemical, weight=0.2),  // 1
    (from=CEPDL, to=RIPL, type=chemical, weight=1.6),  // 8
    (from=CEPDL, to=RIS, type=chemical, weight=0.6),  // 3
    (from=CEPDL, to=RMDVL, type=chemical, weight=2.6),  // 13
    (from=CEPDL, to=RMGL, type=chemical, weight=1.2),  // 6
    (from=CEPDL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=CEPDL, to=RMHR, type=chemical, weight=1.6),  // 8
    (from=CEPDL, to=SIADR, type=chemical, weight=0.8),  // 4
    (from=CEPDL, to=SIBDL, type=chemical, weight=0.4),  // 2
    (from=CEPDL, to=SIBVR, type=chemical, weight=0.4),  // 2
    (from=CEPDL, to=SMBDR, type=chemical, weight=1),  // 5
    (from=CEPDL, to=URADL, type=chemical, weight=1.6),  // 8
    (from=CEPDL, to=URBL, type=chemical, weight=2.2),  // 11
    (from=CEPDL, to=URYDL, type=chemical, weight=1.4),  // 7
    (from=CEPDR, to=AVEL, type=chemical, weight=1.8),  // 9
    (from=CEPDR, to=BDUR, type=chemical, weight=1),  // 5
    (from=CEPDR, to=CEPDR, type=chemical, weight=1.2, self=true),  // 6
    (from=CEPDR, to=IL1DR, type=chemical, weight=3),  // 15
    (from=CEPDR, to=IL1R, type=chemical, weight=0.2),  // 1
    (from=CEPDR, to=OLLR, type=chemical, weight=2.6),  // 13
    (from=CEPDR, to=OLQDR, type=chemical, weight=4),  // 20
    (from=CEPDR, to=RICL, type=chemical, weight=2.6),  // 13
    (from=CEPDR, to=RICR, type=chemical, weight=3.8),  // 19
    (from=CEPDR, to=RIFR, type=chemical, weight=0.4),  // 2
    (from=CEPDR, to=RIH, type=chemical, weight=0.8),  // 4
    (from=CEPDR, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=CEPDR, to=RMDVR, type=chemical, weight=0.6),  // 3
    (from=CEPDR, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=CEPDR, to=RMHL, type=chemical, weight=1.4),  // 7
    (from=CEPDR, to=RMHR, type=chemical, weight=0.2),  // 1
    (from=CEPDR, to=SIBDR, type=chemical, weight=0.2),  // 1
    (from=CEPDR, to=SMBDL, type=chemical, weight=0.2),  // 1
    (from=CEPDR, to=URADR, type=chemical, weight=0.6),  // 3
    (from=CEPDR, to=URBR, type=chemical, weight=2.8),  // 14
    (from=CEPDR, to=URXR, type=chemical, weight=0.4),  // 2
    (from=CEPDR, to=URYDR, type=chemical, weight=0.6),  // 3
    (from=CEPVL, to=AVER, type=chemical, weight=1),  // 5
    (from=CEPVL, to=IL1VL, type=chemical, weight=1.8),  // 9
    (from=CEPVL, to=OLLL, type=chemical, weight=0.8),  // 4
    (from=CEPVL, to=OLQVL, type=chemical, weight=3.8),  // 19
    (from=CEPVL, to=PVR, type=chemical, weight=0.6),  // 3
    (from=CEPVL, to=RIAL, type=chemical, weight=0.2),  // 1
    (from=CEPVL, to=RIBL, type=chemical, weight=0.6),  // 3
    (from=CEPVL, to=RICL, type=chemical, weight=4),  // 20
    (from=CEPVL, to=RICR, type=chemical, weight=3.4),  // 17
    (from=CEPVL, to=RIPL, type=chemical, weight=0.8),  // 4
    (from=CEPVL, to=RMDDL, type=chemical, weight=1.4),  // 7
    (from=CEPVL, to=RMDVR, type=chemical, weight=1.6),  // 8
    (from=CEPVL, to=RMGL, type=chemical, weight=0.4),  // 2
    (from=CEPVL, to=RMHL, type=chemical, weight=2),  // 10
    (from=CEPVL, to=RMHR, type=chemical, weight=1),  // 5
    (from=CEPVL, to=SIAVL, type=chemical, weight=1.2),  // 6
    (from=CEPVL, to=SMBVL, type=chemical, weight=0.2),  // 1
    (from=CEPVL, to=SMDVR, type=chemical, weight=0.2),  // 1
    (from=CEPVL, to=URAVL, type=chemical, weight=1.2),  // 6
    (from=CEPVL, to=URXL, type=chemical, weight=0.4),  // 2
    (from=CEPVL, to=URYVL, type=chemical, weight=1),  // 5
    (from=CEPVR, to=ADLR, type=chemical, weight=0.6),  // 3
    (from=CEPVR, to=ASGR, type=chemical, weight=0.4),  // 2
    (from=CEPVR, to=AVEL, type=chemical, weight=2.6),  // 13
    (from=CEPVR, to=CEPDR, type=chemical, weight=0.2),  // 1
    (from=CEPVR, to=IL1VR, type=chemical, weight=1.6),  // 8
    (from=CEPVR, to=IL2VR, type=chemical, weight=0.6),  // 3
    (from=CEPVR, to=OLLR, type=chemical, weight=2.8),  // 14
    (from=CEPVR, to=OLQVR, type=chemical, weight=2.2),  // 11
    (from=CEPVR, to=RIAL, type=chemical, weight=0.2),  // 1
    (from=CEPVR, to=RIAR, type=chemical, weight=0.2),  // 1
    (from=CEPVR, to=RICL, type=chemical, weight=2.6),  // 13
    (from=CEPVR, to=RICR, type=chemical, weight=2.4),  // 12
    (from=CEPVR, to=RIPR, type=chemical, weight=0.6),  // 3
    (from=CEPVR, to=RIVL, type=chemical, weight=0.4),  // 2
    (from=CEPVR, to=RMDDR, type=chemical, weight=0.8),  // 4
    (from=CEPVR, to=RMHR, type=chemical, weight=3),  // 15
    (from=CEPVR, to=SIAVR, type=chemical, weight=1.4),  // 7
    (from=CEPVR, to=SMBVR, type=chemical, weight=0.4),  // 2
    (from=CEPVR, to=SMDDR, type=chemical, weight=0.4),  // 2
    (from=CEPVR, to=URAVR, type=chemical, weight=0.6),  // 3
    (from=CEPVR, to=URYVR, type=chemical, weight=0.4),  // 2
    (from=DA1, to=AS1, type=chemical, weight=2.6),  // 13
    (from=DA1, to=DB1, type=chemical, weight=0.2),  // 1
    (from=DA1, to=DD1, type=chemical, weight=2.4),  // 12
    (from=DA1, to=FLPR, type=chemical, weight=0.4),  // 2
    (from=DA1, to=VD2, type=chemical, weight=0.8),  // 4
    (from=DA2, to=AS2, type=chemical, weight=0.2),  // 1
    (from=DA2, to=DA3, type=chemical, weight=0.2),  // 1
    (from=DA2, to=DB1, type=chemical, weight=0.2),  // 1
    (from=DA2, to=DD1, type=chemical, weight=1.4),  // 7
    (from=DA2, to=VD2, type=chemical, weight=3.4),  // 17
    (from=DA2, to=VD3, type=chemical, weight=2.2),  // 11
    (from=DA3, to=AS4, type=chemical, weight=0.4),  // 2
    (from=DA3, to=DA4, type=chemical, weight=0.4),  // 2
    (from=DA3, to=DB3, type=chemical, weight=0.4),  // 2
    (from=DA3, to=DD2, type=chemical, weight=0.6),  // 3
    (from=DA3, to=VD3, type=chemical, weight=8.6),  // 43
    (from=DA3, to=VD4, type=chemical, weight=2.6),  // 13
    (from=DA4, to=DB2, type=chemical, weight=0.4),  // 2
    (from=DA4, to=DD2, type=chemical, weight=0.8),  // 4
    (from=DA4, to=VD4, type=chemical, weight=2.2),  // 11
    (from=DA4, to=VD5, type=chemical, weight=4.2),  // 21
    (from=DA5, to=DA4, type=chemical, weight=0.2),  // 1
    (from=DA5, to=DB4, type=chemical, weight=0.2),  // 1
    (from=DA5, to=DD3, type=chemical, weight=2.4),  // 12
    (from=DA5, to=VD5, type=chemical, weight=0.2),  // 1
    (from=DA5, to=VD6, type=chemical, weight=4.4),  // 22
    (from=DA6, to=DA5, type=chemical, weight=0.2),  // 1
    (from=DA6, to=DB5, type=chemical, weight=0.2),  // 1
    (from=DA6, to=DD3, type=chemical, weight=1.4),  // 7
    (from=DA6, to=VD4, type=chemical, weight=0.6),  // 3
    (from=DA6, to=VD5, type=chemical, weight=0.6),  // 3
    (from=DA6, to=VD6, type=chemical, weight=2.6),  // 13
    (from=DA6, to=VD7, type=chemical, weight=2.6),  // 13
    (from=DA7, to=DA6, type=chemical, weight=0.2),  // 1
    (from=DA7, to=DB6, type=chemical, weight=0.2),  // 1
    (from=DA7, to=DD4, type=chemical, weight=0.6),  // 3
    (from=DA7, to=VD7, type=chemical, weight=2),  // 10
    (from=DA7, to=VD8, type=chemical, weight=2.4),  // 12
    (from=DA7, to=VD9, type=chemical, weight=2),  // 10
    (from=DA8, to=DA7, type=chemical, weight=0.2),  // 1
    (from=DA8, to=DB7, type=chemical, weight=0.2),  // 1
    (from=DA8, to=DD4, type=chemical, weight=0.8),  // 4
    (from=DA8, to=DD5, type=chemical, weight=0.8),  // 4
    (from=DA8, to=VD10, type=chemical, weight=1.4),  // 7
    (from=DA8, to=VD11, type=chemical, weight=1),  // 5
    (from=DA8, to=VD12, type=chemical, weight=1),  // 5
    (from=DA8, to=VD13, type=chemical, weight=1),  // 5
    (from=DA8, to=VD8, type=chemical, weight=1),  // 5
    (from=DA8, to=VD9, type=chemical, weight=1),  // 5
    (from=DA9, to=AS11, type=chemical, weight=0.2),  // 1
    (from=DA9, to=DA8, type=chemical, weight=0.2),  // 1
    (from=DA9, to=DB7, type=chemical, weight=0.2),  // 1
    (from=DA9, to=DD6, type=chemical, weight=0.8),  // 4
    (from=DA9, to=DVA, type=chemical, weight=0.2),  // 1
    (from=DA9, to=VA12, type=chemical, weight=0.2),  // 1
    (from=DA9, to=VD10, type=chemical, weight=1),  // 5
    (from=DA9, to=VD11, type=chemical, weight=2.2),  // 11
    (from=DA9, to=VD12, type=chemical, weight=2.2),  // 11
    (from=DA9, to=VD13, type=chemical, weight=0.2),  // 1
    (from=DA9, to=VD9, type=chemical, weight=1),  // 5
    (from=DB1, to=AS1, type=chemical, weight=5.6),  // 28
    (from=DB1, to=AS2, type=chemical, weight=0.8),  // 4
    (from=DB1, to=DA1, type=chemical, weight=3.2),  // 16
    (from=DB1, to=DA2, type=chemical, weight=0.4),  // 2
    (from=DB1, to=DD1, type=chemical, weight=6.2),  // 31
    (from=DB1, to=FLPR, type=chemical, weight=0.2),  // 1
    (from=DB1, to=RID, type=chemical, weight=0.2),  // 1
    (from=DB1, to=VD2, type=chemical, weight=4.8),  // 24
    (from=DB1, to=VD3, type=chemical, weight=0.4),  // 2
    (from=DB2, to=AS3, type=chemical, weight=0.6),  // 3
    (from=DB2, to=AS4, type=chemical, weight=0.4),  // 2
    (from=DB2, to=DA2, type=chemical, weight=0.6),  // 3
    (from=DB2, to=DA3, type=chemical, weight=2.4),  // 12
    (from=DB2, to=DA4, type=chemical, weight=0.2),  // 1
    (from=DB2, to=DD1, type=chemical, weight=0.6),  // 3
    (from=DB2, to=DD2, type=chemical, weight=3.2),  // 16
    (from=DB2, to=VD3, type=chemical, weight=6.6),  // 33
    (from=DB2, to=VD4, type=chemical, weight=3),  // 15
    (from=DB3, to=AS4, type=chemical, weight=0.4),  // 2
    (from=DB3, to=AS5, type=chemical, weight=0.2),  // 1
    (from=DB3, to=DA4, type=chemical, weight=0.8),  // 4
    (from=DB3, to=DA5, type=chemical, weight=0.2),  // 1
    (from=DB3, to=DD2, type=chemical, weight=0.6),  // 3
    (from=DB3, to=DD3, type=chemical, weight=2.8),  // 14
    (from=DB3, to=DD5, type=chemical, weight=2.8),  // 14
    (from=DB3, to=VD4, type=chemical, weight=1.8),  // 9
    (from=DB3, to=VD5, type=chemical, weight=4.8),  // 24
    (from=DB3, to=VD6, type=chemical, weight=0.8),  // 4
    (from=DB4, to=AS6, type=chemical, weight=0.4),  // 2
    (from=DB4, to=DA5, type=chemical, weight=0.6),  // 3
    (from=DB4, to=DD3, type=chemical, weight=1.8),  // 9
    (from=DB4, to=DD4, type=chemical, weight=0.4),  // 2
    (from=DB4, to=DD5, type=chemical, weight=1.8),  // 9
    (from=DB4, to=DD6, type=chemical, weight=0.4),  // 2
    (from=DB4, to=VD6, type=chemical, weight=2.8),  // 14
    (from=DB5, to=AS7, type=chemical, weight=0.6),  // 3
    (from=DB5, to=AS8, type=chemical, weight=0.4),  // 2
    (from=DB5, to=DA6, type=chemical, weight=0.6),  // 3
    (from=DB5, to=DA7, type=chemical, weight=2.4),  // 12
    (from=DB5, to=DA8, type=chemical, weight=0.2),  // 1
    (from=DB5, to=VD4, type=chemical, weight=0.6),  // 3
    (from=DB5, to=VD5, type=chemical, weight=0.6),  // 3
    (from=DB5, to=VD6, type=chemical, weight=2.6),  // 13
    (from=DB5, to=VD7, type=chemical, weight=2.6),  // 13
    (from=DB6, to=AS8, type=chemical, weight=0.4),  // 2
    (from=DB6, to=AS9, type=chemical, weight=0.2),  // 1
    (from=DB6, to=DA8, type=chemical, weight=0.8),  // 4
    (from=DB6, to=DA9, type=chemical, weight=0.2),  // 1
    (from=DB6, to=VD7, type=chemical, weight=2),  // 10
    (from=DB6, to=VD8, type=chemical, weight=2.4),  // 12
    (from=DB6, to=VD9, type=chemical, weight=2),  // 10
    (from=DB7, to=AS10, type=chemical, weight=0.4),  // 2
    (from=DB7, to=AS11, type=chemical, weight=0.4),  // 2
    (from=DB7, to=DA9, type=chemical, weight=0.6),  // 3
    (from=DB7, to=VD10, type=chemical, weight=1.4),  // 7
    (from=DB7, to=VD11, type=chemical, weight=1),  // 5
    (from=DB7, to=VD12, type=chemical, weight=1),  // 5
    (from=DB7, to=VD13, type=chemical, weight=1),  // 5
    (from=DB7, to=VD8, type=chemical, weight=1),  // 5
    (from=DB7, to=VD9, type=chemical, weight=1),  // 5
    (from=DD1, to=DA2, type=chemical, weight=0.6),  // 3
    (from=DD1, to=VB2, type=chemical, weight=0.2),  // 1
    (from=DD1, to=VD2, type=chemical, weight=0.2),  // 1
    (from=DD2, to=DA3, type=chemical, weight=0.4),  // 2
    (from=DD2, to=VD3, type=chemical, weight=0.2),  // 1
    (from=DD2, to=VD4, type=chemical, weight=0.2),  // 1
    (from=DD3, to=DA5, type=chemical, weight=0.2),  // 1
    (from=DVA, to=AIZL, type=chemical, weight=1),  // 5
    (from=DVA, to=AIZR, type=chemical, weight=0.6),  // 3
    (from=DVA, to=AQR, type=chemical, weight=1.2),  // 6
    (from=DVA, to=AUAL, type=chemical, weight=0.8),  // 4
    (from=DVA, to=AUAR, type=chemical, weight=1.6),  // 8
    (from=DVA, to=AVAL, type=chemical, weight=1.2),  // 6
    (from=DVA, to=AVAR, type=chemical, weight=0.4),  // 2
    (from=DVA, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=DVA, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=DVA, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=DVA, to=AVEL, type=chemical, weight=3.8),  // 19
    (from=DVA, to=AVER, type=chemical, weight=3.4),  // 17
    (from=DVA, to=DA2, type=chemical, weight=0.2),  // 1
    (from=DVA, to=DB2, type=chemical, weight=0.4),  // 2
    (from=DVA, to=DB3, type=chemical, weight=0.6),  // 3
    (from=DVA, to=DB4, type=chemical, weight=0.2),  // 1
    (from=DVA, to=DB7, type=chemical, weight=0.2),  // 1
    (from=DVA, to=PDER, type=chemical, weight=0.2),  // 1
    (from=DVA, to=PVCL, type=chemical, weight=0.8),  // 4
    (from=DVA, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=DVA, to=PVPR, type=chemical, weight=0.6),  // 3
    (from=DVA, to=PVR, type=chemical, weight=0.4),  // 2
    (from=DVA, to=RIAL, type=chemical, weight=0.6),  // 3
    (from=DVA, to=RIAR, type=chemical, weight=0.8),  // 4
    (from=DVA, to=RIMR, type=chemical, weight=1),  // 5
    (from=DVA, to=RIR, type=chemical, weight=0.8),  // 4
    (from=DVA, to=SAADR, type=chemical, weight=1),  // 5
    (from=DVA, to=SAAVL, type=chemical, weight=0.6),  // 3
    (from=DVA, to=SAAVR, type=chemical, weight=0.2),  // 1
    (from=DVA, to=SABD, type=chemical, weight=0.4),  // 2
    (from=DVA, to=SMBDL, type=chemical, weight=1.2),  // 6
    (from=DVA, to=SMBDR, type=chemical, weight=1.2),  // 6
    (from=DVA, to=SMBVL, type=chemical, weight=1),  // 5
    (from=DVA, to=SMBVR, type=chemical, weight=1.2),  // 6
    (from=DVA, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=DVA, to=URXL, type=chemical, weight=0.2),  // 1
    (from=DVA, to=URYDL, type=chemical, weight=0.6),  // 3
    (from=DVA, to=VA12, type=chemical, weight=0.2),  // 1
    (from=DVA, to=VA2, type=chemical, weight=0.4),  // 2
    (from=DVA, to=VA6, type=chemical, weight=0.2),  // 1
    (from=DVA, to=VA8, type=chemical, weight=0.2),  // 1
    (from=DVA, to=VB1, type=chemical, weight=0.2),  // 1
    (from=DVA, to=VB11, type=chemical, weight=0.4),  // 2
    (from=DVB, to=AVL, type=chemical, weight=4.2),  // 21
    (from=DVB, to=DA8, type=chemical, weight=2),  // 10
    (from=DVB, to=DD6, type=chemical, weight=2),  // 10
    (from=DVB, to=DVC, type=chemical, weight=1),  // 5
    (from=DVB, to=PDA, type=chemical, weight=0.4),  // 2
    (from=DVB, to=PHCL, type=chemical, weight=0.4),  // 2
    (from=DVB, to=PVPL, type=chemical, weight=2),  // 10
    (from=DVB, to=VD13, type=chemical, weight=0.2),  // 1
    (from=DVC, to=AIBL, type=chemical, weight=0.6),  // 3
    (from=DVC, to=AIBR, type=chemical, weight=0.6),  // 3
    (from=DVC, to=AVAL, type=chemical, weight=2.8),  // 14
    (from=DVC, to=AVAR, type=chemical, weight=3.2),  // 16
    (from=DVC, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=DVC, to=AVKL, type=chemical, weight=0.4),  // 2
    (from=DVC, to=PVDR, type=chemical, weight=0.2),  // 1
    (from=DVC, to=PVPL, type=chemical, weight=0.8),  // 4
    (from=DVC, to=PVT, type=chemical, weight=0.2),  // 1
    (from=DVC, to=RIBL, type=chemical, weight=0.4),  // 2
    (from=DVC, to=RIBR, type=chemical, weight=1.2),  // 6
    (from=DVC, to=RIGL, type=chemical, weight=3.2),  // 16
    (from=DVC, to=RIGR, type=chemical, weight=2.6),  // 13
    (from=DVC, to=RIVR, type=chemical, weight=0.4),  // 2
    (from=DVC, to=RMFL, type=chemical, weight=2.8),  // 14
    (from=DVC, to=RMFR, type=chemical, weight=1.8),  // 9
    (from=DVC, to=URAVL, type=chemical, weight=0.2),  // 1
    (from=DVC, to=VD9, type=chemical, weight=0.4),  // 2
    (from=FLPL, to=ADEL, type=chemical, weight=4.4),  // 22
    (from=FLPL, to=ADER, type=chemical, weight=0.6),  // 3
    (from=FLPL, to=AIBL, type=chemical, weight=0.6),  // 3
    (from=FLPL, to=AIBR, type=chemical, weight=0.6),  // 3
    (from=FLPL, to=AVAL, type=chemical, weight=6.6),  // 33
    (from=FLPL, to=AVAR, type=chemical, weight=9.6),  // 48
    (from=FLPL, to=AVBL, type=chemical, weight=4.4),  // 22
    (from=FLPL, to=AVBR, type=chemical, weight=4.4),  // 22
    (from=FLPL, to=AVDL, type=chemical, weight=6),  // 30
    (from=FLPL, to=AVDR, type=chemical, weight=6.8),  // 34
    (from=FLPL, to=DD1, type=chemical, weight=1.2),  // 6
    (from=FLPL, to=DVA, type=chemical, weight=0.2),  // 1
    (from=FLPL, to=FLPR, type=chemical, weight=0.4),  // 2
    (from=FLPL, to=PVCR, type=chemical, weight=1.2),  // 6
    (from=FLPL, to=RIS, type=chemical, weight=0.2),  // 1
    (from=FLPL, to=VA1, type=chemical, weight=1),  // 5
    (from=FLPR, to=ADAL, type=chemical, weight=0.2),  // 1
    (from=FLPR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=FLPR, to=ADER, type=chemical, weight=1.2),  // 6
    (from=FLPR, to=AVAL, type=chemical, weight=4.6),  // 23
    (from=FLPR, to=AVAR, type=chemical, weight=2),  // 10
    (from=FLPR, to=AVBL, type=chemical, weight=6),  // 30
    (from=FLPR, to=AVBR, type=chemical, weight=2.2),  // 11
    (from=FLPR, to=AVDL, type=chemical, weight=5),  // 25
    (from=FLPR, to=AVDR, type=chemical, weight=1.6),  // 8
    (from=FLPR, to=AVEL, type=chemical, weight=4.2),  // 21
    (from=FLPR, to=AVER, type=chemical, weight=1.4),  // 7
    (from=FLPR, to=AVJL, type=chemical, weight=0.4),  // 2
    (from=FLPR, to=AVJR, type=chemical, weight=0.4),  // 2
    (from=FLPR, to=DVA, type=chemical, weight=1.2),  // 6
    (from=FLPR, to=FLPL, type=chemical, weight=2.8),  // 14
    (from=FLPR, to=PVCL, type=chemical, weight=0.4),  // 2
    (from=FLPR, to=VB1, type=chemical, weight=0.2),  // 1
    (from=HSNL, to=ADLL, type=chemical, weight=0.2),  // 1
    (from=HSNL, to=ADLR, type=chemical, weight=0.2),  // 1
    (from=HSNL, to=AIAL, type=chemical, weight=1.6),  // 8
    (from=HSNL, to=AIMR, type=chemical, weight=0.4),  // 2
    (from=HSNL, to=AIZL, type=chemical, weight=1.2),  // 6
    (from=HSNL, to=AIZR, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=ASHL, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=HSNL, to=ASJR, type=chemical, weight=0.4),  // 2
    (from=HSNL, to=ASKL, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=ASKR, type=chemical, weight=0.4),  // 2
    (from=HSNL, to=AVFL, type=chemical, weight=2.2),  // 11
    (from=HSNL, to=AVFR, type=chemical, weight=0.8),  // 4
    (from=HSNL, to=AVJL, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=AWAR, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=AWBL, type=chemical, weight=1),  // 5
    (from=HSNL, to=AWBR, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=HSNL, type=chemical, weight=0.2, self=true),  // 1
    (from=HSNL, to=HSNR, type=chemical, weight=1),  // 5
    (from=HSNL, to=PVQL, type=chemical, weight=0.2),  // 1
    (from=HSNL, to=RIFL, type=chemical, weight=1.8),  // 9
    (from=HSNL, to=RIML, type=chemical, weight=0.8),  // 4
    (from=HSNL, to=RIR, type=chemical, weight=0.6),  // 3
    (from=HSNL, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=HSNL, to=VC5, type=chemical, weight=1.8),  // 9
    (from=HSNR, to=AIAL, type=chemical, weight=0.6),  // 3
    (from=HSNR, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=AIZL, type=chemical, weight=0.6),  // 3
    (from=HSNR, to=AIZR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=AS5, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=ASHL, type=chemical, weight=0.8),  // 4
    (from=HSNR, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=AVER, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=AVFL, type=chemical, weight=0.8),  // 4
    (from=HSNR, to=AVFR, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=AVHL, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=AVHR, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=AVJL, type=chemical, weight=0.6),  // 3
    (from=HSNR, to=AWBL, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=BDUR, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=DA5, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=DA6, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=HSNL, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=PVNR, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=PVQR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=PVT, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=RIFR, type=chemical, weight=1.2),  // 6
    (from=HSNR, to=RIML, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=RIMR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=SABD, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=SABVR, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=VA6, type=chemical, weight=0.4),  // 2
    (from=HSNR, to=VC2, type=chemical, weight=1.2),  // 6
    (from=HSNR, to=VC3, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=VC4, type=chemical, weight=0.2),  // 1
    (from=HSNR, to=VC5, type=chemical, weight=0.4),  // 2
    (from=I1L, to=I2L, type=chemical, weight=2),  // 10
    (from=I1L, to=I3, type=chemical, weight=0.6),  // 3
    (from=I1L, to=I5, type=chemical, weight=0.4),  // 2
    (from=I1L, to=I6, type=chemical, weight=0.2),  // 1
    (from=I1L, to=M2L, type=chemical, weight=0.6),  // 3
    (from=I1L, to=M3L, type=chemical, weight=1.6),  // 8
    (from=I1L, to=M3R, type=chemical, weight=0.4),  // 2
    (from=I1L, to=MCL, type=chemical, weight=0.4),  // 2
    (from=I1L, to=MCR, type=chemical, weight=0.4),  // 2
    (from=I1L, to=MI, type=chemical, weight=0.4),  // 2
    (from=I1L, to=NSML, type=chemical, weight=0.6),  // 3
    (from=I1R, to=I2R, type=chemical, weight=1.2),  // 6
    (from=I1R, to=I3, type=chemical, weight=0.2),  // 1
    (from=I1R, to=I5, type=chemical, weight=0.4),  // 2
    (from=I1R, to=M1, type=chemical, weight=0.2),  // 1
    (from=I1R, to=M2L, type=chemical, weight=0.2),  // 1
    (from=I1R, to=M2R, type=chemical, weight=0.6),  // 3
    (from=I1R, to=M3L, type=chemical, weight=0.2),  // 1
    (from=I1R, to=M3R, type=chemical, weight=1.2),  // 6
    (from=I1R, to=MCL, type=chemical, weight=0.6),  // 3
    (from=I1R, to=MCR, type=chemical, weight=0.8),  // 4
    (from=I1R, to=MI, type=chemical, weight=0.2),  // 1
    (from=I1R, to=NSML, type=chemical, weight=0.2),  // 1
    (from=I1R, to=NSMR, type=chemical, weight=0.4),  // 2
    (from=I2L, to=I1L, type=chemical, weight=0.4),  // 2
    (from=I2L, to=I2R, type=chemical, weight=0.6),  // 3
    (from=I2L, to=I4, type=chemical, weight=2.6),  // 13
    (from=I2L, to=I5, type=chemical, weight=0.4),  // 2
    (from=I2L, to=M1, type=chemical, weight=0.2),  // 1
    (from=I2L, to=NSML, type=chemical, weight=2.8),  // 14
    (from=I2L, to=NSMR, type=chemical, weight=4.8),  // 24
    (from=I2R, to=I1R, type=chemical, weight=0.2),  // 1
    (from=I2R, to=I2L, type=chemical, weight=0.6),  // 3
    (from=I2R, to=I4, type=chemical, weight=4),  // 20
    (from=I2R, to=I5, type=chemical, weight=0.4),  // 2
    (from=I2R, to=M1, type=chemical, weight=0.6),  // 3
    (from=I2R, to=M2R, type=chemical, weight=0.4),  // 2
    (from=I2R, to=M3R, type=chemical, weight=0.4),  // 2
    (from=I2R, to=M4, type=chemical, weight=0.6),  // 3
    (from=I2R, to=MCL, type=chemical, weight=0.2),  // 1
    (from=I2R, to=NSML, type=chemical, weight=6.8),  // 34
    (from=I2R, to=NSMR, type=chemical, weight=1.4),  // 7
    (from=I3, to=I1L, type=chemical, weight=0.2),  // 1
    (from=I3, to=I5, type=chemical, weight=0.4),  // 2
    (from=I3, to=I6, type=chemical, weight=0.2),  // 1
    (from=I3, to=M1, type=chemical, weight=0.4),  // 2
    (from=I3, to=M2L, type=chemical, weight=0.4),  // 2
    (from=I3, to=M3L, type=chemical, weight=0.4),  // 2
    (from=I3, to=M3R, type=chemical, weight=0.4),  // 2
    (from=I3, to=M4, type=chemical, weight=0.4),  // 2
    (from=I3, to=MCL, type=chemical, weight=0.2),  // 1
    (from=I3, to=MCR, type=chemical, weight=0.4),  // 2
    (from=I3, to=MI, type=chemical, weight=0.2),  // 1
    (from=I3, to=NSMR, type=chemical, weight=0.4),  // 2
    (from=I4, to=I2R, type=chemical, weight=1.4),  // 7
    (from=I4, to=I5, type=chemical, weight=0.4),  // 2
    (from=I4, to=M2L, type=chemical, weight=1),  // 5
    (from=I4, to=M3L, type=chemical, weight=1.2),  // 6
    (from=I4, to=M3R, type=chemical, weight=4.4),  // 22
    (from=I4, to=MI, type=chemical, weight=0.2),  // 1
    (from=I4, to=NSML, type=chemical, weight=1.6),  // 8
    (from=I4, to=NSMR, type=chemical, weight=3),  // 15
    (from=I5, to=I1L, type=chemical, weight=0.4),  // 2
    (from=I5, to=I2L, type=chemical, weight=0.6),  // 3
    (from=I5, to=I2R, type=chemical, weight=0.2),  // 1
    (from=I5, to=I3, type=chemical, weight=0.2),  // 1
    (from=I5, to=I4, type=chemical, weight=1.4),  // 7
    (from=I5, to=M1, type=chemical, weight=0.6),  // 3
    (from=I5, to=M2L, type=chemical, weight=0.8),  // 4
    (from=I5, to=M3L, type=chemical, weight=0.8),  // 4
    (from=I5, to=M3R, type=chemical, weight=0.4),  // 2
    (from=I5, to=M4, type=chemical, weight=3.8),  // 19
    (from=I5, to=MI, type=chemical, weight=0.8),  // 4
    (from=I5, to=NSML, type=chemical, weight=0.2),  // 1
    (from=I5, to=NSMR, type=chemical, weight=1),  // 5
    (from=I6, to=I1R, type=chemical, weight=0.2),  // 1
    (from=I6, to=I2L, type=chemical, weight=0.2),  // 1
    (from=I6, to=I2R, type=chemical, weight=0.8),  // 4
    (from=I6, to=I3, type=chemical, weight=2.4),  // 12
    (from=I6, to=M3L, type=chemical, weight=2),  // 10
    (from=I6, to=M4, type=chemical, weight=3),  // 15
    (from=I6, to=NSML, type=chemical, weight=4.8),  // 24
    (from=I6, to=NSMR, type=chemical, weight=4.6),  // 23
    (from=IL1DL, to=IL2DL, type=chemical, weight=0.2),  // 1
    (from=IL1DL, to=RIPL, type=chemical, weight=2.2),  // 11
    (from=IL1DL, to=RMDDR, type=chemical, weight=0.6),  // 3
    (from=IL1DL, to=RMDVL, type=chemical, weight=0.6),  // 3
    (from=IL1DL, to=RMEL, type=chemical, weight=0.2),  // 1
    (from=IL1DL, to=SIBDL, type=chemical, weight=0.6),  // 3
    (from=IL1DL, to=URADL, type=chemical, weight=2),  // 10
    (from=IL1DR, to=IL1DR, type=chemical, weight=0.2, self=true),  // 1
    (from=IL1DR, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=IL1DR, to=IL2DR, type=chemical, weight=1),  // 5
    (from=IL1DR, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=IL1DR, to=PVR, type=chemical, weight=1),  // 5
    (from=IL1DR, to=RIPR, type=chemical, weight=5.6),  // 28
    (from=IL1DR, to=RMDDL, type=chemical, weight=2.2),  // 11
    (from=IL1DR, to=RMDVR, type=chemical, weight=6.4),  // 32
    (from=IL1DR, to=URADR, type=chemical, weight=1.6),  // 8
    (from=IL1DR, to=URYDR, type=chemical, weight=0.4),  // 2
    (from=IL1L, to=AVER, type=chemical, weight=1),  // 5
    (from=IL1L, to=IL2L, type=chemical, weight=0.2),  // 1
    (from=IL1L, to=OLLL, type=chemical, weight=0.2),  // 1
    (from=IL1L, to=RMDDL, type=chemical, weight=4),  // 20
    (from=IL1L, to=RMDL, type=chemical, weight=0.6),  // 3
    (from=IL1L, to=RMDR, type=chemical, weight=1.8),  // 9
    (from=IL1L, to=RMDVL, type=chemical, weight=4.4),  // 22
    (from=IL1L, to=RMDVR, type=chemical, weight=1),  // 5
    (from=IL1L, to=RMER, type=chemical, weight=0.8),  // 4
    (from=IL1L, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=IL1L, to=URAVL, type=chemical, weight=0.8),  // 4
    (from=IL1L, to=URBL, type=chemical, weight=0.2),  // 1
    (from=IL1R, to=AVEL, type=chemical, weight=0.4),  // 2
    (from=IL1R, to=AVER, type=chemical, weight=1),  // 5
    (from=IL1R, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=IL1R, to=RMDDL, type=chemical, weight=1.6),  // 8
    (from=IL1R, to=RMDDR, type=chemical, weight=2.4),  // 12
    (from=IL1R, to=RMDL, type=chemical, weight=2.2),  // 11
    (from=IL1R, to=RMDR, type=chemical, weight=0.8),  // 4
    (from=IL1R, to=RMDVL, type=chemical, weight=1.6),  // 8
    (from=IL1R, to=RMDVR, type=chemical, weight=3.4),  // 17
    (from=IL1R, to=RMEL, type=chemical, weight=1),  // 5
    (from=IL1R, to=RMHL, type=chemical, weight=0.6),  // 3
    (from=IL1R, to=URXR, type=chemical, weight=0.2),  // 1
    (from=IL1VL, to=AVL, type=chemical, weight=0.2),  // 1
    (from=IL1VL, to=IL1L, type=chemical, weight=0.6),  // 3
    (from=IL1VL, to=IL1VL, type=chemical, weight=1, self=true),  // 5
    (from=IL1VL, to=OLQVL, type=chemical, weight=0.4),  // 2
    (from=IL1VL, to=RIPL, type=chemical, weight=2.6),  // 13
    (from=IL1VL, to=RMDDL, type=chemical, weight=6),  // 30
    (from=IL1VL, to=RMDVR, type=chemical, weight=0.6),  // 3
    (from=IL1VL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=IL1VL, to=URAVL, type=chemical, weight=0.8),  // 4
    (from=IL1VL, to=URYVL, type=chemical, weight=0.8),  // 4
    (from=IL1VR, to=IL1R, type=chemical, weight=0.8),  // 4
    (from=IL1VR, to=IL2VR, type=chemical, weight=0.4),  // 2
    (from=IL1VR, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=IL1VR, to=OLQVR, type=chemical, weight=1),  // 5
    (from=IL1VR, to=RIPR, type=chemical, weight=3.2),  // 16
    (from=IL1VR, to=RMDDR, type=chemical, weight=8),  // 40
    (from=IL1VR, to=RMDVL, type=chemical, weight=1),  // 5
    (from=IL1VR, to=URAVR, type=chemical, weight=0.8),  // 4
    (from=IL2DL, to=AUAL, type=chemical, weight=0.4),  // 2
    (from=IL2DL, to=AVBR, type=chemical, weight=0.4),  // 2
    (from=IL2DL, to=IL1DL, type=chemical, weight=3.4),  // 17
    (from=IL2DL, to=IL2DL, type=chemical, weight=0.4, self=true),  // 2
    (from=IL2DL, to=OLQDL, type=chemical, weight=0.4),  // 2
    (from=IL2DL, to=RIBL, type=chemical, weight=0.2),  // 1
    (from=IL2DL, to=RIH, type=chemical, weight=0.4),  // 2
    (from=IL2DL, to=RIPL, type=chemical, weight=5.6),  // 28
    (from=IL2DL, to=RMED, type=chemical, weight=0.4),  // 2
    (from=IL2DL, to=RMEL, type=chemical, weight=2.2),  // 11
    (from=IL2DL, to=RMER, type=chemical, weight=1.6),  // 8
    (from=IL2DL, to=RMEV, type=chemical, weight=0.2),  // 1
    (from=IL2DL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=IL2DL, to=URADL, type=chemical, weight=1.6),  // 8
    (from=IL2DR, to=CEPDR, type=chemical, weight=0.4),  // 2
    (from=IL2DR, to=IL1DR, type=chemical, weight=5.6),  // 28
    (from=IL2DR, to=OLQDR, type=chemical, weight=0.4),  // 2
    (from=IL2DR, to=RICL, type=chemical, weight=0.2),  // 1
    (from=IL2DR, to=RICR, type=chemical, weight=0.4),  // 2
    (from=IL2DR, to=RIPL, type=chemical, weight=0.2),  // 1
    (from=IL2DR, to=RIPR, type=chemical, weight=8.6),  // 43
    (from=IL2DR, to=RMED, type=chemical, weight=0.6),  // 3
    (from=IL2DR, to=RMEL, type=chemical, weight=2.4),  // 12
    (from=IL2DR, to=RMER, type=chemical, weight=2.2),  // 11
    (from=IL2DR, to=RMEV, type=chemical, weight=1),  // 5
    (from=IL2DR, to=URADR, type=chemical, weight=1),  // 5
    (from=IL2L, to=ADEL, type=chemical, weight=1.2),  // 6
    (from=IL2L, to=AVEL, type=chemical, weight=0.4),  // 2
    (from=IL2L, to=IL1L, type=chemical, weight=1.2),  // 6
    (from=IL2L, to=OLQDL, type=chemical, weight=4),  // 20
    (from=IL2L, to=OLQVL, type=chemical, weight=3.8),  // 19
    (from=IL2L, to=RICL, type=chemical, weight=0.2),  // 1
    (from=IL2L, to=RIH, type=chemical, weight=5),  // 25
    (from=IL2L, to=RMDL, type=chemical, weight=1),  // 5
    (from=IL2L, to=RMDR, type=chemical, weight=0.6),  // 3
    (from=IL2L, to=RMER, type=chemical, weight=2),  // 10
    (from=IL2L, to=RMEV, type=chemical, weight=1),  // 5
    (from=IL2L, to=URAVL, type=chemical, weight=0.4),  // 2
    (from=IL2L, to=URXL, type=chemical, weight=0.6),  // 3
    (from=IL2R, to=ADER, type=chemical, weight=1),  // 5
    (from=IL2R, to=AVER, type=chemical, weight=0.4),  // 2
    (from=IL2R, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=IL2R, to=OLLR, type=chemical, weight=1),  // 5
    (from=IL2R, to=OLQDR, type=chemical, weight=2),  // 10
    (from=IL2R, to=OLQVR, type=chemical, weight=5.2),  // 26
    (from=IL2R, to=RIH, type=chemical, weight=3.8),  // 19
    (from=IL2R, to=RMDL, type=chemical, weight=0.6),  // 3
    (from=IL2R, to=RMEL, type=chemical, weight=1),  // 5
    (from=IL2R, to=RMEV, type=chemical, weight=0.4),  // 2
    (from=IL2R, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=IL2R, to=URADR, type=chemical, weight=0.4),  // 2
    (from=IL2R, to=URAVR, type=chemical, weight=0.2),  // 1
    (from=IL2R, to=URBR, type=chemical, weight=0.6),  // 3
    (from=IL2R, to=URXR, type=chemical, weight=0.2),  // 1
    (from=IL2VL, to=BAGR, type=chemical, weight=0.2),  // 1
    (from=IL2VL, to=DVC, type=chemical, weight=0.2),  // 1
    (from=IL2VL, to=IL1VL, type=chemical, weight=5.4),  // 27
    (from=IL2VL, to=IL2L, type=chemical, weight=0.2),  // 1
    (from=IL2VL, to=OLQVL, type=chemical, weight=1.2),  // 6
    (from=IL2VL, to=RIAL, type=chemical, weight=0.8),  // 4
    (from=IL2VL, to=RIH, type=chemical, weight=1),  // 5
    (from=IL2VL, to=RIPL, type=chemical, weight=7.2),  // 36
    (from=IL2VL, to=RMEL, type=chemical, weight=1.4),  // 7
    (from=IL2VL, to=RMER, type=chemical, weight=1.2),  // 6
    (from=IL2VL, to=RMEV, type=chemical, weight=0.4),  // 2
    (from=IL2VL, to=URAVL, type=chemical, weight=1.4),  // 7
    (from=IL2VR, to=ADLR, type=chemical, weight=0.2),  // 1
    (from=IL2VR, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=IL2VR, to=IL1VR, type=chemical, weight=5.8),  // 29
    (from=IL2VR, to=OLQVR, type=chemical, weight=1.8),  // 9
    (from=IL2VR, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=IL2VR, to=RIH, type=chemical, weight=1),  // 5
    (from=IL2VR, to=RIPR, type=chemical, weight=8.6),  // 43
    (from=IL2VR, to=RMED, type=chemical, weight=0.4),  // 2
    (from=IL2VR, to=RMEL, type=chemical, weight=1.6),  // 8
    (from=IL2VR, to=RMER, type=chemical, weight=3.4),  // 17
    (from=IL2VR, to=RMEV, type=chemical, weight=3),  // 15
    (from=IL2VR, to=SIADR, type=chemical, weight=0.2),  // 1
    (from=IL2VR, to=URAVR, type=chemical, weight=3.2),  // 16
    (from=IL2VR, to=URXR, type=chemical, weight=0.2),  // 1
    (from=LUAL, to=AVAL, type=chemical, weight=5.4),  // 27
    (from=LUAL, to=AVAR, type=chemical, weight=4.6),  // 23
    (from=LUAL, to=AVDL, type=chemical, weight=5.4),  // 27
    (from=LUAL, to=AVDR, type=chemical, weight=1.2),  // 6
    (from=LUAL, to=AVJL, type=chemical, weight=0.8),  // 4
    (from=LUAL, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=LUAL, to=PHBL, type=chemical, weight=0.4),  // 2
    (from=LUAL, to=PVNL, type=chemical, weight=0.2),  // 1
    (from=LUAL, to=PVWL, type=chemical, weight=0.2),  // 1
    (from=LUAR, to=AVAL, type=chemical, weight=2.6),  // 13
    (from=LUAR, to=AVAR, type=chemical, weight=6.2),  // 31
    (from=LUAR, to=AVDL, type=chemical, weight=1),  // 5
    (from=LUAR, to=AVDR, type=chemical, weight=2.8),  // 14
    (from=LUAR, to=AVJR, type=chemical, weight=0.8),  // 4
    (from=LUAR, to=PDB, type=chemical, weight=0.4),  // 2
    (from=LUAR, to=PQR, type=chemical, weight=1.4),  // 7
    (from=LUAR, to=PVCR, type=chemical, weight=1.8),  // 9
    (from=LUAR, to=PVNL, type=chemical, weight=0.2),  // 1
    (from=LUAR, to=PVR, type=chemical, weight=0.4),  // 2
    (from=LUAR, to=PVWL, type=chemical, weight=0.6),  // 3
    (from=LUAR, to=PVWR, type=chemical, weight=0.4),  // 2
    (from=M1, to=I2L, type=chemical, weight=0.6),  // 3
    (from=M1, to=I2R, type=chemical, weight=0.4),  // 2
    (from=M1, to=I3, type=chemical, weight=1.6),  // 8
    (from=M1, to=I4, type=chemical, weight=0.2),  // 1
    (from=M1, to=I5, type=chemical, weight=0.4),  // 2
    (from=M1, to=MI, type=chemical, weight=1.2),  // 6
    (from=M1, to=NSML, type=chemical, weight=0.4),  // 2
    (from=M2L, to=I3, type=chemical, weight=0.4),  // 2
    (from=M2L, to=I4, type=chemical, weight=1.6),  // 8
    (from=M2L, to=I5, type=chemical, weight=0.4),  // 2
    (from=M2L, to=M3L, type=chemical, weight=0.6),  // 3
    (from=M2L, to=M3R, type=chemical, weight=0.2),  // 1
    (from=M2R, to=I4, type=chemical, weight=0.2),  // 1
    (from=M2R, to=I5, type=chemical, weight=0.6),  // 3
    (from=M2R, to=M3L, type=chemical, weight=0.4),  // 2
    (from=M2R, to=M3R, type=chemical, weight=0.2),  // 1
    (from=M2R, to=NSMR, type=chemical, weight=0.2),  // 1
    (from=M3L, to=NSML, type=chemical, weight=0.2),  // 1
    (from=M3R, to=M4, type=chemical, weight=0.4),  // 2
    (from=M4, to=I4, type=chemical, weight=1),  // 5
    (from=M4, to=I5, type=chemical, weight=0.2),  // 1
    (from=M4, to=M2L, type=chemical, weight=0.2),  // 1
    (from=M4, to=M3L, type=chemical, weight=0.2),  // 1
    (from=M4, to=M4, type=chemical, weight=3, self=true),  // 15
    (from=M4, to=MCL, type=chemical, weight=0.2),  // 1
    (from=MI, to=I1L, type=chemical, weight=0.2),  // 1
    (from=MI, to=I3, type=chemical, weight=0.4),  // 2
    (from=MI, to=I4, type=chemical, weight=0.2),  // 1
    (from=MI, to=M1, type=chemical, weight=1.4),  // 7
    (from=MI, to=M2L, type=chemical, weight=0.6),  // 3
    (from=MI, to=M2R, type=chemical, weight=0.4),  // 2
    (from=MI, to=M3L, type=chemical, weight=0.4),  // 2
    (from=MI, to=MCL, type=chemical, weight=0.6),  // 3
    (from=MI, to=NSML, type=chemical, weight=0.2),  // 1
    (from=MI, to=NSMR, type=chemical, weight=0.4),  // 2
    (from=NSML, to=I4, type=chemical, weight=0.2),  // 1
    (from=NSML, to=M3L, type=chemical, weight=4.2),  // 21
    (from=NSML, to=M3R, type=chemical, weight=0.2),  // 1
    (from=NSML, to=M4, type=chemical, weight=2.6),  // 13
    (from=NSML, to=NSMR, type=chemical, weight=1.4),  // 7
    (from=NSMR, to=I2L, type=chemical, weight=0.2),  // 1
    (from=NSMR, to=I2R, type=chemical, weight=0.2),  // 1
    (from=NSMR, to=I4, type=chemical, weight=0.6),  // 3
    (from=NSMR, to=I6, type=chemical, weight=0.8),  // 4
    (from=NSMR, to=M3R, type=chemical, weight=4.8),  // 24
    (from=OLLL, to=AVER, type=chemical, weight=10.6),  // 53
    (from=OLLL, to=CEPDL, type=chemical, weight=1),  // 5
    (from=OLLL, to=CEPVL, type=chemical, weight=2.8),  // 14
    (from=OLLL, to=IL1VL, type=chemical, weight=0.6),  // 3
    (from=OLLL, to=OLLL, type=chemical, weight=0.8, self=true),  // 4
    (from=OLLL, to=RIBL, type=chemical, weight=4.8),  // 24
    (from=OLLL, to=RMDDL, type=chemical, weight=4.4),  // 22
    (from=OLLL, to=RMDL, type=chemical, weight=1.2),  // 6
    (from=OLLL, to=RMDVL, type=chemical, weight=0.6),  // 3
    (from=OLLL, to=RMEL, type=chemical, weight=1),  // 5
    (from=OLLL, to=SMDDL, type=chemical, weight=1.6),  // 8
    (from=OLLL, to=SMDDR, type=chemical, weight=1.8),  // 9
    (from=OLLL, to=SMDVR, type=chemical, weight=2),  // 10
    (from=OLLL, to=URYDL, type=chemical, weight=0.4),  // 2
    (from=OLLL, to=URYVL, type=chemical, weight=0.2),  // 1
    (from=OLLR, to=ADER, type=chemical, weight=0.4),  // 2
    (from=OLLR, to=AVEL, type=chemical, weight=7.8),  // 39
    (from=OLLR, to=CEPDR, type=chemical, weight=0.8),  // 4
    (from=OLLR, to=CEPVR, type=chemical, weight=3.2),  // 16
    (from=OLLR, to=IL1DR, type=chemical, weight=0.2),  // 1
    (from=OLLR, to=IL1VR, type=chemical, weight=0.4),  // 2
    (from=OLLR, to=IL2R, type=chemical, weight=0.2),  // 1
    (from=OLLR, to=OLLR, type=chemical, weight=0.8, self=true),  // 4
    (from=OLLR, to=OLQDR, type=chemical, weight=0.2),  // 1
    (from=OLLR, to=RIBR, type=chemical, weight=4.2),  // 21
    (from=OLLR, to=RIS, type=chemical, weight=0.4),  // 2
    (from=OLLR, to=RMDDR, type=chemical, weight=5.2),  // 26
    (from=OLLR, to=RMDL, type=chemical, weight=1.8),  // 9
    (from=OLLR, to=RMDR, type=chemical, weight=0.4),  // 2
    (from=OLLR, to=RMDVR, type=chemical, weight=1.2),  // 6
    (from=OLLR, to=RMED, type=chemical, weight=0.2),  // 1
    (from=OLLR, to=RMER, type=chemical, weight=0.6),  // 3
    (from=OLLR, to=SMDDL, type=chemical, weight=0.6),  // 3
    (from=OLLR, to=SMDDR, type=chemical, weight=0.2),  // 1
    (from=OLLR, to=SMDVL, type=chemical, weight=2.2),  // 11
    (from=OLLR, to=SMDVR, type=chemical, weight=0.8),  // 4
    (from=OLLR, to=URYVL, type=chemical, weight=0.6),  // 3
    (from=OLQDL, to=CEPDL, type=chemical, weight=0.6),  // 3
    (from=OLQDL, to=RICR, type=chemical, weight=1.2),  // 6
    (from=OLQDL, to=RIH, type=chemical, weight=0.6),  // 3
    (from=OLQDL, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=OLQDL, to=RMDDR, type=chemical, weight=2),  // 10
    (from=OLQDL, to=RMED, type=chemical, weight=0.2),  // 1
    (from=OLQDL, to=RMEL, type=chemical, weight=0.4),  // 2
    (from=OLQDL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=OLQDL, to=SIBDL, type=chemical, weight=1.8),  // 9
    (from=OLQDL, to=URYDL, type=chemical, weight=0.6),  // 3
    (from=OLQDR, to=IL1DR, type=chemical, weight=0.2),  // 1
    (from=OLQDR, to=RICL, type=chemical, weight=0.4),  // 2
    (from=OLQDR, to=RICR, type=chemical, weight=0.4),  // 2
    (from=OLQDR, to=RIH, type=chemical, weight=0.4),  // 2
    (from=OLQDR, to=RMDDL, type=chemical, weight=2.2),  // 11
    (from=OLQDR, to=RMER, type=chemical, weight=0.2),  // 1
    (from=OLQDR, to=RMHR, type=chemical, weight=0.6),  // 3
    (from=OLQDR, to=SIBDR, type=chemical, weight=1.2),  // 6
    (from=OLQVL, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=OLQVL, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=OLQVL, to=IL2L, type=chemical, weight=0.2),  // 1
    (from=OLQVL, to=RICL, type=chemical, weight=0.8),  // 4
    (from=OLQVL, to=RMDVR, type=chemical, weight=2.8),  // 14
    (from=OLQVL, to=RMHL, type=chemical, weight=0.4),  // 2
    (from=OLQVL, to=SIBVL, type=chemical, weight=2.6),  // 13
    (from=OLQVR, to=IL1VR, type=chemical, weight=0.4),  // 2
    (from=OLQVR, to=RIAR, type=chemical, weight=2),  // 10
    (from=OLQVR, to=RICR, type=chemical, weight=0.6),  // 3
    (from=OLQVR, to=RIH, type=chemical, weight=3.6),  // 18
    (from=OLQVR, to=RIPR, type=chemical, weight=3.6),  // 18
    (from=OLQVR, to=RMDVL, type=chemical, weight=3.6),  // 18
    (from=OLQVR, to=RMER, type=chemical, weight=0.4),  // 2
    (from=OLQVR, to=RMHR, type=chemical, weight=0.2),  // 1
    (from=OLQVR, to=SIBVR, type=chemical, weight=3.6),  // 18
    (from=PDA, to=DA9, type=chemical, weight=0.2),  // 1
    (from=PDA, to=DD6, type=chemical, weight=0.6),  // 3
    (from=PDA, to=PVNR, type=chemical, weight=0.2),  // 1
    (from=PDA, to=VD11, type=chemical, weight=2),  // 10
    (from=PDA, to=VD12, type=chemical, weight=2.4),  // 12
    (from=PDA, to=VD13, type=chemical, weight=2),  // 10
    (from=PDB, to=DD6, type=chemical, weight=0.4),  // 2
    (from=PDB, to=VD12, type=chemical, weight=2),  // 10
    (from=PDB, to=VD13, type=chemical, weight=2),  // 10
    (from=PDEL, to=DVA, type=chemical, weight=0.2),  // 1
    (from=PDER, to=DVA, type=chemical, weight=1.4),  // 7
    (from=PDER, to=PDEL, type=chemical, weight=1),  // 5
    (from=PDER, to=PVR, type=chemical, weight=0.4),  // 2
    (from=PHAL, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=PHAL, to=AVFL, type=chemical, weight=0.8),  // 4
    (from=PHAL, to=AVG, type=chemical, weight=2.2),  // 11
    (from=PHAL, to=AVHL, type=chemical, weight=0.8),  // 4
    (from=PHAL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=PHAL, to=DA8, type=chemical, weight=0.6),  // 3
    (from=PHAL, to=DVA, type=chemical, weight=0.4),  // 2
    (from=PHAL, to=PHAR, type=chemical, weight=2.6),  // 13
    (from=PHAL, to=PHBL, type=chemical, weight=1.4),  // 7
    (from=PHAL, to=PHBR, type=chemical, weight=2),  // 10
    (from=PHAL, to=PVQL, type=chemical, weight=0.6),  // 3
    (from=PHAR, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=PHAR, to=AVG, type=chemical, weight=1.8),  // 9
    (from=PHAR, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=PHAR, to=DA8, type=chemical, weight=0.4),  // 2
    (from=PHAR, to=DVA, type=chemical, weight=1.2),  // 6
    (from=PHAR, to=PHAL, type=chemical, weight=2.2),  // 11
    (from=PHAR, to=PHBL, type=chemical, weight=0.6),  // 3
    (from=PHAR, to=PHBR, type=chemical, weight=1.6),  // 8
    (from=PHAR, to=PVPL, type=chemical, weight=0.6),  // 3
    (from=PHAR, to=PVQL, type=chemical, weight=0.8),  // 4
    (from=PHAR, to=PVQR, type=chemical, weight=0.2),  // 1
    (from=PHAR, to=PVT, type=chemical, weight=0.4),  // 2
    (from=PHBL, to=AS11, type=chemical, weight=0.2),  // 1
    (from=PHBL, to=AVAL, type=glutamate_inhibitory, weight=9.6),  // 48
    (from=PHBL, to=AVAR, type=glutamate_inhibitory, weight=6.6),  // 33
    (from=PHBL, to=AVDL, type=chemical, weight=1.2),  // 6
    (from=PHBL, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=PHBL, to=AVG, type=chemical, weight=0.2),  // 1
    (from=PHBL, to=DA8, type=chemical, weight=0.2),  // 1
    (from=PHBL, to=PHBR, type=chemical, weight=0.8),  // 4
    (from=PHBL, to=PVCL, type=chemical, weight=12),  // 71
    (from=PHBL, to=PVNL, type=chemical, weight=0.2),  // 1
    (from=PHBL, to=VA12, type=chemical, weight=1),  // 5
    (from=PHBR, to=AVAL, type=glutamate_inhibitory, weight=7),  // 35
    (from=PHBR, to=AVAR, type=glutamate_inhibitory, weight=7.6),  // 38
    (from=PHBR, to=AVDL, type=chemical, weight=1.4),  // 7
    (from=PHBR, to=AVDR, type=chemical, weight=1),  // 5
    (from=PHBR, to=PHBL, type=chemical, weight=0.6),  // 3
    (from=PHBR, to=PHCR, type=chemical, weight=0.6),  // 3
    (from=PHBR, to=PVCL, type=chemical, weight=7.8),  // 39
    (from=PHBR, to=PVCR, type=chemical, weight=4.2),  // 21
    (from=PHBR, to=VA12, type=chemical, weight=0.2),  // 1
    (from=PHCL, to=AVAL, type=chemical, weight=1),  // 5
    (from=PHCL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=PHCL, to=DA9, type=chemical, weight=0.2),  // 1
    (from=PHCL, to=DVA, type=chemical, weight=2.4),  // 12
    (from=PHCL, to=LUAL, type=chemical, weight=0.4),  // 2
    (from=PHCL, to=PHCR, type=chemical, weight=0.4),  // 2
    (from=PHCL, to=PVCL, type=chemical, weight=1.4),  // 7
    (from=PHCL, to=PVQR, type=chemical, weight=0.4),  // 2
    (from=PHCL, to=VA12, type=chemical, weight=1.2),  // 6
    (from=PHCR, to=AVHR, type=chemical, weight=0.4),  // 2
    (from=PHCR, to=DA9, type=chemical, weight=4.6),  // 23
    (from=PHCR, to=DVA, type=chemical, weight=4.4),  // 22
    (from=PHCR, to=LUAR, type=chemical, weight=1.2),  // 6
    (from=PHCR, to=PHAR, type=chemical, weight=0.4),  // 2
    (from=PHCR, to=PHCL, type=chemical, weight=0.8),  // 4
    (from=PHCR, to=PVCR, type=chemical, weight=5),  // 25
    (from=PHCR, to=PVQR, type=chemical, weight=0.8),  // 4
    (from=PHCR, to=VA12, type=chemical, weight=1.6),  // 8
    (from=PLML, to=AVAL, type=assumed_inhibitory, weight=6.4),  // 4; tuned x8
    (from=PLML, to=AVAR, type=assumed_inhibitory, weight=8),  // 5; tuned x8
    (from=PLML, to=AVDR, type=assumed_inhibitory, weight=8),  // 5; tuned x8
    (from=PLML, to=DVA, type=chemical, weight=1.8),  // 9
    (from=PLML, to=PDEL, type=chemical, weight=3.2),  // 16
    (from=PLML, to=PDER, type=chemical, weight=3.8),  // 19
    (from=PLML, to=VA9, type=assumed_inhibitory, weight=1.2),  // 6
    (from=PLMR, to=AVAL, type=assumed_inhibitory, weight=4.8),  // 3; tuned x8
    (from=PLMR, to=AVAR, type=assumed_inhibitory, weight=8),  // 5; tuned x8
    (from=PLMR, to=AVDL, type=assumed_inhibitory, weight=12),  // 8; tuned x8
    (from=PLMR, to=AVDR, type=assumed_inhibitory, weight=8),  // 5; tuned x8
    (from=PLMR, to=DVA, type=chemical, weight=3.8),  // 19
    (from=PLMR, to=PDEL, type=chemical, weight=3.6),  // 18
    (from=PLMR, to=PDER, type=chemical, weight=2),  // 10
    (from=PLNL, to=RMDVL, type=chemical, weight=0.2),  // 1
    (from=PLNL, to=SAADR, type=chemical, weight=1.6),  // 8
    (from=PLNL, to=SAAVL, type=chemical, weight=0.2),  // 1
    (from=PLNL, to=SIAVL, type=chemical, weight=2),  // 10
    (from=PLNL, to=SMBVL, type=chemical, weight=2),  // 10
    (from=PLNL, to=SMBVR, type=chemical, weight=2.6),  // 13
    (from=PLNL, to=SMDVR, type=chemical, weight=0.4),  // 2
    (from=PLNR, to=SAADL, type=chemical, weight=1),  // 5
    (from=PLNR, to=SIAVR, type=chemical, weight=2),  // 10
    (from=PLNR, to=SMBVL, type=chemical, weight=1.4),  // 7
    (from=PLNR, to=SMBVR, type=chemical, weight=2),  // 10
    (from=PLNR, to=SMDVL, type=chemical, weight=0.4),  // 2
    (from=PQR, to=AVAL, type=chemical, weight=4.6),  // 23
    (from=PQR, to=AVAR, type=chemical, weight=5.2),  // 26
    (from=PQR, to=AVDL, type=chemical, weight=3),  // 15
    (from=PQR, to=AVDR, type=chemical, weight=4),  // 20
    (from=PQR, to=AVG, type=chemical, weight=0.2),  // 1
    (from=PQR, to=AVHL, type=chemical, weight=0.2),  // 1
    (from=PQR, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=PQR, to=DA8, type=chemical, weight=0.2),  // 1
    (from=PQR, to=DB7, type=chemical, weight=0.4),  // 2
    (from=PQR, to=LUAR, type=chemical, weight=0.6),  // 3
    (from=PQR, to=PHBL, type=chemical, weight=0.4),  // 2
    (from=PQR, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=PQR, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=PQR, to=PVNL, type=chemical, weight=0.4),  // 2
    (from=PQR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=ADLR, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=AS1, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=AS2, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=ASHR, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=AVAL, type=assumed_inhibitory, weight=2),  // 5; tuned x2
    (from=PVCL, to=AVAR, type=assumed_inhibitory, weight=2.8),  // 7; tuned x2
    (from=PVCL, to=AVBL, type=chemical, weight=1.4),  // 7
    (from=PVCL, to=AVBR, type=chemical, weight=5.4),  // 27
    (from=PVCL, to=AVDL, type=assumed_inhibitory, weight=2.8),  // 7; tuned x2
    (from=PVCL, to=AVDR, type=assumed_inhibitory, weight=4.4),  // 11; tuned x2
    (from=PVCL, to=AVEL, type=assumed_inhibitory, weight=0.8),  // 2; tuned x2
    (from=PVCL, to=AVER, type=assumed_inhibitory, weight=2.8),  // 7; tuned x2
    (from=PVCL, to=AVG, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=AVJL, type=chemical, weight=0.6),  // 3
    (from=PVCL, to=AVJR, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=DA5, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=DA8, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=DB2, type=chemical, weight=0.8),  // 4
    (from=PVCL, to=DB3, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=DB4, type=chemical, weight=1.2),  // 6
    (from=PVCL, to=DB7, type=chemical, weight=1),  // 5
    (from=PVCL, to=DVA, type=chemical, weight=0.8),  // 4
    (from=PVCL, to=PDER, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=PVCL, type=chemical, weight=0.2, self=true),  // 1
    (from=PVCL, to=PVCR, type=chemical, weight=2),  // 10
    (from=PVCL, to=RID, type=chemical, weight=2.4),  // 12
    (from=PVCL, to=RIS, type=chemical, weight=0.4),  // 2
    (from=PVCL, to=SIBVL, type=chemical, weight=1.4),  // 7
    (from=PVCL, to=SMBVR, type=chemical, weight=0.6),  // 3
    (from=PVCL, to=VA11, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=VB11, type=chemical, weight=0.2),  // 1
    (from=PVCL, to=VB4, type=chemical, weight=0.6),  // 3
    (from=PVCL, to=VB6, type=chemical, weight=0.4),  // 2
    (from=PVCR, to=AQR, type=chemical, weight=0.4),  // 2
    (from=PVCR, to=AVAL, type=assumed_inhibitory, weight=4),  // 10; tuned x2
    (from=PVCR, to=AVAR, type=assumed_inhibitory, weight=2),  // 5; tuned x2
    (from=PVCR, to=AVBL, type=chemical, weight=4.2),  // 21
    (from=PVCR, to=AVBR, type=chemical, weight=2.8),  // 14
    (from=PVCR, to=AVDL, type=assumed_inhibitory, weight=6.4),  // 16; tuned x2
    (from=PVCR, to=AVDR, type=assumed_inhibitory, weight=2.4),  // 6; tuned x2
    (from=PVCR, to=AVEL, type=assumed_inhibitory, weight=2.4),  // 6; tuned x2
    (from=PVCR, to=AVER, type=assumed_inhibitory, weight=2.4),  // 6; tuned x2
    (from=PVCR, to=AVHL, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=AVL, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=DA2, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=DA4, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=DA5, type=chemical, weight=0.4),  // 2
    (from=PVCR, to=DA7, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=DB2, type=chemical, weight=0.8),  // 4
    (from=PVCR, to=DB3, type=chemical, weight=1.2),  // 6
    (from=PVCR, to=DB4, type=chemical, weight=1.2),  // 6
    (from=PVCR, to=DVA, type=chemical, weight=0.6),  // 3
    (from=PVCR, to=FLPL, type=chemical, weight=0.4),  // 2
    (from=PVCR, to=LUAR, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=PDER, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=PVCL, type=chemical, weight=0.8),  // 4
    (from=PVCR, to=PVDL, type=chemical, weight=0.4),  // 2
    (from=PVCR, to=PVDR, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=PVR, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=PVWR, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=RID, type=chemical, weight=3.8),  // 19
    (from=PVCR, to=SIBVR, type=chemical, weight=2),  // 10
    (from=PVCR, to=VB11, type=chemical, weight=0.6),  // 3
    (from=PVCR, to=VB3, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=VB4, type=chemical, weight=0.2),  // 1
    (from=PVCR, to=VB6, type=chemical, weight=0.8),  // 4
    (from=PVDL, to=AVAL, type=chemical, weight=2.6),  // 13
    (from=PVDL, to=AVAR, type=chemical, weight=5.8),  // 29
    (from=PVDL, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=PVDL, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=PVDL, to=AVFL, type=chemical, weight=0.2),  // 1
    (from=PVDL, to=AVG, type=chemical, weight=1.6),  // 8
    (from=PVDL, to=DD5, type=chemical, weight=0.6),  // 3
    (from=PVDL, to=PVCL, type=chemical, weight=2.6),  // 13
    (from=PVDL, to=PVCR, type=chemical, weight=7.2),  // 36
    (from=PVDL, to=PVDR, type=chemical, weight=2),  // 10
    (from=PVDL, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=PVDL, to=VD10, type=chemical, weight=0.6),  // 3
    (from=PVDR, to=AVAL, type=chemical, weight=1.8),  // 9
    (from=PVDR, to=AVAR, type=chemical, weight=6),  // 30
    (from=PVDR, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=PVDR, to=DVA, type=chemical, weight=1),  // 5
    (from=PVDR, to=PVCL, type=chemical, weight=5.8),  // 29
    (from=PVDR, to=PVCR, type=chemical, weight=5.8),  // 29
    (from=PVDR, to=PVDL, type=chemical, weight=0.4),  // 2
    (from=PVDR, to=VA12, type=chemical, weight=0.6),  // 3
    (from=PVDR, to=VA9, type=chemical, weight=0.4),  // 2
    (from=PVDR, to=VB5, type=chemical, weight=0.2),  // 1
    (from=PVDR, to=VB6, type=chemical, weight=0.8),  // 4
    (from=PVM, to=AVKL, type=chemical, weight=3),  // 15
    (from=PVM, to=AVM, type=chemical, weight=0.4),  // 2
    (from=PVM, to=DVA, type=chemical, weight=0.6),  // 3
    (from=PVM, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=PVM, to=PVCR, type=chemical, weight=0.4),  // 2
    (from=PVM, to=PVR, type=chemical, weight=0.6),  // 3
    (from=PVNL, to=AVAL, type=chemical, weight=1.2),  // 6
    (from=PVNL, to=AVBR, type=chemical, weight=0.4),  // 2
    (from=PVNL, to=AVDL, type=chemical, weight=1.4),  // 7
    (from=PVNL, to=AVDR, type=chemical, weight=1.2),  // 6
    (from=PVNL, to=AVG, type=chemical, weight=0.4),  // 2
    (from=PVNL, to=AVJL, type=chemical, weight=1.2),  // 6
    (from=PVNL, to=AVJR, type=chemical, weight=1.6),  // 8
    (from=PVNL, to=AVL, type=chemical, weight=0.2),  // 1
    (from=PVNL, to=BDUL, type=chemical, weight=1),  // 5
    (from=PVNL, to=BDUR, type=chemical, weight=0.4),  // 2
    (from=PVNL, to=DD1, type=chemical, weight=1),  // 5
    (from=PVNL, to=LUAL, type=chemical, weight=0.6),  // 3
    (from=PVNL, to=PQR, type=chemical, weight=1),  // 5
    (from=PVNL, to=PVCL, type=chemical, weight=1),  // 5
    (from=PVNL, to=PVDL, type=chemical, weight=0.2),  // 1
    (from=PVNL, to=PVNR, type=chemical, weight=1.8),  // 9
    (from=PVNL, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=PVNL, to=PVT, type=chemical, weight=1.2),  // 6
    (from=PVNL, to=PVWL, type=chemical, weight=0.8),  // 4
    (from=PVNL, to=PVWR, type=chemical, weight=0.2),  // 1
    (from=PVNL, to=VA12, type=chemical, weight=0.2),  // 1
    (from=PVNL, to=VD12, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=ALML, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=AVAL, type=chemical, weight=1),  // 5
    (from=PVNR, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=AVEL, type=chemical, weight=1),  // 5
    (from=PVNR, to=AVJL, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=AVL, type=chemical, weight=0.6),  // 3
    (from=PVNR, to=BDUL, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=CEPDL, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=DB3, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=DD2, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=PQR, type=chemical, weight=0.8),  // 4
    (from=PVNR, to=PVCR, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=PVDR, type=chemical, weight=1),  // 5
    (from=PVNR, to=PVNR, type=chemical, weight=0.2, self=true),  // 1
    (from=PVNR, to=PVR, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=PVT, type=chemical, weight=0.6),  // 3
    (from=PVNR, to=PVWL, type=chemical, weight=1.8),  // 9
    (from=PVNR, to=PVWR, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=URBL, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=URXL, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=VA11, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=VA6, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=VC2, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=VD13, type=chemical, weight=0.4),  // 2
    (from=PVNR, to=VD3, type=chemical, weight=0.6),  // 3
    (from=PVNR, to=VD4, type=chemical, weight=1.2),  // 6
    (from=PVNR, to=VD6, type=chemical, weight=0.2),  // 1
    (from=PVNR, to=VD7, type=chemical, weight=0.2),  // 1
    (from=PVPL, to=ADAL, type=chemical, weight=0.2),  // 1
    (from=PVPL, to=AQR, type=chemical, weight=1.6),  // 8
    (from=PVPL, to=AVAL, type=acetylcholine_inhibitory, weight=0.8),  // 4
    (from=PVPL, to=AVAR, type=acetylcholine_inhibitory, weight=0.6),  // 3
    (from=PVPL, to=AVBL, type=chemical, weight=2.6),  // 13
    (from=PVPL, to=AVBR, type=chemical, weight=2.4),  // 12
    (from=PVPL, to=AVDR, type=chemical, weight=0.6),  // 3
    (from=PVPL, to=AVHR, type=chemical, weight=0.6),  // 3
    (from=PVPL, to=PVCL, type=chemical, weight=0.6),  // 3
    (from=PVPL, to=PVCR, type=chemical, weight=1.8),  // 9
    (from=PVPL, to=PVDL, type=chemical, weight=0.2),  // 1
    (from=PVPL, to=RIGL, type=chemical, weight=0.6),  // 3
    (from=PVPL, to=RIR, type=chemical, weight=0.2),  // 1
    (from=PVPR, to=ADFR, type=chemical, weight=0.4),  // 2
    (from=PVPR, to=AQR, type=chemical, weight=1),  // 5
    (from=PVPR, to=ASHR, type=chemical, weight=0.4),  // 2
    (from=PVPR, to=AVAL, type=acetylcholine_inhibitory, weight=0.2),  // 1
    (from=PVPR, to=AVAR, type=acetylcholine_inhibitory, weight=1),  // 5
    (from=PVPR, to=AVBL, type=chemical, weight=1.6),  // 8
    (from=PVPR, to=AVBR, type=chemical, weight=2.2),  // 11
    (from=PVPR, to=AVG, type=chemical, weight=0.2),  // 1
    (from=PVPR, to=AVHL, type=chemical, weight=0.6),  // 3
    (from=PVPR, to=AVJL, type=chemical, weight=0.4),  // 2
    (from=PVPR, to=AVL, type=chemical, weight=0.8),  // 4
    (from=PVPR, to=DD2, type=chemical, weight=0.2),  // 1
    (from=PVPR, to=DVC, type=chemical, weight=0.6),  // 3
    (from=PVPR, to=HSNR, type=chemical, weight=0.4),  // 2
    (from=PVPR, to=PVCL, type=chemical, weight=1.2),  // 6
    (from=PVPR, to=PVCR, type=chemical, weight=2.6),  // 13
    (from=PVPR, to=PVQR, type=chemical, weight=0.2),  // 1
    (from=PVPR, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=PVPR, to=RIGR, type=chemical, weight=0.4),  // 2
    (from=PVPR, to=URXR, type=chemical, weight=0.2),  // 1
    (from=PVQL, to=AIAL, type=chemical, weight=2),  // 10
    (from=PVQL, to=ASJL, type=chemical, weight=0.6),  // 3
    (from=PVQL, to=ASKL, type=chemical, weight=2.4),  // 12
    (from=PVQL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=PVQL, to=AWAL, type=chemical, weight=0.2),  // 1
    (from=PVQL, to=DA8, type=chemical, weight=0.2),  // 1
    (from=PVQL, to=DD6, type=chemical, weight=0.2),  // 1
    (from=PVQL, to=HSNL, type=chemical, weight=0.6),  // 3
    (from=PVQL, to=HSNR, type=chemical, weight=1.2),  // 6
    (from=PVQL, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=PVQL, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=AIAL, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=AIAR, type=chemical, weight=2.4),  // 12
    (from=PVQR, to=AIMR, type=chemical, weight=0.4),  // 2
    (from=PVQR, to=ASER, type=chemical, weight=0.4),  // 2
    (from=PVQR, to=ASJL, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=ASKR, type=chemical, weight=1.2),  // 6
    (from=PVQR, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=AVFR, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=AVL, type=chemical, weight=0.4),  // 2
    (from=PVQR, to=AWAR, type=chemical, weight=0.8),  // 4
    (from=PVQR, to=DD1, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=DD6, type=chemical, weight=0.4),  // 2
    (from=PVQR, to=RIFR, type=chemical, weight=0.8),  // 4
    (from=PVQR, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=VC2, type=chemical, weight=0.2),  // 1
    (from=PVQR, to=VD1, type=chemical, weight=0.2),  // 1
    (from=PVR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=PVR, to=ALMR, type=chemical, weight=0.4),  // 2
    (from=PVR, to=AVBL, type=chemical, weight=3.4),  // 17
    (from=PVR, to=AVBR, type=chemical, weight=3.4),  // 17
    (from=PVR, to=AVJL, type=chemical, weight=2.2),  // 11
    (from=PVR, to=AVJR, type=chemical, weight=1),  // 5
    (from=PVR, to=AVKL, type=chemical, weight=0.2),  // 1
    (from=PVR, to=CEPVR, type=chemical, weight=0.4),  // 2
    (from=PVR, to=DA5, type=chemical, weight=0.2),  // 1
    (from=PVR, to=DA9, type=chemical, weight=0.4),  // 2
    (from=PVR, to=DB2, type=chemical, weight=0.4),  // 2
    (from=PVR, to=DB3, type=chemical, weight=0.6),  // 3
    (from=PVR, to=DB4, type=chemical, weight=0.2),  // 1
    (from=PVR, to=DB7, type=chemical, weight=0.4),  // 2
    (from=PVR, to=DVA, type=chemical, weight=0.4),  // 2
    (from=PVR, to=IL1DR, type=chemical, weight=1),  // 5
    (from=PVR, to=IL1VL, type=chemical, weight=1.8),  // 9
    (from=PVR, to=IL1VR, type=chemical, weight=1.8),  // 9
    (from=PVR, to=PVCL, type=chemical, weight=0.8),  // 4
    (from=PVR, to=PVM, type=chemical, weight=0.2),  // 1
    (from=PVR, to=PVR, type=chemical, weight=0.2, self=true),  // 1
    (from=PVR, to=RIPL, type=chemical, weight=3.2),  // 16
    (from=PVR, to=RIPR, type=chemical, weight=3.8),  // 19
    (from=PVR, to=SABD, type=chemical, weight=0.4),  // 2
    (from=PVR, to=SDQR, type=chemical, weight=1),  // 5
    (from=PVR, to=URADL, type=chemical, weight=0.6),  // 3
    (from=PVR, to=VB3, type=chemical, weight=0.4),  // 2
    (from=PVT, to=AIBL, type=chemical, weight=1),  // 5
    (from=PVT, to=AIBR, type=chemical, weight=2),  // 10
    (from=PVT, to=AVKL, type=chemical, weight=1.4),  // 7
    (from=PVT, to=AVKR, type=chemical, weight=1.6),  // 8
    (from=PVT, to=AVL, type=chemical, weight=0.6),  // 3
    (from=PVT, to=DVC, type=chemical, weight=0.6),  // 3
    (from=PVT, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=PVT, to=RIGR, type=chemical, weight=1.2),  // 6
    (from=PVT, to=RIH, type=chemical, weight=0.4),  // 2
    (from=PVT, to=RIS, type=chemical, weight=0.2),  // 1
    (from=PVT, to=RMEV, type=chemical, weight=0.8),  // 4
    (from=PVT, to=RMFL, type=chemical, weight=0.6),  // 3
    (from=PVT, to=RMFR, type=chemical, weight=1.4),  // 7
    (from=PVWL, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=PVWL, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=PVWL, to=PVT, type=chemical, weight=0.2),  // 1
    (from=PVWL, to=PVWR, type=chemical, weight=0.2),  // 1
    (from=PVWL, to=VD12, type=chemical, weight=0.2),  // 1
    (from=PVWR, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=PVWR, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=PVWR, to=LUAR, type=chemical, weight=0.2),  // 1
    (from=PVWR, to=VA12, type=chemical, weight=0.2),  // 1
    (from=RIAL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=RIAL, to=AQR, type=chemical, weight=0.8),  // 4
    (from=RIAL, to=AVAL, type=chemical, weight=0.4),  // 2
    (from=RIAL, to=BAGR, type=chemical, weight=0.4),  // 2
    (from=RIAL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=RIAL, to=RIAR, type=chemical, weight=4.6),  // 23
    (from=RIAL, to=RIBL, type=chemical, weight=0.4),  // 2
    (from=RIAL, to=RIML, type=chemical, weight=0.4),  // 2
    (from=RIAL, to=RIMR, type=chemical, weight=0.4),  // 2
    (from=RIAL, to=RIR, type=chemical, weight=0.6),  // 3
    (from=RIAL, to=RIVL, type=chemical, weight=1.6),  // 8
    (from=RIAL, to=RIVR, type=chemical, weight=2.4),  // 12
    (from=RIAL, to=RMDDL, type=chemical, weight=4.8),  // 48; tuned x0.5
    (from=RIAL, to=RMDDR, type=chemical, weight=3.5),  // 35; tuned x0.5
    (from=RIAL, to=RMDL, type=chemical, weight=2.6),  // 26; tuned x0.5
    (from=RIAL, to=RMDR, type=chemical, weight=1.7),  // 17; tuned x0.5
    (from=RIAL, to=RMDVL, type=chemical, weight=4.8),  // 48; tuned x0.5
    (from=RIAL, to=RMDVR, type=chemical, weight=4.8),  // 48; tuned x0.5
    (from=RIAL, to=SAADL, type=chemical, weight=0.2),  // 1
    (from=RIAL, to=SIADL, type=chemical, weight=0.6),  // 3
    (from=RIAL, to=SIAVR, type=chemical, weight=0.4),  // 2
    (from=RIAL, to=SMBDR, type=chemical, weight=1.4),  // 7
    (from=RIAL, to=SMDDL, type=chemical, weight=2.2),  // 22; tuned x0.5
    (from=RIAL, to=SMDDR, type=chemical, weight=3.3),  // 33; tuned x0.5
    (from=RIAL, to=SMDVL, type=chemical, weight=1.4),  // 14; tuned x0.5
    (from=RIAL, to=SMDVR, type=chemical, weight=3.2),  // 32; tuned x0.5
    (from=RIAL, to=URXL, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=ADFR, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=AUAR, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=AVAR, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=CEPVL, type=chemical, weight=0.2),  // 1
    (from=RIAR, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=RIAR, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=RIAL, type=chemical, weight=7.6),  // 38
    (from=RIAR, to=RIAR, type=chemical, weight=0.6, self=true),  // 3
    (from=RIAR, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=RIAR, to=RIVL, type=chemical, weight=0.6),  // 3
    (from=RIAR, to=RIVR, type=chemical, weight=0.6),  // 3
    (from=RIAR, to=RMDDL, type=chemical, weight=4.8),  // 48; tuned x0.5
    (from=RIAR, to=RMDDR, type=chemical, weight=5.3),  // 53; tuned x0.5
    (from=RIAR, to=RMDL, type=chemical, weight=0.9),  // 9; tuned x0.5
    (from=RIAR, to=RMDR, type=chemical, weight=3.5),  // 35; tuned x0.5
    (from=RIAR, to=RMDVL, type=chemical, weight=5.7),  // 57; tuned x0.5
    (from=RIAR, to=RMDVR, type=chemical, weight=4.7),  // 47; tuned x0.5
    (from=RIAR, to=SAADR, type=chemical, weight=0.2),  // 1
    (from=RIAR, to=SIADR, type=chemical, weight=0.8),  // 4
    (from=RIAR, to=SIAVL, type=chemical, weight=1.4),  // 7
    (from=RIAR, to=SMBDR, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=SMBVR, type=chemical, weight=0.4),  // 2
    (from=RIAR, to=SMDDL, type=chemical, weight=3.2),  // 32; tuned x0.5
    (from=RIAR, to=SMDDR, type=chemical, weight=2.6),  // 26; tuned x0.5
    (from=RIAR, to=SMDVL, type=chemical, weight=4.3),  // 43; tuned x0.5
    (from=RIAR, to=SMDVR, type=chemical, weight=2.6),  // 26; tuned x0.5
    (from=RIBL, to=AIBR, type=chemical, weight=1.6),  // 8
    (from=RIBL, to=AUAL, type=chemical, weight=1.8),  // 9
    (from=RIBL, to=AVAL, type=chemical, weight=1),  // 5
    (from=RIBL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=RIBL, to=AVDR, type=chemical, weight=0.8),  // 4
    (from=RIBL, to=AVEL, type=chemical, weight=1.8),  // 9
    (from=RIBL, to=AVER, type=chemical, weight=2.8),  // 14
    (from=RIBL, to=BAGR, type=chemical, weight=0.6),  // 3
    (from=RIBL, to=CEPVL, type=chemical, weight=1),  // 5
    (from=RIBL, to=DVC, type=chemical, weight=0.2),  // 1
    (from=RIBL, to=RIAL, type=chemical, weight=1.2),  // 6
    (from=RIBL, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=RIBL, to=RIML, type=chemical, weight=0.2),  // 1
    (from=RIBL, to=RIS, type=chemical, weight=1),  // 5
    (from=RIBL, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=RIBL, to=SMDVR, type=chemical, weight=1.2),  // 6
    (from=RIBL, to=URYDL, type=chemical, weight=0.6),  // 3
    (from=RIBR, to=AIBL, type=chemical, weight=0.6),  // 3
    (from=RIBR, to=AINL, type=chemical, weight=0.2),  // 1
    (from=RIBR, to=AIZR, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=AUAR, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=AVAR, type=chemical, weight=1.2),  // 6
    (from=RIBR, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=AVEL, type=chemical, weight=1.2),  // 6
    (from=RIBR, to=AVER, type=chemical, weight=0.8),  // 4
    (from=RIBR, to=BAGL, type=chemical, weight=1.6),  // 8
    (from=RIBR, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=RIBR, to=RIAR, type=chemical, weight=1.6),  // 8
    (from=RIBR, to=RIGR, type=chemical, weight=1),  // 5
    (from=RIBR, to=RIH, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=RIS, type=chemical, weight=0.2),  // 1
    (from=RIBR, to=RMDVR, type=chemical, weight=0.2),  // 1
    (from=RIBR, to=RMED, type=chemical, weight=0.2),  // 1
    (from=RIBR, to=SMDDL, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=SMDVL, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=SMDVR, type=chemical, weight=0.4),  // 2
    (from=RIBR, to=URYVR, type=chemical, weight=0.4),  // 2
    (from=RICL, to=ADAL, type=chemical, weight=0.2),  // 1
    (from=RICL, to=ADAR, type=chemical, weight=1.4),  // 7
    (from=RICL, to=ADLR, type=chemical, weight=0.4),  // 2
    (from=RICL, to=AVAL, type=chemical, weight=3),  // 15
    (from=RICL, to=AVAR, type=chemical, weight=3.6),  // 18
    (from=RICL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=RICL, to=CEPVL, type=chemical, weight=0.4),  // 2
    (from=RICL, to=OLQVL, type=chemical, weight=0.2),  // 1
    (from=RICL, to=RICR, type=chemical, weight=0.4),  // 2
    (from=RICL, to=RIML, type=chemical, weight=0.2),  // 1
    (from=RICL, to=RIMR, type=chemical, weight=1.6),  // 8
    (from=RICL, to=RIVR, type=chemical, weight=0.8),  // 4
    (from=RICL, to=RMFR, type=chemical, weight=0.4),  // 2
    (from=RICL, to=SAAVL, type=chemical, weight=0.4),  // 2
    (from=RICL, to=SMBDL, type=chemical, weight=1),  // 5
    (from=RICL, to=SMBDR, type=chemical, weight=0.2),  // 1
    (from=RICL, to=SMDDL, type=chemical, weight=2.2),  // 11
    (from=RICL, to=SMDDR, type=chemical, weight=1.6),  // 8
    (from=RICL, to=SMDVR, type=chemical, weight=0.2),  // 1
    (from=RICL, to=URBR, type=chemical, weight=0.4),  // 2
    (from=RICR, to=ADAR, type=chemical, weight=0.4),  // 2
    (from=RICR, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=RICR, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=RICR, to=AIZL, type=chemical, weight=1.2),  // 6
    (from=RICR, to=AVAL, type=chemical, weight=3),  // 15
    (from=RICR, to=AVAR, type=chemical, weight=2.6),  // 13
    (from=RICR, to=AVKR, type=chemical, weight=0.2),  // 1
    (from=RICR, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=RICR, to=CEPDR, type=chemical, weight=0.2),  // 1
    (from=RICR, to=RICL, type=chemical, weight=0.6),  // 3
    (from=RICR, to=RIML, type=chemical, weight=2),  // 10
    (from=RICR, to=RIMR, type=chemical, weight=0.2),  // 1
    (from=RICR, to=RIVL, type=chemical, weight=0.2),  // 1
    (from=RICR, to=RMFL, type=chemical, weight=0.2),  // 1
    (from=RICR, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=RICR, to=SMBDR, type=chemical, weight=0.6),  // 3
    (from=RICR, to=SMDDL, type=chemical, weight=1.8),  // 9
    (from=RICR, to=SMDDR, type=chemical, weight=1.8),  // 9
    (from=RICR, to=SMDVL, type=chemical, weight=1.2),  // 6
    (from=RICR, to=SMDVR, type=chemical, weight=0.6),  // 3
    (from=RICR, to=URBR, type=chemical, weight=0.4),  // 2
    (from=RICR, to=VB1, type=chemical, weight=1.4),  // 7
    (from=RID, to=DA2, type=chemical, weight=0.2),  // 1
    (from=RID, to=DA6, type=chemical, weight=0.4),  // 2
    (from=RID, to=DB1, type=chemical, weight=0.2),  // 1
    (from=RID, to=DD1, type=chemical, weight=0.6),  // 3
    (from=RID, to=DD2, type=chemical, weight=0.4),  // 2
    (from=RID, to=FLPL, type=chemical, weight=0.2),  // 1
    (from=RID, to=RMED, type=chemical, weight=1),  // 5
    (from=RID, to=VD5, type=chemical, weight=0.2),  // 1
    (from=RIFL, to=ALML, type=chemical, weight=1),  // 5
    (from=RIFL, to=AVBL, type=chemical, weight=5.2),  // 26
    (from=RIFL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=RIFL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=RIFL, to=AVJR, type=chemical, weight=1.6),  // 8
    (from=RIFL, to=PVPL, type=chemical, weight=1.6),  // 8
    (from=RIFL, to=RIML, type=chemical, weight=1.4),  // 7
    (from=RIFR, to=ADLR, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=ASHR, type=chemical, weight=1.2),  // 6
    (from=RIFR, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=AVBR, type=chemical, weight=7),  // 35
    (from=RIFR, to=AVFL, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=AVJL, type=chemical, weight=0.4),  // 2
    (from=RIFR, to=AVJR, type=chemical, weight=0.4),  // 2
    (from=RIFR, to=AWBR, type=chemical, weight=0.4),  // 2
    (from=RIFR, to=CEPVR, type=chemical, weight=0.4),  // 2
    (from=RIFR, to=HSNL, type=chemical, weight=0.4),  // 2
    (from=RIFR, to=HSNR, type=chemical, weight=0.6),  // 3
    (from=RIFR, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=PVPR, type=chemical, weight=1.2),  // 6
    (from=RIFR, to=RIAR, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=RIFL, type=chemical, weight=0.2),  // 1
    (from=RIFR, to=RIMR, type=chemical, weight=2),  // 10
    (from=RIFR, to=RIPR, type=chemical, weight=0.4),  // 2
    (from=RIFR, to=URXR, type=chemical, weight=0.6),  // 3
    (from=RIGL, to=ADFL, type=chemical, weight=0.2),  // 1
    (from=RIGL, to=ADLL, type=chemical, weight=0.4),  // 2
    (from=RIGL, to=AIBR, type=chemical, weight=0.8),  // 4
    (from=RIGL, to=AIZL, type=chemical, weight=2),  // 10
    (from=RIGL, to=AIZR, type=chemical, weight=0.4),  // 2
    (from=RIGL, to=ALNL, type=chemical, weight=1.2),  // 6
    (from=RIGL, to=AVEL, type=chemical, weight=1.4),  // 7
    (from=RIGL, to=AVER, type=chemical, weight=0.2),  // 1
    (from=RIGL, to=AVKR, type=chemical, weight=3.4),  // 17
    (from=RIGL, to=BAGR, type=chemical, weight=0.6),  // 3
    (from=RIGL, to=DVA, type=chemical, weight=0.2),  // 1
    (from=RIGL, to=OLQVL, type=chemical, weight=0.4),  // 2
    (from=RIGL, to=PVPL, type=chemical, weight=0.4),  // 2
    (from=RIGL, to=RIBL, type=chemical, weight=0.6),  // 3
    (from=RIGL, to=RIH, type=chemical, weight=0.4),  // 2
    (from=RIGL, to=RIR, type=chemical, weight=1.6),  // 8
    (from=RIGL, to=RMGL, type=chemical, weight=1.2),  // 6
    (from=RIGL, to=RMHR, type=chemical, weight=4.6),  // 23
    (from=RIGL, to=URXL, type=chemical, weight=1.2),  // 6
    (from=RIGR, to=AFDR, type=chemical, weight=0.2),  // 1
    (from=RIGR, to=AIBL, type=chemical, weight=0.4),  // 2
    (from=RIGR, to=AIZR, type=chemical, weight=1),  // 5
    (from=RIGR, to=ALNR, type=chemical, weight=0.6),  // 3
    (from=RIGR, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=RIGR, to=AVER, type=chemical, weight=0.8),  // 4
    (from=RIGR, to=AVKL, type=chemical, weight=4.2),  // 21
    (from=RIGR, to=AVKR, type=chemical, weight=1),  // 5
    (from=RIGR, to=BAGL, type=chemical, weight=0.4),  // 2
    (from=RIGR, to=DVA, type=chemical, weight=0.8),  // 4
    (from=RIGR, to=DVC, type=chemical, weight=0.4),  // 2
    (from=RIGR, to=OLQVR, type=chemical, weight=0.4),  // 2
    (from=RIGR, to=PVT, type=chemical, weight=1),  // 5
    (from=RIGR, to=RIAR, type=chemical, weight=0.6),  // 3
    (from=RIGR, to=RIBR, type=chemical, weight=0.4),  // 2
    (from=RIGR, to=RIR, type=chemical, weight=1),  // 5
    (from=RIGR, to=RMHL, type=chemical, weight=3.4),  // 17
    (from=RIGR, to=URXR, type=chemical, weight=0.6),  // 3
    (from=RIGR, to=URYVR, type=chemical, weight=0.4),  // 2
    (from=RIH, to=ADFR, type=chemical, weight=0.6),  // 3
    (from=RIH, to=AIYL, type=chemical, weight=0.6),  // 3
    (from=RIH, to=AIYR, type=chemical, weight=0.8),  // 4
    (from=RIH, to=AIZL, type=chemical, weight=2.4),  // 12
    (from=RIH, to=AIZR, type=chemical, weight=3.8),  // 19
    (from=RIH, to=AUAR, type=chemical, weight=0.4),  // 2
    (from=RIH, to=BAGL, type=chemical, weight=0.4),  // 2
    (from=RIH, to=BAGR, type=chemical, weight=1),  // 5
    (from=RIH, to=CEPDL, type=chemical, weight=1.2),  // 6
    (from=RIH, to=CEPVL, type=chemical, weight=0.6),  // 3
    (from=RIH, to=CEPVR, type=chemical, weight=1.2),  // 6
    (from=RIH, to=IL2L, type=chemical, weight=0.4),  // 2
    (from=RIH, to=IL2R, type=chemical, weight=0.6),  // 3
    (from=RIH, to=IL2VL, type=chemical, weight=0.8),  // 4
    (from=RIH, to=IL2VR, type=chemical, weight=1),  // 5
    (from=RIH, to=OLQDL, type=chemical, weight=2.2),  // 11
    (from=RIH, to=OLQDR, type=chemical, weight=1.4),  // 7
    (from=RIH, to=OLQVL, type=chemical, weight=2.6),  // 13
    (from=RIH, to=OLQVR, type=chemical, weight=1.4),  // 7
    (from=RIH, to=RIAL, type=chemical, weight=6.8),  // 34
    (from=RIH, to=RIAR, type=chemical, weight=7.2),  // 36
    (from=RIH, to=RIBL, type=chemical, weight=3.6),  // 18
    (from=RIH, to=RIBR, type=chemical, weight=3),  // 15
    (from=RIH, to=RIPL, type=chemical, weight=3.6),  // 18
    (from=RIH, to=RIPR, type=chemical, weight=1.4),  // 7
    (from=RIH, to=RMER, type=chemical, weight=1.2),  // 6
    (from=RIH, to=RMEV, type=chemical, weight=2),  // 10
    (from=RIH, to=URAVR, type=chemical, weight=0.2),  // 1
    (from=RIH, to=URYVR, type=chemical, weight=0.8),  // 4
    (from=RIML, to=AVBL, type=tyramine_inhibitory, weight=1.8),  // 9
    (from=RIML, to=AVBR, type=tyramine_inhibitory, weight=2.2),  // 11
    (from=RIML, to=AVKR, type=chemical, weight=0.2),  // 1
    (from=RIML, to=RIAL, type=chemical, weight=0.6),  // 3
    (from=RIML, to=RIBL, type=chemical, weight=1.8),  // 9
    (from=RIML, to=RICR, type=chemical, weight=0.2),  // 1
    (from=RIML, to=RIML, type=chemical, weight=2.2, self=true),  // 11
    (from=RIML, to=RIMR, type=chemical, weight=0.4),  // 2
    (from=RIML, to=RMDL, type=chemical, weight=1.8),  // 9
    (from=RIML, to=RMDR, type=chemical, weight=4.2),  // 21
    (from=RIML, to=RMFL, type=chemical, weight=0.4),  // 2
    (from=RIML, to=RMFR, type=chemical, weight=0.4),  // 2
    (from=RIML, to=SAADL, type=chemical, weight=0.2),  // 1
    (from=RIML, to=SAADR, type=chemical, weight=0.8),  // 4
    (from=RIML, to=SAAVL, type=chemical, weight=2),  // 10
    (from=RIML, to=SAAVR, type=chemical, weight=2),  // 10
    (from=RIML, to=SMDDL, type=chemical, weight=2.2),  // 11
    (from=RIML, to=SMDDR, type=chemical, weight=2.8),  // 14
    (from=RIML, to=SMDVL, type=chemical, weight=2.2),  // 11
    (from=RIML, to=VB1, type=chemical, weight=1.6),  // 8
    (from=RIMR, to=ADAR, type=chemical, weight=1.8),  // 9
    (from=RIMR, to=AVBL, type=tyramine_inhibitory, weight=1.8),  // 9
    (from=RIMR, to=AVBR, type=tyramine_inhibitory, weight=2.4),  // 12
    (from=RIMR, to=AVJL, type=chemical, weight=0.8),  // 4
    (from=RIMR, to=AVKL, type=chemical, weight=0.2),  // 1
    (from=RIMR, to=RIBR, type=chemical, weight=0.8),  // 4
    (from=RIMR, to=RIML, type=chemical, weight=0.8),  // 4
    (from=RIMR, to=RIS, type=chemical, weight=0.4),  // 2
    (from=RIMR, to=RMDL, type=chemical, weight=3),  // 15
    (from=RIMR, to=RMDR, type=chemical, weight=2.4),  // 12
    (from=RIMR, to=RMFL, type=chemical, weight=0.2),  // 1
    (from=RIMR, to=RMFR, type=chemical, weight=1.4),  // 7
    (from=RIMR, to=SAAVL, type=chemical, weight=2.2),  // 11
    (from=RIMR, to=SAAVR, type=chemical, weight=1.6),  // 8
    (from=RIMR, to=SMDDL, type=chemical, weight=1.8),  // 9
    (from=RIMR, to=SMDDR, type=chemical, weight=2.8),  // 14
    (from=RIMR, to=SMDVL, type=chemical, weight=0.4),  // 2
    (from=RIMR, to=SMDVR, type=chemical, weight=0.6),  // 3
    (from=RIMR, to=VB1, type=chemical, weight=0.4),  // 2
    (from=RIPL, to=OLQDR, type=chemical, weight=0.4),  // 2
    (from=RIPL, to=OLQVL, type=chemical, weight=0.2),  // 1
    (from=RIPL, to=RIH, type=chemical, weight=0.4),  // 2
    (from=RIPL, to=RIPL, type=chemical, weight=0.4, self=true),  // 2
    (from=RIPR, to=AVBR, type=chemical, weight=0.4),  // 2
    (from=RIPR, to=OLQDR, type=chemical, weight=0.6),  // 3
    (from=RIPR, to=OLQVR, type=chemical, weight=0.4),  // 2
    (from=RIPR, to=RIH, type=chemical, weight=0.2),  // 1
    (from=RIPR, to=URAVR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=ADFL, type=chemical, weight=0.2),  // 1
    (from=RIR, to=ADFR, type=chemical, weight=0.8),  // 4
    (from=RIR, to=AFDR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=AIMR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=AIZL, type=chemical, weight=2.4),  // 12
    (from=RIR, to=AIZR, type=chemical, weight=3),  // 15
    (from=RIR, to=AQR, type=chemical, weight=0.4),  // 2
    (from=RIR, to=ASHL, type=chemical, weight=0.2),  // 1
    (from=RIR, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=AUAL, type=chemical, weight=1.4),  // 7
    (from=RIR, to=AVEL, type=chemical, weight=0.8),  // 4
    (from=RIR, to=AWBR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=BAGR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=DVA, type=chemical, weight=1.8),  // 9
    (from=RIR, to=HSNL, type=chemical, weight=0.2),  // 1
    (from=RIR, to=PVPL, type=chemical, weight=0.4),  // 2
    (from=RIR, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=RIAL, type=chemical, weight=2.2),  // 11
    (from=RIR, to=RIAR, type=chemical, weight=0.8),  // 4
    (from=RIR, to=RIGL, type=chemical, weight=0.4),  // 2
    (from=RIR, to=RIGR, type=chemical, weight=0.8),  // 4
    (from=RIR, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=RIR, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=RIR, to=URXL, type=chemical, weight=1.8),  // 9
    (from=RIR, to=URXR, type=chemical, weight=1.2),  // 6
    (from=RIS, to=AVEL, type=chemical, weight=3.4),  // 17
    (from=RIS, to=AVER, type=chemical, weight=3.6),  // 18
    (from=RIS, to=AVKL, type=chemical, weight=1.2),  // 6
    (from=RIS, to=AVKR, type=chemical, weight=2.6),  // 13
    (from=RIS, to=AVL, type=chemical, weight=1.8),  // 9
    (from=RIS, to=CEPDL, type=chemical, weight=0.8),  // 4
    (from=RIS, to=CEPVL, type=chemical, weight=1.4),  // 7
    (from=RIS, to=CEPVR, type=chemical, weight=0.8),  // 4
    (from=RIS, to=OLLR, type=chemical, weight=1),  // 5
    (from=RIS, to=RIBL, type=chemical, weight=1.6),  // 8
    (from=RIS, to=RIBR, type=chemical, weight=3.6),  // 18
    (from=RIS, to=RIML, type=chemical, weight=2),  // 10
    (from=RIS, to=RIMR, type=chemical, weight=3),  // 15
    (from=RIS, to=RIS, type=chemical, weight=0.6, self=true),  // 3
    (from=RIS, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=RIS, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=RIS, to=RMDL, type=chemical, weight=2),  // 10
    (from=RIS, to=RMDR, type=chemical, weight=3.2),  // 16
    (from=RIS, to=RMEV, type=chemical, weight=0.6),  // 3
    (from=RIS, to=SMDDL, type=chemical, weight=0.2),  // 1
    (from=RIS, to=SMDDR, type=chemical, weight=1.2),  // 6
    (from=RIS, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=RIS, to=SMDVR, type=chemical, weight=0.2),  // 1
    (from=RIS, to=URYDR, type=chemical, weight=0.2),  // 1
    (from=RIS, to=URYVL, type=chemical, weight=0.2),  // 1
    (from=RIS, to=URYVR, type=chemical, weight=1),  // 5
    (from=RIVL, to=ASGL, type=chemical, weight=0.2),  // 1
    (from=RIVL, to=ASJL, type=chemical, weight=0.2),  // 1
    (from=RIVL, to=RIAL, type=chemical, weight=1),  // 5
    (from=RIVL, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=RIVL, to=RMDL, type=chemical, weight=0.8),  // 4
    (from=RIVL, to=RMDVL, type=chemical, weight=1),  // 5
    (from=RIVL, to=SAADR, type=chemical, weight=2.2),  // 11
    (from=RIVL, to=SIAVR, type=chemical, weight=1),  // 5
    (from=RIVL, to=SMDDR, type=chemical, weight=1.6),  // 8
    (from=RIVL, to=SMDVL, type=chemical, weight=0.4),  // 2
    (from=RIVR, to=RIAL, type=chemical, weight=1.2),  // 6
    (from=RIVR, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=RIVR, to=RIVL, type=chemical, weight=1.6),  // 8
    (from=RIVR, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=RIVR, to=RMDR, type=chemical, weight=0.8),  // 4
    (from=RIVR, to=RMDVR, type=chemical, weight=0.2),  // 1
    (from=RIVR, to=RMHR, type=chemical, weight=0.4),  // 2
    (from=RIVR, to=SAADL, type=chemical, weight=2.4),  // 12
    (from=RIVR, to=SIAVL, type=chemical, weight=1),  // 5
    (from=RIVR, to=SIBVL, type=chemical, weight=0.2),  // 1
    (from=RIVR, to=SMBDL, type=chemical, weight=0.2),  // 1
    (from=RIVR, to=SMDDL, type=chemical, weight=1.2),  // 6
    (from=RIVR, to=SMDVR, type=chemical, weight=0.6),  // 3
    (from=RMDDL, to=AVER, type=chemical, weight=0.2),  // 1
    (from=RMDDL, to=CEPVL, type=chemical, weight=0.4),  // 2
    (from=RMDDL, to=IL1DR, type=chemical, weight=0.4),  // 2
    (from=RMDDL, to=IL1R, type=chemical, weight=1.8),  // 9
    (from=RMDDL, to=RIAL, type=chemical, weight=0.2),  // 1
    (from=RMDDL, to=RMDVL, type=chemical, weight=0.2),  // 1
    (from=RMDDL, to=RMDVR, type=chemical, weight=4.4),  // 22
    (from=RMDDL, to=RMEV, type=chemical, weight=0.4),  // 2
    (from=RMDDL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=RMDDR, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=RMDDR, to=RMDVL, type=chemical, weight=5.2),  // 26
    (from=RMDDR, to=RMDVR, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=ADEL, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=ADER, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=AVKR, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=CEPVL, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=IL1L, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=IL1R, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=OLLL, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=OLLR, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=RIAL, type=chemical, weight=4),  // 20
    (from=RMDL, to=RIAR, type=chemical, weight=4.4),  // 22
    (from=RMDL, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=RIML, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=RIS, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=RIVL, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=RMDDR, type=chemical, weight=1.4),  // 7
    (from=RMDL, to=RMDR, type=chemical, weight=1.6),  // 8
    (from=RMDL, to=RMDVL, type=chemical, weight=0.4),  // 2
    (from=RMDL, to=RMDVR, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=RMER, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=RMFR, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=RMHL, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=RMHR, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=SIBDR, type=chemical, weight=0.6),  // 3
    (from=RMDL, to=SMBVR, type=chemical, weight=0.4),  // 2
    (from=RMDL, to=SMDDR, type=chemical, weight=0.2),  // 1
    (from=RMDL, to=URXR, type=chemical, weight=0.2),  // 1
    (from=RMDR, to=AVKR, type=chemical, weight=0.2),  // 1
    (from=RMDR, to=IL1L, type=chemical, weight=0.4),  // 2
    (from=RMDR, to=OLLR, type=chemical, weight=0.4),  // 2
    (from=RMDR, to=RIAL, type=chemical, weight=2.8),  // 14
    (from=RMDR, to=RIAR, type=chemical, weight=4.2),  // 21
    (from=RMDR, to=RIMR, type=chemical, weight=0.2),  // 1
    (from=RMDR, to=RIS, type=chemical, weight=0.2),  // 1
    (from=RMDR, to=RMDDL, type=chemical, weight=1.2),  // 6
    (from=RMDR, to=RMDL, type=chemical, weight=2.2),  // 11
    (from=RMDR, to=RMDVL, type=chemical, weight=1.8),  // 9
    (from=RMDR, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=RMDR, to=SIAVL, type=chemical, weight=0.2),  // 1
    (from=RMDR, to=SMDDR, type=chemical, weight=0.2),  // 1
    (from=RMDVL, to=AVER, type=chemical, weight=0.4),  // 2
    (from=RMDVL, to=CEPDL, type=chemical, weight=0.4),  // 2
    (from=RMDVL, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=RMDVL, to=IL2VR, type=chemical, weight=0.2),  // 1
    (from=RMDVL, to=OLQVR, type=chemical, weight=0.6),  // 3
    (from=RMDVL, to=RMDDR, type=chemical, weight=8.2),  // 41
    (from=RMDVL, to=RMDR, type=chemical, weight=0.4),  // 2
    (from=RMDVL, to=RMDVR, type=chemical, weight=0.2),  // 1
    (from=RMDVL, to=SIAVR, type=chemical, weight=0.4),  // 2
    (from=RMDVL, to=SIBVR, type=chemical, weight=0.2),  // 1
    (from=RMDVL, to=URYVR, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=IL1DR, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=IL1L, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=OLQVL, type=chemical, weight=0.4),  // 2
    (from=RMDVR, to=RIAR, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=RMDDL, type=chemical, weight=8.6),  // 43
    (from=RMDVR, to=RMDVR, type=chemical, weight=0.4, self=true),  // 2
    (from=RMDVR, to=SIAVL, type=chemical, weight=0.4),  // 2
    (from=RMDVR, to=SIBDR, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=SIBVL, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=SMBDR, type=chemical, weight=0.2),  // 1
    (from=RMDVR, to=URAVL, type=chemical, weight=1.6),  // 8
    (from=RMDVR, to=URYVL, type=chemical, weight=0.4),  // 2
    (from=RMED, to=RIBL, type=chemical, weight=0.2),  // 1
    (from=RMED, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=RMED, to=RMED, type=chemical, weight=0.2, self=true),  // 1
    (from=RMED, to=SMDDL, type=chemical, weight=0.2),  // 1
    (from=RMED, to=SMDDR, type=chemical, weight=0.8),  // 4
    (from=RMEL, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=RMEL, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=RMEL, to=RIPR, type=chemical, weight=0.2),  // 1
    (from=RMEL, to=RMEV, type=chemical, weight=0.2),  // 1
    (from=RMER, to=IL1L, type=chemical, weight=0.8),  // 4
    (from=RMER, to=RMER, type=chemical, weight=1, self=true),  // 5
    (from=RMER, to=RMHR, type=chemical, weight=0.6),  // 3
    (from=RMEV, to=RIBR, type=chemical, weight=0.4),  // 2
    (from=RMEV, to=RIH, type=chemical, weight=0.4),  // 2
    (from=RMEV, to=RIS, type=chemical, weight=0.2),  // 1
    (from=RMEV, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=RMEV, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=RMEV, to=RMED, type=chemical, weight=0.2),  // 1
    (from=RMEV, to=SMDDR, type=chemical, weight=0.2),  // 1
    (from=RMEV, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=RMFL, to=AVKL, type=chemical, weight=1.8),  // 9
    (from=RMFL, to=AVKR, type=chemical, weight=2.8),  // 14
    (from=RMFL, to=BAGL, type=chemical, weight=0.2),  // 1
    (from=RMFL, to=DVC, type=chemical, weight=0.2),  // 1
    (from=RMFL, to=PVT, type=chemical, weight=0.6),  // 3
    (from=RMFL, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=RMFL, to=RIMR, type=chemical, weight=0.4),  // 2
    (from=RMFL, to=RIS, type=chemical, weight=0.2),  // 1
    (from=RMFL, to=RMDR, type=chemical, weight=2.6),  // 13
    (from=RMFL, to=RMHL, type=chemical, weight=0.4),  // 2
    (from=RMFL, to=SAAVR, type=chemical, weight=0.2),  // 1
    (from=RMFL, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=RMFR, to=AVKL, type=chemical, weight=1.4),  // 7
    (from=RMFR, to=AVKR, type=chemical, weight=1.8),  // 9
    (from=RMFR, to=DVC, type=chemical, weight=0.4),  // 2
    (from=RMFR, to=RIH, type=chemical, weight=0.2),  // 1
    (from=RMFR, to=RMDL, type=chemical, weight=1.2),  // 6
    (from=RMFR, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=ADAL, type=chemical, weight=0.8),  // 4
    (from=RMGL, to=ADLL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=AIML, type=chemical, weight=0.6),  // 3
    (from=RMGL, to=ASHL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=AVAL, type=chemical, weight=3.6),  // 3; tuned x6
    (from=RMGL, to=AVBR, type=chemical, weight=0.6),  // 3
    (from=RMGL, to=AVEL, type=chemical, weight=2.4),  // 2; tuned x6
    (from=RMGL, to=AVFR, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=RID, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=RIFL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=RIVR, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=RMDL, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=RMDR, type=chemical, weight=3.2),  // 16
    (from=RMGL, to=RMDVL, type=chemical, weight=3),  // 15
    (from=RMGL, to=RMHL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=RMHR, type=chemical, weight=0.8),  // 4
    (from=RMGL, to=SAADL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=SIADL, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=SIADR, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=SIAVL, type=chemical, weight=0.8),  // 4
    (from=RMGL, to=SIBDL, type=chemical, weight=1),  // 5
    (from=RMGL, to=SIBVR, type=chemical, weight=0.8),  // 4
    (from=RMGL, to=SMBVL, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=SMDDL, type=chemical, weight=0.2),  // 1
    (from=RMGL, to=SMDDR, type=chemical, weight=0.4),  // 2
    (from=RMGL, to=URXL, type=chemical, weight=0.6),  // 3
    (from=RMGR, to=ADAR, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=ADER, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=AIMR, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=ALMR, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=ALNR, type=chemical, weight=0.8),  // 4
    (from=RMGR, to=ASHR, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=AVAL, type=chemical, weight=1.2),  // 1; tuned x6
    (from=RMGR, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=AVBR, type=chemical, weight=0.6),  // 3
    (from=RMGR, to=AVDL, type=chemical, weight=2.4),  // 2; tuned x6
    (from=RMGR, to=AVER, type=chemical, weight=7.2),  // 6; tuned x6
    (from=RMGR, to=AVJL, type=chemical, weight=0.8),  // 4
    (from=RMGR, to=IL2DR, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=IL2R, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=RIGR, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=RIR, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=RMDL, type=chemical, weight=4),  // 20
    (from=RMGR, to=RMDR, type=chemical, weight=1.4),  // 7
    (from=RMGR, to=RMDVR, type=chemical, weight=4.6),  // 23
    (from=RMGR, to=SAADL, type=chemical, weight=0.6),  // 3
    (from=RMGR, to=SIADL, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=SIAVR, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=SIBVL, type=chemical, weight=0.4),  // 2
    (from=RMGR, to=SMBVR, type=chemical, weight=0.2),  // 1
    (from=RMGR, to=URXR, type=chemical, weight=0.6),  // 3
    (from=RMHL, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=RMHL, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=RMHL, to=RICL, type=chemical, weight=0.2),  // 1
    (from=RMHL, to=RICR, type=chemical, weight=0.2),  // 1
    (from=RMHL, to=RID, type=chemical, weight=0.2),  // 1
    (from=RMHL, to=RMDDL, type=chemical, weight=0.4),  // 2
    (from=RMHL, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=RMHL, to=SAAVL, type=chemical, weight=0.2),  // 1
    (from=RMHL, to=SIBDR, type=chemical, weight=0.2),  // 1
    (from=RMHR, to=AIBR, type=chemical, weight=0.6),  // 3
    (from=RMHR, to=CEPVL, type=chemical, weight=0.2),  // 1
    (from=RMHR, to=RMDL, type=chemical, weight=0.8),  // 4
    (from=RMHR, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=RMHR, to=RMER, type=chemical, weight=0.8),  // 4
    (from=RMHR, to=RMGL, type=chemical, weight=1.6),  // 8
    (from=RMHR, to=RMHL, type=chemical, weight=0.6),  // 3
    (from=RMHR, to=SMDDL, type=chemical, weight=0.6),  // 3
    (from=SAADL, to=AIBL, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=AVAL, type=chemical, weight=3.4),  // 17
    (from=SAADL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=OLLR, type=chemical, weight=0.8),  // 4
    (from=SAADL, to=RIGL, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=RIML, type=acetylcholine_inhibitory, weight=2.2),  // 11
    (from=SAADL, to=RIMR, type=acetylcholine_inhibitory, weight=3.2),  // 16
    (from=SAADL, to=RIVR, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=RMDVR, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=RMFR, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=SABD, type=chemical, weight=0.4),  // 2
    (from=SAADL, to=SIBDL, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=SIBDR, type=chemical, weight=0.2),  // 1
    (from=SAADL, to=SIBVL, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=AIBL, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=AVAR, type=chemical, weight=5.2),  // 26
    (from=SAADR, to=OLLL, type=chemical, weight=0.6),  // 3
    (from=SAADR, to=PLNL, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=RIML, type=acetylcholine_inhibitory, weight=2.8),  // 14
    (from=SAADR, to=RIMR, type=acetylcholine_inhibitory, weight=4.6),  // 23
    (from=SAADR, to=RMFL, type=chemical, weight=1),  // 5
    (from=SAADR, to=RMFR, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=RMGL, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=SABD, type=chemical, weight=0.4),  // 2
    (from=SAADR, to=SMBDR, type=chemical, weight=0.4),  // 2
    (from=SAADR, to=SMBVR, type=chemical, weight=0.2),  // 1
    (from=SAADR, to=SMDVL, type=chemical, weight=1),  // 5
    (from=SAAVL, to=AIBL, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=AVAL, type=chemical, weight=11.2),  // 56
    (from=SAAVL, to=DD1, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=RIML, type=acetylcholine_inhibitory, weight=1),  // 5
    (from=SAAVL, to=RIMR, type=acetylcholine_inhibitory, weight=6.6),  // 33
    (from=SAAVL, to=RMFR, type=chemical, weight=2.2),  // 11
    (from=SAAVL, to=SAADR, type=chemical, weight=1),  // 5
    (from=SAAVL, to=SABD, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=SABVR, type=chemical, weight=0.4),  // 2
    (from=SAAVL, to=SMBDR, type=chemical, weight=0.4),  // 2
    (from=SAAVL, to=SMDDR, type=chemical, weight=3.6),  // 18
    (from=SAAVL, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=VA1, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=VA2, type=chemical, weight=0.4),  // 2
    (from=SAAVL, to=VA3, type=chemical, weight=0.4),  // 2
    (from=SAAVL, to=VA4, type=chemical, weight=0.4),  // 2
    (from=SAAVL, to=VB2, type=chemical, weight=0.2),  // 1
    (from=SAAVL, to=VD1, type=chemical, weight=0.8),  // 4
    (from=SAAVL, to=VD2, type=chemical, weight=0.4),  // 2
    (from=SAAVR, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=ALNR, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=ASIR, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=AVAR, type=chemical, weight=7.8),  // 39
    (from=SAAVR, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=IL1DL, type=chemical, weight=2.4),  // 12
    (from=SAAVR, to=RIAR, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=RIML, type=acetylcholine_inhibitory, weight=2.4),  // 12
    (from=SAAVR, to=RIMR, type=acetylcholine_inhibitory, weight=1.4),  // 7
    (from=SAAVR, to=RIPL, type=chemical, weight=2.4),  // 12
    (from=SAAVR, to=RMEV, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=SAAVR, type=chemical, weight=0.2, self=true),  // 1
    (from=SAAVR, to=SABVL, type=chemical, weight=0.4),  // 2
    (from=SAAVR, to=SMBDL, type=chemical, weight=0.2),  // 1
    (from=SAAVR, to=SMDDL, type=chemical, weight=3.4),  // 17
    (from=SABD, to=SAADL, type=chemical, weight=0.8),  // 4
    (from=SABD, to=SAADR, type=chemical, weight=0.8),  // 4
    (from=SABVL, to=RIGR, type=chemical, weight=0.2),  // 1
    (from=SABVL, to=SAAVR, type=chemical, weight=0.8),  // 4
    (from=SABVR, to=SAAVL, type=chemical, weight=0.8),  // 4
    (from=SDQL, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=SDQL, to=ALML, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=AVAL, type=chemical, weight=1.2),  // 6
    (from=SDQL, to=AVAR, type=chemical, weight=1.6),  // 8
    (from=SDQL, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=AVBR, type=chemical, weight=0.4),  // 2
    (from=SDQL, to=AVDL, type=chemical, weight=0.6),  // 3
    (from=SDQL, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=DVA, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=FLPL, type=chemical, weight=0.4),  // 2
    (from=SDQL, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=RICR, type=chemical, weight=0.6),  // 3
    (from=SDQL, to=RIPR, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=RIS, type=chemical, weight=1.6),  // 8
    (from=SDQL, to=RMFL, type=chemical, weight=0.6),  // 3
    (from=SDQL, to=SAADR, type=chemical, weight=0.4),  // 2
    (from=SDQL, to=SIADR, type=chemical, weight=0.4),  // 2
    (from=SDQL, to=SIBVL, type=chemical, weight=0.2),  // 1
    (from=SDQL, to=SMBDR, type=chemical, weight=2.2),  // 11
    (from=SDQR, to=ADLL, type=chemical, weight=0.2),  // 1
    (from=SDQR, to=AIBL, type=chemical, weight=1.6),  // 8
    (from=SDQR, to=ALML, type=chemical, weight=0.2),  // 1
    (from=SDQR, to=AVAL, type=chemical, weight=1.6),  // 8
    (from=SDQR, to=AVBL, type=chemical, weight=4.6),  // 23
    (from=SDQR, to=AVBR, type=chemical, weight=3.8),  // 19
    (from=SDQR, to=DVA, type=chemical, weight=2),  // 10
    (from=SDQR, to=RICR, type=chemical, weight=0.6),  // 3
    (from=SDQR, to=RMHL, type=chemical, weight=3),  // 15
    (from=SDQR, to=RMHR, type=chemical, weight=1.4),  // 7
    (from=SDQR, to=SDQL, type=chemical, weight=0.8),  // 4
    (from=SDQR, to=SIADL, type=chemical, weight=0.4),  // 2
    (from=SDQR, to=SIBDR, type=chemical, weight=0.2),  // 1
    (from=SDQR, to=SMBVL, type=chemical, weight=2.2),  // 11
    (from=SIADL, to=ALNR, type=chemical, weight=0.8),  // 4
    (from=SIADL, to=AVFR, type=chemical, weight=0.2),  // 1
    (from=SIADL, to=RMDL, type=chemical, weight=0.8),  // 4
    (from=SIADL, to=SDQR, type=chemical, weight=0.8),  // 4
    (from=SIADL, to=SIBDL, type=chemical, weight=0.8),  // 4
    (from=SIADL, to=SMBDL, type=chemical, weight=3.6),  // 18
    (from=SIADL, to=SMDDL, type=chemical, weight=3.4),  // 17
    (from=SIADR, to=ALML, type=chemical, weight=0.2),  // 1
    (from=SIADR, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=SIADR, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=SIADR, to=IL1VR, type=chemical, weight=0.2),  // 1
    (from=SIADR, to=SDQL, type=chemical, weight=0.8),  // 4
    (from=SIADR, to=SIBDR, type=chemical, weight=0.8),  // 4
    (from=SIADR, to=SMBDR, type=chemical, weight=3.4),  // 17
    (from=SIADR, to=SMDDR, type=chemical, weight=3.4),  // 17
    (from=SIAVL, to=ADEL, type=chemical, weight=0.2),  // 1
    (from=SIAVL, to=IL2L, type=chemical, weight=0.2),  // 1
    (from=SIAVL, to=PLNL, type=chemical, weight=2),  // 10
    (from=SIAVL, to=SIBVR, type=chemical, weight=0.4),  // 2
    (from=SIAVL, to=SMBVL, type=chemical, weight=0.4),  // 2
    (from=SIAVL, to=SMDVR, type=chemical, weight=2),  // 10
    (from=SIAVR, to=PLNR, type=chemical, weight=2),  // 10
    (from=SIAVR, to=RMDL, type=chemical, weight=0.2),  // 1
    (from=SIAVR, to=SIBVL, type=chemical, weight=0.4),  // 2
    (from=SIAVR, to=SMBVR, type=chemical, weight=0.4),  // 2
    (from=SIAVR, to=SMDVL, type=chemical, weight=2),  // 10
    (from=SIBDL, to=AQR, type=chemical, weight=0.2),  // 1
    (from=SIBDL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=SIBDL, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=SIBDL, to=SIADL, type=chemical, weight=0.4),  // 2
    (from=SIBDL, to=SMBVL, type=chemical, weight=0.2),  // 1
    (from=SIBDL, to=SMDDL, type=chemical, weight=2),  // 10
    (from=SIBDR, to=SIADR, type=chemical, weight=0.4),  // 2
    (from=SIBDR, to=SMDDR, type=chemical, weight=2),  // 10
    (from=SIBVL, to=ALNR, type=chemical, weight=0.2),  // 1
    (from=SIBVL, to=RMDDL, type=chemical, weight=0.2),  // 1
    (from=SIBVL, to=RMGR, type=chemical, weight=0.2),  // 1
    (from=SIBVL, to=SIAVR, type=chemical, weight=1),  // 5
    (from=SIBVL, to=SMDDL, type=chemical, weight=0.2),  // 1
    (from=SIBVL, to=SMDVL, type=chemical, weight=4.4),  // 22
    (from=SIBVR, to=ADLR, type=chemical, weight=0.6),  // 3
    (from=SIBVR, to=OLQVR, type=chemical, weight=0.2),  // 1
    (from=SIBVR, to=PLNL, type=chemical, weight=0.2),  // 1
    (from=SIBVR, to=RICL, type=chemical, weight=0.6),  // 3
    (from=SIBVR, to=RMHR, type=chemical, weight=0.2),  // 1
    (from=SIBVR, to=SIAVL, type=chemical, weight=1),  // 5
    (from=SIBVR, to=SIAVR, type=chemical, weight=0.2),  // 1
    (from=SIBVR, to=SMDVR, type=chemical, weight=4.4),  // 22
    (from=SMBDL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=SMBDL, to=ALNR, type=chemical, weight=0.2),  // 1
    (from=SMBDL, to=RIH, type=chemical, weight=0.4),  // 2
    (from=SMBDL, to=RMED, type=chemical, weight=0.8),  // 4
    (from=SMBDL, to=SAAVR, type=chemical, weight=1.8),  // 9
    (from=SMBDL, to=SDQR, type=chemical, weight=3.6),  // 18
    (from=SMBDL, to=SIADL, type=chemical, weight=3.8),  // 19
    (from=SMBDL, to=SIAVL, type=chemical, weight=0.6),  // 3
    (from=SMBDL, to=SMBVL, type=chemical, weight=0.4),  // 2
    (from=SMBDL, to=SMDDL, type=chemical, weight=1.4),  // 7
    (from=SMBDR, to=ALNL, type=chemical, weight=1),  // 5
    (from=SMBDR, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=SMBDR, to=RIVL, type=chemical, weight=0.2),  // 1
    (from=SMBDR, to=RMED, type=chemical, weight=5),  // 25
    (from=SMBDR, to=SAAVL, type=chemical, weight=1.6),  // 8
    (from=SMBDR, to=SDQL, type=chemical, weight=3.6),  // 18
    (from=SMBDR, to=SIADR, type=chemical, weight=4),  // 20
    (from=SMBDR, to=SIAVR, type=chemical, weight=0.2),  // 1
    (from=SMBDR, to=SMBDL, type=chemical, weight=0.6),  // 3
    (from=SMBDR, to=SMDDR, type=chemical, weight=0.8),  // 4
    (from=SMBVL, to=AIML, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=AVFL, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=PLNL, type=chemical, weight=1),  // 5
    (from=SMBVL, to=PLNR, type=chemical, weight=0.4),  // 2
    (from=SMBVL, to=PVPL, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=RMDVR, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=RMEV, type=chemical, weight=4),  // 20
    (from=SMBVL, to=SAADL, type=chemical, weight=3.2),  // 16
    (from=SMBVL, to=SIAVL, type=chemical, weight=0.2),  // 1
    (from=SMBVL, to=SMBDL, type=chemical, weight=0.4),  // 2
    (from=SMBVR, to=ADLR, type=chemical, weight=0.4),  // 2
    (from=SMBVR, to=AVHL, type=chemical, weight=0.4),  // 2
    (from=SMBVR, to=CEPVR, type=chemical, weight=1.6),  // 8
    (from=SMBVR, to=PLNL, type=chemical, weight=1),  // 5
    (from=SMBVR, to=PLNR, type=chemical, weight=1),  // 5
    (from=SMBVR, to=PVR, type=chemical, weight=0.4),  // 2
    (from=SMBVR, to=RIAR, type=chemical, weight=0.2),  // 1
    (from=SMBVR, to=RMDL, type=chemical, weight=0.4),  // 2
    (from=SMBVR, to=RMDR, type=chemical, weight=0.6),  // 3
    (from=SMBVR, to=RMEV, type=chemical, weight=1.6),  // 8
    (from=SMBVR, to=RMGR, type=chemical, weight=0.6),  // 3
    (from=SMBVR, to=SAADR, type=chemical, weight=2.4),  // 12
    (from=SMBVR, to=SIAVR, type=chemical, weight=0.2),  // 1
    (from=SMBVR, to=SMBDR, type=chemical, weight=0.4),  // 2
    (from=SMDDL, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=AVER, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=RIAL, type=chemical, weight=1.8),  // 9
    (from=SMDDL, to=RIAR, type=chemical, weight=2.8),  // 14
    (from=SMDDL, to=RIML, type=chemical, weight=0.4),  // 2
    (from=SMDDL, to=RIMR, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=RIS, type=chemical, weight=0.4),  // 2
    (from=SMDDL, to=RIVR, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=RMDL, type=chemical, weight=0.6),  // 3
    (from=SMDDL, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=RMED, type=chemical, weight=1.4),  // 7
    (from=SMDDL, to=RMEV, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=SAAVR, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=SIADL, type=chemical, weight=2.8),  // 14
    (from=SMDDL, to=SIBDL, type=chemical, weight=2.8),  // 14
    (from=SMDDL, to=SIBVL, type=chemical, weight=0.4),  // 2
    (from=SMDDL, to=SMBDL, type=chemical, weight=0.6),  // 3
    (from=SMDDL, to=SMDDR, type=chemical, weight=0.2),  // 1
    (from=SMDDL, to=SMDVR, type=chemical, weight=3.4),  // 17
    (from=SMDDR, to=AIZR, type=chemical, weight=0.4),  // 2
    (from=SMDDR, to=ALNL, type=chemical, weight=0.2),  // 1
    (from=SMDDR, to=ALNR, type=chemical, weight=0.4),  // 2
    (from=SMDDR, to=AVER, type=chemical, weight=0.2),  // 1
    (from=SMDDR, to=RIAL, type=chemical, weight=1),  // 5
    (from=SMDDR, to=RIAR, type=chemical, weight=0.6),  // 3
    (from=SMDDR, to=RIBL, type=chemical, weight=0.2),  // 1
    (from=SMDDR, to=RIMR, type=chemical, weight=0.6),  // 3
    (from=SMDDR, to=RIS, type=chemical, weight=0.6),  // 3
    (from=SMDDR, to=RIVL, type=chemical, weight=0.2),  // 1
    (from=SMDDR, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=SMDDR, to=RMED, type=chemical, weight=1),  // 5
    (from=SMDDR, to=SIADR, type=chemical, weight=2.8),  // 14
    (from=SMDDR, to=SIBDR, type=chemical, weight=2.8),  // 14
    (from=SMDDR, to=SIBVR, type=chemical, weight=0.6),  // 3
    (from=SMDDR, to=SMBDR, type=chemical, weight=0.6),  // 3
    (from=SMDDR, to=SMDDL, type=chemical, weight=0.8),  // 4
    (from=SMDDR, to=SMDVL, type=chemical, weight=1),  // 5
    (from=SMDVL, to=ALNL, type=chemical, weight=0.4),  // 2
    (from=SMDVL, to=ALNR, type=chemical, weight=1.2),  // 6
    (from=SMDVL, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=SMDVL, to=IL2L, type=chemical, weight=0.2),  // 1
    (from=SMDVL, to=PLNL, type=chemical, weight=1.2),  // 6
    (from=SMDVL, to=PVR, type=chemical, weight=0.2),  // 1
    (from=SMDVL, to=RIAL, type=chemical, weight=3.8),  // 19
    (from=SMDVL, to=RIAR, type=chemical, weight=6.2),  // 31
    (from=SMDVL, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=SMDVL, to=RIVL, type=chemical, weight=1.2),  // 6
    (from=SMDVL, to=RMDDR, type=chemical, weight=0.6),  // 3
    (from=SMDVL, to=RMEV, type=chemical, weight=0.2),  // 1
    (from=SMDVL, to=SIADR, type=chemical, weight=0.2),  // 1
    (from=SMDVL, to=SIAVR, type=chemical, weight=6),  // 30
    (from=SMDVL, to=SIBVL, type=chemical, weight=6),  // 30
    (from=SMDVL, to=SMDDR, type=chemical, weight=4.4),  // 22
    (from=SMDVL, to=SMDVR, type=chemical, weight=0.4),  // 2
    (from=SMDVR, to=AIBR, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=AVER, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=CEPVL, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=PLNL, type=chemical, weight=1.2),  // 6
    (from=SMDVR, to=RIAL, type=chemical, weight=4.8),  // 24
    (from=SMDVR, to=RIAR, type=chemical, weight=3.2),  // 16
    (from=SMDVR, to=RIML, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=RIVR, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=RMDDL, type=chemical, weight=0.6),  // 3
    (from=SMDVR, to=RMED, type=chemical, weight=1.8),  // 9
    (from=SMDVR, to=SIAVL, type=chemical, weight=6),  // 30
    (from=SMDVR, to=SIBDR, type=chemical, weight=6),  // 30
    (from=SMDVR, to=SMDDL, type=chemical, weight=2.8),  // 14
    (from=SMDVR, to=SMDVL, type=chemical, weight=0.2),  // 1
    (from=SMDVR, to=VB1, type=chemical, weight=0.2),  // 1
    (from=URADL, to=IL1DL, type=chemical, weight=0.8),  // 4
    (from=URADL, to=RIH, type=chemical, weight=0.6),  // 3
    (from=URADL, to=RIPL, type=chemical, weight=2.4),  // 12
    (from=URADL, to=RMEL, type=chemical, weight=1.6),  // 8
    (from=URADR, to=IL1DR, type=chemical, weight=0.6),  // 3
    (from=URADR, to=RIPR, type=chemical, weight=3.2),  // 16
    (from=URADR, to=RMER, type=chemical, weight=0.2),  // 1
    (from=URADR, to=URYDR, type=chemical, weight=0.2),  // 1
    (from=URAVL, to=AVER, type=chemical, weight=0.2),  // 1
    (from=URAVL, to=CEPVL, type=chemical, weight=0.2),  // 1
    (from=URAVL, to=DVC, type=chemical, weight=0.2),  // 1
    (from=URAVL, to=IL1L, type=chemical, weight=0.6),  // 3
    (from=URAVL, to=IL1VL, type=chemical, weight=1.2),  // 6
    (from=URAVL, to=RIBL, type=chemical, weight=0.2),  // 1
    (from=URAVL, to=RIPL, type=chemical, weight=3),  // 15
    (from=URAVL, to=RMDDL, type=chemical, weight=1.4),  // 7
    (from=URAVL, to=RMDVR, type=chemical, weight=0.2),  // 1
    (from=URAVL, to=RMEL, type=chemical, weight=1.6),  // 8
    (from=URAVL, to=RMER, type=chemical, weight=0.6),  // 3
    (from=URAVL, to=RMEV, type=chemical, weight=2),  // 10
    (from=URAVR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=URAVR, to=IL1R, type=chemical, weight=0.4),  // 2
    (from=URAVR, to=IL1VR, type=chemical, weight=1.8),  // 9
    (from=URAVR, to=IL2VR, type=chemical, weight=0.6),  // 3
    (from=URAVR, to=PVT, type=chemical, weight=0.6),  // 3
    (from=URAVR, to=RIH, type=chemical, weight=0.2),  // 1
    (from=URAVR, to=RIPR, type=chemical, weight=2.6),  // 13
    (from=URAVR, to=RMDDR, type=chemical, weight=0.2),  // 1
    (from=URAVR, to=RMDVL, type=chemical, weight=0.2),  // 1
    (from=URAVR, to=RMEL, type=chemical, weight=0.2),  // 1
    (from=URAVR, to=RMER, type=chemical, weight=0.8),  // 4
    (from=URAVR, to=RMEV, type=chemical, weight=0.4),  // 2
    (from=URAVR, to=URYVR, type=chemical, weight=0.2),  // 1
    (from=URBL, to=ADAL, type=chemical, weight=0.6),  // 3
    (from=URBL, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=URBL, to=CEPDL, type=chemical, weight=0.4),  // 2
    (from=URBL, to=IL1L, type=chemical, weight=2),  // 10
    (from=URBL, to=OLLL, type=chemical, weight=0.2),  // 1
    (from=URBL, to=PVR, type=chemical, weight=0.2),  // 1
    (from=URBL, to=RICL, type=chemical, weight=0.2),  // 1
    (from=URBL, to=RICR, type=chemical, weight=0.2),  // 1
    (from=URBL, to=RMDDR, type=chemical, weight=0.4),  // 2
    (from=URBL, to=RMHR, type=chemical, weight=1),  // 5
    (from=URBL, to=SIADR, type=chemical, weight=0.4),  // 2
    (from=URBL, to=SIAVL, type=chemical, weight=0.4),  // 2
    (from=URBL, to=SIBVL, type=chemical, weight=0.2),  // 1
    (from=URBL, to=SMBDR, type=chemical, weight=0.6),  // 3
    (from=URBL, to=SMBVL, type=chemical, weight=0.2),  // 1
    (from=URBL, to=URBL, type=chemical, weight=0.2, self=true),  // 1
    (from=URBL, to=URXL, type=chemical, weight=5.2),  // 26
    (from=URBL, to=URYDL, type=chemical, weight=0.2),  // 1
    (from=URBR, to=ADAR, type=chemical, weight=1),  // 5
    (from=URBR, to=ADER, type=chemical, weight=0.2),  // 1
    (from=URBR, to=ADLR, type=chemical, weight=0.4),  // 2
    (from=URBR, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=URBR, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=URBR, to=CEPDR, type=chemical, weight=0.2),  // 1
    (from=URBR, to=CEPVR, type=chemical, weight=0.8),  // 4
    (from=URBR, to=IL1DR, type=chemical, weight=0.4),  // 2
    (from=URBR, to=IL1R, type=chemical, weight=1),  // 5
    (from=URBR, to=IL2R, type=chemical, weight=0.6),  // 3
    (from=URBR, to=OLLR, type=chemical, weight=0.2),  // 1
    (from=URBR, to=OLQDR, type=chemical, weight=0.4),  // 2
    (from=URBR, to=RICL, type=chemical, weight=0.2),  // 1
    (from=URBR, to=RICR, type=chemical, weight=0.2),  // 1
    (from=URBR, to=RMDL, type=chemical, weight=0.2),  // 1
    (from=URBR, to=RMDR, type=chemical, weight=0.2),  // 1
    (from=URBR, to=RMGR, type=chemical, weight=1.6),  // 8
    (from=URBR, to=SIADL, type=chemical, weight=0.6),  // 3
    (from=URBR, to=SIAVR, type=chemical, weight=0.6),  // 3
    (from=URBR, to=SIBDR, type=chemical, weight=0.4),  // 2
    (from=URBR, to=SIBVR, type=chemical, weight=0.4),  // 2
    (from=URBR, to=SMBDL, type=chemical, weight=0.8),  // 4
    (from=URBR, to=SMBVR, type=chemical, weight=0.2),  // 1
    (from=URBR, to=URXR, type=chemical, weight=3.2),  // 16
    (from=URXL, to=ADAL, type=chemical, weight=1.2),  // 6
    (from=URXL, to=ADFL, type=chemical, weight=0.2),  // 1
    (from=URXL, to=AIML, type=chemical, weight=0.4),  // 2
    (from=URXL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=URXL, to=ASHL, type=chemical, weight=0.2),  // 1
    (from=URXL, to=ASIL, type=chemical, weight=0.2),  // 1
    (from=URXL, to=AUAL, type=chemical, weight=2.8),  // 14
    (from=URXL, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=URXL, to=AVBL, type=chemical, weight=0.8),  // 4
    (from=URXL, to=AVDR, type=chemical, weight=0.2),  // 1
    (from=URXL, to=AVEL, type=chemical, weight=1.8),  // 9
    (from=URXL, to=AVJR, type=chemical, weight=0.8),  // 4
    (from=URXL, to=BAGR, type=chemical, weight=0.4),  // 2
    (from=URXL, to=CEPDL, type=chemical, weight=0.2),  // 1
    (from=URXL, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=URXL, to=IL1DL, type=chemical, weight=0.4),  // 2
    (from=URXL, to=IL2L, type=chemical, weight=0.2),  // 1
    (from=URXL, to=OLQVL, type=chemical, weight=0.4),  // 2
    (from=URXL, to=RIAL, type=chemical, weight=3),  // 15
    (from=URXL, to=RICL, type=chemical, weight=1.6),  // 8
    (from=URXL, to=RIGL, type=chemical, weight=1.2),  // 6
    (from=URXL, to=RIR, type=chemical, weight=0.2),  // 1
    (from=URXL, to=RMGL, type=chemical, weight=1),  // 5
    (from=URXL, to=URXL, type=chemical, weight=0.6, self=true),  // 3
    (from=URXR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=URXR, to=ADFR, type=chemical, weight=0.8),  // 4
    (from=URXR, to=ADLR, type=chemical, weight=0.6),  // 3
    (from=URXR, to=AIMR, type=chemical, weight=0.6),  // 3
    (from=URXR, to=ALMR, type=chemical, weight=0.2),  // 1
    (from=URXR, to=AUAR, type=chemical, weight=4.2),  // 21
    (from=URXR, to=AVAR, type=chemical, weight=0.4),  // 2
    (from=URXR, to=AVBL, type=chemical, weight=0.4),  // 2
    (from=URXR, to=AVBR, type=chemical, weight=0.6),  // 3
    (from=URXR, to=AVER, type=chemical, weight=0.4),  // 2
    (from=URXR, to=AWBR, type=chemical, weight=0.4),  // 2
    (from=URXR, to=CEPDR, type=chemical, weight=0.2),  // 1
    (from=URXR, to=OLQVR, type=chemical, weight=0.4),  // 2
    (from=URXR, to=RIAR, type=chemical, weight=4),  // 20
    (from=URXR, to=RICR, type=chemical, weight=0.6),  // 3
    (from=URXR, to=RIFR, type=chemical, weight=0.6),  // 3
    (from=URXR, to=RIGR, type=chemical, weight=1.4),  // 7
    (from=URXR, to=RIPR, type=chemical, weight=2),  // 10
    (from=URXR, to=RIR, type=chemical, weight=0.8),  // 4
    (from=URXR, to=RMDDL, type=chemical, weight=0.4),  // 2
    (from=URXR, to=RMDR, type=chemical, weight=1.6),  // 8
    (from=URXR, to=RMGR, type=chemical, weight=1.2),  // 6
    (from=URXR, to=SIADL, type=chemical, weight=0.4),  // 2
    (from=URXR, to=SIAVR, type=chemical, weight=0.8),  // 4
    (from=URXR, to=SMBVR, type=chemical, weight=1.4),  // 7
    (from=URXR, to=URBR, type=chemical, weight=1.6),  // 8
    (from=URYDL, to=AIZL, type=chemical, weight=0.2),  // 1
    (from=URYDL, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=URYDL, to=AVER, type=chemical, weight=1.8),  // 9
    (from=URYDL, to=IL1DL, type=chemical, weight=0.6),  // 3
    (from=URYDL, to=OLLL, type=chemical, weight=0.6),  // 3
    (from=URYDL, to=OLQDL, type=chemical, weight=0.4),  // 2
    (from=URYDL, to=RIBL, type=chemical, weight=1.6),  // 8
    (from=URYDL, to=RMDDR, type=chemical, weight=3),  // 15
    (from=URYDL, to=RMDVL, type=chemical, weight=3.6),  // 18
    (from=URYDL, to=SMDDL, type=chemical, weight=0.4),  // 2
    (from=URYDL, to=SMDDR, type=chemical, weight=0.6),  // 3
    (from=URYDR, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=URYDR, to=AVEL, type=chemical, weight=1),  // 5
    (from=URYDR, to=AVER, type=chemical, weight=0.4),  // 2
    (from=URYDR, to=AWCL, type=chemical, weight=0.2),  // 1
    (from=URYDR, to=CEPDR, type=chemical, weight=0.6),  // 3
    (from=URYDR, to=IL1DR, type=chemical, weight=1),  // 5
    (from=URYDR, to=OLQDR, type=chemical, weight=0.2),  // 1
    (from=URYDR, to=RIBR, type=chemical, weight=0.2),  // 1
    (from=URYDR, to=RMDDL, type=chemical, weight=1.8),  // 9
    (from=URYDR, to=RMDVR, type=chemical, weight=2.4),  // 12
    (from=URYDR, to=RMED, type=chemical, weight=1.4),  // 7
    (from=URYDR, to=SMDDL, type=chemical, weight=2.2),  // 11
    (from=URYDR, to=SMDVR, type=chemical, weight=0.6),  // 3
    (from=URYDR, to=URXR, type=chemical, weight=0.2),  // 1
    (from=URYVL, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=URYVL, to=AVDR, type=chemical, weight=0.4),  // 2
    (from=URYVL, to=AVEL, type=chemical, weight=1.6),  // 8
    (from=URYVL, to=AVER, type=chemical, weight=4.6),  // 23
    (from=URYVL, to=AVJR, type=chemical, weight=0.2),  // 1
    (from=URYVL, to=CEPVL, type=chemical, weight=0.6),  // 3
    (from=URYVL, to=IL1VL, type=chemical, weight=0.2),  // 1
    (from=URYVL, to=OLLL, type=chemical, weight=1.8),  // 9
    (from=URYVL, to=OLLR, type=chemical, weight=1),  // 5
    (from=URYVL, to=OLQVL, type=chemical, weight=1.8),  // 9
    (from=URYVL, to=RIAL, type=chemical, weight=0.4),  // 2
    (from=URYVL, to=RIBL, type=chemical, weight=1.8),  // 9
    (from=URYVL, to=RIBR, type=chemical, weight=0.6),  // 3
    (from=URYVL, to=RID, type=chemical, weight=0.8),  // 4
    (from=URYVL, to=RIH, type=chemical, weight=0.4),  // 2
    (from=URYVL, to=RIS, type=chemical, weight=0.2),  // 1
    (from=URYVL, to=RMDDL, type=chemical, weight=4.6),  // 23
    (from=URYVL, to=RMDVR, type=chemical, weight=3.4),  // 17
    (from=URYVL, to=SIBVL, type=chemical, weight=0.2),  // 1
    (from=URYVL, to=SIBVR, type=chemical, weight=0.8),  // 4
    (from=URYVL, to=SMDVR, type=chemical, weight=2.6),  // 13
    (from=URYVL, to=URXL, type=chemical, weight=0.4),  // 2
    (from=URYVR, to=ADAR, type=chemical, weight=0.2),  // 1
    (from=URYVR, to=AVAL, type=chemical, weight=0.4),  // 2
    (from=URYVR, to=AVBL, type=chemical, weight=1),  // 5
    (from=URYVR, to=AVEL, type=chemical, weight=5.2),  // 26
    (from=URYVR, to=AVL, type=chemical, weight=1),  // 5
    (from=URYVR, to=CEPVR, type=chemical, weight=0.2),  // 1
    (from=URYVR, to=IL1VR, type=chemical, weight=0.6),  // 3
    (from=URYVR, to=RIAR, type=chemical, weight=0.4),  // 2
    (from=URYVR, to=RIBR, type=chemical, weight=3.8),  // 19
    (from=URYVR, to=RMDDR, type=chemical, weight=6.4),  // 32
    (from=URYVR, to=RMDL, type=chemical, weight=0.4),  // 2
    (from=URYVR, to=RMDVL, type=chemical, weight=3.8),  // 19
    (from=URYVR, to=SIBVL, type=chemical, weight=1),  // 5
    (from=URYVR, to=SIBVR, type=chemical, weight=0.8),  // 4
    (from=URYVR, to=SMBDR, type=chemical, weight=0.2),  // 1
    (from=URYVR, to=SMDVL, type=chemical, weight=2.2),  // 11
    (from=VA1, to=DA2, type=chemical, weight=0.2),  // 1
    (from=VA1, to=DD1, type=chemical, weight=2.4),  // 12
    (from=VA1, to=VD1, type=chemical, weight=0.6),  // 3
    (from=VA10, to=AS6, type=chemical, weight=0.6),  // 3
    (from=VA10, to=AS7, type=chemical, weight=1.2),  // 6
    (from=VA10, to=DD5, type=chemical, weight=1.8),  // 9
    (from=VA10, to=DD6, type=chemical, weight=1.8),  // 9
    (from=VA10, to=VB8, type=chemical, weight=0.2),  // 1
    (from=VA10, to=VB9, type=chemical, weight=0.2),  // 1
    (from=VA10, to=VD10, type=chemical, weight=0.4),  // 2
    (from=VA10, to=VD11, type=chemical, weight=0.6),  // 3
    (from=VA10, to=VD12, type=chemical, weight=0.6),  // 3
    (from=VA11, to=AS7, type=chemical, weight=0.4),  // 2
    (from=VA11, to=AS8, type=chemical, weight=2),  // 10
    (from=VA11, to=AS9, type=chemical, weight=0.2),  // 1
    (from=VA11, to=DD6, type=chemical, weight=3.8),  // 19
    (from=VA11, to=PVNR, type=chemical, weight=0.2),  // 1
    (from=VA11, to=VB10, type=chemical, weight=1.2),  // 6
    (from=VA11, to=VD11, type=chemical, weight=1),  // 5
    (from=VA11, to=VD12, type=chemical, weight=0.6),  // 3
    (from=VA12, to=AS10, type=chemical, weight=1.2),  // 6
    (from=VA12, to=AS11, type=chemical, weight=1.2),  // 6
    (from=VA12, to=AS8, type=chemical, weight=0.4),  // 2
    (from=VA12, to=AS9, type=chemical, weight=1.6),  // 8
    (from=VA12, to=AVAL, type=chemical, weight=0.6),  // 3
    (from=VA12, to=DA8, type=chemical, weight=1.8),  // 9
    (from=VA12, to=DA9, type=chemical, weight=3.4),  // 17
    (from=VA12, to=DB7, type=chemical, weight=2),  // 10
    (from=VA12, to=DD6, type=chemical, weight=0.4),  // 2
    (from=VA12, to=LUAL, type=chemical, weight=0.4),  // 2
    (from=VA12, to=PHCR, type=chemical, weight=0.2),  // 1
    (from=VA12, to=PVCL, type=chemical, weight=0.6),  // 3
    (from=VA12, to=PVCR, type=chemical, weight=0.8),  // 4
    (from=VA12, to=VA11, type=chemical, weight=0.8),  // 4
    (from=VA12, to=VB11, type=chemical, weight=0.8),  // 4
    (from=VA12, to=VD12, type=chemical, weight=1.4),  // 7
    (from=VA12, to=VD13, type=chemical, weight=2.4),  // 12
    (from=VA2, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=VA2, to=DD1, type=chemical, weight=4),  // 20
    (from=VA2, to=SAAVL, type=chemical, weight=0.2),  // 1
    (from=VA2, to=VA1, type=chemical, weight=0.4),  // 2
    (from=VA2, to=VA3, type=chemical, weight=0.4),  // 2
    (from=VA2, to=VB1, type=chemical, weight=0.2),  // 1
    (from=VA2, to=VB2, type=chemical, weight=0.2),  // 1
    (from=VA2, to=VD1, type=chemical, weight=0.2),  // 1
    (from=VA2, to=VD2, type=chemical, weight=5.4),  // 27
    (from=VA3, to=DD1, type=chemical, weight=3.6),  // 18
    (from=VA3, to=DD2, type=chemical, weight=2),  // 10
    (from=VA3, to=VA4, type=chemical, weight=0.4),  // 2
    (from=VA3, to=VB2, type=chemical, weight=0.2),  // 1
    (from=VA3, to=VB3, type=chemical, weight=0.6),  // 3
    (from=VA3, to=VD2, type=chemical, weight=0.6),  // 3
    (from=VA3, to=VD3, type=chemical, weight=2.2),  // 11
    (from=VA4, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=VA4, to=AVDL, type=chemical, weight=0.2),  // 1
    (from=VA4, to=AVER, type=chemical, weight=0.2),  // 1
    (from=VA4, to=DD2, type=chemical, weight=3.4),  // 17
    (from=VA4, to=VB3, type=chemical, weight=1.6),  // 8
    (from=VA4, to=VB4, type=chemical, weight=0.2),  // 1
    (from=VA4, to=VD4, type=chemical, weight=1.6),  // 8
    (from=VA5, to=DD2, type=chemical, weight=1.2),  // 6
    (from=VA5, to=DD3, type=chemical, weight=3.4),  // 17
    (from=VA5, to=VA6, type=chemical, weight=0.4),  // 2
    (from=VA5, to=VB4, type=chemical, weight=0.2),  // 1
    (from=VA5, to=VD5, type=chemical, weight=1.8),  // 9
    (from=VA6, to=AS1, type=chemical, weight=2.6),  // 13
    (from=VA6, to=AS2, type=chemical, weight=0.2),  // 1
    (from=VA6, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=VA6, to=DD3, type=chemical, weight=4.2),  // 21
    (from=VA6, to=VA5, type=chemical, weight=0.4),  // 2
    (from=VA6, to=VB4, type=chemical, weight=0.2),  // 1
    (from=VA6, to=VB5, type=chemical, weight=1.4),  // 7
    (from=VA6, to=VD5, type=chemical, weight=0.6),  // 3
    (from=VA6, to=VD6, type=chemical, weight=1.2),  // 6
    (from=VA7, to=AS1, type=chemical, weight=0.2),  // 1
    (from=VA7, to=AS2, type=chemical, weight=2),  // 10
    (from=VA7, to=AS3, type=chemical, weight=0.6),  // 3
    (from=VA7, to=DD3, type=chemical, weight=0.6),  // 3
    (from=VA7, to=DD4, type=chemical, weight=3.4),  // 17
    (from=VA7, to=VB6, type=chemical, weight=0.2),  // 1
    (from=VA7, to=VD6, type=chemical, weight=0.4),  // 2
    (from=VA7, to=VD7, type=chemical, weight=2.6),  // 13
    (from=VA8, to=AS2, type=chemical, weight=0.2),  // 1
    (from=VA8, to=AS3, type=chemical, weight=0.8),  // 4
    (from=VA8, to=AS4, type=chemical, weight=2.2),  // 11
    (from=VA8, to=AS5, type=chemical, weight=0.6),  // 3
    (from=VA8, to=DD4, type=chemical, weight=1.8),  // 9
    (from=VA8, to=DD5, type=chemical, weight=1.8),  // 9
    (from=VA8, to=VB6, type=chemical, weight=0.2),  // 1
    (from=VA8, to=VD7, type=chemical, weight=0.4),  // 2
    (from=VA8, to=VD8, type=chemical, weight=0.6),  // 3
    (from=VA8, to=VD9, type=chemical, weight=0.6),  // 3
    (from=VA9, to=AS6, type=chemical, weight=1),  // 5
    (from=VA9, to=AS7, type=chemical, weight=0.6),  // 3
    (from=VA9, to=DD4, type=chemical, weight=1.2),  // 6
    (from=VA9, to=DD5, type=chemical, weight=1.2),  // 6
    (from=VA9, to=DD6, type=chemical, weight=1.2),  // 6
    (from=VA9, to=VB7, type=chemical, weight=0.2),  // 1
    (from=VA9, to=VB8, type=chemical, weight=0.2),  // 1
    (from=VA9, to=VD10, type=chemical, weight=0.6),  // 3
    (from=VA9, to=VD11, type=chemical, weight=0.6),  // 3
    (from=VA9, to=VD9, type=chemical, weight=0.4),  // 2
    (from=VB1, to=ADAL, type=chemical, weight=1),  // 5
    (from=VB1, to=AIBR, type=chemical, weight=0.4),  // 2
    (from=VB1, to=DD1, type=chemical, weight=0.2),  // 1
    (from=VB1, to=RIML, type=chemical, weight=2),  // 10
    (from=VB1, to=RMFL, type=chemical, weight=2),  // 10
    (from=VB1, to=SAADL, type=chemical, weight=3.6),  // 18
    (from=VB1, to=SMBVL, type=chemical, weight=0.6),  // 3
    (from=VB1, to=VA1, type=chemical, weight=1.4),  // 7
    (from=VB1, to=VA2, type=chemical, weight=0.4),  // 2
    (from=VB1, to=VA3, type=chemical, weight=0.4),  // 2
    (from=VB1, to=VA4, type=chemical, weight=0.4),  // 2
    (from=VB1, to=VD1, type=chemical, weight=0.8),  // 4
    (from=VB1, to=VD2, type=chemical, weight=0.4),  // 2
    (from=VB10, to=DD6, type=chemical, weight=3.8),  // 19
    (from=VB10, to=PVT, type=chemical, weight=0.2),  // 1
    (from=VB10, to=VA11, type=chemical, weight=0.6),  // 3
    (from=VB10, to=VD11, type=chemical, weight=1.4),  // 7
    (from=VB10, to=VD12, type=chemical, weight=1.2),  // 6
    (from=VB11, to=DD6, type=chemical, weight=3.8),  // 19
    (from=VB11, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=VB11, to=PVWL, type=chemical, weight=0.2),  // 1
    (from=VB11, to=PVWR, type=chemical, weight=0.2),  // 1
    (from=VB11, to=VA12, type=chemical, weight=1),  // 5
    (from=VB11, to=VD12, type=chemical, weight=0.4),  // 2
    (from=VB11, to=VD13, type=chemical, weight=4.4),  // 22
    (from=VB2, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=VB2, to=DD1, type=chemical, weight=6),  // 30
    (from=VB2, to=DD2, type=chemical, weight=0.2),  // 1
    (from=VB2, to=VA2, type=chemical, weight=1),  // 5
    (from=VB2, to=VA3, type=chemical, weight=2.2),  // 11
    (from=VB2, to=VC2, type=chemical, weight=0.2),  // 1
    (from=VB2, to=VD2, type=chemical, weight=2.8),  // 14
    (from=VB2, to=VD3, type=chemical, weight=0.8),  // 4
    (from=VB3, to=DD2, type=chemical, weight=7.2),  // 36
    (from=VB3, to=VA4, type=chemical, weight=2),  // 10
    (from=VB3, to=VA5, type=chemical, weight=0.2),  // 1
    (from=VB3, to=VD3, type=chemical, weight=0.8),  // 4
    (from=VB3, to=VD4, type=chemical, weight=1.2),  // 6
    (from=VB4, to=AVG, type=chemical, weight=0.2),  // 1
    (from=VB4, to=DD2, type=chemical, weight=1.4),  // 7
    (from=VB4, to=DD3, type=chemical, weight=2.6),  // 13
    (from=VB4, to=VA4, type=chemical, weight=0.2),  // 1
    (from=VB4, to=VA5, type=chemical, weight=0.2),  // 1
    (from=VB4, to=VB5, type=chemical, weight=0.2),  // 1
    (from=VB4, to=VD4, type=chemical, weight=0.2),  // 1
    (from=VB4, to=VD5, type=chemical, weight=0.6),  // 3
    (from=VB5, to=DD3, type=chemical, weight=6.8),  // 34
    (from=VB5, to=VA6, type=chemical, weight=0.4),  // 2
    (from=VB5, to=VD6, type=chemical, weight=2),  // 10
    (from=VB6, to=DD4, type=chemical, weight=6.4),  // 32
    (from=VB6, to=PVNR, type=chemical, weight=0.2),  // 1
    (from=VB6, to=VA7, type=chemical, weight=0.6),  // 3
    (from=VB6, to=VA8, type=chemical, weight=0.4),  // 2
    (from=VB6, to=VD6, type=chemical, weight=0.2),  // 1
    (from=VB6, to=VD7, type=chemical, weight=4.4),  // 22
    (from=VB7, to=DD5, type=chemical, weight=5.8),  // 29
    (from=VB7, to=VA10, type=chemical, weight=0.2),  // 1
    (from=VB7, to=VA9, type=chemical, weight=0.2),  // 1
    (from=VB7, to=VD8, type=chemical, weight=1),  // 5
    (from=VB7, to=VD9, type=chemical, weight=1.2),  // 6
    (from=VB8, to=DD5, type=chemical, weight=2),  // 10
    (from=VB8, to=DD6, type=chemical, weight=3.8),  // 19
    (from=VB8, to=VA11, type=chemical, weight=0.4),  // 2
    (from=VB8, to=VD10, type=chemical, weight=1.2),  // 6
    (from=VB8, to=VD9, type=chemical, weight=1),  // 5
    (from=VB9, to=DD5, type=chemical, weight=2),  // 10
    (from=VB9, to=DD6, type=chemical, weight=3.8),  // 19
    (from=VB9, to=VA11, type=chemical, weight=0.4),  // 2
    (from=VB9, to=VD10, type=chemical, weight=1),  // 5
    (from=VB9, to=VD11, type=chemical, weight=1.2),  // 6
    (from=VC1, to=AVFL, type=chemical, weight=0.2),  // 1
    (from=VC1, to=AVL, type=chemical, weight=0.4),  // 2
    (from=VC1, to=DD1, type=chemical, weight=1.2),  // 6
    (from=VC1, to=DD2, type=chemical, weight=1.6),  // 8
    (from=VC1, to=DD3, type=chemical, weight=1.6),  // 8
    (from=VC1, to=DVC, type=chemical, weight=0.2),  // 1
    (from=VC1, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=VC1, to=PVT, type=chemical, weight=0.8),  // 4
    (from=VC1, to=VC2, type=chemical, weight=0.8),  // 4
    (from=VC1, to=VC3, type=chemical, weight=0.4),  // 2
    (from=VC1, to=VD1, type=chemical, weight=1),  // 5
    (from=VC1, to=VD2, type=chemical, weight=0.2),  // 1
    (from=VC1, to=VD3, type=chemical, weight=0.4),  // 2
    (from=VC1, to=VD4, type=chemical, weight=0.8),  // 4
    (from=VC1, to=VD5, type=chemical, weight=0.8),  // 4
    (from=VC1, to=VD6, type=chemical, weight=0.2),  // 1
    (from=VC2, to=DB4, type=chemical, weight=0.2),  // 1
    (from=VC2, to=DD1, type=chemical, weight=1.2),  // 6
    (from=VC2, to=DD2, type=chemical, weight=0.8),  // 4
    (from=VC2, to=DD3, type=chemical, weight=1.6),  // 8
    (from=VC2, to=DVC, type=chemical, weight=0.6),  // 3
    (from=VC2, to=PVCL, type=chemical, weight=0.2),  // 1
    (from=VC2, to=PVPR, type=chemical, weight=0.2),  // 1
    (from=VC2, to=PVQR, type=chemical, weight=0.2),  // 1
    (from=VC2, to=PVT, type=chemical, weight=1.2),  // 6
    (from=VC2, to=VC1, type=chemical, weight=0.6),  // 3
    (from=VC2, to=VC3, type=chemical, weight=0.8),  // 4
    (from=VC2, to=VD1, type=chemical, weight=0.4),  // 2
    (from=VC2, to=VD2, type=chemical, weight=0.6),  // 3
    (from=VC2, to=VD4, type=chemical, weight=1.2),  // 6
    (from=VC2, to=VD5, type=chemical, weight=0.8),  // 4
    (from=VC2, to=VD6, type=chemical, weight=0.4),  // 2
    (from=VC3, to=AVBL, type=chemical, weight=0.2),  // 1
    (from=VC3, to=AVJL, type=chemical, weight=0.2),  // 1
    (from=VC3, to=AVL, type=chemical, weight=0.2),  // 1
    (from=VC3, to=DD1, type=chemical, weight=0.2),  // 1
    (from=VC3, to=DD2, type=chemical, weight=0.6),  // 3
    (from=VC3, to=DD3, type=chemical, weight=1),  // 5
    (from=VC3, to=HSNR, type=chemical, weight=0.2),  // 1
    (from=VC3, to=PVNR, type=chemical, weight=0.2),  // 1
    (from=VC3, to=PVPR, type=chemical, weight=0.4),  // 2
    (from=VC3, to=PVQR, type=chemical, weight=0.4),  // 2
    (from=VC3, to=PVT, type=chemical, weight=1),  // 5
    (from=VC3, to=SABVL, type=chemical, weight=0.2),  // 1
    (from=VC3, to=VB2, type=chemical, weight=0.2),  // 1
    (from=VC3, to=VB4, type=chemical, weight=0.2),  // 1
    (from=VC3, to=VC1, type=chemical, weight=1),  // 5
    (from=VC3, to=VC2, type=chemical, weight=0.4),  // 2
    (from=VC3, to=VD1, type=chemical, weight=0.4),  // 2
    (from=VC3, to=VD2, type=chemical, weight=0.2),  // 1
    (from=VC3, to=VD3, type=chemical, weight=0.4),  // 2
    (from=VC3, to=VD4, type=chemical, weight=0.6),  // 3
    (from=VC3, to=VD5, type=chemical, weight=0.6),  // 3
    (from=VC3, to=VD6, type=chemical, weight=1),  // 5
    (from=VC3, to=VD7, type=chemical, weight=1.6),  // 8
    (from=VC4, to=AVBR, type=chemical, weight=0.2),  // 1
    (from=VC4, to=AVHR, type=chemical, weight=0.2),  // 1
    (from=VC4, to=VC3, type=chemical, weight=0.2),  // 1
    (from=VC4, to=VC5, type=chemical, weight=0.4),  // 2
    (from=VC5, to=AVFL, type=chemical, weight=0.4),  // 2
    (from=VC5, to=AVFR, type=chemical, weight=0.2),  // 1
    (from=VC5, to=DVC, type=chemical, weight=0.6),  // 3
    (from=VC5, to=HSNL, type=chemical, weight=0.2),  // 1
    (from=VC5, to=HSNR, type=chemical, weight=0.6),  // 3
    (from=VC5, to=PVR, type=chemical, weight=0.2),  // 1
    (from=VC5, to=PVT, type=chemical, weight=0.2),  // 1
    (from=VC5, to=VC4, type=chemical, weight=0.8),  // 4
    (from=VC5, to=VC5, type=chemical, weight=1.2, self=true),  // 6
    (from=VC6, to=AVG, type=chemical, weight=0.2),  // 1
    (from=VC6, to=AVL, type=chemical, weight=0.4),  // 2
    (from=VC6, to=DD6, type=chemical, weight=0.4),  // 2
    (from=VC6, to=PVNR, type=chemical, weight=0.4),  // 2
    (from=VC6, to=VD11, type=chemical, weight=1),  // 5
    (from=VC6, to=VD12, type=chemical, weight=0.6),  // 3
    (from=VD1, to=DD1, type=chemical, weight=0.4),  // 2
    (from=VD1, to=SAAVL, type=chemical, weight=0.2),  // 1
    (from=VD1, to=VA1, type=chemical, weight=1.6),  // 8
    (from=VD1, to=VB1, type=chemical, weight=1),  // 5
    (from=VD10, to=VA10, type=chemical, weight=0.4),  // 2
    (from=VD10, to=VB9, type=chemical, weight=0.2),  // 1
    (from=VD11, to=AVAR, type=chemical, weight=0.4),  // 2
    (from=VD11, to=DD6, type=chemical, weight=0.4),  // 2
    (from=VD11, to=PVT, type=chemical, weight=0.2),  // 1
    (from=VD11, to=VA11, type=chemical, weight=0.4),  // 2
    (from=VD11, to=VB10, type=chemical, weight=0.2),  // 1
    (from=VD12, to=DD6, type=chemical, weight=0.4),  // 2
    (from=VD12, to=VA11, type=chemical, weight=0.6),  // 3
    (from=VD12, to=VA12, type=chemical, weight=2.6),  // 13
    (from=VD12, to=VB11, type=chemical, weight=0.2),  // 1
    (from=VD13, to=AVAR, type=chemical, weight=0.4),  // 2
    (from=VD13, to=DD6, type=chemical, weight=0.6),  // 3
    (from=VD13, to=PVCR, type=chemical, weight=0.2),  // 1
    (from=VD13, to=PVWL, type=chemical, weight=0.2),  // 1
    (from=VD13, to=VA12, type=chemical, weight=2.2),  // 11
    (from=VD13, to=VD12, type=chemical, weight=0.2),  // 1
    (from=VD2, to=AS1, type=chemical, weight=0.2),  // 1
    (from=VD2, to=AVEL, type=chemical, weight=0.2),  // 1
    (from=VD2, to=DD1, type=chemical, weight=0.2),  // 1
    (from=VD2, to=VA2, type=chemical, weight=2.4),  // 12
    (from=VD2, to=VB2, type=chemical, weight=0.8),  // 4
    (from=VD3, to=DD1, type=chemical, weight=1.2),  // 6
    (from=VD3, to=VA3, type=chemical, weight=0.8),  // 4
    (from=VD3, to=VB2, type=chemical, weight=0.4),  // 2
    (from=VD3, to=VB3, type=chemical, weight=0.2),  // 1
    (from=VD4, to=VA4, type=chemical, weight=0.2),  // 1
    (from=VD4, to=VB3, type=chemical, weight=0.4),  // 2
    (from=VD5, to=AVAR, type=chemical, weight=0.2),  // 1
    (from=VD5, to=SAAVL, type=chemical, weight=0.2),  // 1
    (from=VD5, to=VA5, type=chemical, weight=0.4),  // 2
    (from=VD5, to=VA6, type=chemical, weight=0.2),  // 1
    (from=VD5, to=VB1, type=chemical, weight=0.2),  // 1
    (from=VD5, to=VB4, type=chemical, weight=0.4),  // 2
    (from=VD6, to=AVAL, type=chemical, weight=0.2),  // 1
    (from=VD6, to=PVNR, type=chemical, weight=0.2),  // 1
    (from=VD6, to=VA6, type=chemical, weight=0.6),  // 3
    (from=VD6, to=VB5, type=chemical, weight=0.2),  // 1
    (from=VD7, to=VA7, type=chemical, weight=0.4),  // 2
    (from=VD7, to=VB6, type=chemical, weight=0.4),  // 2
    (from=VD7, to=VB7, type=chemical, weight=0.2),  // 1
    (from=VD8, to=VA8, type=chemical, weight=0.4),  // 2
    (from=VD8, to=VA9, type=chemical, weight=0.2),  // 1
    (from=VD8, to=VB7, type=chemical, weight=0.4),  // 2
    (from=VD9, to=VA9, type=chemical, weight=0.6),  // 3
    (from=VD9, to=VB8, type=chemical, weight=0.4),  // 2
    // Gap junctions, each direction: weight from the junction count.
    (from=ADAL, to=ADAR, type=gap, weight=0.9),  // 3
    (from=ADAL, to=ADFL, type=gap, weight=1.5),  // 5
    (from=ADAL, to=AVDR, type=gap, weight=0.6),  // 2
    (from=ADAL, to=OLQVL, type=gap, weight=1.2),  // 4
    (from=ADAL, to=PVQL, type=gap, weight=1.2),  // 4
    (from=ADAR, to=ADAL, type=gap, weight=0.9),  // 3
    (from=ADAR, to=ADFR, type=gap, weight=1.2),  // 4
    (from=ADAR, to=ASHR, type=gap, weight=0.9),  // 3
    (from=ADAR, to=AVDL, type=gap, weight=0.9),  // 3
    (from=ADAR, to=PVQR, type=gap, weight=0.6),  // 2
    (from=ADEL, to=AINL, type=gap, weight=0.6),  // 2
    (from=ADEL, to=RIGR, type=gap, weight=0.3),  // 1
    (from=ADER, to=AINR, type=gap, weight=1.2),  // 4
    (from=ADER, to=ALNR, type=gap, weight=0.6),  // 2
    (from=ADER, to=AVJR, type=gap, weight=0.3),  // 1
    (from=ADER, to=AVKL, type=gap, weight=1.2),  // 4
    (from=ADER, to=FLPR, type=gap, weight=1.2),  // 4
    (from=ADER, to=PVQR, type=gap, weight=0.6),  // 2
    (from=ADFL, to=ADAL, type=gap, weight=1.5),  // 5
    (from=ADFL, to=AFDL, type=gap, weight=0.9),  // 3
    (from=ADFL, to=AIZL, type=gap, weight=0.3),  // 1
    (from=ADFL, to=ASHL, type=gap, weight=0.3),  // 1
    (from=ADFL, to=AWCL, type=gap, weight=0.3),  // 1
    (from=ADFL, to=RIAL, type=gap, weight=0.3),  // 1
    (from=ADFL, to=RIPL, type=gap, weight=0.6),  // 2
    (from=ADFL, to=URBL, type=gap, weight=0.3),  // 1
    (from=ADFR, to=ADAR, type=gap, weight=1.2),  // 4
    (from=ADFR, to=AFDR, type=gap, weight=1.5),  // 5
    (from=ADFR, to=AIAR, type=gap, weight=1.2),  // 4
    (from=ADFR, to=ASGR, type=gap, weight=0.3),  // 1
    (from=ADFR, to=AWAR, type=gap, weight=0.9),  // 3
    (from=ADFR, to=AWBR, type=gap, weight=0.3),  // 1
    (from=ADFR, to=RIH, type=gap, weight=0.3),  // 1
    (from=ADFR, to=SMBVR, type=gap, weight=0.3),  // 1
    (from=ADFR, to=SMDVR, type=gap, weight=0.6),  // 2
    (from=ADLL, to=ADLR, type=gap, weight=1.8),  // 6
    (from=ADLL, to=AVDR, type=gap, weight=0.6),  // 2
    (from=ADLL, to=AWAL, type=gap, weight=0.3),  // 1
    (from=ADLL, to=RMGL, type=gap, weight=0.9),  // 3
    (from=ADLR, to=ADLL, type=gap, weight=1.8),  // 6
    (from=ADLR, to=ASGR, type=gap, weight=0.3),  // 1
    (from=ADLR, to=ASKR, type=gap, weight=0.3),  // 1
    (from=AFDL, to=ADFL, type=gap, weight=0.9),  // 3
    (from=AFDL, to=AFDR, type=gap, weight=0.3),  // 1
    (from=AFDL, to=AIBL, type=gap, weight=0.6),  // 2
    (from=AFDL, to=AIYL, type=gap, weight=0.6),  // 2
    (from=AFDL, to=ASEL, type=gap, weight=1.8),  // 6
    (from=AFDL, to=AVEL, type=gap, weight=0.3),  // 1
    (from=AFDL, to=URBL, type=gap, weight=2.7),  // 9
    (from=AFDR, to=ADFR, type=gap, weight=1.5),  // 5
    (from=AFDR, to=AFDL, type=gap, weight=0.3),  // 1
    (from=AFDR, to=ASEL, type=gap, weight=0.6),  // 2
    (from=AFDR, to=ASER, type=gap, weight=0.3),  // 1
    (from=AFDR, to=ASHR, type=gap, weight=1.2),  // 4
    (from=AFDR, to=AWCR, type=gap, weight=0.9),  // 3
    (from=AFDR, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=AFDR, to=URBR, type=gap, weight=0.6),  // 2
    (from=AIAL, to=AIAR, type=gap, weight=2.1),  // 7
    (from=AIAL, to=AIBL, type=gap, weight=1.5),  // 5
    (from=AIAL, to=ASIL, type=gap, weight=0.3),  // 1
    (from=AIAL, to=ASIR, type=gap, weight=0.6),  // 2
    (from=AIAL, to=ASJL, type=gap, weight=0.3),  // 1
    (from=AIAL, to=ASKL, type=gap, weight=0.6),  // 2
    (from=AIAL, to=AWBL, type=gap, weight=0.3),  // 1
    (from=AIAL, to=AWCR, type=gap, weight=0.3),  // 1
    (from=AIAR, to=ADFR, type=gap, weight=1.2),  // 4
    (from=AIAR, to=AIAL, type=gap, weight=2.1),  // 7
    (from=AIAR, to=AIAR, type=gap, weight=0.6, self=true),  // 2
    (from=AIAR, to=ASGR, type=gap, weight=0.9),  // 3
    (from=AIAR, to=ASHR, type=gap, weight=0.3),  // 1
    (from=AIAR, to=ASIR, type=gap, weight=0.9),  // 3
    (from=AIAR, to=ASKR, type=gap, weight=0.3),  // 1
    (from=AIAR, to=AWAR, type=gap, weight=0.9),  // 3
    (from=AIAR, to=AWCR, type=gap, weight=0.3),  // 1
    (from=AIBL, to=AFDL, type=gap, weight=0.6),  // 2
    (from=AIBL, to=AIAL, type=gap, weight=1.5),  // 5
    (from=AIBL, to=AIZR, type=gap, weight=1.2),  // 4
    (from=AIBL, to=ASKL, type=gap, weight=0.3),  // 1
    (from=AIBL, to=DVC, type=gap, weight=0.6),  // 2
    (from=AIBL, to=FLPL, type=gap, weight=0.3),  // 1
    (from=AIBL, to=RIGR, type=gap, weight=0.9),  // 3
    (from=AIBL, to=RIMR, type=gap, weight=0.3),  // 1
    (from=AIBL, to=RIS, type=gap, weight=0.3),  // 1
    (from=AIBL, to=RMED, type=gap, weight=0.6),  // 2
    (from=AIBL, to=SDQR, type=gap, weight=0.3),  // 1
    (from=AIBL, to=SIADR, type=gap, weight=0.3),  // 1
    (from=AIBL, to=SMDDR, type=gap, weight=0.3),  // 1
    (from=AIBR, to=AIZL, type=gap, weight=0.9),  // 3
    (from=AIBR, to=ASKR, type=gap, weight=0.9),  // 3
    (from=AIBR, to=DVC, type=gap, weight=2.7),  // 9
    (from=AIBR, to=PVPL, type=gap, weight=0.6),  // 2
    (from=AIBR, to=PVT, type=gap, weight=0.3),  // 1
    (from=AIBR, to=RICR, type=gap, weight=0.3),  // 1
    (from=AIBR, to=RIGL, type=gap, weight=0.9),  // 3
    (from=AIBR, to=RIML, type=gap, weight=0.6),  // 2
    (from=AIBR, to=RIS, type=gap, weight=0.9),  // 3
    (from=AIBR, to=RIVR, type=gap, weight=0.9),  // 3
    (from=AIBR, to=SIAVL, type=gap, weight=0.3),  // 1
    (from=AIBR, to=SMDDL, type=gap, weight=0.6),  // 2
    (from=AIML, to=ASGL, type=gap, weight=0.3),  // 1
    (from=AIML, to=SIBVR, type=gap, weight=0.3),  // 1
    (from=AIMR, to=ASJR, type=gap, weight=0.3),  // 1
    (from=AIMR, to=AVKR, type=gap, weight=0.9),  // 3
    (from=AIMR, to=CEPVR, type=gap, weight=0.3),  // 1
    (from=AIMR, to=SMBVR, type=gap, weight=0.3),  // 1
    (from=AINL, to=ADEL, type=gap, weight=0.6),  // 2
    (from=AINL, to=AINR, type=gap, weight=0.3),  // 1
    (from=AINL, to=ASGR, type=gap, weight=0.3),  // 1
    (from=AINL, to=AUAR, type=gap, weight=0.3),  // 1
    (from=AINR, to=ADER, type=gap, weight=1.2),  // 4
    (from=AINR, to=AINL, type=gap, weight=0.3),  // 1
    (from=AINR, to=ASGL, type=gap, weight=0.3),  // 1
    (from=AINR, to=ASIL, type=gap, weight=0.3),  // 1
    (from=AINR, to=AUAL, type=gap, weight=0.9),  // 3
    (from=AINR, to=BAGL, type=gap, weight=0.9),  // 3
    (from=AINR, to=RIAL, type=gap, weight=0.6),  // 2
    (from=AIYL, to=AFDL, type=gap, weight=0.6),  // 2
    (from=AIYL, to=AIYR, type=gap, weight=1.2),  // 4
    (from=AIYL, to=AVKL, type=gap, weight=0.3),  // 1
    (from=AIYL, to=RIML, type=gap, weight=1.5),  // 5
    (from=AIYR, to=AIYL, type=gap, weight=1.2),  // 4
    (from=AIYR, to=ASIR, type=gap, weight=0.3),  // 1
    (from=AIYR, to=AUAR, type=gap, weight=0.3),  // 1
    (from=AIYR, to=RIMR, type=gap, weight=0.9),  // 3
    (from=AIZL, to=ADFL, type=gap, weight=0.3),  // 1
    (from=AIZL, to=AIBR, type=gap, weight=0.9),  // 3
    (from=AIZL, to=AIZR, type=gap, weight=5.4),  // 18
    (from=AIZL, to=ASGL, type=gap, weight=0.9),  // 3
    (from=AIZL, to=ASHL, type=gap, weight=0.6),  // 2
    (from=AIZL, to=AWAL, type=gap, weight=0.9),  // 3
    (from=AIZL, to=RIGL, type=gap, weight=0.3),  // 1
    (from=AIZL, to=RIH, type=gap, weight=0.3),  // 1
    (from=AIZR, to=AIBL, type=gap, weight=1.2),  // 4
    (from=AIZR, to=AIZL, type=gap, weight=5.4),  // 18
    (from=AIZR, to=ASGR, type=gap, weight=0.3),  // 1
    (from=AIZR, to=ASHR, type=gap, weight=1.8),  // 6
    (from=AIZR, to=AWAR, type=gap, weight=0.9),  // 3
    (from=AIZR, to=SIBVL, type=gap, weight=0.3),  // 1
    (from=ALA, to=ASJL, type=gap, weight=0.6),  // 2
    (from=ALA, to=ASKR, type=gap, weight=0.3),  // 1
    (from=ALA, to=AVAL, type=gap, weight=0.3),  // 1
    (from=ALA, to=AVER, type=gap, weight=0.9),  // 3
    (from=ALA, to=HSNR, type=gap, weight=0.3),  // 1
    (from=ALA, to=RID, type=gap, weight=1.2),  // 4
    (from=ALML, to=AVM, type=gap, weight=2.1),  // 7
    (from=ALML, to=BDUL, type=gap, weight=6),  // 23
    (from=ALML, to=PVR, type=gap, weight=0.9),  // 3
    (from=ALML, to=RMDDR, type=gap, weight=0.6),  // 2
    (from=ALML, to=RMGL, type=gap, weight=0.9),  // 3
    (from=ALML, to=SMBDR, type=gap, weight=0.3),  // 1
    (from=ALMR, to=AVDR, type=gap, weight=1.2),  // 2; tuned x2
    (from=ALMR, to=AVM, type=gap, weight=4.8),  // 16
    (from=ALMR, to=BDUR, type=gap, weight=6),  // 23
    (from=ALMR, to=PVR, type=gap, weight=0.9),  // 3
    (from=ALMR, to=SDQR, type=gap, weight=0.6),  // 2
    (from=ALNL, to=SMBDR, type=gap, weight=0.9),  // 3
    (from=ALNL, to=SMDDR, type=gap, weight=0.6),  // 2
    (from=ALNL, to=SMDVL, type=gap, weight=0.3),  // 1
    (from=ALNR, to=ADER, type=gap, weight=0.6),  // 2
    (from=ALNR, to=PVR, type=gap, weight=4.8),  // 16
    (from=ALNR, to=RMGR, type=gap, weight=0.3),  // 1
    (from=ALNR, to=SMDDL, type=gap, weight=0.3),  // 1
    (from=AQR, to=AVBL, type=gap, weight=0.9),  // 3
    (from=AQR, to=AVKL, type=gap, weight=2.1),  // 7
    (from=AQR, to=AVKR, type=gap, weight=0.6),  // 2
    (from=AQR, to=PVPL, type=gap, weight=6),  // 41
    (from=AQR, to=PVPR, type=gap, weight=6),  // 61
    (from=AQR, to=RIGR, type=gap, weight=0.9),  // 3
    (from=AS1, to=AVEL, type=gap, weight=0.6),  // 2
    (from=AS1, to=AVER, type=gap, weight=0.3),  // 1
    (from=AS1, to=FLPR, type=gap, weight=0.3),  // 1
    (from=AS1, to=VA3, type=gap, weight=0.9),  // 3
    (from=AS1, to=VA6, type=gap, weight=0.9),  // 3
    (from=AS1, to=VD2, type=gap, weight=6),  // 23
    (from=AS10, to=AVAL, type=gap, weight=1.5),  // 5
    (from=AS10, to=AVAR, type=gap, weight=0.6),  // 2
    (from=AS10, to=AVBL, type=gap, weight=0.3),  // 1
    (from=AS10, to=AVHL, type=gap, weight=0.3),  // 1
    (from=AS10, to=AVKL, type=gap, weight=0.3),  // 1
    (from=AS10, to=DA7, type=gap, weight=0.3),  // 1
    (from=AS10, to=DA9, type=gap, weight=0.3),  // 1
    (from=AS10, to=DB7, type=gap, weight=0.3),  // 1
    (from=AS10, to=VA12, type=gap, weight=0.9),  // 3
    (from=AS11, to=AVAR, type=gap, weight=0.9),  // 3
    (from=AS11, to=AVFL, type=gap, weight=0.6),  // 2
    (from=AS11, to=AVG, type=gap, weight=0.3),  // 1
    (from=AS11, to=AVHL, type=gap, weight=0.9),  // 3
    (from=AS11, to=AVHR, type=gap, weight=5.1),  // 17
    (from=AS11, to=AVKL, type=gap, weight=0.3),  // 1
    (from=AS11, to=DA8, type=gap, weight=0.3),  // 1
    (from=AS11, to=DVA, type=gap, weight=0.3),  // 1
    (from=AS11, to=DVB, type=gap, weight=1.2),  // 4
    (from=AS11, to=PDB, type=gap, weight=1.2),  // 4
    (from=AS11, to=PVPL, type=gap, weight=1.8),  // 6
    (from=AS11, to=VA11, type=gap, weight=0.3),  // 1
    (from=AS11, to=VB11, type=gap, weight=0.3),  // 1
    (from=AS2, to=DA2, type=gap, weight=0.6),  // 2
    (from=AS2, to=VA3, type=gap, weight=0.6),  // 2
    (from=AS2, to=VA4, type=gap, weight=2.7),  // 9
    (from=AS3, to=AVAR, type=gap, weight=0.3),  // 1
    (from=AS4, to=DA2, type=gap, weight=0.3),  // 1
    (from=AS4, to=DA3, type=gap, weight=1.2),  // 4
    (from=AS5, to=AVAR, type=gap, weight=0.9),  // 3
    (from=AS5, to=AVBR, type=gap, weight=0.6),  // 2
    (from=AS6, to=AVAR, type=gap, weight=0.6),  // 2
    (from=AS6, to=AVBL, type=gap, weight=0.3),  // 1
    (from=AS6, to=AVBR, type=gap, weight=0.3),  // 1
    (from=AS6, to=DA5, type=gap, weight=1.5),  // 5
    (from=ASEL, to=AFDL, type=gap, weight=1.8),  // 6
    (from=ASEL, to=AFDR, type=gap, weight=0.6),  // 2
    (from=ASEL, to=ASGL, type=gap, weight=0.9),  // 3
    (from=ASEL, to=AWCL, type=gap, weight=0.3),  // 1
    (from=ASEL, to=AWCR, type=gap, weight=0.6),  // 2
    (from=ASER, to=AFDR, type=gap, weight=0.3),  // 1
    (from=ASER, to=ASGR, type=gap, weight=0.9),  // 3
    (from=ASER, to=AWBR, type=gap, weight=0.3),  // 1
    (from=ASER, to=PVQR, type=gap, weight=0.3),  // 1
    (from=ASGL, to=AIML, type=gap, weight=0.3),  // 1
    (from=ASGL, to=AINR, type=gap, weight=0.3),  // 1
    (from=ASGL, to=AIZL, type=gap, weight=0.9),  // 3
    (from=ASGL, to=ASEL, type=gap, weight=0.9),  // 3
    (from=ASGL, to=AWBL, type=gap, weight=0.3),  // 1
    (from=ASGL, to=RIVL, type=gap, weight=0.6),  // 2
    (from=ASGR, to=ADFR, type=gap, weight=0.3),  // 1
    (from=ASGR, to=ADLR, type=gap, weight=0.3),  // 1
    (from=ASGR, to=AIAR, type=gap, weight=0.9),  // 3
    (from=ASGR, to=AINL, type=gap, weight=0.3),  // 1
    (from=ASGR, to=AIZR, type=gap, weight=0.3),  // 1
    (from=ASGR, to=ASER, type=gap, weight=0.9),  // 3
    (from=ASGR, to=ASIR, type=gap, weight=1.2),  // 4
    (from=ASGR, to=AWCR, type=gap, weight=0.6),  // 2
    (from=ASHL, to=ADFL, type=gap, weight=0.3),  // 1
    (from=ASHL, to=AIZL, type=gap, weight=0.6),  // 2
    (from=ASHL, to=ASHR, type=gap, weight=2.1),  // 7
    (from=ASHL, to=ASKL, type=gap, weight=5.4),  // 18
    (from=ASHL, to=RICL, type=gap, weight=1.5),  // 5
    (from=ASHL, to=RMGL, type=gap, weight=0.9),  // 3
    (from=ASHR, to=ADAR, type=gap, weight=0.9),  // 3
    (from=ASHR, to=AFDR, type=gap, weight=1.2),  // 4
    (from=ASHR, to=AIAR, type=gap, weight=0.3),  // 1
    (from=ASHR, to=AIZR, type=gap, weight=1.8),  // 6
    (from=ASHR, to=ASHL, type=gap, weight=2.1),  // 7
    (from=ASHR, to=ASKR, type=gap, weight=0.6),  // 2
    (from=ASHR, to=AVAR, type=gap, weight=0.6),  // 2
    (from=ASHR, to=AVER, type=gap, weight=0.3),  // 1
    (from=ASHR, to=AVHL, type=gap, weight=0.6),  // 2
    (from=ASHR, to=RICR, type=gap, weight=1.2),  // 4
    (from=ASHR, to=RMGR, type=gap, weight=0.9),  // 3
    (from=ASIL, to=AIAL, type=gap, weight=0.3),  // 1
    (from=ASIL, to=AINR, type=gap, weight=0.3),  // 1
    (from=ASIR, to=AIAL, type=gap, weight=0.6),  // 2
    (from=ASIR, to=AIAR, type=gap, weight=0.9),  // 3
    (from=ASIR, to=AIYR, type=gap, weight=0.3),  // 1
    (from=ASIR, to=ASGR, type=gap, weight=1.2),  // 4
    (from=ASJL, to=AIAL, type=gap, weight=0.3),  // 1
    (from=ASJL, to=ALA, type=gap, weight=0.6),  // 2
    (from=ASJL, to=ASJR, type=gap, weight=2.1),  // 7
    (from=ASJL, to=IL2L, type=gap, weight=0.3),  // 1
    (from=ASJL, to=PVQL, type=gap, weight=0.3),  // 1
    (from=ASJL, to=RIVL, type=gap, weight=0.3),  // 1
    (from=ASJR, to=AIMR, type=gap, weight=0.3),  // 1
    (from=ASJR, to=ASJL, type=gap, weight=2.1),  // 7
    (from=ASJR, to=PVQR, type=gap, weight=1.5),  // 5
    (from=ASKL, to=AIAL, type=gap, weight=0.6),  // 2
    (from=ASKL, to=AIBL, type=gap, weight=0.3),  // 1
    (from=ASKL, to=ASHL, type=gap, weight=5.4),  // 18
    (from=ASKL, to=ASKR, type=gap, weight=2.7),  // 9
    (from=ASKL, to=AVHL, type=gap, weight=2.4),  // 8
    (from=ASKL, to=HSNL, type=gap, weight=0.3),  // 1
    (from=ASKL, to=PVQL, type=gap, weight=2.4),  // 8
    (from=ASKR, to=ADLR, type=gap, weight=0.3),  // 1
    (from=ASKR, to=AIAR, type=gap, weight=0.3),  // 1
    (from=ASKR, to=AIBR, type=gap, weight=0.9),  // 3
    (from=ASKR, to=ALA, type=gap, weight=0.3),  // 1
    (from=ASKR, to=ASHR, type=gap, weight=0.6),  // 2
    (from=ASKR, to=ASKL, type=gap, weight=2.7),  // 9
    (from=ASKR, to=ASKR, type=gap, weight=0.6, self=true),  // 2
    (from=ASKR, to=AVHR, type=gap, weight=3),  // 10
    (from=ASKR, to=HSNR, type=gap, weight=0.9),  // 3
    (from=ASKR, to=PVQR, type=gap, weight=6),  // 25
    (from=ASKR, to=RMGR, type=gap, weight=0.3),  // 1
    (from=AUAL, to=AINR, type=gap, weight=0.9),  // 3
    (from=AUAL, to=AUAR, type=gap, weight=0.6),  // 2
    (from=AUAL, to=AWBL, type=gap, weight=8),  // 4; tuned
    (from=AUAL, to=AWCL, type=gap, weight=0.3),  // 1
    (from=AUAL, to=RMDVL, type=gap, weight=0.6),  // 2
    (from=AUAR, to=AINL, type=gap, weight=0.3),  // 1
    (from=AUAR, to=AIYR, type=gap, weight=0.3),  // 1
    (from=AUAR, to=AUAL, type=gap, weight=0.6),  // 2
    (from=AUAR, to=AWBR, type=gap, weight=8),  // 3; tuned
    (from=AUAR, to=URXR, type=gap, weight=0.9),  // 3
    (from=AVAL, to=ALA, type=gap, weight=0.3),  // 1
    (from=AVAL, to=AS10, type=gap, weight=1.5),  // 5
    (from=AVAL, to=AVAR, type=gap, weight=5.4),  // 18
    (from=AVAL, to=AVDL, type=gap, weight=2.1),  // 7
    (from=AVAL, to=AVDR, type=gap, weight=2.7),  // 9
    (from=AVAL, to=AVEL, type=gap, weight=0.6),  // 2
    (from=AVAL, to=AVJL, type=gap, weight=2.1),  // 7
    (from=AVAL, to=AVJR, type=gap, weight=1.2),  // 4
    (from=AVAL, to=DA1, type=gap, weight=0.6),  // 2
    (from=AVAL, to=DA2, type=gap, weight=2.1),  // 7
    (from=AVAL, to=DA3, type=gap, weight=1.8),  // 6
    (from=AVAL, to=DA4, type=gap, weight=0.6),  // 2
    (from=AVAL, to=DA5, type=gap, weight=0.6),  // 2
    (from=AVAL, to=DA6, type=gap, weight=1.2),  // 4
    (from=AVAL, to=DA7, type=gap, weight=3),  // 10
    (from=AVAL, to=DA8, type=gap, weight=2.4),  // 8
    (from=AVAL, to=DA9, type=gap, weight=0.3),  // 1
    (from=AVAL, to=LUAL, type=gap, weight=0.6),  // 2
    (from=AVAL, to=LUAR, type=gap, weight=0.6),  // 2
    (from=AVAL, to=PHCL, type=gap, weight=0.3),  // 1
    (from=AVAL, to=PHCR, type=gap, weight=0.9),  // 3
    (from=AVAL, to=PLML, type=gap, weight=0.6),  // 2
    (from=AVAL, to=PLMR, type=gap, weight=0.3),  // 1
    (from=AVAL, to=PVCL, type=gap, weight=0.375),  // 5; tuned x0.25
    (from=AVAL, to=PVCR, type=gap, weight=1.125),  // 15; tuned x0.25
    (from=AVAL, to=PVDR, type=gap, weight=1.8),  // 6
    (from=AVAL, to=PVNL, type=gap, weight=0.3),  // 1
    (from=AVAL, to=PVPL, type=gap, weight=0.3),  // 1
    (from=AVAL, to=PVPR, type=gap, weight=0.6),  // 2
    (from=AVAL, to=RIMR, type=gap, weight=3.3),  // 11
    (from=AVAL, to=SABD, type=gap, weight=2.1),  // 7
    (from=AVAL, to=SABVR, type=gap, weight=2.4),  // 8
    (from=AVAL, to=URYDL, type=gap, weight=0.6),  // 2
    (from=AVAL, to=URYVR, type=gap, weight=0.6),  // 2
    (from=AVAL, to=VA1, type=gap, weight=1.5),  // 5
    (from=AVAL, to=VA10, type=gap, weight=1.8),  // 6
    (from=AVAL, to=VA11, type=gap, weight=0.6),  // 2
    (from=AVAL, to=VA2, type=gap, weight=3.9),  // 13
    (from=AVAL, to=VA3, type=gap, weight=1.8),  // 6
    (from=AVAL, to=VA4, type=gap, weight=1.8),  // 6
    (from=AVAL, to=VA5, type=gap, weight=1.2),  // 4
    (from=AVAL, to=VA6, type=gap, weight=3.9),  // 13
    (from=AVAL, to=VA7, type=gap, weight=0.6),  // 2
    (from=AVAL, to=VA8, type=gap, weight=0.6),  // 2
    (from=AVAL, to=VA9, type=gap, weight=1.5),  // 5
    (from=AVAL, to=VB11, type=gap, weight=0.6),  // 2
    (from=AVAR, to=AS10, type=gap, weight=0.6),  // 2
    (from=AVAR, to=AS11, type=gap, weight=0.9),  // 3
    (from=AVAR, to=AS3, type=gap, weight=0.3),  // 1
    (from=AVAR, to=AS5, type=gap, weight=0.9),  // 3
    (from=AVAR, to=AS6, type=gap, weight=0.6),  // 2
    (from=AVAR, to=ASHR, type=gap, weight=0.6),  // 2
    (from=AVAR, to=AVAL, type=gap, weight=5.4),  // 18
    (from=AVAR, to=AVBL, type=gap, weight=0.9),  // 3
    (from=AVAR, to=AVDL, type=gap, weight=0.6),  // 2
    (from=AVAR, to=AVDR, type=gap, weight=4.5),  // 15
    (from=AVAR, to=AVER, type=gap, weight=0.6),  // 2
    (from=AVAR, to=AVJR, type=gap, weight=0.9),  // 3
    (from=AVAR, to=DA1, type=gap, weight=2.7),  // 9
    (from=AVAR, to=DA2, type=gap, weight=0.9),  // 3
    (from=AVAR, to=DA3, type=gap, weight=2.1),  // 7
    (from=AVAR, to=DA4, type=gap, weight=0.6),  // 2
    (from=AVAR, to=DA5, type=gap, weight=1.5),  // 5
    (from=AVAR, to=DA6, type=gap, weight=1.2),  // 4
    (from=AVAR, to=DA8, type=gap, weight=1.5),  // 5
    (from=AVAR, to=DA9, type=gap, weight=1.2),  // 4
    (from=AVAR, to=LUAR, type=gap, weight=1.2),  // 4
    (from=AVAR, to=PHBL, type=gap, weight=0.3),  // 1
    (from=AVAR, to=PHCR, type=gap, weight=0.3),  // 1
    (from=AVAR, to=PLML, type=gap, weight=0.9),  // 3
    (from=AVAR, to=PVCL, type=gap, weight=0.75),  // 10; tuned x0.25
    (from=AVAR, to=PVCR, type=gap, weight=1.5),  // 22; tuned x0.25
    (from=AVAR, to=PVDL, type=gap, weight=1.2),  // 4
    (from=AVAR, to=PVT, type=gap, weight=0.6),  // 2
    (from=AVAR, to=PVWR, type=gap, weight=0.6),  // 2
    (from=AVAR, to=RIML, type=gap, weight=2.4),  // 8
    (from=AVAR, to=RIMR, type=gap, weight=0.6),  // 2
    (from=AVAR, to=RMDR, type=gap, weight=0.6),  // 2
    (from=AVAR, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=AVAR, to=SAAVR, type=gap, weight=0.3),  // 1
    (from=AVAR, to=SABVL, type=gap, weight=4.5),  // 15
    (from=AVAR, to=SABVR, type=gap, weight=0.6),  // 2
    (from=AVAR, to=URYDR, type=gap, weight=1.5),  // 5
    (from=AVAR, to=VA1, type=gap, weight=2.1),  // 7
    (from=AVAR, to=VA10, type=gap, weight=1.2),  // 4
    (from=AVAR, to=VA11, type=gap, weight=4.8),  // 16
    (from=AVAR, to=VA12, type=gap, weight=0.9),  // 3
    (from=AVAR, to=VA3, type=gap, weight=0.9),  // 3
    (from=AVAR, to=VA4, type=gap, weight=0.9),  // 3
    (from=AVAR, to=VA5, type=gap, weight=1.5),  // 5
    (from=AVAR, to=VA7, type=gap, weight=1.5),  // 5
    (from=AVAR, to=VA8, type=gap, weight=0.6),  // 2
    (from=AVAR, to=VA9, type=gap, weight=1.2),  // 4
    (from=AVAR, to=VD11, type=gap, weight=0.3),  // 1
    (from=AVBL, to=AQR, type=gap, weight=0.9),  // 3
    (from=AVBL, to=AS10, type=gap, weight=0.3),  // 1
    (from=AVBL, to=AS6, type=gap, weight=0.3),  // 1
    (from=AVBL, to=AVAR, type=gap, weight=0.9),  // 3
    (from=AVBL, to=AVBR, type=gap, weight=5.1),  // 17
    (from=AVBL, to=DB2, type=gap, weight=1.2),  // 4
    (from=AVBL, to=DB3, type=gap, weight=2.7),  // 9
    (from=AVBL, to=DB4, type=gap, weight=1.2),  // 4
    (from=AVBL, to=DB5, type=gap, weight=0.9),  // 3
    (from=AVBL, to=DB6, type=gap, weight=1.2),  // 4
    (from=AVBL, to=DB7, type=gap, weight=3.9),  // 13
    (from=AVBL, to=DVA, type=gap, weight=3.3),  // 11
    (from=AVBL, to=PVNR, type=gap, weight=1.5),  // 5
    (from=AVBL, to=RIBL, type=gap, weight=1.8),  // 6
    (from=AVBL, to=RIBR, type=gap, weight=0.6),  // 2
    (from=AVBL, to=RID, type=gap, weight=0.6),  // 2
    (from=AVBL, to=SDQR, type=gap, weight=0.3),  // 1
    (from=AVBL, to=SIBVL, type=gap, weight=0.6),  // 2
    (from=AVBL, to=VA11, type=gap, weight=0.3),  // 1
    (from=AVBL, to=VB1, type=gap, weight=0.3),  // 1
    (from=AVBL, to=VB10, type=gap, weight=1.2),  // 4
    (from=AVBL, to=VB11, type=gap, weight=1.5),  // 5
    (from=AVBL, to=VB2, type=gap, weight=4.2),  // 14
    (from=AVBL, to=VB4, type=gap, weight=0.9),  // 3
    (from=AVBL, to=VB5, type=gap, weight=0.9),  // 3
    (from=AVBL, to=VB6, type=gap, weight=0.9),  // 3
    (from=AVBL, to=VB7, type=gap, weight=1.2),  // 4
    (from=AVBL, to=VB8, type=gap, weight=1.2),  // 4
    (from=AVBL, to=VB9, type=gap, weight=0.9),  // 3
    (from=AVBR, to=AS5, type=gap, weight=0.6),  // 2
    (from=AVBR, to=AS6, type=gap, weight=0.3),  // 1
    (from=AVBR, to=AVBL, type=gap, weight=5.1),  // 17
    (from=AVBR, to=AVJR, type=gap, weight=0.9),  // 3
    (from=AVBR, to=DB1, type=gap, weight=4.5),  // 15
    (from=AVBR, to=DB2, type=gap, weight=0.9),  // 3
    (from=AVBR, to=DB3, type=gap, weight=0.6),  // 2
    (from=AVBR, to=DB4, type=gap, weight=1.5),  // 5
    (from=AVBR, to=DB5, type=gap, weight=1.2),  // 4
    (from=AVBR, to=DB6, type=gap, weight=0.9),  // 3
    (from=AVBR, to=DB7, type=gap, weight=0.9),  // 3
    (from=AVBR, to=DVA, type=gap, weight=0.9),  // 3
    (from=AVBR, to=PVNL, type=gap, weight=2.1),  // 7
    (from=AVBR, to=PVNR, type=gap, weight=0.6),  // 2
    (from=AVBR, to=PVPR, type=gap, weight=0.3),  // 1
    (from=AVBR, to=RIBL, type=gap, weight=0.9),  // 3
    (from=AVBR, to=RIBR, type=gap, weight=0.9),  // 3
    (from=AVBR, to=RID, type=gap, weight=2.1),  // 7
    (from=AVBR, to=SIBDL, type=gap, weight=0.6),  // 2
    (from=AVBR, to=VA11, type=gap, weight=0.9),  // 3
    (from=AVBR, to=VB10, type=gap, weight=0.9),  // 3
    (from=AVBR, to=VB11, type=gap, weight=1.8),  // 6
    (from=AVBR, to=VB2, type=gap, weight=1.8),  // 6
    (from=AVBR, to=VB3, type=gap, weight=2.1),  // 7
    (from=AVBR, to=VB4, type=gap, weight=1.5),  // 5
    (from=AVBR, to=VB5, type=gap, weight=0.9),  // 3
    (from=AVBR, to=VB6, type=gap, weight=1.2),  // 4
    (from=AVBR, to=VB7, type=gap, weight=0.9),  // 3
    (from=AVBR, to=VB8, type=gap, weight=0.9),  // 3
    (from=AVBR, to=VB9, type=gap, weight=1.2),  // 4
    (from=AVDL, to=ADAR, type=gap, weight=0.9),  // 3
    (from=AVDL, to=AVAL, type=gap, weight=2.1),  // 7
    (from=AVDL, to=AVAR, type=gap, weight=0.6),  // 2
    (from=AVDL, to=AVDR, type=gap, weight=1.8),  // 6
    (from=AVDL, to=AVHL, type=gap, weight=0.6),  // 2
    (from=AVDL, to=AVJR, type=gap, weight=0.3),  // 1
    (from=AVDL, to=AVM, type=gap, weight=4.8),  // 8; tuned x2
    (from=AVDL, to=FLPL, type=gap, weight=1.5),  // 5
    (from=AVDL, to=FLPR, type=gap, weight=2.7),  // 9
    (from=AVDL, to=PLML, type=gap, weight=0.9),  // 3
    (from=AVDL, to=PQR, type=gap, weight=0.6),  // 2
    (from=AVDL, to=PVNR, type=gap, weight=0.3),  // 1
    (from=AVDL, to=PVT, type=gap, weight=0.3),  // 1
    (from=AVDL, to=RIFL, type=gap, weight=0.3),  // 1
    (from=AVDL, to=VA10, type=gap, weight=0.3),  // 1
    (from=AVDR, to=ADAL, type=gap, weight=0.6),  // 2
    (from=AVDR, to=ADLL, type=gap, weight=0.6),  // 2
    (from=AVDR, to=ALMR, type=gap, weight=1.2),  // 2; tuned x2
    (from=AVDR, to=AVAL, type=gap, weight=2.7),  // 9
    (from=AVDR, to=AVAR, type=gap, weight=4.5),  // 15
    (from=AVDR, to=AVDL, type=gap, weight=1.8),  // 6
    (from=AVDR, to=AVJL, type=gap, weight=1.8),  // 6
    (from=AVDR, to=FLPR, type=gap, weight=0.6),  // 2
    (from=AVDR, to=PLML, type=gap, weight=0.6),  // 2
    (from=AVDR, to=PQR, type=gap, weight=0.9),  // 3
    (from=AVDR, to=PVCR, type=gap, weight=0.6),  // 2
    (from=AVDR, to=PVNL, type=gap, weight=0.3),  // 1
    (from=AVDR, to=PVNR, type=gap, weight=0.3),  // 1
    (from=AVDR, to=PVWR, type=gap, weight=0.3),  // 1
    (from=AVDR, to=SIADL, type=gap, weight=0.3),  // 1
    (from=AVEL, to=AFDL, type=gap, weight=0.3),  // 1
    (from=AVEL, to=AS1, type=gap, weight=0.6),  // 2
    (from=AVEL, to=AVAL, type=gap, weight=0.6),  // 2
    (from=AVEL, to=AVER, type=gap, weight=1.5),  // 5
    (from=AVEL, to=AVL, type=gap, weight=0.3),  // 1
    (from=AVEL, to=BAGR, type=gap, weight=0.3),  // 1
    (from=AVEL, to=PVPR, type=gap, weight=0.3),  // 1
    (from=AVEL, to=RIML, type=gap, weight=3),  // 10
    (from=AVEL, to=RIMR, type=gap, weight=2.1),  // 7
    (from=AVEL, to=RIS, type=gap, weight=0.9),  // 3
    (from=AVEL, to=RMDVR, type=gap, weight=0.6),  // 2
    (from=AVEL, to=RMEV, type=gap, weight=0.3),  // 1
    (from=AVEL, to=RMGL, type=gap, weight=0.6),  // 2
    (from=AVEL, to=SMDVR, type=gap, weight=0.3),  // 1
    (from=AVER, to=ALA, type=gap, weight=0.9),  // 3
    (from=AVER, to=AS1, type=gap, weight=0.3),  // 1
    (from=AVER, to=ASHR, type=gap, weight=0.3),  // 1
    (from=AVER, to=AVAR, type=gap, weight=0.6),  // 2
    (from=AVER, to=AVEL, type=gap, weight=1.5),  // 5
    (from=AVER, to=AVKR, type=gap, weight=0.3),  // 1
    (from=AVER, to=DA1, type=gap, weight=0.3),  // 1
    (from=AVER, to=RIFL, type=gap, weight=0.3),  // 1
    (from=AVER, to=RIML, type=gap, weight=2.7),  // 9
    (from=AVER, to=RIMR, type=gap, weight=3.3),  // 11
    (from=AVER, to=RMDDL, type=gap, weight=0.6),  // 2
    (from=AVER, to=RMDR, type=gap, weight=1.5),  // 5
    (from=AVER, to=RMDVL, type=gap, weight=0.3),  // 1
    (from=AVER, to=RMDVR, type=gap, weight=2.1),  // 7
    (from=AVER, to=RMEV, type=gap, weight=0.3),  // 1
    (from=AVER, to=SMDDR, type=gap, weight=0.3),  // 1
    (from=AVFL, to=AS11, type=gap, weight=0.6),  // 2
    (from=AVFL, to=AVFR, type=gap, weight=6),  // 31
    (from=AVFL, to=AVG, type=gap, weight=0.3),  // 1
    (from=AVFL, to=AVHL, type=gap, weight=1.2),  // 4
    (from=AVFL, to=AVHR, type=gap, weight=1.5),  // 5
    (from=AVFL, to=PVCL, type=gap, weight=0.3),  // 1
    (from=AVFL, to=PVNR, type=gap, weight=0.3),  // 1
    (from=AVFL, to=PVPL, type=gap, weight=0.6),  // 2
    (from=AVFL, to=PVPR, type=gap, weight=0.3),  // 1
    (from=AVFL, to=PVQR, type=gap, weight=1.5),  // 5
    (from=AVFL, to=VA11, type=gap, weight=0.3),  // 1
    (from=AVFL, to=VC5, type=gap, weight=0.3),  // 1
    (from=AVFL, to=VD12, type=gap, weight=0.9),  // 3
    (from=AVFR, to=AVFL, type=gap, weight=6),  // 31
    (from=AVFR, to=AVG, type=gap, weight=0.3),  // 1
    (from=AVFR, to=AVHL, type=gap, weight=3.3),  // 11
    (from=AVFR, to=AVHR, type=gap, weight=2.1),  // 7
    (from=AVFR, to=PVPL, type=gap, weight=0.9),  // 3
    (from=AVFR, to=PVQL, type=gap, weight=0.6),  // 2
    (from=AVFR, to=PVQR, type=gap, weight=0.6),  // 2
    (from=AVFR, to=RMGL, type=gap, weight=0.3),  // 1
    (from=AVFR, to=VB1, type=gap, weight=0.3),  // 1
    (from=AVG, to=AS11, type=gap, weight=0.3),  // 1
    (from=AVG, to=AVFL, type=gap, weight=0.3),  // 1
    (from=AVG, to=AVFR, type=gap, weight=0.3),  // 1
    (from=AVG, to=AVHR, type=gap, weight=1.2),  // 4
    (from=AVG, to=AVJR, type=gap, weight=0.3),  // 1
    (from=AVG, to=AVL, type=gap, weight=1.2),  // 4
    (from=AVG, to=DD6, type=gap, weight=0.3),  // 1
    (from=AVG, to=DVC, type=gap, weight=3.6),  // 12
    (from=AVG, to=PHAL, type=gap, weight=0.9),  // 3
    (from=AVG, to=PHAR, type=gap, weight=0.6),  // 2
    (from=AVG, to=PHCR, type=gap, weight=0.3),  // 1
    (from=AVG, to=PVDL, type=gap, weight=0.3),  // 1
    (from=AVG, to=PVPL, type=gap, weight=0.9),  // 3
    (from=AVG, to=PVPR, type=gap, weight=0.6),  // 2
    (from=AVG, to=PVQL, type=gap, weight=0.3),  // 1
    (from=AVG, to=PVT, type=gap, weight=1.2),  // 4
    (from=AVG, to=RIFR, type=gap, weight=0.9),  // 3
    (from=AVHL, to=AS10, type=gap, weight=0.3),  // 1
    (from=AVHL, to=AS11, type=gap, weight=0.9),  // 3
    (from=AVHL, to=ASHR, type=gap, weight=0.6),  // 2
    (from=AVHL, to=ASKL, type=gap, weight=2.4),  // 8
    (from=AVHL, to=AVDL, type=gap, weight=0.6),  // 2
    (from=AVHL, to=AVFL, type=gap, weight=1.2),  // 4
    (from=AVHL, to=AVFR, type=gap, weight=3.3),  // 11
    (from=AVHL, to=AVHR, type=gap, weight=4.5),  // 15
    (from=AVHL, to=AVJR, type=gap, weight=1.8),  // 6
    (from=AVHL, to=DB7, type=gap, weight=0.9),  // 3
    (from=AVHL, to=DVB, type=gap, weight=0.3),  // 1
    (from=AVHL, to=LUAL, type=gap, weight=0.3),  // 1
    (from=AVHL, to=PHAL, type=gap, weight=0.3),  // 1
    (from=AVHL, to=PHBL, type=gap, weight=0.3),  // 1
    (from=AVHL, to=PHBR, type=gap, weight=3),  // 10
    (from=AVHL, to=PHCR, type=gap, weight=0.6),  // 2
    (from=AVHL, to=PVNL, type=gap, weight=0.3),  // 1
    (from=AVHL, to=PVNR, type=gap, weight=0.3),  // 1
    (from=AVHL, to=PVPL, type=gap, weight=0.6),  // 2
    (from=AVHL, to=PVPR, type=gap, weight=1.8),  // 6
    (from=AVHL, to=VD12, type=gap, weight=2.4),  // 8
    (from=AVHR, to=AS11, type=gap, weight=5.1),  // 17
    (from=AVHR, to=ASKR, type=gap, weight=3),  // 10
    (from=AVHR, to=AVFL, type=gap, weight=1.5),  // 5
    (from=AVHR, to=AVFR, type=gap, weight=2.1),  // 7
    (from=AVHR, to=AVG, type=gap, weight=1.2),  // 4
    (from=AVHR, to=AVHL, type=gap, weight=4.5),  // 15
    (from=AVHR, to=AVJL, type=gap, weight=0.9),  // 3
    (from=AVHR, to=AVJR, type=gap, weight=0.6),  // 2
    (from=AVHR, to=AVL, type=gap, weight=0.6),  // 2
    (from=AVHR, to=DA8, type=gap, weight=1.5),  // 5
    (from=AVHR, to=DD6, type=gap, weight=0.3),  // 1
    (from=AVHR, to=DVC, type=gap, weight=1.2),  // 4
    (from=AVHR, to=PHAR, type=gap, weight=0.6),  // 2
    (from=AVHR, to=PHBL, type=gap, weight=0.6),  // 2
    (from=AVHR, to=PHBR, type=gap, weight=0.6),  // 2
    (from=AVHR, to=PVNL, type=gap, weight=0.3),  // 1
    (from=AVHR, to=PVNR, type=gap, weight=0.3),  // 1
    (from=AVHR, to=PVPL, type=gap, weight=1.2),  // 4
    (from=AVHR, to=PVPR, type=gap, weight=0.9),  // 3
    (from=AVHR, to=PVQL, type=gap, weight=0.9),  // 3
    (from=AVHR, to=PVQR, type=gap, weight=0.6),  // 2
    (from=AVHR, to=PVT, type=gap, weight=0.6),  // 2
    (from=AVHR, to=SIAVL, type=gap, weight=0.3),  // 1
    (from=AVHR, to=VA11, type=gap, weight=0.3),  // 1
    (from=AVHR, to=VD12, type=gap, weight=3.9),  // 13
    (from=AVJL, to=AVAL, type=gap, weight=2.1),  // 7
    (from=AVJL, to=AVDR, type=gap, weight=1.8),  // 6
    (from=AVJL, to=AVHR, type=gap, weight=0.9),  // 3
    (from=AVJL, to=AVJR, type=gap, weight=3),  // 10
    (from=AVJL, to=LUAL, type=gap, weight=1.5),  // 5
    (from=AVJL, to=LUAR, type=gap, weight=0.3),  // 1
    (from=AVJL, to=PDB, type=gap, weight=0.6),  // 2
    (from=AVJL, to=PQR, type=gap, weight=1.5),  // 5
    (from=AVJL, to=PVCL, type=gap, weight=0.9),  // 3
    (from=AVJL, to=PVCR, type=gap, weight=5.7),  // 19
    (from=AVJL, to=PVNL, type=gap, weight=1.5),  // 5
    (from=AVJL, to=PVNR, type=gap, weight=0.6),  // 2
    (from=AVJL, to=PVWL, type=gap, weight=0.9),  // 3
    (from=AVJL, to=PVWR, type=gap, weight=1.5),  // 5
    (from=AVJL, to=RIFR, type=gap, weight=0.3),  // 1
    (from=AVJL, to=RIS, type=gap, weight=4.5),  // 15
    (from=AVJR, to=ADER, type=gap, weight=0.3),  // 1
    (from=AVJR, to=AVAL, type=gap, weight=1.2),  // 4
    (from=AVJR, to=AVAR, type=gap, weight=0.9),  // 3
    (from=AVJR, to=AVBR, type=gap, weight=0.9),  // 3
    (from=AVJR, to=AVDL, type=gap, weight=0.3),  // 1
    (from=AVJR, to=AVG, type=gap, weight=0.3),  // 1
    (from=AVJR, to=AVHL, type=gap, weight=1.8),  // 6
    (from=AVJR, to=AVHR, type=gap, weight=0.6),  // 2
    (from=AVJR, to=AVJL, type=gap, weight=3),  // 10
    (from=AVJR, to=LUAR, type=gap, weight=0.3),  // 1
    (from=AVJR, to=PHBL, type=gap, weight=0.3),  // 1
    (from=AVJR, to=PHCR, type=gap, weight=0.3),  // 1
    (from=AVJR, to=PQR, type=gap, weight=0.6),  // 2
    (from=AVJR, to=PVCL, type=gap, weight=0.9),  // 3
    (from=AVJR, to=PVCR, type=gap, weight=0.3),  // 1
    (from=AVJR, to=PVNR, type=gap, weight=1.5),  // 5
    (from=AVJR, to=PVT, type=gap, weight=0.3),  // 1
    (from=AVJR, to=PVWR, type=gap, weight=0.3),  // 1
    (from=AVJR, to=VA11, type=gap, weight=0.6),  // 2
    (from=AVKL, to=ADER, type=gap, weight=1.2),  // 4
    (from=AVKL, to=AIYL, type=gap, weight=0.3),  // 1
    (from=AVKL, to=AQR, type=gap, weight=2.1),  // 7
    (from=AVKL, to=AS10, type=gap, weight=0.3),  // 1
    (from=AVKL, to=AS11, type=gap, weight=0.3),  // 1
    (from=AVKL, to=AVKR, type=gap, weight=2.7),  // 9
    (from=AVKL, to=AVL, type=gap, weight=0.9),  // 3
    (from=AVKL, to=DVA, type=gap, weight=5.4),  // 18
    (from=AVKL, to=PDEL, type=gap, weight=0.6),  // 2
    (from=AVKL, to=PDER, type=gap, weight=0.3),  // 1
    (from=AVKL, to=PVM, type=gap, weight=0.3),  // 1
    (from=AVKL, to=PVPL, type=gap, weight=0.9),  // 3
    (from=AVKL, to=PVPR, type=gap, weight=1.8),  // 6
    (from=AVKL, to=PVT, type=gap, weight=1.5),  // 5
    (from=AVKL, to=RIGL, type=gap, weight=0.6),  // 2
    (from=AVKL, to=RIGR, type=gap, weight=0.3),  // 1
    (from=AVKL, to=SMBDL, type=gap, weight=0.6),  // 2
    (from=AVKL, to=SMBDR, type=gap, weight=0.6),  // 2
    (from=AVKL, to=SMBVL, type=gap, weight=1.8),  // 6
    (from=AVKL, to=SMBVR, type=gap, weight=0.6),  // 2
    (from=AVKL, to=VB10, type=gap, weight=0.3),  // 1
    (from=AVKR, to=AIMR, type=gap, weight=0.9),  // 3
    (from=AVKR, to=AQR, type=gap, weight=0.6),  // 2
    (from=AVKR, to=AVER, type=gap, weight=0.3),  // 1
    (from=AVKR, to=AVKL, type=gap, weight=2.7),  // 9
    (from=AVKR, to=PDEL, type=gap, weight=0.3),  // 1
    (from=AVKR, to=PVPL, type=gap, weight=6),  // 22
    (from=AVKR, to=PVQL, type=gap, weight=0.6),  // 2
    (from=AVKR, to=PVT, type=gap, weight=0.3),  // 1
    (from=AVKR, to=RICL, type=gap, weight=1.2),  // 4
    (from=AVKR, to=RIGR, type=gap, weight=0.6),  // 2
    (from=AVKR, to=RIMR, type=gap, weight=0.3),  // 1
    (from=AVKR, to=SMBDL, type=gap, weight=0.3),  // 1
    (from=AVKR, to=SMBDR, type=gap, weight=2.7),  // 9
    (from=AVKR, to=SMBVR, type=gap, weight=1.8),  // 6
    (from=AVL, to=AVEL, type=gap, weight=0.3),  // 1
    (from=AVL, to=AVG, type=gap, weight=1.2),  // 4
    (from=AVL, to=AVHR, type=gap, weight=0.6),  // 2
    (from=AVL, to=AVKL, type=gap, weight=0.9),  // 3
    (from=AVL, to=DA9, type=gap, weight=1.2),  // 4
    (from=AVL, to=DD6, type=gap, weight=6),  // 28
    (from=AVL, to=DVB, type=gap, weight=4.2),  // 14
    (from=AVL, to=DVC, type=gap, weight=6),  // 22
    (from=AVL, to=PDA, type=gap, weight=0.9),  // 3
    (from=AVL, to=PVNR, type=gap, weight=0.6),  // 2
    (from=AVL, to=PVPL, type=gap, weight=0.3),  // 1
    (from=AVL, to=PVPR, type=gap, weight=2.4),  // 8
    (from=AVL, to=PVT, type=gap, weight=1.8),  // 6
    (from=AVL, to=PVWR, type=gap, weight=0.9),  // 3
    (from=AVL, to=VC6, type=gap, weight=0.6),  // 2
    (from=AVL, to=VD11, type=gap, weight=0.3),  // 1
    (from=AVL, to=VD12, type=gap, weight=0.6),  // 2
    (from=AVL, to=VD13, type=gap, weight=1.5),  // 5
    (from=AVM, to=ALML, type=gap, weight=2.1),  // 7
    (from=AVM, to=ALMR, type=gap, weight=4.8),  // 16
    (from=AVM, to=AVDL, type=gap, weight=4.8),  // 8; tuned x2
    (from=AVM, to=PVR, type=gap, weight=1.2),  // 4
    (from=AWAL, to=ADLL, type=gap, weight=0.3),  // 1
    (from=AWAL, to=AIZL, type=gap, weight=0.9),  // 3
    (from=AWAL, to=AWAR, type=gap, weight=0.6),  // 2
    (from=AWAR, to=ADFR, type=gap, weight=0.9),  // 3
    (from=AWAR, to=AIAR, type=gap, weight=0.9),  // 3
    (from=AWAR, to=AIZR, type=gap, weight=0.9),  // 3
    (from=AWAR, to=AWAL, type=gap, weight=0.6),  // 2
    (from=AWBL, to=AIAL, type=gap, weight=0.3),  // 1
    (from=AWBL, to=ASGL, type=gap, weight=0.3),  // 1
    (from=AWBL, to=AUAL, type=gap, weight=8),  // 4; tuned
    (from=AWBL, to=AWBR, type=gap, weight=0.9),  // 3
    (from=AWBL, to=RMGL, type=gap, weight=8),  // 1; tuned
    (from=AWBR, to=ADFR, type=gap, weight=0.3),  // 1
    (from=AWBR, to=ASER, type=gap, weight=0.3),  // 1
    (from=AWBR, to=AUAR, type=gap, weight=8),  // 3; tuned
    (from=AWBR, to=AWBL, type=gap, weight=0.9),  // 3
    (from=AWBR, to=RICL, type=gap, weight=1.2),  // 4
    (from=AWBR, to=RMGR, type=gap, weight=8),  // 1; tuned
    (from=AWCL, to=ADFL, type=gap, weight=0.3),  // 1
    (from=AWCL, to=ASEL, type=gap, weight=0.3),  // 1
    (from=AWCL, to=AUAL, type=gap, weight=0.3),  // 1
    (from=AWCR, to=AFDR, type=gap, weight=0.9),  // 3
    (from=AWCR, to=AIAL, type=gap, weight=0.3),  // 1
    (from=AWCR, to=AIAR, type=gap, weight=0.3),  // 1
    (from=AWCR, to=ASEL, type=gap, weight=0.6),  // 2
    (from=AWCR, to=ASGR, type=gap, weight=0.6),  // 2
    (from=BAGL, to=AINR, type=gap, weight=0.9),  // 3
    (from=BAGL, to=BAGR, type=gap, weight=0.3),  // 1
    (from=BAGL, to=RIGL, type=gap, weight=0.3),  // 1
    (from=BAGL, to=RIGR, type=gap, weight=0.6),  // 2
    (from=BAGL, to=RIR, type=gap, weight=1.2),  // 4
    (from=BAGR, to=AVEL, type=gap, weight=0.3),  // 1
    (from=BAGR, to=BAGL, type=gap, weight=0.3),  // 1
    (from=BAGR, to=RIR, type=gap, weight=1.5),  // 5
    (from=BDUL, to=ALML, type=gap, weight=6),  // 23
    (from=BDUL, to=PVNL, type=gap, weight=0.3),  // 1
    (from=BDUR, to=ALMR, type=gap, weight=6),  // 23
    (from=BDUR, to=HSNR, type=gap, weight=0.3),  // 1
    (from=BDUR, to=PVR, type=gap, weight=0.9),  // 3
    (from=CEPDL, to=OLQDL, type=gap, weight=0.6),  // 2
    (from=CEPDR, to=OLQDR, type=gap, weight=2.4),  // 8
    (from=CEPVL, to=OLQVL, type=gap, weight=1.2),  // 4
    (from=CEPVL, to=RIH, type=gap, weight=0.3),  // 1
    (from=CEPVL, to=URAVL, type=gap, weight=0.9),  // 3
    (from=CEPVR, to=AIMR, type=gap, weight=0.3),  // 1
    (from=CEPVR, to=IL2VR, type=gap, weight=0.3),  // 1
    (from=CEPVR, to=OLQVR, type=gap, weight=0.3),  // 1
    (from=DA1, to=AVAL, type=gap, weight=0.6),  // 2
    (from=DA1, to=AVAR, type=gap, weight=2.7),  // 9
    (from=DA1, to=AVER, type=gap, weight=0.3),  // 1
    (from=DA1, to=DA2, type=gap, weight=0.3),  // 1
    (from=DA1, to=FLPR, type=gap, weight=1.5),  // 5
    (from=DA2, to=AS2, type=gap, weight=0.6),  // 2
    (from=DA2, to=AS4, type=gap, weight=0.3),  // 1
    (from=DA2, to=AVAL, type=gap, weight=2.1),  // 7
    (from=DA2, to=AVAR, type=gap, weight=0.9),  // 3
    (from=DA2, to=DA1, type=gap, weight=0.3),  // 1
    (from=DA2, to=DA5, type=gap, weight=0.3),  // 1
    (from=DA2, to=FLPR, type=gap, weight=1.8),  // 6
    (from=DA2, to=VA1, type=gap, weight=2.7),  // 9
    (from=DA2, to=VA6, type=gap, weight=0.9),  // 3
    (from=DA3, to=AS4, type=gap, weight=1.2),  // 4
    (from=DA3, to=AVAL, type=gap, weight=1.8),  // 6
    (from=DA3, to=AVAR, type=gap, weight=2.1),  // 7
    (from=DA3, to=DA4, type=gap, weight=0.3),  // 1
    (from=DA3, to=DA5, type=gap, weight=0.3),  // 1
    (from=DA3, to=FLPR, type=gap, weight=4.8),  // 16
    (from=DA3, to=VA2, type=gap, weight=0.3),  // 1
    (from=DA3, to=VA6, type=gap, weight=0.3),  // 1
    (from=DA4, to=AVAL, type=gap, weight=0.6),  // 2
    (from=DA4, to=AVAR, type=gap, weight=0.6),  // 2
    (from=DA4, to=DA3, type=gap, weight=0.3),  // 1
    (from=DA4, to=PVCL, type=gap, weight=0.075),  // 1; tuned x0.25
    (from=DA4, to=VA3, type=gap, weight=0.3),  // 1
    (from=DA5, to=AS6, type=gap, weight=1.5),  // 5
    (from=DA5, to=AVAL, type=gap, weight=0.6),  // 2
    (from=DA5, to=AVAR, type=gap, weight=1.5),  // 5
    (from=DA5, to=DA2, type=gap, weight=0.3),  // 1
    (from=DA5, to=DA3, type=gap, weight=0.3),  // 1
    (from=DA6, to=AVAL, type=gap, weight=1.2),  // 4
    (from=DA6, to=AVAR, type=gap, weight=1.2),  // 4
    (from=DA7, to=AS10, type=gap, weight=0.3),  // 1
    (from=DA7, to=AVAL, type=gap, weight=3),  // 10
    (from=DA7, to=DA8, type=gap, weight=0.3),  // 1
    (from=DA7, to=PVCL, type=gap, weight=0.075),  // 1; tuned x0.25
    (from=DA7, to=PVCR, type=gap, weight=0.225),  // 3; tuned x0.25
    (from=DA7, to=PVQR, type=gap, weight=0.3),  // 1
    (from=DA7, to=VD11, type=gap, weight=0.6),  // 2
    (from=DA8, to=AS11, type=gap, weight=0.3),  // 1
    (from=DA8, to=AVAL, type=gap, weight=2.4),  // 8
    (from=DA8, to=AVAR, type=gap, weight=1.5),  // 5
    (from=DA8, to=AVHR, type=gap, weight=1.5),  // 5
    (from=DA8, to=DA7, type=gap, weight=0.3),  // 1
    (from=DA8, to=DA9, type=gap, weight=4.5),  // 15
    (from=DA8, to=DD6, type=gap, weight=0.6),  // 2
    (from=DA8, to=DVB, type=gap, weight=1.5),  // 5
    (from=DA8, to=PDA, type=gap, weight=0.3),  // 1
    (from=DA8, to=PHCL, type=gap, weight=0.6),  // 2
    (from=DA8, to=PVCL, type=gap, weight=1.275),  // 17; tuned x0.25
    (from=DA8, to=PVCR, type=gap, weight=0.075),  // 1; tuned x0.25
    (from=DA8, to=PVWL, type=gap, weight=0.3),  // 1
    (from=DA8, to=VA10, type=gap, weight=0.6),  // 2
    (from=DA8, to=VA12, type=gap, weight=1.8),  // 6
    (from=DA9, to=AS10, type=gap, weight=0.3),  // 1
    (from=DA9, to=AVAL, type=gap, weight=0.3),  // 1
    (from=DA9, to=AVAR, type=gap, weight=1.2),  // 4
    (from=DA9, to=AVL, type=gap, weight=1.2),  // 4
    (from=DA9, to=DA8, type=gap, weight=4.5),  // 15
    (from=DA9, to=DVA, type=gap, weight=0.9),  // 3
    (from=DA9, to=PDA, type=gap, weight=2.7),  // 9
    (from=DA9, to=PHCR, type=gap, weight=2.1),  // 7
    (from=DA9, to=PVCR, type=gap, weight=0.225),  // 3; tuned x0.25
    (from=DA9, to=PVR, type=gap, weight=4.5),  // 15
    (from=DA9, to=VA10, type=gap, weight=0.3),  // 1
    (from=DA9, to=VA11, type=gap, weight=0.9),  // 3
    (from=DA9, to=VA12, type=gap, weight=0.3),  // 1
    (from=DA9, to=VB11, type=gap, weight=0.3),  // 1
    (from=DA9, to=VD13, type=gap, weight=0.6),  // 2
    (from=DB1, to=AVBR, type=gap, weight=4.5),  // 15
    (from=DB1, to=DB2, type=gap, weight=1.5),  // 5
    (from=DB1, to=DVA, type=gap, weight=0.9),  // 3
    (from=DB1, to=RID, type=gap, weight=0.6),  // 2
    (from=DB1, to=VB3, type=gap, weight=1.5),  // 5
    (from=DB2, to=AVBL, type=gap, weight=1.2),  // 4
    (from=DB2, to=AVBR, type=gap, weight=0.9),  // 3
    (from=DB2, to=DB1, type=gap, weight=1.5),  // 5
    (from=DB2, to=DB3, type=gap, weight=4.2),  // 14
    (from=DB2, to=VB4, type=gap, weight=0.3),  // 1
    (from=DB3, to=AVBL, type=gap, weight=2.7),  // 9
    (from=DB3, to=AVBR, type=gap, weight=0.6),  // 2
    (from=DB3, to=DB2, type=gap, weight=4.2),  // 14
    (from=DB3, to=DB4, type=gap, weight=0.3),  // 1
    (from=DB3, to=DD3, type=gap, weight=0.3),  // 1
    (from=DB3, to=PVM, type=gap, weight=0.6),  // 2
    (from=DB3, to=RID, type=gap, weight=0.3),  // 1
    (from=DB3, to=VB6, type=gap, weight=0.3),  // 1
    (from=DB4, to=AVBL, type=gap, weight=1.2),  // 4
    (from=DB4, to=AVBR, type=gap, weight=1.5),  // 5
    (from=DB4, to=DB3, type=gap, weight=0.3),  // 1
    (from=DB4, to=DB5, type=gap, weight=1.5),  // 5
    (from=DB4, to=DD3, type=gap, weight=0.3),  // 1
    (from=DB5, to=AVBL, type=gap, weight=0.9),  // 3
    (from=DB5, to=AVBR, type=gap, weight=1.2),  // 4
    (from=DB5, to=DB4, type=gap, weight=1.5),  // 5
    (from=DB5, to=DB6, type=gap, weight=1.5),  // 5
    (from=DB6, to=AVBL, type=gap, weight=0.9),  // 3
    (from=DB6, to=AVBR, type=gap, weight=1.2),  // 4
    (from=DB6, to=DB5, type=gap, weight=1.5),  // 5
    (from=DB6, to=DB7, type=gap, weight=1.5),  // 5
    (from=DB6, to=DVA, type=gap, weight=0.6),  // 2
    (from=DB7, to=AS10, type=gap, weight=0.3),  // 1
    (from=DB7, to=AVBL, type=gap, weight=3.9),  // 13
    (from=DB7, to=AVBR, type=gap, weight=0.9),  // 3
    (from=DB7, to=AVHL, type=gap, weight=0.9),  // 3
    (from=DB7, to=DB6, type=gap, weight=1.5),  // 5
    (from=DB7, to=DVA, type=gap, weight=0.9),  // 3
    (from=DB7, to=PDB, type=gap, weight=0.6),  // 2
    (from=DB7, to=PVCL, type=gap, weight=2.4),  // 8
    (from=DB7, to=PVCR, type=gap, weight=0.6),  // 2
    (from=DB7, to=PVR, type=gap, weight=1.2),  // 4
    (from=DB7, to=VA10, type=gap, weight=0.3),  // 1
    (from=DD1, to=DD2, type=gap, weight=1.8),  // 6
    (from=DD1, to=FLPL, type=gap, weight=0.3),  // 1
    (from=DD1, to=RIFR, type=gap, weight=0.6),  // 2
    (from=DD1, to=SABVR, type=gap, weight=0.3),  // 1
    (from=DD1, to=VC1, type=gap, weight=0.3),  // 1
    (from=DD1, to=VD2, type=gap, weight=0.9),  // 3
    (from=DD1, to=VD3, type=gap, weight=1.2),  // 4
    (from=DD2, to=DD1, type=gap, weight=1.8),  // 6
    (from=DD2, to=DD3, type=gap, weight=0.6),  // 2
    (from=DD2, to=VD3, type=gap, weight=0.3),  // 1
    (from=DD2, to=VD4, type=gap, weight=0.6),  // 2
    (from=DD2, to=VD5, type=gap, weight=0.3),  // 1
    (from=DD3, to=DB3, type=gap, weight=0.3),  // 1
    (from=DD3, to=DB4, type=gap, weight=0.3),  // 1
    (from=DD3, to=DD2, type=gap, weight=0.6),  // 2
    (from=DD3, to=DD4, type=gap, weight=0.9),  // 3
    (from=DD4, to=DD3, type=gap, weight=0.9),  // 3
    (from=DD4, to=DD5, type=gap, weight=0.9),  // 3
    (from=DD5, to=DD4, type=gap, weight=0.9),  // 3
    (from=DD5, to=DD6, type=gap, weight=0.9),  // 3
    (from=DD5, to=DVB, type=gap, weight=0.3),  // 1
    (from=DD6, to=AVG, type=gap, weight=0.3),  // 1
    (from=DD6, to=AVHR, type=gap, weight=0.3),  // 1
    (from=DD6, to=AVL, type=gap, weight=6),  // 28
    (from=DD6, to=DA8, type=gap, weight=0.6),  // 2
    (from=DD6, to=DD5, type=gap, weight=0.9),  // 3
    (from=DD6, to=DVB, type=gap, weight=0.9),  // 3
    (from=DD6, to=DVC, type=gap, weight=0.3),  // 1
    (from=DD6, to=PDA, type=gap, weight=0.3),  // 1
    (from=DD6, to=PVNL, type=gap, weight=0.3),  // 1
    (from=DD6, to=PVPL, type=gap, weight=0.6),  // 2
    (from=DD6, to=PVPR, type=gap, weight=2.7),  // 9
    (from=DD6, to=PVT, type=gap, weight=0.9),  // 3
    (from=DD6, to=VA12, type=gap, weight=2.1),  // 7
    (from=DD6, to=VD11, type=gap, weight=0.9),  // 3
    (from=DD6, to=VD12, type=gap, weight=4.2),  // 14
    (from=DD6, to=VD13, type=gap, weight=0.6),  // 2
    (from=DVA, to=AS11, type=gap, weight=0.3),  // 1
    (from=DVA, to=AVBL, type=gap, weight=3.3),  // 11
    (from=DVA, to=AVBR, type=gap, weight=0.9),  // 3
    (from=DVA, to=AVKL, type=gap, weight=5.4),  // 18
    (from=DVA, to=DA9, type=gap, weight=0.9),  // 3
    (from=DVA, to=DB1, type=gap, weight=0.9),  // 3
    (from=DVA, to=DB6, type=gap, weight=0.6),  // 2
    (from=DVA, to=DB7, type=gap, weight=0.9),  // 3
    (from=DVA, to=DVC, type=gap, weight=0.3),  // 1
    (from=DVA, to=PDA, type=gap, weight=0.3),  // 1
    (from=DVA, to=PDEL, type=gap, weight=0.9),  // 3
    (from=DVA, to=PDER, type=gap, weight=1.8),  // 6
    (from=DVA, to=PVCL, type=gap, weight=0.9),  // 3
    (from=DVA, to=PVCR, type=gap, weight=0.3),  // 1
    (from=DVA, to=PVM, type=gap, weight=0.3),  // 1
    (from=DVA, to=PVPL, type=gap, weight=0.3),  // 1
    (from=DVA, to=PVR, type=gap, weight=4.5),  // 15
    (from=DVA, to=PVT, type=gap, weight=2.4),  // 8
    (from=DVA, to=SAAVR, type=gap, weight=0.3),  // 1
    (from=DVA, to=SDQL, type=gap, weight=0.3),  // 1
    (from=DVA, to=SDQR, type=gap, weight=0.3),  // 1
    (from=DVA, to=SIADR, type=gap, weight=0.3),  // 1
    (from=DVA, to=SIAVR, type=gap, weight=0.3),  // 1
    (from=DVA, to=VA11, type=gap, weight=0.3),  // 1
    (from=DVA, to=VB4, type=gap, weight=0.3),  // 1
    (from=DVB, to=AS11, type=gap, weight=1.2),  // 4
    (from=DVB, to=AVHL, type=gap, weight=0.3),  // 1
    (from=DVB, to=AVL, type=gap, weight=4.2),  // 14
    (from=DVB, to=DA8, type=gap, weight=1.5),  // 5
    (from=DVB, to=DD5, type=gap, weight=0.3),  // 1
    (from=DVB, to=DD6, type=gap, weight=0.9),  // 3
    (from=DVB, to=DVB, type=gap, weight=0.6, self=true),  // 2
    (from=DVB, to=DVC, type=gap, weight=4.5),  // 15
    (from=DVB, to=PVPL, type=gap, weight=1.2),  // 4
    (from=DVB, to=PVPR, type=gap, weight=1.2),  // 4
    (from=DVB, to=PVT, type=gap, weight=0.9),  // 3
    (from=DVB, to=VD11, type=gap, weight=0.6),  // 2
    (from=DVB, to=VD13, type=gap, weight=1.5),  // 5
    (from=DVC, to=AIBL, type=gap, weight=0.6),  // 2
    (from=DVC, to=AIBR, type=gap, weight=2.7),  // 9
    (from=DVC, to=AVG, type=gap, weight=3.6),  // 12
    (from=DVC, to=AVHR, type=gap, weight=1.2),  // 4
    (from=DVC, to=AVL, type=gap, weight=6),  // 22
    (from=DVC, to=DD6, type=gap, weight=0.3),  // 1
    (from=DVC, to=DVA, type=gap, weight=0.3),  // 1
    (from=DVC, to=DVB, type=gap, weight=4.5),  // 15
    (from=DVC, to=PVDR, type=gap, weight=0.3),  // 1
    (from=DVC, to=PVNR, type=gap, weight=0.3),  // 1
    (from=DVC, to=PVPL, type=gap, weight=6),  // 20
    (from=DVC, to=PVPR, type=gap, weight=6),  // 34
    (from=DVC, to=PVQR, type=gap, weight=2.1),  // 7
    (from=DVC, to=PVT, type=gap, weight=3.3),  // 11
    (from=DVC, to=VC6, type=gap, weight=0.3),  // 1
    (from=DVC, to=VD1, type=gap, weight=0.6),  // 2
    (from=DVC, to=VD11, type=gap, weight=0.3),  // 1
    (from=DVC, to=VD13, type=gap, weight=0.3),  // 1
    (from=FLPL, to=AIBL, type=gap, weight=0.3),  // 1
    (from=FLPL, to=AVDL, type=gap, weight=1.5),  // 5
    (from=FLPL, to=DD1, type=gap, weight=0.3),  // 1
    (from=FLPL, to=FLPR, type=gap, weight=1.8),  // 6
    (from=FLPL, to=RIH, type=gap, weight=0.3),  // 1
    (from=FLPL, to=SDQL, type=gap, weight=0.3),  // 1
    (from=FLPL, to=SIADR, type=gap, weight=0.3),  // 1
    (from=FLPR, to=ADER, type=gap, weight=1.2),  // 4
    (from=FLPR, to=AS1, type=gap, weight=0.3),  // 1
    (from=FLPR, to=AVDL, type=gap, weight=2.7),  // 9
    (from=FLPR, to=AVDR, type=gap, weight=0.6),  // 2
    (from=FLPR, to=DA1, type=gap, weight=1.5),  // 5
    (from=FLPR, to=DA2, type=gap, weight=1.8),  // 6
    (from=FLPR, to=DA3, type=gap, weight=4.8),  // 16
    (from=FLPR, to=FLPL, type=gap, weight=1.8),  // 6
    (from=HSNL, to=ASKL, type=gap, weight=0.3),  // 1
    (from=HSNL, to=HSNR, type=gap, weight=0.3),  // 1
    (from=HSNL, to=PVPL, type=gap, weight=0.3),  // 1
    (from=HSNL, to=RIFL, type=gap, weight=0.3),  // 1
    (from=HSNR, to=ALA, type=gap, weight=0.3),  // 1
    (from=HSNR, to=ASKR, type=gap, weight=0.9),  // 3
    (from=HSNR, to=BDUR, type=gap, weight=0.3),  // 1
    (from=HSNR, to=HSNL, type=gap, weight=0.3),  // 1
    (from=HSNR, to=PVNR, type=gap, weight=0.6),  // 2
    (from=HSNR, to=PVPR, type=gap, weight=0.3),  // 1
    (from=I1L, to=I2L, type=gap, weight=0.6),  // 2
    (from=I1L, to=M3L, type=gap, weight=0.6),  // 2
    (from=I1L, to=MCR, type=gap, weight=0.3),  // 1
    (from=I1L, to=NSML, type=gap, weight=0.9),  // 3
    (from=I1L, to=RIPL, type=gap, weight=0.6),  // 2
    (from=I1R, to=I2R, type=gap, weight=0.3),  // 1
    (from=I1R, to=I3, type=gap, weight=0.3),  // 1
    (from=I1R, to=MCR, type=gap, weight=1.2),  // 4
    (from=I1R, to=NSMR, type=gap, weight=0.6),  // 2
    (from=I1R, to=RIPR, type=gap, weight=0.6),  // 2
    (from=I2L, to=I1L, type=gap, weight=0.6),  // 2
    (from=I2L, to=I4, type=gap, weight=0.3),  // 1
    (from=I2L, to=M2L, type=gap, weight=0.3),  // 1
    (from=I2R, to=I1R, type=gap, weight=0.3),  // 1
    (from=I2R, to=M1, type=gap, weight=0.3),  // 1
    (from=I2R, to=M2R, type=gap, weight=0.3),  // 1
    (from=I2R, to=MCR, type=gap, weight=0.3),  // 1
    (from=I2R, to=NSMR, type=gap, weight=0.6),  // 2
    (from=I3, to=I1R, type=gap, weight=0.3),  // 1
    (from=I3, to=M1, type=gap, weight=0.3),  // 1
    (from=I3, to=MI, type=gap, weight=0.3),  // 1
    (from=I4, to=I2L, type=gap, weight=0.3),  // 1
    (from=I4, to=M2R, type=gap, weight=0.6),  // 2
    (from=I4, to=M4, type=gap, weight=0.3),  // 1
    (from=I5, to=M2L, type=gap, weight=0.3),  // 1
    (from=I5, to=M2R, type=gap, weight=0.3),  // 1
    (from=I5, to=M5, type=gap, weight=0.3),  // 1
    (from=I6, to=M4, type=gap, weight=1.5),  // 5
    (from=IL1DL, to=IL1DR, type=gap, weight=0.9),  // 3
    (from=IL1DL, to=IL1L, type=gap, weight=0.6),  // 2
    (from=IL1DL, to=RMEV, type=gap, weight=0.3),  // 1
    (from=IL1DR, to=IL1DL, type=gap, weight=0.9),  // 3
    (from=IL1DR, to=IL1R, type=gap, weight=2.4),  // 8
    (from=IL1DR, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=IL1DR, to=RMEV, type=gap, weight=1.2),  // 4
    (from=IL1L, to=IL1DL, type=gap, weight=0.6),  // 2
    (from=IL1L, to=IL1VL, type=gap, weight=2.4),  // 8
    (from=IL1L, to=RIPL, type=gap, weight=0.3),  // 1
    (from=IL1L, to=RMER, type=gap, weight=0.3),  // 1
    (from=IL1L, to=URBL, type=gap, weight=0.6),  // 2
    (from=IL1R, to=IL1DR, type=gap, weight=2.4),  // 8
    (from=IL1R, to=IL1VR, type=gap, weight=2.4),  // 8
    (from=IL1VL, to=IL1L, type=gap, weight=2.4),  // 8
    (from=IL1VL, to=IL1VR, type=gap, weight=3.3),  // 11
    (from=IL1VL, to=RMDDL, type=gap, weight=0.3),  // 1
    (from=IL1VL, to=RMED, type=gap, weight=0.9),  // 3
    (from=IL1VR, to=IL1R, type=gap, weight=2.4),  // 8
    (from=IL1VR, to=IL1VL, type=gap, weight=3.3),  // 11
    (from=IL1VR, to=IL2VR, type=gap, weight=0.3),  // 1
    (from=IL1VR, to=URAVR, type=gap, weight=1.2),  // 4
    (from=IL2DL, to=URADL, type=gap, weight=0.3),  // 1
    (from=IL2DR, to=RMED, type=gap, weight=0.3),  // 1
    (from=IL2DR, to=URADR, type=gap, weight=0.3),  // 1
    (from=IL2L, to=ASJL, type=gap, weight=0.3),  // 1
    (from=IL2L, to=OLLL, type=gap, weight=0.6),  // 2
    (from=IL2L, to=RMDL, type=gap, weight=0.6),  // 2
    (from=IL2L, to=RMER, type=gap, weight=0.6),  // 2
    (from=IL2L, to=RMGL, type=gap, weight=1.5),  // 5
    (from=IL2L, to=URAVL, type=gap, weight=0.3),  // 1
    (from=IL2L, to=URBL, type=gap, weight=1.2),  // 4
    (from=IL2L, to=URXL, type=gap, weight=0.3),  // 1
    (from=IL2R, to=RMGR, type=gap, weight=0.3),  // 1
    (from=IL2R, to=URBR, type=gap, weight=1.2),  // 4
    (from=IL2R, to=URXR, type=gap, weight=1.2),  // 4
    (from=IL2VL, to=URAVL, type=gap, weight=0.9),  // 3
    (from=IL2VR, to=CEPVR, type=gap, weight=0.3),  // 1
    (from=IL2VR, to=IL1VR, type=gap, weight=0.3),  // 1
    (from=LUAL, to=AVAL, type=gap, weight=0.6),  // 2
    (from=LUAL, to=AVHL, type=gap, weight=0.3),  // 1
    (from=LUAL, to=AVJL, type=gap, weight=1.5),  // 5
    (from=LUAL, to=PLML, type=gap, weight=2.4),  // 8
    (from=LUAL, to=PVNL, type=gap, weight=0.9),  // 3
    (from=LUAL, to=PVQL, type=gap, weight=0.3),  // 1
    (from=LUAL, to=PVR, type=gap, weight=1.8),  // 6
    (from=LUAR, to=AVAL, type=gap, weight=0.6),  // 2
    (from=LUAR, to=AVAR, type=gap, weight=1.2),  // 4
    (from=LUAR, to=AVJL, type=gap, weight=0.3),  // 1
    (from=LUAR, to=AVJR, type=gap, weight=0.3),  // 1
    (from=LUAR, to=PHCR, type=gap, weight=0.3),  // 1
    (from=LUAR, to=PLMR, type=gap, weight=2.7),  // 9
    (from=LUAR, to=PVNR, type=gap, weight=0.6),  // 2
    (from=LUAR, to=PVR, type=gap, weight=2.7),  // 9
    (from=LUAR, to=PVT, type=gap, weight=1.2),  // 4
    (from=LUAR, to=PVWL, type=gap, weight=0.9),  // 3
    (from=LUAR, to=PVWR, type=gap, weight=0.9),  // 3
    (from=M1, to=I2R, type=gap, weight=0.3),  // 1
    (from=M1, to=I3, type=gap, weight=0.3),  // 1
    (from=M2L, to=I2L, type=gap, weight=0.3),  // 1
    (from=M2L, to=I5, type=gap, weight=0.3),  // 1
    (from=M2L, to=M4, type=gap, weight=0.3),  // 1
    (from=M2L, to=MCL, type=gap, weight=0.3),  // 1
    (from=M2R, to=I2R, type=gap, weight=0.3),  // 1
    (from=M2R, to=I4, type=gap, weight=0.6),  // 2
    (from=M2R, to=I5, type=gap, weight=0.3),  // 1
    (from=M2R, to=M3R, type=gap, weight=0.3),  // 1
    (from=M2R, to=MCR, type=gap, weight=3.3),  // 11
    (from=M2R, to=MI, type=gap, weight=1.5),  // 5
    (from=M3L, to=I1L, type=gap, weight=0.6),  // 2
    (from=M3L, to=NSMR, type=gap, weight=0.3),  // 1
    (from=M3R, to=M2R, type=gap, weight=0.3),  // 1
    (from=M3R, to=NSMR, type=gap, weight=0.6),  // 2
    (from=M4, to=I4, type=gap, weight=0.3),  // 1
    (from=M4, to=I6, type=gap, weight=1.5),  // 5
    (from=M4, to=M2L, type=gap, weight=0.3),  // 1
    (from=M4, to=M4, type=gap, weight=0.3, self=true),  // 1
    (from=M4, to=M5, type=gap, weight=0.6),  // 2
    (from=M5, to=I5, type=gap, weight=0.3),  // 1
    (from=M5, to=M4, type=gap, weight=0.6),  // 2
    (from=M5, to=M5, type=gap, weight=0.3, self=true),  // 1
    (from=MCL, to=M2L, type=gap, weight=0.3),  // 1
    (from=MCR, to=I1L, type=gap, weight=0.3),  // 1
    (from=MCR, to=I1R, type=gap, weight=1.2),  // 4
    (from=MCR, to=I2R, type=gap, weight=0.3),  // 1
    (from=MCR, to=M2R, type=gap, weight=3.3),  // 11
    (from=MI, to=I3, type=gap, weight=0.3),  // 1
    (from=MI, to=M2R, type=gap, weight=1.5),  // 5
    (from=NSML, to=I1L, type=gap, weight=0.9),  // 3
    (from=NSML, to=NSMR, type=gap, weight=0.6),  // 2
    (from=NSMR, to=I1R, type=gap, weight=0.6),  // 2
    (from=NSMR, to=I2R, type=gap, weight=0.6),  // 2
    (from=NSMR, to=M3L, type=gap, weight=0.3),  // 1
    (from=NSMR, to=M3R, type=gap, weight=0.6),  // 2
    (from=NSMR, to=NSML, type=gap, weight=0.6),  // 2
    (from=OLLL, to=IL2L, type=gap, weight=0.6),  // 2
    (from=OLLL, to=OLLR, type=gap, weight=3.3),  // 11
    (from=OLLL, to=RIGL, type=gap, weight=0.9),  // 3
    (from=OLLR, to=OLLL, type=gap, weight=3.3),  // 11
    (from=OLLR, to=RIGR, type=gap, weight=1.5),  // 5
    (from=OLQDL, to=CEPDL, type=gap, weight=0.6),  // 2
    (from=OLQDL, to=RIBL, type=gap, weight=1.5),  // 5
    (from=OLQDL, to=RIGL, type=gap, weight=0.9),  // 3
    (from=OLQDL, to=RMDVL, type=gap, weight=0.3),  // 1
    (from=OLQDL, to=URBL, type=gap, weight=0.9),  // 3
    (from=OLQDR, to=CEPDR, type=gap, weight=2.4),  // 8
    (from=OLQDR, to=RIBR, type=gap, weight=1.5),  // 5
    (from=OLQDR, to=RIGR, type=gap, weight=1.2),  // 4
    (from=OLQDR, to=RIH, type=gap, weight=0.6),  // 2
    (from=OLQDR, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=OLQDR, to=URBR, type=gap, weight=2.1),  // 7
    (from=OLQVL, to=ADAL, type=gap, weight=1.2),  // 4
    (from=OLQVL, to=CEPVL, type=gap, weight=1.2),  // 4
    (from=OLQVL, to=RIBL, type=gap, weight=0.6),  // 2
    (from=OLQVL, to=RIGL, type=gap, weight=0.6),  // 2
    (from=OLQVL, to=RMDDL, type=gap, weight=0.9),  // 3
    (from=OLQVR, to=CEPVR, type=gap, weight=0.3),  // 1
    (from=OLQVR, to=RIBR, type=gap, weight=1.8),  // 6
    (from=OLQVR, to=RIGR, type=gap, weight=1.8),  // 6
    (from=OLQVR, to=RMDVL, type=gap, weight=0.6),  // 2
    (from=OLQVR, to=URBR, type=gap, weight=1.5),  // 5
    (from=PDA, to=AVL, type=gap, weight=0.9),  // 3
    (from=PDA, to=DA8, type=gap, weight=0.3),  // 1
    (from=PDA, to=DA9, type=gap, weight=2.7),  // 9
    (from=PDA, to=DD6, type=gap, weight=0.3),  // 1
    (from=PDA, to=DVA, type=gap, weight=0.3),  // 1
    (from=PDA, to=PDB, type=gap, weight=1.5),  // 5
    (from=PDA, to=PVCR, type=gap, weight=0.3),  // 1
    (from=PDB, to=AS11, type=gap, weight=1.2),  // 4
    (from=PDB, to=AVJL, type=gap, weight=0.6),  // 2
    (from=PDB, to=DB7, type=gap, weight=0.6),  // 2
    (from=PDB, to=PDA, type=gap, weight=1.5),  // 5
    (from=PDB, to=PVPL, type=gap, weight=0.3),  // 1
    (from=PDB, to=PVR, type=gap, weight=3.9),  // 13
    (from=PDB, to=VD13, type=gap, weight=1.2),  // 4
    (from=PDEL, to=AVKL, type=gap, weight=0.6),  // 2
    (from=PDEL, to=AVKR, type=gap, weight=0.3),  // 1
    (from=PDEL, to=DVA, type=gap, weight=0.9),  // 3
    (from=PDEL, to=PDER, type=gap, weight=6),  // 25
    (from=PDEL, to=PLML, type=gap, weight=0.6),  // 2
    (from=PDEL, to=PLMR, type=gap, weight=1.2),  // 4
    (from=PDEL, to=PVCR, type=gap, weight=0.6),  // 2
    (from=PDEL, to=PVM, type=gap, weight=3.3),  // 11
    (from=PDEL, to=PVR, type=gap, weight=2.4),  // 8
    (from=PDEL, to=VB10, type=gap, weight=0.3),  // 1
    (from=PDEL, to=VB11, type=gap, weight=1.2),  // 4
    (from=PDEL, to=VD6, type=gap, weight=0.6),  // 2
    (from=PDER, to=AVKL, type=gap, weight=0.3),  // 1
    (from=PDER, to=DVA, type=gap, weight=1.8),  // 6
    (from=PDER, to=PDEL, type=gap, weight=6),  // 25
    (from=PDER, to=PLML, type=gap, weight=0.9),  // 3
    (from=PDER, to=PLMR, type=gap, weight=0.6),  // 2
    (from=PDER, to=PVCL, type=gap, weight=0.3),  // 1
    (from=PDER, to=PVDR, type=gap, weight=0.3),  // 1
    (from=PDER, to=PVM, type=gap, weight=2.4),  // 8
    (from=PDER, to=PVR, type=gap, weight=2.7),  // 9
    (from=PDER, to=VB10, type=gap, weight=1.2),  // 4
    (from=PDER, to=VB9, type=gap, weight=2.1),  // 7
    (from=PDER, to=VD9, type=gap, weight=1.5),  // 5
    (from=PHAL, to=AVG, type=gap, weight=0.9),  // 3
    (from=PHAL, to=AVHL, type=gap, weight=0.3),  // 1
    (from=PHAL, to=PHAR, type=gap, weight=2.1),  // 7
    (from=PHAL, to=PHCL, type=gap, weight=0.3),  // 1
    (from=PHAL, to=PLNL, type=gap, weight=0.3),  // 1
    (from=PHAL, to=PVPR, type=gap, weight=2.1),  // 7
    (from=PHAL, to=PVQL, type=gap, weight=0.3),  // 1
    (from=PHAR, to=AVG, type=gap, weight=0.6),  // 2
    (from=PHAR, to=AVHR, type=gap, weight=0.6),  // 2
    (from=PHAR, to=PHAL, type=gap, weight=2.1),  // 7
    (from=PHAR, to=PHBR, type=gap, weight=0.3),  // 1
    (from=PHAR, to=PLNR, type=gap, weight=1.8),  // 6
    (from=PHAR, to=PVCR, type=gap, weight=0.6),  // 2
    (from=PHAR, to=PVPL, type=gap, weight=4.5),  // 15
    (from=PHAR, to=PVR, type=gap, weight=0.6),  // 2
    (from=PHBL, to=AVAR, type=gap, weight=0.3),  // 1
    (from=PHBL, to=AVHL, type=gap, weight=0.3),  // 1
    (from=PHBL, to=AVHR, type=gap, weight=0.6),  // 2
    (from=PHBL, to=AVJR, type=gap, weight=0.3),  // 1
    (from=PHBL, to=PHBR, type=gap, weight=5.1),  // 17
    (from=PHBL, to=PLNL, type=gap, weight=0.3),  // 1
    (from=PHBL, to=PQR, type=gap, weight=0.3),  // 1
    (from=PHBL, to=PVCL, type=gap, weight=0.9),  // 3
    (from=PHBL, to=PVQL, type=gap, weight=0.9),  // 3
    (from=PHBR, to=AVHL, type=gap, weight=3),  // 10
    (from=PHBR, to=AVHR, type=gap, weight=0.6),  // 2
    (from=PHBR, to=PHAR, type=gap, weight=0.3),  // 1
    (from=PHBR, to=PHBL, type=gap, weight=5.1),  // 17
    (from=PHBR, to=PHCR, type=gap, weight=0.3),  // 1
    (from=PHBR, to=PLNR, type=gap, weight=3.6),  // 12
    (from=PHBR, to=PVPL, type=gap, weight=0.3),  // 1
    (from=PHBR, to=PVQR, type=gap, weight=1.2),  // 4
    (from=PHBR, to=PVR, type=gap, weight=0.3),  // 1
    (from=PHBR, to=PVT, type=gap, weight=0.3),  // 1
    (from=PHBR, to=PVWR, type=gap, weight=0.3),  // 1
    (from=PHCL, to=AVAL, type=gap, weight=0.3),  // 1
    (from=PHCL, to=DA8, type=gap, weight=0.6),  // 2
    (from=PHCL, to=PHAL, type=gap, weight=0.3),  // 1
    (from=PHCL, to=PHCR, type=gap, weight=0.6),  // 2
    (from=PHCL, to=PLNL, type=gap, weight=0.6),  // 2
    (from=PHCL, to=VA12, type=gap, weight=0.3),  // 1
    (from=PHCR, to=AVAL, type=gap, weight=0.9),  // 3
    (from=PHCR, to=AVAR, type=gap, weight=0.3),  // 1
    (from=PHCR, to=AVG, type=gap, weight=0.3),  // 1
    (from=PHCR, to=AVHL, type=gap, weight=0.6),  // 2
    (from=PHCR, to=AVJR, type=gap, weight=0.3),  // 1
    (from=PHCR, to=DA9, type=gap, weight=2.1),  // 7
    (from=PHCR, to=LUAR, type=gap, weight=0.3),  // 1
    (from=PHCR, to=PHBR, type=gap, weight=0.3),  // 1
    (from=PHCR, to=PHCL, type=gap, weight=0.6),  // 2
    (from=PHCR, to=PVCR, type=gap, weight=1.5),  // 5
    (from=PLML, to=AVAL, type=gap, weight=0.6),  // 2
    (from=PLML, to=AVAR, type=gap, weight=0.9),  // 3
    (from=PLML, to=AVDL, type=gap, weight=0.9),  // 3
    (from=PLML, to=AVDR, type=gap, weight=0.6),  // 2
    (from=PLML, to=LUAL, type=gap, weight=2.4),  // 8
    (from=PLML, to=PDEL, type=gap, weight=0.6),  // 2
    (from=PLML, to=PDER, type=gap, weight=0.9),  // 3
    (from=PLML, to=PVCL, type=gap, weight=1.2),  // 4
    (from=PLML, to=PVR, type=gap, weight=4.5),  // 15
    (from=PLMR, to=AVAL, type=gap, weight=0.3),  // 1
    (from=PLMR, to=LUAR, type=gap, weight=2.7),  // 9
    (from=PLMR, to=PDEL, type=gap, weight=1.2),  // 4
    (from=PLMR, to=PDER, type=gap, weight=0.6),  // 2
    (from=PLMR, to=PLNR, type=gap, weight=0.3),  // 1
    (from=PLMR, to=PVCR, type=gap, weight=2.4),  // 8
    (from=PLMR, to=PVR, type=gap, weight=0.9),  // 3
    (from=PLNL, to=PHAL, type=gap, weight=0.3),  // 1
    (from=PLNL, to=PHBL, type=gap, weight=0.3),  // 1
    (from=PLNL, to=PHCL, type=gap, weight=0.6),  // 2
    (from=PLNL, to=PVWL, type=gap, weight=0.3),  // 1
    (from=PLNL, to=VA2, type=gap, weight=0.6),  // 2
    (from=PLNR, to=PHAR, type=gap, weight=1.8),  // 6
    (from=PLNR, to=PHBR, type=gap, weight=3.6),  // 12
    (from=PLNR, to=PLMR, type=gap, weight=0.3),  // 1
    (from=PQR, to=AVDL, type=gap, weight=0.6),  // 2
    (from=PQR, to=AVDR, type=gap, weight=0.9),  // 3
    (from=PQR, to=AVJL, type=gap, weight=1.5),  // 5
    (from=PQR, to=AVJR, type=gap, weight=0.6),  // 2
    (from=PQR, to=PHBL, type=gap, weight=0.3),  // 1
    (from=PQR, to=PVCL, type=gap, weight=0.6),  // 2
    (from=PQR, to=PVNL, type=gap, weight=0.9),  // 3
    (from=PQR, to=PVNR, type=gap, weight=0.6),  // 2
    (from=PQR, to=PVPL, type=gap, weight=4.8),  // 16
    (from=PQR, to=PVPR, type=gap, weight=3),  // 10
    (from=PQR, to=PVWL, type=gap, weight=0.6),  // 2
    (from=PVCL, to=AVAL, type=gap, weight=0.375),  // 5; tuned x0.25
    (from=PVCL, to=AVAR, type=gap, weight=0.75),  // 10; tuned x0.25
    (from=PVCL, to=AVFL, type=gap, weight=0.3),  // 1
    (from=PVCL, to=AVJL, type=gap, weight=0.9),  // 3
    (from=PVCL, to=AVJR, type=gap, weight=0.9),  // 3
    (from=PVCL, to=DA4, type=gap, weight=0.075),  // 1; tuned x0.25
    (from=PVCL, to=DA7, type=gap, weight=0.075),  // 1; tuned x0.25
    (from=PVCL, to=DA8, type=gap, weight=1.275),  // 17; tuned x0.25
    (from=PVCL, to=DB7, type=gap, weight=2.4),  // 8
    (from=PVCL, to=DVA, type=gap, weight=0.9),  // 3
    (from=PVCL, to=PDER, type=gap, weight=0.3),  // 1
    (from=PVCL, to=PHBL, type=gap, weight=0.9),  // 3
    (from=PVCL, to=PLML, type=gap, weight=1.2),  // 4
    (from=PVCL, to=PQR, type=gap, weight=0.6),  // 2
    (from=PVCL, to=PVCR, type=gap, weight=6),  // 67
    (from=PVCL, to=PVNL, type=gap, weight=0.6),  // 2
    (from=PVCL, to=PVQR, type=gap, weight=0.3),  // 1
    (from=PVCL, to=PVWL, type=gap, weight=1.2),  // 4
    (from=PVCL, to=VA12, type=gap, weight=1.35),  // 18; tuned x0.25
    (from=PVCL, to=VB10, type=gap, weight=0.6),  // 2
    (from=PVCL, to=VB11, type=gap, weight=1.2),  // 4
    (from=PVCL, to=VD13, type=gap, weight=0.3),  // 1
    (from=PVCR, to=AVAL, type=gap, weight=1.125),  // 15; tuned x0.25
    (from=PVCR, to=AVAR, type=gap, weight=1.5),  // 22; tuned x0.25
    (from=PVCR, to=AVDR, type=gap, weight=0.6),  // 2
    (from=PVCR, to=AVJL, type=gap, weight=5.7),  // 19
    (from=PVCR, to=AVJR, type=gap, weight=0.3),  // 1
    (from=PVCR, to=DA7, type=gap, weight=0.225),  // 3; tuned x0.25
    (from=PVCR, to=DA8, type=gap, weight=0.075),  // 1; tuned x0.25
    (from=PVCR, to=DA9, type=gap, weight=0.225),  // 3; tuned x0.25
    (from=PVCR, to=DB7, type=gap, weight=0.6),  // 2
    (from=PVCR, to=DVA, type=gap, weight=0.3),  // 1
    (from=PVCR, to=PDA, type=gap, weight=0.3),  // 1
    (from=PVCR, to=PDEL, type=gap, weight=0.6),  // 2
    (from=PVCR, to=PHAR, type=gap, weight=0.6),  // 2
    (from=PVCR, to=PHCR, type=gap, weight=1.5),  // 5
    (from=PVCR, to=PLMR, type=gap, weight=2.4),  // 8
    (from=PVCR, to=PVCL, type=gap, weight=6),  // 67
    (from=PVCR, to=PVDL, type=gap, weight=0.3),  // 1
    (from=PVCR, to=PVDR, type=gap, weight=0.6),  // 2
    (from=PVCR, to=PVR, type=gap, weight=5.7),  // 19
    (from=PVCR, to=PVT, type=gap, weight=1.2),  // 4
    (from=PVCR, to=PVWL, type=gap, weight=3),  // 10
    (from=PVCR, to=PVWR, type=gap, weight=3),  // 10
    (from=PVCR, to=SIBVL, type=gap, weight=0.3),  // 1
    (from=PVCR, to=VA11, type=gap, weight=0.225),  // 3; tuned x0.25
    (from=PVCR, to=VA12, type=gap, weight=0.6),  // 8; tuned x0.25
    (from=PVCR, to=VB10, type=gap, weight=0.3),  // 1
    (from=PVCR, to=VB11, type=gap, weight=0.6),  // 2
    (from=PVCR, to=VD12, type=gap, weight=0.3),  // 1
    (from=PVDL, to=AVAR, type=gap, weight=1.2),  // 4
    (from=PVDL, to=AVG, type=gap, weight=0.3),  // 1
    (from=PVDL, to=PVCR, type=gap, weight=0.3),  // 1
    (from=PVDL, to=PVDR, type=gap, weight=0.9),  // 3
    (from=PVDL, to=VA10, type=gap, weight=0.3),  // 1
    (from=PVDR, to=AVAL, type=gap, weight=1.8),  // 6
    (from=PVDR, to=DVC, type=gap, weight=0.3),  // 1
    (from=PVDR, to=PDER, type=gap, weight=0.3),  // 1
    (from=PVDR, to=PVCR, type=gap, weight=0.6),  // 2
    (from=PVDR, to=PVDL, type=gap, weight=0.9),  // 3
    (from=PVDR, to=VD9, type=gap, weight=0.3),  // 1
    (from=PVM, to=AVKL, type=gap, weight=0.3),  // 1
    (from=PVM, to=DB3, type=gap, weight=0.6),  // 2
    (from=PVM, to=DVA, type=gap, weight=0.3),  // 1
    (from=PVM, to=PDEL, type=gap, weight=3.3),  // 11
    (from=PVM, to=PDER, type=gap, weight=2.4),  // 8
    (from=PVM, to=PVM, type=gap, weight=0.3, self=true),  // 1
    (from=PVM, to=PVR, type=gap, weight=0.3),  // 1
    (from=PVM, to=VD9, type=gap, weight=0.3),  // 1
    (from=PVNL, to=AVAL, type=gap, weight=0.3),  // 1
    (from=PVNL, to=AVBR, type=gap, weight=2.1),  // 7
    (from=PVNL, to=AVDR, type=gap, weight=0.3),  // 1
    (from=PVNL, to=AVHL, type=gap, weight=0.3),  // 1
    (from=PVNL, to=AVHR, type=gap, weight=0.3),  // 1
    (from=PVNL, to=AVJL, type=gap, weight=1.5),  // 5
    (from=PVNL, to=BDUL, type=gap, weight=0.3),  // 1
    (from=PVNL, to=DD6, type=gap, weight=0.3),  // 1
    (from=PVNL, to=LUAL, type=gap, weight=0.9),  // 3
    (from=PVNL, to=PQR, type=gap, weight=0.9),  // 3
    (from=PVNL, to=PVCL, type=gap, weight=0.6),  // 2
    (from=PVNL, to=PVNR, type=gap, weight=0.6),  // 2
    (from=PVNL, to=PVPL, type=gap, weight=0.6),  // 2
    (from=PVNL, to=PVPR, type=gap, weight=1.8),  // 6
    (from=PVNL, to=PVT, type=gap, weight=0.6),  // 2
    (from=PVNL, to=VD12, type=gap, weight=0.3),  // 1
    (from=PVNR, to=AVBL, type=gap, weight=1.5),  // 5
    (from=PVNR, to=AVBR, type=gap, weight=0.6),  // 2
    (from=PVNR, to=AVDL, type=gap, weight=0.3),  // 1
    (from=PVNR, to=AVDR, type=gap, weight=0.3),  // 1
    (from=PVNR, to=AVFL, type=gap, weight=0.3),  // 1
    (from=PVNR, to=AVHL, type=gap, weight=0.3),  // 1
    (from=PVNR, to=AVHR, type=gap, weight=0.3),  // 1
    (from=PVNR, to=AVJL, type=gap, weight=0.6),  // 2
    (from=PVNR, to=AVJR, type=gap, weight=1.5),  // 5
    (from=PVNR, to=AVL, type=gap, weight=0.6),  // 2
    (from=PVNR, to=DVC, type=gap, weight=0.3),  // 1
    (from=PVNR, to=HSNR, type=gap, weight=0.6),  // 2
    (from=PVNR, to=LUAR, type=gap, weight=0.6),  // 2
    (from=PVNR, to=PQR, type=gap, weight=0.6),  // 2
    (from=PVNR, to=PVNL, type=gap, weight=0.6),  // 2
    (from=PVNR, to=PVPR, type=gap, weight=0.6),  // 2
    (from=PVNR, to=PVR, type=gap, weight=1.5),  // 5
    (from=PVNR, to=PVT, type=gap, weight=0.9),  // 3
    (from=PVNR, to=PVWR, type=gap, weight=1.8),  // 6
    (from=PVNR, to=VC6, type=gap, weight=0.3),  // 1
    (from=PVNR, to=VD13, type=gap, weight=0.3),  // 1
    (from=PVPL, to=AIBR, type=gap, weight=0.6),  // 2
    (from=PVPL, to=AQR, type=gap, weight=6),  // 41
    (from=PVPL, to=AS11, type=gap, weight=1.8),  // 6
    (from=PVPL, to=AVAL, type=gap, weight=0.3),  // 1
    (from=PVPL, to=AVFL, type=gap, weight=0.6),  // 2
    (from=PVPL, to=AVFR, type=gap, weight=0.9),  // 3
    (from=PVPL, to=AVG, type=gap, weight=0.9),  // 3
    (from=PVPL, to=AVHL, type=gap, weight=0.6),  // 2
    (from=PVPL, to=AVHR, type=gap, weight=1.2),  // 4
    (from=PVPL, to=AVKL, type=gap, weight=0.9),  // 3
    (from=PVPL, to=AVKR, type=gap, weight=6),  // 22
    (from=PVPL, to=AVL, type=gap, weight=0.3),  // 1
    (from=PVPL, to=DD6, type=gap, weight=0.6),  // 2
    (from=PVPL, to=DVA, type=gap, weight=0.3),  // 1
    (from=PVPL, to=DVB, type=gap, weight=1.2),  // 4
    (from=PVPL, to=DVC, type=gap, weight=6),  // 20
    (from=PVPL, to=HSNL, type=gap, weight=0.3),  // 1
    (from=PVPL, to=PDB, type=gap, weight=0.3),  // 1
    (from=PVPL, to=PHAR, type=gap, weight=4.5),  // 15
    (from=PVPL, to=PHBR, type=gap, weight=0.3),  // 1
    (from=PVPL, to=PQR, type=gap, weight=4.8),  // 16
    (from=PVPL, to=PVNL, type=gap, weight=0.6),  // 2
    (from=PVPL, to=PVPL, type=gap, weight=0.3, self=true),  // 1
    (from=PVPL, to=PVPR, type=gap, weight=0.6),  // 2
    (from=PVPL, to=PVQL, type=gap, weight=2.4),  // 8
    (from=PVPL, to=PVT, type=gap, weight=4.2),  // 14
    (from=PVPL, to=RIGL, type=gap, weight=0.6),  // 2
    (from=PVPL, to=VA11, type=gap, weight=1.8),  // 6
    (from=PVPL, to=VA12, type=gap, weight=0.3),  // 1
    (from=PVPL, to=VD11, type=gap, weight=0.3),  // 1
    (from=PVPL, to=VD13, type=gap, weight=3.3),  // 11
    (from=PVPR, to=AQR, type=gap, weight=6),  // 61
    (from=PVPR, to=AVAL, type=gap, weight=0.6),  // 2
    (from=PVPR, to=AVBR, type=gap, weight=0.3),  // 1
    (from=PVPR, to=AVEL, type=gap, weight=0.3),  // 1
    (from=PVPR, to=AVFL, type=gap, weight=0.3),  // 1
    (from=PVPR, to=AVG, type=gap, weight=0.6),  // 2
    (from=PVPR, to=AVHL, type=gap, weight=1.8),  // 6
    (from=PVPR, to=AVHR, type=gap, weight=0.9),  // 3
    (from=PVPR, to=AVKL, type=gap, weight=1.8),  // 6
    (from=PVPR, to=AVL, type=gap, weight=2.4),  // 8
    (from=PVPR, to=DD6, type=gap, weight=2.7),  // 9
    (from=PVPR, to=DVB, type=gap, weight=1.2),  // 4
    (from=PVPR, to=DVC, type=gap, weight=6),  // 34
    (from=PVPR, to=HSNR, type=gap, weight=0.3),  // 1
    (from=PVPR, to=PHAL, type=gap, weight=2.1),  // 7
    (from=PVPR, to=PQR, type=gap, weight=3),  // 10
    (from=PVPR, to=PVNL, type=gap, weight=1.8),  // 6
    (from=PVPR, to=PVNR, type=gap, weight=0.6),  // 2
    (from=PVPR, to=PVPL, type=gap, weight=0.6),  // 2
    (from=PVPR, to=PVT, type=gap, weight=5.1),  // 17
    (from=PVPR, to=PVWL, type=gap, weight=0.3),  // 1
    (from=PVPR, to=RMGR, type=gap, weight=0.9),  // 3
    (from=PVPR, to=VC1, type=gap, weight=0.3),  // 1
    (from=PVPR, to=VC6, type=gap, weight=0.3),  // 1
    (from=PVPR, to=VD12, type=gap, weight=6),  // 35
    (from=PVQL, to=ADAL, type=gap, weight=1.2),  // 4
    (from=PVQL, to=ASJL, type=gap, weight=0.3),  // 1
    (from=PVQL, to=ASKL, type=gap, weight=2.4),  // 8
    (from=PVQL, to=AVFR, type=gap, weight=0.6),  // 2
    (from=PVQL, to=AVG, type=gap, weight=0.3),  // 1
    (from=PVQL, to=AVHR, type=gap, weight=0.9),  // 3
    (from=PVQL, to=AVKR, type=gap, weight=0.6),  // 2
    (from=PVQL, to=LUAL, type=gap, weight=0.3),  // 1
    (from=PVQL, to=PHAL, type=gap, weight=0.3),  // 1
    (from=PVQL, to=PHBL, type=gap, weight=0.9),  // 3
    (from=PVQL, to=PVPL, type=gap, weight=2.4),  // 8
    (from=PVQL, to=PVQR, type=gap, weight=6),  // 46
    (from=PVQR, to=ADAR, type=gap, weight=0.6),  // 2
    (from=PVQR, to=ADER, type=gap, weight=0.6),  // 2
    (from=PVQR, to=ASER, type=gap, weight=0.3),  // 1
    (from=PVQR, to=ASJR, type=gap, weight=1.5),  // 5
    (from=PVQR, to=ASKR, type=gap, weight=6),  // 25
    (from=PVQR, to=AVFL, type=gap, weight=1.5),  // 5
    (from=PVQR, to=AVFR, type=gap, weight=0.6),  // 2
    (from=PVQR, to=AVHR, type=gap, weight=0.6),  // 2
    (from=PVQR, to=DA7, type=gap, weight=0.3),  // 1
    (from=PVQR, to=DVC, type=gap, weight=2.1),  // 7
    (from=PVQR, to=PHBR, type=gap, weight=1.2),  // 4
    (from=PVQR, to=PVCL, type=gap, weight=0.3),  // 1
    (from=PVQR, to=PVQL, type=gap, weight=6),  // 46
    (from=PVQR, to=PVT, type=gap, weight=0.3),  // 1
    (from=PVQR, to=PVWR, type=gap, weight=0.3),  // 1
    (from=PVR, to=ALML, type=gap, weight=0.9),  // 3
    (from=PVR, to=ALMR, type=gap, weight=0.9),  // 3
    (from=PVR, to=ALNR, type=gap, weight=4.8),  // 16
    (from=PVR, to=AVM, type=gap, weight=1.2),  // 4
    (from=PVR, to=BDUR, type=gap, weight=0.9),  // 3
    (from=PVR, to=DA9, type=gap, weight=4.5),  // 15
    (from=PVR, to=DB7, type=gap, weight=1.2),  // 4
    (from=PVR, to=DVA, type=gap, weight=4.5),  // 15
    (from=PVR, to=LUAL, type=gap, weight=1.8),  // 6
    (from=PVR, to=LUAR, type=gap, weight=2.7),  // 9
    (from=PVR, to=PDB, type=gap, weight=3.9),  // 13
    (from=PVR, to=PDEL, type=gap, weight=2.4),  // 8
    (from=PVR, to=PDER, type=gap, weight=2.7),  // 9
    (from=PVR, to=PHAR, type=gap, weight=0.6),  // 2
    (from=PVR, to=PHBR, type=gap, weight=0.3),  // 1
    (from=PVR, to=PLML, type=gap, weight=4.5),  // 15
    (from=PVR, to=PLMR, type=gap, weight=0.9),  // 3
    (from=PVR, to=PVCR, type=gap, weight=5.7),  // 19
    (from=PVR, to=PVM, type=gap, weight=0.3),  // 1
    (from=PVR, to=PVNR, type=gap, weight=1.5),  // 5
    (from=PVR, to=PVWR, type=gap, weight=0.6),  // 2
    (from=PVR, to=VD13, type=gap, weight=0.3),  // 1
    (from=PVT, to=AIBR, type=gap, weight=0.3),  // 1
    (from=PVT, to=AVAR, type=gap, weight=0.6),  // 2
    (from=PVT, to=AVDL, type=gap, weight=0.3),  // 1
    (from=PVT, to=AVG, type=gap, weight=1.2),  // 4
    (from=PVT, to=AVHR, type=gap, weight=0.6),  // 2
    (from=PVT, to=AVJR, type=gap, weight=0.3),  // 1
    (from=PVT, to=AVKL, type=gap, weight=1.5),  // 5
    (from=PVT, to=AVKR, type=gap, weight=0.3),  // 1
    (from=PVT, to=AVL, type=gap, weight=1.8),  // 6
    (from=PVT, to=DD6, type=gap, weight=0.9),  // 3
    (from=PVT, to=DVA, type=gap, weight=2.4),  // 8
    (from=PVT, to=DVB, type=gap, weight=0.9),  // 3
    (from=PVT, to=DVC, type=gap, weight=3.3),  // 11
    (from=PVT, to=LUAR, type=gap, weight=1.2),  // 4
    (from=PVT, to=PHBR, type=gap, weight=0.3),  // 1
    (from=PVT, to=PVCR, type=gap, weight=1.2),  // 4
    (from=PVT, to=PVNL, type=gap, weight=0.6),  // 2
    (from=PVT, to=PVNR, type=gap, weight=0.9),  // 3
    (from=PVT, to=PVPL, type=gap, weight=4.2),  // 14
    (from=PVT, to=PVPR, type=gap, weight=5.1),  // 17
    (from=PVT, to=PVQR, type=gap, weight=0.3),  // 1
    (from=PVT, to=PVWR, type=gap, weight=0.6),  // 2
    (from=PVT, to=RMEV, type=gap, weight=0.3),  // 1
    (from=PVT, to=URAVL, type=gap, weight=0.3),  // 1
    (from=PVT, to=VC3, type=gap, weight=0.3),  // 1
    (from=PVT, to=VC6, type=gap, weight=0.6),  // 2
    (from=PVT, to=VD11, type=gap, weight=0.9),  // 3
    (from=PVT, to=VD12, type=gap, weight=1.2),  // 4
    (from=PVT, to=VD13, type=gap, weight=5.1),  // 17
    (from=PVWL, to=AVJL, type=gap, weight=0.9),  // 3
    (from=PVWL, to=DA8, type=gap, weight=0.3),  // 1
    (from=PVWL, to=LUAR, type=gap, weight=0.9),  // 3
    (from=PVWL, to=PLNL, type=gap, weight=0.3),  // 1
    (from=PVWL, to=PQR, type=gap, weight=0.6),  // 2
    (from=PVWL, to=PVCL, type=gap, weight=1.2),  // 4
    (from=PVWL, to=PVCR, type=gap, weight=3),  // 10
    (from=PVWL, to=PVPR, type=gap, weight=0.3),  // 1
    (from=PVWL, to=PVWR, type=gap, weight=0.6),  // 2
    (from=PVWL, to=VD12, type=gap, weight=1.8),  // 6
    (from=PVWL, to=VD13, type=gap, weight=0.3),  // 1
    (from=PVWR, to=AVAR, type=gap, weight=0.6),  // 2
    (from=PVWR, to=AVDR, type=gap, weight=0.3),  // 1
    (from=PVWR, to=AVJL, type=gap, weight=1.5),  // 5
    (from=PVWR, to=AVJR, type=gap, weight=0.3),  // 1
    (from=PVWR, to=AVL, type=gap, weight=0.9),  // 3
    (from=PVWR, to=LUAR, type=gap, weight=0.9),  // 3
    (from=PVWR, to=PHBR, type=gap, weight=0.3),  // 1
    (from=PVWR, to=PVCR, type=gap, weight=3),  // 10
    (from=PVWR, to=PVNR, type=gap, weight=1.8),  // 6
    (from=PVWR, to=PVQR, type=gap, weight=0.3),  // 1
    (from=PVWR, to=PVR, type=gap, weight=0.6),  // 2
    (from=PVWR, to=PVT, type=gap, weight=0.6),  // 2
    (from=PVWR, to=PVWL, type=gap, weight=0.6),  // 2
    (from=PVWR, to=VD13, type=gap, weight=0.6),  // 2
    (from=RIAL, to=ADFL, type=gap, weight=0.3),  // 1
    (from=RIAL, to=AINR, type=gap, weight=0.6),  // 2
    (from=RIAL, to=RIBL, type=gap, weight=0.3),  // 1
    (from=RIAL, to=SMDVL, type=gap, weight=1.2),  // 4
    (from=RIAR, to=RMDDL, type=gap, weight=0.3),  // 1
    (from=RIAR, to=RMDDR, type=gap, weight=0.3),  // 1
    (from=RIAR, to=SAAVR, type=gap, weight=0.3),  // 1
    (from=RIAR, to=SIAVL, type=gap, weight=0.3),  // 1
    (from=RIAR, to=SIAVR, type=gap, weight=0.3),  // 1
    (from=RIAR, to=SMDDL, type=gap, weight=0.3),  // 1
    (from=RIAR, to=SMDVR, type=gap, weight=0.3),  // 1
    (from=RIBL, to=AVBL, type=gap, weight=1.8),  // 6
    (from=RIBL, to=AVBR, type=gap, weight=0.9),  // 3
    (from=RIBL, to=OLQDL, type=gap, weight=1.5),  // 5
    (from=RIBL, to=OLQVL, type=gap, weight=0.6),  // 2
    (from=RIBL, to=RIAL, type=gap, weight=0.3),  // 1
    (from=RIBL, to=RIBL, type=gap, weight=0.9, self=true),  // 3
    (from=RIBL, to=RIBR, type=gap, weight=4.5),  // 15
    (from=RIBL, to=RIGL, type=gap, weight=0.9),  // 3
    (from=RIBL, to=RMEV, type=gap, weight=0.6),  // 2
    (from=RIBL, to=SIADL, type=gap, weight=0.6),  // 2
    (from=RIBL, to=SIAVL, type=gap, weight=0.3),  // 1
    (from=RIBL, to=SIBDL, type=gap, weight=1.5),  // 5
    (from=RIBL, to=SIBVL, type=gap, weight=0.3),  // 1
    (from=RIBL, to=SIBVR, type=gap, weight=0.6),  // 2
    (from=RIBL, to=SMDDL, type=gap, weight=0.9),  // 3
    (from=RIBR, to=AVBL, type=gap, weight=0.6),  // 2
    (from=RIBR, to=AVBR, type=gap, weight=0.9),  // 3
    (from=RIBR, to=OLQDR, type=gap, weight=1.5),  // 5
    (from=RIBR, to=OLQVR, type=gap, weight=1.8),  // 6
    (from=RIBR, to=RIBL, type=gap, weight=4.5),  // 15
    (from=RIBR, to=RIBR, type=gap, weight=1.5, self=true),  // 5
    (from=RIBR, to=RIGR, type=gap, weight=0.6),  // 2
    (from=RIBR, to=SIADR, type=gap, weight=0.9),  // 3
    (from=RIBR, to=SIAVR, type=gap, weight=0.6),  // 2
    (from=RIBR, to=SIBDR, type=gap, weight=0.6),  // 2
    (from=RIBR, to=SIBVR, type=gap, weight=1.8),  // 6
    (from=RIBR, to=SMBDR, type=gap, weight=0.6),  // 2
    (from=RIBR, to=SMDDL, type=gap, weight=1.2),  // 4
    (from=RIBR, to=SMDDR, type=gap, weight=0.6),  // 2
    (from=RICL, to=ASHL, type=gap, weight=1.5),  // 5
    (from=RICL, to=AVKR, type=gap, weight=1.2),  // 4
    (from=RICL, to=AWBR, type=gap, weight=1.2),  // 4
    (from=RICR, to=AIBR, type=gap, weight=0.3),  // 1
    (from=RICR, to=ASHR, type=gap, weight=1.2),  // 4
    (from=RICR, to=RMHR, type=gap, weight=0.3),  // 1
    (from=RICR, to=URXR, type=gap, weight=0.3),  // 1
    (from=RID, to=ALA, type=gap, weight=1.2),  // 4
    (from=RID, to=AVBL, type=gap, weight=0.6),  // 2
    (from=RID, to=AVBR, type=gap, weight=2.1),  // 7
    (from=RID, to=DB1, type=gap, weight=0.6),  // 2
    (from=RID, to=DB3, type=gap, weight=0.3),  // 1
    (from=RID, to=RID, type=gap, weight=1.5, self=true),  // 5
    (from=RIFL, to=AVDL, type=gap, weight=0.3),  // 1
    (from=RIFL, to=AVER, type=gap, weight=0.3),  // 1
    (from=RIFL, to=HSNL, type=gap, weight=0.3),  // 1
    (from=RIFR, to=AVG, type=gap, weight=0.9),  // 3
    (from=RIFR, to=AVJL, type=gap, weight=0.3),  // 1
    (from=RIFR, to=DD1, type=gap, weight=0.6),  // 2
    (from=RIFR, to=RMGR, type=gap, weight=0.3),  // 1
    (from=RIGL, to=AIBR, type=gap, weight=0.9),  // 3
    (from=RIGL, to=AIZL, type=gap, weight=0.3),  // 1
    (from=RIGL, to=AVKL, type=gap, weight=0.6),  // 2
    (from=RIGL, to=BAGL, type=gap, weight=0.3),  // 1
    (from=RIGL, to=OLLL, type=gap, weight=0.9),  // 3
    (from=RIGL, to=OLQDL, type=gap, weight=0.9),  // 3
    (from=RIGL, to=OLQVL, type=gap, weight=0.6),  // 2
    (from=RIGL, to=PVPL, type=gap, weight=0.6),  // 2
    (from=RIGL, to=RIBL, type=gap, weight=0.9),  // 3
    (from=RIGL, to=RIGR, type=gap, weight=6),  // 81
    (from=RIGL, to=RMEL, type=gap, weight=0.6),  // 2
    (from=RIGL, to=RMFL, type=gap, weight=0.3),  // 1
    (from=RIGL, to=URYDL, type=gap, weight=1.2),  // 4
    (from=RIGL, to=URYVL, type=gap, weight=0.9),  // 3
    (from=RIGL, to=VD1, type=gap, weight=0.9),  // 3
    (from=RIGR, to=ADEL, type=gap, weight=0.3),  // 1
    (from=RIGR, to=AIBL, type=gap, weight=0.9),  // 3
    (from=RIGR, to=AQR, type=gap, weight=0.9),  // 3
    (from=RIGR, to=AVKL, type=gap, weight=0.3),  // 1
    (from=RIGR, to=AVKR, type=gap, weight=0.6),  // 2
    (from=RIGR, to=BAGL, type=gap, weight=0.6),  // 2
    (from=RIGR, to=OLLR, type=gap, weight=1.5),  // 5
    (from=RIGR, to=OLQDR, type=gap, weight=1.2),  // 4
    (from=RIGR, to=OLQVR, type=gap, weight=1.8),  // 6
    (from=RIGR, to=RIBR, type=gap, weight=0.6),  // 2
    (from=RIGR, to=RIGL, type=gap, weight=6),  // 81
    (from=RIGR, to=RMFL, type=gap, weight=0.3),  // 1
    (from=RIGR, to=URYDR, type=gap, weight=0.9),  // 3
    (from=RIGR, to=VD1, type=gap, weight=0.6),  // 2
    (from=RIH, to=ADFR, type=gap, weight=0.3),  // 1
    (from=RIH, to=AIZL, type=gap, weight=0.3),  // 1
    (from=RIH, to=CEPVL, type=gap, weight=0.3),  // 1
    (from=RIH, to=FLPL, type=gap, weight=0.3),  // 1
    (from=RIH, to=OLQDR, type=gap, weight=0.6),  // 2
    (from=RIML, to=AIBR, type=gap, weight=0.6),  // 2
    (from=RIML, to=AIYL, type=gap, weight=1.5),  // 5
    (from=RIML, to=AVAR, type=gap, weight=4.8),  // 8; tuned x2
    (from=RIML, to=AVEL, type=gap, weight=6),  // 10; tuned x2
    (from=RIML, to=AVER, type=gap, weight=5.4),  // 9; tuned x2
    (from=RIML, to=RIS, type=gap, weight=0.6),  // 2
    (from=RIML, to=RMDL, type=gap, weight=0.3),  // 1
    (from=RIML, to=RMFL, type=gap, weight=0.9),  // 3
    (from=RIML, to=SIADL, type=gap, weight=0.3),  // 1
    (from=RIMR, to=AIBL, type=gap, weight=0.3),  // 1
    (from=RIMR, to=AIYR, type=gap, weight=0.9),  // 3
    (from=RIMR, to=AVAL, type=gap, weight=6),  // 11; tuned x2
    (from=RIMR, to=AVAR, type=gap, weight=1.2),  // 2; tuned x2
    (from=RIMR, to=AVEL, type=gap, weight=4.2),  // 7; tuned x2
    (from=RIMR, to=AVER, type=gap, weight=6),  // 11; tuned x2
    (from=RIMR, to=AVKR, type=gap, weight=0.3),  // 1
    (from=RIMR, to=RIS, type=gap, weight=0.6),  // 2
    (from=RIMR, to=SIADR, type=gap, weight=0.3),  // 1
    (from=RIPL, to=ADFL, type=gap, weight=0.6),  // 2
    (from=RIPL, to=I1L, type=gap, weight=0.6),  // 2
    (from=RIPL, to=IL1L, type=gap, weight=0.3),  // 1
    (from=RIPL, to=RIPL, type=gap, weight=1.2, self=true),  // 4
    (from=RIPL, to=RIPR, type=gap, weight=0.6),  // 2
    (from=RIPL, to=RMED, type=gap, weight=0.6),  // 2
    (from=RIPL, to=URAVL, type=gap, weight=0.3),  // 1
    (from=RIPR, to=I1R, type=gap, weight=0.6),  // 2
    (from=RIPR, to=RIPL, type=gap, weight=0.6),  // 2
    (from=RIPR, to=RMED, type=gap, weight=1.2),  // 4
    (from=RIR, to=BAGL, type=gap, weight=1.2),  // 4
    (from=RIR, to=BAGR, type=gap, weight=1.5),  // 5
    (from=RIS, to=AIBL, type=gap, weight=0.3),  // 1
    (from=RIS, to=AIBR, type=gap, weight=0.9),  // 3
    (from=RIS, to=AVEL, type=gap, weight=0.9),  // 3
    (from=RIS, to=AVJL, type=gap, weight=4.5),  // 15
    (from=RIS, to=RIML, type=gap, weight=0.6),  // 2
    (from=RIS, to=RIMR, type=gap, weight=0.6),  // 2
    (from=RIS, to=RMDR, type=gap, weight=0.3),  // 1
    (from=RIS, to=RMEV, type=gap, weight=0.3),  // 1
    (from=RIS, to=SMDDL, type=gap, weight=0.6),  // 2
    (from=RIS, to=SMDDR, type=gap, weight=1.5),  // 5
    (from=RIS, to=SMDVL, type=gap, weight=0.6),  // 2
    (from=RIVL, to=ASGL, type=gap, weight=0.6),  // 2
    (from=RIVL, to=ASJL, type=gap, weight=0.3),  // 1
    (from=RIVL, to=RIVR, type=gap, weight=6),  // 28
    (from=RIVL, to=SAADR, type=gap, weight=0.6),  // 2
    (from=RIVL, to=SDQR, type=gap, weight=1.5),  // 5
    (from=RIVL, to=SIBVR, type=gap, weight=0.3),  // 1
    (from=RIVL, to=SMDVL, type=gap, weight=0.6),  // 2
    (from=RIVR, to=AIBR, type=gap, weight=0.9),  // 3
    (from=RIVR, to=RIVL, type=gap, weight=6),  // 28
    (from=RIVR, to=SAADL, type=gap, weight=0.3),  // 1
    (from=RIVR, to=SDQR, type=gap, weight=0.9),  // 3
    (from=RIVR, to=SMDVR, type=gap, weight=2.4),  // 8
    (from=RMDDL, to=AVER, type=gap, weight=0.6),  // 2
    (from=RMDDL, to=IL1VL, type=gap, weight=0.3),  // 1
    (from=RMDDL, to=OLQVL, type=gap, weight=0.9),  // 3
    (from=RMDDL, to=RIAR, type=gap, weight=0.3),  // 1
    (from=RMDDL, to=RMDL, type=gap, weight=0.3),  // 1
    (from=RMDDL, to=RMDVL, type=gap, weight=0.6),  // 2
    (from=RMDDL, to=SIBDR, type=gap, weight=0.3),  // 1
    (from=RMDDL, to=SMDDL, type=gap, weight=0.9),  // 3
    (from=RMDDR, to=ALML, type=gap, weight=0.6),  // 2
    (from=RMDDR, to=RIAR, type=gap, weight=0.3),  // 1
    (from=RMDDR, to=RMDL, type=gap, weight=0.3),  // 1
    (from=RMDDR, to=RMDVR, type=gap, weight=1.5),  // 5
    (from=RMDDR, to=RMGL, type=gap, weight=0.3),  // 1
    (from=RMDDR, to=SAADR, type=gap, weight=0.3),  // 1
    (from=RMDDR, to=SIADL, type=gap, weight=0.3),  // 1
    (from=RMDDR, to=SMDDR, type=gap, weight=0.3),  // 1
    (from=RMDL, to=IL2L, type=gap, weight=0.6),  // 2
    (from=RMDL, to=RIML, type=gap, weight=0.3),  // 1
    (from=RMDL, to=RMDDL, type=gap, weight=0.3),  // 1
    (from=RMDL, to=RMDDR, type=gap, weight=0.3),  // 1
    (from=RMDL, to=RMDVL, type=gap, weight=0.3),  // 1
    (from=RMDL, to=RMER, type=gap, weight=0.3),  // 1
    (from=RMDL, to=SIAVR, type=gap, weight=0.3),  // 1
    (from=RMDL, to=SIBVL, type=gap, weight=0.6),  // 2
    (from=RMDL, to=SMDDL, type=gap, weight=0.6),  // 2
    (from=RMDR, to=AVAR, type=gap, weight=0.6),  // 2
    (from=RMDR, to=AVER, type=gap, weight=1.5),  // 5
    (from=RMDR, to=RIS, type=gap, weight=0.3),  // 1
    (from=RMDR, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=RMDVL, to=AUAL, type=gap, weight=0.6),  // 2
    (from=RMDVL, to=AVER, type=gap, weight=0.3),  // 1
    (from=RMDVL, to=OLQDL, type=gap, weight=0.3),  // 1
    (from=RMDVL, to=OLQVR, type=gap, weight=0.6),  // 2
    (from=RMDVL, to=RMDDL, type=gap, weight=0.6),  // 2
    (from=RMDVL, to=RMDL, type=gap, weight=0.3),  // 1
    (from=RMDVL, to=SAAVL, type=gap, weight=0.9),  // 3
    (from=RMDVL, to=SIAVR, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=AFDR, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=AVAR, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=AVEL, type=gap, weight=0.6),  // 2
    (from=RMDVR, to=AVER, type=gap, weight=2.1),  // 7
    (from=RMDVR, to=IL1DR, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=OLQDR, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=RMDDR, type=gap, weight=1.5),  // 5
    (from=RMDVR, to=RMDR, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=SAADL, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=SAAVR, type=gap, weight=2.7),  // 9
    (from=RMDVR, to=SIAVL, type=gap, weight=0.3),  // 1
    (from=RMDVR, to=SMDVR, type=gap, weight=2.4),  // 8
    (from=RMED, to=AIBL, type=gap, weight=0.6),  // 2
    (from=RMED, to=IL1VL, type=gap, weight=0.9),  // 3
    (from=RMED, to=IL2DR, type=gap, weight=0.3),  // 1
    (from=RMED, to=RIPL, type=gap, weight=0.6),  // 2
    (from=RMED, to=RIPR, type=gap, weight=1.2),  // 4
    (from=RMED, to=RMEV, type=gap, weight=1.8),  // 6
    (from=RMEL, to=RIGL, type=gap, weight=0.6),  // 2
    (from=RMEL, to=RMEV, type=gap, weight=1.2),  // 4
    (from=RMER, to=IL1L, type=gap, weight=0.3),  // 1
    (from=RMER, to=IL2L, type=gap, weight=0.6),  // 2
    (from=RMER, to=RMDL, type=gap, weight=0.3),  // 1
    (from=RMER, to=RMEV, type=gap, weight=0.3),  // 1
    (from=RMEV, to=AVEL, type=gap, weight=0.3),  // 1
    (from=RMEV, to=AVER, type=gap, weight=0.3),  // 1
    (from=RMEV, to=IL1DL, type=gap, weight=0.3),  // 1
    (from=RMEV, to=IL1DR, type=gap, weight=1.2),  // 4
    (from=RMEV, to=PVT, type=gap, weight=0.3),  // 1
    (from=RMEV, to=RIBL, type=gap, weight=0.6),  // 2
    (from=RMEV, to=RIS, type=gap, weight=0.3),  // 1
    (from=RMEV, to=RMED, type=gap, weight=1.8),  // 6
    (from=RMEV, to=RMEL, type=gap, weight=1.2),  // 4
    (from=RMEV, to=RMER, type=gap, weight=0.3),  // 1
    (from=RMEV, to=SMDVL, type=gap, weight=0.3),  // 1
    (from=RMFL, to=RIGL, type=gap, weight=0.3),  // 1
    (from=RMFL, to=RIGR, type=gap, weight=0.3),  // 1
    (from=RMFL, to=RIML, type=gap, weight=0.9),  // 3
    (from=RMFL, to=SAADR, type=gap, weight=0.3),  // 1
    (from=RMFL, to=SAAVR, type=gap, weight=0.3),  // 1
    (from=RMGL, to=ADLL, type=gap, weight=0.9),  // 3
    (from=RMGL, to=ALML, type=gap, weight=0.9),  // 3
    (from=RMGL, to=ASHL, type=gap, weight=0.9),  // 3
    (from=RMGL, to=AVEL, type=gap, weight=0.6),  // 2
    (from=RMGL, to=AVFR, type=gap, weight=0.3),  // 1
    (from=RMGL, to=AWBL, type=gap, weight=8),  // 1; tuned
    (from=RMGL, to=IL2L, type=gap, weight=1.5),  // 5
    (from=RMGL, to=RMDDR, type=gap, weight=0.3),  // 1
    (from=RMGL, to=RMHL, type=gap, weight=1.8),  // 6
    (from=RMGL, to=URXL, type=gap, weight=0.9),  // 3
    (from=RMGR, to=ALNR, type=gap, weight=0.3),  // 1
    (from=RMGR, to=ASHR, type=gap, weight=0.9),  // 3
    (from=RMGR, to=ASKR, type=gap, weight=0.3),  // 1
    (from=RMGR, to=AWBR, type=gap, weight=8),  // 1; tuned
    (from=RMGR, to=IL2R, type=gap, weight=0.3),  // 1
    (from=RMGR, to=PVPR, type=gap, weight=0.9),  // 3
    (from=RMGR, to=RIFR, type=gap, weight=0.3),  // 1
    (from=RMGR, to=RMHL, type=gap, weight=0.3),  // 1
    (from=RMGR, to=RMHR, type=gap, weight=1.2),  // 4
    (from=RMGR, to=SMBVR, type=gap, weight=0.9),  // 3
    (from=RMGR, to=URXR, type=gap, weight=1.5),  // 5
    (from=RMHL, to=RMGL, type=gap, weight=1.8),  // 6
    (from=RMHL, to=RMGR, type=gap, weight=0.3),  // 1
    (from=RMHL, to=SIBVR, type=gap, weight=0.9),  // 3
    (from=RMHL, to=SMDDL, type=gap, weight=0.3),  // 1
    (from=RMHR, to=RICR, type=gap, weight=0.3),  // 1
    (from=RMHR, to=RMGR, type=gap, weight=1.2),  // 4
    (from=SAADL, to=RIVR, type=gap, weight=0.3),  // 1
    (from=SAADL, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=SAADL, to=SDQR, type=gap, weight=0.3),  // 1
    (from=SAADL, to=SMBDL, type=gap, weight=0.9),  // 3
    (from=SAADR, to=RIVL, type=gap, weight=0.6),  // 2
    (from=SAADR, to=RMDDR, type=gap, weight=0.3),  // 1
    (from=SAADR, to=RMFL, type=gap, weight=0.3),  // 1
    (from=SAAVL, to=RMDVL, type=gap, weight=0.9),  // 3
    (from=SAAVL, to=SAAVR, type=gap, weight=0.3),  // 1
    (from=SAAVL, to=SABD, type=gap, weight=0.9),  // 3
    (from=SAAVL, to=SMBDR, type=gap, weight=0.6),  // 2
    (from=SAAVL, to=SMBVR, type=gap, weight=5.1),  // 17
    (from=SAAVL, to=SMDVL, type=gap, weight=2.4),  // 8
    (from=SAAVR, to=AVAR, type=gap, weight=0.3),  // 1
    (from=SAAVR, to=DVA, type=gap, weight=0.3),  // 1
    (from=SAAVR, to=RIAR, type=gap, weight=0.3),  // 1
    (from=SAAVR, to=RMDVR, type=gap, weight=2.7),  // 9
    (from=SAAVR, to=RMFL, type=gap, weight=0.3),  // 1
    (from=SAAVR, to=SAAVL, type=gap, weight=0.3),  // 1
    (from=SAAVR, to=SMBDL, type=gap, weight=0.3),  // 1
    (from=SAAVR, to=SMBVL, type=gap, weight=4.8),  // 16
    (from=SAAVR, to=SMDDL, type=gap, weight=1.2),  // 4
    (from=SABD, to=AVAL, type=gap, weight=2.1),  // 7
    (from=SABD, to=SAAVL, type=gap, weight=0.9),  // 3
    (from=SABD, to=VA2, type=gap, weight=3.6),  // 12
    (from=SABD, to=VA3, type=gap, weight=0.6),  // 2
    (from=SABVL, to=AVAR, type=gap, weight=4.5),  // 15
    (from=SABVR, to=AVAL, type=gap, weight=2.4),  // 8
    (from=SABVR, to=AVAR, type=gap, weight=0.6),  // 2
    (from=SABVR, to=DD1, type=gap, weight=0.3),  // 1
    (from=SDQL, to=DVA, type=gap, weight=0.3),  // 1
    (from=SDQL, to=FLPL, type=gap, weight=0.3),  // 1
    (from=SDQL, to=SDQR, type=gap, weight=0.6),  // 2
    (from=SDQL, to=SIADR, type=gap, weight=0.3),  // 1
    (from=SDQR, to=AIBL, type=gap, weight=0.3),  // 1
    (from=SDQR, to=ALMR, type=gap, weight=0.6),  // 2
    (from=SDQR, to=AVBL, type=gap, weight=0.3),  // 1
    (from=SDQR, to=DVA, type=gap, weight=0.3),  // 1
    (from=SDQR, to=RIVL, type=gap, weight=1.5),  // 5
    (from=SDQR, to=RIVR, type=gap, weight=0.9),  // 3
    (from=SDQR, to=SAADL, type=gap, weight=0.3),  // 1
    (from=SDQR, to=SDQL, type=gap, weight=0.6),  // 2
    (from=SDQR, to=SIAVR, type=gap, weight=0.3),  // 1
    (from=SDQR, to=SIBDL, type=gap, weight=0.6),  // 2
    (from=SIADL, to=AVDR, type=gap, weight=0.3),  // 1
    (from=SIADL, to=RIBL, type=gap, weight=0.6),  // 2
    (from=SIADL, to=RIML, type=gap, weight=0.3),  // 1
    (from=SIADL, to=RMDDR, type=gap, weight=0.3),  // 1
    (from=SIADL, to=SIBVR, type=gap, weight=0.3),  // 1
    (from=SIADL, to=SMBDL, type=gap, weight=0.6),  // 2
    (from=SIADR, to=AIBL, type=gap, weight=0.3),  // 1
    (from=SIADR, to=DVA, type=gap, weight=0.3),  // 1
    (from=SIADR, to=FLPL, type=gap, weight=0.3),  // 1
    (from=SIADR, to=RIBR, type=gap, weight=0.9),  // 3
    (from=SIADR, to=RIMR, type=gap, weight=0.3),  // 1
    (from=SIADR, to=SDQL, type=gap, weight=0.3),  // 1
    (from=SIADR, to=SMBDR, type=gap, weight=0.9),  // 3
    (from=SIADR, to=SMDDR, type=gap, weight=0.3),  // 1
    (from=SIAVL, to=AIBR, type=gap, weight=0.3),  // 1
    (from=SIAVL, to=AVHR, type=gap, weight=0.3),  // 1
    (from=SIAVL, to=RIAR, type=gap, weight=0.3),  // 1
    (from=SIAVL, to=RIBL, type=gap, weight=0.3),  // 1
    (from=SIAVL, to=RMDVR, type=gap, weight=0.3),  // 1
    (from=SIAVL, to=SIBDL, type=gap, weight=0.6),  // 2
    (from=SIAVL, to=SIBVL, type=gap, weight=0.6),  // 2
    (from=SIAVR, to=DVA, type=gap, weight=0.3),  // 1
    (from=SIAVR, to=RIAR, type=gap, weight=0.3),  // 1
    (from=SIAVR, to=RIBR, type=gap, weight=0.6),  // 2
    (from=SIAVR, to=RMDL, type=gap, weight=0.3),  // 1
    (from=SIAVR, to=RMDVL, type=gap, weight=0.3),  // 1
    (from=SIAVR, to=SDQR, type=gap, weight=0.3),  // 1
    (from=SIBDL, to=AVBR, type=gap, weight=0.6),  // 2
    (from=SIBDL, to=RIBL, type=gap, weight=1.5),  // 5
    (from=SIBDL, to=SDQR, type=gap, weight=0.6),  // 2
    (from=SIBDL, to=SIAVL, type=gap, weight=0.6),  // 2
    (from=SIBDL, to=SIBVL, type=gap, weight=2.4),  // 8
    (from=SIBDR, to=RIBR, type=gap, weight=0.6),  // 2
    (from=SIBDR, to=RMDDL, type=gap, weight=0.3),  // 1
    (from=SIBDR, to=SIBVL, type=gap, weight=0.9),  // 3
    (from=SIBDR, to=SIBVR, type=gap, weight=3),  // 10
    (from=SIBDR, to=SMBDL, type=gap, weight=1.2),  // 4
    (from=SIBVL, to=AIZR, type=gap, weight=0.3),  // 1
    (from=SIBVL, to=AVBL, type=gap, weight=0.6),  // 2
    (from=SIBVL, to=PVCR, type=gap, weight=0.3),  // 1
    (from=SIBVL, to=RIBL, type=gap, weight=0.3),  // 1
    (from=SIBVL, to=RMDL, type=gap, weight=0.6),  // 2
    (from=SIBVL, to=SIAVL, type=gap, weight=0.6),  // 2
    (from=SIBVL, to=SIBDL, type=gap, weight=2.4),  // 8
    (from=SIBVL, to=SIBDR, type=gap, weight=0.9),  // 3
    (from=SIBVL, to=SIBVR, type=gap, weight=0.3),  // 1
    (from=SIBVL, to=SMBDL, type=gap, weight=0.3),  // 1
    (from=SIBVL, to=SMBVL, type=gap, weight=0.6),  // 2
    (from=SIBVL, to=SMDDL, type=gap, weight=0.9),  // 3
    (from=SIBVL, to=SMDVL, type=gap, weight=0.3),  // 1
    (from=SIBVR, to=AIML, type=gap, weight=0.3),  // 1
    (from=SIBVR, to=RIBL, type=gap, weight=0.6),  // 2
    (from=SIBVR, to=RIBR, type=gap, weight=1.8),  // 6
    (from=SIBVR, to=RIVL, type=gap, weight=0.3),  // 1
    (from=SIBVR, to=RMHL, type=gap, weight=0.9),  // 3
    (from=SIBVR, to=SIADL, type=gap, weight=0.3),  // 1
    (from=SIBVR, to=SIBDR, type=gap, weight=3),  // 10
    (from=SIBVR, to=SIBVL, type=gap, weight=0.3),  // 1
    (from=SIBVR, to=SMBDL, type=gap, weight=0.3),  // 1
    (from=SMBDL, to=AVKL, type=gap, weight=0.6),  // 2
    (from=SMBDL, to=AVKR, type=gap, weight=0.3),  // 1
    (from=SMBDL, to=SAADL, type=gap, weight=0.9),  // 3
    (from=SMBDL, to=SAAVR, type=gap, weight=0.3),  // 1
    (from=SMBDL, to=SIADL, type=gap, weight=0.6),  // 2
    (from=SMBDL, to=SIBDR, type=gap, weight=1.2),  // 4
    (from=SMBDL, to=SIBVL, type=gap, weight=0.3),  // 1
    (from=SMBDL, to=SIBVR, type=gap, weight=0.3),  // 1
    (from=SMBDR, to=ALML, type=gap, weight=0.3),  // 1
    (from=SMBDR, to=ALNL, type=gap, weight=0.9),  // 3
    (from=SMBDR, to=AVKL, type=gap, weight=0.6),  // 2
    (from=SMBDR, to=AVKR, type=gap, weight=2.7),  // 9
    (from=SMBDR, to=RIBR, type=gap, weight=0.6),  // 2
    (from=SMBDR, to=SAAVL, type=gap, weight=0.6),  // 2
    (from=SMBDR, to=SIADR, type=gap, weight=0.9),  // 3
    (from=SMBDR, to=SMBVR, type=gap, weight=0.6),  // 2
    (from=SMBDR, to=SMDDR, type=gap, weight=0.3),  // 1
    (from=SMBVL, to=AVKL, type=gap, weight=1.8),  // 6
    (from=SMBVL, to=SAAVR, type=gap, weight=4.8),  // 16
    (from=SMBVL, to=SIBVL, type=gap, weight=0.6),  // 2
    (from=SMBVR, to=ADFR, type=gap, weight=0.3),  // 1
    (from=SMBVR, to=AIMR, type=gap, weight=0.3),  // 1
    (from=SMBVR, to=AVKL, type=gap, weight=0.6),  // 2
    (from=SMBVR, to=AVKR, type=gap, weight=1.8),  // 6
    (from=SMBVR, to=RMGR, type=gap, weight=0.9),  // 3
    (from=SMBVR, to=SAAVL, type=gap, weight=5.1),  // 17
    (from=SMBVR, to=SMBDR, type=gap, weight=0.6),  // 2
    (from=SMBVR, to=URBR, type=gap, weight=0.3),  // 1
    (from=SMDDL, to=AIBR, type=gap, weight=0.6),  // 2
    (from=SMDDL, to=ALNR, type=gap, weight=0.3),  // 1
    (from=SMDDL, to=RIAR, type=gap, weight=0.3),  // 1
    (from=SMDDL, to=RIBL, type=gap, weight=0.9),  // 3
    (from=SMDDL, to=RIBR, type=gap, weight=1.2),  // 4
    (from=SMDDL, to=RIS, type=gap, weight=0.6),  // 2
    (from=SMDDL, to=RMDDL, type=gap, weight=0.9),  // 3
    (from=SMDDL, to=RMDL, type=gap, weight=0.6),  // 2
    (from=SMDDL, to=RMHL, type=gap, weight=0.3),  // 1
    (from=SMDDL, to=SAAVR, type=gap, weight=1.2),  // 4
    (from=SMDDL, to=SIBVL, type=gap, weight=0.9),  // 3
    (from=SMDDR, to=AIBL, type=gap, weight=0.3),  // 1
    (from=SMDDR, to=ALNL, type=gap, weight=0.6),  // 2
    (from=SMDDR, to=AVER, type=gap, weight=0.3),  // 1
    (from=SMDDR, to=RIBR, type=gap, weight=0.6),  // 2
    (from=SMDDR, to=RIS, type=gap, weight=1.5),  // 5
    (from=SMDDR, to=RMDDR, type=gap, weight=0.3),  // 1
    (from=SMDDR, to=SIADR, type=gap, weight=0.3),  // 1
    (from=SMDDR, to=SMBDR, type=gap, weight=0.3),  // 1
    (from=SMDDR, to=SMDVL, type=gap, weight=0.3),  // 1
    (from=SMDDR, to=VD1, type=gap, weight=1.5),  // 5
    (from=SMDVL, to=ALNL, type=gap, weight=0.3),  // 1
    (from=SMDVL, to=RIAL, type=gap, weight=1.2),  // 4
    (from=SMDVL, to=RIS, type=gap, weight=0.6),  // 2
    (from=SMDVL, to=RIVL, type=gap, weight=0.6),  // 2
    (from=SMDVL, to=RMEV, type=gap, weight=0.3),  // 1
    (from=SMDVL, to=SAAVL, type=gap, weight=2.4),  // 8
    (from=SMDVL, to=SIBVL, type=gap, weight=0.3),  // 1
    (from=SMDVL, to=SMDDR, type=gap, weight=0.3),  // 1
    (from=SMDVR, to=ADFR, type=gap, weight=0.6),  // 2
    (from=SMDVR, to=AVEL, type=gap, weight=0.3),  // 1
    (from=SMDVR, to=RIAR, type=gap, weight=0.3),  // 1
    (from=SMDVR, to=RIVR, type=gap, weight=2.4),  // 8
    (from=SMDVR, to=RMDVR, type=gap, weight=2.4),  // 8
    (from=URADL, to=IL2DL, type=gap, weight=0.3),  // 1
    (from=URADR, to=IL2DR, type=gap, weight=0.3),  // 1
    (from=URADR, to=URYDR, type=gap, weight=0.3),  // 1
    (from=URAVL, to=CEPVL, type=gap, weight=0.9),  // 3
    (from=URAVL, to=IL2L, type=gap, weight=0.3),  // 1
    (from=URAVL, to=IL2VL, type=gap, weight=0.9),  // 3
    (from=URAVL, to=PVT, type=gap, weight=0.3),  // 1
    (from=URAVL, to=RIPL, type=gap, weight=0.3),  // 1
    (from=URAVR, to=IL1VR, type=gap, weight=1.2),  // 4
    (from=URBL, to=ADFL, type=gap, weight=0.3),  // 1
    (from=URBL, to=AFDL, type=gap, weight=2.7),  // 9
    (from=URBL, to=IL1L, type=gap, weight=0.6),  // 2
    (from=URBL, to=IL2L, type=gap, weight=1.2),  // 4
    (from=URBL, to=OLQDL, type=gap, weight=0.9),  // 3
    (from=URBR, to=AFDR, type=gap, weight=0.6),  // 2
    (from=URBR, to=IL2R, type=gap, weight=1.2),  // 4
    (from=URBR, to=OLQDR, type=gap, weight=2.1),  // 7
    (from=URBR, to=OLQVR, type=gap, weight=1.5),  // 5
    (from=URBR, to=SMBVR, type=gap, weight=0.3),  // 1
    (from=URXL, to=IL2L, type=gap, weight=0.3),  // 1
    (from=URXL, to=RMGL, type=gap, weight=0.9),  // 3
    (from=URXR, to=AUAR, type=gap, weight=0.9),  // 3
    (from=URXR, to=IL2R, type=gap, weight=1.2),  // 4
    (from=URXR, to=RICR, type=gap, weight=0.3),  // 1
    (from=URXR, to=RMGR, type=gap, weight=1.5),  // 5
    (from=URYDL, to=AVAL, type=gap, weight=0.6),  // 2
    (from=URYDL, to=RIGL, type=gap, weight=1.2),  // 4
    (from=URYDR, to=AVAR, type=gap, weight=1.5),  // 5
    (from=URYDR, to=RIGR, type=gap, weight=0.9),  // 3
    (from=URYDR, to=URADR, type=gap, weight=0.3),  // 1
    (from=URYVL, to=RIGL, type=gap, weight=0.9),  // 3
    (from=URYVR, to=AVAL, type=gap, weight=0.6),  // 2
    (from=VA1, to=AVAL, type=gap, weight=1.5),  // 5
    (from=VA1, to=AVAR, type=gap, weight=2.1),  // 7
    (from=VA1, to=DA2, type=gap, weight=2.7),  // 9
    (from=VA10, to=AVAL, type=gap, weight=1.8),  // 6
    (from=VA10, to=AVAR, type=gap, weight=1.2),  // 4
    (from=VA10, to=AVDL, type=gap, weight=0.3),  // 1
    (from=VA10, to=DA8, type=gap, weight=0.6),  // 2
    (from=VA10, to=DA9, type=gap, weight=0.3),  // 1
    (from=VA10, to=DB7, type=gap, weight=0.3),  // 1
    (from=VA10, to=PVDL, type=gap, weight=0.3),  // 1
    (from=VA11, to=AS11, type=gap, weight=0.3),  // 1
    (from=VA11, to=AVAL, type=gap, weight=0.6),  // 2
    (from=VA11, to=AVAR, type=gap, weight=4.8),  // 16
    (from=VA11, to=AVBL, type=gap, weight=0.3),  // 1
    (from=VA11, to=AVBR, type=gap, weight=0.9),  // 3
    (from=VA11, to=AVFL, type=gap, weight=0.3),  // 1
    (from=VA11, to=AVHR, type=gap, weight=0.3),  // 1
    (from=VA11, to=AVJR, type=gap, weight=0.6),  // 2
    (from=VA11, to=DA9, type=gap, weight=0.9),  // 3
    (from=VA11, to=DVA, type=gap, weight=0.3),  // 1
    (from=VA11, to=PVCR, type=gap, weight=0.225),  // 3; tuned x0.25
    (from=VA11, to=PVPL, type=gap, weight=1.8),  // 6
    (from=VA11, to=VA12, type=gap, weight=0.3),  // 1
    (from=VA11, to=VB10, type=gap, weight=0.9),  // 3
    (from=VA12, to=AS10, type=gap, weight=0.9),  // 3
    (from=VA12, to=AVAR, type=gap, weight=0.9),  // 3
    (from=VA12, to=DA8, type=gap, weight=1.8),  // 6
    (from=VA12, to=DA9, type=gap, weight=0.3),  // 1
    (from=VA12, to=DD6, type=gap, weight=2.1),  // 7
    (from=VA12, to=PHCL, type=gap, weight=0.3),  // 1
    (from=VA12, to=PVCL, type=gap, weight=1.35),  // 18; tuned x0.25
    (from=VA12, to=PVCR, type=gap, weight=0.6),  // 8; tuned x0.25
    (from=VA12, to=PVPL, type=gap, weight=0.3),  // 1
    (from=VA12, to=VA11, type=gap, weight=0.3),  // 1
    (from=VA12, to=VB11, type=gap, weight=2.1),  // 7
    (from=VA12, to=VD12, type=gap, weight=2.4),  // 8
    (from=VA12, to=VD13, type=gap, weight=1.8),  // 6
    (from=VA2, to=AVAL, type=gap, weight=3.9),  // 13
    (from=VA2, to=DA3, type=gap, weight=0.3),  // 1
    (from=VA2, to=PLNL, type=gap, weight=0.6),  // 2
    (from=VA2, to=SABD, type=gap, weight=3.6),  // 12
    (from=VA2, to=VA6, type=gap, weight=0.3),  // 1
    (from=VA2, to=VD2, type=gap, weight=0.3),  // 1
    (from=VA3, to=AS1, type=gap, weight=0.9),  // 3
    (from=VA3, to=AS2, type=gap, weight=0.6),  // 2
    (from=VA3, to=AVAL, type=gap, weight=1.8),  // 6
    (from=VA3, to=AVAR, type=gap, weight=0.9),  // 3
    (from=VA3, to=DA4, type=gap, weight=0.3),  // 1
    (from=VA3, to=SABD, type=gap, weight=0.6),  // 2
    (from=VA3, to=VD3, type=gap, weight=0.3),  // 1
    (from=VA4, to=AS2, type=gap, weight=2.7),  // 9
    (from=VA4, to=AVAL, type=gap, weight=1.8),  // 6
    (from=VA4, to=AVAR, type=gap, weight=0.9),  // 3
    (from=VA4, to=VA7, type=gap, weight=0.3),  // 1
    (from=VA4, to=VB3, type=gap, weight=0.3),  // 1
    (from=VA5, to=AVAL, type=gap, weight=1.5),  // 5
    (from=VA5, to=AVAR, type=gap, weight=1.2),  // 4
    (from=VA6, to=AS1, type=gap, weight=0.9),  // 3
    (from=VA6, to=AVAL, type=gap, weight=3.9),  // 13
    (from=VA6, to=DA2, type=gap, weight=0.9),  // 3
    (from=VA6, to=DA3, type=gap, weight=0.3),  // 1
    (from=VA6, to=VA2, type=gap, weight=0.3),  // 1
    (from=VA7, to=AVAL, type=gap, weight=0.6),  // 2
    (from=VA7, to=AVAR, type=gap, weight=1.5),  // 5
    (from=VA7, to=VA4, type=gap, weight=0.3),  // 1
    (from=VA8, to=AVAL, type=gap, weight=0.6),  // 2
    (from=VA8, to=AVAR, type=gap, weight=0.6),  // 2
    (from=VA9, to=AVAL, type=gap, weight=1.2),  // 4
    (from=VA9, to=AVAR, type=gap, weight=1.5),  // 5
    (from=VB1, to=AVBL, type=gap, weight=0.3),  // 1
    (from=VB1, to=AVFR, type=gap, weight=0.3),  // 1
    (from=VB1, to=VB2, type=gap, weight=0.6),  // 2
    (from=VB10, to=AVBL, type=gap, weight=0.9),  // 3
    (from=VB10, to=AVBR, type=gap, weight=1.2),  // 4
    (from=VB10, to=AVKL, type=gap, weight=0.3),  // 1
    (from=VB10, to=PDEL, type=gap, weight=0.3),  // 1
    (from=VB10, to=PDER, type=gap, weight=1.2),  // 4
    (from=VB10, to=PVCL, type=gap, weight=0.6),  // 2
    (from=VB10, to=PVCR, type=gap, weight=0.3),  // 1
    (from=VB10, to=VA11, type=gap, weight=0.9),  // 3
    (from=VB10, to=VB11, type=gap, weight=1.2),  // 4
    (from=VB10, to=VB9, type=gap, weight=1.5),  // 5
    (from=VB10, to=VD11, type=gap, weight=0.3),  // 1
    (from=VB10, to=VD12, type=gap, weight=0.3),  // 1
    (from=VB11, to=AS11, type=gap, weight=0.3),  // 1
    (from=VB11, to=AVAL, type=gap, weight=0.6),  // 2
    (from=VB11, to=AVBL, type=gap, weight=1.5),  // 5
    (from=VB11, to=AVBR, type=gap, weight=1.8),  // 6
    (from=VB11, to=DA9, type=gap, weight=0.3),  // 1
    (from=VB11, to=PDEL, type=gap, weight=1.2),  // 4
    (from=VB11, to=PVCL, type=gap, weight=1.2),  // 4
    (from=VB11, to=PVCR, type=gap, weight=0.6),  // 2
    (from=VB11, to=VA12, type=gap, weight=2.1),  // 7
    (from=VB11, to=VB10, type=gap, weight=1.2),  // 4
    (from=VB2, to=AVBL, type=gap, weight=4.2),  // 14
    (from=VB2, to=AVBR, type=gap, weight=1.8),  // 6
    (from=VB2, to=VB1, type=gap, weight=0.6),  // 2
    (from=VB2, to=VB3, type=gap, weight=3),  // 10
    (from=VB2, to=VB4, type=gap, weight=0.3),  // 1
    (from=VB3, to=AVBR, type=gap, weight=2.1),  // 7
    (from=VB3, to=DB1, type=gap, weight=1.5),  // 5
    (from=VB3, to=VA4, type=gap, weight=0.3),  // 1
    (from=VB3, to=VB2, type=gap, weight=3),  // 10
    (from=VB3, to=VB4, type=gap, weight=0.3),  // 1
    (from=VB4, to=AVBL, type=gap, weight=0.9),  // 3
    (from=VB4, to=AVBR, type=gap, weight=1.5),  // 5
    (from=VB4, to=DB2, type=gap, weight=0.3),  // 1
    (from=VB4, to=DVA, type=gap, weight=0.3),  // 1
    (from=VB4, to=VB2, type=gap, weight=0.3),  // 1
    (from=VB4, to=VB3, type=gap, weight=0.3),  // 1
    (from=VB4, to=VB5, type=gap, weight=0.3),  // 1
    (from=VB5, to=AVBL, type=gap, weight=0.9),  // 3
    (from=VB5, to=AVBR, type=gap, weight=0.9),  // 3
    (from=VB5, to=VB4, type=gap, weight=0.3),  // 1
    (from=VB5, to=VB6, type=gap, weight=1.5),  // 5
    (from=VB6, to=AVBL, type=gap, weight=0.9),  // 3
    (from=VB6, to=AVBR, type=gap, weight=1.2),  // 4
    (from=VB6, to=DB3, type=gap, weight=0.3),  // 1
    (from=VB6, to=VB5, type=gap, weight=1.5),  // 5
    (from=VB6, to=VB7, type=gap, weight=1.5),  // 5
    (from=VB7, to=AVBL, type=gap, weight=1.2),  // 4
    (from=VB7, to=AVBR, type=gap, weight=0.9),  // 3
    (from=VB7, to=VB6, type=gap, weight=1.5),  // 5
    (from=VB7, to=VB8, type=gap, weight=1.5),  // 5
    (from=VB8, to=AVBL, type=gap, weight=0.9),  // 3
    (from=VB8, to=AVBR, type=gap, weight=1.2),  // 4
    (from=VB8, to=VB7, type=gap, weight=1.5),  // 5
    (from=VB8, to=VB9, type=gap, weight=1.5),  // 5
    (from=VB9, to=AVBL, type=gap, weight=1.2),  // 4
    (from=VB9, to=AVBR, type=gap, weight=0.9),  // 3
    (from=VB9, to=PDER, type=gap, weight=2.1),  // 7
    (from=VB9, to=VB10, type=gap, weight=1.5),  // 5
    (from=VB9, to=VB8, type=gap, weight=1.5),  // 5
    (from=VC1, to=DD1, type=gap, weight=0.3),  // 1
    (from=VC1, to=PVPR, type=gap, weight=0.3),  // 1
    (from=VC1, to=VC2, type=gap, weight=3.6),  // 12
    (from=VC1, to=VC3, type=gap, weight=2.1),  // 7
    (from=VC2, to=VC1, type=gap, weight=3.6),  // 12
    (from=VC2, to=VC2, type=gap, weight=0.3, self=true),  // 1
    (from=VC2, to=VC3, type=gap, weight=0.9),  // 3
    (from=VC2, to=VD1, type=gap, weight=0.3),  // 1
    (from=VC3, to=PVT, type=gap, weight=0.3),  // 1
    (from=VC3, to=VC1, type=gap, weight=2.1),  // 7
    (from=VC3, to=VC2, type=gap, weight=0.9),  // 3
    (from=VC3, to=VC4, type=gap, weight=1.2),  // 4
    (from=VC4, to=VC3, type=gap, weight=1.2),  // 4
    (from=VC4, to=VC5, type=gap, weight=1.2),  // 4
    (from=VC5, to=AVFL, type=gap, weight=0.3),  // 1
    (from=VC5, to=VC4, type=gap, weight=1.2),  // 4
    (from=VC5, to=VC6, type=gap, weight=1.2),  // 4
    (from=VC6, to=AVL, type=gap, weight=0.6),  // 2
    (from=VC6, to=DVC, type=gap, weight=0.3),  // 1
    (from=VC6, to=PVNR, type=gap, weight=0.3),  // 1
    (from=VC6, to=PVPR, type=gap, weight=0.3),  // 1
    (from=VC6, to=PVT, type=gap, weight=0.6),  // 2
    (from=VC6, to=VC5, type=gap, weight=1.2),  // 4
    (from=VC6, to=VD12, type=gap, weight=0.3),  // 1
    (from=VD1, to=DVC, type=gap, weight=0.6),  // 2
    (from=VD1, to=RIGL, type=gap, weight=0.9),  // 3
    (from=VD1, to=RIGR, type=gap, weight=0.6),  // 2
    (from=VD1, to=SMDDR, type=gap, weight=1.5),  // 5
    (from=VD1, to=VC2, type=gap, weight=0.3),  // 1
    (from=VD1, to=VD2, type=gap, weight=1.2),  // 4
    (from=VD10, to=VD11, type=gap, weight=1.8),  // 6
    (from=VD10, to=VD9, type=gap, weight=1.8),  // 6
    (from=VD11, to=AVAR, type=gap, weight=0.3),  // 1
    (from=VD11, to=AVL, type=gap, weight=0.3),  // 1
    (from=VD11, to=DA7, type=gap, weight=0.6),  // 2
    (from=VD11, to=DD6, type=gap, weight=0.9),  // 3
    (from=VD11, to=DVB, type=gap, weight=0.6),  // 2
    (from=VD11, to=DVC, type=gap, weight=0.3),  // 1
    (from=VD11, to=PVPL, type=gap, weight=0.3),  // 1
    (from=VD11, to=PVT, type=gap, weight=0.9),  // 3
    (from=VD11, to=VB10, type=gap, weight=0.3),  // 1
    (from=VD11, to=VD10, type=gap, weight=1.8),  // 6
    (from=VD11, to=VD12, type=gap, weight=1.8),  // 6
    (from=VD12, to=AVFL, type=gap, weight=0.9),  // 3
    (from=VD12, to=AVHL, type=gap, weight=2.4),  // 8
    (from=VD12, to=AVHR, type=gap, weight=3.9),  // 13
    (from=VD12, to=AVL, type=gap, weight=0.6),  // 2
    (from=VD12, to=DD6, type=gap, weight=4.2),  // 14
    (from=VD12, to=PVCR, type=gap, weight=0.3),  // 1
    (from=VD12, to=PVNL, type=gap, weight=0.3),  // 1
    (from=VD12, to=PVPR, type=gap, weight=6),  // 35
    (from=VD12, to=PVT, type=gap, weight=1.2),  // 4
    (from=VD12, to=PVWL, type=gap, weight=1.8),  // 6
    (from=VD12, to=VA12, type=gap, weight=2.4),  // 8
    (from=VD12, to=VB10, type=gap, weight=0.3),  // 1
    (from=VD12, to=VC6, type=gap, weight=0.3),  // 1
    (from=VD12, to=VD11, type=gap, weight=1.8),  // 6
    (from=VD12, to=VD13, type=gap, weight=1.8),  // 6
    (from=VD13, to=AVL, type=gap, weight=1.5),  // 5
    (from=VD13, to=DA9, type=gap, weight=0.6),  // 2
    (from=VD13, to=DD6, type=gap, weight=0.6),  // 2
    (from=VD13, to=DVB, type=gap, weight=1.5),  // 5
    (from=VD13, to=DVC, type=gap, weight=0.3),  // 1
    (from=VD13, to=PDB, type=gap, weight=1.2),  // 4
    (from=VD13, to=PVCL, type=gap, weight=0.3),  // 1
    (from=VD13, to=PVNR, type=gap, weight=0.3),  // 1
    (from=VD13, to=PVPL, type=gap, weight=3.3),  // 11
    (from=VD13, to=PVR, type=gap, weight=0.3),  // 1
    (from=VD13, to=PVT, type=gap, weight=5.1),  // 17
    (from=VD13, to=PVWL, type=gap, weight=0.3),  // 1
    (from=VD13, to=PVWR, type=gap, weight=0.6),  // 2
    (from=VD13, to=VA12, type=gap, weight=1.8),  // 6
    (from=VD13, to=VD12, type=gap, weight=1.8),  // 6
    (from=VD2, to=AS1, type=gap, weight=6),  // 23
    (from=VD2, to=DD1, type=gap, weight=0.9),  // 3
    (from=VD2, to=VA2, type=gap, weight=0.3),  // 1
    (from=VD2, to=VD1, type=gap, weight=1.2),  // 4
    (from=VD2, to=VD2, type=gap, weight=0.9, self=true),  // 3
    (from=VD2, to=VD3, type=gap, weight=2.1),  // 7
    (from=VD3, to=DD1, type=gap, weight=1.2),  // 4
    (from=VD3, to=DD2, type=gap, weight=0.3),  // 1
    (from=VD3, to=VA3, type=gap, weight=0.3),  // 1
    (from=VD3, to=VD2, type=gap, weight=2.1),  // 7
    (from=VD3, to=VD4, type=gap, weight=1.8),  // 6
    (from=VD4, to=DD2, type=gap, weight=0.6),  // 2
    (from=VD4, to=VD3, type=gap, weight=1.8),  // 6
    (from=VD4, to=VD5, type=gap, weight=0.3),  // 1
    (from=VD5, to=DD2, type=gap, weight=0.3),  // 1
    (from=VD5, to=VD4, type=gap, weight=0.3),  // 1
    (from=VD5, to=VD6, type=gap, weight=3),  // 10
    (from=VD6, to=PDEL, type=gap, weight=0.6),  // 2
    (from=VD6, to=VD5, type=gap, weight=3),  // 10
    (from=VD6, to=VD7, type=gap, weight=4.5),  // 15
    (from=VD7, to=VD6, type=gap, weight=4.5),  // 15
    (from=VD7, to=VD8, type=gap, weight=1.8),  // 6
    (from=VD8, to=VD7, type=gap, weight=1.8),  // 6
    (from=VD8, to=VD9, type=gap, weight=1.8),  // 6
    (from=VD9, to=PDER, type=gap, weight=1.5),  // 5
    (from=VD9, to=PVDR, type=gap, weight=0.3),  // 1
    (from=VD9, to=PVM, type=gap, weight=0.3),  // 1
    (from=VD9, to=VD10, type=gap, weight=1.8),  // 6
    (from=VD9, to=VD8, type=gap, weight=1.8),  // 6
    // Neurons onto body muscles: weight from the synapse count.
    (from=ADER, to=MDR4, type=neuromuscular, weight=1),  // 1
    (from=AIZL, to=MVL7, type=neuromuscular, weight=1),  // 1
    (from=AS1, to=MDL6, type=neuromuscular, weight=4),  // 4
    (from=AS1, to=MDL7, type=neuromuscular, weight=6),  // 6
    (from=AS1, to=MDR6, type=neuromuscular, weight=10),  // 10
    (from=AS1, to=MDR7, type=neuromuscular, weight=10),  // 10
    (from=AS2, to=MDL7, type=neuromuscular, weight=2),  // 2
    (from=AS2, to=MDL8, type=neuromuscular, weight=5),  // 5
    (from=AS2, to=MDL9, type=neuromuscular, weight=6),  // 6
    (from=AS2, to=MDR7, type=neuromuscular, weight=3),  // 3
    (from=AS2, to=MDR8, type=neuromuscular, weight=4),  // 4
    (from=AS2, to=MDR9, type=neuromuscular, weight=2),  // 2
    (from=AS3, to=MDL9, type=neuromuscular, weight=1),  // 1
    (from=AS3, to=MDL10, type=neuromuscular, weight=7),  // 7
    (from=AS3, to=MDR9, type=neuromuscular, weight=8),  // 8
    (from=AS3, to=MDR10, type=neuromuscular, weight=5),  // 5
    (from=AS4, to=MDL10, type=neuromuscular, weight=5),  // 5
    (from=AS4, to=MDL11, type=neuromuscular, weight=5),  // 5
    (from=AS4, to=MDL12, type=neuromuscular, weight=2),  // 2
    (from=AS4, to=MDR11, type=neuromuscular, weight=4),  // 4
    (from=AS4, to=MDR12, type=neuromuscular, weight=5),  // 5
    (from=AS5, to=MDL11, type=neuromuscular, weight=2),  // 2
    (from=AS5, to=MDL12, type=neuromuscular, weight=8),  // 8
    (from=AS5, to=MDR12, type=neuromuscular, weight=2),  // 2
    (from=AS6, to=MDL13, type=neuromuscular, weight=2),  // 2
    (from=AS6, to=MDL14, type=neuromuscular, weight=3),  // 3
    (from=AS6, to=MDR13, type=neuromuscular, weight=5),  // 5
    (from=AS6, to=MDR14, type=neuromuscular, weight=9),  // 9
    (from=AS7, to=MDL15, type=neuromuscular, weight=2),  // 2
    (from=AS7, to=MDL16, type=neuromuscular, weight=3),  // 3
    (from=AS7, to=MDR15, type=neuromuscular, weight=2),  // 2
    (from=AS7, to=MDR16, type=neuromuscular, weight=3),  // 3
    (from=AS8, to=MDL17, type=neuromuscular, weight=2),  // 2
    (from=AS8, to=MDL18, type=neuromuscular, weight=3),  // 3
    (from=AS8, to=MDR17, type=neuromuscular, weight=2),  // 2
    (from=AS8, to=MDR18, type=neuromuscular, weight=3),  // 3
    (from=AS9, to=MDL19, type=neuromuscular, weight=3),  // 3
    (from=AS9, to=MDL20, type=neuromuscular, weight=2),  // 2
    (from=AS9, to=MDR19, type=neuromuscular, weight=2),  // 2
    (from=AS9, to=MDR20, type=neuromuscular, weight=3),  // 3
    (from=AS10, to=MDL20, type=neuromuscular, weight=3),  // 3
    (from=AS10, to=MDL21, type=neuromuscular, weight=2),  // 2
    (from=AS10, to=MDR21, type=neuromuscular, weight=3),  // 3
    (from=AS10, to=MDR22, type=neuromuscular, weight=2),  // 2
    (from=AS11, to=MDL21, type=neuromuscular, weight=3),  // 3
    (from=AS11, to=MDL22, type=neuromuscular, weight=2),  // 2
    (from=AS11, to=MDR22, type=neuromuscular, weight=3),  // 3
    (from=AS11, to=MDR23, type=neuromuscular, weight=2),  // 2
    (from=AVBR, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=AVFL, to=MVL10, type=neuromuscular, weight=1),  // 1
    (from=AVFL, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=AVFL, to=MVL13, type=neuromuscular, weight=1),  // 1
    (from=AVFR, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=AVFR, to=MVL12, type=neuromuscular, weight=1),  // 1
    (from=AVFR, to=MVR10, type=neuromuscular, weight=1),  // 1
    (from=AVFR, to=MVR14, type=neuromuscular, weight=2),  // 2
    (from=AVG, to=MVL10, type=neuromuscular, weight=1),  // 1
    (from=AVG, to=MVL11, type=neuromuscular, weight=2),  // 2
    (from=AVG, to=MVL16, type=neuromuscular, weight=2),  // 2
    (from=AVHR, to=MVR9, type=neuromuscular, weight=1),  // 1
    (from=AVKL, to=MVL11, type=neuromuscular, weight=3),  // 3
    (from=AVKL, to=MVR6, type=neuromuscular, weight=2),  // 2
    (from=AVKR, to=MVL9, type=neuromuscular, weight=2),  // 2
    (from=AVKR, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=AVL, to=MVL10, type=neuromuscular, weight=5),  // 5
    (from=AVL, to=MVL11, type=neuromuscular, weight=4),  // 4
    (from=AVL, to=MVL12, type=neuromuscular, weight=1),  // 1
    (from=AVL, to=MVL15, type=neuromuscular, weight=1),  // 1
    (from=AVL, to=MVR8, type=neuromuscular, weight=4),  // 4
    (from=BDUL, to=MDL5, type=neuromuscular, weight=3),  // 3
    (from=BDUR, to=MDR6, type=neuromuscular, weight=1),  // 1
    (from=CEPDL, to=MDL5, type=neuromuscular, weight=2),  // 2
    (from=CEPDR, to=MDR3, type=neuromuscular, weight=5),  // 5
    (from=CEPDR, to=MDR5, type=neuromuscular, weight=2),  // 2
    (from=CEPVL, to=MVL5, type=neuromuscular, weight=1),  // 1
    (from=CEPVL, to=MVL7, type=neuromuscular, weight=2),  // 2
    (from=CEPVR, to=MVR3, type=neuromuscular, weight=1),  // 1
    (from=CEPVR, to=MVR5, type=neuromuscular, weight=2),  // 2
    (from=CEPVR, to=MVR8, type=neuromuscular, weight=2),  // 2
    (from=DA1, to=MDL6, type=neuromuscular, weight=9),  // 9
    (from=DA1, to=MDL7, type=neuromuscular, weight=8),  // 8
    (from=DA1, to=MDL8, type=neuromuscular, weight=3),  // 3
    (from=DA1, to=MDR6, type=neuromuscular, weight=8),  // 8
    (from=DA1, to=MDR7, type=neuromuscular, weight=9),  // 9
    (from=DA2, to=MDL7, type=neuromuscular, weight=1),  // 1
    (from=DA2, to=MDL8, type=neuromuscular, weight=5),  // 5
    (from=DA2, to=MDL9, type=neuromuscular, weight=4),  // 4
    (from=DA2, to=MDL10, type=neuromuscular, weight=2),  // 2
    (from=DA2, to=MDR7, type=neuromuscular, weight=3),  // 3
    (from=DA2, to=MDR8, type=neuromuscular, weight=6),  // 6
    (from=DA2, to=MDR9, type=neuromuscular, weight=7),  // 7
    (from=DA3, to=MDL9, type=neuromuscular, weight=3),  // 3
    (from=DA3, to=MDL10, type=neuromuscular, weight=12),  // 17
    (from=DA3, to=MDL11, type=neuromuscular, weight=12),  // 12
    (from=DA3, to=MDR9, type=neuromuscular, weight=3),  // 3
    (from=DA3, to=MDR10, type=neuromuscular, weight=12),  // 14
    (from=DA3, to=MDR11, type=neuromuscular, weight=4),  // 4
    (from=DA3, to=MDR12, type=neuromuscular, weight=2),  // 2
    (from=DA4, to=MDL11, type=neuromuscular, weight=6),  // 6
    (from=DA4, to=MDL12, type=neuromuscular, weight=10),  // 10
    (from=DA4, to=MDL13, type=neuromuscular, weight=1),  // 1
    (from=DA4, to=MDR11, type=neuromuscular, weight=5),  // 5
    (from=DA4, to=MDR12, type=neuromuscular, weight=4),  // 4
    (from=DA4, to=MDR13, type=neuromuscular, weight=9),  // 9
    (from=DA5, to=MDL12, type=neuromuscular, weight=1),  // 1
    (from=DA5, to=MDL13, type=neuromuscular, weight=10),  // 10
    (from=DA5, to=MDL14, type=neuromuscular, weight=7),  // 7
    (from=DA5, to=MDR12, type=neuromuscular, weight=2),  // 2
    (from=DA5, to=MDR13, type=neuromuscular, weight=7),  // 7
    (from=DA5, to=MDR14, type=neuromuscular, weight=8),  // 8
    (from=DA6, to=MDL11, type=neuromuscular, weight=1),  // 1
    (from=DA6, to=MDL12, type=neuromuscular, weight=1),  // 1
    (from=DA6, to=MDL13, type=neuromuscular, weight=5),  // 5
    (from=DA6, to=MDL14, type=neuromuscular, weight=4),  // 4
    (from=DA6, to=MDL15, type=neuromuscular, weight=4),  // 4
    (from=DA6, to=MDL16, type=neuromuscular, weight=4),  // 4
    (from=DA6, to=MDR10, type=neuromuscular, weight=1),  // 1
    (from=DA6, to=MDR11, type=neuromuscular, weight=1),  // 1
    (from=DA6, to=MDR12, type=neuromuscular, weight=1),  // 1
    (from=DA6, to=MDR13, type=neuromuscular, weight=5),  // 5
    (from=DA6, to=MDR14, type=neuromuscular, weight=4),  // 4
    (from=DA6, to=MDR15, type=neuromuscular, weight=4),  // 4
    (from=DA6, to=MDR16, type=neuromuscular, weight=4),  // 4
    (from=DA7, to=MDL14, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDL15, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDL16, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDL17, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDL18, type=neuromuscular, weight=4),  // 4
    (from=DA7, to=MDL19, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDR14, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDR15, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDR16, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDR17, type=neuromuscular, weight=3),  // 3
    (from=DA7, to=MDR18, type=neuromuscular, weight=4),  // 4
    (from=DA7, to=MDR19, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDL16, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDL17, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDL18, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDL19, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDL20, type=neuromuscular, weight=4),  // 4
    (from=DA8, to=MDL21, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDR16, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDR17, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDR18, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDR19, type=neuromuscular, weight=3),  // 3
    (from=DA8, to=MDR20, type=neuromuscular, weight=4),  // 4
    (from=DA8, to=MDR21, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDL19, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDL20, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDL21, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDL22, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDL23, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDL24, type=neuromuscular, weight=4),  // 4
    (from=DA9, to=MDR19, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDR20, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDR21, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDR22, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDR23, type=neuromuscular, weight=3),  // 3
    (from=DA9, to=MDR24, type=neuromuscular, weight=4),  // 4
    (from=DB1, to=MDL6, type=neuromuscular, weight=3),  // 3
    (from=DB1, to=MDL8, type=neuromuscular, weight=3),  // 3
    (from=DB1, to=MDL9, type=neuromuscular, weight=6),  // 6
    (from=DB1, to=MDR8, type=neuromuscular, weight=6),  // 6
    (from=DB1, to=MDR9, type=neuromuscular, weight=2),  // 2
    (from=DB2, to=MDL9, type=neuromuscular, weight=2),  // 2
    (from=DB2, to=MDL10, type=neuromuscular, weight=4),  // 4
    (from=DB2, to=MDL11, type=neuromuscular, weight=5),  // 5
    (from=DB2, to=MDL12, type=neuromuscular, weight=1),  // 1
    (from=DB2, to=MDR9, type=neuromuscular, weight=1),  // 1
    (from=DB2, to=MDR10, type=neuromuscular, weight=6),  // 6
    (from=DB2, to=MDR11, type=neuromuscular, weight=8),  // 8
    (from=DB3, to=MDL11, type=neuromuscular, weight=6),  // 6
    (from=DB3, to=MDL12, type=neuromuscular, weight=1),  // 1
    (from=DB3, to=MDL13, type=neuromuscular, weight=3),  // 3
    (from=DB3, to=MDL14, type=neuromuscular, weight=1),  // 1
    (from=DB3, to=MDR11, type=neuromuscular, weight=2),  // 2
    (from=DB3, to=MDR12, type=neuromuscular, weight=12),  // 13
    (from=DB3, to=MDR13, type=neuromuscular, weight=1),  // 1
    (from=DB4, to=MDL13, type=neuromuscular, weight=4),  // 4
    (from=DB4, to=MDL14, type=neuromuscular, weight=1),  // 1
    (from=DB4, to=MDL15, type=neuromuscular, weight=3),  // 3
    (from=DB4, to=MDL16, type=neuromuscular, weight=3),  // 3
    (from=DB4, to=MDR13, type=neuromuscular, weight=3),  // 3
    (from=DB4, to=MDR14, type=neuromuscular, weight=5),  // 5
    (from=DB4, to=MDR15, type=neuromuscular, weight=3),  // 3
    (from=DB4, to=MDR16, type=neuromuscular, weight=3),  // 3
    (from=DB5, to=MDL14, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDL15, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDL16, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDL17, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDL18, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDL19, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDR14, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDR15, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDR16, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDR17, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDR18, type=neuromuscular, weight=2),  // 2
    (from=DB5, to=MDR19, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDL16, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDL17, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDL18, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDL19, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDL20, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDL21, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDR16, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDR17, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDR18, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDR19, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDR20, type=neuromuscular, weight=2),  // 2
    (from=DB6, to=MDR21, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDL19, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDL20, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDL21, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDL22, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDL23, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDL24, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDR19, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDR20, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDR21, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDR22, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDR23, type=neuromuscular, weight=2),  // 2
    (from=DB7, to=MDR24, type=neuromuscular, weight=2),  // 2
    (from=DD1, to=MDL6, type=neuromuscular, weight=1),  // 1
    (from=DD1, to=MDL7, type=neuromuscular, weight=4),  // 4
    (from=DD1, to=MDL8, type=neuromuscular, weight=9),  // 9
    (from=DD1, to=MDL9, type=neuromuscular, weight=12),  // 13
    (from=DD1, to=MDR6, type=neuromuscular, weight=3),  // 3
    (from=DD1, to=MDR7, type=neuromuscular, weight=2),  // 2
    (from=DD1, to=MDR8, type=neuromuscular, weight=10),  // 10
    (from=DD1, to=MDR9, type=neuromuscular, weight=8),  // 8
    (from=DD1, to=MDR10, type=neuromuscular, weight=2),  // 2
    (from=DD2, to=MDL10, type=neuromuscular, weight=4),  // 4
    (from=DD2, to=MDL11, type=neuromuscular, weight=9),  // 9
    (from=DD2, to=MDL12, type=neuromuscular, weight=6),  // 6
    (from=DD2, to=MDR10, type=neuromuscular, weight=2),  // 2
    (from=DD2, to=MDR11, type=neuromuscular, weight=10),  // 10
    (from=DD2, to=MDR12, type=neuromuscular, weight=1),  // 1
    (from=DD3, to=MDL12, type=neuromuscular, weight=4),  // 4
    (from=DD3, to=MDL13, type=neuromuscular, weight=6),  // 6
    (from=DD3, to=MDL14, type=neuromuscular, weight=2),  // 2
    (from=DD3, to=MDL15, type=neuromuscular, weight=5),  // 5
    (from=DD3, to=MDR11, type=neuromuscular, weight=1),  // 1
    (from=DD3, to=MDR12, type=neuromuscular, weight=8),  // 8
    (from=DD3, to=MDR13, type=neuromuscular, weight=8),  // 8
    (from=DD3, to=MDR14, type=neuromuscular, weight=3),  // 3
    (from=DD3, to=MDR15, type=neuromuscular, weight=5),  // 5
    (from=DD4, to=MDL16, type=neuromuscular, weight=5),  // 5
    (from=DD4, to=MDL17, type=neuromuscular, weight=9),  // 9
    (from=DD4, to=MDL18, type=neuromuscular, weight=5),  // 5
    (from=DD4, to=MDR13, type=neuromuscular, weight=1),  // 1
    (from=DD4, to=MDR14, type=neuromuscular, weight=2),  // 2
    (from=DD4, to=MDR15, type=neuromuscular, weight=2),  // 2
    (from=DD4, to=MDR16, type=neuromuscular, weight=5),  // 5
    (from=DD4, to=MDR17, type=neuromuscular, weight=9),  // 9
    (from=DD4, to=MDR18, type=neuromuscular, weight=5),  // 5
    (from=DD5, to=MDL19, type=neuromuscular, weight=5),  // 5
    (from=DD5, to=MDL20, type=neuromuscular, weight=9),  // 9
    (from=DD5, to=MDL21, type=neuromuscular, weight=5),  // 5
    (from=DD5, to=MDR19, type=neuromuscular, weight=5),  // 5
    (from=DD5, to=MDR20, type=neuromuscular, weight=9),  // 9
    (from=DD5, to=MDR21, type=neuromuscular, weight=5),  // 5
    (from=DD6, to=MDL22, type=neuromuscular, weight=5),  // 5
    (from=DD6, to=MDL23, type=neuromuscular, weight=9),  // 9
    (from=DD6, to=MDL24, type=neuromuscular, weight=5),  // 5
    (from=DD6, to=MDR22, type=neuromuscular, weight=5),  // 5
    (from=DD6, to=MDR23, type=neuromuscular, weight=9),  // 9
    (from=DD6, to=MDR24, type=neuromuscular, weight=5),  // 5
    (from=DVC, to=MVR20, type=neuromuscular, weight=2),  // 2
    (from=HSNL, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=HSNL, to=MVL15, type=neuromuscular, weight=3),  // 3
    (from=HSNL, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=HSNL, to=MVR11, type=neuromuscular, weight=1),  // 1
    (from=HSNR, to=MVR9, type=neuromuscular, weight=1),  // 1
    (from=HSNR, to=MVR10, type=neuromuscular, weight=4),  // 4
    (from=HSNR, to=MVR15, type=neuromuscular, weight=1),  // 1
    (from=HSNR, to=MVR16, type=neuromuscular, weight=2),  // 2
    (from=IL1DL, to=MDL1, type=neuromuscular, weight=11),  // 11
    (from=IL1DL, to=MDL2, type=neuromuscular, weight=4),  // 4
    (from=IL1DL, to=MDL3, type=neuromuscular, weight=5),  // 5
    (from=IL1DL, to=MDL6, type=neuromuscular, weight=9),  // 9
    (from=IL1DL, to=MDR7, type=neuromuscular, weight=2),  // 2
    (from=IL1DR, to=MDR1, type=neuromuscular, weight=12),  // 14
    (from=IL1DR, to=MDR2, type=neuromuscular, weight=6),  // 6
    (from=IL1DR, to=MDR3, type=neuromuscular, weight=12),  // 12
    (from=IL1L, to=MDL3, type=neuromuscular, weight=12),  // 16
    (from=IL1L, to=MDL4, type=neuromuscular, weight=12),  // 15
    (from=IL1L, to=MDL5, type=neuromuscular, weight=7),  // 7
    (from=IL1L, to=MVL1, type=neuromuscular, weight=12),  // 20
    (from=IL1L, to=MVL2, type=neuromuscular, weight=6),  // 6
    (from=IL1L, to=MVL4, type=neuromuscular, weight=4),  // 4
    (from=IL1R, to=MDR3, type=neuromuscular, weight=12),  // 16
    (from=IL1R, to=MDR4, type=neuromuscular, weight=3),  // 3
    (from=IL1R, to=MDR5, type=neuromuscular, weight=12),  // 13
    (from=IL1R, to=MVR4, type=neuromuscular, weight=12),  // 19
    (from=IL1VL, to=MVL1, type=neuromuscular, weight=12),  // 15
    (from=IL1VL, to=MVL2, type=neuromuscular, weight=12),  // 18
    (from=IL1VR, to=MVR2, type=neuromuscular, weight=12),  // 16
    (from=IL1VR, to=MVR4, type=neuromuscular, weight=12),  // 24
    (from=OLQDL, to=MDL6, type=neuromuscular, weight=1),  // 1
    (from=PDA, to=MDL21, type=neuromuscular, weight=4),  // 4
    (from=PDA, to=MDL22, type=neuromuscular, weight=4),  // 4
    (from=PDA, to=MDL23, type=neuromuscular, weight=5),  // 5
    (from=PDA, to=MDL24, type=neuromuscular, weight=6),  // 6
    (from=PDA, to=MDR21, type=neuromuscular, weight=4),  // 4
    (from=PDA, to=MDR22, type=neuromuscular, weight=4),  // 4
    (from=PDA, to=MDR23, type=neuromuscular, weight=5),  // 5
    (from=PDA, to=MDR24, type=neuromuscular, weight=6),  // 6
    (from=PDB, to=MDL23, type=neuromuscular, weight=2),  // 2
    (from=PDB, to=MDL24, type=neuromuscular, weight=3),  // 3
    (from=PDB, to=MDR23, type=neuromuscular, weight=3),  // 3
    (from=PDB, to=MDR24, type=neuromuscular, weight=2),  // 2
    (from=PVM, to=MVR10, type=neuromuscular, weight=2),  // 2
    (from=PVNL, to=MVL11, type=neuromuscular, weight=5),  // 5
    (from=PVPL, to=MVL10, type=neuromuscular, weight=2),  // 2
    (from=PVPR, to=MVR10, type=neuromuscular, weight=1),  // 1
    (from=PVPR, to=MVR11, type=neuromuscular, weight=1),  // 1
    (from=PVQL, to=MVR10, type=neuromuscular, weight=1),  // 1
    (from=PVR, to=MVR11, type=neuromuscular, weight=1),  // 1
    (from=RIAR, to=MVL6, type=neuromuscular, weight=2),  // 2
    (from=RID, to=MDL13, type=neuromuscular, weight=1),  // 1
    (from=RID, to=MDL14, type=neuromuscular, weight=1),  // 1
    (from=RID, to=MDR10, type=neuromuscular, weight=1),  // 1
    (from=RIFL, to=MDL5, type=neuromuscular, weight=2),  // 2
    (from=RIML, to=MDR5, type=neuromuscular, weight=6),  // 6
    (from=RIML, to=MVR4, type=neuromuscular, weight=2),  // 2
    (from=RIMR, to=MDL5, type=neuromuscular, weight=12),  // 15
    (from=RIMR, to=MVL4, type=neuromuscular, weight=5),  // 5
    (from=RIVL, to=MVR5, type=neuromuscular, weight=6),  // 6
    (from=RIVL, to=MVR6, type=neuromuscular, weight=3),  // 3
    (from=RIVL, to=MVR7, type=neuromuscular, weight=12),  // 18
    (from=RIVR, to=MDR7, type=neuromuscular, weight=1),  // 1
    (from=RIVR, to=MVL3, type=neuromuscular, weight=2),  // 2
    (from=RIVR, to=MVL4, type=neuromuscular, weight=1),  // 1
    (from=RIVR, to=MVL7, type=neuromuscular, weight=9),  // 9
    (from=RIVR, to=MVR6, type=neuromuscular, weight=8),  // 8
    (from=RIVR, to=MVR7, type=neuromuscular, weight=12),  // 14
    (from=RMDDL, to=MDR1, type=neuromuscular, weight=8),  // 8
    (from=RMDDL, to=MDR2, type=neuromuscular, weight=4),  // 4
    (from=RMDDL, to=MDR3, type=neuromuscular, weight=8),  // 8
    (from=RMDDL, to=MDR4, type=neuromuscular, weight=12),  // 12
    (from=RMDDL, to=MDR5, type=neuromuscular, weight=12),  // 13
    (from=RMDDL, to=MDR6, type=neuromuscular, weight=2),  // 2
    (from=RMDDL, to=MVL1, type=neuromuscular, weight=1),  // 1
    (from=RMDDR, to=MDL1, type=neuromuscular, weight=2),  // 2
    (from=RMDDR, to=MDL2, type=neuromuscular, weight=12),  // 12
    (from=RMDDR, to=MDL3, type=neuromuscular, weight=1),  // 1
    (from=RMDDR, to=MDL4, type=neuromuscular, weight=12),  // 17
    (from=RMDDR, to=MDL6, type=neuromuscular, weight=3),  // 3
    (from=RMDDR, to=MDR1, type=neuromuscular, weight=3),  // 3
    (from=RMDDR, to=MDR2, type=neuromuscular, weight=7),  // 7
    (from=RMDDR, to=MDR6, type=neuromuscular, weight=3),  // 3
    (from=RMDDR, to=MDR7, type=neuromuscular, weight=3),  // 3
    (from=RMDDR, to=MVL1, type=neuromuscular, weight=2),  // 2
    (from=RMDL, to=MDL3, type=neuromuscular, weight=1),  // 1
    (from=RMDL, to=MDL5, type=neuromuscular, weight=2),  // 2
    (from=RMDL, to=MDR3, type=neuromuscular, weight=4),  // 4
    (from=RMDL, to=MDR4, type=neuromuscular, weight=6),  // 6
    (from=RMDL, to=MVL1, type=neuromuscular, weight=4),  // 4
    (from=RMDL, to=MVR4, type=neuromuscular, weight=8),  // 8
    (from=RMDL, to=MVR8, type=neuromuscular, weight=1),  // 1
    (from=RMDR, to=MDL5, type=neuromuscular, weight=2),  // 2
    (from=RMDR, to=MVL4, type=neuromuscular, weight=2),  // 2
    (from=RMDR, to=MVL5, type=neuromuscular, weight=2),  // 2
    (from=RMDVL, to=MVR2, type=neuromuscular, weight=12),  // 20
    (from=RMDVL, to=MVR3, type=neuromuscular, weight=11),  // 11
    (from=RMDVL, to=MVR4, type=neuromuscular, weight=12),  // 31
    (from=RMDVL, to=MVR6, type=neuromuscular, weight=12),  // 18
    (from=RMDVL, to=MVR7, type=neuromuscular, weight=3),  // 3
    (from=RMDVR, to=MDL3, type=neuromuscular, weight=5),  // 5
    (from=RMDVR, to=MVL1, type=neuromuscular, weight=12),  // 21
    (from=RMDVR, to=MVL2, type=neuromuscular, weight=12),  // 15
    (from=RMDVR, to=MVL3, type=neuromuscular, weight=8),  // 8
    (from=RMDVR, to=MVL4, type=neuromuscular, weight=12),  // 19
    (from=RMDVR, to=MVL5, type=neuromuscular, weight=8),  // 8
    (from=RMDVR, to=MVL6, type=neuromuscular, weight=5),  // 5
    (from=RMDVR, to=MVL7, type=neuromuscular, weight=2),  // 2
    (from=RMDVR, to=MVR3, type=neuromuscular, weight=2),  // 2
    (from=RMDVR, to=MVR6, type=neuromuscular, weight=2),  // 2
    (from=RMDVR, to=MVR7, type=neuromuscular, weight=2),  // 2
    (from=RMED, to=MVL2, type=neuromuscular, weight=12),  // 15
    (from=RMED, to=MVL3, type=neuromuscular, weight=10),  // 10
    (from=RMED, to=MVR2, type=neuromuscular, weight=12),  // 25
    (from=RMED, to=MVR3, type=neuromuscular, weight=12),  // 26
    (from=RMED, to=MVR6, type=neuromuscular, weight=2),  // 2
    (from=RMEL, to=MDR3, type=neuromuscular, weight=12),  // 22
    (from=RMEL, to=MDR5, type=neuromuscular, weight=7),  // 7
    (from=RMEL, to=MVR4, type=neuromuscular, weight=9),  // 9
    (from=RMER, to=MDL3, type=neuromuscular, weight=12),  // 45
    (from=RMER, to=MDL4, type=neuromuscular, weight=4),  // 4
    (from=RMER, to=MVL1, type=neuromuscular, weight=12),  // 14
    (from=RMER, to=MVL4, type=neuromuscular, weight=7),  // 7
    (from=RMEV, to=MDL1, type=neuromuscular, weight=1),  // 1
    (from=RMEV, to=MDL2, type=neuromuscular, weight=5),  // 5
    (from=RMEV, to=MDR1, type=neuromuscular, weight=9),  // 9
    (from=RMEV, to=MDR2, type=neuromuscular, weight=5),  // 5
    (from=RMEV, to=MDR6, type=neuromuscular, weight=5),  // 5
    (from=RMEV, to=MDR7, type=neuromuscular, weight=4),  // 4
    (from=RMGL, to=MDL4, type=neuromuscular, weight=7),  // 7
    (from=RMGL, to=MDL5, type=neuromuscular, weight=1),  // 1
    (from=RMGL, to=MVL5, type=neuromuscular, weight=2),  // 2
    (from=RMGR, to=MDR5, type=neuromuscular, weight=3),  // 3
    (from=RMGR, to=MVR8, type=neuromuscular, weight=2),  // 2
    (from=RMHL, to=MDR3, type=neuromuscular, weight=7),  // 7
    (from=RMHL, to=MDR4, type=neuromuscular, weight=2),  // 2
    (from=RMHL, to=MDR5, type=neuromuscular, weight=2),  // 2
    (from=RMHR, to=MDL3, type=neuromuscular, weight=1),  // 1
    (from=RMHR, to=MDL4, type=neuromuscular, weight=7),  // 7
    (from=RMHR, to=MDL5, type=neuromuscular, weight=8),  // 8
    (from=RMHR, to=MVL1, type=neuromuscular, weight=3),  // 3
    (from=SAADL, to=MDR3, type=neuromuscular, weight=7),  // 7
    (from=SAADL, to=MDR4, type=neuromuscular, weight=3),  // 3
    (from=SAADL, to=MDR6, type=neuromuscular, weight=2),  // 2
    (from=SAADR, to=MDL3, type=neuromuscular, weight=7),  // 7
    (from=SAADR, to=MDL4, type=neuromuscular, weight=3),  // 3
    (from=SAADR, to=MDL6, type=neuromuscular, weight=2),  // 2
    (from=SAAVL, to=MVL9, type=neuromuscular, weight=1),  // 1
    (from=SAAVL, to=MVR3, type=neuromuscular, weight=7),  // 7
    (from=SAAVL, to=MVR4, type=neuromuscular, weight=3),  // 3
    (from=SAAVL, to=MVR6, type=neuromuscular, weight=2),  // 2
    (from=SAAVR, to=MVL3, type=neuromuscular, weight=7),  // 7
    (from=SAAVR, to=MVL4, type=neuromuscular, weight=3),  // 3
    (from=SAAVR, to=MVL6, type=neuromuscular, weight=2),  // 2
    (from=SABD, to=MDL1, type=neuromuscular, weight=12),  // 15
    (from=SABD, to=MDL3, type=neuromuscular, weight=12),  // 67
    (from=SABD, to=MDL4, type=neuromuscular, weight=12),  // 63
    (from=SABD, to=MDL6, type=neuromuscular, weight=12),  // 20
    (from=SABD, to=MDR1, type=neuromuscular, weight=12),  // 15
    (from=SABD, to=MDR3, type=neuromuscular, weight=12),  // 67
    (from=SABD, to=MDR4, type=neuromuscular, weight=12),  // 63
    (from=SABD, to=MDR6, type=neuromuscular, weight=12),  // 20
    (from=SABVL, to=MVL1, type=neuromuscular, weight=12),  // 15
    (from=SABVL, to=MVL3, type=neuromuscular, weight=12),  // 67
    (from=SABVL, to=MVL4, type=neuromuscular, weight=12),  // 63
    (from=SABVL, to=MVL6, type=neuromuscular, weight=12),  // 20
    (from=SABVR, to=MVR1, type=neuromuscular, weight=12),  // 15
    (from=SABVR, to=MVR3, type=neuromuscular, weight=12),  // 67
    (from=SABVR, to=MVR4, type=neuromuscular, weight=12),  // 63
    (from=SABVR, to=MVR6, type=neuromuscular, weight=12),  // 20
    (from=SDQR, to=MVR7, type=neuromuscular, weight=1),  // 1
    (from=SIADL, to=MDR5, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR6, type=neuromuscular, weight=3),  // 3
    (from=SIADL, to=MDR7, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR8, type=neuromuscular, weight=12),  // 12
    (from=SIADL, to=MDR9, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR10, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR11, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR12, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR13, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR14, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR15, type=neuromuscular, weight=8),  // 8
    (from=SIADL, to=MDR16, type=neuromuscular, weight=3),  // 3
    (from=SIADR, to=MDL5, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL6, type=neuromuscular, weight=3),  // 3
    (from=SIADR, to=MDL7, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL8, type=neuromuscular, weight=12),  // 12
    (from=SIADR, to=MDL9, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL10, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL11, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL12, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL13, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL14, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL15, type=neuromuscular, weight=8),  // 8
    (from=SIADR, to=MDL16, type=neuromuscular, weight=3),  // 3
    (from=SIAVL, to=MVL5, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL6, type=neuromuscular, weight=1),  // 1
    (from=SIAVL, to=MVL7, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL8, type=neuromuscular, weight=5),  // 5
    (from=SIAVL, to=MVL9, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL10, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL11, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL12, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL13, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL14, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL15, type=neuromuscular, weight=4),  // 4
    (from=SIAVL, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=SIAVR, to=MVR5, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR6, type=neuromuscular, weight=1),  // 1
    (from=SIAVR, to=MVR7, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR8, type=neuromuscular, weight=5),  // 5
    (from=SIAVR, to=MVR9, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR10, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR11, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR12, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR13, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR14, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR15, type=neuromuscular, weight=4),  // 4
    (from=SIAVR, to=MVR16, type=neuromuscular, weight=1),  // 1
    (from=SIBDL, to=MDR5, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR6, type=neuromuscular, weight=1),  // 1
    (from=SIBDL, to=MDR7, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR8, type=neuromuscular, weight=4),  // 4
    (from=SIBDL, to=MDR9, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR10, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR11, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR12, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR13, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR14, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR15, type=neuromuscular, weight=3),  // 3
    (from=SIBDL, to=MDR16, type=neuromuscular, weight=1),  // 1
    (from=SIBDR, to=MDL5, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL6, type=neuromuscular, weight=1),  // 1
    (from=SIBDR, to=MDL7, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL8, type=neuromuscular, weight=4),  // 4
    (from=SIBDR, to=MDL9, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL10, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL11, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL12, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL13, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL14, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL15, type=neuromuscular, weight=3),  // 3
    (from=SIBDR, to=MDL16, type=neuromuscular, weight=1),  // 1
    (from=SIBDR, to=MDR4, type=neuromuscular, weight=1),  // 1
    (from=SIBVL, to=MVL2, type=neuromuscular, weight=1),  // 1
    (from=SIBVL, to=MVR5, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR6, type=neuromuscular, weight=3),  // 3
    (from=SIBVL, to=MVR7, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR8, type=neuromuscular, weight=12),  // 13
    (from=SIBVL, to=MVR9, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR10, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR11, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR12, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR13, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR14, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR15, type=neuromuscular, weight=10),  // 10
    (from=SIBVL, to=MVR16, type=neuromuscular, weight=4),  // 4
    (from=SIBVR, to=MVL5, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL6, type=neuromuscular, weight=3),  // 3
    (from=SIBVR, to=MVL7, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL8, type=neuromuscular, weight=12),  // 13
    (from=SIBVR, to=MVL9, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL10, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL11, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL12, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL13, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL14, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL15, type=neuromuscular, weight=10),  // 10
    (from=SIBVR, to=MVL16, type=neuromuscular, weight=4),  // 4
    (from=SMBDL, to=MDR1, type=neuromuscular, weight=4),  // 4
    (from=SMBDL, to=MDR2, type=neuromuscular, weight=11),  // 11
    (from=SMBDL, to=MDR3, type=neuromuscular, weight=6),  // 6
    (from=SMBDL, to=MDR4, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR5, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR6, type=neuromuscular, weight=10),  // 10
    (from=SMBDL, to=MDR7, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR8, type=neuromuscular, weight=12),  // 12
    (from=SMBDL, to=MDR9, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR10, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR11, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR12, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR13, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR14, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR15, type=neuromuscular, weight=9),  // 9
    (from=SMBDL, to=MDR16, type=neuromuscular, weight=3),  // 3
    (from=SMBDR, to=MDL1, type=neuromuscular, weight=5),  // 5
    (from=SMBDR, to=MDL2, type=neuromuscular, weight=11),  // 11
    (from=SMBDR, to=MDL4, type=neuromuscular, weight=3),  // 3
    (from=SMBDR, to=MDL5, type=neuromuscular, weight=12),  // 20
    (from=SMBDR, to=MDL6, type=neuromuscular, weight=7),  // 7
    (from=SMBDR, to=MDL7, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL8, type=neuromuscular, weight=12),  // 12
    (from=SMBDR, to=MDL9, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL10, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL11, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL12, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL13, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL14, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL15, type=neuromuscular, weight=9),  // 9
    (from=SMBDR, to=MDL16, type=neuromuscular, weight=3),  // 3
    (from=SMBDR, to=MDR1, type=neuromuscular, weight=3),  // 3
    (from=SMBDR, to=MDR2, type=neuromuscular, weight=3),  // 3
    (from=SMBDR, to=MDR7, type=neuromuscular, weight=9),  // 9
    (from=SMBVL, to=MVL1, type=neuromuscular, weight=3),  // 3
    (from=SMBVL, to=MVL2, type=neuromuscular, weight=8),  // 8
    (from=SMBVL, to=MVL3, type=neuromuscular, weight=5),  // 5
    (from=SMBVL, to=MVL4, type=neuromuscular, weight=6),  // 6
    (from=SMBVL, to=MVL5, type=neuromuscular, weight=5),  // 5
    (from=SMBVL, to=MVL6, type=neuromuscular, weight=12),  // 17
    (from=SMBVL, to=MVL7, type=neuromuscular, weight=9),  // 9
    (from=SMBVL, to=MVL8, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL9, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL10, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL11, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL12, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL13, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL14, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL15, type=neuromuscular, weight=2),  // 2
    (from=SMBVL, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=SMBVR, to=MDR4, type=neuromuscular, weight=1),  // 1
    (from=SMBVR, to=MVR1, type=neuromuscular, weight=7),  // 7
    (from=SMBVR, to=MVR2, type=neuromuscular, weight=3),  // 3
    (from=SMBVR, to=MVR3, type=neuromuscular, weight=10),  // 10
    (from=SMBVR, to=MVR4, type=neuromuscular, weight=12),  // 12
    (from=SMBVR, to=MVR5, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR6, type=neuromuscular, weight=12),  // 12
    (from=SMBVR, to=MVR7, type=neuromuscular, weight=12),  // 12
    (from=SMBVR, to=MVR8, type=neuromuscular, weight=5),  // 5
    (from=SMBVR, to=MVR9, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR10, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR11, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR12, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR13, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR14, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR15, type=neuromuscular, weight=2),  // 2
    (from=SMBVR, to=MVR16, type=neuromuscular, weight=1),  // 1
    (from=SMDDL, to=MDL1, type=neuromuscular, weight=4),  // 4
    (from=SMDDL, to=MDL2, type=neuromuscular, weight=3),  // 3
    (from=SMDDL, to=MDL7, type=neuromuscular, weight=1),  // 1
    (from=SMDDL, to=MDR1, type=neuromuscular, weight=3),  // 3
    (from=SMDDL, to=MDR4, type=neuromuscular, weight=1),  // 1
    (from=SMDDL, to=MDR5, type=neuromuscular, weight=6),  // 6
    (from=SMDDL, to=MDR6, type=neuromuscular, weight=2),  // 2
    (from=SMDDL, to=MDR7, type=neuromuscular, weight=6),  // 6
    (from=SMDDL, to=MDR8, type=neuromuscular, weight=8),  // 8
    (from=SMDDL, to=MVL2, type=neuromuscular, weight=7),  // 7
    (from=SMDDL, to=MVL3, type=neuromuscular, weight=7),  // 7
    (from=SMDDR, to=MDL2, type=neuromuscular, weight=3),  // 3
    (from=SMDDR, to=MDL5, type=neuromuscular, weight=11),  // 11
    (from=SMDDR, to=MDL6, type=neuromuscular, weight=4),  // 4
    (from=SMDDR, to=MDL7, type=neuromuscular, weight=6),  // 6
    (from=SMDDR, to=MDL8, type=neuromuscular, weight=8),  // 8
    (from=SMDDR, to=MVL2, type=neuromuscular, weight=3),  // 3
    (from=SMDDR, to=MVR2, type=neuromuscular, weight=6),  // 6
    (from=SMDDR, to=MVR6, type=neuromuscular, weight=2),  // 2
    (from=SMDVL, to=MDL1, type=neuromuscular, weight=3),  // 3
    (from=SMDVL, to=MDL2, type=neuromuscular, weight=3),  // 3
    (from=SMDVL, to=MVR2, type=neuromuscular, weight=7),  // 7
    (from=SMDVL, to=MVR3, type=neuromuscular, weight=8),  // 8
    (from=SMDVL, to=MVR5, type=neuromuscular, weight=12),  // 15
    (from=SMDVL, to=MVR6, type=neuromuscular, weight=12),  // 16
    (from=SMDVL, to=MVR7, type=neuromuscular, weight=12),  // 15
    (from=SMDVL, to=MVR8, type=neuromuscular, weight=12),  // 20
    (from=SMDVR, to=MVL2, type=neuromuscular, weight=9),  // 9
    (from=SMDVR, to=MVL3, type=neuromuscular, weight=9),  // 9
    (from=SMDVR, to=MVL4, type=neuromuscular, weight=5),  // 5
    (from=SMDVR, to=MVL5, type=neuromuscular, weight=12),  // 19
    (from=SMDVR, to=MVL6, type=neuromuscular, weight=12),  // 14
    (from=SMDVR, to=MVL7, type=neuromuscular, weight=12),  // 15
    (from=SMDVR, to=MVL8, type=neuromuscular, weight=12),  // 19
    (from=URADL, to=MDL1, type=neuromuscular, weight=2),  // 2
    (from=URADL, to=MDL2, type=neuromuscular, weight=7),  // 7
    (from=URADL, to=MDL6, type=neuromuscular, weight=11),  // 11
    (from=URADR, to=MDR1, type=neuromuscular, weight=12),  // 15
    (from=URADR, to=MDR2, type=neuromuscular, weight=5),  // 5
    (from=URADR, to=MDR3, type=neuromuscular, weight=4),  // 4
    (from=URADR, to=MDR4, type=neuromuscular, weight=4),  // 4
    (from=URADR, to=MDR5, type=neuromuscular, weight=7),  // 7
    (from=URAVL, to=MVL1, type=neuromuscular, weight=12),  // 20
    (from=URAVL, to=MVL2, type=neuromuscular, weight=12),  // 17
    (from=URAVL, to=MVL3, type=neuromuscular, weight=5),  // 5
    (from=URAVR, to=MVR2, type=neuromuscular, weight=12),  // 14
    (from=URAVR, to=MVR3, type=neuromuscular, weight=7),  // 7
    (from=URAVR, to=MVR4, type=neuromuscular, weight=12),  // 18
    (from=URAVR, to=MVR6, type=neuromuscular, weight=1),  // 1
    (from=URYDR, to=MDR2, type=neuromuscular, weight=2),  // 2
    (from=VA1, to=MVL7, type=neuromuscular, weight=12),  // 13
    (from=VA1, to=MVL8, type=neuromuscular, weight=1),  // 1
    (from=VA1, to=MVR7, type=neuromuscular, weight=2),  // 2
    (from=VA1, to=MVR8, type=neuromuscular, weight=2),  // 2
    (from=VA2, to=MVL7, type=neuromuscular, weight=1),  // 1
    (from=VA2, to=MVL8, type=neuromuscular, weight=10),  // 10
    (from=VA2, to=MVL9, type=neuromuscular, weight=3),  // 3
    (from=VA2, to=MVR7, type=neuromuscular, weight=5),  // 5
    (from=VA2, to=MVR8, type=neuromuscular, weight=7),  // 7
    (from=VA2, to=MVR9, type=neuromuscular, weight=5),  // 5
    (from=VA3, to=MVL8, type=neuromuscular, weight=1),  // 1
    (from=VA3, to=MVL9, type=neuromuscular, weight=4),  // 4
    (from=VA3, to=MVL10, type=neuromuscular, weight=11),  // 11
    (from=VA3, to=MVL11, type=neuromuscular, weight=3),  // 3
    (from=VA3, to=MVR9, type=neuromuscular, weight=3),  // 3
    (from=VA3, to=MVR10, type=neuromuscular, weight=5),  // 5
    (from=VA3, to=MVR11, type=neuromuscular, weight=7),  // 7
    (from=VA4, to=MVL12, type=neuromuscular, weight=5),  // 5
    (from=VA4, to=MVL13, type=neuromuscular, weight=3),  // 3
    (from=VA4, to=MVR11, type=neuromuscular, weight=8),  // 8
    (from=VA4, to=MVR12, type=neuromuscular, weight=5),  // 5
    (from=VA4, to=MVR13, type=neuromuscular, weight=1),  // 1
    (from=VA5, to=MVL12, type=neuromuscular, weight=3),  // 3
    (from=VA5, to=MVL13, type=neuromuscular, weight=6),  // 6
    (from=VA5, to=MVR12, type=neuromuscular, weight=6),  // 6
    (from=VA5, to=MVR13, type=neuromuscular, weight=4),  // 4
    (from=VA5, to=MVR14, type=neuromuscular, weight=4),  // 4
    (from=VA6, to=MVL13, type=neuromuscular, weight=2),  // 2
    (from=VA6, to=MVL14, type=neuromuscular, weight=10),  // 10
    (from=VA6, to=MVL15, type=neuromuscular, weight=1),  // 1
    (from=VA6, to=MVR12, type=neuromuscular, weight=2),  // 2
    (from=VA6, to=MVR13, type=neuromuscular, weight=1),  // 1
    (from=VA6, to=MVR14, type=neuromuscular, weight=5),  // 5
    (from=VA6, to=MVR15, type=neuromuscular, weight=1),  // 1
    (from=VA7, to=MVL14, type=neuromuscular, weight=2),  // 2
    (from=VA7, to=MVL15, type=neuromuscular, weight=8),  // 8
    (from=VA7, to=MVL16, type=neuromuscular, weight=6),  // 6
    (from=VA7, to=MVR14, type=neuromuscular, weight=3),  // 3
    (from=VA7, to=MVR15, type=neuromuscular, weight=10),  // 10
    (from=VA7, to=MVR16, type=neuromuscular, weight=2),  // 2
    (from=VA8, to=MVL16, type=neuromuscular, weight=3),  // 3
    (from=VA8, to=MVL17, type=neuromuscular, weight=4),  // 4
    (from=VA8, to=MVL18, type=neuromuscular, weight=4),  // 4
    (from=VA8, to=MVR15, type=neuromuscular, weight=1),  // 1
    (from=VA8, to=MVR16, type=neuromuscular, weight=3),  // 3
    (from=VA8, to=MVR17, type=neuromuscular, weight=4),  // 4
    (from=VA8, to=MVR18, type=neuromuscular, weight=4),  // 4
    (from=VA9, to=MVL17, type=neuromuscular, weight=3),  // 3
    (from=VA9, to=MVL18, type=neuromuscular, weight=4),  // 4
    (from=VA9, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VA9, to=MVR17, type=neuromuscular, weight=3),  // 3
    (from=VA9, to=MVR18, type=neuromuscular, weight=4),  // 4
    (from=VA9, to=MVR19, type=neuromuscular, weight=4),  // 4
    (from=VA10, to=MVL18, type=neuromuscular, weight=3),  // 3
    (from=VA10, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VA10, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VA10, to=MVR18, type=neuromuscular, weight=3),  // 3
    (from=VA10, to=MVR19, type=neuromuscular, weight=3),  // 3
    (from=VA10, to=MVR20, type=neuromuscular, weight=3),  // 3
    (from=VA10, to=MVR21, type=neuromuscular, weight=2),  // 2
    (from=VA11, to=MVL19, type=neuromuscular, weight=3),  // 3
    (from=VA11, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VA11, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VA11, to=MVR20, type=neuromuscular, weight=3),  // 3
    (from=VA11, to=MVR21, type=neuromuscular, weight=3),  // 3
    (from=VA11, to=MVR22, type=neuromuscular, weight=3),  // 3
    (from=VA11, to=MVR23, type=neuromuscular, weight=2),  // 2
    (from=VA12, to=MVL21, type=neuromuscular, weight=3),  // 3
    (from=VA12, to=MVL22, type=neuromuscular, weight=4),  // 4
    (from=VA12, to=MVL23, type=neuromuscular, weight=4),  // 4
    (from=VA12, to=MVR22, type=neuromuscular, weight=3),  // 3
    (from=VA12, to=MVR23, type=neuromuscular, weight=4),  // 4
    (from=VA12, to=MVR24, type=neuromuscular, weight=4),  // 4
    (from=VB1, to=MVL7, type=neuromuscular, weight=2),  // 2
    (from=VB1, to=MVR7, type=neuromuscular, weight=5),  // 5
    (from=VB1, to=MVR9, type=neuromuscular, weight=1),  // 1
    (from=VB2, to=MVL8, type=neuromuscular, weight=2),  // 2
    (from=VB2, to=MVL9, type=neuromuscular, weight=12),  // 14
    (from=VB2, to=MVL10, type=neuromuscular, weight=4),  // 4
    (from=VB2, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=VB2, to=MVR8, type=neuromuscular, weight=6),  // 6
    (from=VB2, to=MVR10, type=neuromuscular, weight=10),  // 10
    (from=VB2, to=MVR11, type=neuromuscular, weight=6),  // 6
    (from=VB3, to=MVL10, type=neuromuscular, weight=1),  // 1
    (from=VB3, to=MVL11, type=neuromuscular, weight=8),  // 8
    (from=VB3, to=MVL12, type=neuromuscular, weight=8),  // 8
    (from=VB3, to=MVL13, type=neuromuscular, weight=3),  // 3
    (from=VB3, to=MVR10, type=neuromuscular, weight=4),  // 4
    (from=VB3, to=MVR11, type=neuromuscular, weight=6),  // 6
    (from=VB3, to=MVR12, type=neuromuscular, weight=8),  // 8
    (from=VB3, to=MVR13, type=neuromuscular, weight=4),  // 4
    (from=VB4, to=MVL12, type=neuromuscular, weight=3),  // 3
    (from=VB4, to=MVL13, type=neuromuscular, weight=5),  // 5
    (from=VB4, to=MVR12, type=neuromuscular, weight=3),  // 3
    (from=VB4, to=MVR13, type=neuromuscular, weight=3),  // 3
    (from=VB4, to=MVR14, type=neuromuscular, weight=4),  // 4
    (from=VB5, to=MVL12, type=neuromuscular, weight=3),  // 3
    (from=VB5, to=MVL13, type=neuromuscular, weight=1),  // 1
    (from=VB5, to=MVL14, type=neuromuscular, weight=8),  // 8
    (from=VB5, to=MVL15, type=neuromuscular, weight=7),  // 7
    (from=VB5, to=MVR13, type=neuromuscular, weight=7),  // 7
    (from=VB5, to=MVR14, type=neuromuscular, weight=6),  // 6
    (from=VB5, to=MVR15, type=neuromuscular, weight=1),  // 1
    (from=VB6, to=MVL15, type=neuromuscular, weight=4),  // 4
    (from=VB6, to=MVL16, type=neuromuscular, weight=3),  // 3
    (from=VB6, to=MVR14, type=neuromuscular, weight=6),  // 6
    (from=VB6, to=MVR15, type=neuromuscular, weight=12),  // 12
    (from=VB6, to=MVR16, type=neuromuscular, weight=4),  // 4
    (from=VB7, to=MVL16, type=neuromuscular, weight=4),  // 4
    (from=VB7, to=MVL17, type=neuromuscular, weight=4),  // 4
    (from=VB7, to=MVL18, type=neuromuscular, weight=4),  // 4
    (from=VB7, to=MVR16, type=neuromuscular, weight=4),  // 4
    (from=VB7, to=MVR17, type=neuromuscular, weight=4),  // 4
    (from=VB7, to=MVR18, type=neuromuscular, weight=4),  // 4
    (from=VB8, to=MVL18, type=neuromuscular, weight=4),  // 4
    (from=VB8, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VB8, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VB8, to=MVR18, type=neuromuscular, weight=4),  // 4
    (from=VB8, to=MVR19, type=neuromuscular, weight=4),  // 4
    (from=VB8, to=MVR20, type=neuromuscular, weight=4),  // 4
    (from=VB9, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VB9, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VB9, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VB9, to=MVR19, type=neuromuscular, weight=4),  // 4
    (from=VB9, to=MVR20, type=neuromuscular, weight=4),  // 4
    (from=VB9, to=MVR21, type=neuromuscular, weight=4),  // 4
    (from=VB10, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VB10, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VB10, to=MVL22, type=neuromuscular, weight=4),  // 4
    (from=VB10, to=MVR20, type=neuromuscular, weight=4),  // 4
    (from=VB10, to=MVR21, type=neuromuscular, weight=4),  // 4
    (from=VB10, to=MVR22, type=neuromuscular, weight=4),  // 4
    (from=VB11, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VB11, to=MVL22, type=neuromuscular, weight=4),  // 4
    (from=VB11, to=MVL23, type=neuromuscular, weight=4),  // 4
    (from=VB11, to=MVR21, type=neuromuscular, weight=4),  // 4
    (from=VB11, to=MVR22, type=neuromuscular, weight=4),  // 4
    (from=VB11, to=MVR23, type=neuromuscular, weight=4),  // 4
    (from=VC1, to=MVL7, type=neuromuscular, weight=1),  // 1
    (from=VC1, to=MVL9, type=neuromuscular, weight=1),  // 1
    (from=VC1, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=VC1, to=MVR12, type=neuromuscular, weight=3),  // 3
    (from=VC2, to=MVL8, type=neuromuscular, weight=2),  // 2
    (from=VC2, to=MVL9, type=neuromuscular, weight=4),  // 4
    (from=VC2, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=VC2, to=MVL13, type=neuromuscular, weight=1),  // 1
    (from=VC2, to=MVL14, type=neuromuscular, weight=3),  // 3
    (from=VC2, to=MVR8, type=neuromuscular, weight=1),  // 1
    (from=VC2, to=MVR9, type=neuromuscular, weight=2),  // 2
    (from=VC2, to=MVR11, type=neuromuscular, weight=1),  // 1
    (from=VC2, to=MVR12, type=neuromuscular, weight=1),  // 1
    (from=VC2, to=MVR13, type=neuromuscular, weight=3),  // 3
    (from=VC3, to=MVL11, type=neuromuscular, weight=1),  // 1
    (from=VC3, to=MVL12, type=neuromuscular, weight=1),  // 1
    (from=VC3, to=MVL13, type=neuromuscular, weight=1),  // 1
    (from=VC3, to=MVL14, type=neuromuscular, weight=1),  // 1
    (from=VC3, to=MVL15, type=neuromuscular, weight=3),  // 3
    (from=VC3, to=MVL16, type=neuromuscular, weight=2),  // 2
    (from=VC3, to=MVR11, type=neuromuscular, weight=2),  // 2
    (from=VC3, to=MVR13, type=neuromuscular, weight=1),  // 1
    (from=VC3, to=MVR15, type=neuromuscular, weight=2),  // 2
    (from=VC4, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=VC4, to=MVR16, type=neuromuscular, weight=3),  // 3
    (from=VC5, to=MVL15, type=neuromuscular, weight=4),  // 4
    (from=VC5, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=VC6, to=MVL17, type=neuromuscular, weight=1),  // 1
    (from=VC6, to=MVR17, type=neuromuscular, weight=1),  // 1
    (from=VD1, to=MVL7, type=neuromuscular, weight=11),  // 11
    (from=VD1, to=MVL8, type=neuromuscular, weight=3),  // 3
    (from=VD2, to=MVL7, type=neuromuscular, weight=2),  // 2
    (from=VD2, to=MVL8, type=neuromuscular, weight=8),  // 8
    (from=VD2, to=MVL9, type=neuromuscular, weight=12),  // 12
    (from=VD2, to=MVR7, type=neuromuscular, weight=3),  // 3
    (from=VD2, to=MVR8, type=neuromuscular, weight=12),  // 12
    (from=VD2, to=MVR9, type=neuromuscular, weight=5),  // 5
    (from=VD3, to=MVL10, type=neuromuscular, weight=6),  // 6
    (from=VD3, to=MVL11, type=neuromuscular, weight=8),  // 8
    (from=VD3, to=MVR10, type=neuromuscular, weight=6),  // 6
    (from=VD3, to=MVR11, type=neuromuscular, weight=12),  // 12
    (from=VD4, to=MVL12, type=neuromuscular, weight=5),  // 5
    (from=VD4, to=MVL13, type=neuromuscular, weight=6),  // 6
    (from=VD4, to=MVR11, type=neuromuscular, weight=4),  // 4
    (from=VD4, to=MVR12, type=neuromuscular, weight=4),  // 4
    (from=VD4, to=MVR13, type=neuromuscular, weight=3),  // 3
    (from=VD5, to=MVL12, type=neuromuscular, weight=4),  // 4
    (from=VD5, to=MVL13, type=neuromuscular, weight=7),  // 7
    (from=VD5, to=MVL14, type=neuromuscular, weight=1),  // 1
    (from=VD5, to=MVR12, type=neuromuscular, weight=3),  // 3
    (from=VD5, to=MVR13, type=neuromuscular, weight=10),  // 10
    (from=VD6, to=MVL13, type=neuromuscular, weight=1),  // 1
    (from=VD6, to=MVL14, type=neuromuscular, weight=10),  // 10
    (from=VD6, to=MVL15, type=neuromuscular, weight=3),  // 3
    (from=VD6, to=MVL16, type=neuromuscular, weight=1),  // 1
    (from=VD6, to=MVR13, type=neuromuscular, weight=4),  // 4
    (from=VD6, to=MVR14, type=neuromuscular, weight=7),  // 7
    (from=VD6, to=MVR15, type=neuromuscular, weight=1),  // 1
    (from=VD7, to=MVL14, type=neuromuscular, weight=1),  // 1
    (from=VD7, to=MVL15, type=neuromuscular, weight=8),  // 8
    (from=VD7, to=MVL16, type=neuromuscular, weight=7),  // 7
    (from=VD7, to=MVR14, type=neuromuscular, weight=6),  // 6
    (from=VD7, to=MVR15, type=neuromuscular, weight=7),  // 7
    (from=VD7, to=MVR16, type=neuromuscular, weight=1),  // 1
    (from=VD8, to=MVL15, type=neuromuscular, weight=4),  // 4
    (from=VD8, to=MVL16, type=neuromuscular, weight=4),  // 4
    (from=VD8, to=MVL17, type=neuromuscular, weight=4),  // 4
    (from=VD8, to=MVR16, type=neuromuscular, weight=4),  // 4
    (from=VD8, to=MVR17, type=neuromuscular, weight=4),  // 4
    (from=VD8, to=MVR18, type=neuromuscular, weight=4),  // 4
    (from=VD9, to=MVL17, type=neuromuscular, weight=4),  // 4
    (from=VD9, to=MVL18, type=neuromuscular, weight=4),  // 4
    (from=VD9, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VD9, to=MVR18, type=neuromuscular, weight=4),  // 4
    (from=VD9, to=MVR19, type=neuromuscular, weight=4),  // 4
    (from=VD9, to=MVR20, type=neuromuscular, weight=4),  // 4
    (from=VD10, to=MVL18, type=neuromuscular, weight=4),  // 4
    (from=VD10, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VD10, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VD10, to=MVR19, type=neuromuscular, weight=4),  // 4
    (from=VD10, to=MVR20, type=neuromuscular, weight=4),  // 4
    (from=VD10, to=MVR21, type=neuromuscular, weight=4),  // 4
    (from=VD11, to=MVL19, type=neuromuscular, weight=4),  // 4
    (from=VD11, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VD11, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VD11, to=MVR20, type=neuromuscular, weight=4),  // 4
    (from=VD11, to=MVR21, type=neuromuscular, weight=4),  // 4
    (from=VD11, to=MVR22, type=neuromuscular, weight=4),  // 4
    (from=VD12, to=MVL20, type=neuromuscular, weight=4),  // 4
    (from=VD12, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VD12, to=MVL22, type=neuromuscular, weight=4),  // 4
    (from=VD12, to=MVR21, type=neuromuscular, weight=4),  // 4
    (from=VD12, to=MVR22, type=neuromuscular, weight=4),  // 4
    (from=VD12, to=MVR23, type=neuromuscular, weight=4),  // 4
    (from=VD13, to=MVL21, type=neuromuscular, weight=4),  // 4
    (from=VD13, to=MVL22, type=neuromuscular, weight=4),  // 4
    (from=VD13, to=MVL23, type=neuromuscular, weight=4),  // 4
    (from=VD13, to=MVR22, type=neuromuscular, weight=4),  // 4
    (from=VD13, to=MVR23, type=neuromuscular, weight=4),  // 4
    (from=VD13, to=MVR24, type=neuromuscular, weight=4),  // 4
    // Gap junctions between neighboring body muscles.
    (from=MDL1, to=MDL2, type=gap, weight=4.5),  // 15
    (from=MDL1, to=MDL3, type=gap, weight=4.5),  // 15
    (from=MDL2, to=MDL1, type=gap, weight=4.5),  // 15
    (from=MDL2, to=MDL3, type=gap, weight=4.5),  // 15
    (from=MDL3, to=MDL1, type=gap, weight=4.5),  // 15
    (from=MDL3, to=MDL2, type=gap, weight=4.5),  // 15
    (from=MDL3, to=MDL4, type=gap, weight=4.5),  // 15
    (from=MDL4, to=MDL3, type=gap, weight=4.5),  // 15
    (from=MDL4, to=MDL5, type=gap, weight=4.5),  // 15
    (from=MDL5, to=MDL4, type=gap, weight=4.5),  // 15
    (from=MDL5, to=MDL6, type=gap, weight=4.5),  // 15
    (from=MDL6, to=MDL5, type=gap, weight=4.5),  // 15
    (from=MDL6, to=MDL7, type=gap, weight=4.5),  // 15
    (from=MDL7, to=MDL6, type=gap, weight=4.5),  // 15
    (from=MDL7, to=MDL8, type=gap, weight=4.5),  // 15
    (from=MDL8, to=MDL7, type=gap, weight=4.5),  // 15
    (from=MDL8, to=MDL9, type=gap, weight=4.5),  // 15
    (from=MDL9, to=MDL10, type=gap, weight=4.5),  // 15
    (from=MDL9, to=MDL8, type=gap, weight=4.5),  // 15
    (from=MDL10, to=MDL11, type=gap, weight=4.5),  // 15
    (from=MDL10, to=MDL9, type=gap, weight=4.5),  // 15
    (from=MDL11, to=MDL10, type=gap, weight=4.5),  // 15
    (from=MDL11, to=MDL12, type=gap, weight=4.5),  // 15
    (from=MDL12, to=MDL11, type=gap, weight=4.5),  // 15
    (from=MDL12, to=MDL13, type=gap, weight=4.5),  // 15
    (from=MDL13, to=MDL12, type=gap, weight=4.5),  // 15
    (from=MDL13, to=MDL14, type=gap, weight=4.5),  // 15
    (from=MDL14, to=MDL13, type=gap, weight=4.5),  // 15
    (from=MDL14, to=MDL15, type=gap, weight=4.5),  // 15
    (from=MDL15, to=MDL14, type=gap, weight=4.5),  // 15
    (from=MDL15, to=MDL16, type=gap, weight=4.5),  // 15
    (from=MDL16, to=MDL15, type=gap, weight=4.5),  // 15
    (from=MDL16, to=MDL17, type=gap, weight=4.5),  // 15
    (from=MDL17, to=MDL16, type=gap, weight=4.5),  // 15
    (from=MDL17, to=MDL18, type=gap, weight=4.5),  // 15
    (from=MDL18, to=MDL17, type=gap, weight=4.5),  // 15
    (from=MDL18, to=MDL19, type=gap, weight=4.5),  // 15
    (from=MDL19, to=MDL18, type=gap, weight=4.5),  // 15
    (from=MDL19, to=MDL20, type=gap, weight=4.5),  // 15
    (from=MDL20, to=MDL19, type=gap, weight=4.5),  // 15
    (from=MDL20, to=MDL21, type=gap, weight=4.5),  // 15
    (from=MDL21, to=MDL20, type=gap, weight=4.5),  // 15
    (from=MDL21, to=MDL22, type=gap, weight=4.5),  // 15
    (from=MDL22, to=MDL21, type=gap, weight=4.5),  // 15
    (from=MDL22, to=MDL23, type=gap, weight=4.5),  // 15
    (from=MDL23, to=MDL22, type=gap, weight=4.5),  // 15
    (from=MDL23, to=MDL24, type=gap, weight=4.5),  // 15
    (from=MDL24, to=MDL23, type=gap, weight=4.5),  // 15
    (from=MDR1, to=MDR2, type=gap, weight=4.5),  // 15
    (from=MDR1, to=MDR3, type=gap, weight=4.5),  // 15
    (from=MDR2, to=MDR1, type=gap, weight=4.5),  // 15
    (from=MDR2, to=MDR3, type=gap, weight=4.5),  // 15
    (from=MDR3, to=MDR1, type=gap, weight=4.5),  // 15
    (from=MDR3, to=MDR2, type=gap, weight=4.5),  // 15
    (from=MDR3, to=MDR4, type=gap, weight=4.5),  // 15
    (from=MDR4, to=MDR3, type=gap, weight=4.5),  // 15
    (from=MDR4, to=MDR5, type=gap, weight=4.5),  // 15
    (from=MDR5, to=MDR4, type=gap, weight=4.5),  // 15
    (from=MDR5, to=MDR6, type=gap, weight=4.5),  // 15
    (from=MDR6, to=MDR5, type=gap, weight=4.5),  // 15
    (from=MDR6, to=MDR7, type=gap, weight=4.5),  // 15
    (from=MDR7, to=MDR6, type=gap, weight=4.5),  // 15
    (from=MDR7, to=MDR8, type=gap, weight=4.5),  // 15
    (from=MDR8, to=MDR7, type=gap, weight=4.5),  // 15
    (from=MDR8, to=MDR9, type=gap, weight=4.5),  // 15
    (from=MDR9, to=MDR10, type=gap, weight=4.5),  // 15
    (from=MDR9, to=MDR8, type=gap, weight=4.5),  // 15
    (from=MDR10, to=MDR11, type=gap, weight=4.5),  // 15
    (from=MDR10, to=MDR9, type=gap, weight=4.5),  // 15
    (from=MDR11, to=MDR10, type=gap, weight=4.5),  // 15
    (from=MDR11, to=MDR12, type=gap, weight=4.5),  // 15
    (from=MDR12, to=MDR11, type=gap, weight=4.5),  // 15
    (from=MDR12, to=MDR13, type=gap, weight=4.5),  // 15
    (from=MDR13, to=MDR12, type=gap, weight=4.5),  // 15
    (from=MDR13, to=MDR14, type=gap, weight=4.5),  // 15
    (from=MDR14, to=MDR13, type=gap, weight=4.5),  // 15
    (from=MDR14, to=MDR15, type=gap, weight=4.5),  // 15
    (from=MDR15, to=MDR14, type=gap, weight=4.5),  // 15
    (from=MDR15, to=MDR16, type=gap, weight=4.5),  // 15
    (from=MDR16, to=MDR15, type=gap, weight=4.5),  // 15
    (from=MDR16, to=MDR17, type=gap, weight=4.5),  // 15
    (from=MDR17, to=MDR16, type=gap, weight=4.5),  // 15
    (from=MDR17, to=MDR18, type=gap, weight=4.5),  // 15
    (from=MDR18, to=MDR17, type=gap, weight=4.5),  // 15
    (from=MDR18, to=MDR19, type=gap, weight=4.5),  // 15
    (from=MDR19, to=MDR18, type=gap, weight=4.5),  // 15
    (from=MDR19, to=MDR20, type=gap, weight=4.5),  // 15
    (from=MDR20, to=MDR19, type=gap, weight=4.5),  // 15
    (from=MDR20, to=MDR21, type=gap, weight=4.5),  // 15
    (from=MDR21, to=MDR20, type=gap, weight=4.5),  // 15
    (from=MDR21, to=MDR22, type=gap, weight=4.5),  // 15
    (from=MDR22, to=MDR21, type=gap, weight=4.5),  // 15
    (from=MDR22, to=MDR23, type=gap, weight=4.5),  // 15
    (from=MDR23, to=MDR22, type=gap, weight=4.5),  // 15
    (from=MDR23, to=MDR24, type=gap, weight=4.5),  // 15
    (from=MDR24, to=MDR23, type=gap, weight=4.5),  // 15
    (from=MVL1, to=MVL2, type=gap, weight=4.5),  // 15
    (from=MVL1, to=MVL3, type=gap, weight=4.5),  // 15
    (from=MVL2, to=MVL1, type=gap, weight=4.5),  // 15
    (from=MVL2, to=MVL3, type=gap, weight=4.5),  // 15
    (from=MVL3, to=MVL1, type=gap, weight=4.5),  // 15
    (from=MVL3, to=MVL2, type=gap, weight=4.5),  // 15
    (from=MVL3, to=MVL4, type=gap, weight=4.5),  // 15
    (from=MVL4, to=MVL3, type=gap, weight=4.5),  // 15
    (from=MVL4, to=MVL5, type=gap, weight=4.5),  // 15
    (from=MVL5, to=MVL4, type=gap, weight=4.5),  // 15
    (from=MVL5, to=MVL6, type=gap, weight=4.5),  // 15
    (from=MVL6, to=MVL5, type=gap, weight=4.5),  // 15
    (from=MVL6, to=MVL7, type=gap, weight=4.5),  // 15
    (from=MVL7, to=MVL6, type=gap, weight=4.5),  // 15
    (from=MVL7, to=MVL8, type=gap, weight=4.5),  // 15
    (from=MVL8, to=MVL7, type=gap, weight=4.5),  // 15
    (from=MVL8, to=MVL9, type=gap, weight=4.5),  // 15
    (from=MVL9, to=MVL10, type=gap, weight=4.5),  // 15
    (from=MVL9, to=MVL8, type=gap, weight=4.5),  // 15
    (from=MVL9, to=MVR8, type=gap, weight=0.6),  // 2
    (from=MVL10, to=MVL11, type=gap, weight=4.5),  // 15
    (from=MVL10, to=MVL9, type=gap, weight=4.5),  // 15
    (from=MVL11, to=MVL10, type=gap, weight=4.5),  // 15
    (from=MVL11, to=MVL12, type=gap, weight=4.5),  // 15
    (from=MVL12, to=MVL11, type=gap, weight=4.5),  // 15
    (from=MVL12, to=MVL13, type=gap, weight=4.5),  // 15
    (from=MVL13, to=MVL12, type=gap, weight=4.5),  // 15
    (from=MVL13, to=MVL14, type=gap, weight=4.5),  // 15
    (from=MVL14, to=MVL13, type=gap, weight=4.5),  // 15
    (from=MVL14, to=MVL15, type=gap, weight=4.5),  // 15
    (from=MVL15, to=MVL14, type=gap, weight=4.5),  // 15
    (from=MVL15, to=MVL16, type=gap, weight=4.5),  // 15
    (from=MVL16, to=MVL15, type=gap, weight=4.5),  // 15
    (from=MVL16, to=MVL17, type=gap, weight=4.5),  // 15
    (from=MVL17, to=MVL16, type=gap, weight=4.5),  // 15
    (from=MVL17, to=MVL18, type=gap, weight=4.5),  // 15
    (from=MVL18, to=MVL17, type=gap, weight=4.5),  // 15
    (from=MVL18, to=MVL19, type=gap, weight=4.5),  // 15
    (from=MVL19, to=MVL18, type=gap, weight=4.5),  // 15
    (from=MVL19, to=MVL20, type=gap, weight=4.5),  // 15
    (from=MVL20, to=MVL19, type=gap, weight=4.5),  // 15
    (from=MVL20, to=MVL21, type=gap, weight=4.5),  // 15
    (from=MVL21, to=MVL20, type=gap, weight=4.5),  // 15
    (from=MVL21, to=MVL22, type=gap, weight=4.5),  // 15
    (from=MVL22, to=MVL21, type=gap, weight=4.5),  // 15
    (from=MVL22, to=MVL23, type=gap, weight=4.5),  // 15
    (from=MVL23, to=MVL22, type=gap, weight=4.5),  // 15
    (from=MVR1, to=MVR2, type=gap, weight=4.5),  // 15
    (from=MVR1, to=MVR3, type=gap, weight=4.5),  // 15
    (from=MVR2, to=MVR1, type=gap, weight=4.5),  // 15
    (from=MVR2, to=MVR3, type=gap, weight=4.5),  // 15
    (from=MVR3, to=MVR1, type=gap, weight=4.5),  // 15
    (from=MVR3, to=MVR2, type=gap, weight=4.5),  // 15
    (from=MVR3, to=MVR4, type=gap, weight=4.5),  // 15
    (from=MVR4, to=MVR3, type=gap, weight=4.5),  // 15
    (from=MVR4, to=MVR5, type=gap, weight=4.5),  // 15
    (from=MVR5, to=MVR4, type=gap, weight=4.5),  // 15
    (from=MVR5, to=MVR6, type=gap, weight=4.5),  // 15
    (from=MVR6, to=MVR5, type=gap, weight=4.5),  // 15
    (from=MVR6, to=MVR7, type=gap, weight=4.5),  // 15
    (from=MVR7, to=MVR6, type=gap, weight=4.5),  // 15
    (from=MVR7, to=MVR8, type=gap, weight=4.5),  // 15
    (from=MVR8, to=MVL9, type=gap, weight=0.6),  // 2
    (from=MVR8, to=MVR7, type=gap, weight=4.5),  // 15
    (from=MVR8, to=MVR9, type=gap, weight=4.5),  // 15
    (from=MVR9, to=MVR10, type=gap, weight=4.5),  // 15
    (from=MVR9, to=MVR8, type=gap, weight=4.5),  // 15
    (from=MVR10, to=MVR11, type=gap, weight=4.5),  // 15
    (from=MVR10, to=MVR9, type=gap, weight=4.5),  // 15
    (from=MVR11, to=MVR10, type=gap, weight=4.5),  // 15
    (from=MVR11, to=MVR12, type=gap, weight=4.5),  // 15
    (from=MVR12, to=MVR11, type=gap, weight=4.5),  // 15
    (from=MVR12, to=MVR13, type=gap, weight=4.5),  // 15
    (from=MVR13, to=MVR12, type=gap, weight=4.5),  // 15
    (from=MVR13, to=MVR14, type=gap, weight=4.5),  // 15
    (from=MVR14, to=MVR13, type=gap, weight=4.5),  // 15
    (from=MVR14, to=MVR15, type=gap, weight=4.5),  // 15
    (from=MVR15, to=MVR14, type=gap, weight=4.5),  // 15
    (from=MVR15, to=MVR16, type=gap, weight=4.5),  // 15
    (from=MVR16, to=MVR15, type=gap, weight=4.5),  // 15
    (from=MVR16, to=MVR17, type=gap, weight=4.5),  // 15
    (from=MVR17, to=MVR16, type=gap, weight=4.5),  // 15
    (from=MVR17, to=MVR18, type=gap, weight=4.5),  // 15
    (from=MVR18, to=MVR17, type=gap, weight=4.5),  // 15
    (from=MVR18, to=MVR19, type=gap, weight=4.5),  // 15
    (from=MVR19, to=MVR18, type=gap, weight=4.5),  // 15
    (from=MVR19, to=MVR20, type=gap, weight=4.5),  // 15
    (from=MVR20, to=MVR19, type=gap, weight=4.5),  // 15
    (from=MVR20, to=MVR21, type=gap, weight=4.5),  // 15
    (from=MVR21, to=MVR20, type=gap, weight=4.5),  // 15
    (from=MVR21, to=MVR22, type=gap, weight=4.5),  // 15
    (from=MVR22, to=MVR21, type=gap, weight=4.5),  // 15
    (from=MVR22, to=MVR23, type=gap, weight=4.5),  // 15
    (from=MVR23, to=MVR22, type=gap, weight=4.5),  // 15
    (from=MVR23, to=MVR24, type=gap, weight=4.5),  // 15
    (from=MVR24, to=MVR23, type=gap, weight=4.5),  // 15
    // ASSUMED, not in the connectome: AVA quiets the motor neurons for crawling forward, DB and VB. The weight is a
    // choice: at 2 mV, a chemical at the head doesn't stop a crawling worm; at 8 mV it goes backward, and at
    // 12 mV with the slower body.
    (from=AVAL, to=forward_motor, type=assumed_connection, weight=12),
    (from=AVAR, to=forward_motor, type=assumed_connection, weight=12),
    // ASSUMED, not in the connectome: a turn after a reversal. AVA holds back the neurons that bend the head, at once,
    // and excites those for the belly 0.8 s later. When AVA stops, only the later part is left, and the head bends.
    (from=AVAL, to=SMDVL, type=assumed_connection, weight=8),
    (from=AVAL, to=SMDVR, type=assumed_connection, weight=8),
    (from=AVAL, to=SMDDL, type=assumed_connection, weight=8),
    (from=AVAL, to=SMDDR, type=assumed_connection, weight=8),
    (from=AVAL, to=RIVL, type=assumed_connection, weight=8),
    (from=AVAL, to=RIVR, type=assumed_connection, weight=8),
    (from=AVAR, to=SMDVL, type=assumed_connection, weight=8),
    (from=AVAR, to=SMDVR, type=assumed_connection, weight=8),
    (from=AVAR, to=SMDDL, type=assumed_connection, weight=8),
    (from=AVAR, to=SMDDR, type=assumed_connection, weight=8),
    (from=AVAR, to=RIVL, type=assumed_connection, weight=8),
    (from=AVAR, to=RIVR, type=assumed_connection, weight=8),
    (from=AVAL, to=SMDVL, type=assumed_slow, weight=5),
    (from=AVAL, to=SMDVR, type=assumed_slow, weight=5),
    (from=AVAL, to=RIVL, type=assumed_slow, weight=5),
    (from=AVAL, to=RIVR, type=assumed_slow, weight=5),
    (from=AVAR, to=SMDVL, type=assumed_slow, weight=5),
    (from=AVAR, to=SMDVR, type=assumed_slow, weight=5),
    (from=AVAR, to=RIVL, type=assumed_slow, weight=5),
    (from=AVAR, to=RIVR, type=assumed_slow, weight=5),
    // ASSUMED too: PVC, active when the tail is touched, holds the turn back with the same delay.
    (from=PVCL, to=SMDVL, type=assumed_slow_inhibitory, weight=4),
    (from=PVCL, to=SMDVR, type=assumed_slow_inhibitory, weight=4),
    (from=PVCL, to=RIVL, type=assumed_slow_inhibitory, weight=4),
    (from=PVCL, to=RIVR, type=assumed_slow_inhibitory, weight=4),
    (from=PVCR, to=SMDVL, type=assumed_slow_inhibitory, weight=4),
    (from=PVCR, to=SMDVR, type=assumed_slow_inhibitory, weight=4),
    (from=PVCR, to=RIVL, type=assumed_slow_inhibitory, weight=4),
    (from=PVCR, to=RIVR, type=assumed_slow_inhibitory, weight=4),
    // ASSUMED: RIM holds back the neurons for a reversal, 0.8 s after it fired. These stand in for the 4 chemical
    // connections (21 synapses) that the connectome has between them, which would excite at once.
    (from=RIML, to=AVAL, type=assumed_slow_inhibitory, weight=8),
    (from=RIML, to=AVAR, type=assumed_slow_inhibitory, weight=8),
    (from=RIML, to=AVEL, type=assumed_slow_inhibitory, weight=8),
    (from=RIML, to=AVER, type=assumed_slow_inhibitory, weight=8),
    (from=RIMR, to=AVAL, type=assumed_slow_inhibitory, weight=8),
    (from=RIMR, to=AVAR, type=assumed_slow_inhibitory, weight=8),
    (from=RIMR, to=AVEL, type=assumed_slow_inhibitory, weight=8),
    (from=RIMR, to=AVER, type=assumed_slow_inhibitory, weight=8),
    // ASSUMED: AIB excites both AVA and both AVE. The connectome has only 4 of the 8 connections.
    (from=AIBL, to=AVAR, type=assumed_excitatory, weight=12),
    (from=AIBL, to=AVER, type=assumed_excitatory, weight=12),
    (from=AIBR, to=AVAL, type=assumed_excitatory, weight=12),
    (from=AIBR, to=AVER, type=assumed_excitatory, weight=12),
],
)
