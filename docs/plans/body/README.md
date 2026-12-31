# Plan: a body in the network

Status: **all six steps done** (2026-12-31). The engine parts of steps 2 and 3
follow the answers of the "Spikes engine performance" session, which read the code and measured the cost.

## Goal

A network file can describe a body: which neurons are its muscles, how it bends as they pull, and which neurons feel the
bend. The engine then runs the loop *muscles → bend → neurons → muscles*, and the app draws that bend. The first use
is the worm (`snn-worm`), where feeling the bend is what carries a crawling wave along the body.

## Where it stands

| Part | Today |
|---|---|
| Muscles | Ordinary neurons in the worm's network file, 95 of them |
| The bend | Worked out in the app to draw it (`apps/spikes-ui/src/body.ts`), and by the same rule in the engine (`crates/spikes-network/src/body.rs`) if a neuron feels it |
| Which neurons are muscles | Said in the network file (`body`, `muscle`), or in the layout (`back`, `belly`) |
| Feeling the bend | Said in the network file (`stretch`). The worm's file doesn't use it yet |

What a separate program showed before that (`docs/notes.md`, "Sensing the bend", in `snn-worm`): with the sense, the
swing near the tail is 0.37 instead of 0.02 when the front is given a rhythm; and with a stronger sense that fades, and
steady drive, the worm makes a rhythm of its own.

## What the network file would say

A proposal; names and units are up for discussion.

```
body=(pull_time=150 ms, follow_time=80 ms, full_difference=25 Hz, most_bend=11 rad)

neuron_types=[
    (name=back_muscle, extends=muscle, muscle=(side=back)),
    (name=belly_muscle, extends=muscle, muscle=(side=belly)),
    (name=db, extends=neuron, stretch=[(side=back, strength=3.6 mV/ms, ahead=200 µm, fade_time=3 s)]),
    (name=vb, extends=neuron, stretch=[(side=belly, strength=1.2 mV/ms, ahead=200 µm, fade_time=3 s)]),
]
```

- **`body`**, once per network, beside `shape`: how long a muscle pulls after a spike, how fast the body follows, and how
  far it bends. The values above are the app's. `most_bend` is in radians over the body's length.
- **`muscle`**, a neuron setting: which side it pulls on, and optionally how strongly (default 1).
- **`stretch`**, a neuron setting: a drive that goes with the bend toward one side, averaged over the stretch between the
  neuron and `ahead` of it (toward the head; negative: behind). `strength` is the drive at the most the body can bend.
  With a `fade_time`, a steady bend stops being felt.
- **Places along the body** follow from the neurons' positions and the network's `shape`, as in the app today.

Settings can come from the neuron's type, as all others do, so populations can use them too. The strengths are those of
the test program (6 mV per 5 ms, and 3 times that for DB); `mV/ms` would be a new unit in the language.

**Errors worth having:** a `muscle` or `stretch` without a `body`; a `body` with no muscles on one side; times that aren't
above 0. A body that no neuron feels is fine: it's only drawn.

## Steps

Each is its own branch, and is useful without the next one.

### 1. The network file describes the muscles (done)

Parser, schema, errors, the language reference, and the protocol, so that the app learns which neurons are muscles. The
simulation doesn't change. `stretch` isn't in the language yet: a setting that does nothing would mislead. The `body`
chart and the 3D view then need no `back` and `belly` in the layout; a layout that gives them still wins.

**Doesn't depend on the open engine questions.** It touches the places that `shape` did: `spikes-dna` (schema, details,
conversion, description), the generated schema and reference pages, `spikes-api` and its generated types,
`spikes-session`, the cluster's `PROTOCOL` number, and the app.

### 2. The engine works out the bend (done)

**As built**, it differs from the text below in one thing: the engine doesn't send the bend to the app. The app works it
out from the spikes that it gets anyway, as before, and a test compares the two (`test/fixtures/body-parity.json`). So
no frame grows. And without a neuron that feels the bend, the engine has no body at all. The multicast on a cluster
works, and has its test (`crates/tempo-cluster/tests/replicated.rs`).

- **Where:** in one actor, `Body`, that gets the muscles' spikes and ticks. It's made like the inputs
  (`Runtime::spawn_replicated`, see `SignalInput` in `crates/spikes-network/src/inputs.rs`): on a cluster every machine has
  a copy, and only the first one's sends the bend to the app. Not a field like the modulators': each update of one
  interrupts all neurons of a shard, about 2,400 times per simulated second for 95 muscles at 25 Hz.
- **How the spikes get there:** a setting per parameter set in `NetworkParams` says who is a muscle, looked up once per
  spike in `spike()` (`neuron.rs`), and in `run()` (`steps.rs`) for networks with a `time_step`. The spike goes by
  `multicast` to a group that holds only the body, as a plain `send` reaches only the copy on the same machine. **Not
  tried yet:** a multicast to an actor with copies on a cluster. Groups are used only in the runtime's own tests so far,
  so that test comes first.
- **Delays:** a fixed 5 ms from a muscle's spike to its pull, so that results don't depend on shards or machines, and the
  inputs' usual 1 ms back. With the tick that's 6 to 11 ms, little beside the 80 ms in which the body follows. It
  costs no speed on one machine. Between machines, `direct_delay_between_nodes()` has to return the body's delay. If the
  user sets a longer shortest delay between nodes, all copies use that one, or they drift apart.
- **Saved runs:** the pulls, the bend, its slow average and the time of the last tick are saved (`Persist`, and
  `snapshot_codec()`).

`body.ts` stays, for replays (it can work the bend out from recorded spikes) and for networks whose file has no body. A
test keeps the two in agreement.

### 3. Neurons feel it (done)

This adds `stretch` to the language, and the drive to the engine.

- **How the drive reaches a neuron:** as small inputs (`NeuronMsg::External`), as from a sensor. They add to the
  potential, can be negative, and work with a `time_step` too.
- **A tick of 1 ms, not 5:** the test program's 6 mV every 5 ms is coarse. Neurons would tend to fire together at
  the ticks, which would come from the method, not from the worm. With `strength` in mV/ms the tick drops out.
- **Not `direct_potential`:** it shifts the threshold test and doesn't add up over time, and a crossing right after the
  refractory period can be missed.
- **What it costs,** measured with 100,000 almost silent neurons and an input to 1,000 of them every 1 ms: 4 to 5% more
  time, or 3% with a `time_step` of 0.1 ms. For the worm's 18 neurons it's under 0.01 s per simulated second. The body's
  own arithmetic isn't included, but is little.
- **Networks with a `time_step`** need no exception. (They don't run on several machines yet, body or not.)
- Input that arrives during a neuron's refractory period is lost, as all input from outside is.

Steps 2 and 3 can be one branch: until something feels the bend, the engine's bend only repeats the app's. Within it, the
test that the two agree comes first.

### 4. The worm uses it (done)

In `snn-worm`, on a branch: the muscles' sides, and the sense for the B neurons (forward crawling only). In the file and
the notes, two things are marked as **assumptions**, not findings: that DB senses more than VB, and that the sense fades.

**As built:** both feel the bend equally, at 1.2 mV/ms; DB doesn't get the 3.6 planned (and shown in the example above).
With that the worm went forward whatever it was given, also when its head was touched. Even at 1.2 it takes one more
assumption: that AVA, active when the worm goes backward, quiets DB and VB.

### 5. The 3D view shows the muscles (done)

A muscle was a dot in the 3D view, like any neuron. This draws the muscles as muscles: strips along the back and the
belly, just inside the body's wall, that bend with it. A strip's color gets stronger the harder it pulls, in the body
chart's colors (blue for the back, red for the belly), and it gets shorter and thicker as it does. A **Muscles** switch
hides them. This is work in the app only, for any network with a `body`, and depends on none of the steps above.

- Each muscle needs a length, which the network file doesn't give. To begin with: halfway to its neighbors on the same
  side.
- The worm's muscles are in four rows (left and right, back and belly), and their positions there are estimates.

### 6. Touching the body with the mouse

With a **Touch** switch on, pressing the mouse on the body in the 3D view touches it there for as long as the button is
down. The neurons that feel that place get input, and what the worm does about it shows in the view. Built
(2026-12-30).

**In the network file:** a neuron that feels touch says which stretch of the body it feels.

```
(name=alm, extends=neuron, touch=(ahead=230 µm)),
```

- `ahead` and `behind`: how far it feels from its own place, along the body, toward the head and toward the tail (default
  0 each, at least one above 0). `ahead` means the same as for `stretch` in step 3.
- `rate` (default 100 Hz) and `input` (default 12 mV): what it gets while it's touched, as in the worm's touch input files.
- A neuron feels its stretch all the way around the body, on both sides (see the tests below).
- A `touch` without a `body` or a `shape` is an error: there would be no body to touch.

**In the app:** the place is the part of the center line nearest to the pointer, as the body is drawn now, bent or not, and
only if the pointer is on the body. A ring around the body marks it, and the neurons that feel it light up; before pressing,
hovering shows the same faintly. With the switch on, a press on the body doesn't turn the view; beside the body it does.
Where no neuron feels anything, the ring is gray and nothing is sent.

**How it gets to the neurons:** as a sensor, which the engine has already. The app connects one called `touch`, with a
channel for each neuron that feels, encoding `rate`, and sends a sample every 20 ms while the button is down. So this step
needs **no change to the simulation**. Tried with the worm, connecting in the middle of a run, three presses of 0.5 s:

- The input came to 100–105 Hz per neuron at full speed, for as long as each press, and none of the batches was late. At a
  quarter of the speed it lasted a quarter of the simulated time, as it should.
- It's in the recording (`sensor_inputs`), and so are the spikes it causes, so a replay shows what the worm did. The mark for
  the touch itself wouldn't show in a replay at first.
- If the app stops sending, the touch ends by itself within 20 ms.
- A quick click counts as a touch of 300 ms in the simulation.
- Not while a run goes as fast as possible: it takes no realtime input. The switch is off then, and says why.

`Stimulate` would be simpler but isn't recorded, and its pulses would be as uneven as the app's timers.

**What the worm would do.** Spikes of the motor neurons and the muscles in 1.5 s, with 100 Hz of 12 mV (40 runs each, by the
command line). "Right" is how many runs went the way that the worm goes: backward from the front, forward from the back.

| Touched | Neurons that get input | For | Backward | Forward | Muscles | Right |
|---|---|---|---|---|---|---|
| Front | ALM, AVM | 0.3 s | 22 | 1 | 35 | 40 of 40 |
| Front | ALM, AVM | 1 s | 89 | 4 | 146 | 40 of 40 |
| Front | ALM, AVM, PVM | 0.3 s | 29 | 3 | 54 | 40 of 40 |
| Back, ahead of PVM | PLM, PVM | 0.3 s | 1 | 3 | 2 | 35 of 40 |
| Back, ahead of PVM | PLM, PVM | 1 s | 8 | 14 | 14 | 32 of 40 |
| Tail, behind PVM | PLM | 0.3 s | 0 | 0 | 0 | 6 of 40 |
| Tail, behind PVM | PLM | 1 s | 1 | 1 | 0 | 17 of 40 |

- **One side alone does nothing:** ALML or PLML by itself, up to 200 Hz, never made a motor neuron fire (60 runs each). That's
  why a touch goes all the way around. In the worm, one side is enough, so this is a limit of the network.
- **A touch on the front will show; one on the back hardly will:** its muscles fire 2 to 14 spikes in all. And neither
  makes the worm crawl, as it has no rhythm of its own yet (steps 2–4).

**Since then** (2026-12-30) the worm's file has the chemical connections of PLM, which its source lacked. A touch on the back
now works with PLM alone: 11 spikes backward, 18 forward and 28 of the muscles for 0.3 s, forward in 28 of 30 runs. PLMR by
itself is enough, PLML hardly. PVM no longer takes part. See "The tail's touch neurons" in `docs/notes.md` in `snn-worm`.

**In the worm's file.** The stretches follow the neurons' fibers ([WormAtlas](https://www.wormatlas.org/mechanosensoryneurons.html)):

| Neuron | Cell body | Feels |
|---|---|---|
| ALM (left, right) | Middle, x = -61 | Ahead of it, almost to the nose |
| AVM | Middle, x = -56 | Ahead of it, to the pharynx |
| PLM (left, right) | Tail, x = 410 | Ahead of it, up to about ALM's cell bodies |
| PVM | Back half, x = 189 | Nothing: left out, see decision 6 |

The lengths in µm would be estimates, marked as such in the file.

**Parts**, each its own branch: the `touch` setting (parser, reference, protocol); the switch in the app; the worm's file.

Left for later: harsh touch (PVD, FLP) and the nose, which make this network fire several times as much; the touch's mark in
replays; adjusting the strength in the app.

### Later, not in this plan

The sense for crawling backward; ground and drag, so that the worm moves somewhere; bending in more than one plane.

## How we'd know it works

1. **Without a body, nothing changes:** the same spikes as before for the same seed, and no measurable loss of speed.
2. **The engine's bend is the app's**, for the same spikes.
3. **The test program's results come back**, over several seeds: the swing near the tail with the sense (about 0.37) and
   without (about 0.02); and next to none with the sense behind instead of ahead, or with the sides swapped.
4. **It doesn't hang on exact numbers:** each setting 20% up and down.
5. **The same result** on 1 and several shards, and however long the app's frames are.
6. **The tick doesn't matter:** 0.5, 1 and 5 ms give the same swing. If 5 ms differs, that's the synchrony of step 3.
7. **A `stretch` with a strength of 0** gives exactly the spikes of the same network without it: the body's random numbers
   mustn't shift the others'.
8. **The worm still does what it did:** its touch and smell responses, as in its notes, with the sense on.

**Checked for steps 2 and 3** (2026-12-31), in a copy of the worm's file, 5 runs each of 14 s, with a rhythm given to
the front 15% of the body. The test program and the engine use the same settings (0.8 mV/ms, 200 µm ahead):

| Case | Swing near the tail |
|---|---|
| No sense | 0.02 |
| The test program's sense | 0.36 |
| The engine's sense | 0.37 |
| 20% weaker, 20% stronger | 0.30, 0.40 |
| Behind instead of ahead | 0.02 |
| Sides swapped | 0.06 |
| DB three times as strong, and fading: the program, the engine | 0.64, 0.67 |

A strength of 0 gave exactly the spikes of the file without it. Points 1, 2, 5, 6 and 7 are tests now
(`crates/spikes-network/tests/body.rs`), 6 in a small made-up body rather than the worm. Of 4, only the strength was tried.
Point 8 belongs to step 4.

The loop amplifies small differences, so these compare averages over several seeds, never single spikes, also between runs
with and without a `time_step`. Only 1 and 7 are exact.

To compare with the sense off, a copy of the network file without `stretch` will do at first. A switch in the app can
come later.

## Risks

- **The wave is too long.** In the tests it was about 2.7 body lengths; a crawling worm fits more than one wave into its
  body. A sense that reaches half as far, with a body half as fast, gave about 1.2.
- **The rhythm's pace comes from guessed numbers:** how fast the body follows was chosen for looks. So a realistic pace
  wouldn't be evidence for the wiring.
- **The worm's other responses may change** once the B neurons feel the bend.
- **The engine changed at the same time** (`claude/grid-precision`, merged): a neuron now stays at its reset potential
  during its refractory period. The 0.37 and 0.02 above came out the same with it. The worm's tables are still to be
  measured again.

## Decisions to make

| | Choice | Suggestion |
|---|---|---|
| 1 | Say who is a muscle and who feels the bend **with the neurons' settings**, or in `body` **by the names of sets** (the worm has `dorsal_muscles` already) | The neurons' settings: like the rest of the language, and they work for populations. Sets would be fewer changes to the worm's file |
| 2 | `strength` at **the most the body can bend**, or per unit of **curvature** | At the most: easy to read. Curvature would compare better with measurements |
| 3 | `ahead` in **µm**, or as a **share of the body's length** | µm, as for `within` and positions |
| 4 | Start with **step 1 now**, or wait until the engine questions are answered | Now: it doesn't depend on them |
| 5 | A touch reaches the **nearest cell bodies**, or the neurons whose **stretch of the body** it is on | The stretch: that's how the worm's touch neurons work. By cell bodies, a press on one side would reach one neuron and do nothing |
| 6 | PVM, behind its cell body: feels **nothing**, as in the worm, or **down to the tail** | Decided: PVM is left out of touch altogether. First it was down to the tail, as an assumption, until PLM had its connections |
| 7 | Merge **`claude/grid-precision`** before steps 2 and 3, or after | Before: otherwise everything measured in them has to be measured twice |
